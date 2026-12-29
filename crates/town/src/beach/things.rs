//! What the things on a beach look like, and where people rest at them. Each is built with
//! the sea at its front: x to the right as seen from the sea, y up from the sand below its
//! middle, and z up the beach. Sunbeds and towels lie as the sand does. Everything else stands
//! level on sand that does not, so legs and poles go into it as far as it takes.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat3, Mat4, Vec2, Vec3, vec2, vec3};
use studio_core::right_of;

use super::{COUNTER, Camp, CampKind, Lounge, Rest, SEATED, STOOL, SUNBED, TABLE, TOWER};
use crate::dice::Dice;
use crate::lettering::Hand;
use crate::mesh::{Detail, Firm, Kit, Paint, look};
use crate::props::{Dye, Placed, Prop};
use crate::roof::{Roof, Under};

/// How wide and how long a sunbed is, and how far inland of its middle its back begins.
const BED: Vec2 = vec2(0.66, 1.95);
const HINGE: f32 = 0.22;
/// From the middle of two sunbeds to the middle of each.
const BESIDE: f32 = 0.80;
/// From the middle of a table to the middle of a chair at it.
const SEAT: f32 = 0.70;
/// A bar: how far its counter reaches to both sides, where its front and its back are, and
/// where the stools stand.
const BAR: [f32; 3] = [1.7, -0.25, 0.2];
const STOOLS: f32 = -0.72;
/// Where the deck that it stands on begins and ends, as seen from the sea.
const DECK: [f32; 2] = [-1.4, 2.75];

const TEAK: Paint = Paint::new(look::WOOD, [150, 104, 62]).aged(0.4);
const DRIFTWOOD: Paint = Paint::new(look::WOOD, [128, 112, 94]).aged(0.8);
const BAMBOO: Paint = Paint::new(look::BAMBOO, [176, 148, 96]);
const THATCH: Paint = Paint::new(look::THATCH, [130, 114, 84]).aged(0.5);
const PLASTIC: Paint = Paint::new(look::PAINT, [232, 230, 222]).with([120, 0, 0]).aged(0.25);
const STEEL: Paint = Paint::new(look::PAINT, [196, 198, 200]).with([170, 0, 0]).aged(0.2);
const ROPE: Paint = Paint::new(look::PAINT, [206, 190, 150]).with([10, 0, 0]);
const RED: Paint = Paint::new(look::PAINT, [198, 44, 36]).with([90, 0, 0]).aged(0.3);
const YELLOW: Paint = Paint::new(look::PAINT, [236, 196, 48]).with([90, 0, 0]).aged(0.3);
const CHALK: Paint = Paint::new(look::PAINT, [232, 228, 214]).with([8, 0, 0]).aged(0.0);
const SLATE: Paint = Paint::new(look::PAINT, [40, 44, 46]).with([20, 0, 0]).aged(0.3);
const COCONUT: Paint = Paint::new(look::PAINT, [108, 142, 62]).with([70, 0, 0]).aged(0.2);

/// The colours of cloth: what lies on sunbeds, and the two that umbrellas and towels have.
const CUSHIONS: [[u8; 3]; 6] = [[232, 228, 216], [52, 104, 150], [214, 120, 48], [44, 130, 120], [196, 60, 52], [226, 190, 96]];
const CLOTHS: [[[u8; 3]; 2]; 6] = [
    [[196, 48, 38], [236, 230, 214]],
    [[38, 92, 150], [236, 230, 214]],
    [[232, 142, 40], [236, 200, 90]],
    [[32, 120, 104], [232, 226, 206]],
    [[230, 226, 214], [230, 226, 214]],
    [[206, 84, 120], [240, 214, 190]],
];
/// What the tall flag beside surfboards is made of, from its top down.
const WAVES: [[u8; 3]; 3] = [[0, 150, 170], [240, 240, 236], [236, 112, 44]];
const BOARDS: [[u8; 3]; 8] = [[236, 232, 220], [232, 198, 70], [60, 150, 170], [214, 86, 60], [240, 240, 236], [96, 170, 120], [226, 132, 160], [46, 70, 110]];

/// What a row of sunbeds, or all tables of a bar, have in common.
struct Style {
    /// Umbrellas of grass on a pole of wood, and sunbeds of wood below them. Otherwise both are
    /// what one buys in a shop.
    grass: bool,
    cloth: [Paint; 2],
    cushion: Paint,
    /// By how many degrees the backs of the sunbeds are raised.
    back: f32,
}

impl Style {
    fn of(camp: &Camp) -> Self {
        let mut dice = Dice::new(camp.seed);
        let cloth = dice.pick(&CLOTHS).map(|it| Paint::new(look::CLOTH, it).aged(0.2));
        Self {
            grass: dice.chance(0.35),
            cloth,
            cushion: Paint::new(look::CLOTH, dice.pick(&CUSHIONS)).aged(0.2),
            back: dice.pick(&[26.0, 34.0, 42.0]),
        }
    }
}

impl Camp {
    /// By how much a towel is turned away from the sea, clockwise seen from above.
    fn turn(&self) -> f32 {
        Dice::new(self.seed).fork(7).range(-0.35, 0.35) + self.dice().fork(7).range(-0.25, 0.25)
    }

    /// How many chairs stand at a table: to its left, to its right, and behind it.
    fn chairs(&self) -> usize {
        2 + self.dice().fork(3).below(2)
    }

    /// How high the deck of a bar lies above its foot: level with the sand behind it.
    fn deck(&self) -> f32 {
        self.sand(DECK[1]) + 0.06
    }

    /// Where people can be at it: on its sunbeds, chairs and stools, and on their feet where
    /// somebody has something to do.
    pub fn rests(&self) -> Vec<Rest> {
        let flat = |x: f32, z: f32| right_of(self.inland) * x + self.inland * z;
        let rest = |lounge: Lounge, [x, z]: [f32; 2], facing: [f32; 2], aside: [f32; 2]| Rest {
            lounge,
            place: self.world(vec3(x, self.sand(z), z)),
            facing: flat(facing[0], facing[1]).normalize_or(-self.inland),
            aside: flat(aside[0], aside[1]),
            steep: 0.0,
        };
        let lies = |it: Rest| Rest { steep: self.steep, ..it };
        let level = |it: Rest, high: f32| Rest { place: it.place.with_y(self.foot.y + high), ..it };
        match self.kind {
            CampKind::Sunbeds => {
                let back = Style::of(self).back;
                [-1.0, 1.0].map(|side| lies(rest(Lounge::Sunbed { back }, [side * BESIDE, HINGE - SEATED], [0.0, -1.0], [side * 0.82, -0.25]))).to_vec()
            }
            CampKind::Towel => {
                let (sin, cos) = self.turn().sin_cos();
                vec![lies(rest(Lounge::Towel, [0.0, 0.0], [-sin, -cos], [0.75 * cos, -0.75 * sin]))]
            }
            CampKind::Table => {
                let seats = [([-SEAT, 0.0], [1.0, 0.0]), ([SEAT, 0.0], [-1.0, 0.0]), ([0.0, SEAT], [0.0, -1.0])];
                let chair = |&(at, facing): &([f32; 2], [f32; 2])| {
                    rest(Lounge::Chair { table: true }, at, facing, [0.62 * facing[1] - 0.3 * facing[0], -0.62 * facing[0] - 0.3 * facing[1]])
                };
                seats[..self.chairs()].iter().map(chair).collect()
            }
            CampKind::Bar => {
                let stools = [-1.2, -0.4, 0.4, 1.2].map(|x| rest(Lounge::Stool, [x, STOOLS], [0.0, 1.0], [0.0, -0.55]));
                let serves = rest(Lounge::Stands, [0.35, BAR[2] + 0.62], [0.0, -1.0], [0.0, 0.0]);
                stools.into_iter().chain([serves]).map(|it| level(it, self.deck())).collect()
            }
            CampKind::Stand => {
                let sells = rest(Lounge::Stands, [-0.2, 0.75], [0.0, -1.0], [0.0, 0.0]);
                let sits = rest(Lounge::Chair { table: false }, [1.45, 0.35], [-0.3, -1.0], [0.0, -0.6]);
                vec![sells, sits]
            }
            CampKind::Boards => vec![rest(Lounge::Chair { table: false }, [-2.3, 0.1], [0.25, -1.0], [0.0, -0.6])],
            CampKind::Guard => vec![level(rest(Lounge::Tower, [0.0, 0.0], [0.0, -1.0], [0.0, -1.0]), 0.0)],
            CampKind::Net => {
                vec![rest(Lounge::Stands, [-5.6, -0.5], [0.3, 1.0], [0.0, 0.0]), rest(Lounge::Stands, [-5.4, 0.45], [-0.2, -1.0], [0.0, 0.0])]
            }
            CampKind::Boat => vec![rest(Lounge::Stands, [2.5, -0.6], [-0.4, -1.0], [0.0, 0.0])],
            CampKind::Board | CampKind::Flag => Vec::new(),
        }
    }
}

/// A slab whose upper side has these corners in a row, and which is so thick below that.
fn slab(kit: &mut Kit<'_>, top: [Vec3; 4], thick: f32, paint: Paint) {
    let up = (top[1] - top[0]).cross(top[3] - top[0]).normalize_or(Vec3::Y);
    let up = if up.y < 0.0 { -up } else { up };
    let below = top.map(|it| it - up * thick);
    kit.face(top, up, 1.0, paint);
    kit.face(below, -up, 0.5, paint);
    let middle = top.iter().sum::<Vec3>() / 4.0;
    for side in 0..4 {
        let next = (side + 1) % 4;
        kit.face([top[side], top[next], below[next], below[side]], 0.5 * (top[side] + top[next]) - middle, 0.8, paint);
    }
}

/// A ball, as round as it has to be.
fn ball(kit: &mut Kit<'_>, middle: Vec3, radius: f32, paint: Paint) {
    let profile: Vec<(f32, f32)> = (0..=6).map(|it| (PI * it as f32 / 6.0).sin_cos()).map(|(sin, cos)| (radius * sin, -radius * cos)).collect();
    kit.lathe(middle, &profile, kit.sides(10), paint);
}

/// A sunbed whose middle stands there, with its head inland and its back raised as the row
/// has it. It is built level, and laid on the sand afterwards.
fn sunbed(kit: &mut Kit<'_>, at: Vec3, style: &Style) {
    let frame = if style.grass { TEAK } else { PLASTIC };
    let (half, long) = (0.5 * BED.x, 0.5 * BED.y);
    let bed = at.y + SUNBED - 0.06;
    let (sin, cos) = style.back.to_radians().sin_cos();
    let reach = long - HINGE;
    // From the hinge up along the back, and above it.
    let raised = |x: f32, along: f32, above: f32| at.with_y(bed) + vec3(x, along * sin + above * cos, HINGE + along * cos - above * sin);
    kit.block_shaded(at.with_y(bed - 0.045) + vec3(-half, 0.0, -long), at.with_y(bed) + vec3(half, 0.0, long), frame, [0.6, 1.0], true);
    slab(kit, [raised(-half, 0.0, 0.04), raised(half, 0.0, 0.04), raised(half, reach, 0.04), raised(-half, reach, 0.04)], 0.04, frame);
    let soft = half - 0.03;
    kit.block_shaded(at.with_y(bed) + vec3(-soft, 0.0, 0.03 - long), at.with_y(bed + 0.06) + vec3(soft, 0.0, HINGE), style.cushion, [0.9, 1.0], false);
    slab(kit, [raised(-soft, 0.0, 0.10), raised(soft, 0.0, 0.10), raised(soft, reach - 0.03, 0.10), raised(-soft, reach - 0.03, 0.10)], 0.06, style.cushion);
    kit.solid(at + vec3(-half, -0.2, -long), at + vec3(half, SUNBED, long), true);
    if !kit.sees(0.5) {
        return;
    }
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let foot = at + vec3(x * (half - 0.05), -0.4, z * (long - 0.12));
        kit.post(foot, vec3(0.05, bed - 0.045 - foot.y, 0.05), frame);
    }
    // What holds the back up.
    let below = raised(0.0, 0.66 * reach, 0.0);
    kit.beam(below, vec3(at.x, bed, below.z + 0.1), 0.42, 0.03, frame);
}

/// An umbrella whose pole stands there and whose rim is so far from it: a roof of grass, or
/// cloth in two colours.
fn umbrella(kit: &mut Kit<'_>, foot: Vec3, reach: f32, style: &Style) {
    let (low, top) = (2.04, if style.grass { 2.86 } else { 2.52 });
    kit.solid(foot + vec3(-0.05, -0.3, -0.05), foot + vec3(0.05, low, 0.05), true);
    let sides = kit.sides(8);
    if style.grass {
        kit.tube(&[foot - Vec3::Y * 0.5, foot + Vec3::Y * (top - 0.1)], &[0.05, 0.04], sides, DRIFTWOOD);
        let round = kit.round(18);
        // A thick coat of grass that hangs over its rim, and the dark under it.
        kit.lathe(foot, &[(reach, low - 0.10), (reach + 0.02, low), (0.62 * reach, low + 0.42 * (top - low)), (0.07, top - 0.06), (0.0, top)], round, THATCH);
        kit.lathe(foot, &[(0.06, top - 0.20), (reach - 0.03, low - 0.08)], round, THATCH.shaded(0.55));
        if kit.near() {
            for rib in 0..8 {
                let out = Vec2::from_angle(rib as f32 / 8.0 * TAU) * (reach - 0.12);
                kit.little().tube(&[foot + vec3(out.x, low - 0.03, out.y), foot + Vec3::Y * (top - 0.26)], &[0.016], 4, BAMBOO);
            }
        }
        return;
    }
    kit.tube(&[foot - Vec3::Y * 0.5, foot + Vec3::Y * (top + 0.05)], &[0.02], sides, STEEL);
    if !kit.sees(0.25) {
        // From afar it is a cone.
        let cloth = Paint { colour: [0, 1, 2].map(|it| ((u16::from(style.cloth[0].colour[it]) + u16::from(style.cloth[1].colour[it])) / 2) as u8), ..style.cloth[0] };
        return kit.lathe(foot, &[(reach, low), (0.0, top)], 8, cloth);
    }
    let fields = 8;
    let at = |angle: f32, share: f32| {
        // Cloth hangs through between its ribs.
        let rib = (angle * fields as f32 / TAU).fract() - 0.5;
        let sag = 0.06 * share * (1.0 - 4.0 * rib * rib);
        let out = Vec2::from_angle(angle) * reach * share * (1.0 - 0.05 * share * (1.0 - 4.0 * rib * rib));
        foot + vec3(out.x, top - (top - low) * share.powf(1.3) - sag, out.y)
    };
    let parts = if kit.near() { 3 } else { 1 };
    for field in 0..fields {
        let paint = style.cloth[field % 2];
        let from = field as f32 / fields as f32 * TAU;
        let wide = TAU / fields as f32 * 0.9999;
        let cloth = |u: f32, v: f32| at(from + wide * u, 0.02 + 0.98 * v);
        kit.surface([parts, parts], vec2(0.9, 1.3), &cloth, &|_| Vec3::Y, 1.0, paint);
        // The strip that hangs down all around.
        let hem = |u: f32, v: f32| cloth(u, 1.0) - Vec3::Y * 0.13 * v;
        // Between the ribs it swings, at them it is held.
        kit.hanging(foot.y + low - 0.06).surface([parts, 1], vec2(0.9, 0.13), &hem, &|it| (it - foot).with_y(0.0), 0.9, paint.shaded(0.94));
        if kit.near() {
            let rib = Vec2::from_angle(from) * reach * 0.98;
            let mut kit = kit.little();
            kit.tube(&[foot + vec3(rib.x, low, rib.y), foot + Vec3::Y * (top - 0.02)], &[0.005], 4, STEEL);
            kit.tube(&[foot + vec3(0.5 * rib.x, low + 0.27, 0.5 * rib.y), foot + Vec3::Y * (low - 0.14)], &[0.004], 4, STEEL);
        }
    }
}

/// A young coconut with its top cut off and a straw in it, or a whole one.
fn coconut(kit: &mut Kit<'_>, foot: Vec3, open: bool) {
    kit.lathe(foot, &[(0.0, 0.0), (0.07, 0.01), (0.105, 0.08), (0.10, 0.15), (0.06, 0.19), (0.0, if open { 0.19 } else { 0.21 })], kit.sides(10), COCONUT);
    if open && kit.near() {
        kit.lathe(foot + Vec3::Y * 0.19, &[(0.058, 0.0), (0.0, 0.002)], 10, CHALK);
        kit.tube(&[foot + vec3(0.01, 0.17, 0.0), foot + vec3(0.04, 0.31, 0.02)], &[0.004], 4, RED);
    }
}

/// A bottle that stands there.
fn bottle(kit: &mut Kit<'_>, foot: Vec3, colour: [u8; 3]) {
    let glass = Paint::new(look::PAINT, colour).with([230, 0, 0]).aged(0.0);
    kit.lathe(foot, &[(0.0, 0.0), (0.031, 0.0), (0.031, 0.13), (0.013, 0.19), (0.013, 0.235), (0.0, 0.236)], 8, glass);
}

/// A board that somebody has written on with chalk, between two posts or against something.
fn sign(kit: &mut Kit<'_>, middle: Vec3, [wide, high]: [f32; 2], lines: &[&str]) {
    kit.block_shaded(middle - vec3(0.5 * wide, 0.5 * high, 0.012), middle + vec3(0.5 * wide, 0.5 * high, 0.012), SLATE, [0.9, 1.0], true);
    if !kit.sees(0.25) {
        return;
    }
    let row = high / lines.len() as f32;
    for (index, line) in lines.iter().enumerate() {
        let foot = middle.y + 0.5 * high - (index as f32 + 0.78) * row;
        kit.little().centred(Hand::Brush, line, [0.72 * row, 0.9 * wide], &|it| vec3(middle.x + it.x, foot + it.y, middle.z - 0.0125), Vec3::NEG_Z, CHALK);
    }
}

/// A surfboard that stands on its tail there and leans `back` radians away from the sea, so
/// long and in that colour.
pub(crate) fn surfboard(kit: &mut Kit<'_>, tail: Vec3, back: f32, long: f32, colour: [u8; 3]) {
    let (sin, cos) = back.sin_cos();
    let (up, out) = (vec3(0.0, cos, sin), vec3(0.0, sin, -cos));
    let paint = Paint::new(look::PAINT, colour).with([150, 0, 0]).aged(0.15);
    let wide = 0.25 * long.min(2.2) / 2.0 + 0.13;
    let shape = move |u: f32, v: f32, side: f32| {
        let half = wide * (PI * (0.06 + 0.94 * v)).sin().max(0.0).powf(0.55);
        let across = 2.0 * u - 1.0;
        // Thick in its middle, and its nose bends away from the water.
        let thick = 0.032 * (1.0 - across * across) * (4.0 * (PI * v).sin()).min(1.0);
        tail + up * (long * v) + Vec3::X * (half * across) + out * (side * thick - 0.05 * long * v * v * v)
    };
    let parts = if kit.near() { [4, 8] } else { [2, 4] };
    kit.surface(parts, vec2(2.0 * wide, long), &|u, v| shape(u, v, 1.0), &|_| out, 1.0, paint);
    kit.surface(parts, vec2(2.0 * wide, long), &|u, v| shape(u, v, -1.0), &|_| -out, 0.8, paint.shaded(0.92));
    if kit.near() {
        // A stripe down its middle, as most have.
        let stripe = Paint { colour: BOARDS[(usize::from(colour[0]) + 3) % BOARDS.len()], ..paint };
        kit.little().surface([1, 6], vec2(0.05, long), &|u, v| shape(0.5 + 0.07 * (u - 0.5), 0.08 + 0.84 * v, 1.0) + out * 0.002, &|_| out, 1.0, stripe);
    }
}

/// Puts a prop there that leans forward by so many radians, solid where it is.
fn leant(kit: &mut Kit<'_>, prop: Prop, place: Vec3, turn: f32, forward: f32) {
    let own = kit.at(place, turn);
    let [origin, right, into] = [Vec3::ZERO, Vec3::X, Vec3::Z].map(|it| own.world(it));
    let ahead = into - origin;
    let now = Mat4::from_translation(origin) * Mat4::from_mat3(Mat3::from_cols(Vec3::Y.cross(ahead), Vec3::Y * (right - origin).length(), ahead)) * Mat4::from_rotation_x(forward);
    if kit.takes_solids() {
        for &[low, high] in &prop.shape().firm {
            let corner = |x: f32, y: f32, z: f32| now.transform_point3(vec3(x, y, z));
            let around = |y| [corner(low.x, y, low.z), corner(high.x, y, low.z), corner(high.x, y, high.z), corner(low.x, y, high.z)];
            let ([a, b, c, d], [e, f, g, h]) = (around(high.y), around(low.y));
            kit.mesh.firm.push(Firm { places: [a, b, c, d, e, f, g, h], soft: true });
        }
    }
    if kit.sees(prop.size().max_element()) {
        kit.mesh.props.push(Placed { prop, now, before: now, open: 1.0, dye: None });
    }
}

impl Kit<'_> {
    /// Builds what stands at a place on a beach.
    pub(crate) fn camp(&mut self, camp: &Camp) {
        // What is small throws no shadow from afar, and only stops somebody where it says so.
        let mut kit = if self.detail >= Detail::Far { self.little() } else { self.at(Vec3::ZERO, 0.0) };
        let kit = &mut kit;
        let mut dice = camp.dice();
        match camp.kind {
            CampKind::Sunbeds => {
                let style = Style::of(camp);
                let (corners, firm) = (kit.mesh.corners.len(), kit.mesh.firm.len());
                for side in [-1.0, 1.0] {
                    sunbed(kit, vec3(side * BESIDE, 0.0, 0.0), &style);
                }
                // They lie as the sand does, with their feet towards the sea.
                let laid = |at: Vec3| at + Vec3::Y * camp.sand(vec2(at.x - camp.foot.x, at.z - camp.foot.z).dot(camp.inland));
                kit.mesh.corners[corners..].iter_mut().for_each(|it| it.position = laid(it.position.into()).into());
                kit.mesh.firm[firm..].iter_mut().for_each(|it| it.places = it.places.map(laid));
                umbrella(kit, vec3(0.0, camp.sand(0.86), 0.86), 1.5, &style);
                if kit.near() && dice.chance(0.6) {
                    // A small table between them, with something to drink.
                    kit.little().post(vec3(0.0, camp.sand(-0.2) - 0.1, -0.2), vec3(0.34, 0.42, 0.34), if style.grass { TEAK } else { PLASTIC });
                    coconut(&mut kit.little(), vec3(0.05, camp.sand(-0.2) + 0.32, -0.22), true);
                }
            }
            CampKind::Towel => towel(kit, camp, &mut dice),
            CampKind::Table => table(kit, camp, &mut dice),
            CampKind::Bar => bar(kit, camp, &mut dice),
            CampKind::Stand => stand(kit, camp, &mut dice),
            CampKind::Boards => rack(kit, camp, &mut dice),
            CampKind::Board => {
                let colour = dice.pick(&BOARDS);
                surfboard(&mut kit.at(Vec3::ZERO, dice.range(-0.5, 0.5)), vec3(0.0, -0.28, 0.0), dice.range(0.03, 0.14), dice.range(1.8, 2.3), colour);
                kit.solid(vec3(-0.25, 0.0, -0.06), vec3(0.25, 1.6, 0.2), true);
            }
            CampKind::Guard => guard(kit, camp),
            CampKind::Flag => {
                kit.tube(&[vec3(0.0, -0.4, 0.0), vec3(0.0, 3.2, 0.0)], &[0.022, 0.016], kit.sides(6), PLASTIC);
                kit.solid(vec3(-0.04, 0.0, -0.04), vec3(0.04, 2.0, 0.04), true);
                // Red over yellow: somebody watches whoever swims between two of them.
                kit.flies(Vec3::Y * 3.16, [0.9, 0.76], &[RED, YELLOW].map(|it| Paint { look: look::CLOTH, extra: [0; 3], ..it }));
            }
            CampKind::Net => {
                kit.net(4.75, 1.45, 2.43);
                kit.solid(vec3(-4.82, 0.0, -0.07), vec3(-4.68, 2.4, 0.07), true);
                kit.solid(vec3(4.68, 0.0, -0.07), vec3(4.82, 2.4, 0.07), true);
                if kit.sees(0.3) {
                    // A rope in the sand around the field.
                    let (half, deep) = (4.5, 2.7);
                    let line = |from: [f32; 2], to: [f32; 2]| [from, to].map(|[x, z]| vec3(x, camp.sand(z) + 0.02, z));
                    for [from, to] in [line([-half, -deep], [half, -deep]), line([half, -deep], [half, deep]), line([half, deep], [-half, deep]), line([-half, deep], [-half, -deep])] {
                        kit.little().tube(&[from, to], &[0.012], 4, ROPE);
                    }
                    ball(&mut kit.little(), vec3(dice.range(-3.0, 3.0), camp.sand(1.6) + 0.105, 1.6), 0.105, PLASTIC);
                }
            }
            CampKind::Boat => {
                // It lies on two logs, as steep as the beach, with its bow to the sea.
                let turn = PI + dice.range(-0.12, 0.12);
                leant(kit, Prop::Jukung, vec3(0.0, 0.34, 0.0), turn, camp.steep.atan());
                if kit.sees(0.3) {
                    for along in [-1.5, 1.4] {
                        let at = vec3(0.0, camp.sand(along) + 0.05, along);
                        kit.little().tube(&[at - Vec3::X * 0.75, at + Vec3::X * 0.75], &[0.08], 7, DRIFTWOOD);
                    }
                }
                if dice.chance(0.35) {
                    kit.prop(Prop::FishCrates, vec3(2.3, camp.sand(1.6), 1.6), dice.range(0.0, TAU));
                }
            }
        }
    }
}

/// A towel with what somebody has brought along.
fn towel(kit: &mut Kit<'_>, camp: &Camp, dice: &mut Dice) {
    if !kit.sees(0.5) {
        return;
    }
    let turn = camp.turn();
    let colours = dice.pick(&CLOTHS);
    let cloth = Paint::new(look::CLOTH, colours[0]).with([if dice.chance(0.6) { 2 } else { 0 }, 0, 0]).aged(0.1);
    let (sin, cos) = turn.sin_cos();
    // Where a place on the towel lies on the sand: to its right, and towards its head.
    let lies = |x: f32, z: f32, above: f32| {
        let (x, z) = (x * cos + z * sin, z * cos - x * sin);
        vec3(x, camp.sand(z) + above, z)
    };
    let (half, long) = (0.44, 0.93);
    let mut kit = kit.little();
    kit.face([lies(-half, -long, 0.012), lies(half, -long, 0.012), lies(half, long, 0.012), lies(-half, long, 0.012)], Vec3::Y, 1.0, cloth);
    if !kit.near() {
        return;
    }
    let side = dice.sign();
    let bag = lies(side * 0.62, 0.72, 0.0);
    kit.prop(dice.pick(&[Prop::Bag, Prop::Rucksack, Prop::Bag]), bag, turn + dice.range(-0.8, 0.8));
    // Sandals where they came off, and something to drink.
    for (foot, aside) in [(0.0, 0.0), (0.13, 0.04)] {
        let at = lies(-side * (0.56 + aside), -0.55 + foot, 0.0);
        kit.at(at, turn + 0.2).block(vec3(-0.045, 0.0, -0.12), vec3(0.045, 0.018, 0.12), Paint { colour: colours[1], ..RED });
    }
    if dice.chance(0.5) {
        bottle(&mut kit, lies(side * 0.55, 0.2, 0.0), [70, 150, 190]);
    }
    if dice.chance(0.12) {
        kit.prop(Prop::Boombox, lies(-side * 0.6, 0.6, 0.0), turn + PI);
    }
}

/// A plastic table under an umbrella, with chairs around it and something on it.
fn table(kit: &mut Kit<'_>, camp: &Camp, dice: &mut Dice) {
    let style = Style::of(camp);
    let cloth = Style { grass: false, ..style };
    umbrella(kit, Vec3::ZERO, 1.4, &cloth);
    let top = if dice.chance(0.5) { PLASTIC } else { TEAK };
    kit.post(vec3(0.0, TABLE - 0.035, 0.0), vec3(0.8, 0.035, 0.8), top);
    kit.solid(vec3(-0.4, 0.0, -0.4), vec3(0.4, TABLE, 0.4), true);
    if kit.sees(0.4) {
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let foot = vec3(0.34 * x, camp.sand(0.34 * z) - 0.3, 0.34 * z);
            kit.post(foot, vec3(0.04, TABLE - 0.035 - foot.y, 0.04), top);
        }
    }
    let dye = dice.pick(&[None, None, Some([186, 44, 40]), Some([44, 96, 160]), Some([40, 124, 86])]);
    let seats = [(vec3(-SEAT, 0.0, 0.0), FRAC_PI_2), (vec3(SEAT, 0.0, 0.0), -FRAC_PI_2), (vec3(0.0, 0.0, SEAT), PI)];
    for &(at, turn) in &seats[..camp.chairs()] {
        kit.prop_there(Prop::PlasticChair, at.with_y(camp.sand(at.z) - 0.01), turn, 1.0, dye.map(Dye::Colour));
    }
    if kit.near() {
        let mut kit = kit.little();
        coconut(&mut kit, vec3(-0.2, TABLE, 0.12), true);
        coconut(&mut kit, vec3(0.22, TABLE, -0.05), true);
        bottle(&mut kit, vec3(0.05, TABLE, 0.26), [60, 110, 60]);
    }
}

/// A bar under a roof of grass: a counter with stools on the side of the sea, and shelves
/// behind whoever serves. It stands on a deck that is level with the sand behind it, and
/// steps lead up to that from the sea.
fn bar(kit: &mut Kit<'_>, camp: &Camp, dice: &mut Dice) {
    let [half, front, back] = BAR;
    let [near, far] = DECK;
    let (floor, wide) = (camp.deck(), half + 1.0);
    kit.block_shaded(vec3(-wide, floor - 0.08, near), vec3(wide, floor, far), TEAK.shaded(0.9), [0.5, 1.0], true);
    kit.solid(vec3(-wide, camp.sand(near) - 0.3, near), vec3(wide, floor, far), true);
    if kit.sees(0.4) {
        for x in [-1.0, 0.0, 1.0] {
            for z in [near + 0.12, 0.5 * (near + far)] {
                let foot = vec3(x * (wide - 0.12), camp.sand(z) - 0.4, z);
                kit.post(foot, vec3(0.12, floor - 0.08 - foot.y, 0.12), DRIFTWOOD);
            }
        }
    }
    let drop = floor - camp.sand(near);
    let steps = (drop / 0.19).ceil().max(1.0);
    for step in 1..steps as usize {
        let (high, z) = (floor - drop * step as f32 / steps, near - 0.3 * step as f32);
        kit.block_shaded(vec3(-0.9, high - 0.05, z), vec3(0.9, high, z + 0.3), TEAK, [0.6, 1.0], true);
        kit.solid(vec3(-0.9, camp.sand(z) - 0.3, z), vec3(0.9, high, z + 0.3), true);
    }
    let top = floor + COUNTER;
    kit.block(vec3(-half, floor, front + 0.06), vec3(half, top - 0.05, back - 0.04), BAMBOO);
    kit.block_shaded(vec3(-half - 0.1, top - 0.05, front), vec3(half + 0.1, top, back), TEAK, [0.9, 1.0], true);
    kit.solid(vec3(-half, floor, front), vec3(half, top, back), true);
    let (eaves, deep) = (floor + 2.42, far - 0.4);
    for (x, z) in [(-1.0, front - 0.25), (1.0, front - 0.25), (1.0, deep), (-1.0, deep)] {
        let foot = vec3(x * (half + 0.3), floor, z);
        kit.tube(&[foot, foot.with_y(eaves + 0.1)], &[0.07], kit.sides(8), DRIFTWOOD);
        kit.solid(foot - vec3(0.08, 0.0, 0.08), foot.with_y(eaves) + vec3(0.08, 0.0, 0.08), true);
    }
    kit.hip(&Roof {
        middle: vec2(0.0, 0.5 * (near + far)),
        half: vec2(wide + 0.45, 0.5 * (far - near) + 0.45),
        eaves,
        rise: 1.25,
        cover: THATCH,
        thick: 0.22,
        under: Under::Rafters(BAMBOO),
        board: DRIFTWOOD,
        ridge: THATCH.shaded(0.8),
        crown: None,
    });
    // Two bulbs under the eaves, which burn from dusk on.
    for x in [-0.9, 0.9] {
        let at = vec3(x, eaves - 0.32, front - 0.1);
        kit.lamp(at, vec3(1.0, 0.70, 0.40) * 3.2, 7.5);
        if kit.sees(0.3) {
            let mut kit = kit.little();
            kit.tube(&[at.with_y(eaves + 0.05), at + Vec3::Y * 0.1], &[0.004], 4, SLATE);
            kit.lathe(at - Vec3::Y * 0.02, &[(0.0, 0.0), (0.035, 0.03), (0.04, 0.07), (0.018, 0.12)], 8, Paint::new(look::LAMP, [255, 214, 150]));
        }
    }
    let words = dice.pick(&[["SUNSET", "BAR"], ["COLD", "DRINKS"], ["WARUNG", "PANTAI"], ["KELAPA", "MUDA"]]);
    sign(kit, vec3(0.0, eaves - 0.5, near - 0.4), [1.5, 0.5], &words);
    for x in [-1.2, -0.4, 0.4, 1.2] {
        stool(kit, vec3(x, floor, STOOLS));
    }
    // Shelves with bottles behind whoever serves.
    let wall = deep - 0.1;
    kit.block(vec3(-1.25, floor, wall - 0.3), vec3(1.25, top - 0.25, wall), TEAK.shaded(0.85));
    kit.solid(vec3(-1.25, floor, wall - 0.3), vec3(1.25, top, wall), true);
    if kit.near() {
        let mut kit = kit.little();
        for number in 0..11 {
            let colour = dice.pick(&[[60, 110, 60], [120, 70, 40], [200, 200, 190], [60, 90, 140], [180, 140, 50]]);
            bottle(&mut kit, vec3(-1.1 + 0.22 * number as f32, top - 0.25, wall - 0.15 + dice.range(-0.04, 0.04)), colour);
        }
        for (x, z) in [(-1.1, 0.02), (-0.2, -0.08), (0.75, 0.0)] {
            coconut(&mut kit, vec3(x, top, front + 0.22 + z), true);
        }
        for pile in 0..5 {
            coconut(&mut kit, vec3(1.35 + 0.16 * (pile % 2) as f32, top, front + 0.14 + 0.07 * pile as f32), false);
        }
    }
}

/// A round stool of wood, as high as a bar asks for, with a ring for the feet.
fn stool(kit: &mut Kit<'_>, foot: Vec3) {
    kit.solid(foot + vec3(-0.17, 0.0, -0.17), foot + vec3(0.17, STOOL, 0.17), true);
    if !kit.sees(0.4) {
        return;
    }
    kit.lathe(foot + Vec3::Y * (STOOL - 0.04), &[(0.0, 0.0), (0.17, 0.0), (0.175, 0.03), (0.16, 0.04), (0.0, 0.04)], kit.sides(12), TEAK);
    for leg in 0..4 {
        let out = Vec2::from_angle(FRAC_PI_2 * leg as f32 + 0.785);
        let at = |far: f32, y: f32| foot + vec3(out.x * far, y, out.y * far);
        kit.tube(&[at(0.21, 0.0), at(0.13, STOOL - 0.04)], &[0.02], 5, TEAK.shaded(0.85));
    }
    if kit.near() {
        let ring: Vec<Vec3> = (0..=12).map(|it| Vec2::from_angle(it as f32 / 12.0 * TAU) * 0.185).map(|it| foot + vec3(it.x, STOOL - 0.47, it.y)).collect();
        kit.little().tube(&ring, &[0.011], 4, STEEL);
    }
}

/// Somebody sells young coconuts and cold drinks from a table under an umbrella.
fn stand(kit: &mut Kit<'_>, camp: &Camp, dice: &mut Dice) {
    let style = Style { grass: false, ..Style::of(camp) };
    umbrella(kit, vec3(-0.95, camp.sand(0.5), 0.5), 1.5, &style);
    let (floor, top) = (camp.sand(0.15), camp.sand(0.15) + 0.82);
    kit.block_shaded(vec3(-0.75, top - 0.04, -0.15), vec3(0.75, top, 0.45), TEAK, [0.9, 1.0], true);
    kit.solid(vec3(-0.75, floor - 0.2, -0.15), vec3(0.75, top, 0.45), true);
    if kit.sees(0.4) {
        for (x, z) in [(-0.68, -0.09), (0.68, -0.09), (0.68, 0.39), (-0.68, 0.39)] {
            kit.post(vec3(x, floor - 0.35, z), vec3(0.05, 1.13, 0.05), TEAK.shaded(0.8));
        }
        // What it costs, on a board that leans against the table.
        let mut front = kit.at(vec3(0.1, floor + 0.36, -0.3), 0.0);
        sign(&mut front, Vec3::ZERO, [0.9, 0.56], &["KELAPA MUDA", "15K"]);
    }
    if kit.near() {
        let mut kit = kit.little();
        for nut in 0..9 {
            let (row, column) = (nut / 3, nut % 3);
            let at = vec3(-0.55 + 0.22 * column as f32 + dice.range(-0.02, 0.02), top + 0.17 * (row / 2) as f32, 0.0 + 0.2 * (row % 2) as f32);
            coconut(&mut kit, at, false);
        }
        coconut(&mut kit, vec3(0.3, top, 0.02), true);
        for (x, colour) in [(0.48, [60, 110, 60]), (0.56, [200, 200, 190]), (0.64, [180, 140, 50])] {
            bottle(&mut kit, vec3(x, top, 0.25), colour);
        }
    }
    kit.prop(Prop::PlasticCrate, vec3(0.2, camp.sand(1.1), 1.1), 0.3);
    kit.prop_there(Prop::PlasticChair, vec3(1.45, camp.sand(0.35) - 0.01, 0.35), PI + 0.29, 1.0, Some(Dye::Colour([186, 44, 40])));
}

/// Surfboards for rent: they lean against a rail, and a board says what an hour costs.
fn rack(kit: &mut Kit<'_>, camp: &Camp, dice: &mut Dice) {
    let (half, high) = (1.75, 1.05);
    for side in [-1.0, 1.0] {
        let foot = vec3(side * half, -0.5, 0.0);
        kit.tube(&[foot, foot.with_y(high + 0.06)], &[0.05], kit.sides(7), DRIFTWOOD);
        kit.solid(foot - vec3(0.06, 0.0, 0.06), foot.with_y(high) + vec3(0.06, 0.0, 0.06), true);
    }
    kit.tube(&[vec3(-half - 0.1, high, 0.0), vec3(half + 0.1, high, 0.0)], &[0.035], kit.sides(7), BAMBOO);
    kit.solid(vec3(-half, 0.0, -0.45), vec3(half, high, 0.1), true);
    let count = 5 + dice.below(3);
    for board in 0..count {
        let x = -half + 0.3 + (2.0 * half - 0.6) * board as f32 / (count - 1) as f32;
        let long = dice.range(1.85, 2.5);
        // Its tail stands in the sand in front of the rail, and it leans back against that.
        let back = (0.42 / high).atan() + dice.range(-0.02, 0.02);
        surfboard(kit, vec3(x, camp.sand(-0.42) - 0.12, -0.42), back, long, dice.pick(&BOARDS));
    }
    // A tall flag behind it, which one sees from far along the beach and above all umbrellas.
    let pole = vec3(0.0, 0.0, 0.55);
    kit.tube(&[pole - Vec3::Y * 0.4, pole + Vec3::Y * 5.2], &[0.030, 0.016], kit.sides(6), PLASTIC);
    kit.solid(pole - vec3(0.04, 0.0, 0.04), pole + vec3(0.04, 2.0, 0.04), true);
    kit.flies(pole + Vec3::Y * 5.16, [0.9, 2.6], &WAVES.map(|it| Paint::new(look::CLOTH, it)));
    if kit.sees(0.4) {
        let post = vec3(half + 0.75, 0.0, -0.1);
        kit.post(post - Vec3::Y * 0.4, vec3(0.05, 1.5, 0.05), DRIFTWOOD);
        sign(kit, post + vec3(0.0, 1.32, -0.04), [0.8, 0.5], &["BOARDS", "50K"]);
    }
    kit.prop_there(Prop::PlasticChair, vec3(-2.3, camp.sand(0.1) - 0.01, 0.1), PI - 0.24, 1.0, Some(Dye::Colour([44, 96, 160])));
}

/// The high chair of a lifeguard: white and red, with a ring that floats on its side.
fn guard(kit: &mut Kit<'_>, camp: &Camp) {
    let seat = TOWER;
    kit.solid(vec3(-0.6, 0.0, -0.65), vec3(0.6, seat, 0.65), true);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let foot = vec3(0.58 * x, camp.sand(0.66 * z) - 0.4, 0.66 * z);
        kit.tube(&[foot, vec3(0.36 * x, seat - 0.03, 0.30 * z)], &[0.035], kit.sides(6), PLASTIC);
    }
    kit.block_shaded(vec3(-0.40, seat - 0.05, -0.34), vec3(0.40, seat, 0.34), PLASTIC, [0.8, 1.0], true);
    // Its back, and a board for the feet.
    slab(kit, [vec3(-0.40, seat, 0.30), vec3(0.40, seat, 0.30), vec3(0.40, seat + 0.62, 0.42), vec3(-0.40, seat + 0.62, 0.42)], 0.04, RED);
    kit.block_shaded(vec3(-0.46, seat - 0.50, -0.40), vec3(0.46, seat - 0.47, -0.08), RED, [0.8, 1.0], true);
    if kit.sees(0.3) {
        for rung in 1..4 {
            let share = rung as f32 / 4.6;
            let (x, y, z) = (0.58 - 0.22 * share, (seat - 0.03) * share, -0.66 + 0.36 * share);
            kit.little().tube(&[vec3(-x, y, z), vec3(x, y, z)], &[0.022], 5, PLASTIC);
        }
        for arm in [-1.0, 1.0] {
            kit.little().tube(&[vec3(0.40 * arm, seat, 0.30), vec3(0.40 * arm, seat + 0.24, 0.26), vec3(0.40 * arm, seat + 0.24, -0.30)], &[0.02], 5, PLASTIC);
        }
    }
    kit.prop(Prop::LifeRing, vec3(0.52, 0.55, 0.0), FRAC_PI_2);
}
