//! Yards between the street and a building, where whoever comes by car or by scooter leaves it.
//! Some owners gave up the front of their land for one, and others built right up to the pavement.

use std::f32::consts::PI;

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use crate::dice::Dice;
use crate::facade::{bright, painted, panels};
use crate::layout::Lot;
use crate::lettering::{Hand, width};
use crate::mesh::{Detail, Kit, Paint, look};
use crate::props::Prop;
use crate::style::Style;

/// How wide the way along the building is, and how high it lies above the yard. The floors of the
/// shops are as high.
const WALK: f32 = 1.3;
pub(crate) const KERB: f32 = 0.08;
/// How wide and how long the bays of cars and scooters are.
pub(crate) const CAR: [f32; 2] = [2.5, 4.9];
const SCOOTER: [f32; 2] = [0.82, 2.05];
/// A yard ends a little behind the edge of the pavement. From there a lip goes on this much further and deeper below it, so
/// that no gap is left, and neither cuts through the other where a street bends or sags.
pub(crate) const LIP: f32 = 0.16;
const REACHES: f32 = 0.55;
const DIPS: f32 = 0.10;

#[derive(Clone, Copy)]
pub(crate) struct Forecourt {
    dice: Dice,
    half: f32,
    /// How much higher than the building the street lies before the middle of the yard, and how much higher
    /// for every metre to the right of it.
    drop: f32,
    tilt: f32,
    /// How low the land falls beside the yard.
    below: f32,
    /// Where the way along the building begins.
    end: f32,
    /// From where to where cars stand side by side, and scooters.
    cars: Option<[f32; 2]>,
    scooters: Option<[f32; 2]>,
    paving: Paint,
    lines: Paint,
}

impl Forecourt {
    /// The yard before a building that needs `house` metres of the lot's depth. So large a `share` of
    /// the owners wants one, but not where the land is steep or the lot too short.
    pub fn choose(dice: &Dice, lot: &Lot, share: f32, house: f32) -> Option<Self> {
        let mut plan = dice.fork(0xf0);
        let (wanted, drives) = (plan.chance(share), plan.chance(0.7));
        let drop = lot.rise(0.0);
        if !wanted || lot.inner || lot.in_park || !(-0.6..0.3).contains(&drop) || lot.level - lot.low > 0.9 {
            return None;
        }
        let spare = lot.depth - house - WALK;
        let half = 0.5 * lot.width;
        let [wide, long] = CAR;
        let end = if drives && spare > long + 0.6 && lot.width > 8.0 {
            (long + plan.range(0.6, 1.3)).min(spare)
        } else if spare > 2.5 {
            plan.range(2.4, 3.0).min(spare)
        } else {
            return None;
        };
        let edge = half - 0.4;
        let (cars, scooters) = if end > long {
            // Most customers come on a scooter, but a car takes the room of three.
            let own = (plan.range(0.22, 0.42) * lot.width).clamp(2.6, 7.0);
            let side = plan.sign();
            let mixed = plan.chance(0.75) && lot.width - own > 2.0 * wide + 0.8;
            let [from, to] = if !mixed {
                [-edge, edge]
            } else if side > 0.0 {
                [-edge, edge - own]
            } else {
                [-edge + own, edge]
            };
            // Whole bays only, away from the scooters if there is anything left.
            let bays = ((to - from) / wide).floor().max(1.0);
            let from = if side > 0.0 { from } else { to - bays * wide };
            let rest = if side > 0.0 { [edge - own + 0.3, edge] } else { [-edge, -edge + own - 0.3] };
            (Some([from, from + bays * wide]), mixed.then_some(rest))
        } else {
            (None, Some([-edge, edge]))
        };
        // As dark as the pavements and the paths, so that no yard shines out of a street.
        let blocks = [([122, 120, 115], 3.0), ([106, 105, 103], 1.4), ([134, 92, 75], 1.2), ([134, 127, 113], 0.7)];
        let kind = plan.weigh(&[(4, 7.0), (3, 1.2), (0, 1.4)]);
        let paving = Paint::new(look::CONCRETE, plan.weigh(&blocks)).aged(0.4).with([kind, 0, 0]);
        let colour = if plan.chance(0.62) { [224, 172, 38] } else { [222, 220, 210] };
        // On blocks the joints show through the paint.
        let lines = Paint::new(look::PAINT, colour).aged(plan.range(0.2, 0.9)).with([15, if kind == 4 { 3 } else { 0 }, 0]);
        Some(Self { dice: dice.fork(0xf1), half, drop, tilt: lot.tilt, below: lot.low - lot.level - 0.7, end, cars, scooters, paving, lines })
    }

    /// Where the building begins.
    pub fn front(&self) -> f32 {
        self.end + WALK
    }

    /// Whether there is room for cars, and not only for scooters.
    pub fn takes_cars(&self) -> bool {
        self.cars.is_some()
    }

    /// A place on the ground.
    pub fn on(&self, x: f32, z: f32) -> Vec3 {
        let share = 1.0 - ((z + LIP) / (self.end + LIP)).clamp(0.0, 1.0);
        vec3(x, (self.drop + self.tilt * x) * share, z)
    }

    fn line(&self, kit: &mut Kit<'_>, from: Vec2, to: Vec2, wide: f32) {
        // They are thin, but one sees from far away that there is something.
        if kit.detail > Detail::Middle {
            return;
        }
        let aside = (to - from).normalize_or(Vec2::X).perp() * 0.5 * wide;
        let places = [from - aside, to - aside, to + aside, from + aside];
        kit.little().face(places.map(|it| self.on(it.x, it.y) + Vec3::Y * 0.012), Vec3::Y, 0.95, self.lines);
    }

    /// Builds the yard with everything on it but the signs of whoever has the building.
    pub fn build(&self, kit: &mut Kit<'_>, lot: &Lot) {
        let (half, end) = (self.half, self.end);
        kit.way_in(-half + 0.4, half - 0.4);
        // Between a street that rises and a level building it is not quite even.
        let bends = self.tilt.abs() * half > 0.02 && kit.detail < Detail::Far;
        let (across, along) = if bends { (4, 4) } else { (1, 1) };
        let place = |x: usize, z: usize| {
            self.on(half * (2.0 * x as f32 / across as f32 - 1.0), (end + LIP) * z as f32 / along as f32 - LIP)
        };
        kit.lip([-half, half].map(|x| self.on(x, -LIP)), self.paving);
        for z in 0..along {
            for x in 0..across {
                kit.face([place(x, z), place(x + 1, z), place(x + 1, z + 1), place(x, z + 1)], Vec3::Y, 0.95, self.paving);
            }
        }
        let floor = Paint::new(look::FLOOR, self.dice.fork(1).pick(&[[150, 144, 133], [160, 158, 152], [146, 102, 84], [108, 108, 106]])).aged(0.4);
        kit.block(vec3(-half, self.below, end), vec3(half, KERB, end + WALK), floor);
        // It goes on up to the floors, inside of the walls between the shops.
        kit.level([0.05 - half, end + WALK, half - 0.05, end + WALK + 0.6], KERB, 0.8, floor);
        if kit.sees(1.0) {
            // Where the land falls away on both sides.
            let wall = Paint::new(look::PLASTER, [150, 146, 138]).aged(0.7);
            for side in [-1.0, 1.0] {
                let x = side * half;
                let places = [vec3(x, self.below, -LIP), vec3(x, self.below, end), self.on(x, end), self.on(x, -LIP)];
                kit.face(places, Vec3::X * side, 0.8, wall);
            }
        }
        self.car_bays(kit);
        self.scooter_bays(kit);
        self.edges(kit, lot);
    }

    fn car_bays(&self, kit: &mut Kit<'_>) {
        let Some([from, to]) = self.cars else { return };
        let ([wide, long], end) = (CAR, self.end - 0.12);
        let mut dice = self.dice.fork(2);
        let bays = ((to - from) / wide).round() as usize;
        // Somebody who lives above the shops hardly ever drives.
        let covered = (bays > 2 && dice.chance(0.24)).then(|| dice.below(bays));
        let backwards = dice.chance(0.3);
        for bay in 0..=bays {
            let x = from + wide * bay as f32;
            self.line(kit, vec2(x, end - long), vec2(x, end), 0.1);
            if bay == bays {
                break;
            }
            let middle = x + 0.5 * wide;
            if kit.sees(0.15) {
                let stop = Paint::new(look::CONCRETE, [150, 146, 136]).aged(0.5);
                let z = end - 0.55;
                kit.little().block(vec3(middle - 0.8, -0.05, z - 0.15), self.on(middle + 0.8, z).with_y(self.on(middle, z).y + 0.11), stop);
            }
            let place = self.on(middle + dice.range(-0.12, 0.12), end - 0.5 * long + dice.range(-0.15, 0.1));
            if covered == Some(bay) {
                kit.covered_car(place, dice.range(-0.04, 0.04), &mut dice.fork(9));
            } else {
                // Now and then one stands the other way round.
                let ahead = if backwards ^ dice.chance(0.15) { Vec2::NEG_Y } else { Vec2::Y };
                kit.car_bay(place, ahead);
            }
        }
        self.line(kit, vec2(from - 0.05, end), vec2(to + 0.05, end), 0.1);
    }

    fn scooter_bays(&self, kit: &mut Kit<'_>) {
        let Some([from, to]) = self.scooters else { return };
        let ([wide, long], end) = (SCOOTER, self.end - 0.1);
        let mut dice = self.dice.fork(3);
        let bays = ((to - from) / wide).floor() as usize;
        let painted = dice.chance(0.6);
        for bay in 0..=bays {
            let x = from + wide * bay as f32;
            if painted {
                self.line(kit, vec2(x, end - long), vec2(x, end), 0.06);
            }
            if bay < bays {
                kit.bay(self.on(x + 0.5 * wide, end - 0.5 * long));
            }
        }
        let long_way = to - from;
        if self.cars.is_some() && (2.4..7.5).contains(&long_way) && dice.chance(0.45) {
            // A roof of iron over them, on four posts of steel.
            let iron = Style::iron(&mut dice);
            let steel = painted_steel(&mut dice);
            let (front, back) = (end - long - 0.5, end + 0.1);
            let high = 2.35;
            kit.sheet(
                [vec3(from - 0.15, high + 0.26, front), vec3(to + 0.1, high + 0.26, front)],
                [vec3(from - 0.15, high, back), vec3(to + 0.1, high, back)],
                iron,
                iron.shaded(0.65),
            );
            for x in [from, to - 0.05] {
                for (z, y) in [(front + 0.15, high + 0.22), (back - 0.15, high)] {
                    kit.firm_post(self.on(x, z), [0.08, y]);
                    if kit.sees(0.2) {
                        kit.little().beam(self.on(x, z), vec3(x, y, z), 0.07, 0.07, steel);
                    }
                }
                if kit.sees(0.2) {
                    kit.little().beam(vec3(x, high + 0.18, front), vec3(x, high - 0.06, back), 0.06, 0.09, steel);
                }
            }
        }
    }

    /// What stands along its edges: low walls, trees, a lamp, and somewhere to sit for whoever
    /// waves the cars in and out.
    fn edges(&self, kit: &mut Kit<'_>, lot: &Lot) {
        let mut dice = self.dice.fork(4);
        let (half, end) = (self.half, self.end);
        let wall = Paint::new(look::PLASTER, dice.pick(&[[186, 181, 170], [160, 156, 148], [192, 183, 160]])).aged(0.55);
        for side in [-1.0, 1.0] {
            // It stands a hair inside of what holds the land up there.
            let (x, high, some) = (side * (half - 0.076), dice.pick(&[0.35, 0.5, 0.9]), dice.chance(0.5));
            if some {
                let (low, high) = (vec3(x - 0.07, self.below, 0.25), vec3(x + 0.07, high, end));
                kit.solid(low, high, true);
                if kit.sees(0.5) {
                    kit.block(low, high, wall);
                }
            }
        }
        if self.cars.is_some() && dice.chance(0.34) {
            let side = dice.sign();
            kit.yard_lamp(self.on(side * (half - 0.45), end - 0.35), -side, dice.pick(&[Lamp::WHITE, Lamp::WHITE, Lamp::WARM]));
        }
        if dice.chance(0.42) {
            let side = dice.sign();
            let place = self.on(side * (half - 0.72), 0.75);
            let (asset, scale) = dice.weigh(&[(("frangipani", 0.62), 2.0), (("slim_tree", 0.42), 1.6), (("round_tree", 0.24), 1.0), (("coconut_palm", 0.5), 0.6)]);
            kit.planter(place, 0.55, asset, scale * dice.range(0.85, 1.15), &mut dice);
        } else if dice.chance(0.3) && lot.manner.mess > 0.3 {
            // The shade of a parasol, and a chair.
            let side = dice.sign();
            let place = self.on(side * (half - 0.9), 0.6);
            kit.parasol(place, &mut dice.fork(1));
            kit.prop(Prop::PlasticChair, place + vec3(-side * 0.55, 0.0, 0.15), dice.range(-0.5, 0.5));
        }
    }
}

fn painted_steel(dice: &mut Dice) -> Paint {
    painted(dice.pick(&[[70, 74, 80], [128, 132, 136], [46, 84, 128], [40, 92, 70], [190, 60, 40]]), 80)
}

impl Kit<'_> {
    /// A car that has stood there for months, below a cover of grey cloth.
    pub(crate) fn covered_car(&mut self, middle: Vec3, turn: f32, dice: &mut Dice) {
        if !self.sees(1.5) {
            return;
        }
        let cloth = Paint::new(look::CLOTH, dice.pick(&[[150, 154, 160], [122, 130, 142], [92, 108, 136], [168, 164, 152], [186, 186, 182]])).aged(0.4);
        let long = dice.range(4.1, 4.5);
        let half = 0.88;
        // How high it is from its bonnet over its roof down to its boot.
        const LINE: [(f32, f32); 8] = [(0.0, 0.52), (0.05, 0.78), (0.24, 0.96), (0.40, 1.46), (0.55, 1.53), (0.76, 1.46), (0.92, 1.02), (1.0, 0.66)];
        let high = |t: f32| {
            let next = LINE.iter().position(|it| it.0 >= t).unwrap_or(LINE.len() - 1).max(1);
            let ((a, low), (b, high)) = (LINE[next - 1], LINE[next]);
            let share = ((t - a) / (b - a)).clamp(0.0, 1.0);
            low + (high - low) * share * share * (3.0 - 2.0 * share)
        };
        // The cloth hangs in folds from the edges of the roof, and is pulled in above the ground.
        let folds = if self.near() { 0.045 } else { 0.0 };
        let shift = dice.range(0.0, 6.0);
        let at = |u: f32, v: f32| {
            let angle = std::f32::consts::PI * u;
            let (side, up) = (-angle.cos(), angle.sin().max(0.0));
            // Its ends are rounder than its middle.
            let round = 1.0 - 0.16 * (2.0 * v - 1.0).powi(4);
            let hangs = (1.0 - up).clamp(0.0, 1.0);
            let wave = (v * 47.0 + shift).sin() * 0.6 + (v * 83.0 + 2.0 * shift).sin() * 0.4 + 0.5 * (v * 21.0 - 3.0 * hangs + shift).sin();
            let sags = folds * 0.5 * ((v * 29.0 + u * 9.0 + shift).sin() * (u * 17.0 + shift).sin()) * up;
            let y = high(v) * up.powf(0.55) - sags;
            let wide = half * round * (1.0 - 0.07 * hangs * hangs) + folds * hangs * wave;
            vec3(side.signum() * side.abs().powf(0.42) * wide, y + 0.03, (v - 0.5) * long)
        };
        let parts = match self.detail {
            Detail::Near => [20, 64],
            Detail::Middle => [8, 12],
            _ => [5, 6],
        };
        let mut kit = self.at(middle, turn);
        kit.surface(parts, vec2(3.4, long), &at, &|it| it - vec3(0.0, 0.4, it.z * 0.9), 0.85, cloth);
        for (v, way) in [(0.0, Vec3::NEG_Z), (1.0, Vec3::Z)] {
            let rim: Vec<Vec3> = (0..=parts[0]).map(|it| at(it as f32 / parts[0] as f32, v)).collect();
            kit.fan(&rim, way, 0.7, cloth);
        }
    }

    /// A lamp on a pole with a foot of concrete, which hangs over a yard. `side` is 1 if it reaches
    /// to the right.
    pub(crate) fn yard_lamp(&mut self, foot: Vec3, side: f32, colour: Vec3) {
        let tall = 5.4;
        let head = foot + vec3(side * 0.9, tall, -0.5);
        self.glows(Lamp { cone: Some(Lamp::DOWN), ends: 0.9, ..Lamp::new(head - Vec3::Y * 0.12, colour * 8.0, 15.0) });
        self.firm_post(foot, [0.42, 0.55]);
        self.firm_post(foot, [0.12, tall]);
        if !self.sees(0.25) {
            return;
        }
        let steel = painted([168, 170, 170], 90);
        self.post(foot - Vec3::Y * 0.3, vec3(0.42, 0.85, 0.42), Paint::new(look::CONCRETE, [146, 143, 135]).aged(0.5));
        let mut kit = self.little();
        let sides = kit.sides(10);
        let bend = foot + vec3(0.0, tall - 0.35, 0.0);
        kit.tube(&[foot + Vec3::Y * 0.5, bend, head + vec3(-side * 0.25, 0.02, 0.14)], &[0.055, 0.045, 0.03], sides, steel);
        kit.block_shaded(head + vec3(-0.24, -0.02, -0.12), head + vec3(0.24, 0.06, 0.12), steel, [0.9, 1.0], false);
        let glass = Paint::new(look::LAMP, if colour == Lamp::WARM { [255, 206, 140] } else { [238, 246, 255] });
        kit.ceiling([head.x - 0.2, head.z - 0.09, head.x + 0.2, head.z + 0.09], head.y - 0.022, 1.0, glass);
    }

    /// A tree or a shrub in a ring of concrete.
    pub(crate) fn planter(&mut self, middle: Vec3, half: f32, asset: &'static str, scale: f32, dice: &mut Dice) {
        let rim = 0.11;
        let (inner, high) = (half - rim, middle.y + 0.42);
        self.plant(asset, middle + Vec3::Y * 0.30, scale, dice.seed());
        for _ in 0..3 {
            let place = vec3(middle.x + dice.range(-0.8, 0.8) * inner, high - 0.08, middle.z + dice.range(-0.8, 0.8) * inner);
            self.plant(dice.pick(&["calathea", "fern", "shrub"]), place, dice.range(0.32, 0.5), dice.seed());
        }
        let wall = Paint::new(look::CONCRETE, dice.pick(&[[150, 147, 139], [178, 175, 168], [112, 110, 106]])).aged(0.5);
        self.firm_post(middle, [2.0 * half, 0.42]);
        if !self.sees(0.35) {
            return;
        }
        let low = middle.y - 0.2;
        for (x0, z0, x1, z1) in [(-half, -half, half, -inner), (-half, inner, half, half), (-half, -inner, -inner, inner), (inner, -inner, half, inner)] {
            self.block(vec3(middle.x + x0, low, middle.z + z0), vec3(middle.x + x1, high, middle.z + z1), wall);
        }
        self.level([middle.x - inner, middle.z - inner, middle.x + inner, middle.z + inner], high - 0.08, 0.7, Paint::new(look::EARTH, [96, 76, 58]));
    }

    /// The front edge of a yard or a ramp between its two ends there. It goes down below the pavement.
    pub(crate) fn lip(&mut self, [left, right]: [Vec3; 2], paint: Paint) {
        let [a, b] = [left, right].map(|it| it - vec3(0.0, DIPS, REACHES - LIP));
        self.face([a, b, right, left], Vec3::Y, 0.95, paint);
    }

    /// The sign of a firm at the street: a box as tall as a house on a foot of dark stone. It has the colour of the firm, and
    /// on both sides its emblem and its name, word below word. `turn` is where it looks.
    pub(crate) fn sign_tower(&mut self, foot: Vec3, turn: f32, [wide, tall]: [f32; 2], name: &str, colour: [u8; 3]) {
        if !self.sees(1.5) {
            return;
        }
        // Short words share a line, and an "&" stays with the word before it.
        let mut lines: Vec<String> = Vec::new();
        for word in name.split(' ') {
            match lines.last_mut() {
                Some(line) if word.len() < 3 || line.len() + word.len() < 8 => *line = format!("{line} {word}"),
                _ => lines.push(word.to_owned()),
            }
        }
        let longest = lines.iter().map(|it| width(Hand::Heavy, it)).fold(0.1, f32::max);
        let (base, low) = (0.95, 1.25);
        let (size, radius) = ((0.84 * wide / longest).min(0.55), 0.29 * wide);
        // How high all of it is, from the emblem's top on, and how much smaller it has to be to fit in.
        let high = 2.0 * radius + 0.24 + 1.12 * size * lines.len() as f32;
        let share = ((tall - low - 0.55) / high).min(1.0);
        let [size, radius, high] = [size, radius, high].map(|it| it * share);

        let mut kit = self.at(foot, turn);
        let half = 0.5 * wide;
        kit.block(vec3(-half - 0.12, -0.4, -0.29), vec3(half + 0.12, base, 0.29), panels([74, 74, 78], [0.2, 0.2], 0.5));
        let (body, steel) = (painted(colour, 110), painted([150, 152, 154], 110));
        let ink = painted(if bright(colour) { [38, 38, 42] } else { [232, 230, 224] }, 110);
        for x in [-0.62 * half, 0.62 * half] {
            kit.block_shaded(vec3(x - 0.07, base, -0.08), vec3(x + 0.07, low, 0.08), steel, [0.7, 0.8], false);
        }
        // Below its name a tall one is pale, with a stripe between.
        let edge = tall - 0.30 - high - 0.25;
        let edge = if edge - low > 0.45 { edge } else { low };
        if edge > low {
            kit.block_shaded(vec3(-half, low, -0.13), vec3(half, edge, 0.13), painted([200, 198, 192], 110), [0.8, 0.95], true);
            kit.little().block_shaded(vec3(-half - 0.004, edge - 0.17, -0.134), vec3(half + 0.004, edge - 0.10, 0.134), body, [0.9; 2], true);
        }
        kit.block_shaded(vec3(-half, edge, -0.13), vec3(half, tall, 0.13), body, [0.9, 1.0], true);
        if !kit.sees(0.3) {
            return;
        }
        for x in [-half, half] {
            kit.block_shaded(vec3(x - 0.035, low - 0.02, -0.15), vec3(x + 0.035, tall + 0.03, 0.15), steel, [0.8, 1.0], true);
        }
        for way in [0.0, PI] {
            let mut side = kit.at(Vec3::ZERO, way);
            side.emblem(vec3(0.0, tall - 0.30 - radius, -0.13), radius, name, [ink, body]);
            for (row, line) in lines.iter().enumerate() {
                let y = tall - 0.30 - 2.0 * radius - 0.24 * share - 1.12 * size * (row as f32 + 0.5);
                side.lettered(line, [size, 0.86 * wide], vec3(0.0, y, -0.13), ink);
            }
        }
    }
}
