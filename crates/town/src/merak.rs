//! The club Merak, "peacock": a dark front of black stone and green tiles with tall bronze
//! doors, and above them the tail of a peacock made of tubes of light. Beside it a passage
//! leads to a yard that nobody is meant to see, and from there a bank runs out into the rice.
//!
//! x runs to the right as seen from the street, y up from the forecourt, and z away from the
//! street, like in every [`Kit`].

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use crate::Lot;
use crate::mesh::{Kit, Paint, look};

mod behind;
mod field;
mod fore;
mod graves;
pub(crate) mod tail;
mod walls;

pub use field::{field_bank, horizon};
pub(crate) use fore::fire;

/// The house reaches from here to there, with the passage to its right.
const LEFT: f32 = -21.0;
const RIGHT: f32 = 16.6;
/// The middle of the doors and of the tail above them.
pub const AXIS: f32 = -2.2;
/// The face of its front, that of the part with the doors, the back of the foyer, and the back wall.
const FRONT: f32 = 12.0;
const CENTRE: f32 = 11.4;
const FOYER: f32 = 21.0;
const REAR: f32 = 40.0;
/// Where the yard ends and the field begins.
const YARD: f32 = 54.0;
/// The garden wall on the other side of the passage.
const WALL: f32 = 21.1;
/// How high the floor and the yard are above the forecourt.
const FLOOR: f32 = 0.5;
/// How high the foyer, the wall behind the tail and the hall are.
const HIGH: f32 = 10.0;
const HIGHEST: f32 = 14.8;
const HALL: f32 = 7.0;
/// Half the width of the part with the doors.
const HALF: f32 = 8.0;
/// Where the canopy above the doors ends, and its lower and upper side. It hides nothing of the
/// tail from those who stand at the kerb.
const CANOPY: [f32; 3] = [7.6, 4.5, 5.65];

const BLACK_STONE: Paint = Paint::new(look::STONE, [54, 56, 58]).aged(0.15);
/// Nobody paid for stone where only the rice sees it.
const TARRED: Paint = Paint::new(look::PLASTER, [86, 88, 90]).aged(0.45);
const GLAZED: Paint = Paint::new(look::GLAZED, [10, 62, 48]).with([26, 0, 0]).aged(0.05);
const FLAGS: Paint = Paint::new(look::PAVERS, [84, 84, 86]).aged(0.3);
/// Slabs that mirror the lights.
const POLISHED: Paint = Paint::new(look::GLAZED, [34, 36, 38]).with([140, 1, 0]).aged(0.0);
const BRONZE: Paint = Paint::new(look::PAINT, [112, 78, 42]).with([200, 0, 0]).aged(0.15);
const BRASS: Paint = Paint::new(look::PAINT, [198, 152, 74]).with([225, 0, 0]).aged(0.05);
const STEEL: Paint = Paint::new(look::PAINT, [30, 31, 33]).with([130, 0, 0]).aged(0.2);
const RENDER: Paint = Paint::new(look::PLASTER, [78, 77, 74]).aged(0.3);
const STAINED: Paint = Paint::new(look::PLASTER, [150, 144, 132]).aged(0.35);
const CONCRETE: Paint = Paint::new(look::CONCRETE, [136, 131, 122]).aged(0.85);
const WARM: Paint = Paint::new(look::LAMP, [255, 190, 116]);

pub fn merak(kit: &mut Kit<'_>, lot: &Lot) {
    // No pole stands in front of it, and its cables arrive where nobody looks.
    for bay in 0..11 {
        let from = -21.3 + 3.9 * bay as f32;
        kit.way_in(from, from + 3.7);
    }
    kit.hook(vec3(RIGHT + 0.1, HALL - 0.4, 24.0));
    ground(kit, lot);
    house(kit);
    front(kit);
    canopy(kit);
    doors(kit);
    tail::tail(kit);
    tail::letters(kit, vec3(AXIS, CANOPY[1] + 0.18, CANOPY[0] - 0.11));
    fore::forecourt(kit);
    behind::passage(kit);
    behind::yard(kit, 0.5 * lot.width);
    behind::roof(kit);
}

/// What one walks and drives on in front of the house and beside it.
fn ground(kit: &mut Kit<'_>, lot: &Lot) {
    let half = 0.5 * lot.width;
    let foot = lot.low - lot.level - 0.7;
    let rock = Paint::new(look::ROCK, [92, 90, 86]).aged(0.7);
    let around = [vec2(-half, 0.0), vec2(half, 0.0), vec2(half, lot.depth), vec2(-half, lot.depth)];
    for side in 0..4 {
        let high = if side == 2 { behind::gravel(lot.depth) - 0.05 } else { 0.0 };
        kit.upright(around[side], around[(side + 1) % 4], foot, high, [0.6, 0.9], rock);
    }
    let drop = lot.street - lot.level - 0.02;
    let apron = [vec3(-half, drop, -1.0), vec3(half, drop, -1.0), vec3(half, 0.0, 0.0), vec3(-half, 0.0, 0.0)];
    kit.face(apron, Vec3::Y, 0.95, FLAGS);
    let shine = 3.2;
    kit.level([-half, 0.0, half, shine], 0.0, 0.95, FLAGS);
    kit.level([RIGHT, shine, half, 6.0], 0.0, 0.95, FLAGS);
    kit.level([-half, shine, RIGHT, FRONT], 0.0, 0.9, POLISHED);
    behind::path(kit, half);
}

/// The walls and roofs behind the front.
fn house(kit: &mut Kit<'_>) {
    let tar = Paint::new(look::CONCRETE, [74, 74, 76]).aged(0.8);
    // The black stone runs around the corner, and ends there.
    let bend = FRONT + 4.4;
    for (x, side) in [(LEFT, -1.0), (RIGHT, 1.0)] {
        let run = |from: f32, to: f32| if side > 0.0 { [vec2(x, from), vec2(x, to)] } else { [vec2(x, to), vec2(x, from)] };
        let [a, b] = run(FRONT, bend);
        kit.upright(a, b, -0.3, HIGH, [0.7, 1.0], BLACK_STONE);
        if side > 0.0 {
            // The passage has the rest of this one.
            continue;
        }
        // The edge of the roof above it is black all around.
        let [a, b] = run(bend, FOYER);
        kit.upright(a, b, -0.3, HIGH - 0.5, [0.6, 1.0], RENDER);
        let [a, b] = run(FOYER, REAR);
        kit.upright(a, b, -0.3, HALL + 0.5, [0.6, 1.0], RENDER);
    }
    kit.upright(vec2(RIGHT, FOYER), vec2(LEFT, FOYER), HALL, HIGH - 0.5, [0.7, 1.0], RENDER);
    // Its edge stands before the walls by a hair, and the one of the hall behind them, which reach
    // up to its top (see behind.rs): in one plane they would flicker.
    kit.flat([LEFT - 0.004, FRONT, RIGHT + 0.004, FOYER + 0.004], HIGH - 0.5, 0.5, tar, BLACK_STONE);
    kit.flat([LEFT + 0.012, FOYER, RIGHT - 0.012, REAR - 0.012], HALL, 0.5, tar, RENDER);
}

/// What the wall of the tail leans on, which only those see who stand in the field: beams and
/// struts of steel, a ladder, and what stands on its top.
fn propped(kit: &mut Kit<'_>, [left, right, back]: [f32; 3]) {
    if !kit.sees(0.6) {
        return;
    }
    let roof = HIGH - 0.5;
    let iron = STEEL.shaded(1.5).aged(0.7);
    for up in [roof + 1.3, roof + 3.0, HIGHEST - 0.5] {
        kit.beam(vec3(left + 0.2, up, back + 0.06), vec3(right - 0.2, up, back + 0.06), 0.1, 0.12, iron);
    }
    for strut in 0..5 {
        let x = left + 0.6 + (right - left - 1.2) * strut as f32 / 4.0;
        let (foot, knee) = (vec3(x, roof, back + 3.6), vec3(x, roof + 1.3, back + 0.1));
        kit.beam(vec3(x, HIGHEST - 0.5, back + 0.1), foot, 0.1, 0.1, iron);
        kit.beam(knee, foot.lerp(vec3(x, HIGHEST - 0.5, back), 0.4), 0.06, 0.06, iron);
        kit.block(foot - vec3(0.2, 0.05, 0.2), foot + vec3(0.2, 0.12, 0.2), CONCRETE);
    }
    // Up there stand the transformers of its tubes, and a railing for those who look after them.
    let rail = HIGHEST + 1.0;
    let corners = [(left + 0.3, CENTRE + 0.9), (left + 0.3, back - 0.08), (right - 0.3, back - 0.08), (right - 0.3, CENTRE + 0.9)];
    for (&(x0, z0), &(x1, z1)) in corners.iter().zip(&corners[1..]) {
        let (from, to) = (vec3(x0, HIGHEST, z0), vec3(x1, HIGHEST, z1));
        for up in [0.55, 1.0] {
            kit.beam(from + Vec3::Y * up, to + Vec3::Y * up, 0.05, 0.05, iron);
        }
        let posts = (from.distance(to) / 2.0).ceil();
        for post in 0..=posts as u32 {
            let foot = from.lerp(to, post as f32 / posts);
            kit.beam(foot, foot.with_y(rail), 0.05, 0.05, iron);
        }
    }
    for (x, size) in [(left + 3.0, vec3(0.9, 0.75, 0.6)), (AXIS + 1.2, vec3(0.6, 1.25, 0.5)), (right - 4.4, vec3(1.1, 0.6, 0.6))] {
        kit.post(vec3(x, HIGHEST, back - 0.9), size, iron);
    }
    if kit.sees(0.3) {
        let mut kit = kit.little();
        let x = right - 2.6;
        for side in [-0.22, 0.22] {
            kit.beam(vec3(x + side, roof, back + 0.3), vec3(x + side, HIGHEST + 0.9, back + 0.3), 0.04, 0.04, iron);
        }
        for rung in 0..19 {
            let up = roof + 0.3 * (rung + 1) as f32;
            kit.tube(&[vec3(x - 0.22, up, back + 0.3), vec3(x + 0.22, up, back + 0.3)], &[0.014], 5, iron);
        }
    }
}

/// Black stone with tall niches of green tiles in it, and between them the taller part that
/// the tail hangs on.
fn front(kit: &mut Kit<'_>) {
    for [from, to] in [[LEFT, AXIS - HALF], [AXIS + HALF, RIGHT]] {
        flank(kit, from, to);
    }
    let (left, right) = (AXIS - HALF, AXIS + HALF);
    let door = 1.7;
    let lintel = 4.4;
    // Below the canopy black stone, above it tiles.
    for [from, to] in [[left, AXIS - door], [AXIS + door, right]] {
        kit.upright(vec2(from, CENTRE), vec2(to, CENTRE), 0.0, CANOPY[2], [0.7, 0.75], BLACK_STONE);
    }
    kit.upright(vec2(AXIS - door, CENTRE), vec2(AXIS + door, CENTRE), lintel, CANOPY[2], [0.6; 2], BLACK_STONE);
    kit.upright(vec2(left, CENTRE), vec2(right, CENTRE), CANOPY[2], HIGHEST, [0.9, 1.0], GLAZED);
    let back = CENTRE + 2.6;
    kit.upright(vec2(right, CENTRE), vec2(right, back), 0.0, HIGHEST, [0.8, 1.0], BLACK_STONE);
    kit.upright(vec2(left, back), vec2(left, CENTRE), 0.0, HIGHEST, [0.8, 1.0], BLACK_STONE);
    kit.upright(vec2(right, back), vec2(left, back), HIGH - 0.6, HIGHEST, [0.9, 1.0], TARRED);
    kit.level([left, CENTRE, right, back], HIGHEST, 1.0, BLACK_STONE);
    propped(kit, [left, right, back]);
    // A slim frame of stone around the tiles.
    if kit.sees(1.2) {
        for x in [left + 0.35, right - 0.35] {
            kit.block(vec3(x - 0.35, 0.0, CENTRE - 0.16), vec3(x + 0.35, HIGHEST + 0.12, CENTRE + 0.1), BLACK_STONE);
        }
        kit.block(vec3(left, HIGHEST - 0.3, CENTRE - 0.16), vec3(right, HIGHEST + 0.12, CENTRE + 0.1), BLACK_STONE);
    }
}

fn flank(kit: &mut Kit<'_>, from: f32, to: f32) {
    const WIDE: f32 = 1.15;
    const DEEP: f32 = 0.5;
    let [low, high] = [1.1, 8.3];
    let count = 3;
    let apart = (to - from) / count as f32;
    for niche in 0..count {
        let foot = vec3(from + apart * (niche as f32 + 0.5), low + 0.15, FRONT + 0.35);
        kit.shine(foot, Lamp::WARM * 4.0, 7.0, vec3(0.0, 1.0, 0.12), 0.59);
    }
    if !kit.sees(1.2) {
        kit.upright(vec2(from, FRONT), vec2(to, FRONT), 0.0, HIGH, [0.8, 1.0], BLACK_STONE);
        return;
    }
    kit.upright(vec2(from, FRONT), vec2(to, FRONT), 0.0, low, [0.65, 0.75], BLACK_STONE);
    kit.upright(vec2(from, FRONT), vec2(to, FRONT), high, HIGH, [0.95, 1.0], BLACK_STONE);
    let mut left = from;
    for niche in 0..count {
        let middle = from + apart * (niche as f32 + 0.5);
        let (a, b) = (middle - 0.5 * WIDE, middle + 0.5 * WIDE);
        kit.upright(vec2(left, FRONT), vec2(a, FRONT), low, high, [0.75, 0.95], BLACK_STONE);
        let deep = FRONT + DEEP;
        kit.upright(vec2(a, deep), vec2(b, deep), low, high, [0.5, 0.6], GLAZED);
        kit.upright(vec2(a, FRONT), vec2(a, deep), low, high, [0.5, 0.6], BLACK_STONE);
        kit.upright(vec2(b, deep), vec2(b, FRONT), low, high, [0.5, 0.6], BLACK_STONE);
        kit.level([a, FRONT, b, deep], low, 0.7, BLACK_STONE);
        kit.ceiling([a, FRONT, b, deep], high, 0.4, BLACK_STONE);
        if kit.sees(0.3) {
            // A strip of light lies at its foot.
            let mut kit = kit.little();
            kit.block(vec3(a + 0.08, low, deep - 0.12), vec3(b - 0.08, low + 0.05, deep - 0.05), WARM);
            for x in [a - 0.05, b + 0.05] {
                kit.block(vec3(x - 0.03, low, FRONT - 0.03), vec3(x + 0.03, high, FRONT + 0.02), BRONZE);
            }
        }
        left = b;
    }
    kit.upright(vec2(left, FRONT), vec2(to, FRONT), low, high, [0.75, 0.95], BLACK_STONE);
}

/// A deep roof above the steps on two stone columns, with wood and warm light below it.
fn canopy(kit: &mut Kit<'_>) {
    let [end, low, high] = CANOPY;
    let half = 6.6;
    let slats = Paint::new(look::WOOD, [112, 76, 46]).aged(0.15);
    kit.block(vec3(AXIS - half, low, end), vec3(AXIS + half, high, CENTRE), STEEL);
    kit.ceiling([AXIS - half, end, AXIS + half, CENTRE], low, 0.45, slats);
    for x in [AXIS - 5.8, AXIS + 5.8] {
        kit.block(vec3(x - 0.27, FLOOR, 8.33), vec3(x + 0.27, low, 8.87), BLACK_STONE);
        if kit.sees(0.5) {
            for y in [FLOOR, low - 0.14] {
                kit.block(vec3(x - 0.31, y, 8.29), vec3(x + 0.31, y + 0.14, 8.91), BRASS);
            }
        }
    }
    for x in [-3.6, 0.0, 3.6] {
        kit.shine(vec3(AXIS + x, low - 0.1, end + 2.4), Lamp::WARM * 4.0, 7.0, Vec3::NEG_Y, 1.2);
    }
    if kit.sees(0.3) {
        let mut kit = kit.little();
        for y in [low - 0.004, high - 0.046] {
            kit.block(vec3(AXIS - half - 0.02, y, end - 0.03), vec3(AXIS + half + 0.02, y + 0.05, end + 0.02), BRASS);
        }
        for line in 0..3 {
            let z = end + 0.7 + 1.15 * line as f32;
            kit.block_shaded(vec3(AXIS - 5.4, low - 0.03, z), vec3(AXIS + 5.4, low + 0.01, z + 0.05), WARM, [1.0; 2], true);
        }
    }
}

/// Two tall leaves of bronze, each with a feather on it.
fn doors(kit: &mut Kit<'_>) {
    let (half, high) = (1.7, 4.4);
    let (face, deep) = (CENTRE, CENTRE + 0.5);
    let dark = BLACK_STONE.shaded(0.8);
    kit.upright(vec2(AXIS - half, face), vec2(AXIS - half, deep), FLOOR, high, [0.4, 0.5], dark);
    kit.upright(vec2(AXIS + half, deep), vec2(AXIS + half, face), FLOOR, high, [0.4, 0.5], dark);
    kit.ceiling([AXIS - half, face, AXIS + half, deep], high, 0.3, dark);
    kit.upright(vec2(AXIS - half, deep), vec2(AXIS + half, deep), FLOOR, high, [0.55, 0.45], BRONZE);
    if !kit.sees(0.6) {
        return;
    }
    let raised = BRONZE.shaded(1.15);
    for side in [-1.0, 1.0] {
        let mut kit = kit.at(vec3(AXIS, FLOOR, deep), 0.0);
        let mut kit = kit.facing(side);
        // A frame around the leaf, and a rail across it.
        for [x0, y0, x1, y1] in [[0.015, 0.0, 0.13, 3.9], [1.55, 0.0, 1.69, 3.9], [0.0, 0.0, 1.69, 0.32], [0.0, 3.74, 1.69, 3.9]] {
            kit.block(vec3(x0, y0, -0.05), vec3(x1, y1, 0.02), raised);
        }
        if kit.near() {
            leaf(&mut kit);
        }
        let mut kit = kit.little();
        kit.tube(&[vec3(0.24, 0.75, -0.13), vec3(0.24, 2.35, -0.13)], &[0.022], 8, BRASS);
        for y in [0.95, 2.15] {
            kit.tube(&[vec3(0.24, y, -0.13), vec3(0.24, y, 0.0)], &[0.014], 6, BRASS);
        }
    }
}

/// The feather on a leaf of the doors, in ribs of bronze.
fn leaf(kit: &mut Kit<'_>) {
    let mut kit = kit.little();
    let rib = BRONZE.shaded(1.4);
    let eye = vec2(0.86, 2.75);
    kit.tube(&[vec3(0.7, 0.4, -0.02), vec3(0.78, 1.4, -0.03), vec3(eye.x, eye.y - 0.5, -0.03)], &[0.02, 0.018, 0.014], 6, rib);
    for size in [0.62, 0.44, 0.27, 0.12] {
        let ring: Vec<Vec3> = (0..=20).map(|it| tail::drop(it as f32 / 20.0) * size + eye).map(|it| it.extend(-0.025)).collect();
        kit.tube(&ring, &[0.016], 5, rib);
    }
    for pair in 0..12 {
        let y = 0.55 + 0.14 * pair as f32;
        let x = 0.7 + 0.08 * ((y - 0.4) / 1.0).min(1.0);
        for side in [-1.0, 1.0] {
            let end = vec3(x + side * (0.5 - 0.012 * pair as f32), y + 0.42, -0.012);
            kit.tube(&[vec3(x, y, -0.03), end], &[0.012, 0.005], 4, rib);
        }
    }
}

/// The middle of the tail above its doors, in the world.
pub fn tail_of(lot: &Lot) -> Vec3 {
    let [x, y, z] = (tail::ROOT + Vec3::Y * 3.4).to_array();
    let place = lot.at(x, z);
    vec3(place.x, lot.level + y, place.y)
}

/// What its tail sheds on the street, on people and on cars while it is lit so far, from 0 to
/// 1, and what falls into the yard through the door of the kitchen, which is `open` so far.
pub fn lights(lot: &Lot, lit: f32, open: f32) -> [Lamp; 4] {
    let over = |x: f32, y: f32, z: f32| {
        let place = lot.at(x, z);
        vec3(place.x, lot.level + y, place.y)
    };
    let feathers = |x: f32, y: f32, from: f32, to: f32| {
        let on = ((lit - from) / (to - from)).clamp(0.0, 1.0);
        let place = over(tail::ROOT.x + x, tail::ROOT.y + y, tail::ROOT.z - 2.4);
        Lamp { starts: Lamp::ALWAYS, haze: 0.0, ..Lamp::new(place, vec3(0.20, 1.0, 0.56) * (6.4 * on), 27.0) }
    };
    let way = vec3(lot.into.x, -0.3, lot.into.y).normalize();
    let kitchen = Lamp {
        cone: Some((way, 0.62)),
        starts: Lamp::ALWAYS,
        haze: 0.0,
        ..Lamp::new(over(behind::HINGE.x + 0.55, FLOOR + 1.9, REAR - 1.0), vec3(1.0, 0.86, 0.62) * (14.0 * open), 15.0)
    };
    [feathers(0.0, 4.6, 0.0, 0.35), feathers(-4.4, 2.2, 0.3, 0.9), feathers(4.4, 2.2, 0.3, 0.9), kitchen]
}

/// Whether a cable passes between the street and the front of the club.
pub fn is_before(lot: &Lot, from: Vec3, to: Vec3) -> bool {
    (0..=16).any(|step| {
        let at = from.lerp(to, step as f32 / 16.0);
        let offset = vec2(at.x, at.z) - lot.front;
        (LEFT..RIGHT).contains(&offset.dot(lot.right())) && (-6.0..FRONT).contains(&offset.dot(lot.into))
    })
}

/// Where the hinge of its kitchen door is on the plan of the world.
pub fn hinge_of(lot: &Lot) -> Vec2 {
    lot.at(behind::HINGE.x, behind::HINGE.y)
}

#[cfg(test)]
mod tests {
    use studio_core::BuildingKind;

    use super::*;
    use crate::mesh::{Detail, Mesh};

    /// Fails if anything within so many metres of a way is higher than somebody can step over.
    fn is_free(way: &[Vec2], aside: f32, tallest: f32) {
        let lot = crate::tests::some_lot(BuildingKind::Merak, 1);
        let mut mesh = Mesh::default();
        merak(&mut Kit::new(&mut mesh, Detail::Near, vec3(lot.front.x, lot.level, lot.front.y), lot.into), &lot);
        let apart = |at: Vec2, from: Vec2, to: Vec2| {
            let t = (at - from).dot(to - from) / (to - from).length_squared();
            at.distance(from.lerp(to, t.clamp(0.0, 1.0)))
        };
        let of_props = mesh.props.iter().flat_map(|it| {
            let corners = |[low, high]: [Vec3; 2]| [low, high, vec3(low.x, high.y, high.z), vec3(high.x, high.y, low.z)];
            it.prop.shape().firm.iter().flat_map(move |&firm| corners(firm).map(|at| it.now.transform_point3(at)))
        });
        for place in mesh.corners.iter().map(|it| Vec3::from(it.position)).chain(of_props) {
            let [x, y, z] = place.to_array();
            let away = vec2(x, z) - lot.front;
            let at = vec2(away.dot(lot.right()), away.dot(lot.into));
            let up = y - lot.level - behind::climb(at.y);
            let beside = way.windows(2).all(|it| apart(at, it[0], it[1]) > aside);
            assert!(beside || !(0.3..tallest).contains(&up), "something is {up} above the ground at {at}");
        }
    }

    /// Whoever comes from the street, talks to Bobby at his car and goes out into the rice.
    #[test]
    fn nothing_is_in_the_way_to_the_field() {
        is_free(&[vec2(18.7, 1.0), vec2(18.7, 41.5), vec2(5.5, 43.9), vec2(-3.0, 45.0), vec2(-3.0, 53.9)], 0.35, 1.9);
    }

    /// His car stands with its nose to the field, and has to turn around in the yard.
    #[test]
    fn a_car_gets_from_the_yard_to_the_street() {
        let turns = [vec2(5.5, 47.5), vec2(8.0, 50.3), vec2(13.0, 50.6), vec2(17.6, 48.0), vec2(18.75, 44.0), vec2(18.75, 1.0)];
        is_free(&turns, 1.15, 1.6);
    }
}
