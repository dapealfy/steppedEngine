//! The night club, in axes of its own: x to the right as seen from the street, y up,
//! and z away from it. scripts/club builds it in Blender, and leaves a list of what is
//! solid in it, and of what else the game has to know. A town only has its walls and
//! roofs, for shadows and for whoever is far away. Up close studio-render draws all of
//! it, around these: they lie a little inside of whatever it draws.

use std::f32::consts::TAU;
use std::sync::LazyLock;

use glam::{Mat4, Vec2, Vec3, Vec4, vec2, vec3};
use serde::Deserialize;

use crate::Lot;
use crate::mesh::{Firm, Kit, Paint, look};

/// How far its walls lie inside of what is drawn up close, in metres.
const INSET: f32 = 0.02;
/// How much further a side lies inside for every body that it yields to in its plane.
const YIELDS: f32 = 0.002;

/// Its rooms, by the numbers that scripts/club/pieces.py gives them.
pub const ROOMS: usize = 11;
/// The street, the garden, the roof terrace and the outer walls are all outside.
pub const OUTSIDE: [usize; 4] = [0, 1, 9, 10];
const GARDEN: usize = 1;
const ROOF: usize = 9;
/// The dance hall and the cinema.
pub const HALL: usize = 5;
pub const CINEMA: usize = 7;

/// A body that nobody gets through.
#[derive(Clone, Debug, PartialEq)]
pub struct Solid {
    /// Four corners around its upper side, and the four below them.
    pub places: [Vec3; 8],
    /// What it looks like from far away, if one can see it from there.
    paint: Option<Paint>,
    /// It is too small to be in the way of a camera.
    pub soft: bool,
    /// For its sides at the low and the high end of x, y and z: how many bodies of another
    /// colour it yields to there, see [`layered`].
    behind: [[u8; 2]; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub at: Vec3,
    /// Linear.
    pub colour: Vec3,
    /// In watts, as Blender counts them.
    pub power: f32,
    pub room: u8,
    /// Which way it shines, and the cosine of how far to the side, unless it does all around.
    pub way: Option<(Vec3, f32)>,
}

/// Where the picture of a projector goes through the air.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    pub at: Vec3,
    pub to: Vec3,
    pub wide: f32,
    pub high: f32,
}

/// Where somebody stands, sits, works or dances.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub at: Vec3,
    /// Which way they look, in radians: 0 is away from the street, and more is to the right.
    pub turn: f32,
    pub what: String,
    pub room: u8,
    /// How far to both sides they go for their work, how much of a sofa's back is beside
    /// them, or how high the railing is that they lean on, in metres.
    pub reach: f32,
    /// Where their left and their right arm can rest beside a seat: how far from its
    /// middle, and how high above it.
    pub arms: [Option<Vec2>; 2],
    /// The top of the back at their left and their right: how high it is above the seat,
    /// and how far behind its middle.
    pub back: [Option<Vec2>; 2],
}

/// From where a room is seen in what mirrors it, and the box that its walls make.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sight {
    pub eye: Vec3,
    pub low: Vec3,
    pub high: Vec3,
}

/// Glass in which people see themselves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mirror {
    pub room: u8,
    pub middle: Vec3,
    /// Points out of it, and is level.
    pub faces: Vec3,
    pub wide: f32,
    pub high: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub solids: Vec<Solid>,
    pub lamps: Vec<Lamp>,
    /// The foot of each palm in the garden, and how large it is.
    pub palms: Vec<(Vec3, f32)>,
    /// The moving lamps above the dance floor.
    pub heads: Vec<Vec3>,
    pub beams: Vec<Beam>,
    pub places: Vec<Place>,
    pub gates: Vec<Gate>,
    pub spaces: Vec<Space>,
    /// One for each room.
    pub views: Vec<Sight>,
    pub mirrors: Vec<Mirror>,
}

/// An opening that shows one room to those in another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gate {
    pub rooms: [u8; 2],
    pub places: [Vec3; 4],
}

/// How far a room reaches that has walls all around. Whatever lies in none of them is outside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    pub room: u8,
    pub low: Vec3,
    pub high: Vec3,
}

/// Where a club stands: the middle of its front, and its axes to the right and inwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub origin: Vec3,
    pub right: Vec3,
    pub into: Vec3,
}

impl Stand {
    pub fn of(lot: &Lot) -> Self {
        let right = lot.right();
        Self {
            origin: vec3(lot.front.x, lot.level, lot.front.y),
            right: vec3(right.x, 0.0, right.y),
            into: vec3(lot.into.x, 0.0, lot.into.y),
        }
    }

    /// From its own axes into the world.
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_cols(self.right.extend(0.0), Vec4::Y, self.into.extend(0.0), self.origin.extend(1.0))
    }

    pub fn own(&self, world: Vec3) -> Vec3 {
        let from = world - self.origin;
        vec3(from.dot(self.right), from.y, from.dot(self.into))
    }

    /// How far a place is outside of its land.
    pub fn away(&self, world: Vec3) -> f32 {
        let own = self.own(world);
        own.distance(own.clamp(vec3(-14.0, 0.0, 0.0), vec3(14.0, 12.0, 44.0)))
    }
}

/// A part of the picture, from -1 to 1 across and up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub low: Vec2,
    pub high: Vec2,
}

impl Part {
    pub const ALL: Self = Self { low: Vec2::NEG_ONE, high: Vec2::ONE };

    pub fn both(self, other: Self) -> Option<Self> {
        let (low, high) = (self.low.max(other.low), self.high.min(other.high));
        low.cmplt(high).all().then_some(Self { low, high })
    }

    pub fn either(self, other: Self) -> Self {
        Self { low: self.low.min(other.low), high: self.high.max(other.high) }
    }

    pub fn holds(self, other: Self) -> bool {
        self.low.cmple(other.low).all() && self.high.cmpge(other.high).all()
    }

    /// Where some places are seen: all of the picture if one of them is behind the camera,
    /// and nothing if all of them are.
    pub fn around(places: &[Vec3], view: &Mat4) -> Option<Self> {
        let (mut low, mut high) = (Vec2::MAX, Vec2::MIN);
        let mut behind = 0;
        for place in places {
            let clip = *view * place.extend(1.0);
            if clip.w < 0.08 {
                behind += 1;
                continue;
            }
            let at = vec2(clip.x, clip.y) / clip.w;
            (low, high) = (low.min(at), high.max(at));
        }
        match behind {
            0 => Some(Self { low, high }),
            _ if behind == places.len() => None,
            _ => Some(Self::ALL),
        }
    }
}

/// The room that a place lies in. Outside of all walls that is the garden, the terrace on
/// the roof, or the street.
pub fn room_of(own: Vec3) -> usize {
    let holds = |it: &&Space| own.cmpge(it.low).all() && own.cmple(it.high).all();
    let outside = || match own {
        _ if own.x.abs() > 14.0 || !(0.0..27.0).contains(&own.z) => 0,
        _ if own.z < 15.0 => GARDEN,
        _ if own.y > 4.5 => ROOF,
        _ => 0,
    };
    plan().spaces.iter().find(holds).map_or_else(outside, |it| usize::from(it.room))
}

/// Where somebody can stand who looks around from a place: on the floor below it, or as
/// close to that as walls and furniture let them. Whoever is in the street stands nowhere.
pub fn standing(eye: Vec3) -> Option<Vec3> {
    // How much room a body needs, how tall it is, and how uneven a floor may be.
    const WIDE: f32 = 0.35;
    const TALL: f32 = 1.85;
    const UNEVEN: f32 = 0.15;
    let room = room_of(eye);
    let levels: &[f32] = match room {
        0 => &[],
        GARDEN => &[0.05],
        _ => &[4.70, 0.30],
    };
    let floor = |at: Vec2, level: f32| {
        let mut floor: Option<f32> = None;
        for solid in &plan().solids {
            let (low, high) = solid.bounds();
            let far = at.distance(at.clamp(vec2(low.x, low.z), vec2(high.x, high.z)));
            if far < WIDE && high.y > level + UNEVEN && low.y < level + TALL {
                return None;
            }
            if far == 0.0 && (high.y - level).abs() < UNEVEN {
                floor = Some(floor.map_or(high.y, |it| it.max(high.y)));
            }
        }
        floor.map(|high| vec3(at.x, high, at.y)).filter(|it| room_of(*it + Vec3::Y) == room)
    };
    let around = |ring: usize| (0..if ring == 0 { 1 } else { 12 }).map(move |step| 0.3 * ring as f32 * Vec2::from_angle(TAU * step as f32 / 12.0));
    let below = levels.iter().filter(|&it| eye.y > it + 0.8);
    below.into_iter().find_map(|&level| (0..12).flat_map(around).find_map(|it| floor(vec2(eye.x, eye.z) + it, level)))
}

/// Outside is one large room.
fn space(room: usize) -> usize {
    if OUTSIDE.contains(&room) { 0 } else { room }
}

/// Which part of the picture shows each room, through all doors and windows between, for
/// an eye in the club's own axes.
pub fn seen_from(eye: Vec3, view: &Mat4) -> [Option<Part>; ROOMS] {
    let plan = plan();
    let mut seen = [None; ROOMS];
    let mut ways = vec![(space(room_of(eye)), Part::ALL, 0)];
    while let Some((room, part, doors)) = ways.pop() {
        if seen[room].is_some_and(|before: Part| before.holds(part)) {
            continue;
        }
        seen[room] = Some(seen[room].map_or(part, |before: Part| before.either(part)));
        if doors == 6 {
            continue;
        }
        for gate in &plan.gates {
            let [a, b] = gate.rooms.map(|it| space(usize::from(it)));
            let next = match room {
                _ if room == a => b,
                _ if room == b => a,
                _ => continue,
            };
            let (low, high) = gate.places.iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), it| (low.min(*it), high.max(*it)));
            // Whoever stands in a door sees both sides of it.
            let shown = if eye.distance(eye.clamp(low, high)) < 0.7 { Some(Part::ALL) } else { Part::around(&gate.places, view) };
            if let Some(part) = shown.and_then(|it| it.both(part)) {
                ways.push((next, part, doors + 1));
            }
        }
    }
    for room in OUTSIDE {
        seen[room] = seen[0];
    }
    seen
}

/// What stands on every plot with a night club.
pub fn plan() -> &'static Plan {
    static PLAN: LazyLock<Plan> = LazyLock::new(|| {
        let made: Made = serde_json::from_slice(include_bytes!("../../../assets/town/club/club.json")).expect("the club is whole");
        made.into()
    });
    &PLAN
}

// As scripts/club/bake.py writes it, where z is up.

#[derive(Deserialize)]
struct Made {
    solids: Vec<MadeSolid>,
    lamps: Vec<MadeLamp>,
    palms: Vec<[f32; 4]>,
    heads: Vec<[f32; 3]>,
    beams: Vec<MadeBeam>,
    places: Vec<MadePlace>,
    gates: Vec<MadeGate>,
    spaces: Vec<MadeSpace>,
    views: Vec<MadeSight>,
    mirrors: Vec<MadeMirror>,
}

#[derive(Deserialize)]
struct MadeMirror {
    room: u8,
    at: [f32; 3],
    faces: [f32; 3],
    wide: f32,
    high: f32,
}

#[derive(Deserialize)]
struct MadeSight {
    eye: [f32; 3],
    low: [f32; 3],
    high: [f32; 3],
}

#[derive(Deserialize)]
struct MadeGate {
    rooms: [u8; 2],
    places: [[f32; 3]; 4],
}

#[derive(Deserialize)]
struct MadeSpace {
    room: u8,
    low: [f32; 3],
    high: [f32; 3],
}

#[derive(Deserialize)]
struct MadeSolid {
    places: [[f32; 3]; 8],
    colour: Option<[f32; 3]>,
    look: String,
    soft: bool,
}

#[derive(Deserialize)]
struct MadeLamp {
    at: [f32; 3],
    colour: [f32; 3],
    power: f32,
    room: u8,
    way: Option<[f32; 3]>,
    #[serde(default)]
    cone: f32,
}

#[derive(Deserialize)]
struct MadeBeam {
    at: [f32; 3],
    to: [f32; 3],
    wide: f32,
    high: f32,
}

#[derive(Deserialize)]
struct MadePlace {
    at: [f32; 3],
    /// In degrees, counted against the clock from above.
    turn: f32,
    what: String,
    room: u8,
    reach: f32,
    #[serde(default)]
    arms: [Option<[f32; 2]>; 2],
    #[serde(default)]
    back: [Option<[f32; 2]>; 2],
}

fn turned([x, y, z]: [f32; 3]) -> Vec3 {
    vec3(x, z, y)
}

/// From linear light to the bytes of a picture.
fn srgb(value: f32) -> u8 {
    let value = value.clamp(0.0, 1.0);
    let coded = if value <= 0.003_130_8 { value * 12.92 } else { 1.055 * value.powf(1.0 / 2.4) - 0.055 };
    (coded * 255.0).round() as u8
}

impl From<Made> for Plan {
    fn from(made: Made) -> Self {
        let solid = |it: MadeSolid| {
            let which = match it.look.as_str() {
                "tiles" => look::TILES,
                "brick" => look::BRICK,
                "wood" => look::WOOD,
                "iron" => look::IRON,
                _ => look::PLASTER,
            };
            let paint = it.colour.map(|colour| Paint::new(which, colour.map(srgb)).aged(0.45));
            Solid { places: it.places.map(turned), paint, soft: it.soft, behind: [[0; 2]; 3] }
        };
        let mut solids: Vec<Solid> = made.solids.into_iter().map(solid).collect();
        layered(&mut solids);
        Self {
            solids,
            lamps: (made.lamps.into_iter())
                .map(|it| Lamp { at: turned(it.at), colour: it.colour.into(), power: it.power, room: it.room, way: it.way.map(|way| (turned(way), it.cone)) })
                .collect(),
            palms: made.palms.into_iter().map(|[x, y, z, scale]| (vec3(x, z, y), scale)).collect(),
            heads: made.heads.into_iter().map(turned).collect(),
            beams: (made.beams.into_iter())
                .map(|it| Beam { at: turned(it.at), to: turned(it.to), wide: it.wide, high: it.high })
                .collect(),
            places: (made.places.into_iter())
                .map(|it| Place {
                    at: turned(it.at),
                    turn: -it.turn.to_radians(),
                    what: it.what,
                    room: it.room,
                    reach: it.reach,
                    arms: it.arms.map(|it| it.map(Vec2::from)),
                    back: it.back.map(|it| it.map(Vec2::from)),
                })
                .collect(),
            gates: (made.gates.into_iter()).map(|it| Gate { rooms: it.rooms, places: it.places.map(turned) }).collect(),
            spaces: (made.spaces.into_iter())
                .map(|it| Space { room: it.room, low: turned(it.low), high: turned(it.high) })
                .collect(),
            views: (made.views.into_iter())
                .map(|it| Sight { eye: turned(it.eye), low: turned(it.low), high: turned(it.high) })
                .collect(),
            mirrors: (made.mirrors.into_iter())
                .map(|it| Mirror { room: it.room, middle: turned(it.at), faces: turned(it.faces), wide: it.wide, high: it.high })
                .collect(),
        }
    }
}

/// Walls, floors and roofs of different colours end in the same planes where they meet, and
/// there the GPU would draw now one of them and now the other. So every such plane belongs to the
/// body that is thinnest across it, as the face of a wall does to the wall and not to the floor
/// that ends in it, and the others end a little behind it.
fn layered(solids: &mut [Solid]) {
    let boxes: Vec<Option<(Vec3, Vec3)>> = solids.iter().map(|it| it.paint.and(it.straight())).collect();
    for axis in 0..3 {
        let thick = |index: &usize| boxes[*index].map_or(0.0, |(low, high)| (high - low)[axis]);
        let mut order: Vec<usize> = (0..solids.len()).filter(|&it| boxes[it].is_some()).collect();
        order.sort_by(|a, b| thick(a).total_cmp(&thick(b)));
        let ends = |index: usize, end: usize| boxes[index].map(|(low, high)| ([low, high][end][axis], low, high));
        for end in 0..2 {
            for (place, &index) in order.iter().enumerate() {
                let Some((at, low, high)) = ends(index, end) else { continue };
                let before = order[..place].iter().filter_map(|&other| {
                    let (there, other_low, other_high) = ends(other, end)?;
                    let shared = high.min(other_high) - low.max(other_low);
                    let meets = (0..3).all(|it| it == axis || shared[it] > 0.001);
                    ((there - at).abs() < 0.001 && meets && solids[other].paint != solids[index].paint).then_some(solids[other].behind[axis][end] + 1)
                });
                let level = before.max().unwrap_or(0);
                solids[index].behind[axis][end] = level;
            }
        }
    }
}

impl Solid {
    /// Its corners, each moved a little towards its neighbours.
    fn shrunk(&self) -> [Vec3; 8] {
        std::array::from_fn(|corner| {
            let round = corner & 4;
            let near = [round | (corner + 1) & 3, round | (corner + 3) & 3, corner ^ 4];
            let at = self.places[corner];
            let toward = |other: usize| {
                let way = self.places[other] - at;
                // The side that this takes inwards: the one across the longest part of the way.
                let axis = (0..3).max_by(|&a, &b| way[a].abs().total_cmp(&way[b].abs())).unwrap_or(0);
                let inset = INSET + YIELDS * f32::from(self.behind[axis][usize::from(way[axis] < 0.0)]);
                way.normalize_or_zero() * inset.min(0.3 * way.length())
            };
            at + near.into_iter().map(toward).sum::<Vec3>()
        })
    }

    /// Two corners of it, if its sides lie along x, y and z.
    fn straight(&self) -> Option<(Vec3, Vec3)> {
        let (low, high) = self.bounds();
        let on_a_side = |it: &Vec3| (0..3).all(|axis| (it[axis] - low[axis]).abs().min((it[axis] - high[axis]).abs()) < 1e-4);
        self.places.iter().all(on_a_side).then_some((low, high))
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        self.places.iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), it| (low.min(*it), high.max(*it)))
    }

    fn size(&self) -> f32 {
        [1, 3, 4].map(|it| self.places[it].distance(self.places[0])).into_iter().fold(0.0, f32::max)
    }
}

pub fn club(kit: &mut Kit<'_>) {
    let plan = plan();
    for solid in &plan.solids {
        if kit.takes_solids() {
            let places = solid.places.map(|it| kit.world(it));
            kit.mesh.firm.push(Firm { places, soft: solid.soft });
        }
        let Some(paint) = solid.paint.filter(|_| kit.sees(solid.size())) else { continue };
        let at = solid.shrunk();
        let middle = at.iter().sum::<Vec3>() / 8.0;
        for four in [[0, 1, 2, 3], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]] {
            let places = four.map(|it| at[it]);
            let out = places.iter().sum::<Vec3>() / 4.0 - middle;
            // Something thin has sides that point nowhere.
            let across = (places[2] - places[0]).cross(places[3] - places[1]);
            if across.length_squared() > 1e-8 {
                kit.face(places, if across.dot(out) < 0.0 { -across } else { across }, 0.85, paint);
            }
        }
    }
    for (index, &(place, scale)) in plan.palms.iter().enumerate() {
        kit.plant("coconut_palm", place, scale, 7 + 131 * index as u32);
    }
    // Between the gate and the fronts of its halls lies the garden.
    for x in [-12.6, 12.6] {
        kit.hook(vec3(x, 5.3, 14.95));
    }
    kit.way_in(-1.25, 1.25);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Mesh;
    use crate::mesh::Detail;

    #[test]
    fn everybody_is_in_the_room_they_see() {
        // Whoever guards the gate stands between the street and the garden.
        for place in plan().places.iter().filter(|it| it.what != "guard") {
            // At the height of a chest, a step away from the wall that some lean on.
            let at = place.at + vec3(-0.3 * place.turn.sin(), 1.0, -0.3 * place.turn.cos());
            assert_eq!(room_of(at), usize::from(place.room), "{place:?}");
        }
        assert_eq!(room_of(vec3(-1.0, 1.6, -5.0)), 0);
        for eye in [vec3(1.0, 1.6, 7.0), vec3(-6.0, 6.3, 19.0)] {
            let seen = seen_from(eye, &Mat4::IDENTITY);
            assert!(OUTSIDE.iter().all(|&it| seen[it].is_some()), "all that is outside is seen from {eye}");
        }
    }

    #[test]
    fn whoever_looks_around_can_stand_there() {
        for (room, view) in plan().views.iter().enumerate().filter(|it| room_of(it.1.eye) != 0) {
            let feet = standing(view.eye).unwrap_or_else(|| panic!("nowhere to stand in room {room}"));
            assert!(feet.distance(view.eye) < 3.5, "room {room}: at {feet}, seen from {}", view.eye);
        }
        // From above the dance floor one comes down to it, and not onto the bar.
        assert!(standing(vec3(-3.0, 9.0, 33.0)).is_some_and(|it| it.y < 0.5));
        assert!(standing(vec3(-1.0, 1.7, -5.0)).is_none(), "the street is not part of it");
    }

    #[test]
    fn its_walls_lie_inside_of_what_is_solid() {
        let plan = plan();
        assert!(plan.solids.len() > 300 && plan.lamps.len() > 200 && plan.palms.len() > 3);
        for solid in &plan.solids {
            let (low, high) = solid.bounds();
            assert!(solid.shrunk().iter().all(|it| it.cmpge(low - 1e-3).all() && it.cmple(high + 1e-3).all()), "{solid:?}");
        }
        let mut mesh = Mesh::default();
        club(&mut Kit::new(&mut mesh, Detail::Far, Vec3::ZERO, vec2(0.0, 1.0)));
        assert_eq!(mesh.firm.len(), plan.solids.len());
        let (low, high) = mesh.bounds();
        assert!(low.x > -14.5 && high.x < 14.5 && low.z > -1.0 && high.z < 44.5 && high.y < 16.0, "{low} to {high}");
    }
}
