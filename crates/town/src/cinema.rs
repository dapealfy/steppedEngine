//! Bioskop Utara in Macanraja, a cinema from the 1960s that has been shut for years: a front with
//! rounded edges, tall letters on its canopy, a foyer, and a hall whose seats somebody has
//! pushed to the walls. The floor and the stage are free for whatever comes next.
//!
//! x runs to the right as seen from the street, y up from the pavement, and z away from it.

mod foyer;
mod front;
mod hall;
mod posters;

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use crate::Lot;
use crate::inside::{Coat, Daylight, Gap, Hole, Light, Partition};
use crate::mesh::{Detail, Kit, Mesh, Paint, look};
use crate::roof::{Roof, Under};

/// Half as wide as the house, from outside, and how thick its walls are.
const HALF: f32 = 9.5;
const THICK: f32 = 0.25;
/// Half its rooms.
const ROOM: f32 = HALF - THICK;
pub const FLOOR: f32 = 0.15;
/// The front, how round its edges are, the wall between the foyer and the hall, and the last one.
const FRONT: f32 = 3.6;
const ROUND: f32 = 2.4;
const BETWEEN: f32 = 12.0;
const REAR: f32 = 38.5;
/// The ceilings of the foyer and of the hall, and how high the walls and the front are.
const FOYER_TOP: f32 = 4.10;
const HALL_TOP: f32 = 7.90;
const WALLS: f32 = 8.60;
const TOP: f32 = 9.60;
/// The doors to the street: how far their middles are from that of the house, and how wide and
/// high they are.
const DOORS: [f32; 3] = [3.90, 2.30, 2.50];
/// The same for the ways from the foyer into the hall.
const ARCHES: [f32; 3] = [5.60, 2.20, 2.55];
/// The way out behind the stage: from where to where, and how high it is.
const BACK_DOOR: [f32; 3] = [7.15, 8.45, 2.20];
/// The stage: from where to where, and how high it is above the floor.
pub const STAGE: [f32; 4] = [-6.70, 33.60, 6.10, 38.25];
pub const STAGE_HIGH: f32 = 0.75;
/// Strings of lamps can hang from hooks at this height, so far apart, on both walls of the hall.
const HOOKS: [f32; 2] = [3.62, 2.60];

const CREAM: Paint = Paint::new(look::PLASTER, [216, 206, 176]).aged(0.75);
const MINT: Paint = Paint::new(look::PLASTER, [128, 164, 148]).aged(0.8);
const CORAL: Paint = Paint::new(look::PLASTER, [178, 84, 64]).aged(0.65);
const BEHIND: Paint = Paint::new(look::PARAS, [176, 170, 154]).aged(0.9);
const CONCRETE: Paint = Paint::new(look::CONCRETE, [146, 142, 134]).aged(0.7);
const TERRAZZO: Paint = Paint::new(look::FLOOR, [158, 146, 128]).aged(0.6);
const WOOD: Paint = Paint::new(look::WOOD, [104, 66, 42]).aged(0.6);
const VELVET: Paint = Paint::new(look::CLOTH, [96, 22, 26]).aged(0.7);
const BRASS: Paint = Paint::new(look::PAINT, [152, 118, 62]).with([150, 0, 0]).aged(0.5);
const IRON: Paint = Paint::new(look::PAINT, [58, 54, 50]).with([60, 0, 0]).aged(0.8);
const WHITE: Paint = Paint::new(look::PAINT, [222, 216, 200]).with([60, 0, 0]).aged(0.5);
const BLACK: Paint = Paint::new(look::PAINT, [28, 27, 28]).with([80, 0, 0]).aged(0.4);
const RED: Paint = Paint::new(look::PAINT, [158, 38, 32]).with([70, 0, 0]).aged(0.5);
const DARK: Paint = Paint::new(look::INSIDE, [14, 13, 13]);
/// Glass that nobody has cleaned for years.
const GLASS: Paint = Paint::new(look::JOINERY, [170, 172, 158]).aged(0.0);

/// The windows high up in the walls of the hall, whose shutters are gone: where they are, and
/// from where to where they reach upwards.
const VENTS: [f32; 3] = [17.2, 23.7, 30.2];
const VENT: [f32; 3] = [0.8, 6.40, 7.00];

/// What reaches the foyer: through the glass above its doors, and past the doors themselves.
const FOYER_DAY: Daylight<'static> = Daylight {
    base: 0.27,
    grain: 1.2,
    holes: &[
        Hole { middle: vec3(-DOORS[0], 3.1, FRONT), way: Vec3::Z, area: 1.5 },
        Hole { middle: vec3(DOORS[0], 3.1, FRONT), way: Vec3::Z, area: 1.5 },
    ],
};

/// What reaches the hall: from the foyer, through the high windows, and where the ceiling is gone.
const HALL_DAY: Daylight<'static> = Daylight {
    base: 0.23,
    grain: 1.7,
    holes: &[
        Hole { middle: vec3(-ARCHES[0], 1.5, BETWEEN), way: Vec3::Z, area: 0.9 },
        Hole { middle: vec3(ARCHES[0], 1.5, BETWEEN), way: Vec3::Z, area: 0.9 },
        Hole { middle: vec3(-ROOM, 6.7, VENTS[0]), way: Vec3::X, area: 2.4 },
        Hole { middle: vec3(-ROOM, 6.7, VENTS[1]), way: Vec3::X, area: 2.4 },
        Hole { middle: vec3(-ROOM, 6.7, VENTS[2]), way: Vec3::X, area: 2.4 },
        Hole { middle: vec3(ROOM, 6.7, VENTS[0]), way: Vec3::NEG_X, area: 2.4 },
        Hole { middle: vec3(ROOM, 6.7, VENTS[1]), way: Vec3::NEG_X, area: 2.4 },
        Hole { middle: vec3(ROOM, 6.7, VENTS[2]), way: Vec3::NEG_X, area: 2.4 },
        Hole { middle: vec3(3.4, HALL_TOP, 25.5), way: Vec3::NEG_Y, area: 2.4 },
    ],
};

pub fn cinema(kit: &mut Kit<'_>, lot: &Lot) {
    kit.furnished(|kit| all_of_it(kit, lot));
}

fn all_of_it(kit: &mut Kit<'_>, lot: &Lot) {
    kit.hook(vec3(-HALF, 7.8, 7.0));
    kit.way_in(-0.5 * lot.width, 0.5 * lot.width);
    dark(kit);
    outside(kit, lot);
    walls(kit);
    front::front(kit);
    foyer::foyer(kit);
    hall::hall(kit);
}

/// No lamp burns in there. These three are what one sees once one's eyes have got used to the
/// dark, by day and at night. After dusk the moon looks in where the ceiling is gone.
fn dark(kit: &mut Kit<'_>) {
    for (place, power, reach) in [(vec3(0.0, 3.4, 8.2), 2.0, 10.0), (vec3(0.0, 6.2, 18.5), 3.2, 16.0), (vec3(0.0, 6.2, 29.5), 3.2, 16.0)] {
        kit.glows(Lamp { starts: Lamp::STEADY, haze: 0.0, ..Lamp::new(place, vec3(0.90, 0.93, 1.0) * power, reach) });
    }
    kit.shine(vec3(3.66, HALL_TOP - 0.15, 25.6), vec3(0.62, 0.76, 1.0) * 16.0, 12.0, vec3(-0.22, -1.0, -0.12), 0.55);
}

/// Places on the walls of the hall where strings of lamps can hang, those on the left wall
/// first, from the entrance to the stage.
pub fn hooks() -> Vec<Vec3> {
    let [high, apart] = HOOKS;
    let along = move |side: f32| (0..8).map(move |it| vec3(side * (ROOM - 0.22), high, 14.1 + apart * it as f32));
    along(-1.0).chain(along(1.0)).collect()
}

/// The tall letters over the canopy, as far as they shine: `share` goes from 0 for dark to 1.
/// Some of their tubes never do. They light up what is in front of them.
pub fn letters(mesh: &mut Mesh, lot: &Lot, share: f32) {
    let mut kit = Kit::new(mesh, Detail::Near, vec3(lot.front.x, lot.level, lot.front.y), lot.into);
    front::letters(&mut kit, share);
    if share > 0.0 {
        for (place, power) in front::glow(share) {
            kit.lamp(place, vec3(1.0, 0.22, 0.08) * power, 9.0);
        }
    }
}

/// The doors to the street: `open` goes from 0 for shut to 1. They open to the inside.
pub fn doors(mesh: &mut Mesh, lot: &Lot, open: f32) {
    let mut kit = Kit::new(mesh, Detail::Near, vec3(lot.front.x, lot.level, lot.front.y), lot.into);
    front::doors(&mut kit, open);
}

/// The door behind the stage.
pub fn back_door(mesh: &mut Mesh, lot: &Lot, open: f32) {
    let mut kit = Kit::new(mesh, Detail::Near, vec3(lot.front.x, lot.level, lot.front.y), lot.into);
    hall::back_door(&mut kit, open);
}

/// Holes in its walls that stop people while the doors in them are shut: the two to the street,
/// and the one behind the stage. From the lowest corner to the highest one.
pub const HOLES: [[Vec3; 2]; 3] = [
    [vec3(-DOORS[0] - 0.5 * DOORS[1], FLOOR, FRONT + 0.05), vec3(-DOORS[0] + 0.5 * DOORS[1], FLOOR + DOORS[2], FRONT + 0.2)],
    [vec3(DOORS[0] - 0.5 * DOORS[1], FLOOR, FRONT + 0.05), vec3(DOORS[0] + 0.5 * DOORS[1], FLOOR + DOORS[2], FRONT + 0.2)],
    [vec3(BACK_DOOR[0], FLOOR, REAR - 0.2), vec3(BACK_DOOR[1], FLOOR + BACK_DOOR[2], REAR - 0.05)],
];

/// The pavement in front of it, and the narrow yard around it.
fn outside(kit: &mut Kit<'_>, lot: &Lot) {
    let (half, deep) = (0.5 * lot.width, lot.depth);
    let drop = (lot.street - lot.level).clamp(-0.4, 0.4);
    let slabs = Paint::new(look::PAVERS, [150, 142, 130]).aged(0.6);
    kit.face([vec3(-half, drop, -0.6), vec3(half, drop, -0.6), vec3(half, 0.01, 0.2), vec3(-half, 0.01, 0.2)], Vec3::Y, 0.95, slabs);
    kit.level([-half, 0.2, half, FRONT + ROUND], 0.01, 0.9, slabs);
    kit.level([-half, FRONT + ROUND, -HALF, deep], 0.008, 0.6, CONCRETE.shaded(0.85));
    kit.level([HALF, FRONT + ROUND, half, deep], 0.008, 0.6, CONCRETE.shaded(0.85));
    kit.level([-HALF, REAR, HALF, deep], 0.008, 0.7, CONCRETE.shaded(0.9));
    // The step in front of its doors runs around the edges with the wall.
    let steps = kit.round(10);
    let (edge, wall) = (front::line(0.95, steps), front::line(-0.05, steps));
    for index in 0..edge.len() - 1 {
        kit.upright(edge[index], edge[index + 1], 0.0, FLOOR, [0.7, 0.8], TERRAZZO);
        let around = [edge[index], edge[index + 1], wall[index + 1], wall[index]].map(|it| vec3(it.x, FLOOR, it.y));
        kit.face(around, Vec3::Y, 0.6, TERRAZZO);
    }
    let yard = [-half + 0.15, REAR, half - 0.15, deep - 0.15];
    hall::yard(kit, yard);
    // A wall around the yard behind it, where rubbish has gathered.
    let low = BEHIND.shaded(0.9);
    kit.block(vec3(-half, -0.3, REAR - 6.0), vec3(-half + 0.15, 2.3, deep), low);
    kit.block(vec3(half - 0.15, -0.3, REAR - 6.0), vec3(half, 2.3, deep), low);
    kit.block(vec3(-half + 0.15, -0.3, deep - 0.15), vec3(half - 0.15, 2.3, deep), low);
}

/// Both sides, the back, the wall between the two rooms, and the roof.
fn walls(kit: &mut Kit<'_>) {
    let weathered = Coat { low: BEHIND.shaded(0.8), edge: 0.8, high: BEHIND, light: Light::Open([0.55, 0.95]) };
    let hall = Coat { low: hall::LOW, edge: hall::EDGE, high: hall::HIGH, light: Light::Day(HALL_DAY) };
    let lobby = Coat { low: foyer::LOW, edge: foyer::EDGE, high: foyer::HIGH, light: Light::Day(FOYER_DAY) };
    let middle = 0.5 * THICK;
    let wall = Partition { from: Vec2::ZERO, to: Vec2::ZERO, low: 0.0, high: WALLS, thick: THICK, outer: weathered, inner: hall, gaps: &[] };
    let turn = FRONT + ROUND;
    let vents = |from: f32, sign: f32| VENTS.map(|z| (z - from) * sign).map(|it| Gap { along: [it - VENT[0], it + VENT[0]], up: [VENT[1], VENT[2]] });
    let back = [Gap { along: [HALF - BACK_DOOR[1], HALF - BACK_DOOR[0]], up: [0.0, FLOOR + BACK_DOOR[2]] }];
    let arches = [-1.0, 1.0].map(|side| side * ARCHES[0] + ROOM).map(|it| Gap { along: [it - 0.5 * ARCHES[1], it + 0.5 * ARCHES[1]], up: [0.0, FLOOR + ARCHES[2]] });
    kit.partition(&Partition { from: vec2(HALF - middle, turn), to: vec2(HALF - middle, BETWEEN), inner: lobby, ..wall });
    kit.partition(&Partition { from: vec2(HALF - middle, BETWEEN), to: vec2(HALF - middle, REAR - THICK), gaps: &vents(BETWEEN, 1.0), ..wall });
    kit.partition(&Partition { from: vec2(HALF, REAR - middle), to: vec2(-HALF, REAR - middle), gaps: &back, ..wall });
    kit.partition(&Partition { from: vec2(-HALF + middle, REAR - THICK), to: vec2(-HALF + middle, BETWEEN), gaps: &vents(REAR - THICK, -1.0), ..wall });
    kit.partition(&Partition { from: vec2(-HALF + middle, BETWEEN), to: vec2(-HALF + middle, turn), inner: lobby, ..wall });
    kit.partition(&Partition { from: vec2(-ROOM, BETWEEN), to: vec2(ROOM, BETWEEN), outer: lobby, gaps: &arches, ..wall });
    // Over the hall lies a roof of iron, and behind the front a flat one.
    kit.flat([-HALF, FRONT + THICK, HALF, BETWEEN], WALLS - 0.05, 0.0, CONCRETE, CREAM);
    let rust = Paint::new(look::IRON, [132, 96, 78]).aged(1.0);
    let half = 0.5 * (REAR - BETWEEN) + 0.35;
    let roof = Roof {
        middle: Vec2::ZERO,
        half: vec2(half, HALF + 0.35),
        eaves: WALLS - 0.10,
        rise: 1.45,
        cover: rust,
        thick: 0.05,
        under: Under::Soffit(vec2(half - 0.4, HALF), rust.shaded(0.5)),
        board: WOOD.shaded(0.8),
        ridge: rust.shaded(0.9),
        crown: None,
    };
    kit.at(vec3(0.0, 0.0, 0.5 * (BETWEEN + REAR)), std::f32::consts::FRAC_PI_2).gable(&roof, BEHIND);
}

#[cfg(test)]
mod tests;
