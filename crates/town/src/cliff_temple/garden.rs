//! The garden between the car park and the foot of the stairs: the avenue with its walls and pillars, the pond below two arches
//! of concrete that cross and carry a giant, the pavilions, and everything that grows on the headland.

use std::f32::consts::{FRAC_PI_4, PI, TAU};
use std::sync::LazyLock;

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::cliff_temple::{self as plan, AVENUE, BASE, POND, POND_ROUND};
use studio_core::harbour::Area;

use super::courts::floor;
use super::halls::{GREY_TILES, Hall, Posts};
use super::stones::{CEMENT, LIMESTONE, RUBBLE, around};
use crate::dice::Dice;
use crate::mesh::{Kit, Outline, Paint, Step, look};

/// Concrete that was swept with a broom before it set.
pub(super) const PATH: Paint = Paint::new(look::CONCRETE, [138, 134, 124]).aged(0.6).with([3, 0, 0]);
/// The arches were painted white once, and rain has run down them ever since.
const ARCH: Paint = Paint::new(look::PLASTER, [224, 221, 211]).aged(0.75);
/// The forms of the asset `shrub` with small leaves, and those that flower: see green.rs.
const GREEN: [u32; 3] = [0, 1, 2];
const BLOOMING: [u32; 2] = [3, 4];
/// How many forms it has.
const FORMS: u32 = 8;

pub(super) fn avenue(kit: &mut Kit<'_>) {
    let dice = Dice::new(9811);
    let [x0, z0, x1, z1] = AVENUE;
    let mut kit = kit.at(Vec3::Y * BASE, 0.0);
    floor(&mut kit, [x0, z0, x1, z1], PATH);
    let at = |x: f32, z: f32| vec3(x, 0.0, z);
    // On the left it is open where the way to the stage begins.
    for (x, runs) in [(x0 - 0.19, &[[z0 + 0.3, 65.9], [68.9, z1 - 0.3]] as &[[f32; 2]]), (x1 + 0.19, &[[z0 + 0.3, z1 - 0.3]])] {
        for &[from, to] in runs {
            kit.rubble_wall(&[at(x, from), at(x, to)], 0.86, RUBBLE);
            let bays = ((to - from) / 4.4).round().max(1.0) as usize;
            for one in 0..=bays {
                kit.garden_pillar(at(x, from + (to - from) * one as f32 / bays as f32), 2.15);
            }
        }
    }
    // Bougainvillea grows over the walls from behind.
    for (x, from, to) in [(x0 - 1.0, 53.0, 65.2), (x1 + 1.0, 53.0, 71.6)] {
        kit.hedge(at(x, from), at(x, to), 1.0, 0.95, true, &dice);
    }
    for z in [56.0, 63.6, 70.6] {
        for x in [x0 + 0.4, x1 - 0.4] {
            kit.lantern_of_stone(at(x, z));
        }
    }
}

/// The long pavilion in the south of the garden, behind a row of pillars and flowers.
pub(super) fn pavilion(kit: &mut Kit<'_>) {
    let dice = Dice::new(9812);
    let mut kit = kit.at(Vec3::Y * (BASE - 0.05), 0.0);
    let bale = Hall { half: vec2(7.2, 4.2), floor: 0.52, tall: 2.7, posts: [6, 4], kind: Posts::Wood, cover: GREY_TILES, over: 1.25, rise: 3.1, crown: 0.8 };
    kit.at(vec3(-17.4, 0.0, 58.6), 0.0).open_hall(&bale);
    let at = |x: f32, z: f32| vec3(x, 0.0, z);
    let (from, to) = (-25.8, -8.2);
    for (a, b) in [(from, -18.6), (-16.2, to)] {
        kit.rubble_wall(&[at(a, 51.4), at(b, 51.4)], 0.62, RUBBLE);
        kit.hedge(at(a + 0.4, 50.5), at(b - 0.4, 50.5), 0.9, 0.9, true, &dice);
        for one in 0..=3 {
            kit.garden_pillar(at(a + (b - a) * one as f32 / 3.0, 51.4), 2.3);
        }
    }
    // Slabs lie in the grass from the plaza to its stairs.
    for step in 0..6 {
        let z = 48.2 + step as f32 * 1.06;
        kit.stepping_stone(at(-17.4, z), vec2(1.5, 0.86), 0.02 * (step % 2) as f32 - 0.02);
    }
    for (x, z, asset, scale) in [(-10.6, 47.4, "frangipani", 0.95), (-14.4, 46.4, "frangipani", 0.85), (-21.4, 46.8, "frangipani", 0.9), (-25.2, 48.6, "frangipani", 1.0)] {
        kit.round_bed(at(x, z), 1.05, 0.42, asset, scale, &dice);
    }
}

/// The pond, with the arches that cross above it.
pub(super) fn pond(kit: &mut Kit<'_>) {
    const RIM: [f32; 2] = [4.75, 5.15];
    const DEEP: f32 = 0.62;
    let dice = Dice::new(9813);
    let mut kit = kit.at(vec3(POND.x, BASE, POND.y), 0.0);
    // The paving around it, down to below the lawn.
    kit.ring_of(Vec3::ZERO, [RIM[0] + 0.1, POND_ROUND], [0.0, TAU], PATH);
    kit.drum_of(Vec3::ZERO, POND_ROUND, [-1.0, 0.0], [0.0, TAU], 1.0, CEMENT);
    // Its rim is as green as the water.
    let green = Paint::new(look::PARAS, [112, 138, 112]).aged(0.5);
    kit.kerb_ring(Vec3::ZERO, RIM, 0.36, green);
    for one in 0..16 {
        let mut kit = kit.at(Vec3::ZERO, TAU * one as f32 / 16.0);
        kit.solid(vec3(-1.02, -0.6, -RIM[1]), vec3(1.02, 0.36, -RIM[0]), true);
    }
    kit.drum_of(Vec3::ZERO, RIM[0], [-DEEP, 0.3], [0.0, TAU], -1.0, green.shaded(0.8));
    kit.ring_of(Vec3::Y * -DEEP, [0.0, RIM[0]], [0.0, TAU], green.shaded(0.5));
    kit.ring_of(Vec3::Y * 0.10, [0.0, RIM[0] - 0.004], [0.0, TAU], Paint::new(look::WATER, [58, 88, 72]).with([1, 0, 0]));
    // An eagle of dark stone in its middle, from whose foot the water runs.
    let high = kit.plinth_of(Vec3::ZERO, 0.72, 1.15);
    kit.at(Vec3::Y * high, 0.0).garuda(1.9);
    if kit.near() {
        // Each jet is a thread at first, and breaks up into drops on its way.
        const PARTS: usize = 26;
        let water = Paint::new(look::PAINT, [206, 218, 222]).aged(0.0).with([235, 0, 0]);
        let mut kit = kit.little();
        for one in 0..8 {
            let out = around(TAU * (one as f32 + 0.5) / 8.0);
            let at = |t: f32| out * (0.8 + 1.5 * t) + Vec3::Y * (0.98 + 0.9 * t - 1.75 * t * t);
            let mut luck = Dice::new(9871 + one);
            for part in 0..PARTS {
                let from = part as f32 / PARTS as f32;
                let breaks = ((from - 0.42) / 0.58).max(0.0);
                let full = 1.0 - breaks * luck.range(0.55, 0.95);
                let starts = from + breaks * luck.range(0.0, 0.5) / PARTS as f32;
                kit.tube(&[at(starts), at(starts + full / PARTS as f32)], &[0.0065 - 0.002 * from], 4, water);
            }
        }
    }

    // Two arches stand on four feet, and cross in the middle.
    const REACH: f32 = 6.35;
    const HIGH: f32 = 5.55;
    let steps = match kit.detail {
        crate::mesh::Detail::Near => 30,
        crate::mesh::Detail::Middle => 18,
        _ => 10,
    };
    for turn in [FRAC_PI_4, 3.0 * FRAC_PI_4] {
        let mut kit = kit.at(Vec3::ZERO, turn);
        let at = |share: f32, out: f32, z: f32| {
            let angle = PI * share;
            let thick = 0.62 - 0.20 * angle.sin();
            let way = vec2(-angle.cos() * REACH, angle.sin() * HIGH);
            let normal = vec2(-angle.cos() * HIGH, angle.sin() * REACH).normalize();
            let place = way + normal * out * 0.5 * thick;
            vec3(place.x, place.y - 0.25 * (1.0 - angle.sin()), z * (0.62 - 0.10 * angle.sin()))
        };
        // The second one ends a hair lower where they cross.
        let half = if turn > 1.0 { 0.985 } else { 1.0 };
        for step in 0..steps {
            let (a, b) = (step as f32 / steps as f32, (step + 1) as f32 / steps as f32);
            let middle = at(0.5 * (a + b), 0.0, 0.0);
            for side in [-1.0, 1.0f32] {
                let out = (at(0.5 * (a + b), side, 0.0) - middle).normalize_or(Vec3::Y);
                kit.face([at(a, side * half, -1.0), at(b, side * half, -1.0), at(b, side * half, 1.0), at(a, side * half, 1.0)], out, if side > 0.0 { 1.0 } else { 0.55 }, ARCH);
                kit.face([at(a, -half, side), at(b, -half, side), at(b, half, side), at(a, half, side)], Vec3::Z * side, 0.85, ARCH);
            }
        }
        for side in [-1.0, 1.0f32] {
            // Their feet.
            let step = |height: f32, grow: f32| Step { height, grow, paint: CEMENT };
            kit.stack(vec3(side * REACH, 0.0, 0.0), &Outline::rectangle(vec2(0.52, 0.78)), &[step(-0.3, 0.06), step(0.30, 0.06), step(0.42, -0.04)], [0.7, 0.95]);
            kit.solid(vec3(side * REACH - 0.5, 0.0, -0.75), vec3(side * REACH + 0.5, 1.6, 0.75), false);
        }
    }
    let step = |height: f32, grow: f32| Step { height, grow, paint: ARCH };
    let crossing = [step(-0.72, -0.20), step(-0.42, -0.20), step(-0.42, 0.0), step(0.24, 0.0), step(0.24, 0.12), step(0.44, 0.12), step(0.44, -0.12), step(0.66, -0.16)];
    kit.stack(Vec3::Y * HIGH, &Outline::rectangle(Vec2::splat(0.95)), &crossing, [0.6, 1.0]);
    // The giant whom an army of monkeys fights.
    kit.at(Vec3::Y * (HIGH + 0.64), 0.0).giant_and_monkeys(3.9);
    // Small ones climb up to him along the arches.
    for (turn, share) in [(FRAC_PI_4, 0.33), (FRAC_PI_4, 0.70), (3.0 * FRAC_PI_4, 0.30), (3.0 * FRAC_PI_4, 0.66)] {
        let angle = PI * share;
        let place = vec3(-angle.cos() * REACH, angle.sin() * HIGH + 0.16, 0.0);
        let facing = if share < 0.5 { -std::f32::consts::FRAC_PI_2 } else { std::f32::consts::FRAC_PI_2 };
        kit.at(Vec3::ZERO, turn).white_monkey(place, facing);
    }

    // A monkey drinks, and another one has had enough.
    kit.macaque(around(0.75) * 4.95 + Vec3::Y * 0.36, 0.75 + PI, 0.95);
    kit.macaque(around(4.3) * 4.95 + Vec3::Y * 0.36, 4.0, 1.05);
    // Benches and flowers around it, but not where one comes in from the plaza.
    for one in 0..14 {
        let angle = -1.05 + 0.30 * one as f32 - if one > 6 { 0.0 } else { 0.2 };
        if one % 5 == 2 {
            let at = around(angle + 1.6) * (POND_ROUND - 0.55);
            kit.stone_seat(at, -(angle + 1.6), 1.7);
        }
    }
    let mut last: Option<Vec3> = None;
    for one in 0..=26 {
        // From the right of the way in once around to its left.
        let angle = -0.35 + 5.25 * one as f32 / 26.0;
        let at = around(angle) * (POND_ROUND + 0.75);
        if let Some(before) = last {
            kit.hedge(before - Vec3::Y * 0.12, at - Vec3::Y * 0.12, 1.0, 1.15, true, &dice.fork(one));
        }
        last = Some(at);
    }
    for angle in [0.9, 2.45, 4.0] {
        kit.lantern_of_stone(around(angle) * (POND_ROUND - 0.5));
    }
}

pub(super) fn square_hall(kit: &mut Kit<'_>) {
    let mut kit = kit.at(vec3(42.2, BASE - 0.05, 60.0), 0.0);
    kit.arched_hall();
    // A path of slabs from the pond.
    for step in 0..3 {
        kit.stepping_stone(vec3(-7.6 + 1.05 * step as f32, 0.0, 0.6), vec2(0.84, 1.3), 0.02 * (step % 2) as f32 - 0.02);
    }
}

/// Something that grows on the headland.
struct Plant {
    asset: &'static str,
    place: Vec3,
    scale: f32,
    luck: u32,
}

/// Everything that nobody planted, and the trees between the paths. It is the same whatever is looked at, and takes a while to
/// find, so it is found once.
static WILD: LazyLock<Vec<Plant>> = LazyLock::new(|| {
    let mut found: Vec<Plant> = Vec::new();
    let mut dice = Dice::new(9820);
    // How many tries, how far they stay from the paving and from each other, how close they go to the edge, and what they are.
    let kinds: [(usize, f32, f32, f32, &[(&'static str, f32, [f32; 2])]); 4] = [
        (620, 2.6, 6.2, -6.0, &[("frangipani", 0.34, [0.8, 1.35]), ("slim_tree", 0.20, [0.45, 0.75]), ("round_tree", 0.26, [0.38, 0.62]), ("flame_tree", 0.09, [0.5, 0.75]), ("sapling", 0.11, [0.8, 1.2])]),
        (1500, 1.1, 1.7, -2.4, &[("shrub", 0.72, [0.7, 1.5]), ("sapling", 0.13, [0.5, 0.9]), ("fern", 0.15, [0.7, 1.2])]),
        (1700, 0.7, 1.15, -1.6, &[("tall_grass", 0.62, [0.7, 1.25]), ("grass", 0.24, [0.9, 1.4]), ("weed", 0.14, [0.7, 1.1])]),
        (160, 1.3, 4.5, -1.8, &[("boulder", 0.55, [0.25, 0.7]), ("mossy_boulder", 0.45, [0.25, 0.6])]),
    ];
    for (tries, free, apart, edge, assets) in kinds {
        let first = found.len();
        for _ in 0..tries {
            let at = vec2(dice.range(-124.0, 134.0), dice.range(1.0, 112.0));
            if plan::beyond_paving(at) < free || plan::beyond_rim(at) > edge {
                continue;
            }
            // The lawns of the garden stay as somebody mows them, and nothing stands in the pavilions.
            let mown = at.x > -28.0 && at.x < 57.0 && at.y < 72.0;
            let built = [[-26.5, 53.0, -8.4, 64.5], [36.0, 54.0, 48.5, 66.2], [3.5, 52.5, 10.5, 58.5]].iter().any(|it: &Area| at.x > it[0] && at.x < it[2] && at.y > it[1] && at.y < it[3]);
            if built || (mown && (assets[0].0 != "frangipani" || dice.chance(0.45))) {
                continue;
            }
            let (ground, share) = plan::ground(at);
            if share < 0.35 || found[first..].iter().any(|it| vec2(it.place.x, it.place.z).distance(at) < apart) {
                continue;
            }
            let (asset, _, [least, most]) = dice.weigh(&assets.iter().map(|it| (*it, it.1)).collect::<Vec<_>>());
            let mut luck = dice.seed();
            if asset == "shrub" {
                // Most are dry bush with small leaves. A few flower.
                let forms: &[u32] = if dice.chance(0.16) { &BLOOMING } else { &GREEN };
                luck = luck - luck % FORMS + dice.pick(forms);
            }
            found.push(Plant { asset, place: vec3(at.x, ground - 0.05, at.y), scale: dice.range(least, most), luck });
        }
    }
    found
});

/// What grows in one part of the headland.
pub(super) fn grows(kit: &mut Kit<'_>, [x0, z0, x1, z1]: Area) {
    for it in WILD.iter().filter(|it| it.place.x >= x0 && it.place.x < x1 && it.place.z >= z0 && it.place.z < z1) {
        kit.plant(it.asset, it.place, it.scale, it.luck);
        if matches!(it.asset, "slim_tree" | "round_tree" | "flame_tree" | "frangipani") {
            kit.firm_post(it.place, [0.34 * it.scale.max(0.6), 2.4]);
        }
    }
}

impl Kit<'_> {
    /// Shrubs close beside each other from one place to another, `wide` metres deep and about so high.
    pub(super) fn hedge(&mut self, from: Vec3, to: Vec3, wide: f32, high: f32, blooming: bool, dice: &Dice) {
        let mut dice = dice.fork((from.x * 11.0 + from.z * 5.0).abs() as u32 + 3);
        let long = from.distance(to);
        let count = (long / 0.62).round().max(1.0) as usize;
        let along = (to - from).normalize_or(Vec3::X);
        let aside = vec3(-along.z, 0.0, along.x);
        for one in 0..count {
            let place = from.lerp(to, (one as f32 + dice.range(0.2, 0.8)) / count as f32) + aside * dice.range(-0.26, 0.26) * wide;
            let forms: &[u32] = if blooming && dice.chance(0.72) { &BLOOMING } else { &GREEN };
            let luck = dice.seed();
            self.plant("shrub", place - Vec3::Y * 0.06, high * dice.range(0.78, 1.12), luck - luck % FORMS + dice.pick(forms));
        }
    }

    /// A slab of stone that lies in the grass.
    fn stepping_stone(&mut self, middle: Vec3, size: Vec2, high: f32) {
        if self.sees(0.8) {
            let half = 0.5 * size;
            self.block(middle + vec3(-half.x, -0.5, -half.y), middle + vec3(half.x, 0.06 + high, half.y), LIMESTONE);
        }
    }
}
