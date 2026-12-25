//! Things that are there for a scene: what somebody holds in their hands, what stands
//! around, and what flies by.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

use glam::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;
use studio_town::mesh::{Kit, Paint, look};
use studio_town::{
    Detail, HANDLE, Mesh, Prop, bright_word, brush, bucket, certificate, coffees, desk, form, garland, litter, loudspeaker, name_card, name_tag, notebook, pad, poster,
    poster_outline, ticket, watch,
};

use super::belongings::{bill, bills, bundles, glass, hoard, key, large, note, notes, plate, shirt, small, spoon, wad};
use super::place::{Frame, Place};
use crate::math::approach;

/// The handles of a bag are so far below the hand that holds them.
const HANDLES: f32 = -0.02;

/// How something lies in a hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// Flat in the palm like a phone: its upper end is up, and its front looks out.
    Palm,
    /// It hangs from the hand by its handle, whatever the hand does.
    Hangs,
}

/// What something looks like.
#[derive(Clone)]
pub struct Model {
    pub mesh: Arc<Mesh>,
    /// It is one of the props instead, and that is its place in the frame of the thing, which
    /// stands on its foot.
    pub prop: Option<(Prop, Mat4)>,
    /// The colour of all that isn't dark on that prop, if it isn't its own.
    pub dye: Option<[u8; 3]>,
    pub hold: Hold,
    /// It stands on its foot and has a handle so high above that, by which it hangs from a hand.
    pub handle: Option<f32>,
}

impl Model {
    /// Where it is if a hand at `hand` has it that way ahead: what hangs does so by its
    /// handles, with its long side along the way.
    pub fn held(&self, grip: Mat4, heading: f32) -> Mat4 {
        let high = match (self.hold, self.prop, self.handle) {
            (Hold::Hangs, Some((prop, _)), _) => prop.shape().high.y,
            (Hold::Hangs, None, Some(high)) => high,
            _ => return grip,
        };
        let below = Mat4::from_translation(vec3(0.0, -HANDLES - high, 0.0));
        Mat4::from_rotation_translation(Quat::from_rotation_y(FRAC_PI_2 - heading), grip.w_axis.truncate()) * below
    }

    /// How high it is, for what is laid on top of it.
    pub fn high(&self) -> f32 {
        self.prop.map_or_else(|| self.mesh.bounds().1.y, |it| it.0.shape().high.y)
    }

    /// Adds it to all that is drawn, where it is now, and where it was a frame ago.
    pub fn show(&self, into: &mut Mesh, now: Mat4, before: Mat4) {
        if let Some((prop, own)) = self.prop {
            into.prop_dyed(prop, now * own, before * own, self.dye);
        }
        into.put(&self.mesh, now);
    }
}

/// On its way from one place to another.
#[derive(Clone, Copy, Debug)]
struct Glide {
    from: Frame,
    to: Frame,
    since: f32,
    seconds: f32,
}

/// Something that stands or moves by itself.
pub struct Thing {
    pub name: String,
    /// What a phone shows while it is lit.
    page: String,
    pub model: Model,
    pub frame: Frame,
    glide: Option<Glide>,
    /// For how long it has been there.
    age: f32,
    /// How far it is open, or lit, or written, from 0 to 1, where that goes, and how much of
    /// it in a second.
    pub share: f32,
    goal: f32,
    speed: f32,
    /// It stays there, whatever that does, and looks at that.
    pub with: Option<Place>,
    pub faces: Option<Place>,
    /// Somebody still has it in their hands: it is seen there as soon as they let go.
    pub waits: bool,
}

/// What somebody has picked up no longer lies there, unless it is to lie there once they have
/// let go of what is `taken`.
pub fn settle(things: &mut Vec<Thing>, taken: &[String]) {
    things.retain_mut(|it| {
        let taken = taken.contains(&it.name);
        it.waits &= taken;
        it.waits || !taken
    });
}

impl Thing {
    pub fn new(name: &str, frame: Frame) -> Option<Self> {
        // It burns until somebody puts it out, and is full until somebody eats or drinks.
        let whole = matches!(name.split('.').next(), Some("cigarette" | "lantern" | "plate" | "glass" | "notes" | "desk"));
        let share = f32::from(u8::from(whole));
        let model = model(name, share)?;
        let (page, name) = (String::new(), name.into());
        Some(Self { name, page, model, frame, glide: None, age: 0.0, share, goal: share, speed: 0.0, with: None, faces: None, waits: false })
    }

    /// The light that it sheds.
    pub fn lamp(&self) -> Option<Lamp> {
        let Shine { colour, reach, spread, haze } = shine(&self.name)?;
        let cone = (spread > 0.0).then(|| (self.frame.turn * Vec3::Z, spread));
        let (mut place, mut bright) = (self.frame.place, self.share);
        if self.name == "lantern" {
            // Its flame stands a hand above its foot, and is never quite still.
            place += self.frame.turn * (FLAME * Vec3::Y);
            bright *= 1.0 + 0.05 * (self.age * 7.3).sin() + 0.04 * (self.age * 17.9 + 1.0).sin();
        }
        if self.name == "garland" {
            // Its light comes from the middle of the hall, below the strings.
            place += self.frame.turn * GARLAND;
        }
        let lamp = Lamp { cone, haze, starts: Lamp::ALWAYS, ..Lamp::new(place, bright * colour, reach) };
        (self.share > 0.0 && !self.waits).then_some(lamp)
    }

    pub fn put(&mut self, frame: Frame) {
        (self.frame, self.glide) = (frame, None);
    }

    /// Goes there in a straight line.
    pub fn glide(&mut self, to: Frame, seconds: f32) {
        self.glide = Some(Glide { from: self.frame, to, since: 0.0, seconds: seconds.max(0.01) });
    }

    pub fn turn_to_page(&mut self, page: &str) {
        self.page = page.into();
        self.look_anew();
    }

    fn look_anew(&mut self) {
        let name = if self.page.is_empty() { self.name.clone() } else { format!("{}.{}", self.name, self.page) };
        self.model = model(&name, self.share).expect("it was there before");
    }

    /// Opens so far, or is lit so much, in so many seconds.
    pub fn change(&mut self, share: f32, seconds: f32) {
        (self.goal, self.speed) = (share, (share - self.share).abs() / seconds.max(1e-3));
    }

    pub fn go_on(&mut self, seconds: f32) {
        self.age += seconds;
        if self.share != self.goal {
            self.share = approach(self.share, self.goal, self.speed * seconds);
            self.look_anew();
        }
        let Some(glide) = &mut self.glide else { return };
        glide.since += seconds;
        let share = (glide.since / glide.seconds).min(1.0);
        self.frame = Frame { place: glide.from.place.lerp(glide.to.place, share), turn: glide.from.turn.slerp(glide.to.turn, share) };
        if share >= 1.0 {
            self.glide = None;
        }
    }

    pub fn now(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.frame.turn, self.frame.place)
    }
}

/// How high the flame of a lantern is above its foot.
const FLAME: f32 = 0.112;
/// Where the strings of lamps in the old cinema shine from, seen from the middle of its front.
const GARLAND: Vec3 = vec3(0.0, 3.1, 24.0);

/// What light something sheds: its colour and strength, how far it reaches, how far it
/// spreads to every side, or 0 for all around, and how much haze shines around it.
struct Shine {
    colour: Vec3,
    reach: f32,
    spread: f32,
    haze: f32,
}

fn shine(name: &str) -> Option<Shine> {
    let bare = name.strip_prefix("glow.");
    let (colour, reach, spread, haze) = match bare.unwrap_or(name) {
        "phone" | "mobile" => (vec3(0.62, 0.80, 1.0) * 6.0, 2.4, 0.0, 0.0),
        "headlights" => (vec3(1.0, 0.93, 0.80) * 16.0, 46.0, 0.34, 0.8),
        "doorway" => (Lamp::WARM * 7.0, 16.0, 0.7, 0.3),
        "lantern" => (vec3(1.0, 0.56, 0.24) * 3.6, 9.0, 0.0, 0.15),
        "ember" => (vec3(1.0, 0.32, 0.07) * 0.5, 0.8, 0.0, 0.0),
        "boot" => (Lamp::WARM * 0.8, 2.5, 0.0, 0.0),
        "garland" => (vec3(1.0, 0.78, 0.52) * 30.0, 26.0, 0.0, 0.25),
        // A torch in somebody's hand, which shines to where it faces. The others belong to a
        // night in the old cinema: lamps on stands that light a hall, warm, red and blue.
        "torch" if bare.is_some() => (vec3(1.0, 0.95, 0.84) * 9.0, 18.0, 0.42, 0.5),
        "hall" if bare.is_some() => (vec3(1.0, 0.80, 0.56) * 14.0, 20.0, 0.0, 0.2),
        "red" if bare.is_some() => (vec3(1.0, 0.16, 0.22) * 16.0, 18.0, 0.0, 0.4),
        "blue" if bare.is_some() => (vec3(0.20, 0.38, 1.0) * 16.0, 18.0, 0.0, 0.4),
        // Lamps that a film crew brings along: a warm one from the side, and the cold rest of
        // the day on the other half of a face. There is a key for a lock as well.
        "key" if bare.is_some() => (vec3(1.0, 0.70, 0.42) * 4.5, 9.0, 0.0, 0.0),
        "fill" if bare.is_some() => (vec3(0.50, 0.68, 1.0) * 2.0, 9.0, 0.0, 0.0),
        _ => return None,
    };
    Some(Shine { colour, reach, spread, haze })
}

/// The light of something that shines there, as far as `share` says.
pub fn glow_of(name: &str, place: Vec3, share: f32) -> Option<Lamp> {
    let Shine { colour, reach, haze, .. } = shine(name)?;
    (share > 0.0).then(|| Lamp { starts: Lamp::ALWAYS, haze, ..Lamp::new(place, share * colour, reach) })
}

/// What there is, by the first part of its name: `card.3` is the fourth of the cards. Some
/// of them look different once they are open, or lit, or written, or empty: `share` tells how much.
/// `ticket.flat` lies there with its front up and its upper end away from whoever reads it, and so
/// does everything else that is not a prop.
pub fn model(name: &str, share: f32) -> Option<Model> {
    let mut parts = name.split('.');
    let kind = parts.next()?;
    let is = |what: &str| name.split('.').skip(1).any(|it| it == what);
    let number = || name.split('.').skip(1).find_map(|it| it.parse::<f32>().ok());
    let mut mesh = Mesh::default();
    if let Some(prop) = Prop::ALL.iter().copied().find(|it| it.name() == kind) {
        if kind == "lantern" {
            flame(&mut mesh, share);
        }
        if kind == "cashbag" {
            bundles(&mut mesh);
        }
        // Nothing can be read on the old thermos flask any more.
        let dye = dyed(name).or((kind == "thermos").then_some([62, 92, 58]));
        return Some(Model { mesh: Arc::new(mesh), prop: Some((prop, laid(name))), dye, hold: Hold::Hangs, handle: None });
    }
    let mut handle = None;
    let hold = match kind {
        // What the first night in the old cinema needs. `poster.flat` lies on the floor, a
        // `speaker` hangs from a hand by its handle, the lamps of the `desk` and of the `garland`
        // are on as far as they are lit, and `litter` are the cups of a night, all over a floor.
        // `poster.ghost.3` is only where the third one belongs.
        "poster" => {
            mesh = if is("ghost") { poster_outline() } else { poster() };
            Hold::Palm
        }
        "speaker" => {
            (mesh, handle) = (loudspeaker(), Some(HANDLE));
            Hold::Hangs
        }
        "desk" => {
            mesh = desk(share);
            Hold::Hangs
        }
        "garland" => {
            mesh = garland(share);
            Hold::Hangs
        }
        "bucket" => {
            (mesh, handle) = (bucket(), Some(0.27));
            Hold::Hangs
        }
        "brush" => {
            mesh = brush();
            Hold::Palm
        }
        "coffees" => {
            mesh = coffees();
            Hold::Hangs
        }
        "litter" => {
            mesh = litter([7.0, 9.0]);
            Hold::Hangs
        }
        // The second one is somebody else's: it stays where it is when somebody telephones.
        "phone" | "mobile" => {
            phone(&mut mesh, parts.next().unwrap_or("chat"), parts.next(), parts.next(), share);
            Hold::Palm
        }
        // A tag on a bag, with whose bag it is.
        "tag" => {
            mesh = name_tag(parts.next().unwrap_or(""));
            Hold::Palm
        }
        "certificate" => {
            mesh = certificate();
            Hold::Palm
        }
        "card" => {
            mesh = name_card(parts.next().and_then(|it| it.parse().ok()).unwrap_or(0));
            Hold::Palm
        }
        "form" => {
            mesh = form(share);
            Hold::Palm
        }
        "cigarette" => {
            cigarette(&mut mesh, share);
            Hold::Palm
        }
        "pen" => {
            pen(&mut mesh);
            Hold::Palm
        }
        "lighter" => {
            lighter(&mut mesh);
            Hold::Palm
        }
        // `money.3` are the small notes of `notes` before he has laid any of them down, and
        // `money.small` is what he counts onto a board.
        "money" => {
            match number() {
                Some(kinds) => wad(&mut mesh, kinds as usize),
                None if is("small") => small(&mut mesh),
                None => large(&mut mesh),
            }
            Hold::Palm
        }
        "home" => {
            home(&mut mesh);
            Hold::Hangs
        }
        "sandal" => {
            sandal(&mut mesh);
            Hold::Hangs
        }
        "lining" => {
            lining(&mut mesh);
            Hold::Hangs
        }
        "meal" => {
            meal(&mut mesh);
            Hold::Hangs
        }
        "parcel" => {
            parcel(&mut mesh);
            Hold::Hangs
        }
        "plate" => {
            plate(&mut mesh, share);
            Hold::Hangs
        }
        "spoon" => {
            spoon(&mut mesh, is("full"));
            Hold::Palm
        }
        "glass" => {
            glass(&mut mesh, is("milk"), share);
            Hold::Hangs
        }
        "key" => {
            key(&mut mesh);
            Hold::Hangs
        }
        "shirt" => {
            shirt(&mut mesh);
            Hold::Hangs
        }
        // `notes.2` are only the first two piles, and `note.2` is the second one by itself.
        "notes" => {
            notes(&mut mesh, number().unwrap_or(3.0 * share).round() as usize);
            Hold::Hangs
        }
        "note" => {
            note(&mut mesh, number().unwrap_or(1.0) as usize);
            Hold::Palm
        }
        // `bills.3` are the first three small notes that he counts onto a board, `bill.3` is the
        // third one by itself, and `bills.5.b` is the second of several heaps of five large ones.
        "bill" => {
            bill(&mut mesh, number().unwrap_or(1.0) as usize);
            Hold::Hangs
        }
        "bills" => {
            let count = number().unwrap_or(5.0) as usize;
            match name.split('.').nth(2).and_then(|it| it.bytes().next()) {
                Some(letter @ b'a'..=b'z') => hoard(&mut mesh, count, usize::from(letter - b'a')),
                _ => bills(&mut mesh, count),
            }
            Hold::Hangs
        }
        // Before she writes his name it is `notebook.blank`.
        "notebook" => {
            mesh = notebook(if is("blank") { 0.0 } else { share });
            Hold::Hangs
        }
        "pad" => {
            mesh = pad();
            Hold::Hangs
        }
        // Bobby's, with its bracelet open. `watch.flat` lies there with its glass up.
        "watch" => {
            mesh = watch(is("flat"));
            Hold::Palm
        }
        // `ticket.90` is half folded, and `ticket.folded` all the way.
        "ticket" => {
            mesh = ticket(if is("folded") { 180.0 } else { number().unwrap_or(0.0) });
            Hold::Palm
        }
        // Nothing but its light, and what belongs to a building of the island.
        "glow" | "tail" | "kitchen" | "shutter" | "door" | "letters" | "berth" => Hold::Hangs,
        _ => return None,
    };
    if is("flat") {
        let up = Vec3::NEG_Y * mesh.bounds().0.z;
        let mut lies = Mesh::default();
        lies.put(&mesh, Mat4::from_translation(up) * Mat4::from_rotation_x(-FRAC_PI_2));
        mesh = lies;
    }
    Some(Model { mesh: Arc::new(mesh), prop: None, dye: None, hold, handle })
}

/// How a prop lies there, which the other parts of its name tell.
fn laid(name: &str) -> Mat4 {
    name.split('.').skip(1).fold(Mat4::IDENTITY, |before, part| match part {
        "along" => before * Mat4::from_rotation_y(FRAC_PI_2),
        // With somebody's head on it.
        "flat" => before * Mat4::from_scale(vec3(1.0, 0.6, 1.0)),
        _ => before,
    })
}

/// In which colour a prop is, if the other parts of its name tell one: cheap cloth that has
/// seen some sun.
fn dyed(name: &str) -> Option<[u8; 3]> {
    name.split('.').skip(1).find_map(|part| match part {
        "red" => Some([148, 38, 36]),
        "teal" => Some([30, 104, 108]),
        "mustard" => Some([186, 132, 40]),
        "olive" => Some([88, 92, 58]),
        _ => None,
    })
}

pub(super) fn plain(colour: [u8; 3], gloss: u8) -> Paint {
    Paint::new(look::PAINT, colour).aged(0.0).with([gloss, 0, 0])
}

/// Everything here is built as it is held: x to the left of whoever looks at it, y up, and
/// its front looks along z.
pub(super) fn kit(mesh: &mut Mesh) -> Kit<'_> {
    Kit::new(mesh, Detail::Near, Vec3::ZERO, vec2(0.0, 1.0))
}

/// A thin white bag with a box of rice and a cup in it, below the hand that holds it.
fn meal(mesh: &mut Mesh) {
    let bag = Paint::new(look::PAINT, [226, 228, 226]).aged(0.10).with([70, 0, 0]);
    let mut kit = kit(mesh);
    // Half its width and half its depth from the bottom to the knot.
    const SHAPE: [[f32; 3]; 7] = [
        [-0.300, 0.070, 0.048], [-0.292, 0.088, 0.062], [-0.225, 0.096, 0.070], [-0.165, 0.088, 0.060], [-0.115, 0.055, 0.036],
        [-0.085, 0.020, 0.016], [-0.062, 0.026, 0.020],
    ];
    const ROUND: usize = 14;
    let ring = |[y, wide, deep]: [f32; 3], number: usize| -> Vec<Vec3> {
        (0..ROUND).map(|it| {
            let turn = TAU * it as f32 / ROUND as f32;
            // Folds that run up to the knot.
            let fold = 1.0 + (0.05 + 0.05 * number as f32 / 6.0) * (turn * 5.0 + 0.7 * number as f32).sin();
            vec3(turn.cos() * wide * fold, y, turn.sin() * deep * fold)
        }).collect()
    };
    let rings: Vec<Vec<Vec3>> = SHAPE.iter().enumerate().map(|(number, it)| ring(*it, number)).collect();
    for pair in rings.windows(2) {
        for it in 0..ROUND {
            let next = (it + 1) % ROUND;
            let out = (pair[0][it] + pair[0][next]).with_y(0.0).normalize_or(Vec3::Z);
            kit.face([pair[0][it], pair[0][next], pair[1][next], pair[1][it]], out, 1.0, bag);
        }
    }
    let low: Vec<Vec3> = rings[0].iter().rev().copied().collect();
    kit.fan(&low, -Vec3::Y, 1.0, bag);
    for side in [-1.0_f32, 1.0] {
        let up = [vec3(side * 0.012, -0.075, 0.0), vec3(side * 0.034, -0.035, 0.0), vec3(side * 0.018, -0.004, 0.0), vec3(-side * 0.004, 0.002, 0.0)];
        kit.tube(&up, &[0.007, 0.006, 0.005, 0.005], 6, bag);
    }
}

/// A small box of cardboard with tape around it, and a string to carry it by.
fn parcel(mesh: &mut Mesh) {
    let card = Paint::new(look::PAINT, [164, 126, 84]).aged(0.25).with([8, 0, 0]);
    let tape = plain([196, 168, 118], 120);
    let string = plain([222, 214, 196], 10);
    let mut kit = kit(mesh);
    let (low, high) = (vec3(-0.125, -0.265, -0.085), vec3(0.125, -0.115, 0.085));
    kit.block(low, high, card);
    kit.block(vec3(low.x - 0.0008, low.y - 0.0008, -0.024), vec3(high.x + 0.0008, high.y + 0.0008, 0.024), tape);
    kit.block(vec3(-0.085, low.y + 0.03, high.z), vec3(-0.005, low.y + 0.085, high.z + 0.001), plain([238, 238, 232], 20));
    let top = high.y;
    kit.tube(&[vec3(-0.10, top, 0.0), vec3(-0.035, -0.02, 0.0), vec3(0.035, -0.02, 0.0), vec3(0.10, top, 0.0)], &[0.0024; 4], 5, string);
}

/// The grey felt in the boot of a car, open towards whoever stands behind it: its floor, both of
/// its sides, and the back of the seats.
fn lining(mesh: &mut Mesh) {
    let felt = Paint::new(look::PLASTER, [74, 71, 68]).aged(0.55);
    let mut kit = kit(mesh);
    let (wide, back, front, high) = (0.69, -0.40, 0.345, 0.24);
    kit.block(vec3(-wide, -0.012, back), vec3(wide, 0.0, front), felt);
    kit.block(vec3(-wide, 0.0, front - 0.012), vec3(wide, high, front), felt);
    for side in [-1.0_f32, 1.0] {
        let (low, high) = (vec3(side * wide - 0.006, 0.0, back), vec3(side * wide + 0.006, high, front));
        kit.block(low, high, felt);
    }
}

/// Something on the screen of a phone, in a colour. Everything counts in widths of the screen from
/// its upper left corner: an area from there to there, or a round one with its middle and radius.
enum Tile {
    Area([f32; 4], [u8; 3]),
    Round([f32; 3], [u8; 3]),
}

/// How many times higher than wide the screen of a phone is: 18 to 9.
const TALL: f32 = 2.0;

/// Which of these tiles of a call is not there if their name can be read instead.
const NAME: usize = 5;

/// Somebody calls: their picture, their name, and what one does about it.
const CALL: &[Tile] = &[
    Tile::Area([0.0, 0.0, 1.0, TALL], [19, 28, 46]),
    Tile::Area([0.0, 1.1, 1.0, TALL], [15, 22, 38]),
    Tile::Round([0.5, 0.62, 0.21], [92, 108, 142]),
    Tile::Round([0.5, 0.56, 0.078], [186, 192, 204]),
    Tile::Area([0.38, 0.66, 0.62, 0.74], [186, 192, 204]),
    Tile::Area([0.27, 0.97, 0.73, 1.035], [186, 188, 192]),
    Tile::Area([0.37, 1.09, 0.63, 1.125], [96, 104, 120]),
    Tile::Round([0.25, 1.60, 0.115], [206, 44, 40]),
    Tile::Area([0.19, 1.585, 0.31, 1.615], [220, 220, 220]),
    Tile::Round([0.75, 1.60, 0.115], [44, 172, 84]),
    Tile::Area([0.69, 1.585, 0.81, 1.615], [220, 220, 220]),
];

/// They have called and nobody picked up. Who it was and how often stands below their picture.
const MISSED: &[Tile] = &[
    Tile::Area([0.0, 0.0, 1.0, TALL], [12, 16, 26]),
    Tile::Area([0.05, 0.40, 0.95, 1.36], [32, 38, 52]),
    Tile::Round([0.5, 0.66, 0.16], [92, 108, 142]),
    Tile::Round([0.5, 0.615, 0.060], [186, 192, 204]),
    Tile::Area([0.41, 0.69, 0.59, 0.75], [186, 192, 204]),
];

/// Somebody has written, and in the end they have said something instead.
const CHAT: &[Tile] = &[
    Tile::Area([0.0, 0.0, 1.0, TALL], [15, 20, 28]),
    Tile::Area([0.0, 0.0, 1.0, 0.27], [30, 42, 58]),
    Tile::Round([0.14, 0.17, 0.062], [118, 132, 160]),
    Tile::Area([0.25, 0.15, 0.58, 0.19], [186, 188, 192]),
    Tile::Area([0.05, 0.38, 0.66, 0.55], [44, 54, 68]),
    Tile::Area([0.09, 0.425, 0.60, 0.448], [148, 152, 158]),
    Tile::Area([0.09, 0.482, 0.44, 0.505], [148, 152, 158]),
    Tile::Area([0.36, 0.63, 0.95, 0.74], [24, 92, 74]),
    Tile::Area([0.40, 0.674, 0.87, 0.697], [160, 178, 170]),
    Tile::Area([0.05, 0.84, 0.86, 1.08], [44, 54, 68]),
    Tile::Round([0.155, 0.96, 0.068], [62, 158, 232]),
    Tile::Area([0.27, 0.93, 0.285, 0.99], [168, 178, 192]),
    Tile::Area([0.32, 0.90, 0.335, 1.02], [168, 178, 192]),
    Tile::Area([0.37, 0.92, 0.385, 1.00], [168, 178, 192]),
    Tile::Area([0.42, 0.88, 0.435, 1.04], [168, 178, 192]),
    Tile::Area([0.47, 0.91, 0.485, 1.01], [168, 178, 192]),
    Tile::Area([0.52, 0.94, 0.535, 0.98], [168, 178, 192]),
    Tile::Area([0.57, 0.89, 0.585, 1.03], [168, 178, 192]),
    Tile::Area([0.62, 0.92, 0.635, 1.00], [168, 178, 192]),
    Tile::Area([0.67, 0.90, 0.685, 1.02], [168, 178, 192]),
    Tile::Area([0.72, 0.94, 0.735, 0.98], [168, 178, 192]),
    Tile::Area([0.77, 0.93, 0.785, 0.99], [168, 178, 192]),
    Tile::Area([0.05, 1.80, 0.95, 1.93], [36, 46, 60]),
];

/// His own phone with its apps: the weather and his money above them, and four of them in a row at
/// the lower edge.
const HOME: &[Tile] = &[
    Tile::Area([0.0, 0.0, 1.0, TALL], [30, 58, 104]),
    Tile::Area([0.0, 0.62, 1.0, TALL], [58, 70, 122]),
    Tile::Area([0.0, 1.16, 1.0, TALL], [116, 78, 118]),
    Tile::Area([0.0, 1.62, 1.0, TALL], [170, 98, 92]),
    Tile::Area([0.07, 0.20, 0.47, 0.60], [70, 142, 220]),
    Tile::Round([0.18, 0.31, 0.048], [250, 206, 84]),
    Tile::Area([0.12, 0.47, 0.34, 0.50], [230, 238, 248]),
    Tile::Area([0.53, 0.20, 0.93, 0.60], [240, 240, 244]),
    Tile::Area([0.58, 0.27, 0.84, 0.31], [40, 42, 48]),
    Tile::Area([0.58, 0.45, 0.74, 0.475], [150, 152, 160]),
    Tile::Area([0.07, 0.74, 0.24, 0.91], [188, 74, 198]),
    Tile::Area([0.30, 0.74, 0.47, 0.91], [244, 150, 40]),
    Tile::Area([0.04, 1.71, 0.96, 1.96], [150, 134, 160]),
    Tile::Area([0.07, 1.75, 0.24, 1.92], [150, 152, 160]),
    Tile::Area([0.30, 1.75, 0.47, 1.92], [228, 230, 234]),
    Tile::Area([0.53, 1.75, 0.70, 1.92], [26, 166, 84]),
    Tile::Area([0.76, 1.75, 0.93, 1.92], [98, 100, 108]),
];

/// A plain phone with an edge above and below its screen, which is black until it is lit, and
/// shows a page on which there can be a name.
fn phone(mesh: &mut Mesh, page: &str, name: Option<&str>, times: Option<&str>, share: f32) {
    let half = vec3(0.0365, 0.0755, 0.0042);
    let mut kit = kit(mesh);
    kit.block(-half, half, plain([16, 17, 20], 200));
    // Its earpiece, and the camera beside that.
    let brow = |x: f32, y: f32| vec3(x, half.y - 0.0042 + y, half.z + 0.0003);
    kit.face([brow(-0.0055, -0.0005), brow(0.0055, -0.0005), brow(0.0055, 0.0005), brow(-0.0055, 0.0005)], Vec3::Z, 1.0, plain([62, 64, 70], 120));
    kit.face([brow(-0.0122, -0.0012), brow(-0.0098, -0.0012), brow(-0.0098, 0.0012), brow(-0.0122, 0.0012)], Vec3::Z, 1.0, plain([34, 44, 78], 240));
    let wide = 2.0 * half.x - 0.0056;
    let black = [Tile::Area([0.0, 0.0, 1.0, TALL], [9, 10, 13])];
    let tiles = match page {
        _ if share <= 0.0 => &black,
        "call" => CALL,
        "home" => HOME,
        "missed" => MISSED,
        _ => CHAT,
    };
    let name = name.filter(|_| share > 0.0 && matches!(page, "call" | "missed"));
    for (layer, tile) in tiles.iter().enumerate() {
        if layer == NAME && page == "call" && name.is_some() {
            continue;
        }
        // Each lies a hair's breadth above the one before.
        let front = half.z + 0.0004 + 0.00005 * layer as f32;
        let at = |x: f32, y: f32| vec3((0.5 - x) * wide, (0.5 * TALL - y) * wide, front);
        let paint = |colour: [u8; 3]| match share > 0.0 {
            // As bright as the eye that looks at it needs it, by day and at night.
            true => Paint::new(look::LAMP, colour).aged(0.0).with([1, 0, 0]).shaded(share.min(1.0)),
            false => plain(colour, 235),
        };
        match *tile {
            Tile::Area([left, top, right, low], colour) => {
                kit.face([at(left, low), at(right, low), at(right, top), at(left, top)], Vec3::Z, 1.0, paint(colour));
            }
            Tile::Round([x, y, radius], colour) => {
                let rim: Vec<Vec3> = (0..20).map(|it| Vec2::from_angle(TAU * it as f32 / 20.0) * radius).map(|it| at(x + it.x, y - it.y)).collect();
                kit.fan(&rim, Vec3::Z, 1.0, paint(colour));
            }
        }
    }
    let Some(name) = name else { return };
    let mut word = |text: &str, high: f32, down: f32, colour: [u8; 3]| {
        let shade = |it: u8| (f32::from(it) * share.min(1.0)) as u8;
        let word = bright_word(text, high * wide, colour.map(shade));
        mesh.put(&word, Mat4::from_translation(vec3(0.0, (0.5 * TALL - down) * wide, half.z + 0.0012)));
    };
    word(name, 0.135, 1.0, [236, 238, 242]);
    if page == "missed" {
        word(&format!("{} missed calls", times.unwrap_or("1")), 0.092, 1.17, [255, 104, 92]);
    }
}

/// A cheap sandal of blue rubber, as everybody has them. It lies on its sole, with its toes ahead.
fn sandal(mesh: &mut Mesh) {
    // Half its width on the outside and on the inside, from the heel to the toes.
    const RIM: [[f32; 3]; 9] = [
        [-0.130, 0.012, 0.012], [-0.122, 0.028, 0.026], [-0.095, 0.036, 0.034], [-0.040, 0.034, 0.029], [0.010, 0.038, 0.030],
        [0.055, 0.047, 0.041], [0.092, 0.044, 0.044], [0.118, 0.030, 0.034], [0.130, 0.010, 0.014],
    ];
    let mut kit = kit(mesh);
    let rubber = plain([26, 84, 156], 35);
    let worn = plain([150, 176, 196], 20);
    let rim = |high: f32| -> Vec<Vec3> {
        let out = RIM.iter().map(|&[z, out, _]| vec3(out, high, z));
        out.chain(RIM.iter().rev().map(|&[z, _, inner]| vec3(-inner, high, z))).collect()
    };
    let (low, high) = (rim(0.0), rim(0.017));
    for it in 0..low.len() {
        let next = (it + 1) % low.len();
        let out = (low[it] + low[next]).with_y(0.0).normalize_or(Vec3::Z);
        kit.face([low[it], low[next], high[next], high[it]], out, 1.0, rubber);
    }
    kit.fan(&high, Vec3::Y, 1.0, worn);
    // The strap goes from between the toes to both sides.
    let toes = vec3(-0.008, 0.017, 0.080);
    let knot = toes + vec3(0.0, 0.026, -0.012);
    kit.tube(&[toes, knot], &[0.0035; 2], 6, rubber);
    for side in [0.036, -0.031] {
        let ends = vec3(side, 0.014, -0.012);
        kit.tube(&[knot, vec3(0.62 * side, 0.047, 0.036), ends], &[0.0062, 0.0075, 0.0060], 6, rubber);
    }
}

/// What burns in the lantern, just around the flame that its model has: a prop can't glow.
fn flame(mesh: &mut Mesh, share: f32) {
    if share <= 0.0 {
        return;
    }
    let burns = |colour| Paint::new(look::LAMP, colour).aged(0.0).shaded(share.min(1.0));
    let mut kit = kit(mesh);
    let low = [(0.0, 0.0915), (0.0045, 0.0925), (0.0072, 0.0986), (0.0084, 0.1043), (0.0071, 0.1111)];
    kit.lathe(Vec3::ZERO, &low, 10, burns([255, 208, 128]));
    kit.lathe(Vec3::ZERO, &[(0.0071, 0.1111), (0.0047, 0.1179), (0.0026, 0.1236), (0.0, 0.1300)], 10, burns([255, 158, 62]));
}

/// As long as its y goes, and it burns at the upper end.
fn cigarette(mesh: &mut Mesh, share: f32) {
    let mut kit = kit(mesh);
    let up = |y: f32| vec3(0.0, y, 0.0);
    kit.tube(&[up(-0.042), up(-0.020)], &[0.0039; 2], 8, plain([196, 138, 74], 20));
    kit.tube(&[up(-0.020), up(0.037)], &[0.0038; 2], 8, plain([240, 238, 232], 10));
    let burns = Paint::new(look::LAMP, [255, 96, 24]).aged(0.0).shaded(share.min(1.0));
    kit.tube(&[up(0.037), up(0.042)], &[0.0039; 2], 8, if share > 0.0 { burns } else { plain([74, 70, 68], 0) });
}

/// It writes with its lower end.
fn pen(mesh: &mut Mesh) {
    let mut kit = kit(mesh);
    let up = |y: f32| vec3(0.0, y, 0.0);
    kit.tube(&[up(-0.070), up(-0.058)], &[0.0007, 0.0030], 8, plain([170, 172, 176], 200));
    kit.tube(&[up(-0.058), up(0.052)], &[0.0040; 2], 8, plain([236, 238, 240], 150));
    kit.tube(&[up(0.052), up(0.070)], &[0.0045, 0.0042], 8, plain([24, 52, 140], 150));
}

fn lighter(mesh: &mut Mesh) {
    let mut kit = kit(mesh);
    kit.block(vec3(-0.0125, -0.040, -0.006), vec3(0.0125, 0.024, 0.006), plain([190, 26, 32], 170));
    kit.block(vec3(-0.0115, 0.024, -0.0055), vec3(0.0115, 0.040, 0.0055), plain([176, 178, 182], 210));
}

/// How high the mountain of Lombok is above the sea as seen from Nirwana, from north to south:
/// a long shoulder, the summit, and the broken rim of the old crater. In metres.
const RIDGE: [[f32; 2]; 13] = [
    [-9000.0, 0.0], [-6400.0, 46.0], [-4300.0, 120.0], [-2500.0, 262.0], [-1300.0, 436.0], [-520.0, 668.0], [0.0, 830.0],
    [470.0, 640.0], [1150.0, 556.0], [2050.0, 512.0], [3300.0, 270.0], [5400.0, 104.0], [9000.0, 0.0],
];

/// The island that he comes from, far away. It looks along z, and north is on its left.
fn home(mesh: &mut Mesh) {
    let height = |x: f32| {
        let next = RIDGE.iter().position(|it| it[0] >= x).unwrap_or(RIDGE.len() - 1).max(1);
        let ([a, low], [b, high]) = (RIDGE[next - 1], RIDGE[next]);
        low + (high - low) * ((x - a) / (b - a)).clamp(0.0, 1.0)
    };
    // Small ridges run down from the great one.
    let rough = |x: f32| (0.0061 * x).sin() + 0.6 * (0.0137 * x + 1.3).sin() + 0.35 * (0.031 * x + 0.4).sin();
    let at = |u: f32, v: f32| {
        let x = 18000.0 * (u - 0.5);
        let whole = height(x) + 0.05 * height(x) * rough(x);
        let down = 1.0 - v;
        let gully = 260.0 * rough(x + 900.0 * down) * down * v;
        vec3(x, whole * v.powf(0.8) - 30.0 * down, 2400.0 * down * down + gully)
    };
    let stone = Paint::new(look::ROCK, [58, 66, 64]).aged(0.0);
    kit(mesh).surface([150, 7], vec2(18000.0, 2400.0), &at, &|_| vec3(0.0, 0.4, 1.0), 1.0, stone);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_are_placed_with_all_their_sides() {
        let model = model("phone", 1.0).unwrap();
        let mut mesh = Mesh::default();
        let now = Mat4::from_rotation_translation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2), vec3(5.0, 1.0, 2.0));
        model.show(&mut mesh, now, now);
        model.show(&mut mesh, now, now);
        assert_eq!(mesh.triangles(), 2 * model.mesh.triangles());
        let (low, high) = mesh.bounds();
        assert!((low + high).abs_diff_eq(vec3(10.0, 2.0, 4.0), 0.01), "{low} to {high}");
        // Its screen looked along z, and now along x.
        let screen = mesh.corners.iter().find(|it| it.look[0] == look::LAMP).unwrap();
        assert!(screen.normal[0] > 120, "{:?}", screen.normal);
        assert!(super::model("spoonful", 0.0).is_none());
    }

    #[test]
    fn a_phone_is_black_until_it_is_lit() {
        let lamps = |thing: &Thing| thing.model.mesh.corners.iter().filter(|it| it.look[0] == look::LAMP).count();
        let mut phone = Thing::new("phone", Frame::ORIGIN).unwrap();
        assert!(phone.lamp().is_none() && lamps(&phone) == 0);
        phone.turn_to_page("call");
        phone.change(1.0, 0.1);
        (0..10).for_each(|_| phone.go_on(1.0 / 30.0));
        let call = lamps(&phone);
        assert!(phone.lamp().is_some() && call > 0);
        phone.turn_to_page("");
        assert_ne!(lamps(&phone), call, "it shows something else");
        assert_eq!(phone.name, "phone");
    }

    #[test]
    fn one_can_read_who_calls() {
        let corners = |name: &str| model(name, 1.0).unwrap().mesh.corners.len();
        assert!(corners("phone.call.MAMA") > corners("phone.call") + 20);
        assert_eq!(model("phone.call.MAMA", 0.0).unwrap().mesh.corners.len(), model("phone", 0.0).unwrap().mesh.corners.len());
        // The name fits on the glass.
        let wide = |mesh: &Mesh| mesh.bounds().1.x - mesh.bounds().0.x;
        assert!(wide(&bright_word("MAMA", 0.0092, [255; 3])) < 0.05);
    }

    #[test]
    fn a_bag_comes_in_the_colour_of_its_name() {
        assert_eq!(model("rucksack", 0.0).unwrap().dye, None);
        let bag = model("rucksack.red.along", 0.0).unwrap();
        assert!(bag.dye.is_some_and(|it| it[0] > 2 * it[1]) && bag.prop.unwrap().1 != Mat4::IDENTITY);
        assert!(Thing::new("lantern", Frame::ORIGIN).unwrap().lamp().is_some(), "it burns from the beginning");
        assert!(model("sandal", 0.0).unwrap().mesh.triangles() > 40);
    }

    #[test]
    fn a_cigarette_burns_until_it_goes_out() {
        let burns = |thing: &Thing| thing.model.mesh.corners.iter().any(|it| it.look[0] == look::LAMP);
        let mut cigarette = Thing::new("cigarette", Frame::ORIGIN).unwrap();
        cigarette.go_on(1.0);
        assert!(burns(&cigarette) && cigarette.lamp().is_none());
        cigarette.change(0.0, 0.5);
        (0..20).for_each(|_| cigarette.go_on(1.0 / 30.0));
        assert!(!burns(&cigarette));
    }

    #[test]
    fn a_plate_is_full_until_somebody_has_eaten() {
        let mut plate = Thing::new("plate.his", Frame::ORIGIN).unwrap();
        let high = |thing: &Thing| thing.model.mesh.bounds().1.y;
        assert!(high(&plate) > 0.035 && plate.share == 1.0);
        plate.change(0.0, 0.1);
        (0..10).for_each(|_| plate.go_on(1.0 / 30.0));
        // Grains and bones lie lower than the rim.
        assert!(high(&plate) < 0.022, "{}", high(&plate));
        let (low, high) = plate.model.mesh.bounds();
        assert!(low.y.abs() < 1e-4 && (high - low).x < 0.24);
    }

    #[test]
    fn what_is_laid_down_is_seen_once_the_hand_lets_go() {
        let notes = || Thing::new("notes", Frame::ORIGIN).unwrap();
        let held = [String::from("notes")];
        // They pick it up: it no longer lies there, and does not come back by itself.
        let mut things = vec![notes()];
        settle(&mut things, &held);
        assert!(things.is_empty());
        // They lay it down.
        things.push(Thing { waits: true, ..notes() });
        settle(&mut things, &held);
        assert!(things.len() == 1 && things[0].waits);
        settle(&mut things, &[]);
        assert!(things.len() == 1 && !things[0].waits);
        settle(&mut things, &held);
        assert!(things.is_empty());
    }

    #[test]
    fn things_that_lie_somewhere_lie_on_it() {
        for (name, most) in [("spoon.flat", 0.025), ("key.flat", 0.025), ("ticket.flat", 0.004), ("ticket.folded.flat", 0.007)] {
            let (low, high) = model(name, 1.0).unwrap().mesh.bounds();
            assert!(low.y.abs() < 1e-4 && high.y < most, "{name}: {low} to {high}");
        }
        for name in ["plate", "glass", "shirt", "notes", "note.3", "bills", "bill.5", "notebook", "pad"] {
            let (low, _) = model(name, 1.0).unwrap().mesh.bounds();
            assert!(low.y.abs() < 1e-3, "{name}: {low}");
        }
        assert_eq!(model("notes", 0.0).unwrap().mesh.triangles(), 0);
        assert!(model("notes.1", 1.0).unwrap().mesh.triangles() < model("notes", 1.0).unwrap().mesh.triangles() / 2);
    }

    #[test]
    fn a_loudspeaker_hangs_from_a_hand_by_its_handle() {
        let speaker = model("speaker.1", 0.0).unwrap();
        let hand = Mat4::from_translation(vec3(2.0, 0.9, 3.0));
        let foot = speaker.held(hand, 0.0).transform_point3(Vec3::ZERO);
        assert!((foot.y - (0.9 - HANDLES - HANDLE)).abs() < 1e-4 && foot.x == 2.0, "{foot}");
        assert!((speaker.high() - HANDLE).abs() < 0.02);
        // The poster lies on the floor with its front up, and the lamps are dark without current.
        let (low, high) = model("poster.flat", 0.0).unwrap().mesh.bounds();
        assert!(low.y.abs() < 1e-3 && high.y < 0.01 && high.z - low.z > 0.5, "{low} to {high}");
        let lit = |name: &str| {
            let mut thing = Thing::new(name, Frame::ORIGIN).unwrap();
            let dark = thing.lamp().is_none();
            thing.change(1.0, 0.0);
            thing.go_on(1.0);
            dark && thing.lamp().is_some_and(|it| it.place.z > 20.0)
        };
        assert!(lit("garland"));
        for name in ["bucket", "brush", "coffees", "litter", "glow.torch", "glow.hall"] {
            assert!(model(name, 1.0).is_some(), "{name}");
        }
    }

    #[test]
    fn the_key_of_a_scooter_is_no_lamp() {
        let lit = |name: &str| {
            let mut thing = Thing::new(name, Frame::ORIGIN).unwrap();
            thing.change(1.0, 0.0);
            thing.go_on(1.0);
            thing.lamp().is_some()
        };
        assert!(lit("glow.key") && !lit("key"));
    }

    #[test]
    fn things_arrive_where_they_go() {
        let mut plane = Thing::new("airliner", Frame::standing(Vec3::ZERO, 0.0)).unwrap();
        plane.glide(Frame::standing(vec3(0.0, 0.0, -100.0), 0.0), 2.0);
        (0..30).for_each(|_| plane.go_on(1.0 / 30.0));
        assert!((plane.frame.place.z + 50.0).abs() < 0.1);
        (0..40).for_each(|_| plane.go_on(1.0 / 30.0));
        assert_eq!(plane.frame.place.z, -100.0);
    }
}
