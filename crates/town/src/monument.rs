//! The monument of the capital, after that of Bajra Sandhi in Renon: a tower
//! like the bell of a priest above a roof like an open flower, on a terrace in a
//! pond. Around it lie a court with a pavilion at each corner, a garden, and a
//! wall whose corners step back. Each side has the same gates and stairs.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use crate::carving::Masonry;
use crate::dice::Dice;
use crate::layout::Lot;
use crate::mesh::{Detail, Kit, Outline, Paint, Step, look};
use crate::parts::{Fill, Opening, Shade, Wall};

/// How wide it is with a little land around the wall, in metres.
const SIDE: f32 = 132.0;

// How high the floors lie above the land around it. Seventeen steps lead from
// the court up to the terrace.
const GARDEN: f32 = 1.5;
const COURT: f32 = 3.5;
const TERRACE: f32 = 6.39;
const WATER: f32 = 2.6;

// From the middle to the outer wall, to the wall around the court, to the edge
// of the pond, and to the walls of the terrace.
const WALL: f32 = 64.0;
const INNER: f32 = 33.4;
const POND: f32 = 28.0;
const BASE: f32 = 22.2;

/// Where the roof meets the look-out, and where the shaft ends in the bell.
const NECK: f32 = 13.95;
const HEAD: f32 = 28.8;

/// The petals of the roof, and with them the pillars below it.
const PETALS: usize = 16;

struct Stones {
    masonry: Masonry,
    /// Smooth and lighter: the roof, and the grooves of the shaft.
    pale: Paint,
    statues: Paint,
    floor: Paint,
}

/// The way from the middle towards an angle, seen from above.
fn towards(angle: f32) -> Vec3 {
    vec3(angle.cos(), 0.0, angle.sin())
}

pub fn monument(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    let scale = lot.width.min(lot.depth) / SIDE;
    let mut kit = kit.at(vec3(0.0, 0.0, 0.5 * lot.depth), 0.0);
    let mut kit = kit.sized(scale);
    let dark = |colour: [u8; 3], age: f32| Paint::new(look::PARAS, colour).aged(age);
    let stones = Stones {
        masonry: Masonry {
            body: dark([78, 76, 73], 0.6),
            trim: dark([91, 89, 85], 0.55),
            foot: dark([67, 66, 64], 0.7),
        },
        pale: dark([126, 124, 118], 0.45),
        statues: dark([164, 160, 150], 0.45),
        floor: Paint::new(look::STONE, [114, 111, 105]).aged(0.6),
    };
    kit.lawns(&dice);
    for side in 0..4 {
        let turn = side as f32 * FRAC_PI_2;
        let mut kit = kit.at(Vec3::ZERO, turn);
        kit.garden_side(&stones, &mut dice.fork(10 + side));
        kit.court_side(&stones, &mut dice.fork(20 + side));
        kit.terrace_side(&stones);
    }
    // The pond, and the building in it.
    let water = Paint::new(look::WATER, [52, 74, 50]).with([1, 0, 0]);
    kit.level([-POND, -POND, POND, POND], WATER, 0.7, water);
    kit.base(&stones);
    kit.gallery(&stones);
    kit.tower(&stones);
    // A small temple of its own in the corner towards the mountains.
    kit.at(vec3(50.0, GARDEN, 50.0), 0.0).little_temple(&stones, &mut dice.fork(3));
}

impl Kit<'_> {
    /// The lawn behind the outer wall, whose corners step back twice.
    fn lawns(&mut self, dice: &Dice) {
        let lawn = Paint::new(look::LAWN, [104, 126, 66]);
        for part in [
            [-43.0, -WALL, 43.0, -57.0],
            [-57.0, -57.0, 57.0, -43.0],
            [-WALL, -43.0, WALL, 43.0],
            [-57.0, 43.0, 57.0, 57.0],
            [-43.0, 57.0, 43.0, WALL],
        ] {
            self.level(part, GARDEN, 0.95, lawn);
        }
        // Real blades grow on it, wherever nothing is paved.
        let mut turf = dice.fork(1);
        let mut z = -WALL + 1.0;
        while z < WALL - 0.6 {
            let mut x = -WALL + 1.0;
            while x < WALL - 0.6 {
                let place = vec2(x, z) + vec2(turf.range(-0.25, 0.25), turf.range(-0.25, 0.25));
                x += 0.66;
                let (scale, form) = (turf.range(1.15, 1.6), turf.next() % 8);
                if on_the_lawn(place, 0.35) {
                    self.plant("turf", vec3(place.x, GARDEN - 0.02, place.y), scale, form);
                }
            }
            z += 0.66;
        }
    }

    /// A quarter of the garden: its wall, the gate in it, the paths, and what grows there.
    fn garden_side(&mut self, stones: &Stones, dice: &mut Dice) {
        let masonry = &stones.masonry;
        let gate = 6.6;
        for (index, (from, to)) in [
            (vec2(-43.0, -WALL), vec2(-gate, -WALL)),
            (vec2(gate, -WALL), vec2(43.0, -WALL)),
            (vec2(43.0, -WALL), vec2(43.0, -57.0)),
            (vec2(43.0, -57.0), vec2(57.0, -57.0)),
            (vec2(57.0, -57.0), vec2(57.0, -43.0)),
            (vec2(57.0, -43.0), vec2(WALL, -43.0)),
        ]
        .into_iter()
        .enumerate()
        {
            self.garden_wall(from, to, stones, index == 0);
        }
        // The split gate, with stairs on both sides of a bed of flowers.
        self.at(vec3(0.0, GARDEN, -WALL), 0.0).great_split_gate(5.4, 9.8, stones);
        let front = -WALL - 0.6;
        for side in [-1.0, 1.0] {
            self.stairs(side * 3.6, 4.4, front, [0.0, GARDEN], stones.floor);
            self.block(vec3(side * 6.2 - 0.4, -0.5, front - 3.1), vec3(side * 6.2 + 0.4, GARDEN - 0.35, front + 0.4), masonry.trim);
            self.at(vec3(side * 6.2, GARDEN - 0.35, front - 2.6), 0.0).lantern(stones);
        }
        self.block(vec3(-1.4, -0.5, front - 2.7), vec3(1.4, 0.75, front), masonry.trim);
        self.level([-1.25, front - 2.55, 1.25, front], 0.76, 0.8, Paint::new(look::EARTH, [96, 78, 60]));
        self.block(vec3(-7.2, -0.5, front), vec3(7.2, GARDEN - 0.02, -WALL + 1.6), masonry.foot);
        self.level([-3.4, front, 3.4, -55.0], GARDEN + 0.035, 0.95, stones.floor);
        for spot in 0..9 {
            let place = vec3(dice.range(-1.0, 1.0), 0.72, front - 0.25 - 0.26 * spot as f32);
            let (form, scale) = (dice.pick(&[3, 4, 5, 3, 0]), dice.range(0.45, 0.8));
            self.plant("shrub", place, scale, form);
        }

        // Two paths run around the court side by side, and meet in a mosaic on
        // each side of it.
        let paving = Paint::new(look::PAVERS, [124, 119, 110]).aged(0.5);
        for (half, round) in [(45.4, 15.0), (51.6, 20.0)] {
            self.path(half, round, 3.0, GARDEN + 0.03, paving);
        }
        self.level([-3.0, -43.0, 3.0, -INNER - 5.0], GARDEN + 0.035, 0.95, stones.floor);
        self.at(vec3(0.0, GARDEN + 0.05, -48.5), 0.0).mosaic(6.8);

        // Flowers between the paths and at the foot of the court, small trees on the lawn.
        let mut x = 9.0;
        while x < 31.0 {
            for side in [-1.0, 1.0] {
                let place = vec3(side * x + dice.range(-0.4, 0.4), GARDEN - 0.02, -48.5 + dice.range(-0.7, 0.7));
                let form = dice.pick(&[3, 4, 5, 0, 1, 6]);
                self.plant("shrub", place, dice.range(0.4, 0.62), form);
            }
            x += dice.range(1.4, 2.6);
        }
        for row in 0..2 {
            let mut x = 4.4 + 0.5 * row as f32;
            // One kind of plant for a while, and then another one.
            let mut kind = 5;
            while x < INNER - 4.0 {
                if dice.chance(0.16) {
                    kind = dice.pick(&[5, 3, 4, 6, 7, 1]);
                }
                for side in [-1.0, 1.0] {
                    let place = vec3(side * x, GARDEN - 0.02, -INNER - 1.3 - 1.0 * row as f32);
                    let size = if row == 0 { dice.range(0.75, 1.15) } else { dice.range(0.42, 0.62) };
                    self.plant("shrub", place, size, if row == 0 { kind } else { 0 });
                }
                x += if row == 0 { dice.range(0.8, 1.1) } else { 0.62 };
            }
        }
        for (x, z, asset, scale) in [
            (11.0, -40.0, "coconut_palm", 0.42),
            (19.0, -39.2, "frangipani", 1.0),
            (27.0, -40.5, "coconut_palm", 0.36),
            (10.0, -58.6, "frangipani", 1.05),
            (17.5, -59.6, "coconut_palm", 0.40),
            (25.0, -58.4, "frangipani", 0.95),
            (33.0, -59.4, "frangipani", 1.1),
            (40.0, -56.0, "round_tree", 0.34),
        ] {
            for side in [-1.0, 1.0] {
                let shift = vec3(dice.range(-1.2, 1.2), 0.0, dice.range(-0.7, 0.7));
                let luck = dice.next() % 16;
                self.plant(asset, vec3(side * x, GARDEN - 0.04, z) + shift, scale * dice.range(0.88, 1.12), luck);
            }
        }
        let mut x = 13.0;
        while x < 38.0 {
            for side in [-1.0, 1.0] {
                self.at(vec3(side * x, GARDEN, -53.8), 0.0).lantern(stones);
            }
            x += 12.0;
        }
        // Giants guard the way in.
        for side in [-1.0, 1.0] {
            let place = vec3(side * 5.4, GARDEN, -55.6);
            self.at(place, 0.0).figure(stones, 2.6);
        }
    }

    /// A quarter of the court: its wall with a balustrade, a tower gate with
    /// stairs, and a pavilion at the corner.
    fn court_side(&mut self, stones: &Stones, dice: &mut Dice) {
        let masonry = &stones.masonry;
        let Masonry { body, trim, foot } = *masonry;
        let (tall, passage) = (12.6, 2.6);
        // The wall of the platform, with mouldings, and a floor of large slabs on it.
        let [from, to] = [vec2(-INNER, -INNER), vec2(INNER, -INNER)];
        for (reach, low, high, paint) in [
            (0.45, GARDEN - 0.6, GARDEN + 0.35, foot),
            (0.25, GARDEN + 0.35, GARDEN + 0.6, trim),
            (0.0, GARDEN + 0.6, COURT - 0.45, body),
            (0.18, COURT - 0.45, COURT - 0.2, trim),
            (0.32, COURT - 0.2, COURT, trim),
        ] {
            let push = vec2(reach, 0.0);
            let z = -INNER - reach;
            self.upright(vec2(from.x - push.x, z), vec2(to.x + push.x, z), low, high, [0.75, 0.95], paint);
            if self.sees(0.3) {
                self.level([-INNER - reach, z, INNER + reach, -INNER + 0.1], high, 0.9, paint);
                if reach > 0.1 && low > GARDEN {
                    self.ceiling([-INNER - reach, z, INNER + reach, -INNER], low, 0.5, paint);
                }
            }
        }
        let y = COURT + 0.005;
        self.face([vec3(-INNER, y, -INNER), vec3(INNER, y, -INNER), vec3(POND, y, -POND), vec3(-POND, y, -POND)], Vec3::Y, 0.95, stones.floor);
        let pond = [vec2(POND, -POND), vec2(-POND, -POND)];
        self.upright(pond[0], pond[1], WATER - 0.8, COURT + 0.005, [0.5, 0.85], trim);
        let gate = 0.5 * passage + 0.105 * tall + 0.05 * tall * 4.4;
        let corner = INNER - 3.2;
        for (from, to) in [(vec2(-corner, -INNER), vec2(-gate, -INNER)), (vec2(gate, -INNER), vec2(corner, -INNER))] {
            self.at(vec3(0.0, COURT, 0.0), 0.0).compound_wall(from, to, 1.15, masonry, true);
        }
        let mut kori = self.at(vec3(0.0, COURT, -INNER), 0.0);
        kori.gate_tower(tall, passage, masonry, None);
        for back in [0.0, 1.0] {
            let mut face = kori.at(vec3(0.0, 0.36 * tall * 0.86 + 0.45, 0.0), back * std::f32::consts::PI);
            face.at(vec3(0.0, 0.0, -0.12 * tall * 0.97), 0.0).spirit(2.9, stones);
        }
        // Its foot reaches down to the garden, and stairs lead up between walls
        // that curl at their ends.
        let front = -INNER - 0.12 * tall - 0.35;
        self.block(vec3(-4.4, GARDEN - 0.5, front), vec3(4.4, COURT - 0.02, -INNER), foot);
        self.stairs(0.0, 3.6, front, [GARDEN, COURT], stones.floor);
        for side in [-1.0, 1.0] {
            let rail = [vec3(side * 2.15, COURT + 0.75, front + 0.1), vec3(side * 2.15, GARDEN + 0.7, front - 3.5)];
            self.serpent(rail, GARDEN - 0.4, 0.26, false, masonry);
        }
        // A flag beside it, and trees in pots.
        self.national_flag(vec3(-7.6, GARDEN, front - 1.2), 9.0);
        for side in [-1.0, 1.0] {
            for (x, z) in [(3.5, front - 3.3), (8.0, -INNER + 1.6)] {
                let base = if z > front { COURT } else { GARDEN };
                self.pot(vec3(side * x, base, z), 0.85, stones.pale);
                self.plant("shrub", vec3(side * x, base + 0.72, z), 0.8, dice.pick(&[5, 0, 1]));
            }
        }
        for place in [vec3(16.0, COURT, -INNER + 1.4), vec3(-16.0, COURT, -INNER + 1.4)] {
            self.at(place, 0.0).lantern(stones);
        }
        self.at(vec3(INNER, 0.0, -INNER), 0.0).corner_pavilion(stones);
    }

    /// A quarter of the way over the pond: stairs between two serpents, and the
    /// gate of the building with the face of a spirit above it.
    fn terrace_side(&mut self, stones: &Stones) {
        let masonry = &stones.masonry;
        let front = -BASE - 0.25;
        self.block(vec3(-2.9, WATER - 0.6, front - 5.2), vec3(2.9, COURT - 0.05, front + 0.3), masonry.foot);
        self.stairs(0.0, 4.4, front, [COURT, TERRACE], stones.floor);
        for side in [-1.0, 1.0] {
            let rail = [vec3(side * 2.6, TERRACE + 0.75, front + 0.4), vec3(side * 2.6, COURT + 0.7, front - 4.9)];
            self.serpent(rail, WATER - 0.4, 0.34, true, masonry);
        }
        let tall = 9.6;
        let mut gate = self.at(vec3(0.0, TERRACE, -BASE + 2.4), 0.0);
        gate.gate_tower(tall, 2.6, masonry, None);
        gate.at(vec3(0.0, 0.36 * tall * 0.86 + 0.5, -0.12 * tall * 0.97), 0.0).spirit(4.2, stones);
        for side in [-1.0, 1.0] {
            let place = vec3(side * 4.9, TERRACE, -BASE + 1.7);
            self.at(place, 0.0).figure(stones, 2.2);
        }
    }

    /// The walls of the terrace, which rise from the water in many mouldings, and
    /// the balustrade around it.
    fn base(&mut self, stones: &Stones) {
        let masonry = &stones.masonry;
        let Masonry { body, trim, foot } = *masonry;
        let step = |height: f32, grow: f32, paint: Paint| Step { height, grow, paint };
        let notch = 1.7;
        let outline = if self.sees(0.4) {
            Outline::notched(Vec2::splat(BASE), Vec2::splat(notch), 2)
        } else {
            Outline::rectangle(Vec2::splat(BASE))
        };
        let steps = if self.sees(0.3) {
            vec![
                step(WATER - 0.8, 0.55, foot),
                step(WATER + 0.45, 0.55, trim),
                step(WATER + 0.45, 0.38, trim),
                step(WATER + 0.72, 0.38, trim),
                step(WATER + 0.72, 0.16, trim),
                step(WATER + 0.95, 0.16, trim),
                step(WATER + 0.95, 0.0, body),
                step(TERRACE - 0.85, 0.0, trim),
                step(TERRACE - 0.85, 0.14, trim),
                step(TERRACE - 0.62, 0.14, trim),
                step(TERRACE - 0.62, 0.28, trim),
                step(TERRACE - 0.42, 0.28, body),
                step(TERRACE - 0.42, 0.2, trim),
                step(TERRACE - 0.26, 0.2, trim),
                step(TERRACE - 0.26, 0.42, trim),
                step(TERRACE, 0.42, stones.floor),
            ]
        } else {
            vec![step(WATER - 0.8, 0.4, foot), step(WATER + 0.7, 0.0, body), step(TERRACE - 0.6, 0.0, trim), step(TERRACE - 0.3, 0.4, trim), step(TERRACE, 0.4, stones.floor)]
        };
        self.stack(Vec3::ZERO, &outline, &steps, [0.6, 1.0]);
        for side in 0..4 {
            let mut kit = self.at(Vec3::ZERO, side as f32 * FRAC_PI_2);
            // Carved panels between pilasters.
            if kit.sees(0.22) {
                let (low, high) = (WATER + 1.05, TERRACE - 0.95);
                let half = BASE - 2.0 * notch - 0.3;
                let count = 14;
                let wide = 2.0 * half / count as f32;
                for panel in 0..count {
                    let x = -half + (panel as f32 + 0.5) * wide;
                    if x.abs() < 3.4 {
                        continue;
                    }
                    let z = -BASE - 0.02;
                    kit.panel(vec2(x - 0.36 * wide, z), vec2(x + 0.36 * wide, z), low + 0.08, high - 0.08, trim);
                    kit.block(vec3(x + 0.42 * wide, low, z - 0.1), vec3(x + 0.58 * wide, high, z + 0.1), trim);
                }
            }
            let mut top = kit.at(vec3(0.0, TERRACE, 0.0), 0.0);
            let edge = -BASE + 0.1;
            let (inner, outer) = (BASE - 2.0 * notch - 0.1, BASE - notch - 0.1);
            for (from, to) in [
                (vec2(-inner, edge), vec2(-6.2, edge)),
                (vec2(6.2, edge), vec2(inner, edge)),
                (vec2(inner, edge), vec2(inner, edge + notch)),
                (vec2(inner, edge + notch), vec2(outer, edge + notch)),
                (vec2(outer, edge + notch), vec2(outer, edge + 2.0 * notch)),
                (vec2(outer, edge + 2.0 * notch), vec2(BASE - 0.1, edge + 2.0 * notch)),
            ] {
                top.compound_wall(from, to, 1.05, masonry, from.distance(to) > 3.0);
            }
        }
    }

    /// The round hall on the terrace: a wall with doors, pillars like umbrellas
    /// around it, and the roof like an open flower.
    fn gallery(&mut self, stones: &Stones) {
        let Masonry { body, trim, foot } = stones.masonry;
        let floor = TERRACE + 0.17;
        let high = TERRACE + 3.6;
        let (wall, pillars) = (13.4, 16.1);
        let sector = TAU / PETALS as f32;
        self.lathe(vec3(0.0, TERRACE - 0.1, 0.0), &[(17.0, 0.0), (17.0, 0.27), (0.1, 0.27)], self.round(48), stones.floor);
        let gold = Paint::new(look::PANEL, [168, 124, 62]);
        let door = Paint::new(look::WOOD, [104, 66, 46]);
        for side in 0..PETALS {
            // The first one looks to the front.
            let angle = side as f32 * sector - FRAC_PI_2;
            let ends = [angle - 0.5 * sector, angle + 0.5 * sector].map(|it| towards(it) * wall);
            let [from, to] = ends.map(|it| vec2(it.x, it.z));
            let long = from.distance(to);
            let wide = if side % 4 == 0 { 2.4 } else { 1.7 };
            let opening = if side % 2 == 0 {
                Opening::new(0.5 * long, wide, 0.0, 3.1, Fill::Door(door)).arched(0.6)
            } else {
                Opening::new(0.5 * long, 2.0, 0.9, 1.9, Fill::Window { frame: door, panes: [2, 1] })
            };
            let shade = Shade { ground: Some(floor), eaves: Some(high) };
            self.wall(&Wall { from, to, low: floor, high, paint: body, shade, thick: 0.25 }, &[opening]);
            if self.near() && side % 2 == 0 {
                let out = towards(angle);
                let aside = vec3(-out.z, 0.0, out.x) * (0.5 * wide + 0.35);
                let middle = out * (wall * (0.5 * sector).cos() + 0.03);
                let [a, b] = [middle - aside, middle + aside].map(|it| vec2(it.x, it.z));
                self.band(a, b, floor + 3.2, floor + 3.75, 0, gold);
            }
            // A pillar at each rib, which opens like an umbrella below the roof.
            let foot_at = towards(angle + 0.5 * sector) * pillars + Vec3::Y * floor;
            if self.sees(1.2) {
                let sides = self.sides(12);
                self.lathe(
                    foot_at,
                    &[(0.62, 0.0), (0.62, 0.35), (0.50, 0.42), (0.44, 0.7), (0.38, 2.45), (0.52, 2.52), (0.52, 2.66), (0.44, 2.7), (0.66, 2.95), (1.15, 3.32), (1.2, 3.44)],
                    sides,
                    trim,
                );
            }
        }
        // A ring lies on the pillars, with tiles on its edge.
        let round = self.round(64);
        let ceiling = |u: f32, v: f32| towards(u * TAU) * (wall - 0.1 + (17.5 - wall) * v) + Vec3::Y * high;
        self.surface([round, 1], vec2(96.0, 4.0), &ceiling, &|_| Vec3::NEG_Y, 0.42, body);
        self.lathe(Vec3::Y * high, &[(17.4, 0.0), (17.4, 0.24), (17.62, 0.30), (17.72, 0.42), (17.55, 0.50), (15.6, 0.86), (13.0, 1.0)], round, trim);
        if self.near() {
            for tile in 0..180 {
                let out = towards(tile as f32 / 180.0 * TAU);
                let aside = vec3(-out.z, 0.0, out.x) * 0.2;
                let at = |r: f32, y: f32| out * r + Vec3::Y * (high + y);
                let mut kit = self.little();
                kit.tri([at(17.75, 0.46) - aside, at(17.75, 0.46) + aside, at(17.78, 0.12)], out, 0.9, trim);
                kit.beam(at(15.6, 0.90), at(17.7, 0.52), 0.13, 0.09, trim);
            }
        }

        // The ribs run down from the neck and curl up at their ends. Between them
        // the roof sags like cloth.
        let (neck, neck_high) = (7.3, NECK);
        let rib = |v: f32| {
            let r = neck + 9.6 * v;
            let y = neck_high - 2.75 * v.powf(0.74) + 0.95 * ((v - 0.70) / 0.30).max(0.0).powi(2);
            vec2(r, y)
        };
        let valley = |v: f32| {
            let r = neck + 8.7 * v;
            let y = neck_high - 0.1 - 3.1 * v.powf(0.72);
            vec2(r, y)
        };
        let leaf = self.detail;
        let [across, down] = match leaf {
            Detail::Near => [8, 10],
            Detail::Middle => [6, 6],
            Detail::Far => [4, 3],
            Detail::Distant => [2, 2],
        };
        for petal in 0..PETALS {
            let first = (petal as f32 - 0.5) * sector - FRAC_PI_2;
            let at = |u: f32, v: f32| {
                let sag = (u * std::f32::consts::PI).sin().max(0.0).powf(0.8);
                let place = rib(v).lerp(valley(v), sag);
                towards(first + u * sector) * place.x + Vec3::Y * place.y
            };
            let size = vec2(5.0, 10.5);
            self.surface([across, down], size, &at, &|_| Vec3::Y, 1.0, stones.pale);
            if self.sees(0.3) {
                // Its edge, and carved fields below the ribs, down to the ring.
                let edge = |u: f32, v: f32| at(u, 1.0) * vec3(1.004, 1.0, 1.004) - Vec3::Y * 0.26 * v;
                self.surface([across, 1], vec2(5.0, 0.26), &edge, &|it| vec3(it.x, 0.0, it.z), 0.9, trim);
                let field = |u: f32, v: f32| {
                    let top = at(u, 1.0);
                    let end = high + 0.7;
                    (top * vec3(0.985, 1.0, 0.985)).with_y(top.y + (end - top.y).min(0.0) * v)
                };
                let carved = Paint { look: look::PANEL, ..trim.shaded(0.9) };
                self.surface([across, 1], vec2(4.0, 1.0), &field, &|it| vec3(it.x, 0.0, it.z), 0.7, carved);
                let out = towards(first);
                let line: Vec<Vec3> = (0..=down).map(|it| {
                    let it = rib(it as f32 / down as f32);
                    out * it.x + Vec3::Y * (it.y + 0.05)
                }).collect();
                self.tube(&line, &[0.17], self.sides(6), trim);
                let tip = rib(1.0);
                self.horn(out * (tip.x + 0.1) + Vec3::Y * (tip.y - 0.1), vec2(out.x, out.z), 1.25, trim);
            }
        }
        // Below the windows of the look-out.
        self.lathe(vec3(0.0, neck_high - 0.35, 0.0), &[(7.6, 0.0), (7.6, 0.4), (7.1, 0.5), (7.1, 0.75)], self.round(48), foot);
    }

    /// The look-out with its windows, the fluted shaft, and the bell of the priest
    /// with four arms and the point of a vajra.
    fn tower(&mut self, stones: &Stones) {
        let Masonry { body, trim, .. } = stones.masonry;
        let up = |y: f32| Vec3::Y * y;
        // The look-out: windows all around between posts, below a shallow roof.
        let (low, high) = (NECK + 0.4, 16.6);
        let count = if self.near() { 24 } else { 16 };
        let glass = Paint::new(look::JOINERY, [92, 90, 86]).with([42, 60, 0]);
        for side in 0..count {
            let ends = [side, side + 1].map(|it| towards(it as f32 / count as f32 * TAU));
            let [from, to] = ends.map(|it| vec2(it.x, it.z) * 6.6);
            let wide = from.distance(to);
            self.picture(from, to, low, high, [0.0, 0.0, wide, high - low], glass);
            if self.sees(0.35) {
                let foot = ends[0] * 6.85 + up(low);
                self.tube(&[foot, foot + up(high - low)], &[0.17], self.sides(6), trim);
            }
        }
        let round = self.round(48);
        self.lathe(up(high), &[(6.7, -0.05), (7.35, 0.0), (7.5, 0.16), (7.35, 0.34), (6.9, 0.42), (3.6, 1.05)], round, stones.pale);

        // The foot of the shaft: one ring on the other.
        let foot = 17.4;
        let rings = [
            (4.0, 0.0), (4.0, 0.22), (3.72, 0.3), (3.72, 0.62), (3.95, 0.7), (4.02, 0.92), (3.9, 1.12), (3.42, 1.25), (3.2, 1.36), (3.2, 1.62),
            (3.34, 1.7), (3.34, 1.95), (2.95, 2.05), (2.8, 2.3), (2.62, 2.42),
        ];
        let few = [(4.0, 0.0), (4.0, 1.1), (3.25, 1.3), (3.3, 1.9), (2.62, 2.4)];
        self.lathe(up(foot), if self.sees(0.3) { &rings } else { &few }, round, trim);

        // The shaft: eight broad ribs with light grooves between them.
        let (from, to) = (foot + 2.4, HEAD);
        if self.sees(0.9) {
            let wide = |t: f32| 2.52 - 0.46 * t;
            for rib in 0..8 {
                let middle = (rib as f32 + 0.5) * TAU / 8.0;
                let (half, slope) = (0.235, 0.03);
                let at = |angle: f32, inside: f32, t: f32| towards(angle) * (wide(t) - inside) + up(from + (to - from) * t);
                let strip = |kit: &mut Self, a: (f32, f32), b: (f32, f32), across: usize, paint: Paint| {
                    let place = |u: f32, v: f32| at(a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u, 1.0 - v);
                    let size = vec2((b.0 - a.0).abs() * 2.3 + (b.1 - a.1).abs(), to - from);
                    kit.surface([across, 1], size, &place, &|it| vec3(it.x, 0.0, it.z), 0.92, paint);
                };
                let groove = 0.30;
                strip(self, (middle - half, 0.0), (middle + half, 0.0), 3, body);
                strip(self, (middle + half, 0.0), (middle + half + slope, groove), 1, trim);
                strip(self, (middle - half - slope, groove), (middle - half, 0.0), 1, trim);
                let next = middle + TAU / 8.0;
                strip(self, (middle + half + slope, groove), (next - half - slope, groove), 2, stones.pale);
            }
        } else {
            self.lathe(up(from), &[(2.5, 0.0), (2.05, to - from)], round.max(8), body);
        }

        // Rings at its head, then the bell in three swellings, the highest one
        // like a parasol. Measured from a photo.
        let head = HEAD;
        let bell = [
            (2.12, 0.0), (2.42, 0.10), (2.62, 0.35), (2.66, 0.62), (2.50, 0.88), (2.24, 0.98), (2.24, 1.16), (2.52, 1.26), (2.68, 1.55), (2.60, 1.90),
            (2.30, 2.12), (1.98, 2.2), (1.98, 2.42), (1.80, 2.5), (1.74, 2.7), (1.74, 3.75), (1.86, 3.85), (1.90, 4.15), (2.22, 4.35), (2.50, 4.62),
            (2.52, 4.86), (2.38, 5.02), (2.40, 5.2), (2.34, 5.6), (2.12, 6.15), (1.78, 6.6), (1.46, 6.85), (1.46, 7.05), (1.60, 7.1), (1.60, 7.3),
            (1.36, 7.4), (1.30, 7.62), (1.62, 7.95), (2.02, 8.2), (2.18, 8.45), (2.16, 8.62), (1.88, 8.9), (1.42, 9.05), (1.20, 9.1), (1.20, 9.3),
            (1.02, 9.4), (0.98, 9.62), (0.74, 9.7), (0.72, 9.9), (0.42, 10.0), (0.40, 10.5), (0.56, 10.56), (0.58, 10.75), (0.44, 10.85), (0.62, 11.05),
            (1.02, 11.4), (1.12, 11.62), (0.92, 11.68), (0.55, 11.9), (0.40, 12.3), (0.44, 12.6), (0.42, 13.1), (0.22, 13.9), (0.10, 15.3), (0.02, 15.8),
        ];
        if self.sees(1.0) {
            let every = if self.sees(0.3) { 1 } else { 3 };
            let profile: Vec<(f32, f32)> = bell.iter().copied().enumerate().filter(|(index, _)| index % every == 0 || *index + 1 == bell.len()).map(|it| it.1).collect();
            self.lathe(up(head), &profile, self.round(32), trim);
        } else {
            self.lathe(up(head), &[(2.6, 0.0), (2.6, 2.0), (1.8, 2.6), (2.5, 4.8), (1.4, 7.0), (2.1, 8.4), (0.5, 10.0), (1.1, 11.5), (0.3, 13.0), (0.0, 15.8)], round.max(6), trim);
        }
        for arm in 0..4 {
            let mut kit = self.at(up(head), arm as f32 * FRAC_PI_2);
            kit.arm(stones);
        }
    }

    /// One of the arms of the bell: it grows out of a carved head, bends up like a
    /// hook, and carries a small bell. And the prong above it.
    fn arm(&mut self, stones: &Stones) {
        let Masonry { trim, .. } = stones.masonry;
        let out = |r: f32, y: f32| vec3(0.0, y, -r);
        if !self.sees(1.3) {
            return;
        }
        let sides = self.sides(8);
        let hook = [out(1.6, 2.95), out(2.15, 3.15), out(2.75, 3.5), out(3.25, 4.0), out(3.36, 4.55), out(3.2, 5.0), out(2.98, 5.35)];
        self.tube(&hook, &[0.42, 0.36, 0.33, 0.31, 0.28, 0.24, 0.24], sides, stones.pale);
        self.tube(&[out(2.9, 3.7), out(3.35, 3.65), out(3.62, 3.9)], &[0.2, 0.14, 0.02], sides, stones.pale);
        // The small bell, with the same outline as the large one.
        let small = [
            (0.30, 0.0), (0.52, 0.12), (0.62, 0.32), (0.44, 0.48), (0.42, 0.56), (0.62, 0.72), (0.70, 0.98), (0.58, 1.28), (0.40, 1.46), (0.52, 1.58),
            (0.54, 1.74), (0.34, 1.90), (0.30, 2.04), (0.36, 2.12), (0.20, 2.26), (0.09, 2.5), (0.0, 3.1),
        ];
        let few = [(0.3, 0.0), (0.6, 0.3), (0.42, 0.52), (0.7, 0.98), (0.4, 1.46), (0.5, 1.7), (0.1, 2.4), (0.0, 3.1)];
        self.lathe(out(2.98, 5.2), if self.near() { &small } else { &few }, self.sides(12), trim);
        if self.sees(0.3) {
            // The head at its root, between leaves.
            self.lathe(out(1.72, 2.25), &[(0.25, 0.0), (0.6, 0.25), (0.66, 0.6), (0.45, 0.95), (0.0, 1.1)], sides, trim);
            for side in [-0.75, 0.0, 0.75] {
                self.leaf(out(1.95, 2.45) + Vec3::X * side * 0.8, vec2(side, -1.0).normalize(), 0.75, trim);
                self.leaf(out(0.62, 10.9) + Vec3::X * side * 0.5, vec2(side, -1.0).normalize(), 0.62, trim);
            }
        }
        // Four prongs close around the point like the petals of a bud.
        let prong = [out(0.35, 12.0), out(0.85, 12.15), out(1.08, 12.5), out(0.98, 13.0), out(0.72, 13.35), out(0.80, 13.9)];
        self.tube(&prong, &[0.2, 0.24, 0.22, 0.18, 0.14, 0.03], sides.min(6), stones.pale);
    }

    /// The wall around the garden: slabs like pointed leaves between pillars, on a
    /// foot that holds the garden. It is seen from the left of the way. Only the `last` has a pillar at its
    /// end: elsewhere the next one begins with it.
    fn garden_wall(&mut self, from: Vec2, to: Vec2, stones: &Stones, last: bool) {
        let Masonry { trim, foot, .. } = stones.masonry;
        let long = from.distance(to);
        let along = (to - from) / long;
        let out = crate::mesh::out_of(from, to);
        let both = |kit: &mut Self, reach: f32, [low, high]: [f32; 2], paint: Paint| {
            let push = out * reach;
            kit.upright(from + push, to + push, low, high, [0.7, 0.95], paint);
            kit.upright(to - push, from - push, low, high, [0.7, 0.95], paint);
            let places = [from + push, to + push, to - push, from - push].map(|it| vec3(it.x, high, it.y));
            kit.face(places, Vec3::Y, 0.95, paint);
        };
        let rail = GARDEN + 0.42;
        both(self, 0.42, [-0.6, GARDEN - 0.25], foot);
        both(self, 0.30, [GARDEN - 0.25, rail], trim);
        if !self.sees(0.9) {
            both(self, 0.12, [rail, rail + 1.05], trim);
            return;
        }
        let bays = (long / 6.6).round().max(1.0) as usize;
        for bay in 0..bays + usize::from(last) {
            let place = from + along * long * bay as f32 / bays as f32;
            self.stub(vec3(place.x, rail - 0.1, place.y), 0.36, 1.45, &stones.masonry);
        }
        for bay in 0..bays {
            let first = from + along * long * bay as f32 / bays as f32;
            let room = long / bays as f32 - 0.95;
            let count = (room / 1.75).round().max(1.0) as usize;
            let wide = room / count as f32;
            for slab in 0..count {
                let middle = first + along * (0.475 + wide * (slab as f32 + 0.5));
                self.shield(middle, along, rail, wide * 0.96, 1.25, trim);
            }
        }
    }

    /// An upright slab like a pointed leaf, with carving on both sides.
    fn shield(&mut self, middle: Vec2, along: Vec2, low: f32, wide: f32, tall: f32, paint: Paint) {
        let outline: &[(f32, f32)] = if self.near() {
            &[(-0.40, 0.0), (0.40, 0.0), (0.49, 0.2), (0.5, 0.45), (0.42, 0.68), (0.24, 0.86), (0.0, 1.0), (-0.24, 0.86), (-0.42, 0.68), (-0.5, 0.45), (-0.49, 0.2)]
        } else {
            &[(-0.45, 0.0), (0.45, 0.0), (0.5, 0.45), (0.0, 1.0), (-0.5, 0.45)]
        };
        let normal = vec3(along.y, 0.0, -along.x);
        let carved = Paint { look: look::PANEL, ..paint };
        let at = |it: &(f32, f32), push: f32| {
            let place = middle + along * it.0 * wide;
            vec3(place.x, low + it.1 * tall, place.y) + normal * push
        };
        for push in [0.09, -0.09] {
            let ring: Vec<Vec3> = outline.iter().map(|it| at(it, push)).collect();
            self.fan(&ring, normal * push, 0.9, carved);
        }
        if self.near() {
            for index in 1..outline.len() {
                let (a, b) = (&outline[index], &outline[(index + 1) % outline.len()]);
                let places = [at(a, 0.09), at(b, 0.09), at(b, -0.09), at(a, -0.09)];
                let out = 0.5 * (places[0] + places[2]) - vec3(middle.x, low + 0.4 * tall, middle.y);
                self.little().face(places, out, 0.9, paint);
            }
        }
    }

    /// A short, square pillar with a cap like a small roof of stone.
    pub fn stub(&mut self, foot: Vec3, half: f32, tall: f32, masonry: &Masonry) {
        self.firm_post(foot, [2.0 * half, tall]);
        if !self.sees(3.0 * half) {
            return;
        }
        let Masonry { body, trim, .. } = *masonry;
        let unit = 2.0 * half;
        let step = |height: f32, grow: f32, paint: Paint| Step { height, grow: grow * unit, paint };
        let outline = Outline::rectangle(Vec2::splat(half));
        let steps = if self.near() {
            vec![
                step(-0.3, 0.14, trim),
                step(0.22, 0.14, trim),
                step(0.22, 0.0, body),
                step(tall - 0.42 * unit, 0.0, trim),
                step(tall - 0.42 * unit, 0.10, trim),
                step(tall - 0.26 * unit, 0.10, trim),
                step(tall - 0.26 * unit, 0.26, trim),
                step(tall, 0.26, trim),
                step(tall + 0.26 * unit, 0.04, trim),
                step(tall + 0.26 * unit, 0.12, trim),
                step(tall + 0.36 * unit, 0.12, trim),
                step(tall + 0.72 * unit, -0.20, trim),
            ]
        } else {
            vec![step(-0.3, 0.05, body), step(tall - 0.3 * unit, 0.05, trim), step(tall - 0.3 * unit, 0.24, trim), step(tall, 0.24, trim), step(tall + 0.72 * unit, -0.2, trim)]
        };
        self.stack(foot, &outline, &steps, [0.75, 1.0]);
        if self.near() {
            let top = foot + Vec3::Y * (tall + 0.70 * unit);
            let shape = [(0.26, 0.0), (0.30, 0.14), (0.16, 0.26), (0.22, 0.42), (0.08, 0.62), (0.0, 1.0)];
            self.little().lathe(top, &shape.map(|(r, y)| (r * unit, y * unit)), 6, trim);
        }
    }

    /// A tall split gate, with wings of stone that curl on its outer sides.
    fn great_split_gate(&mut self, passage: f32, tall: f32, stones: &Stones) {
        let masonry = &stones.masonry;
        self.split_gate(passage, tall, masonry);
        let trim = masonry.trim;
        for side in [-1.0, 1.0] {
            let mut kit = self.facing(side);
            // It stands on a broad foot that reaches down to the land outside.
            kit.block(vec3(0.5 * passage - 0.05, -GARDEN - 0.5, -0.17 * tall), vec3(0.5 * passage + 0.42 * tall, 0.02, 0.17 * tall), masonry.foot);
            if kit.sees(0.3) {
                for (x, y, size) in [(0.300, 0.415, 0.100), (0.215, 0.605, 0.080)] {
                    kit.wing(vec3(0.5 * passage + x * tall, y * tall, 0.0), size * tall, trim);
                }
            }
        }
    }

    /// A flat curl like the shoot of a fern, in the plane of a wall that faces the
    /// front. It begins at its foot on the left, and bulges to the right.
    fn curl(&mut self, middle: Vec3, radius: f32, turns: f32, deep: f32, paint: Paint) {
        let steps = if self.near() { 18 } else { 9 };
        let mut line = Vec::with_capacity(steps + 1);
        let mut thick = Vec::with_capacity(steps + 1);
        for step in 0..=steps {
            let t = step as f32 / steps as f32;
            let angle = -0.42 * TAU + t * turns * TAU;
            let r = radius * (1.0 - 0.78 * t);
            line.push(middle + vec3(angle.cos() * r, angle.sin() * r, 0.0));
            thick.push(radius * (0.26 - 0.13 * t) * deep.max(0.6));
        }
        let sides = self.sides(8);
        self.tube(&line, &thick, sides, paint);
        if self.near() {
            // Leaves along its back.
            for leaf in 0..6 {
                let t = (0.17 + 0.09 * leaf as f32) / turns;
                let angle = -0.42 * TAU + t * turns * TAU;
                let way = vec3(angle.cos(), angle.sin(), 0.0);
                let r = radius * (1.0 - 0.78 * t);
                let place = middle + way * r * 1.08;
                let size = radius * 0.42;
                let aside = vec3(way.y, -way.x, 0.0) * size * 0.32;
                for push in [-1.0, 1.0] {
                    let front = Vec3::Z * push * 0.09;
                    self.tri([place - aside + front, place + aside + front, place + way * size + aside * 1.4], front, 0.9, paint);
                }
            }
        }
    }

    /// A wing of stone on the outer side of a tower to its left, with a gap
    /// between the two: an arch with feathers on its back.
    fn wing(&mut self, middle: Vec3, radius: f32, paint: Paint) {
        let steps = if self.near() { 14 } else { 7 };
        let way = |t: f32| {
            let angle = (-125.0 + 275.0 * t).to_radians();
            vec3(angle.cos(), 1.12 * angle.sin(), 0.0)
        };
        let line: Vec<Vec3> = (0..=steps).map(|it| {
            let t = it as f32 / steps as f32;
            middle + way(t) * radius * (0.80 - 0.10 * t)
        }).collect();
        let thick: Vec<f32> = (0..=steps).map(|it| radius * (0.21 - 0.06 * it as f32 / steps as f32)).collect();
        self.tube(&line, &thick, self.sides(8), paint);
        // Broad feathers lie over each other like those of a bird: all of them
        // sweep upwards, and the upper ones are the longest.
        let feathers = if self.near() { 8 } else { 5 };
        for feather in 0..feathers {
            let share = feather as f32 / (feathers - 1) as f32;
            let t = 0.16 + 0.60 * share;
            let out = way(t).normalize();
            let lean = (out * (0.95 - 0.35 * share) + Vec3::Y * (0.35 + 0.55 * share)).normalize();
            let long = radius * (0.50 + 0.42 * (share * std::f32::consts::PI).sin().max(0.0) * (0.6 + 0.6 * share));
            let root = middle + way(t) * radius * 0.66;
            let aside = vec3(lean.y, -lean.x, 0.0);
            let shape = [(-0.26, 0.0), (0.26, 0.0), (0.40, 0.42), (0.38, 0.72), (0.20, 0.95), (-0.12, 1.0), (-0.34, 0.78), (-0.38, 0.42)];
            let deep = 0.12 * radius + 0.028 * (feather % 3) as f32;
            let ring = |push: f32| -> Vec<Vec3> {
                shape.iter().map(|&(x, y)| root + aside * x * 0.95 * radius * 0.72 + lean * y * long + Vec3::Z * push).collect()
            };
            let (front, back) = (ring(-deep), ring(deep));
            self.fan(&front, Vec3::NEG_Z, 0.92, paint);
            self.fan(&back, Vec3::Z, 0.92, paint);
            if self.near() {
                for index in 1..shape.len() {
                    let next = (index + 1) % shape.len();
                    let middle = root + lean * 0.5 * long;
                    let out = 0.5 * (front[index] + front[next]) - middle;
                    self.little().face([front[index], front[next], back[next], back[index]], out.with_z(0.0), 0.85, paint);
                }
            }
        }
    }

    /// The face of a spirit that keeps evil out, on a wall behind the origin. It
    /// looks to the front and is about so wide.
    fn spirit(&mut self, wide: f32, stones: &Stones) {
        let trim = stones.masonry.trim;
        self.face_of_stone(wide, trim.shaded(1.16), stones.pale.shaded(1.08));
    }

    /// The same of any stone, with eyes and tusks of a lighter one.
    pub fn face_of_stone(&mut self, wide: f32, stone: Paint, white: Paint) {
        if !self.sees(0.25 * wide) {
            return;
        }
        let w = wide;
        let trim = stone.shaded(0.88);
        let sides = self.sides(12);
        let ball = |kit: &mut Self, middle: Vec3, r: f32, y: f32, paint: Paint| {
            let shape = [(0.0, -1.0), (0.62, -0.78), (0.95, -0.32), (0.95, 0.32), (0.62, 0.78), (0.0, 1.0)];
            kit.lathe(middle, &shape.map(|(a, b)| (a * r, b * y)), sides, paint);
        };
        ball(self, vec3(0.0, 0.16 * w, -0.02 * w), 0.27 * w, 0.22 * w, stone);
        if self.sees(0.09 * w) {
            let black = Paint::new(look::PAINT, [22, 20, 18]).with([120, 0, 0]);
            for side in [-1.0, 1.0] {
                ball(self, vec3(side * 0.115 * w, 0.19 * w, -0.225 * w), 0.058 * w, 0.055 * w, white);
                ball(self, vec3(side * 0.115 * w, 0.185 * w, -0.272 * w), 0.018 * w, 0.018 * w, black);
                ball(self, vec3(side * 0.06 * w, 0.075 * w, -0.28 * w), 0.05 * w, 0.045 * w, stone);
                ball(self, vec3(side * 0.20 * w, 0.06 * w, -0.17 * w), 0.10 * w, 0.085 * w, stone);
                // Brows, tusks and curls of hair.
                let brow = [vec3(side * 0.02 * w, 0.205 * w, -0.285 * w), vec3(side * 0.10 * w, 0.262 * w, -0.265 * w), vec3(side * 0.20 * w, 0.27 * w, -0.19 * w), vec3(side * 0.28 * w, 0.35 * w, -0.10 * w)];
                self.tube(&brow, &[0.036 * w, 0.044 * w, 0.036 * w, 0.008 * w], 6, trim);
                let tusk = [vec3(side * 0.15 * w, 0.02 * w, -0.24 * w), vec3(side * 0.18 * w, -0.05 * w, -0.27 * w), vec3(side * 0.225 * w, -0.03 * w, -0.28 * w)];
                self.tube(&tusk, &[0.026 * w, 0.02 * w, 0.003 * w], 5, white);
                let mut kit = self.facing(side);
                kit.curl(vec3(0.40 * w, 0.10 * w, -0.05 * w), 0.15 * w, 1.6, 0.8, trim);
                kit.curl(vec3(0.50 * w, -0.16 * w, -0.05 * w), 0.10 * w, 1.6, 0.8, trim);
            }
            ball(self, vec3(0.0, 0.12 * w, -0.30 * w), 0.055 * w, 0.055 * w, stone);
            // Its upper lip runs along the arch, with teeth below it.
            let lip: Vec<Vec3> = (0..=10).map(|it| {
                let x = it as f32 / 5.0 - 1.0;
                vec3(0.42 * x * w, (0.015 - 0.20 * x.abs().powf(2.2)) * w, (-0.22 + 0.10 * x.abs()) * w)
            }).collect();
            self.tube(&lip, &[0.045 * w], self.sides(8), trim);
            for tooth in 0..6 {
                let x = (tooth as f32 - 2.5) * 0.044 * w;
                self.little().block(vec3(x - 0.017 * w, -0.045 * w, -0.24 * w), vec3(x + 0.017 * w, 0.0, -0.205 * w), stone);
            }
            for leaf in -2..=2 {
                let x = leaf as f32;
                self.leaf(vec3(0.10 * x * w, (0.33 - 0.025 * x * x) * w, -0.10 * w), vec2(0.35 * x, -1.0).normalize(), (0.26 - 0.03 * x.abs()) * w, trim);
            }
        }
    }

    /// Stairs, and a slope instead of them where nobody can tell the difference.
    fn stairs(&mut self, middle: f32, width: f32, z: f32, [low, high]: [f32; 2], paint: Paint) {
        if self.sees(0.25) {
            self.steps(middle, width, z, [low, high], paint);
            return;
        }
        let run = 0.3 * ((high - low) / 0.17).round();
        let (a, b) = (middle - 0.5 * width, middle + 0.5 * width);
        self.face([vec3(a, low, z - run), vec3(b, low, z - run), vec3(b, high, z), vec3(a, high, z)], Vec3::Y, 0.9, paint);
    }

    /// The parapet beside stairs, from its upper to its lower end. It is the body
    /// of a serpent, which may raise its head at the bottom.
    pub(crate) fn serpent(&mut self, [top, end]: [Vec3; 2], low: f32, radius: f32, head: bool, masonry: &Masonry) {
        let ahead = (end - top).with_y(0.0).normalize_or(Vec3::NEG_Z);
        // As far as its raised neck.
        let foot = end + ahead * 3.0 * radius;
        self.firm_slab(top + Vec3::Y * radius, end + Vec3::Y * radius, 1.5 * radius, (end.y - low).max(0.3) + radius, true);
        self.firm_slab(end + Vec3::Y * radius, foot + Vec3::Y * radius, 1.5 * radius, (end.y - low).max(0.3) + radius, true);
        if !self.sees(0.5) {
            return;
        }
        let Masonry { body, trim, .. } = *masonry;
        let sides = self.sides(10);
        // A wall below it.
        let (a, b) = (vec2(top.x, top.z), vec2(end.x, end.z));
        for (from, to, high) in [(a, b, [top.y, end.y]), (b, a, [end.y, top.y])] {
            let push = crate::mesh::out_of(from, to) * 0.7 * radius;
            let at = |it: Vec2, y: f32| vec3(it.x + push.x, y, it.y + push.y);
            let places = [at(from, low), at(to, low), at(to, high[1]), at(from, high[0])];
            self.face_shaded(places, vec3(push.x, 0.0, push.y), [0.6, 0.6, 0.95, 0.95], body);
        }
        let mut line = vec![top, top.lerp(end, 0.33), top.lerp(end, 0.66), end];
        let mut thick = vec![radius; 4];
        if head {
            let up = |out: f32, y: f32| end + ahead * out * radius + Vec3::Y * y * radius;
            line.extend([up(2.2, 0.0), up(3.6, 1.2), up(3.7, 3.2), up(2.9, 4.6)]);
            thick.extend([1.05 * radius, radius, 0.92 * radius, 0.95 * radius]);
        } else {
            let up = |out: f32, y: f32| end + ahead * out * radius + Vec3::Y * y * radius;
            line.extend([up(1.6, -0.2), up(2.7, 0.6), up(2.6, 1.9), up(1.4, 2.0)]);
            thick.extend([0.95 * radius, 0.8 * radius, 0.6 * radius, 0.3 * radius]);
        }
        self.tube(&line, &thick, sides, trim);
        if head {
            // Its head looks ahead, with a crown and open jaws.
            let neck = line[line.len() - 1];
            let at = |out: f32, y: f32| neck + ahead * out * radius + Vec3::Y * y * radius;
            self.tube(&[at(-0.4, 0.2), at(0.6, 0.7), at(1.9, 0.75), at(2.8, 0.35)], &[1.0 * radius, 1.12 * radius, 0.75 * radius, 0.3 * radius], sides, trim);
            if self.sees(0.3) {
                self.tube(&[at(0.2, -0.1), at(1.3, -0.5), at(2.3, -0.25)], &[0.55 * radius, 0.45 * radius, 0.1 * radius], sides, trim);
                for (out, size) in [(-0.5, 2.4), (0.3, 2.0), (1.1, 1.4)] {
                    self.leaf(at(out, 1.3), vec2(-ahead.x, -ahead.z), size * radius, trim);
                }
            }
            if self.near() {
                // Scales along its back.
                for scale in 0..14 {
                    let place = top.lerp(end, scale as f32 / 14.0) + Vec3::Y * 0.9 * radius;
                    self.little().leaf(place, vec2(ahead.x, ahead.z), 0.9 * radius, trim);
                }
            }
        }
    }

    /// A pavilion of stone at a corner of the court, with a finial of four vanes.
    fn corner_pavilion(&mut self, stones: &Stones) {
        let masonry = &stones.masonry;
        let Masonry { body, trim, foot } = *masonry;
        let floor = COURT + 0.85;
        let half = 3.0;
        self.block(vec3(-half - 0.6, GARDEN - 0.5, -half - 0.6), vec3(half + 0.6, GARDEN + 0.5, half + 0.6), foot);
        self.block(vec3(-half, GARDEN + 0.4, -half), vec3(half, floor - 0.3, half), body);
        self.block_shaded(vec3(-half - 0.3, floor - 0.32, -half - 0.3), vec3(half + 0.3, floor, half + 0.3), stones.floor, [0.7, 0.95], true);
        // Steps around the corner that looks to the middle.
        for step in 1..5 {
            let reach = 0.32 * step as f32;
            let top = floor - 0.17 * step as f32;
            let (low, high) = (vec3(-half - 0.3 - reach, COURT - 0.3, half - 2.6 - reach), vec3(-half + 2.6 + reach, top, half + 0.3 + reach));
            self.solid(low, high, true);
            if self.sees(0.25) {
                self.block(low, high, stones.floor);
            }
        }
        let tall = 3.1;
        let eaves = floor + tall;
        for (x, z) in [(-1.0, -1.0), (0.0, -1.0), (1.0, -1.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (-1.0, 1.0), (-1.0, 0.0)] {
            let place = vec3(x, 0.0, z) * (half - 0.55) + Vec3::Y * floor;
            self.pillar(place, Vec2::splat(0.2), tall, masonry, 0.0);
        }
        let over = half + 0.75;
        self.block_shaded(vec3(-half + 0.1, eaves - 0.3, -half + 0.1), vec3(half - 0.1, eaves, half - 0.1), trim, [0.55, 0.8], true);
        let tiles = Paint::new(look::TILES, [92, 90, 86]).aged(0.8);
        let neck = 0.75;
        let rise = 1.55;
        self.skirt(Vec2::splat(over), Vec2::splat(neck), eaves + 0.12, rise, 0.16, tiles, trim);
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let out = vec2(x, z).normalize();
            if self.sees(0.35) {
                self.ridge(vec3(neck * x, eaves + rise + 0.1, neck * z), vec3(over * x, eaves + 0.16, over * z), 0.26, trim);
                self.horn(vec3(over * x, eaves + 0.2, over * z), out, 0.75, stones.pale);
            }
        }
        let top = eaves + rise;
        let step = |height: f32, grow: f32| Step { height, grow, paint: trim };
        let crown = [step(0.0, 0.1), step(0.25, 0.1), step(0.25, -0.12), step(0.7, -0.28), step(0.7, -0.14), step(0.86, -0.14), step(0.86, 0.12), step(1.05, 0.12), step(1.05, -0.3), step(1.25, -0.36)];
        self.stack(Vec3::Y * top, &Outline::rectangle(Vec2::splat(neck)), &crown, [0.8, 1.0]);
        for side in 0..4 {
            let mut kit = self.at(Vec3::Y * (top + 1.2), side as f32 * FRAC_PI_2);
            kit.block(vec3(-0.07, 0.0, -0.42), vec3(0.07, 1.5, -0.12), trim);
        }
        self.block(vec3(-0.12, top + 1.2, -0.12), vec3(0.12, top + 2.95, 0.12), trim);
    }

    /// A stone lantern on a post. It shines at dusk.
    pub fn stone_lantern(&mut self, trim: Paint) {
        self.lamp(Vec3::Y * 1.44, Lamp::WARM * 2.2, 6.5);
        self.firm_post(Vec3::ZERO, [0.4, 1.9]);
        if !self.sees(0.8) {
            return;
        }
        self.post(Vec3::Y * -0.2, vec3(0.44, 0.45, 0.44), trim);
        self.post(Vec3::Y * 0.2, vec3(0.22, 1.05, 0.22), trim);
        self.post(Vec3::Y * 1.22, vec3(0.50, 0.09, 0.50), trim);
        self.post(Vec3::Y * 1.31, vec3(0.24, 0.26, 0.24), Paint::new(look::LAMP, [255, 196, 120]));
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            self.little().post(vec3(0.145 * x, 1.31, 0.145 * z), vec3(0.09, 0.26, 0.09), trim);
        }
        self.lathe(Vec3::Y * 1.58, &[(0.38, 0.0), (0.35, 0.08), (0.17, 0.22), (0.10, 0.27), (0.13, 0.35), (0.0, 0.52)], self.sides(8), trim);
    }

    fn lantern(&mut self, stones: &Stones) {
        self.stone_lantern(stones.masonry.trim);
    }

    /// A white figure on a pedestal of dark stone.
    fn figure(&mut self, stones: &Stones, tall: f32) {
        let masonry = Masonry { trim: stones.statues, ..stones.masonry };
        self.guardian(tall, &masonry);
    }

    /// The flag of the country on a pole.
    pub fn national_flag(&mut self, foot: Vec3, tall: f32) {
        self.firm_post(foot, [0.014 * tall.max(5.0), tall.min(6.0)]);
        if !self.sees(0.12 * tall) {
            return;
        }
        let steel = Paint::new(look::PAINT, [196, 198, 200]).with([120, 0, 0]);
        self.tube(&[foot - Vec3::Y * 0.3, foot + Vec3::Y * tall], &[0.012 * tall.max(5.0) * 0.6, 0.02], self.sides(8), steel);
        let bands = [[186, 24, 30], [236, 234, 228]].map(|it| Paint::new(look::CLOTH, it));
        self.flies(foot + Vec3::Y * (tall - 0.1), [0.24 * tall, 0.16 * tall], &bands);
    }

    /// A large pot of stone.
    fn pot(&mut self, foot: Vec3, size: f32, paint: Paint) {
        self.firm_post(foot, [0.9 * size, 0.94 * size]);
        if !self.sees(0.7 * size) {
            return;
        }
        let shape = [(0.24, 0.0), (0.30, 0.06), (0.22, 0.14), (0.42, 0.36), (0.50, 0.62), (0.46, 0.80), (0.54, 0.86), (0.54, 0.94), (0.44, 0.94), (0.42, 0.84), (0.0, 0.84)];
        self.lathe(foot, &shape.map(|(r, y)| (r * size, y * size)), self.sides(12), paint);
    }

    /// Two shrines and a throne in a small court with a gate, in a corner of the garden.
    fn little_temple(&mut self, stones: &Stones, dice: &mut Dice) {
        let masonry = &stones.masonry;
        let half = 4.6;
        // Its floor lies above the kerbs of the path that runs below one of its corners.
        self.block(vec3(-half, -0.3, -half), vec3(half, 0.14, half), stones.floor);
        let mut kit = self.at(vec3(0.0, 0.14, 0.0), 0.0);
        for (from, to) in [
            (vec2(-half, -half), vec2(-1.9, -half)),
            (vec2(1.9, -half), vec2(half, -half)),
            (vec2(half, -half), vec2(half, half)),
            (vec2(half, half), vec2(-half, half)),
            (vec2(-half, half), vec2(-half, -half)),
        ] {
            kit.compound_wall(from, to, 1.35, masonry, true);
        }
        kit.at(vec3(0.0, 0.0, -half), 0.0).split_gate(1.4, 3.4, masonry);
        kit.at(vec3(0.0, 0.0, 3.0), 0.0).throne(4.0, masonry);
        for side in [-1.0, 1.0] {
            kit.at(vec3(side * 2.7, 0.0, 3.0), 0.0).shrine(dice, masonry, 1.1, true);
        }
        kit.parasol(vec3(-1.6, 0.0, 1.2), dice);
        kit.parasol(vec3(1.6, 0.0, 1.2), dice);
    }

    /// A path of stone slabs around the middle, whose corners are round: a
    /// quarter of it. `half` is how far its middle line is away.
    fn path(&mut self, half: f32, round: f32, wide: f32, y: f32, paint: Paint) {
        let straight = half - round;
        self.level([-straight, -half - 0.5 * wide, straight, -half + 0.5 * wide], y, 0.95, paint);
        let steps = if self.near() { 12 } else { 6 };
        let middle = vec3(straight, y, -straight);
        let at = |step: usize, out: f32| middle + towards(-FRAC_PI_2 + step as f32 / steps as f32 * FRAC_PI_2) * (round + out * wide);
        for step in 0..steps {
            let places = [at(step, -0.5), at(step + 1, -0.5), at(step + 1, 0.5), at(step, 0.5)];
            self.face(places, Vec3::Y, 0.95, paint);
        }
        if self.near() {
            // Kerbs of light stone.
            let light = Paint::new(look::CONCRETE, [176, 172, 162]).aged(0.4);
            let mut kit = self.little();
            for side in [-0.5, 0.5] {
                let z = -half + side * wide;
                kit.block(vec3(-straight, y - 0.1, z - 0.07), vec3(straight, y + 0.09, z + 0.07), light);
                for step in 0..steps {
                    kit.beam(at(step, side) + Vec3::Y * 0.0, at(step + 1, side) + Vec3::Y * 0.0, 0.14, 0.18, light);
                }
            }
        }
    }

    /// A round mosaic of light and dark stones, like a lotus seen from above.
    pub fn mosaic(&mut self, radius: f32) {
        let light = Paint::new(look::STONE, [186, 180, 166]).aged(0.35);
        let dark = Paint::new(look::STONE, [84, 81, 77]).aged(0.5);
        let mid = Paint::new(look::STONE, [128, 123, 114]).aged(0.45);
        // An even number: the rings with half as many stones have their corners on those of the others.
        let sides = self.round(32) / 2 * 2;
        if !self.sees(0.5) {
            let ring: Vec<Vec3> = (0..sides).map(|it| towards(it as f32 / sides as f32 * TAU) * radius).collect();
            self.fan(&ring, Vec3::Y, 0.95, mid);
            return;
        }
        // From the middle out: how far each ring reaches, and its two colours.
        let rings: [(f32, Paint, Paint); 9] = [
            (0.13, light, light),
            (0.18, dark, dark),
            (0.40, light, dark),
            (0.44, light, light),
            (0.62, dark, mid),
            (0.67, light, light),
            (0.86, mid, dark),
            (0.93, dark, light),
            (1.0, light, light),
        ];
        // Rings with fewer stones do not quite touch their neighbours.
        let below: Vec<Vec3> = (0..sides).map(|it| towards(it as f32 / sides as f32 * TAU) * radius - Vec3::Y * 0.008).collect();
        self.fan(&below, Vec3::Y, 0.95, mid);
        let mut inner = 0.0;
        for (outer, one, other) in rings {
            let sides = if outer < 0.5 { sides / 2 } else { sides };
            for side in 0..sides {
                let ends = [side, side + 1].map(|it| towards(it as f32 / sides as f32 * TAU));
                let paint = if side % 2 == 0 { one } else { other };
                let (a, b) = (inner * radius, outer * radius);
                if outer - inner > 0.15 && one != other {
                    // Petals: they end in a point, on the straight edge where the next ring begins.
                    let tip = 0.5 * (ends[0] + ends[1]) * b;
                    let shoulder = 0.62 * (b - a) + a;
                    self.face([ends[0] * a, ends[1] * a, ends[1] * shoulder, ends[0] * shoulder], Vec3::Y, 0.95, paint);
                    self.tri([ends[0] * shoulder, ends[1] * shoulder, tip], Vec3::Y, 0.95, paint);
                    let ground = if side % 2 == 0 { mid } else { one };
                    self.tri([ends[0] * shoulder, tip, ends[0] * b], Vec3::Y, 0.95, ground);
                    self.tri([ends[1] * shoulder, ends[1] * b, tip], Vec3::Y, 0.95, ground);
                } else if a <= 0.0 {
                    self.tri([Vec3::ZERO, ends[0] * b, ends[1] * b], Vec3::Y, 0.95, paint);
                } else {
                    self.face([ends[0] * a, ends[1] * a, ends[1] * b, ends[0] * b], Vec3::Y, 0.95, paint);
                }
            }
            inner = outer;
        }
    }
}

/// Whether a place in the garden is grass, so many metres away from anything else.
fn on_the_lawn(place: Vec2, room: f32) -> bool {
    let q = place.abs();
    let (far, near) = (q.max_element(), q.min_element());
    // Inside the wall and its steps, but not on the court or what stands there.
    let wall = 0.4 + room;
    let inside = (near < 43.0 - wall && far < WALL - wall) || far < 57.0 - wall;
    if !inside || far < INNER + 2.6 + room {
        return false;
    }
    // Paths with round corners.
    for (half, round) in [(45.4, 15.0), (51.6, 20.0)] {
        let straight = half - round;
        let corner = q - straight;
        let away = if corner.min_element() > 0.0 { corner.length() - round } else { far - half };
        if away.abs() < 1.5 + 0.07 + room {
            return false;
        }
    }
    // The way in, and the mosaics.
    if near < 3.4 + room || (near < 7.4 && far > WALL - 2.0) {
        return false;
    }
    if vec2(near, far - 48.5).length() < 6.8 + room {
        return false;
    }
    // The pavilions at the corners of the court, and the little temple.
    !((q - INNER).abs().max_element() < 3.7 + room || (place - 50.0).abs().max_element() < 4.7 + room)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grass_grows_only_beside_the_paths() {
        assert!(on_the_lawn(vec2(20.0, -59.0), 0.3) && on_the_lawn(vec2(-59.0, 20.0), 0.3));
        // The paths, a mosaic, the court, the steps of the wall and outside of it.
        for place in [(20.0, -45.4), (51.6, 20.0), (0.0, -48.5), (20.0, 10.0), (60.0, 60.0), (50.0, -60.0), (0.0, 70.0)] {
            assert!(!on_the_lawn(place.into(), 0.3), "{place:?}");
        }
    }
}
