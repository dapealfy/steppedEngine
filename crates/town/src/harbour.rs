//! The old harbour of Macanraja, from which the boats go to Lombok: a gate at the road, a drive
//! between terraces down to the quay, the hall where tickets are sold, a yard for trucks, and a
//! pier with the ferry and the boats of the fishermen. Where everything lies follows from
//! `studio_core::harbour`, by which the ground is dug as well.

mod entrance;
mod goods;
mod hall;
mod letters;
mod pier;
mod quay;
mod signs;
mod things;
mod traces;
mod wires;

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::harbour::{BED, FORECOURT, KERB, LOWER, QUAY, RAMP, SLOPE, TERRACES, TOP, UPPER, WEST, descent, west_wall};
use studio_core::Lamp;

use crate::dice::Dice;
use crate::layout::{Lot, Manner};
use crate::mesh::{Detail, Firm, Kit, Mesh, Paint, look, out_of};
use crate::parts::{Fill, Opening, Shade};
use crate::roof::{Roof, Under};
use things::own;
use traces::wear;

pub use hall::shutter;
pub(crate) use wires::cables;

pub(crate) const SLABS: Paint = Paint::new(look::CONCRETE, [150, 146, 136]).aged(0.55).with([3, 0, 0]);
pub(crate) const CONCRETE: Paint = Paint::new(look::CONCRETE, [146, 141, 130]).aged(0.65);
pub(crate) const DAMP: Paint = Paint::new(look::CONCRETE, [92, 88, 80]).aged(0.7);
pub(crate) const TAR: Paint = Paint::new(look::CONCRETE, [112, 111, 108]).aged(0.6);
pub(crate) const STONE: Paint = Paint::new(look::ROCK, [98, 95, 90]).aged(0.65);
pub(crate) const WHITE: Paint = Paint::new(look::PLASTER, [222, 222, 212]).aged(0.42);
pub(crate) const BLUE: Paint = Paint::new(look::PLASTER, [58, 112, 158]).aged(0.5);
pub(crate) const BLUE_STEEL: Paint = Paint::new(look::PAINT, [38, 92, 146]).aged(0.5).with([60, 0, 0]);
pub(crate) const WHITE_STEEL: Paint = Paint::new(look::PAINT, [206, 208, 202]).aged(0.5).with([60, 0, 0]);
pub(crate) const GREY_STEEL: Paint = Paint::new(look::PAINT, [120, 124, 124]).aged(0.5).with([80, 0, 0]);
pub(crate) const RUST: Paint = Paint::new(look::PAINT, [112, 66, 42]).aged(0.7).with([20, 0, 0]);
pub(crate) const TIMBER: Paint = Paint::new(look::WOOD, [112, 94, 74]).aged(0.7);
pub(crate) const RUBBER: Paint = Paint::new(look::PAINT, [28, 28, 28]).aged(0.3).with([20, 0, 0]);
pub(crate) const SOIL: Paint = Paint::new(look::LAWN, [112, 128, 66]);
pub(crate) const BULB: Paint = Paint::new(look::LAMP, [255, 196, 118]);
const TILED: Paint = Paint::new(look::TILES, [156, 92, 68]).aged(0.55);

/// What the harbour is built from. Each stands in a square of its own, so that what is far away
/// from the eye is drawn coarsely though the rest of it is close.
const PIECES: [fn(&mut Kit<'_>); 14] = [
    entrance::gate,
    entrance::forecourt,
    drive,
    slope,
    upper_terrace,
    lower_terrace,
    hall::hall,
    quay::west_yard,
    quay::east_yard,
    quay::edge,
    quay::beach,
    pier::root,
    pier::middle,
    pier::head,
];

/// Where he sleeps: the middle of a bench on the open quay, and which way one looks from it.
pub(crate) const BENCH: Vec2 = vec2(-16.0, 111.0);
pub(crate) const BENCH_HEADING: f32 = 0.70;
/// The middle of the ferry, which lies east of the pier with its bow to the sea.
pub(crate) const FERRY: Vec2 = vec2(-1.2, 168.0);

/// The ferry: `gone` goes from 0, while it is tied to the pier, to 1, when it is far out at sea. It
/// moves, so it is no part of the pieces.
pub fn ferry(mesh: &mut Mesh, detail: Detail, lot: &Lot, gone: f32) {
    pier::ferry(&mut Kit::new(mesh, detail, vec3(lot.front.x, lot.level, lot.front.y), lot.into), gone);
}

/// How many pieces there are.
pub(crate) const COUNT: usize = PIECES.len();

/// All of it.
pub fn harbour(kit: &mut Kit<'_>) {
    for piece in PIECES {
        piece(kit);
    }
}

/// One piece of it, on its lot.
pub(crate) fn draw(mesh: &mut Mesh, detail: Detail, lot: &Lot, piece: usize) {
    let mut kit = Kit::new(mesh, detail, vec3(lot.front.x, lot.level, lot.front.y), lot.into);
    PIECES[piece](&mut kit);
}

/// The corners of a box around a piece.
pub(crate) fn bounds(lot: &Lot, piece: usize) -> (Vec3, Vec3) {
    let mut mesh = Mesh::default();
    draw(&mut mesh, Detail::Far, lot, piece);
    let (low, high) = mesh.bounds();
    (low - 0.5, high + 0.5)
}

/// How far a place in the world is from the paved ground of the harbour, or from its pier.
pub(crate) fn distance(lot: &Lot, place: Vec2) -> f32 {
    let from = place - lot.front;
    let at = vec2(from.dot(lot.right()), from.dot(lot.into));
    let away = |[x0, z0, x1, z1]: [f32; 4]| {
        let out = (at - 0.5 * vec2(x0 + x1, z0 + z1)).abs() - 0.5 * vec2(x1 - x0, z1 - z0);
        out.max(Vec2::ZERO).length() + out.max_element().min(0.0)
    };
    studio_core::harbour::FLOORS.into_iter().map(away).fold(f32::MAX, f32::min)
}

impl Kit<'_> {
    /// What nobody gets through: four corners around its upper side, and the four below them. What is
    /// `soft` is not in the way of a camera.
    pub(crate) fn firm(&mut self, places: [Vec3; 8], soft: bool) {
        if self.takes_solids() {
            let places = places.map(|it| self.world(it));
            self.mesh.firm.push(Firm { places, soft });
        }
    }

    pub(crate) fn firm_box(&mut self, low: Vec3, high: Vec3, soft: bool) {
        let ring = [(low.x, low.z), (high.x, low.z), (high.x, high.z), (low.x, high.z)];
        let at = |it: usize| vec3(ring[it % 4].0, if it < 4 { high.y } else { low.y }, ring[it % 4].1);
        self.firm(std::array::from_fn(at), soft);
    }

    /// A slab along a line on its upper side, `wide` across and `deep` below it.
    pub(crate) fn firm_slab(&mut self, from: Vec3, to: Vec3, wide: f32, deep: f32, soft: bool) {
        let along = (to - from).with_y(0.0).normalize_or(Vec3::X);
        let aside = vec3(-along.z, 0.0, along.x) * 0.5 * wide;
        let ring = [from - aside, from + aside, to + aside, to - aside];
        self.firm(std::array::from_fn(|it| ring[it % 4] - Vec3::Y * if it < 4 { 0.0 } else { deep }), soft);
    }

    /// A railing as harbours have them: posts of concrete, and two pipes through them.
    pub(crate) fn guard(&mut self, from: Vec3, to: Vec3) {
        self.firm_slab(from + Vec3::Y * 0.98, to + Vec3::Y * 0.98, 0.16, 1.0, true);
        if !self.sees(0.9) {
            return;
        }
        let count = (from.distance(to) / 2.4).ceil().max(1.0) as usize;
        for one in 0..=count {
            let foot = from.lerp(to, one as f32 / count as f32);
            self.post(foot - Vec3::Y * 0.1, vec3(0.16, 0.95, 0.16), WHITE);
            self.post(foot + Vec3::Y * 0.85, vec3(0.20, 0.13, 0.20), BLUE);
        }
        let mut kit = self.little();
        for (height, paint) in [(0.74, BLUE_STEEL), (0.40, WHITE_STEEL)] {
            let sides = kit.sides(8);
            kit.tube(&[from + Vec3::Y * height, to + Vec3::Y * height], &[0.032], sides, paint);
        }
    }

    /// A wall of dark stone that holds the ground behind it, seen from the left of the way. `foot`
    /// and `head` are its heights at both ends.
    pub(crate) fn revetment(&mut self, from: Vec2, to: Vec2, foot: [f32; 2], head: [f32; 2]) {
        let out = out_of(from, to);
        let at = |it: Vec2, y: f32| vec3(it.x, y, it.y);
        let places = [at(from, foot[0]), at(to, foot[1]), at(to, head[1]), at(from, head[0])];
        self.face_shaded(places, vec3(out.x, 0.0, out.y), [0.6, 0.6, 0.95, 0.95], STONE);
        if self.sees(0.4) {
            // Its coping sticks out a little.
            let shift = -out * 0.13;
            let (a, b) = (at(from + shift, head[0] - 0.05), at(to + shift, head[1] - 0.05));
            self.beam(a, b, 0.4, 0.14, CONCRETE);
        }
        if self.near() {
            // Rain runs out of pipes at its foot, and leaves dark streaks.
            let long = from.distance(to);
            let mut kit = self.little();
            for one in 0..(long / 3.2) as usize {
                let share = (one as f32 + 0.5) * 3.2 / long;
                let (low, high) = (foot[0] + (foot[1] - foot[0]) * share, head[0] + (head[1] - head[0]) * share);
                let height = low + 0.42 * (high - low);
                if high - low > 1.2 {
                    let place = at(from.lerp(to, share), height);
                    let way = vec3(out.x, 0.0, out.y);
                    kit.tube(&[place - way * 0.02, place + way * 0.07], &[0.045], 8, DAMP);
                }
            }
        }
    }

    /// Stairs that lead down from `top` along z to the ground at `low`.
    pub(crate) fn flight(&mut self, top: Vec3, low: f32, wide: f32, paint: Paint) {
        const TREAD: f32 = 0.30;
        let count = ((top.y - low) / 0.172).round().max(1.0) as usize;
        let rise = (top.y - low) / count as f32;
        let half = 0.5 * wide;
        // Whoever walks here goes down a slope through the middle of its steps.
        let top = top - Vec3::Y * 0.5 * rise;
        let end = top + vec3(0.0, low - top.y - 0.5 * rise, TREAD * count as f32);
        self.firm_slab(top, end, wide, 0.6, false);
        if self.sees(0.18) {
            for step in 0..count {
                let head = top.y - rise * (step as f32 + 0.5);
                let from = top.z + TREAD * step as f32;
                if step + 1 < count {
                    self.block(vec3(top.x - half, low - 0.3, from), vec3(top.x + half, head, from + TREAD), paint);
                }
            }
        } else {
            let ring = [top - Vec3::X * half, top + Vec3::X * half, end + Vec3::X * half, end - Vec3::X * half];
            self.face(ring, Vec3::Y, 0.9, paint);
            for side in [-1.0, 1.0] {
                let x = vec3(side * half, 0.0, 0.0);
                self.tri([top + x, end + x, vec3(top.x, low, top.z) + x], Vec3::X * side, 0.7, paint);
            }
        }
    }

    /// The blue foot of the walls around a building, `[x0, z0, x1, z1]`. For each side it says
    /// from where to where a door interrupts it.
    pub(crate) fn blue_foot(&mut self, [x0, z0, x1, z1]: [f32; 4], [low, high]: [f32; 2], doors: [Option<[f32; 2]>; 4]) {
        if !self.sees(0.4) {
            return;
        }
        let corners = [vec2(x0, z0), vec2(x1, z0), vec2(x1, z1), vec2(x0, z1)];
        for (side, door) in doors.into_iter().enumerate() {
            let (from, to) = (corners[side], corners[(side + 1) % 4]);
            let (out, along) = (out_of(from, to) * 0.015, (to - from).normalize());
            let whole = from.distance(to);
            let [open, shut] = door.unwrap_or([whole, whole]);
            for [a, b] in [[0.0, open], [shut, whole]] {
                if b > a {
                    self.upright(from + along * a + out, from + along * b + out, low, high, [0.6, 0.8], BLUE);
                }
            }
        }
    }

    /// Ground that was mended: an uneven patch of another paving.
    pub(crate) fn patch(&mut self, middle: Vec3, size: Vec2, paint: Paint, dice: &Dice) {
        let dice = &mut own(dice, middle);
        if self.sees(0.3 * size.min_element()) {
            let corners = [(-0.5, -0.42), (-0.1, -0.5), (0.38, -0.46), (0.5, -0.1), (0.47, 0.44), (0.05, 0.5), (-0.4, 0.45), (-0.5, 0.1)];
            let ring = corners.map(|(x, z)| {
                let uneven = vec2(dice.range(-0.05, 0.05), dice.range(-0.05, 0.05));
                middle + vec3((x + uneven.x) * size.x, 0.011, (z + uneven.y) * size.y)
            });
            self.little().fan(&ring, Vec3::Y, 0.95, paint);
        }
    }

    /// Water that stands on uneven ground, with a damp edge around it.
    pub(crate) fn puddle(&mut self, middle: Vec3, size: Vec2, dice: &Dice) {
        let dice = &mut own(dice, middle);
        if !self.sees(0.3 * size.min_element()) {
            return;
        }
        let count = if self.near() { 18 } else { 9 };
        let waves = [dice.range(0.10, 0.22), dice.range(0.05, 0.14)];
        let turns = [dice.range(0.0, 6.0), dice.range(0.0, 6.0)];
        let ring = |grow: f32, y: f32| -> Vec<Vec3> {
            let at = |step: usize| {
                let angle = step as f32 / count as f32 * std::f32::consts::TAU;
                let far = 1.0 + waves[0] * (2.0 * angle + turns[0]).sin() + waves[1] * (5.0 * angle + turns[1]).sin();
                let out = Vec2::from_angle(angle) * (0.5 * size * far + grow);
                middle + vec3(out.x, y, out.y)
            };
            (0..count).map(at).collect()
        };
        let mut kit = self.little();
        kit.fan(&ring(0.16, 0.013), Vec3::Y, 0.95, SLABS.with([0, 0, 0]).shaded(0.66));
        kit.fan(&ring(0.0, 0.017), Vec3::Y, 0.95, Paint::new(look::WATER, [104, 100, 90]).with([1, 0, 0]));
    }

    /// A lamp on a tall mast that leans over the ground in front of it.
    pub(crate) fn street_lamp(&mut self, foot: Vec3, turn: f32) {
        const TALL: f32 = 6.4;
        let mut kit = self.at(foot, turn);
        kit.lamp(vec3(0.0, TALL - 0.1, -1.7), Lamp::WARM * 11.0, 15.0);
        kit.firm_box(vec3(-0.12, 0.0, -0.12), vec3(0.12, 3.0, 0.12), true);
        if !kit.sees(1.5) {
            return;
        }
        let sides = kit.sides(8);
        kit.post(vec3(0.0, -0.1, 0.0), vec3(0.42, 0.45, 0.42), CONCRETE);
        kit.tube(&[vec3(0.0, 0.3, 0.0), vec3(0.0, 3.0, 0.0), vec3(0.0, TALL - 0.5, 0.0)], &[0.085, 0.07, 0.05], sides, GREY_STEEL);
        kit.tube(&[vec3(0.0, TALL - 0.55, 0.0), vec3(0.0, TALL, -0.25), vec3(0.0, TALL + 0.1, -1.5)], &[0.045, 0.04, 0.035], sides, GREY_STEEL);
        kit.block_shaded(vec3(-0.12, TALL + 0.04, -2.0), vec3(0.12, TALL + 0.17, -1.4), GREY_STEEL, [0.8, 1.0], false);
        kit.ceiling([-0.10, -1.97, 0.10, -1.45], TALL + 0.035, 1.0, BULB);
    }
}

/// Where one drives from the ramp onto the upper and the lower terrace.
const APRONS: [([f32; 2], f32); 2] = [([31.4, 36.4], UPPER), ([48.0, 53.0], LOWER)];

/// The drive down to the quay, with walls and railings along it.
fn drive(kit: &mut Kit<'_>) {
    let [x0, z0, x1, z1] = RAMP;
    let steps = 33;
    let at = |step: usize| z0 + (z1 - z0) * step as f32 / steps as f32;
    entrance::crossing(kit);
    kit.level([x0 - KERB, 1.2, x1 + KERB, z0], TOP, 0.95, CONCRETE);
    for step in 0..steps {
        let (a, b) = (at(step), at(step + 1));
        let (high, low) = (descent(a), descent(b));
        kit.face([vec3(x0, high, a), vec3(x1, high, a), vec3(x1, low, b), vec3(x0, low, b)], Vec3::Y, 0.95, CONCRETE);
        if kit.sees(0.5) {
            // Tyres have worn two tracks each way.
            for x in [-0.4, 1.3, 2.9, 4.6] {
                let track = [vec3(x - 0.22, high + 0.008, a), vec3(x + 0.22, high + 0.008, a), vec3(x + 0.22, low + 0.008, b), vec3(x - 0.22, low + 0.008, b)];
                kit.little().face(track, Vec3::Y, 0.95, CONCRETE.shaded(0.84));
            }
        }
    }
    // The ground lies lower beside it, or higher.
    let east = |z: f32| (TOP - 1.0 - (z - FORECOURT[1]) * 0.42).max(QUAY - 0.4);
    let west = |z: f32| {
        let terrace = if z < TERRACES[0] { UPPER } else { LOWER };
        if z < TERRACES[1] { terrace - 0.4 } else { QUAY - 0.4 }
    };
    let parts = 17;
    for part in 0..parts {
        let step = |it: usize| FORECOURT[1] + (z1 - FORECOURT[1]) * it as f32 / parts as f32;
        wall_beside(kit, x1, [step(part), step(part + 1)], &east);
    }
    // The forecourt stays level while the drive already goes down.
    let level = |_: f32| TOP - 0.4;
    walls_beside(kit, x0, [z0 + 2.0, FORECOURT[0]], &level);
    walls_beside(kit, x1, [z0 + 2.0, FORECOURT[1]], &level);
    let mut from = FORECOURT[0];
    for ([open, shut], level) in APRONS {
        walls_beside(kit, x0, [from, open], &west);
        apron(kit, [open, shut], level);
        from = shut;
    }
    walls_beside(kit, x0, [from, z1], &west);
}

fn walls_beside(kit: &mut Kit<'_>, x: f32, [from, to]: [f32; 2], ground: &dyn Fn(f32) -> f32) {
    // The ground beside it changes its height at the walls between the terraces.
    let mut stops: Vec<f32> = vec![from];
    stops.extend(TERRACES.into_iter().filter(|it| (from + 0.5..to - 0.5).contains(it)));
    stops.push(to);
    for pair in stops.windows(2) {
        let count = ((pair[1] - pair[0]) / 3.6).ceil().max(1.0) as usize;
        for one in 0..count {
            let at = |it: usize| pair[0] + (pair[1] - pair[0]) * it as f32 / count as f32;
            wall_beside(kit, x, [at(one), at(one + 1)], ground);
        }
    }
    // A pillar at each of its ends.
    let side = if x > 0.0 { 1.0 } else { -1.0 };
    for z in [from, to] {
        let high = (descent(z) + 0.22).max(ground(z) + 0.62) + 0.35;
        let foot = vec3(x + side * 0.5 * KERB, ground(z).min(descent(z)) - 0.2, z);
        kit.post(foot, vec3(0.5, high - foot.y, 0.5), WHITE);
        if kit.sees(0.5) {
            kit.post(foot.with_y(high), vec3(0.6, 0.1, 0.6), BLUE);
        }
    }
}

/// A piece of the wall beside the drive, on the outer side of `x`, with a railing on it wherever
/// the ground behind it lies much lower.
fn wall_beside(kit: &mut Kit<'_>, x: f32, [from, to]: [f32; 2], ground: &dyn Fn(f32) -> f32) {
    let side = if x > 0.5 * (RAMP[0] + RAMP[2]) { 1.0 } else { -1.0 };
    let outer = x + side * KERB;
    let head = [descent(from) + 0.22, descent(to) + 0.22];
    let foot = [ground(from + 0.01), ground(to - 0.01)];
    // A higher terrace needs a wall towards the drive instead.
    let head = [head[0].max(foot[0] + 0.62), head[1].max(foot[1] + 0.62)];
    let at = |x: f32, y: f32, z: f32| vec3(x, y, z);
    let below = [descent(from) - 0.2, descent(to) - 0.2];
    kit.face([at(outer, foot[0], from), at(outer, foot[1], to), at(outer, head[1], to), at(outer, head[0], from)], Vec3::X * side, 0.8, STONE);
    kit.face([at(x, below[0], from), at(x, below[1], to), at(x, head[1], to), at(x, head[0], from)], Vec3::X * -side, 0.85, CONCRETE);
    kit.face([at(x, head[0], from), at(outer, head[0], from), at(outer, head[1], to), at(x, head[1], to)], Vec3::Y, 0.95, WHITE);
    let drop = 0.5 * (descent(from) + descent(to)) - 0.5 * (foot[0] + foot[1]) - 0.4;
    if drop.abs() > 0.45 {
        let middle = 0.5 * (x + outer);
        kit.guard(at(middle, head[0], from), at(middle, head[1], to));
    }
}

/// Where the drive and a terrace beside it meet.
fn apron(kit: &mut Kit<'_>, [from, to]: [f32; 2], level: f32) {
    let steps = 4;
    let (near, far) = (RAMP[0] + 0.02, RAMP[0] - 3.4);
    for step in 0..steps {
        let at = |it: usize| from + (to - from) * it as f32 / steps as f32;
        let (a, b) = (at(step), at(step + 1));
        kit.face([vec3(near, descent(a), a), vec3(near, descent(b), b), vec3(far, level + 0.01, b), vec3(far, level + 0.01, a)], Vec3::Y, 0.95, CONCRETE);
    }
    for z in [from, to] {
        let places = [vec3(near, descent(z), z), vec3(far, level + 0.01, z), vec3(far, level - 0.2, z), vec3(near, level - 0.2, z)];
        kit.face(places, if z == from { Vec3::NEG_Z } else { Vec3::Z }, 0.7, CONCRETE);
    }
}

/// What grows on the slope between the forecourt in the east and the yard.
fn slope(kit: &mut Kit<'_>) {
    let mut dice = Dice::new(29);
    let height = |z: f32| {
        let t = ((z - FORECOURT[1]) / (SLOPE - FORECOURT[1])).clamp(0.0, 1.0);
        TOP - 0.1 + (QUAY + 0.12 - TOP + 0.1) * t * t * (3.0 - 2.0 * t)
    };
    for (asset, x, z, scale) in [
        ("coconut_palm", 12.0, 24.0, 1.0),
        ("coconut_palm", 18.5, 29.5, 1.1),
        ("coconut_palm", 27.0, 23.0, 0.95),
        ("banana", 23.0, 31.0, 1.0),
        ("banana", 24.4, 32.2, 0.9),
        ("frangipani", 9.8, 33.5, 0.9),
        ("shrub", 14.0, 31.0, 1.2),
        ("shrub", 21.0, 22.0, 1.3),
        ("shrub", 28.6, 31.0, 1.4),
        ("shrub", 15.5, 21.0, 1.1),
        ("shrub", 8.6, 26.0, 1.2),
        ("shrub", 11.0, 36.0, 1.0),
    ] {
        kit.plant(asset, vec3(x, height(z) - 0.05, z), scale, dice.seed());
    }
    // A gutter of concrete brings the rain down to the yard.
    let steps = 8;
    for step in 0..steps {
        let at = |it: usize| FORECOURT[1] + (SLOPE - FORECOURT[1]) * it as f32 / steps as f32;
        let (a, b) = (at(step), at(step + 1));
        for x in [16.2, 16.9] {
            kit.little().beam(vec3(x, height(a) + 0.04, a), vec3(x, height(b) + 0.04, b), 0.14, 0.22, CONCRETE);
        }
        kit.little().beam(vec3(16.55, height(a) - 0.03, a), vec3(16.55, height(b) - 0.03, b), 0.6, 0.08, DAMP);
    }
}

/// The upper terrace: two stalls that sell food, and tables with a view over the boats.
fn upper_terrace(kit: &mut Kit<'_>) {
    let (from, to) = (FORECOURT[0], TERRACES[0]);
    let right = RAMP[0] - KERB;
    kit.level([WEST, from, right, to], UPPER, 0.95, SLABS);
    bed(kit, [from, to]);
    kit.revetment(vec2(right, to), vec2(WEST, to), [LOWER - 0.4; 2], [UPPER; 2]);
    kit.guard(vec3(WEST + 2.4, UPPER, to - 0.25), vec3(right - 0.2, UPPER, to - 0.25));
    stairs_between(kit, from, TOP, UPPER);
    let mut dice = Dice::new(41);
    for (x, seed) in [(-25.2, 11), (-15.6, 26)] {
        stall(kit, vec3(x, UPPER, 32.5), vec2(8.6, 9.6), seed);
    }
    kit.tables([-27.0, 35.0, -8.0, 40.5], UPPER, 6, &mut dice);
    kit.bunting(vec3(-30.4, UPPER + 3.7, 40.2), vec3(-6.4, UPPER + 3.9, 41.6), 0.8, &mut dice);
    kit.bunting(vec3(-28.8, UPPER + 2.7, 33.4), vec3(-6.4, UPPER + 3.9, 41.6), 0.9, &mut dice);
    kit.street_lamp(vec3(-6.4, UPPER, 41.8), 0.0);
    kit.plant("coconut_palm", vec3(-30.2, UPPER, 40.5), 0.95, dice.seed());
    kit.plant("round_tree", vec3(-6.8, UPPER, 27.0), 0.7, dice.seed());
    wear(
        kit,
        UPPER,
        &[
            [-10.6, 22.15, -3.2, 22.15],
            [WEST + 0.12, 29.0, WEST + 0.12, 42.6],
            [-30.2, 42.55, -3.2, 42.55],
            [right - 0.12, 23.0, right - 0.12, 31.0],
        ],
        &[[-12.4, 35.6, -7.4, 39.9], [-22.2, 33.9, -18.0, 37.4], [-29.6, 37.6, -25.8, 41.8], [-9.6, 23.6, -4.4, 26.8]],
        &mut dice,
    );
    for (x, z, wide, deep, tar) in [(-13.4, 40.8, 3.2, 1.9, false), (-5.4, 34.0, 2.4, 4.0, true), (-20.4, 38.6, 1.8, 2.6, false)] {
        kit.patch(vec3(x, UPPER, z), vec2(wide, deep), if tar { TAR } else { CONCRETE.shaded(0.9) }, &dice);
    }
    for (x, z, wide, deep, shade) in [(-27.2, 33.8, 2.8, 1.5, 0.78), (-17.8, 34.0, 2.2, 1.3, 0.8), (-9.2, 29.7, 1.7, 2.1, 0.78), (-23.6, 40.2, 1.5, 1.2, 0.84)] {
        kit.stain(vec3(x, UPPER, z), vec2(wide, deep), (SLABS.with([0, 0, 0]), shade), &dice);
    }
    for (x, z, wide, deep) in [(-11.4, 33.8, 1.7, 1.0), (-30.4, 35.6, 1.2, 1.9)] {
        kit.puddle(vec3(x, UPPER, z), vec2(wide, deep), &dice);
    }
}

/// The lower terrace with the office of the harbour.
fn lower_terrace(kit: &mut Kit<'_>) {
    let [from, to] = TERRACES;
    let right = RAMP[0] - KERB;
    kit.level([WEST, from, right, to], LOWER, 0.95, SLABS);
    bed(kit, [from, to]);
    kit.revetment(vec2(right, to), vec2(WEST, to), [QUAY - 0.4; 2], [LOWER; 2]);
    kit.guard(vec3(WEST + 2.4, LOWER, to - 0.25), vec3(right - 0.2, LOWER, to - 0.25));
    stairs_between(kit, from, UPPER, LOWER);
    stairs_between(kit, to, LOWER, QUAY);
    office(&mut kit.at(vec3(-20.5, LOWER, 50.4), 0.0));
    kit.lamp(vec3(-20.5, LOWER + 3.2, 55.2), Lamp::WARM * 3.0, 7.0);
    let mut dice = Dice::new(57);
    kit.street_lamp(vec3(-9.0, LOWER, 62.8), 0.0);
    kit.plant("frangipani", vec3(-9.2, LOWER, 57.4), 0.95, dice.seed());
    kit.plant("coconut_palm", vec3(-29.6, LOWER, 60.4), 1.05, dice.seed());
    flagpole(&mut kit.at(vec3(-12.6, LOWER, 60.6), 0.0));
    wear(
        kit,
        LOWER,
        &[
            [-30.2, 43.15, -3.2, 43.15],
            [WEST + 0.12, 50.0, WEST + 0.12, 63.6],
            [-27.2, 56.55, -13.8, 56.55],
            [-30.2, 63.55, -3.2, 63.55],
        ],
        &[[-12.4, 45.8, -7.8, 50.4], [-24.4, 57.4, -19.2, 62.2], [-10.8, 52.4, -6.0, 55.2], [-30.8, 45.0, -28.2, 49.6]],
        &mut dice,
    );
    for (x, z, wide, deep, tar) in [(-16.2, 59.8, 3.4, 2.2, false), (-5.8, 50.6, 2.6, 4.0, true)] {
        kit.patch(vec3(x, LOWER, z), vec2(wide, deep), if tar { TAR } else { CONCRETE.shaded(0.9) }, &dice);
    }
    for (x, z, wide, deep, shade) in [(-8.7, 45.9, 2.3, 1.5, 0.77), (-20.5, 58.2, 2.4, 1.6, 0.86)] {
        kit.stain(vec3(x, LOWER, z), vec2(wide, deep), (SLABS.with([0, 0, 0]), shade), &dice);
    }
    for (x, z, wide, deep) in [(-24.0, 60.6, 2.2, 1.3), (-11.0, 48.4, 1.4, 1.1)] {
        kit.puddle(vec3(x, LOWER, z), vec2(wide, deep), &dice);
    }
}

/// Stairs along the wall in the west, down from the end of a terrace at `z`.
fn stairs_between(kit: &mut Kit<'_>, z: f32, high: f32, low: f32) {
    let x = WEST + 1.15;
    kit.flight(vec3(x, high, z), low, 1.9, CONCRETE);
    let run = 0.3 * ((high - low) / 0.172).round();
    kit.guard(vec3(x + 1.05, high, z + 0.1), vec3(x + 1.05, low, z + run));
}

/// The earth on top of the wall in the west, from which the hill rises.
fn bed(kit: &mut Kit<'_>, [from, to]: [f32; 2]) {
    let high = west_wall(from + 0.1);
    let low = if from < TERRACES[0] { UPPER } else { LOWER };
    kit.revetment(vec2(WEST, from), vec2(WEST, to), [low - 0.4; 2], [high; 2]);
    kit.level([WEST - BED, from, WEST - 0.3, to], high - 0.04, 0.9, SOIL);
    // Its end above the next terrace.
    kit.revetment(vec2(WEST, to), vec2(WEST - BED, to), [west_wall(to + 0.1) - 0.5; 2], [high; 2]);
    let mut dice = Dice::new(from as u32);
    let count = ((to - from) / 2.6) as usize;
    for one in 0..count {
        let z = from + (to - from) * (one as f32 + dice.range(0.2, 0.8)) / count as f32;
        let place = vec3(WEST - dice.range(0.7, BED - 0.5), high - 0.08, z);
        kit.plant(dice.pick(&["shrub", "shrub", "fern", "taro"]), place, dice.range(0.8, 1.4), dice.seed());
    }
}

/// A stall like those along the streets, which looks towards the sea.
fn stall(kit: &mut Kit<'_>, front: Vec3, size: Vec2, seed: u32) {
    let known = [kit.mesh.facts.hooks.len(), kit.mesh.facts.ways_in.len()];
    let lot = Lot {
        owner: studio_core::Id::default(),
        kind: studio_core::BuildingKind::Warung,
        seed,
        front: Vec2::ZERO,
        into: Vec2::Y,
        width: size.x,
        depth: size.y,
        level: 0.0,
        low: 0.0,
        street: 0.0,
        uphill: Vec2::Y,
        manner: Manner { tradition: 0.4, floors: 1.0, urban: 0.3, mess: 0.4, signs: 0.0 },
        inner: false,
        in_park: false,
        verge: 1.8,
        hand: seed * 7,
    };
    crate::shop::warung(&mut kit.at(front + Vec3::Y * 0.03, std::f32::consts::PI), &lot);
    // Its cables and its door are nothing for the street.
    kit.mesh.facts.hooks.truncate(known[0]);
    kit.mesh.facts.ways_in.truncate(known[1]);
}

/// The office of the harbour: one storey in white and blue below a tiled roof, with a porch towards
/// the sea.
fn office(kit: &mut Kit<'_>) {
    let half = vec2(6.2, 3.6);
    let (floor, tall) = (0.3, 3.5);
    let shade = Shade { ground: Some(floor), eaves: Some(tall) };
    let window = |middle: f32| Opening::new(middle, 1.5, 0.9, 1.3, Fill::Window { frame: BLUE_STEEL, panes: [3, 1] });
    let door = Opening::new(6.2, 1.5, 0.0, 2.2, Fill::Door(Paint::new(look::PAINT, [48, 90, 128])));
    let area = [-half.x, -half.y, half.x, half.y];
    kit.block(vec3(-half.x - 0.5, -0.4, -half.y - 0.3), vec3(half.x + 0.5, floor, half.y + 2.4), CONCRETE);
    kit.walls(area, [floor, tall], WHITE, shade, [&[window(3.0), window(9.4)], &[window(3.6)], &[window(2.6), door, window(9.8)], &[window(3.6)]]);
    kit.blue_foot(area, [floor, floor + 0.85], [None, None, Some([5.45, 6.95]), None]);
    if kit.sees(0.3) {
        for x in [-half.x - 0.1, -2.1, 2.1, half.x + 0.1] {
            kit.post(vec3(x, floor, half.y + 2.0), vec3(0.26, 0.85, 0.26), BLUE);
            kit.post(vec3(x, floor + 0.85, half.y + 2.0), vec3(0.22, tall - floor - 0.85, 0.22), WHITE);
        }
    }
    kit.hip(&Roof {
        middle: vec2(0.0, 1.0),
        half: half + vec2(0.9, 1.9),
        eaves: tall,
        rise: 2.5,
        cover: TILED,
        thick: 0.05,
        under: Under::Soffit(half, WHITE),
        board: Paint::new(look::WOOD, [52, 92, 128]),
        ridge: TILED.shaded(0.85),
        crown: None,
    });
    // Over the porch, which only one side of the house has.
    if kit.sees(0.4) {
        kit.ceiling([-half.x, half.y, half.x, half.y + 1.0], tall - 0.02, 0.45, WHITE);
    }
    signs::name(&mut kit.at(vec3(0.0, tall - 0.62, half.y + 2.14), std::f32::consts::PI), "KANTOR PELABUHAN", [3.6, 0.46]);
}

/// A white mast with the flag of the country, red over white.
fn flagpole(kit: &mut Kit<'_>) {
    if !kit.sees(1.4) {
        return;
    }
    let tall = 9.0;
    let sides = kit.sides(8);
    for (step, wide) in [(0.0, 1.5), (0.22, 1.0), (0.44, 0.6)] {
        kit.post(vec3(0.0, step - 0.1, 0.0), vec3(wide, 0.32, wide), WHITE);
    }
    kit.tube(&[vec3(0.0, 0.6, 0.0), vec3(0.0, tall, 0.0)], &[0.055, 0.03], sides, WHITE_STEEL);
    let steps = if kit.near() { 7 } else { 3 };
    let at = |step: usize, y: f32| {
        let t = step as f32 / steps as f32;
        vec3(1.9 * t, y - 0.18 * t * t, 0.16 * (t * 5.5).sin() * t.sqrt())
    };
    for (low, high, colour) in [(tall - 0.72, tall - 0.12, [190, 30, 34]), (tall - 1.32, tall - 0.72, [232, 230, 222])] {
        let cloth = Paint::new(look::CLOTH, colour);
        for step in 0..steps {
            let places = [at(step, low), at(step + 1, low), at(step + 1, high), at(step, high)];
            let uvs = places.map(|it| vec2(it.x, it.y));
            kit.quad(places, Vec3::NEG_Z, uvs, [0.95; 4], cloth);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::harbour::{DECK, PIER};

    #[test]
    fn nothing_stands_on_the_way_from_the_gate_to_the_end_of_the_pier() {
        let mut mesh = Mesh::default();
        harbour(&mut Kit::new(&mut mesh, Detail::Near, Vec3::ZERO, vec2(0.0, 1.0)));
        // This kit looks south to north along z, with x turned around.
        let own = |it: [f32; 3]| vec3(-it[0], it[1], it[2]);
        let width = 1.1;
        let line = [vec2(2.0, 0.0), vec2(2.0, 76.0), vec2(PIER, 112.0), vec2(PIER, 198.0)];
        for corner in &mesh.corners {
            let at = own(corner.position);
            let place = vec2(at.x, at.z);
            let away = line.windows(2).map(|it| {
                let along = it[1] - it[0];
                let share = ((place - it[0]).dot(along) / along.length_squared()).clamp(0.0, 1.0);
                place.distance(it[0] + along * share)
            });
            if away.fold(f32::MAX, f32::min) < width {
                let floor = if at.z < RAMP[3] { descent(at.z) } else { studio_core::harbour::deck(at.z) };
                let above = at.y - floor;
                assert!(!(0.25..2.2).contains(&above), "{at} stands in the way, {above} m above the ground");
            }
        }
        const { assert!(DECK < QUAY) };
    }
}
