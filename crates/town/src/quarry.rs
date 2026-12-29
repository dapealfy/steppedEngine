//! The Lotus Pond of Garuda Wisnu Kencana: a lawn cut out of a limestone hill,
//! between pillars of rock 20 to 28 m tall that were left standing when the
//! stone around them was quarried, with corridors between them. At its far end
//! the head of Garuda, 18 m tall, looks down the lawn from a stepped plinth, and
//! a gap in the last row of pillars leads on to the statue. Visitors arrive at
//! the front: a car park below, stairs between the first pillars, and a split
//! gate at their top.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, vec2, vec3};

use crate::carving::Masonry;
use crate::dice::Dice;
use crate::layout::{Lot, Manner};
use crate::mesh::{Detail, Kit, Paint, look};
use crate::statue::Metal;
use crate::style::Style;

/// The land it was made for, in metres: across its front, and from front to back.
const LAND: Vec2 = Vec2::new(150.0, 160.0);
/// Where the car park ends and the stairs begin, and where the lawn begins.
const PARKING: f32 = 30.0;
const COURT: f32 = 46.0;
/// The middle of the plaza with the head of Garuda.
const PLAZA: f32 = 134.0;
/// How far from the middle the faces of the cut stand on both sides of the
/// lawn, where along them slots are cut into the hill, and how deep.
pub const FACE: f32 = 50.0;
pub const SLOTS: [f32; 3] = [72.0, 102.0, 132.0];
pub const SLOT_END: f32 = 72.0;

pub fn quarry(kit: &mut Kit<'_>, lot: &Lot) {
    let scale = (lot.width / LAND.x).min(lot.depth / LAND.y);
    let mut kit = kit.sized(scale);
    let dice = Dice::new(lot.seed);
    // How far the car park in front lies below the lawn, and how far the lowest
    // ground of the land, in the metres of the design.
    let drop = ((lot.level - lot.street) / scale).clamp(0.0, 8.0);
    let below = ((lot.level - lot.low) / scale).clamp(0.0, 20.0) + 1.0;
    kit.arrival(drop, &dice);
    kit.court(&dice);
    kit.limestone(drop, below, &dice);
    let mut plaza = kit.at(vec3(0.0, 0.0, PLAZA), 0.0);
    plaza.garuda_plaza(&Metal::default());
}

impl Kit<'_> {
    /// The car park below the north face of the hill, its ticket pavilions,
    /// penjor and banners, the stairs up between the first pillars with nagas
    /// along them and giants at their foot, and a split gate of red brick and
    /// grey stone at their top, with umbrellas beside it.
    fn arrival(&mut self, drop: f32, dice: &Dice) {
        let pavers = Paint::new(look::PAVERS, [132, 126, 118]).aged(0.5);
        let bricks = Paint::new(look::PAVERS, [150, 82, 62]).aged(0.45);
        let white = Paint::new(look::PAINT, [236, 236, 230]).with([60, 0, 0]);
        let masonry = Masonry {
            body: Paint::new(look::BRICK, [160, 76, 54]).aged(0.5),
            trim: Paint::new(look::PARAS, [146, 140, 128]).aged(0.6),
            foot: Paint::new(look::STONE, [112, 108, 102]).aged(0.6),
        };
        let treads = Paint::new(look::STONE, [122, 118, 110]).aged(0.55);
        let floor = -drop;
        self.block(vec3(-62.0, floor - 0.8, 0.0), vec3(62.0, floor + 0.08, PARKING), pavers);
        // A walk of red bricks up the middle, edged with grey stone. Both lie on the pavers, the walk between its edges.
        self.block(vec3(-6.7, floor + 0.08, 0.0), vec3(6.7, floor + 0.14, PARKING), bricks);
        for side in [-1.0, 1.0] {
            self.block(vec3(side * 7.0 - 0.3, floor + 0.08, 0.0), vec3(side * 7.0 + 0.3, floor + 0.2, PARKING), masonry.trim);
        }
        if self.sees(0.2) {
            // Bays on both sides of the walk, in two rows that face each other.
            for side in [-1.0_f32, 1.0] {
                let mut x = 10.0;
                while x <= 58.0 {
                    let rows: &[(f32, f32)] = if x < 26.0 { &[(1.5, 7.0)] } else { &[(1.5, 7.0), (23.0, 28.5)] };
                    for &(from, to) in rows {
                        self.level([side * x - 0.06, from, side * x + 0.06, to], floor + 0.1, 1.0, white);
                    }
                    x += 2.6;
                }
                let (x0, x1) = ((side * 10.0).min(side * 58.0), (side * 10.0).max(side * 58.0));
                self.level([x0, 7.0, x1, 7.12], floor + 0.1, 1.0, white);
                let (x0, x1) = ((side * 26.0).min(side * 58.0), (side * 26.0).max(side * 58.0));
                self.level([x0, 22.88, x1, 23.0], floor + 0.1, 1.0, white);
            }
        }
        let mut luck = dice.fork(1);
        for side in [-1.0, 1.0] {
            for z in [3.0, 15.0, 27.0] {
                let at = vec3(side * 61.0, floor + 0.08, z);
                self.plant("coconut_palm", at, luck.range(0.85, 1.1), luck.next());
            }
            for x in [14.0, 30.0, 46.0] {
                let at = vec3(side * x, floor + 0.08, 15.0);
                self.block(at - vec3(2.4, 0.0, 1.4), at + vec3(2.4, 0.55, 1.4), masonry.body);
                self.block(at - vec3(2.55, -0.55, 1.55), at + vec3(2.55, 0.7, 1.55), masonry.trim);
                self.level([at.x - 2.2, 13.8, at.x + 2.2, 16.2], floor + 0.62, 0.9, Paint::new(look::EARTH, [88, 68, 50]));
                self.plant("frangipani", at + Vec3::Y * 0.6, luck.range(0.8, 1.0), luck.next());
            }
            // Penjor arch over the walk, and banners in front of the pillars.
            let mut z = 2.0;
            while z < PARKING - 1.0 {
                self.festive_pole(vec3(side * 7.8, floor + 0.2, z), 8.5, &mut luck);
                z += 5.5;
            }
            for (i, x) in [27.0, 33.0, 39.0, 45.0].into_iter().enumerate() {
                let colours = if i % 2 == 0 { [[226, 186, 40], [236, 232, 220]] } else { [[184, 32, 30], [236, 232, 220]] };
                self.umbul(vec3(side * x, floor + 0.08, PARKING - 0.8), 9.5, colours, &mut luck);
            }
            // A pavilion on each side of the stairs, where tickets are sold.
            let manner = Manner { tradition: 1.0, floors: 1.0, urban: 0.3, mess: 0.0, signs: 0.0 };
            let mut own = dice.fork(10);
            let style = Style::new(&own, &manner, true);
            self.at(vec3(side * 18.0, floor + 0.08, 25.0), 0.0).open_pavilion(&mut own, vec2(6.0, 4.4), &style, true);
        }
        // Stairs up to the lawn between the first pillars, between low walls of
        // brick with nagas on them, and giants at their foot.
        let top = if drop > 0.06 { PARKING + drop / 0.17 * 0.3 } else { PARKING };
        if drop > 0.06 {
            self.steps(0.0, 12.0, top, [floor, 0.0], treads);
            for side in [-1.0_f32, 1.0] {
                let x = side * 6.6;
                // The wall fills the gap between the stairs and the rock beside them.
                let outline = [vec2(PARKING - 0.6, floor - 0.5), vec2(PARKING - 0.6, floor + 1.1), vec2(top, 1.1), vec2(top, floor - 0.5)];
                let (a, b) = (side * 6.0, side * 12.0);
                self.prism(&outline, [a.min(b), a.max(b)], masonry.body);
                let cap = [vec2(PARKING - 0.6, floor + 1.1), vec2(PARKING - 0.6, floor + 1.35), vec2(top, 1.35), vec2(top, 1.1)];
                self.prism(&cap, [x - 0.75, x + 0.75], masonry.trim);
                self.serpent([vec3(x, 1.0, top), vec3(x, floor + 1.35, PARKING + 0.6)], floor - 0.5, 0.42, true, &masonry);
                self.at(vec3(side * 10.5, floor + 0.14, PARKING - 2.5), 0.0).giant(4.6, &masonry);
            }
        }
        // The landing before the gate: grey stone, between borders of bricks.
        self.block(vec3(-10.0, -0.8, top), vec3(10.0, 0.12, COURT), treads);
        for side in [-1.0, 1.0] {
            self.block(vec3(side * 11.0 - 1.0, -0.8, top), vec3(side * 11.0 + 1.0, 0.16, COURT), bricks);
        }
        self.at(vec3(0.0, 0.12, top + 4.0), 0.0).split_gate(7.0, 16.0, &masonry);
        for side in [-1.0, 1.0] {
            self.at(vec3(side * 6.0, 0.12, COURT - 2.0), 0.0).stone_lantern(masonry.trim);
            self.tedung(vec3(side * 4.6, 0.12, top + 1.4), 4.2, [232, 196, 52]);
            self.tedung(vec3(side * 7.4, 0.12, top + 1.6), 4.6, [236, 232, 222]);
        }
    }

    /// A banner as they stand at festivals and gates: a long, narrow cloth in
    /// bands of two colours, hanging from the bowed tip of a bamboo pole.
    pub(crate) fn umbul(&mut self, foot: Vec3, tall: f32, colours: [[u8; 3]; 2], luck: &mut Dice) {
        self.firm_post(foot, [0.14, 0.4 * tall]);
        if !self.sees(0.6) {
            return;
        }
        let bamboo = Paint::new(look::BAMBOO, [196, 170, 110]);
        let lean = luck.range(-0.3, 0.3);
        let line: Vec<Vec3> = (0..=8)
            .map(|i| {
                let t = i as f32 / 8.0;
                foot + vec3(lean * t * t, tall * t, -0.9 * t.powi(3))
            })
            .collect();
        let sides = self.sides(6);
        self.tube(&line, &[0.07, 0.035], sides, bamboo);
        let tip = line[8];
        let long = 0.72 * tall;
        let rows = if self.near() { 4 } else { 2 };
        let phase = luck.range(0.0, TAU);
        let mut kit = self.hanging(tip.y);
        for band in 0..6 {
            let paint = Paint::new(look::CLOTH, colours[band % 2]);
            let (v0, v1) = (band as f32 / 6.0, (band + 1) as f32 / 6.0);
            kit.surface(
                [1, rows],
                vec2(0.5, long / 6.0),
                &|u, v| {
                    let t = v0 + (v1 - v0) * v;
                    let wide = 0.6 * (1.0 - 0.7 * t);
                    let sway = 0.3 * (t * 5.0 + phase).sin() * t;
                    tip + vec3((u - 0.5) * wide + sway, -long * t, -0.08 - 0.35 * t)
                },
                &|_| Vec3::NEG_Z,
                0.9,
                paint,
            );
        }
    }

    /// A ceremonial umbrella: a canopy of cloth with a deep fringe, on a red
    /// pole with a finial of gold.
    fn tedung(&mut self, foot: Vec3, tall: f32, colour: [u8; 3]) {
        self.firm_post(foot, [0.12, tall]);
        if !self.sees(0.5) {
            return;
        }
        let pole = Paint::new(look::PAINT, [128, 34, 28]).with([110, 0, 0]);
        let cloth = Paint::new(look::CLOTH, colour);
        let gold = Paint::new(look::PAINT, [214, 166, 64]).with([200, 0, 0]);
        let sides = self.sides(8);
        self.tube(&[foot, foot + Vec3::Y * tall], &[0.06], sides, pole);
        let top = foot + Vec3::Y * tall;
        let round = self.round(20);
        let canopy = [(1.3, 0.0), (1.24, 0.08), (0.72, 0.34), (0.08, 0.52)];
        self.lathe(top - Vec3::Y * 0.5, &canopy, round, cloth);
        let below: Vec<(f32, f32)> = canopy.iter().rev().map(|&(r, y)| (r * 0.98, y - 0.03)).collect();
        self.lathe(top - Vec3::Y * 0.5, &below, round, cloth.shaded(0.8));
        let mut fringe = self.hanging(top.y - 0.5);
        fringe.lathe(top - Vec3::Y * 0.95, &[(1.3, 0.0), (1.3, 0.45)], round, cloth.shaded(0.9));
        fringe.lathe(top - Vec3::Y * 0.95, &[(1.29, 0.45), (1.29, 0.0)], round, cloth.shaded(0.75));
        self.lathe(top + Vec3::Y * 0.02, &[(0.12, 0.0), (0.1, 0.15), (0.0, 0.38)], 6, gold);
    }

    /// Paths along the lawn and up its middle, with lanterns.
    fn court(&mut self, dice: &Dice) {
        let pavers = Paint::new(look::PAVERS, [176, 168, 152]).aged(0.25);
        let trim = Paint::new(look::STONE, [150, 146, 136]).aged(0.55);
        // Along the front of the lawn, down both sides of it, and up its middle.
        self.block(vec3(-46.0, -0.5, COURT), vec3(46.0, 0.1, COURT + 6.0), pavers);
        for side in [-1.0, 1.0] {
            self.block(vec3(side * 46.0 - 3.5, -0.5, COURT), vec3(side * 46.0 + 3.5, 0.1, 156.0), pavers);
        }
        self.block(vec3(-3.0, -0.5, COURT + 6.0), vec3(3.0, 0.1, PLAZA - 15.0), pavers);
        // Behind the plaza the way goes on to the statue.
        self.block(vec3(-9.0, -0.5, PLAZA + 15.0), vec3(9.0, 0.1, LAND.y), pavers);
        let mut z = COURT + 10.0;
        while z < PLAZA - 16.0 {
            for side in [-1.0, 1.0] {
                self.at(vec3(side * 5.0, 0.1, z), 0.0).stone_lantern(trim);
            }
            z += 12.0;
        }
        // Frangipani in beds along the sides of the lawn.
        let mut luck = dice.fork(2);
        for side in [-1.0, 1.0] {
            let mut z = COURT + 14.0;
            while z < PLAZA - 20.0 {
                let at = vec3(side * 40.0, 0.0, z);
                self.plant("frangipani", at, luck.range(0.9, 1.15), luck.next());
                z += 16.0;
            }
        }
    }

    /// The faces of the hill where it was cut away for the lawn: along each
    /// side one face of limestone from the lawn up to the top of the hill,
    /// broken only by narrow slots cut deep into the rock; and the north face
    /// of the hill on both sides of the stairs, standing from the car park.
    fn limestone(&mut self, drop: f32, below: f32, dice: &Dice) {
        let mut luck = dice.fork(3);
        // A stretch of rock: its plan, and how far below the lawn its foot lies.
        let mut rocks: Vec<([f32; 4], f32)> = Vec::new();
        for side in [-1.0_f32, 1.0] {
            let across = |a: f32, b: f32| [(side * a).min(side * b), (side * a).max(side * b)];
            let mut from = COURT - 1.5;
            for slot in SLOTS {
                let [x0, x1] = across(FACE, FACE + 4.0);
                rocks.push(([x0, from, x1, slot - 2.5], 0.0));
                // The sides of the slot, and its end deep in the hill.
                let [x0, x1] = across(FACE + 3.0, SLOT_END);
                rocks.push(([x0, slot - 6.0, x1, slot - 2.5], 0.0));
                rocks.push(([x0, slot + 2.5, x1, slot + 6.0], 0.0));
                let [x0, x1] = across(SLOT_END, SLOT_END + 3.5);
                rocks.push(([x0, slot - 6.0, x1, slot + 6.0], 0.0));
                from = slot + 2.5;
            }
            let [x0, x1] = across(FACE, FACE + 4.0);
            rocks.push(([x0, from, x1, LAND.y], 0.0));
            // The north face of the hill, in front of the lawn.
            for (a, b) in [(11.0, 24.0), (24.0, 37.5), (37.5, 51.0), (51.0, 66.0)] {
                let [x0, x1] = across(a, b);
                rocks.push(([x0, PARKING + 1.0 + luck.range(0.0, 1.5), x1, COURT], drop));
            }
        }
        // Limestone is pale where it was cut, and black and green only in streaks.
        let rock = Paint::new(look::PARAS, [186, 176, 156]).aged(0.75);
        for (index, ([x0, z0, x1, z1], foot)) in rocks.into_iter().enumerate() {
            // Their tops are the rim of the hill, which stands 18 m above the
            // lawn: as high as it, or a little higher.
            let tall = 20.2 + luck.range(-0.2, 0.6);
            let mut grain = dice.fork(100 + index as u32);
            self.hewn(vec3(x0, -below - foot, z0), vec3(x1, tall, z1), &mut grain, rock);
        }
    }

    /// A pillar of limestone between two corners: its sides hewn, with broad
    /// bulges, ledges where the stone was cut layer by layer and grooves running
    /// down, its top uneven, with grass and shrubs growing on it.
    pub(crate) fn hewn(&mut self, low: Vec3, high: Vec3, luck: &mut Dice, paint: Paint) {
        let seed = luck.next();
        let cell = match self.detail {
            Detail::Near => vec2(1.4, 1.1),
            Detail::Middle => vec2(3.0, 2.4),
            // Nobody shall reach into it, and what stops people is as it looks from there.
            Detail::Far => vec2(4.0, 3.5),
            Detail::Distant => vec2(40.0, 40.0),
        };
        let rough = if self.detail == Detail::Distant { 0.0 } else { 1.0 };
        let fine = if self.near() { 1.0 } else { 0.0 };
        // The height of its top at a place on its plan.
        let top = move |x: f32, z: f32| {
            high.y - 1.6 * noise(vec2(x, z) / 7.0, seed) - 0.5 * noise(vec2(x, z) / 2.3, seed + 1) * rough
        };
        let corners = [vec2(low.x, low.z), vec2(high.x, low.z), vec2(high.x, high.z), vec2(low.x, high.z)];
        let outs = [Vec3::NEG_Z, Vec3::X, Vec3::Z, Vec3::NEG_X];
        for side in 0..4 {
            let (from, to) = (corners[side], corners[(side + 1) % 4]);
            let wide = from.distance(to);
            let out = outs[side];
            let along = (to - from) / wide;
            let across = [(wide / cell.x).ceil().max(1.0) as usize, ((high.y - low.y) / cell.y).ceil().max(1.0) as usize];
            let middle = vec2(0.5 * (low.x + high.x), 0.5 * (low.z + high.z));
            let at = move |u: f32, v: f32| {
                let plan = from.lerp(to, u);
                let ceiling = top(plan.x, plan.y);
                let y = low.y + (ceiling - low.y) * v;
                let metres = u * wide;
                let walk = vec2(metres + along.dot(from), y);
                // Fewer bulges near its corners and its top, so that faces meet.
                let edge = (metres.min(wide - metres) / 2.4).clamp(0.0, 1.0) * ((ceiling - y) / 1.6).clamp(0.0, 1.0);
                let bulge = 1.8 * (noise(walk / 7.0, seed + 2) - 0.5)
                    + 0.8 * (noise(walk / 2.6, seed + 3) - 0.5)
                    + 0.3 * (noise(walk / 0.9, seed + 6) - 0.5) * fine;
                let ledge = 0.4 * ((y / 1.3 + 0.7 * noise(walk / 4.0, seed + 4)).fract() - 0.5);
                let groove = 0.28 * (metres * 1.7 + 4.0 * noise(walk / 5.0, seed + 5)).sin()
                    + 0.12 * (metres * 4.3 + 2.0 * noise(walk / 3.0, seed + 7)).sin() * fine;
                // A little wider at its foot, as stone is cut.
                let plan = middle + (plan - middle) * (1.0 + 0.025 * ((ceiling - y) / (ceiling - low.y).max(1.0)));
                let push = (bulge + ledge + groove) * edge * rough;
                vec3(plan.x, y, plan.y) + out * push
            };
            let open = 0.85;
            self.surface(across, vec2(wide, high.y - low.y), &at, &|_| out, open, paint);
        }
        let across = [((high.x - low.x) / cell.x).ceil().max(1.0) as usize, ((high.z - low.z) / cell.x).ceil().max(1.0) as usize];
        let size = vec2(high.x - low.x, high.z - low.z);
        // Its top is the ground of the hill, grown over as the hill is.
        let ground = Paint::new(look::LAWN, [104, 126, 66]).with([1, 0, 0]);
        self.surface(
            across,
            size,
            &|u, v| {
                let (x, z) = (low.x + u * size.x, low.z + v * size.y);
                vec3(x, top(x, z), z)
            },
            &|_| Vec3::Y,
            1.0,
            ground,
        );
        let count = ((size.x * size.y) / 9.0) as usize;
        for _ in 0..count {
            let (x, z) = (luck.range(low.x + 0.6, high.x - 0.6), luck.range(low.z + 0.6, high.z - 0.6));
            let at = vec3(x, top(x, z) - 0.1, z);
            let asset = luck.weigh(&[
                ("shrub", 1.0),
                ("tall_grass", 1.6),
                ("grass", 1.2),
                ("fern", 0.5),
                ("slim_tree", 0.16),
                ("round_tree", 0.1),
            ]);
            let scale = match asset {
                "slim_tree" | "round_tree" => luck.range(0.35, 0.6),
                "tall_grass" | "grass" => luck.range(0.5, 0.9),
                _ => luck.range(0.7, 1.1),
            };
            self.plant(asset, at, scale, luck.next());
        }
    }

    /// The plaza at the end of the lawn: a round paved floor, a plinth in three
    /// steps, and on it the head of Garuda with his shoulders and collar,
    /// looking down the lawn.
    fn garuda_plaza(&mut self, metal: &Metal) {
        let pavers = Paint::new(look::PAVERS, [184, 176, 160]).aged(0.4);
        let stone = Paint::new(look::STONE, [104, 102, 98]).aged(0.55);
        let sides = self.round(40);
        let floor: Vec<Vec3> = (0..sides).map(|i| {
            let angle = i as f32 / sides as f32 * TAU;
            vec3(15.0 * angle.cos(), 0.1, 15.0 * angle.sin())
        }).collect();
        self.fan(&floor, Vec3::Y, 1.0, pavers);
        for (step, (half, low, high)) in [(7.5, -0.4, 1.4), (6.2, 1.4, 2.8), (5.0, 2.8, 4.2)].into_iter().enumerate() {
            let paint = stone.shaded(1.0 - 0.05 * step as f32);
            self.block(vec3(-half, low, -half), vec3(half, high, half), paint);
        }
        self.steps(0.0, 4.0, -7.5, [0.1, 1.4], stone);
        let mut bust = self.at(vec3(0.0, 4.2, 0.0), 0.0);
        bust.garuda_bust(metal);
    }

    /// Garuda's head on his shoulders, as it stands on its own: 18 m tall.
    fn garuda_bust(&mut self, metal: &Metal) {
        let sides = self.round(28);
        self.lathe(Vec3::ZERO, &[(5.2, 0.0), (5.4, 0.6), (4.6, 1.0), (4.9, 1.6)], self.round(24), metal.deep);
        crate::statue::lump(self, vec3(0.0, 3.6, 0.6), vec3(7.2, 3.2, 4.6), sides, metal.green);
        crate::statue::lump(self, vec3(0.0, 5.6, -0.4), vec3(4.6, 3.0, 4.0), sides, metal.green);
        crate::statue::lump(self, vec3(0.0, 7.0, -1.8), vec3(3.8, 2.6, 3.4), sides, metal.green);
        self.at(vec3(0.0, 9.6, -2.6), 0.0).garuda_head(metal);
    }
}

/// Smooth random values from 0 to 1, about one change per unit.
fn noise(p: Vec2, seed: u32) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let u = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let corner = |dx: f32, dz: f32| {
        let (x, z) = ((cell.x + dx) as i32 as u32, (cell.y + dz) as i32 as u32);
        let mut dice = Dice::new(seed ^ x.wrapping_mul(0x8da6_b343) ^ z.wrapping_mul(0xd816_3841));
        dice.unit()
    };
    let (a, b, c, d) = (corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0), corner(1.0, 1.0));
    a + (b - a) * u.x + (c - a) * u.y + (a - b - c + d) * u.x * u.y
}
