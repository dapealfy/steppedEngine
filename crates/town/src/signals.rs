//! The poles with the traffic lights, as they stand in Bali: a tall grey pole with
//! an arm over the lanes, which two thin ropes hold up from its top. On the arm lies
//! a black box with three lamps, red on the left, and upright ones hang on the pole.
//! It stands between the line where its traffic stops and the crossing for people on
//! foot: on the end of the planted middle, in front of a warrior of stone, where a
//! road has one, and else at the kerb. The lamps know when they are on: see `shines`
//! in town.wgsl.

use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::structures::MEDIAN;
use studio_core::{Approach, HeightField, Network, Pavement, Timing, right_of};

use crate::carving::Masonry;
use crate::dice::Dice;
use crate::lines::{Cable, CableKind};
use crate::mesh::{Detail, Facts, Kit, Paint, Plant, look};
use crate::statue::{limb, lump};

/// How high the arm is above the foot of its pole, how much higher that ends, and
/// how high the middle of the lights on the pole is, in metres.
const ARM: f32 = 5.7;
const ABOVE: f32 = 0.9;
const LIGHTS: f32 = 3.8;
/// Half the thickness of the pole.
const THICK: f32 = 0.105;
/// The radius of a lamp, and how far apart the middles of two of them are.
const LAMP: f32 = 0.15;
const APART: f32 = 0.35;
/// How far behind the pole the warrior stands, in metres.
const WARRIOR: f32 = 1.25;
/// How far the lights for people on foot are turned from the road to its crossing.
const ASKEW: f32 = 0.35;

/// A pole with traffic lights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Post {
    pub seed: u32,
    /// Where it comes out of the pavement or the island.
    pub foot: Vec3,
    /// Which way those drive who have to look at it.
    pub ahead: Vec2,
    /// Its arm points to the right as they see it, or to the left if this is negative.
    pub side: f32,
    /// How far from the pole the lights on the arm are, over the middle of the lanes.
    pub reach: f32,
    pub timing: Timing,
    /// It stands on the planted middle of the road.
    pub island: bool,
    /// People cross the road behind it.
    pub crossing: bool,
}

impl Post {
    /// How far its arm reaches.
    pub fn arm(&self) -> f32 {
        self.reach + 1.5 * APART + 0.72
    }

    pub fn tall(&self) -> f32 {
        ARM + ABOVE
    }

    /// A place in the world: so far over the road, so high, and so far on.
    fn at(&self, over: f32, up: f32, on: f32) -> Vec3 {
        let flat = right_of(self.ahead) * over * self.side + self.ahead * on;
        self.foot + vec3(flat.x, up, flat.y)
    }

    /// The ropes that hold its arm.
    pub fn ropes(&self) -> [Cable; 2] {
        let from = self.at(THICK, self.tall() - 0.2, 0.0);
        [0.36, 0.93].map(|share| {
            let to = self.at(share * self.arm(), ARM + 0.07, 0.0);
            Cable { from, to, sag: 0.0, radius: 0.006, kind: CableKind::Wire, serves: None }
        })
    }

    /// Where the warrior stands, if there is one.
    pub fn warrior(&self) -> Option<Vec3> {
        self.island.then(|| self.at(0.0, 0.0, WARRIOR))
    }
}

/// The poles for all lights of a scene. None of them blocks a gate or a path: `facts`
/// are those of the buildings, and the network knows the paths between them.
pub fn posts(network: &Network, heights: &HeightField, facts: &[Facts]) -> Vec<Post> {
    let flat = |at: Vec3| vec2(at.x, at.z);
    let gates = || facts.iter().flat_map(|it| &it.ways_in).map(|[a, b]| (flat(0.5 * (*a + *b)), 0.5 * a.distance(*b)));
    let approaches = network.signals.iter().flat_map(|it| &it.approaches);
    approaches
        .map(|approach| {
            // The gates around the corner, so that not every one of the world is asked again.
            let corner = network.ways[approach.way].course.at(approach.before(0.0)).place;
            let gates: Vec<(Vec2, f32)> = gates().filter(|it| it.0.distance(corner) < 40.0 && it.1 < 2.2).collect();
            post(network, heights, approach, &gates)
        })
        .collect()
}

fn post(network: &Network, heights: &HeightField, approach: &Approach, gates: &[(Vec2, f32)]) -> Post {
    let way = &network.ways[approach.way];
    let island = network.is_parted(approach);
    let common = Post {
        seed: way.id.0.wrapping_mul(977) ^ u32::from(approach.forward),
        foot: Vec3::ZERO,
        ahead: Vec2::Y,
        side: -1.0,
        reach: 0.0,
        timing: approach.timing,
        island,
        crossing: approach.crossing,
    };
    let along = |metres: f32| {
        let along = approach.before(metres);
        let at = way.course.at(along);
        (at, if approach.forward { at.ahead } else { -at.ahead }, way.half_at(along))
    };
    if island {
        let (at, ahead, half) = along(approach.lights());
        let foot = vec3(at.place.x, at.height + MEDIAN - 0.03, at.place.y);
        return Post { foot, ahead, reach: 0.5 * (way.median + half), ..common };
    }
    // Close to the kerb, but where no other road comes in, and nobody through a gate.
    let beside = if way.pavement == Pavement::None { 0.9 } else { 0.38 };
    let stand = |further: f32, aside: f32| {
        let (at, ahead, half) = along(approach.lights() + further);
        (at.place - right_of(ahead) * (half + aside), ahead, aside + 0.5 * (half - way.median))
    };
    let free = |it: &(Vec2, Vec2, f32)| {
        let open = network.at(it.0).is_none_or(|near| near.edge > beside - 0.02);
        open && gates.iter().all(|(gate, half)| gate.distance(it.0) > half + 0.5)
    };
    // Never as far on as the crossing, and rather there than before the line.
    const FURTHER: [f32; 10] = [0.0, -0.6, 0.6, -1.2, 1.2, -1.8, 1.8, 2.6, 3.4, 4.2];
    let spots = (0..8).flat_map(|step| FURTHER.map(|it| stand(it, beside + 0.15 * step as f32)));
    let (place, ahead, reach) = spots.into_iter().find(free).unwrap_or_else(|| stand(0.0, beside));
    let level = heights.height(place.x, place.y) + way.kerb();
    Post { foot: vec3(place.x, level, place.y), ahead, side: 1.0, reach, ..common }
}

/// Low shrubs around the feet of the warriors.
pub fn garden(posts: &[Post]) -> Vec<Plant> {
    let mut plants = Vec::new();
    for post in posts {
        let Some(warrior) = post.warrior() else { continue };
        let mut dice = Dice::new(post.seed ^ 0x9a7d);
        for number in 0..9 {
            let way = Vec2::from_angle(number as f32 / 9.0 * TAU + dice.range(-0.2, 0.2));
            let place = warrior + vec3(way.x, 0.0, way.y) * dice.range(0.66, 0.80) - Vec3::Y * 0.03;
            plants.push(Plant {
                asset: "shrub",
                form: dice.pick(&[0, 1, 5, 5, 6]),
                place,
                scale: dice.range(0.26, 0.40),
                turn: dice.range(0.0, TAU),
            });
        }
    }
    plants
}

/// The lamps of a light: for traffic from the left to the right or from the top down,
/// and for people on foot. The numbers match `shines` in town.wgsl.
const RED: (u8, [u8; 3]) = (0, [255, 34, 22]);
const YELLOW: (u8, [u8; 3]) = (1, [255, 168, 20]);
const GREEN: (u8, [u8; 3]) = (2, [16, 240, 140]);
const STAND: (u8, [u8; 3]) = (3, [255, 34, 22]);
const WALK: (u8, [u8; 3]) = (4, [16, 240, 140]);

const STEEL: Paint = Paint::new(look::PAINT, [136, 139, 138]).with([80, 0, 0]);
const BLACK: Paint = Paint::new(look::PAINT, [20, 21, 23]).with([70, 0, 0]);

impl Kit<'_> {
    /// Builds a pole with its lights. The kit stands at its foot, and into it leads
    /// the way that those drive who have to look at it.
    pub fn signal_post(&mut self, post: &Post) {
        if self.detail >= Detail::Distant {
            return;
        }
        let side = post.side;
        let tall = post.tall();
        let sides = self.sides(14);
        self.tube(&[Vec3::NEG_Y * 0.5, Vec3::Y * ARM, Vec3::Y * (tall - 0.07)], &[THICK + 0.012, THICK, THICK - 0.006], sides, STEEL);
        // The arm, with both of its ends closed.
        let (start, end) = (vec3(-side * 0.36, ARM - 0.004, 0.0), vec3(side * post.arm(), ARM + 0.06, 0.0));
        let tip = Vec3::X * side * 0.004;
        self.tube(&[start - tip, start, end, end + tip], &[0.0, 0.058, 0.055, 0.0], self.sides(10), STEEL);
        // The lights over the road, and those on the pole for whoever stands right below them.
        let over = vec3(side * post.reach, ARM + 0.10, -0.14);
        self.lights(over, 0.0, Vec3::X * APART, &[RED, YELLOW, GREEN], LAMP, post.timing);
        self.lights(vec3(0.04 * side, LIGHTS, -THICK - 0.15), 0.0, Vec3::NEG_Y * APART, &[RED, YELLOW, GREEN], LAMP, post.timing);
        if post.crossing {
            // They look at whoever comes over the crossing.
            let place = vec3(side * (THICK + 0.18), LIGHTS, 0.04);
            self.lights(place, -side * (FRAC_PI_2 + ASKEW), Vec3::NEG_Y * 0.31, &[STAND, WALK], 0.125, post.timing);
        }
        if post.island {
            self.keep_left_sign(vec3(0.50, LIGHTS + 0.02, 0.06));
            self.at(Vec3::Z * WARRIOR, 0.0).warrior(post.seed);
        }
        if !self.sees(0.25) {
            return;
        }
        // The clamp that holds the arm: oval, in two halves.
        self.oval(vec3(0.0, ARM, 0.0), vec2(0.31, 0.165), 0.075);
        self.lathe(vec3(0.0, ARM - 0.20, 0.0), &[(THICK + 0.004, 0.0), (THICK + 0.022, 0.01), (THICK + 0.022, 0.39), (THICK + 0.004, 0.40)], sides, STEEL);
        let top = THICK - 0.006;
        self.lathe(Vec3::Y * (tall - 0.07), &[(top, 0.0), (0.9 * top, 0.035), (0.55 * top, 0.062), (0.0, 0.07)], sides, STEEL);
        // The foot: a plate with ribs, bolted to concrete.
        let concrete = Paint::new(look::CONCRETE, [172, 168, 158]).aged(0.6);
        self.block(vec3(-0.27, -0.4, -0.27), vec3(0.27, 0.05, 0.27), concrete);
        if !self.near() {
            return;
        }
        let mut kit = self.little();
        kit.block(vec3(-0.2, 0.05, -0.2), vec3(0.2, 0.075, 0.2), STEEL);
        for rib in 0..8 {
            let way = Vec2::from_angle(rib as f32 / 8.0 * TAU);
            let out = vec3(way.x, 0.0, way.y);
            let aside = vec3(-way.y, 0.0, way.x);
            let [low, far, high] = [out * THICK + Vec3::Y * 0.07, out * 0.21 + Vec3::Y * 0.07, out * THICK + Vec3::Y * 0.40];
            for face in [-1.0, 1.0] {
                let shift = aside * 0.006 * face;
                kit.tri([low + shift, far + shift, high + shift], aside * face, 0.8, STEEL);
            }
        }
        // Bolts of the clamp, eyes for the ropes, and what tightens those.
        let bolt = STEEL.shaded(0.7);
        for x in [-0.23, 0.23] {
            for y in [-0.05, 0.05] {
                kit.beam(vec3(x, ARM + y, -0.095), vec3(x, ARM + y, 0.095), 0.028, 0.028, bolt);
            }
        }
        for rope in post.ropes() {
            // In the axes of the kit.
            let [from, to] = [rope.from, rope.to].map(|it| {
                let away = it - post.foot;
                vec3(vec2(away.x, away.z).dot(right_of(post.ahead)), away.y, vec2(away.x, away.z).dot(post.ahead))
            });
            let along = (to - from).normalize_or(Vec3::X);
            kit.tube(&[from + along * 0.45, from + along * 0.68], &[0.013], 5, bolt);
            kit.beam(to - Vec3::Y * 0.03, to + Vec3::Y * 0.012, 0.03, 0.016, bolt);
        }
        // A box for the wires, and the number of the pole.
        let grey = Paint::new(look::PAINT, [164, 167, 165]).with([100, 0, 0]);
        kit.block_shaded(vec3(THICK, 2.05, -0.09), vec3(THICK + 0.17, 2.47, 0.13), grey, [0.8, 1.0], true);
        let plate = Paint::new(look::PAINT, [232, 232, 226]).with([90, 0, 0]);
        kit.block_shaded(vec3(-0.07, 1.10, -THICK - 0.022), vec3(0.07, 1.36, -THICK - 0.008), plate, [0.9, 0.9], true);
    }

    /// A black box with round lamps, each below a hood of its own. Its front looks to
    /// where the front of the kit does once that is turned by `turn`, and `step` leads
    /// from each lamp to the next one.
    fn lights(&mut self, middle: Vec3, turn: f32, step: Vec3, lamps: &[(u8, [u8; 3])], radius: f32, timing: Timing) {
        const DEEP: f32 = 0.085;
        let mut kit = self.at(middle, turn);
        let few = 0.5 * (lamps.len() - 1) as f32;
        let half = step.abs() * few + vec3(radius + 0.022, radius + 0.022, 0.0);
        kit.block_shaded(vec3(-half.x, -half.y, -DEEP), vec3(half.x, half.y, DEEP), BLACK, [0.7, 0.9], true);
        for (number, &(lamp, colour)) in lamps.iter().enumerate() {
            let at = step * (number as f32 - few) - Vec3::Z * (DEEP + 0.004);
            let paint = Paint::new(look::SIGNAL, colour).aged(f32::from(lamp) / 8.0).with([timing.cycle, timing.start, timing.green]);
            kit.light(at, radius, paint);
            if kit.sees(0.3) {
                kit.little().hood(at, radius + 0.018, 0.21);
            }
        }
        if kit.near() {
            // The bars that hold it.
            let mut kit = kit.little();
            for side in [-0.8, 0.8] {
                let at = if step.y.abs() > 0.0 { Vec3::Y * side * half.y } else { vec3(side * half.x, -0.10, 0.0) };
                kit.beam(at, at + Vec3::Z * (DEEP + 0.12), 0.035, 0.035, STEEL);
            }
        }
    }

    /// A round lamp that faces the front. In its picture its middle is 0 and its rim 1.
    fn light(&mut self, middle: Vec3, radius: f32, paint: Paint) {
        let corners = match self.detail {
            Detail::Near => 20,
            Detail::Middle => 12,
            _ => 4,
        };
        let on = |corner: usize| Vec2::from_angle((corner as f32 + 0.5) / corners as f32 * TAU);
        let mut kit = self.little();
        // Strips from one side to the other.
        for strip in 0..corners / 2 - 1 {
            let four = [strip, strip + 1, corners - 2 - strip, corners - 1 - strip].map(on);
            kit.quad(four.map(|it| middle + vec3(it.x, it.y, 0.0) * radius), Vec3::NEG_Z, four, [1.0; 4], paint);
        }
    }

    /// The hood above a lamp: a pipe that is open below and longest at its top.
    fn hood(&mut self, middle: Vec3, radius: f32, long: f32) {
        let faces = [if self.near() { 14 } else { 7 }, 1];
        let around = |share: f32| -0.55 + share * (PI + 1.1);
        for (thick, inside) in [(0.0, false), (-0.006, true)] {
            let place = |u: f32, v: f32| {
                let way = Vec2::from_angle(around(u));
                let reach = long * (0.45 + 0.55 * (0.5 + 0.5 * way.y).powf(0.7));
                middle + vec3(way.x * (radius + thick), way.y * (radius + thick), 0.004 - v * reach)
            };
            let out = |at: Vec3| {
                let away = (at - middle).with_z(0.0);
                if inside { -away } else { away }
            };
            self.surface(faces, vec2(1.0, 1.0), &place, &out, if inside { 0.45 } else { 0.9 }, BLACK);
        }
    }

    /// An upright plate with an oval outline, which faces the front and the back.
    fn oval(&mut self, middle: Vec3, half: Vec2, deep: f32) {
        let corners = self.sides(18).max(8);
        let rim: Vec<Vec2> = (0..corners).map(|it| Vec2::from_angle(it as f32 / corners as f32 * TAU) * half).collect();
        let at = |it: Vec2, z: f32| middle + vec3(it.x, it.y, z);
        for (z, out) in [(-deep, Vec3::NEG_Z), (deep, Vec3::Z)] {
            let outline: Vec<Vec3> = rim.iter().map(|it| at(*it, z)).collect();
            self.fan(&outline, out, 0.9, STEEL);
        }
        for (index, &from) in rim.iter().enumerate() {
            let to = rim[(index + 1) % corners];
            let out = (from + to).extend(0.0);
            self.face([at(from, -deep), at(to, -deep), at(to, deep), at(from, deep)], out, 0.85, STEEL);
        }
    }

    /// The round blue sign with a white arrow that sends whoever comes out of the
    /// junction to the left side of the island. Who waits there sees its back.
    fn keep_left_sign(&mut self, middle: Vec3) {
        const RADIUS: f32 = 0.38;
        if !self.sees(2.0 * RADIUS) {
            return;
        }
        let blue = Paint::new(look::PAINT, [22, 84, 168]).with([130, 0, 0]);
        let white = Paint::new(look::PAINT, [238, 240, 240]).with([130, 0, 0]);
        let mut kit = self.at(middle, PI);
        kit.plate(0.0, RADIUS, Vec3::Z, STEEL.shaded(0.85));
        kit.plate(-0.012, RADIUS, Vec3::NEG_Z, white);
        kit.plate(-0.016, RADIUS - 0.02, Vec3::NEG_Z, blue);
        // Down to the left, for who looks at it.
        let on = |along: f32, aside: f32| vec3(-along + aside, -along - aside, 0.0) * FRAC_1_SQRT_2 - Vec3::Z * 0.020;
        kit.face([on(-0.25, -0.05), on(0.06, -0.05), on(0.06, 0.05), on(-0.25, 0.05)], Vec3::NEG_Z, 0.95, white);
        kit.tri([on(0.04, -0.14), on(0.27, 0.0), on(0.04, 0.14)], Vec3::NEG_Z, 0.95, white);
        // The bar behind it.
        kit.beam(vec3(middle.x - 0.5 * THICK, 0.0, 0.03), vec3(-0.12, 0.0, 0.03), 0.04, 0.04, STEEL);
    }

    /// A round plate around the origin that is seen from one side.
    fn plate(&mut self, z: f32, radius: f32, out: Vec3, paint: Paint) {
        let corners = if self.near() { 28 } else { 12 };
        let rim = (0..corners).map(|it| Vec2::from_angle(it as f32 / corners as f32 * TAU) * radius);
        let rim: Vec<Vec3> = rim.map(|it| it.extend(z)).collect();
        self.fan(&rim, out, 0.95, paint);
    }

    /// A warrior of stone on a pedestal, who looks to the front: with his legs wide
    /// apart, a cloth of black and white squares, a crown, and a club above his head.
    fn warrior(&mut self, seed: u32) {
        const BASE: f32 = 0.50;
        const TALL: f32 = 1.70;
        let mut dice = Dice::new(seed ^ 0x3a7e);
        let colour = dice.pick(&[[172, 166, 152], [158, 154, 145], [182, 174, 156]]);
        let stone = Paint::new(look::PARAS, colour).aged(dice.range(0.35, 0.65));
        let trim = stone.shaded(1.10);
        let squares = Paint::new(look::CLOTH, [236, 234, 228]).with([1, 0, 0]);
        self.pedestal(Vec2::splat(0.35), BASE, &Masonry { body: stone.shaded(0.88), trim: stone.shaded(0.95), foot: stone.shaded(0.8) });
        let at = |x: f32, y: f32, z: f32| vec3(x, y, z) * TALL + Vec3::Y * BASE;
        let sized = |radii: &[f32]| -> Vec<f32> { radii.iter().map(|it| it * TALL).collect() };
        if !self.sees(0.4) {
            // From far away he is a shape against the sky.
            self.tube(&[at(0.0, 0.0, 0.0), at(0.0, 0.45, 0.0), at(0.0, 0.76, 0.0), at(0.0, 1.06, 0.0)], &sized(&[0.21, 0.13, 0.15, 0.0]), 5, stone);
            return;
        }
        let sides = self.sides(12);
        // Legs and feet, hips, a broad chest, and the head.
        for side in [-1.0, 1.0] {
            let leg = [at(0.06 * side, 0.47, 0.0), at(0.165 * side, 0.37, -0.05), at(0.215 * side, 0.25, -0.055), at(0.21 * side, 0.12, 0.0), at(0.21 * side, 0.03, 0.01)];
            limb(self, &leg, &sized(&[0.085, 0.082, 0.056, 0.054, 0.036]), sides, stone);
            lump(self, at(0.22 * side, 0.022, -0.045), vec3(0.042, 0.030, 0.092) * TALL, sides, stone);
        }
        limb(self, &[at(0.0, 0.44, 0.0), at(0.0, 0.54, -0.005), at(0.0, 0.65, -0.01), at(0.0, 0.755, 0.0)], &sized(&[0.115, 0.096, 0.118, 0.105]), sides, stone);
        lump(self, at(0.0, 0.735, 0.0), vec3(0.175, 0.060, 0.082) * TALL, sides, stone);
        for side in [-1.0, 1.0] {
            lump(self, at(0.062 * side, 0.690, -0.075), vec3(0.066, 0.050, 0.046) * TALL, sides, stone);
        }
        limb(self, &[at(0.0, 0.77, 0.0), at(0.0, 0.84, -0.005)], &sized(&[0.052, 0.046]), sides, stone);
        self.at(at(0.0, 0.835, -0.005), 0.0).face_of_stone(0.235 * TALL, stone, trim);
        let turned = |profile: &[(f32, f32)]| -> Vec<(f32, f32)> { profile.iter().map(|it| (it.0 * TALL, it.1 * TALL)).collect() };
        let crown = [(0.066, 0.0), (0.082, 0.008), (0.082, 0.022), (0.060, 0.030), (0.068, 0.046), (0.045, 0.058), (0.053, 0.073), (0.030, 0.085), (0.036, 0.098), (0.012, 0.118), (0.0, 0.140)];
        self.lathe(at(0.0, 0.912, 0.0), &turned(&crown), sides, trim);
        // One arm lifts the club, the other hand rests on his hip.
        limb(self, &[at(0.165, 0.745, 0.0), at(0.285, 0.765, -0.02), at(0.315, 0.86, -0.045), at(0.300, 0.965, -0.055)], &sized(&[0.056, 0.047, 0.038, 0.030]), sides, stone);
        lump(self, at(0.300, 0.985, -0.055), Vec3::splat(0.040 * TALL), sides, stone);
        limb(self, &[at(-0.165, 0.745, 0.0), at(-0.275, 0.665, 0.02), at(-0.265, 0.585, -0.02), at(-0.135, 0.525, -0.085)], &sized(&[0.056, 0.048, 0.040, 0.032]), sides, stone);
        self.tube(&[at(0.345, 0.86, -0.10), at(0.300, 0.985, -0.055), at(0.225, 1.17, 0.015), at(0.205, 1.22, 0.035), at(0.200, 1.235, 0.04)], &sized(&[0.014, 0.020, 0.040, 0.034, 0.0]), sides, trim);
        // The cloth around his hips, and its end between his knees.
        self.lathe(at(0.0, 0.33, 0.0), &turned(&[(0.175, 0.0), (0.168, 0.05), (0.135, 0.15), (0.108, 0.19)]), sides, squares);
        let end = [at(-0.052, 0.37, -0.150), at(0.052, 0.37, -0.150), at(0.040, 0.13, -0.135), at(-0.040, 0.13, -0.135)];
        self.little().face(end, Vec3::NEG_Z, 0.85, squares);
        self.lathe(at(0.0, 0.505, 0.0), &turned(&[(0.106, 0.0), (0.118, 0.008), (0.118, 0.030), (0.102, 0.038)]), sides, trim);
        if !self.near() {
            return;
        }
        // A necklace, bangles, and leaves around the crown.
        let mut kit = self.little();
        for (y, z, reach) in [(0.775, -0.01, 0.088), (0.745, -0.015, 0.125)] {
            let ring: Vec<Vec3> = (0..=16).map(|it| {
                let way = Vec2::from_angle(it as f32 / 16.0 * TAU);
                at(way.x * reach, y + 0.030 * way.y, z + way.y * 0.78 * reach)
            }).collect();
            kit.tube(&ring, &sized(&[0.012]), 6, trim);
        }
        for (middle, along, radius) in [(at(0.245, 0.758, -0.012), Vec3::X, 0.052), (at(-0.235, 0.697, 0.012), vec3(-1.0, -0.8, 0.1), 0.052), (at(0.304, 0.94, -0.053), Vec3::Y, 0.036)] {
            let along = along.normalize();
            let one = along.any_orthonormal_vector();
            let other = along.cross(one);
            let ring: Vec<Vec3> = (0..=10).map(|it| {
                let way = Vec2::from_angle(it as f32 / 10.0 * TAU) * radius * TALL;
                middle + one * way.x + other * way.y
            }).collect();
            kit.tube(&ring, &sized(&[0.011]), 6, trim);
        }
        for leaf in 0..7 {
            let way = Vec2::from_angle((-180.0 + 30.0 * leaf as f32).to_radians());
            kit.leaf(at(0.074 * way.x, 0.925, 0.074 * way.y), way, 0.062 * TALL, trim);
        }
    }
}
