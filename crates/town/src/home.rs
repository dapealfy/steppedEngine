//! Homes: compounds of pavilions behind a wall, houses of today, villas and
//! cottages. Each fills its lot from the street to the back.

use std::f32::consts::FRAC_PI_2;

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::{BuildingKind, Lamp};

use crate::carving::{GateRoof, Masonry};
use crate::dice::Dice;
use crate::floorplan;
use crate::forecourt::LIP;
use crate::furniture::{Taste, porch_seats};
use crate::layout::Lot;
use crate::leaf::{Door, Make};
use crate::mesh::{Kit, Outline, Paint, Step, look, out_of};
use crate::parts::{Fill, Opening, Rail, Shade, Wall};
use crate::roof::{Crown, Roof, Under};
use crate::rooms::{HALF, Opens, Storey, Use, stands_open};
use crate::style::Style;

/// A rectangle on the plan of a lot that is taken: `[x0, z0, x1, z1]`.
type Rect = [f32; 4];

/// What the gates of yards are made of.
pub(crate) mod gate {
    use crate::mesh::{Paint, look};

    pub const SHEETS: u8 = 0;
    pub const BOARDS: u8 = 1;
    /// One looks through these.
    pub const BARS: u8 = 2;
    /// Two leaves of thin bars that show half a sun, as low as a person's chest.
    pub const SUN: u8 = 3;

    /// The frame of a gate of some colour.
    pub fn metal(paint: Paint) -> Paint {
        Paint { look: look::PAINT, extra: [100, 0, 0], ..paint }
    }
}

fn apart(a: &Rect, b: &Rect, gap: f32) -> bool {
    a[2] + gap <= b[0] || b[2] + gap <= a[0] || a[3] + gap <= b[1] || b[3] + gap <= a[1]
}

impl Kit<'_> {
    /// The level ground of a lot, with walls below it where the land falls away.
    pub fn yard(&mut self, lot: &Lot, paint: Paint) {
        self.yard_behind(lot, 0.0, paint);
    }

    /// The same from so many metres behind the street on.
    pub fn yard_behind(&mut self, lot: &Lot, front: f32, paint: Paint) {
        let half = 0.5 * lot.width;
        let below = lot.low - lot.level - 0.7;
        let side = Paint::new(look::ROCK, [104, 100, 94]).aged(0.6);
        if self.sees(1.0) {
            // A little inside: some houses stand right at the edge of their land.
            let (half, front, back) = (half - 0.01, front + 0.01, lot.depth - 0.01);
            let around = [vec2(-half, front), vec2(half, front), vec2(half, back), vec2(-half, back)];
            for corner in 0..4 {
                self.upright(around[corner], around[(corner + 1) % 4], below, 0.0, [0.7, 0.9], side);
            }
        }
        self.level([-half, front, half, lot.depth], 0.0, 0.92, paint);
    }

    /// A ramp from the street up to the yard, or down to it.
    pub fn ramp(&mut self, lot: &Lot, from: f32, to: f32) {
        self.way_in(from, to);
        self.gate_light(lot, from, to);
        self.canang_at_gate(lot, from, to);
        let ends = [from, to].map(|x| vec3(x, lot.rise(x), -LIP));
        let slope = [ends[0], ends[1], vec3(to, 0.012, 0.25), vec3(from, 0.012, 0.25)];
        if !self.sees(0.4) {
            // Cars roll up there.
            return self.firm_sheet(slope, 0.4, false);
        }
        let paint = Paint::new(look::CONCRETE, [141, 137, 129]).aged(0.5);
        self.lip(ends, paint);
        self.face(slope, Vec3::Y, 0.95, paint);
        for (end, way) in ends.into_iter().zip([Vec3::NEG_X, Vec3::X]) {
            let low = end.y - 0.3;
            self.face([end, vec3(end.x, 0.012, 0.25), vec3(end.x, low, 0.25), end.with_y(low)], way, 0.7, paint);
        }
    }

    /// A bulb beside the way in, which many homes leave on at night.
    fn gate_light(&mut self, lot: &Lot, from: f32, to: f32) {
        let mut dice = Dice::new(lot.seed ^ 0x1a77).fork((8.0 * from) as i32 as u32);
        let home = matches!(lot.kind, BuildingKind::Compound | BuildingKind::House | BuildingKind::Villa | BuildingKind::Cottage);
        if home && dice.chance(0.6) {
            let x = if dice.chance(0.5) { from - 0.2 } else { to + 0.2 };
            let colour = if dice.chance(0.7) { Lamp::WARM } else { Lamp::WHITE };
            let lamp = Lamp::new(vec3(x, 2.25, 0.05), colour * dice.range(2.0, 3.4), 7.5);
            self.glows(Lamp { starts: dice.range(0.0, 1.0), ends: dice.range(0.2, 1.8), haze: 0.4, ..lamp });
        }
    }

    /// Walls along the sides and the back of a lot, plainer than the one in front.
    pub fn fence_in(&mut self, lot: &Lot, high: f32, masonry: &Masonry) {
        let half = 0.5 * lot.width - 0.12;
        let back = lot.depth - 0.12;
        self.compound_wall(vec2(half, 0.1), vec2(half, back), high, masonry, false);
        self.compound_wall(vec2(half, back), vec2(-half, back), high, masonry, false);
        self.compound_wall(vec2(-half, back), vec2(-half, 0.1), high, masonry, false);
    }

    /// A gate for a car that slides to the side. It is shut, and nobody gets through it.
    pub fn car_gate(&mut self, from: f32, to: f32, z: f32, high: f32, paint: Paint, dice: &mut Dice) {
        let kind = dice.below(3) as u8;
        self.shut_gate([from, to], z, high, paint, kind);
    }

    fn shut_gate(&mut self, [from, to]: [f32; 2], z: f32, high: f32, paint: Paint, kind: u8) {
        self.solid(vec3(from, 0.0, z - 0.035), vec3(to, high, z + 0.035), kind == gate::BARS);
        self.gate_panel([from, to], z, high, paint, kind);
    }

    /// The gates of somebody's yard, all of them shut. Where one can get `in`, there is one for people that gives way: both
    /// halves of a narrow gate, or a leaf beside the piece for cars, at the end that `side` says.
    pub fn yard_gates(&mut self, [from, to]: [f32; 2], z: f32, high: f32, paint: Paint, dice: &mut Dice, side: Option<f32>) {
        const LEAF: f32 = 0.95;
        let kind = dice.below(3) as u8;
        let Some(side) = side else { return self.shut_gate([from, to], z, high, paint, kind) };
        let door = Door::new(Make::Gate(kind), paint);
        if to - from < 2.0 {
            return self.hang_two(vec3(0.5 * (from + to), 0.0, z), 0.5 * (to - from) - 0.01, high, door, 0.0);
        }
        // A post stands between the two.
        let (cars, post, hinge) = if side > 0.0 { ([from, to - LEAF - 0.06], to - LEAF - 0.03, to - 0.01) } else { ([from + LEAF + 0.06, to], from + LEAF + 0.03, from + 0.01) };
        self.shut_gate(cars, z, high, paint, kind);
        self.solid(vec3(post - 0.03, 0.0, z - 0.03), vec3(post + 0.03, high, z + 0.03), true);
        if self.sees(0.3) {
            self.post(vec3(post, -0.05, z), vec3(0.06, high + 0.05, 0.06), gate::metal(paint));
        }
        self.hang(vec3(hinge, 0.0, z), -side, [LEAF - 0.01, high], door, 0.0);
    }

    /// A piece of a gate along x: sheets, boards of wood, or bars, in a frame of steel.
    pub(crate) fn gate_panel(&mut self, [from, to]: [f32; 2], z: f32, high: f32, paint: Paint, kind: u8) {
        if !self.sees(1.5) {
            return;
        }
        let (a, b) = (vec2(from, z), vec2(to, z));
        let metal = gate::metal(paint);
        match kind {
            gate::SHEETS => {
                let sheet = Paint { look: look::SHUTTER, ..paint };
                self.upright(a, b, 0.1, high, [0.75, 0.95], sheet);
                self.upright(b, a, 0.1, high, [0.7, 0.9], sheet);
            }
            gate::BOARDS => {
                let slat = Paint { look: look::WOOD, colour: [126, 84, 52], ..paint };
                if self.near() {
                    let count = ((high - 0.2) / 0.13) as usize;
                    let mut kit = self.little();
                    for one in 0..count {
                        let y = 0.2 + one as f32 * 0.13;
                        kit.beam(vec3(from + 0.01, y, z), vec3(to - 0.01, y, z), 0.03, 0.095, slat);
                    }
                } else {
                    self.upright(a, b, 0.1, high, [0.7, 0.9], slat.shaded(0.9));
                    self.upright(b, a, 0.1, high, [0.7, 0.9], slat.shaded(0.9));
                }
            }
            gate::SUN => {
                // An arc from the top of its free end down to the hinge, a smaller one, and rays between them.
                const FOOT: f32 = 0.10;
                let at = |turn: f32, share: f32| vec3(to - (to - from) * share * turn.cos(), FOOT + (high - FOOT) * share * turn.sin(), z);
                let steps = if self.near() { 12 } else { 6 };
                let sides = self.sides(7);
                let mut kit = self.little();
                for share in [1.0, 0.34] {
                    let line: Vec<Vec3> = (0..=steps).map(|it| at(FRAC_PI_2 * it as f32 / steps as f32, share)).collect();
                    kit.tube(&line, &[0.022], sides, metal);
                }
                for ray in 1..8 {
                    let turn = FRAC_PI_2 * ray as f32 / 8.0;
                    kit.beam(at(turn, 0.34), at(turn, 0.99), 0.016, 0.016, metal);
                }
                kit.beam(at(0.0, 1.0), at(0.0, 0.0), 0.034, 0.044, metal);
                kit.beam(at(FRAC_PI_2, 0.0), at(FRAC_PI_2, 1.0), 0.034, 0.034, metal);
                return;
            }
            _ => {
                if self.sees(0.5) {
                    self.railing(vec3(from, 0.05, z), vec3(to, 0.05, z), high - 0.05, metal, Rail::Bars);
                }
                // Its lower half is closed, so that dogs stay out.
                let sheet = metal.shaded(0.95);
                self.upright(a, b, 0.1, 0.8, [0.75, 0.9], sheet);
                self.upright(b, a, 0.1, 0.8, [0.7, 0.9], sheet);
                return;
            }
        }
        if self.sees(0.3) {
            let mut kit = self.little();
            for y in [0.12, high] {
                kit.beam(vec3(from + 0.004, y, z), vec3(to - 0.004, y, z), 0.064, 0.07, metal);
            }
            for x in [from + 0.03, to - 0.03, 0.5 * (from + to)] {
                kit.beam(vec3(x, 0.05, z), vec3(x, high, z), 0.06, 0.06, metal);
            }
        }
    }

    /// A water tank on the roof or on a stand of steel, as every house has one.
    pub fn water_tank(&mut self, foot: Vec3, dice: &mut Dice) {
        let colour = dice.pick(&[[214, 120, 40], [52, 96, 150], [186, 188, 190], [226, 150, 60], [186, 188, 190]]);
        let steel = colour[0] == 186;
        let paint = Paint::new(look::PAINT, colour).with([if steel { 170 } else { 70 }, 0, 0]);
        let sides = self.sides(14);
        let (r, h) = (dice.range(0.45, 0.58), dice.range(1.1, 1.5));
        self.lathe(
            foot,
            &[(r, 0.0), (r, h * 0.86), (r * 0.8, h * 0.96), (r * 0.25, h), (0.0, h * 1.03)],
            sides,
            paint,
        );
        if self.near() {
            let mut kit = self.little();
            for ring in 1..5 {
                let y = h * 0.17 * ring as f32;
                kit.lathe(foot + Vec3::Y * y, &[(r, -0.03), (r + 0.02, 0.0), (r, 0.03)], sides, paint);
            }
        }
    }

    /// The outer part of an air conditioner, on a wall that faces the street.
    pub fn cooler(&mut self, place: Vec3) {
        if !self.sees(0.3) {
            return;
        }
        let white = Paint::new(look::PAINT, [214, 212, 204]).with([60, 0, 0]);
        let mut kit = self.little();
        kit.block_shaded(place + vec3(-0.42, 0.0, -0.32), place + vec3(0.42, 0.58, -0.04), white, [0.8, 1.0], true);
        if kit.near() {
            let dark = Paint::new(look::PAINT, [46, 46, 48]).with([40, 0, 0]);
            let middle = place + vec3(-0.12, 0.29, -0.325);
            let rim: Vec<Vec3> = (0..=14)
                .map(|it| Vec2::from_angle(it as f32 / 14.0 * std::f32::consts::TAU) * 0.22)
                .map(|it| middle + vec3(it.x, it.y, 0.0))
                .collect();
            for pair in rim.windows(2) {
                kit.tri([middle, pair[0], pair[1]], Vec3::NEG_Z, 0.5, dark);
            }
            for x in [-0.3, 0.3] {
                kit.beam(place + vec3(x, -0.03, -0.32), place + vec3(x, -0.03, 0.0), 0.03, 0.04, dark);
            }
        }
    }

    /// Pots with plants along a wall or a path.
    pub fn pots(&mut self, from: Vec3, to: Vec3, count: usize, dice: &mut Dice) {
        for one in 0..count {
            let t = (one as f32 + 0.5) / count as f32;
            let place = from.lerp(to, t) + vec3(dice.range(-0.1, 0.1), 0.0, dice.range(-0.1, 0.1));
            let size = dice.range(0.8, 1.3);
            let colour = dice.pick(&[[150, 82, 56], [70, 68, 66], [186, 180, 168], [120, 60, 46]]);
            let plant = dice.pick(&["calathea", "anthurium", "fern", "taro"]);
            let luck = dice.seed();
            if self.sees(0.3) {
                let mut kit = self.little();
                let sides = kit.sides(10);
                let paint = Paint::new(look::PAINT, colour).with([50, 0, 0]);
                let shape = [(0.12, 0.0), (0.17, 0.06), (0.19, 0.26), (0.215, 0.27), (0.215, 0.32), (0.15, 0.31)];
                kit.lathe(place, &shape.map(|(r, y)| (r * size, y * size)), sides, paint);
            }
            let scale = if plant == "taro" { 0.75 } else { 0.8 };
            self.plant(plant, place + Vec3::Y * 0.28 * size, scale * size, luck);
        }
    }
}

/// A traditional home. Its pavilions stand around a yard behind a wall, with the
/// family temple in the corner towards the mountains and the sunrise.
pub fn compound(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    let style = Style::new(&dice.fork(1), &lot.manner, true);
    let mut plan = dice.fork(2);
    let (half, depth) = (0.5 * lot.width, lot.depth);
    kit.yard(lot, style.yard);
    let open = stands_open(lot);

    // The wall to the street, with the gate somewhere in it.
    let high = plan.range(1.75, 2.1);
    let gate = plan.range(-0.3, 0.3) * lot.width;
    let masonry = &style.masonry;
    let reach = 1.45;
    let front = 0.35;
    // Its last pillars stand a hair inside of the coping of the walls along the sides, which runs into them.
    kit.compound_wall(vec2(-half + 0.102, front), vec2(gate - reach, front), high, masonry, true);
    kit.compound_wall(vec2(gate + reach, front), vec2(half - 0.102, front), high, masonry, true);
    kit.fence_in(lot, high - 0.15, masonry);
    kit.ramp(lot, gate - 0.75, gate + 0.75);
    {
        let mut dice = dice.fork(3);
        let cover = if dice.chance(0.42) {
            GateRoof::Stone
        } else {
            GateRoof::Covered(style.roof, style.ridge, style.crown)
        };
        let top = kit.at(vec3(gate, 0.0, front), 0.0).house_gate(&mut dice, masonry, style.door, cover, open);
        kit.hook(vec3(gate + 0.8, (top - 0.9).max(2.4), front));
    }
    // A screen behind the gate keeps evil spirits out: they only move straight on.
    if plan.chance(0.6) {
        kit.compound_wall(vec2(gate - 1.0, front + 2.1), vec2(gate + 1.0, front + 2.1), 1.55, masonry, false);
    }

    // The way to the mountains and to the sunrise, along the sides of the lot.
    let local = |way: Vec2| vec2(way.dot(lot.right()), way.dot(lot.into));
    let square = |way: Vec2| {
        if way.x.abs() > way.y.abs() {
            vec2(way.x.signum(), 0.0)
        } else {
            vec2(0.0, way.y.signum())
        }
    };
    let up = square(local(lot.uphill));
    let east = local(Vec2::X);
    let east = if up.x == 0.0 { vec2(east.x.signum(), 0.0) } else { vec2(0.0, east.y.signum()) };
    let (hx, hz) = (half - 0.7, 0.5 * (depth - 1.6));
    let middle = vec2(0.0, front + 0.6 + hz);
    let corner = up + east;
    let mut taken: Vec<Rect> = vec![[gate - 1.0, 0.0, gate + 1.0, front + 3.2]];
    // Puts something at a place, as a share of the way from the middle to the walls.
    let mut fit = |toward: Vec2, size: Vec2| -> Option<Vec2> {
        let room = vec2(hx, hz) - 0.5 * size;
        if room.min_element() < 0.0 {
            return None;
        }
        for nudge in [0.0, 0.25, -0.25, 0.5, -0.5, 0.8, -0.8] {
            let aside = vec2(toward.y.abs(), toward.x.abs()) * nudge;
            let at = middle + ((toward + aside).clamp(Vec2::NEG_ONE, Vec2::ONE)) * room;
            let rect = [at.x - 0.5 * size.x, at.y - 0.5 * size.y, at.x + 0.5 * size.x, at.y + 0.5 * size.y];
            if taken.iter().all(|other| apart(&rect, other, 0.5)) {
                taken.push(rect);
                return Some(at);
            }
        }
        None
    };
    // Buildings look to the middle of the yard.
    let turn_to = |toward: Vec2| toward.x.atan2(toward.y);

    let side = vec2((0.36 * lot.width).clamp(4.6, 7.2), (0.27 * depth).clamp(4.6, 7.2));
    if let Some(at) = fit(corner, side) {
        kit.at(vec3(at.x, 0.0, at.y), 0.0).family_temple(&mut dice.fork(4), side, corner, masonry);
    }
    let turned = |toward: Vec2, size: Vec2| if toward.x == 0.0 { size } else { vec2(size.y, size.x) };
    let mut sizes = dice.fork(5);
    // The house of the elders towards the mountains, closed on all sides.
    let size = vec2(sizes.range(6.4, 8.6), sizes.range(4.4, 5.2));
    let toward = up - east * 0.75;
    if let Some(at) = fit(toward, turned(up, size)) {
        let turn = turn_to(up);
        kit.at(vec3(at.x, 0.0, at.y), turn).closed_pavilion(&mut dice.fork(6), size, &style, open.then_some(Use::Everything));
    }
    // An open pavilion for ceremonies in the east, one to live in in the west.
    let size = vec2(sizes.range(4.0, 5.4), sizes.range(3.6, 4.6));
    if let Some(at) = fit(east, turned(east, size)) {
        kit.at(vec3(at.x, 0.0, at.y), turn_to(east)).open_pavilion(&mut dice.fork(7), size, &style, true);
    }
    let size = vec2(sizes.range(5.4, 7.4), sizes.range(3.9, 4.6));
    if let Some(at) = fit(-east, turned(east, size)) {
        kit.at(vec3(at.x, 0.0, at.y), turn_to(-east)).closed_pavilion(&mut dice.fork(8), size, &style, open.then_some(Use::Bedroom));
    }
    // The kitchen and the rice barn towards the sea.
    let size = vec2(sizes.range(3.6, 5.0), sizes.range(3.2, 3.9));
    if let Some(at) = fit(-up - east * 0.8, turned(up, size)) {
        let mut simple = style;
        let mut roofs = dice.fork(9);
        if roofs.chance(0.35) {
            simple.roof = Style::iron(&mut roofs);
        }
        kit.at(vec3(at.x, 0.0, at.y), turn_to(-up)).closed_pavilion(&mut roofs, size, &simple, open.then_some(Use::Kitchen));
    }
    let size = vec2(3.0, 3.4);
    if sizes.chance(0.55)
        && let Some(at) = fit(-up + east * 0.7, size)
    {
        kit.at(vec3(at.x, 0.0, at.y), turn_to(-up)).rice_barn(&mut dice.fork(10), &style);
    }

    // Trees and flowers wherever there is room.
    let mut green = dice.fork(11);
    for _ in 0..9 {
        let at = middle + vec2(green.range(-hx, hx), green.range(-hz, hz)) * 0.94;
        let rect = [at.x - 0.5, at.y - 0.5, at.x + 0.5, at.y + 0.5];
        if !taken.iter().all(|other| apart(&rect, other, 0.35)) {
            continue;
        }
        let asset = green.weigh(&[("slim_tree", 1.2), ("coconut_palm", 1.0), ("banana", 1.6), ("sapling", 1.6), ("taro", 1.0), ("calathea", 1.0)]);
        let asset = if taken.iter().all(|other| away_from(*other, at) > spread(asset)) { asset } else { "calathea" };
        taken.push(rect);
        let scale = match asset {
            "slim_tree" => green.range(0.4, 0.62),
            "coconut_palm" => green.range(0.55, 0.85),
            _ => green.range(0.7, 1.1),
        };
        let luck = green.seed();
        kit.plant(asset, vec3(at.x, -0.03, at.y), scale, luck);
    }
    if !lot.inner {
        let mut feast = dice.fork(13);
        if feast.chance(0.10 + 0.42 * lot.manner.tradition) {
            // A pole of bamboo for the feast of Galungan beside the gate.
            let side = feast.sign();
            let x = gate + side * 2.1;
            kit.festive_pole(vec3(x, lot.rise(x), -0.12), feast.range(6.6, 8.4), &mut feast);
        }
    }
    let along = vec3(gate + 1.6, 0.0, front + 0.65);
    kit.pots(along, along + vec3((half - gate - 2.4).max(0.2), 0.0, 0.0), 3, &mut dice.fork(12));
}

impl Kit<'_> {
    /// A yard of its own with shrines in it, behind a low wall. `corner` points
    /// to where the gods are.
    fn family_temple(&mut self, dice: &mut Dice, size: Vec2, corner: Vec2, masonry: &Masonry) {
        let (hx, hz) = (0.5 * size.x, 0.5 * size.y);
        let floor = 0.22;
        self.block(vec3(-hx, -0.4, -hz), vec3(hx, floor, hz), masonry.trim);
        self.level([-hx + 0.1, -hz + 0.1, hx - 0.1, hz - 0.1], floor + 0.012, 0.9, Paint::new(look::PAVERS, [140, 134, 124]).aged(0.7));
        // Walls on all sides, with a small split gate on the one towards the yard.
        let around = [vec2(-hx, -hz), vec2(hx, -hz), vec2(hx, hz), vec2(-hx, hz)];
        let entry = if corner.y > 0.0 { 0 } else { 2 };
        for side in 0..4 {
            let (a, b) = (around[side], around[(side + 1) % 4]);
            if side == entry {
                let middle = 0.5 * (a + b);
                let along = (b - a).normalize_or(Vec2::X);
                self.compound_wall(a, middle - along * 0.62, 1.25, masonry, false);
                self.compound_wall(middle + along * 0.62, b, 1.25, masonry, false);
                if self.sees(0.5) {
                    let mut gate = self.at(vec3(middle.x, floor, middle.y), 0.0);
                    gate.split_gate(0.72, 2.0, masonry);
                }
            } else {
                self.compound_wall(a, b, 1.25, masonry, side % 2 == 1);
            }
        }
        // The highest one in the corner, the others along both sides from it.
        let cloth = dice.chance(0.6);
        let throne = dice.chance(0.5);
        let at = vec3((hx - 0.85) * corner.x, floor, (hz - 0.85) * corner.y);
        let facing = if corner.y > 0.0 { 0.0 } else { std::f32::consts::PI };
        if throne {
            self.at(at, facing).throne(dice.range(2.4, 3.0), masonry);
        } else {
            let scale = dice.range(1.0, 1.25);
            self.at(at, facing).shrine(dice, masonry, scale, cloth);
        }
        let step = 1.35;
        let across = ((2.0 * hx - 1.9) / step) as usize;
        for one in 1..=across.min(3) {
            let x = (hx - 0.85 - step * one as f32) * corner.x;
            let scale = dice.range(0.72, 1.0);
            self.at(vec3(x, floor, at.z), facing).shrine(dice, masonry, scale, cloth);
        }
        let down = ((2.0 * hz - 2.6) / step) as usize;
        let aside = if corner.x > 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 };
        for one in 1..=down.min(2) {
            let z = (hz - 0.85 - step * one as f32) * corner.y;
            let scale = dice.range(0.72, 0.95);
            self.at(vec3(at.x, floor, z), aside).shrine(dice, masonry, scale, cloth);
        }
        if cloth {
            self.parasol(vec3((hx - 1.75) * corner.x, floor, (hz - 0.35) * corner.y), dice);
        }
    }

    /// A tall parasol with a fringe, for the gods.
    pub fn parasol(&mut self, foot: Vec3, dice: &mut Dice) {
        let colour = dice.pick(&[[232, 188, 52], [238, 234, 222], [196, 40, 36], [30, 30, 32]]);
        let cloth = Paint::new(look::CLOTH, colour);
        let pole = Paint::new(look::PAINT, [180, 138, 60]).with([110, 0, 0]);
        let tall = dice.range(2.3, 2.9);
        self.firm_post(foot, [0.08, tall]);
        if !self.sees(0.8) {
            return;
        }
        let sides = self.sides(12);
        let mut kit = self.little();
        kit.tube(&[foot, foot + Vec3::Y * tall], &[0.022, 0.018], 5, pole);
        let top = foot + Vec3::Y * tall;
        kit.lathe(top - Vec3::Y * 0.32, &[(0.52, 0.0), (0.50, 0.03), (0.3, 0.16), (0.06, 0.30), (0.0, 0.34)], sides, cloth);
        kit.lathe(top - Vec3::Y * 0.55, &[(0.50, 0.0), (0.52, 0.23)], sides, cloth.shaded(0.92));
        kit.finial(top, 0.22, pole);
    }

    /// A house of one room on a plinth, with a porch in front of its carved door. That stands open if it is known what
    /// the room is for.
    pub(crate) fn closed_pavilion(&mut self, dice: &mut Dice, size: Vec2, style: &Style, inside: Option<Use>) {
        let (hx, hz) = (0.5 * size.x, 0.5 * size.y);
        let floor = dice.range(0.35, 0.65);
        let masonry = &style.masonry;
        self.plinth(vec2(hx, hz), floor, style);
        let porch = dice.range(1.1, 1.5);
        // A kitchen needs its room inside.
        let porch = if inside == Some(Use::Kitchen) { porch.min(1.12) } else { porch };
        let tall = dice.range(2.5, 2.9);
        let (x0, x1) = (-hx + 0.35, hx - 0.35);
        let (z0, z1) = (-hz + porch, hz - 0.3);
        let eaves = floor + tall;
        let shade = Shade { ground: Some(floor), eaves: Some(eaves + 0.1) };
        let wall = if dice.chance(0.6) { masonry.body } else { style.wall };
        let door = Opening::new(0.5 * (x1 - x0), 1.15, 0.05, 2.1, Fill::Door(style.door));
        let window = |at: f32| Opening::new(at, 0.95, 0.85, 1.25, if dice.fork(3).chance(0.5) { Fill::Louvres(style.door) } else { Fill::Window { frame: style.frame, panes: [2, 2] } });
        let long = x1 - x0;
        let front: Vec<Opening> = if long > 4.4 { vec![window(0.17 * long), door, window(0.83 * long)] } else { vec![door] };
        let deep = z1 - z0;
        let aside = [window(0.5 * deep)];
        let outline = [x0, z0, x1, z1];
        // Some kitchens have hardly room for a stove.
        if let Some(of) = inside.filter(|_| deep > 1.75) {
            let plan = floorplan::single(outline, of, opens_of(outline, [&front, &aside, &[], &aside]));
            let own = dice.fork(62);
            self.storey(&Storey { rooms: &plan.rooms, opens: &plan.opens, up: [floor, eaves], wall, shade, taste: Taste::new(&own, 0.2, style.frame) }, &own);
        } else {
            self.walls(outline, [floor, eaves], wall, shade, [&front, &aside, &[], &aside]);
        }
        // Pillars of stone at its corners and beside its door.
        if self.sees(0.3) {
            let body = Masonry { body: wall, ..*masonry };
            for x in [x0 + 0.12, x1 - 0.12] {
                self.pillar(vec3(x, floor, z0 - 0.02), Vec2::splat(0.18), tall, &body, 0.0);
            }
            if self.near() {
                for side in [-1.0, 1.0] {
                    self.pillar(vec3(side * 0.78, floor, z0 - 0.02), vec2(0.13, 0.12), 2.3, &body, 0.0);
                }
                let z = z0 - 0.06;
                self.block(vec3(-0.95, floor + 2.3, z - 0.1), vec3(0.95, floor + 2.55, z0), masonry.trim);
                self.band(vec2(-0.95, z - 0.112), vec2(0.95, z - 0.112), floor + 2.3, floor + 2.55, 0, masonry.trim);
            }
        }
        // Posts along the edge of the porch.
        let posts = (size.x / 2.3).round().max(2.0) as usize;
        for post in 0..=posts {
            let x = (-hx + 0.25) + (size.x - 0.5) * post as f32 / posts as f32;
            self.wooden_post(vec3(x, floor, -hz + 0.22), tall, style);
        }
        self.beam(vec3(-hx + 0.1, eaves - 0.08, -hz + 0.22), vec3(hx - 0.1, eaves - 0.08, -hz + 0.22), 0.12, 0.16, style.wood);
        self.steps(0.0, dice.range(1.4, 2.0), -hz, [0.0, floor], masonry.trim);
        self.balinese_roof(vec2(hx, hz) + 0.7, vec2(x1, hz - 0.3), eaves, dice, style);
        self.hook(vec3(hx * 0.8, eaves - 0.2, -hz - 0.6));
    }

    /// A platform of stone with a tiled floor.
    fn plinth(&mut self, half: Vec2, floor: f32, style: &Style) {
        let Masonry { trim, foot, .. } = style.masonry;
        let outline = Outline::rectangle(half);
        let step = |height: f32, grow: f32, paint: Paint| Step { height, grow, paint };
        if self.sees(0.2) {
            self.stack(
                Vec3::ZERO,
                &outline,
                &[step(-0.5, 0.06, foot), step(floor * 0.3, 0.06, trim), step(floor * 0.36, 0.0, style.masonry.body), step(floor - 0.14, 0.0, trim), step(floor - 0.1, 0.05, trim), step(floor, 0.05, style.floor)],
                [0.65, 0.95],
            );
        } else {
            self.stack(Vec3::ZERO, &outline, &[step(-0.5, 0.0, foot), step(floor, 0.0, style.floor)], [0.8, 0.95]);
        }
    }

    /// A square post on a small stone, with brackets below the beam.
    fn wooden_post(&mut self, foot: Vec3, tall: f32, style: &Style) {
        self.firm_post(foot, [0.18, tall]);
        if !self.sees(0.25) {
            return;
        }
        let trim = style.masonry.trim;
        self.post(foot, vec3(0.26, 0.24, 0.26), trim);
        // It ends a hair below the top of the beam that lies on it.
        self.post(foot + Vec3::Y * 0.24, vec3(0.13, tall - 0.25, 0.13), style.wood);
        if self.near() {
            let top = foot + Vec3::Y * (tall - 0.16);
            let mut kit = self.little();
            for way in [Vec3::X, Vec3::NEG_X] {
                kit.beam(top - Vec3::Y * 0.32, top + way * 0.38, 0.07, 0.07, style.wood);
            }
            let gold = Paint::new(look::PAINT, [184, 142, 64]).with([110, 0, 0]);
            kit.post(foot + Vec3::Y * (tall * 0.62), vec3(0.16, 0.12, 0.16), gold);
        }
    }

    /// The roof that suits the style: hipped, with ornaments. `walls` is how far
    /// the ceiling reaches in.
    pub(crate) fn balinese_roof(&mut self, half: Vec2, walls: Vec2, eaves: f32, dice: &mut Dice, style: &Style) -> f32 {
        let steep = if style.roof.look == look::THATCH { dice.range(0.85, 1.05) } else { dice.range(0.62, 0.85) };
        let thatched = style.roof.look == look::THATCH;
        let thick = if thatched { 0.24 } else { 0.06 };
        self.hip(&Roof {
            middle: Vec2::ZERO,
            half,
            // Where two of them reach into each other, they do not lie at the same height.
            eaves: eaves + if thatched { 0.2 } else { 0.02 } + dice.fork(77).range(0.0, 0.05),
            rise: half.min_element() * steep,
            cover: style.roof,
            thick,
            under: Under::Soffit(walls, style.soffit),
            board: style.board,
            ridge: style.ridge,
            crown: Some(Crown {
                paint: style.crown,
                finial: if thatched { 0.45 } else { dice.range(0.5, 0.75) },
                horns: if thatched { 0.0 } else { dice.range(0.42, 0.62) },
            }),
        })
    }

    /// Posts and a roof on a high plinth, open to the yard, with a bed of wood.
    pub fn open_pavilion(&mut self, dice: &mut Dice, size: Vec2, style: &Style, backed: bool) {
        let (hx, hz) = (0.5 * size.x, 0.5 * size.y);
        let floor = dice.range(0.5, 0.85);
        self.plinth(vec2(hx, hz), floor, style);
        let tall = dice.range(2.3, 2.6);
        let eaves = floor + tall;
        let count = vec2((size.x / 2.0).round().max(1.0), (size.y / 2.2).round().max(1.0)).as_uvec2();
        for i in 0..=count.x {
            for j in 0..=count.y {
                let edge = i == 0 || j == 0 || i == count.x || j == count.y;
                if !edge {
                    continue;
                }
                let x = (i as f32 / count.x as f32 - 0.5) * (size.x - 0.6);
                let z = (j as f32 / count.y as f32 - 0.5) * (size.y - 0.6);
                self.wooden_post(vec3(x, floor, z), tall, style);
            }
        }
        let (bx, bz) = (hx - 0.3, hz - 0.3);
        for (a, b) in [((-bx, -bz), (bx, -bz)), ((bx, -bz), (bx, bz)), ((bx, bz), (-bx, bz)), ((-bx, bz), (-bx, -bz))] {
            self.beam(vec3(a.0, eaves - 0.08, a.1), vec3(b.0, eaves - 0.08, b.1), 0.11, 0.16, style.wood);
        }
        if backed && self.sees(1.0) {
            let shade = Shade { ground: Some(floor), eaves: Some(eaves) };
            let paint = style.masonry.body;
            for (from, to) in [(vec2(bx, bz), vec2(-bx, bz)), (vec2(-bx, bz - 0.12), vec2(bx, bz - 0.12))] {
                self.wall(&Wall { from, to, low: floor, high: eaves - 0.15, paint, shade, thick: 0.1 }, &[]);
            }
        }
        // The bed, a hand above the floor.
        let bed = [vec3(-bx * 0.86, floor + 0.1, 0.1 * bz - 0.2), vec3(bx * 0.86, floor + 0.62, bz - 0.2)];
        if self.sees(0.5) {
            self.block(bed[0], bed[1], Paint { look: look::WOOD, ..style.wood });
        }
        self.solid(bed[0], bed[1], true);
        self.steps(0.0, 1.3, -hz, [0.0, floor], style.masonry.trim);
        let thatched = style.roof.look == look::THATCH;
        let half = vec2(hx, hz) + 0.65;
        self.hip(&Roof {
            middle: Vec2::ZERO,
            half,
            eaves: eaves + if thatched { 0.1 } else { -0.05 },
            rise: half.min_element() * if thatched { 1.0 } else { 0.8 },
            cover: style.roof,
            thick: if thatched { 0.24 } else { 0.06 },
            under: Under::Rafters(Paint::new(look::BAMBOO, [172, 142, 96])),
            board: style.board,
            ridge: style.ridge,
            crown: Some(Crown { paint: style.crown, finial: 0.55, horns: if thatched { 0.0 } else { 0.45 } }),
        });
    }

    /// A barn for rice on four posts, under a roof that is round like a saddle.
    fn rice_barn(&mut self, dice: &mut Dice, style: &Style) {
        let floor = dice.range(1.7, 2.0);
        let (hx, hz) = (1.25, 1.5);
        self.plinth(vec2(hx, hz) + 0.1, 0.4, style);
        for x in [-1.0, 1.0] {
            for z in [-1.0, 1.0] {
                self.wooden_post(vec3(x * (hx - 0.2), 0.4, z * (hz - 0.2)), floor - 0.4, style);
            }
        }
        self.block_shaded(vec3(-hx - 0.1, floor - 0.12, -hz - 0.1), vec3(hx + 0.1, floor + 0.05, hz + 0.1), style.wood, [0.5, 0.8], true);
        let thatch = Paint::new(look::THATCH, [122, 105, 80]).aged(0.5);
        let line = [(1.3, 0.0), (1.55, 0.5), (1.5, 1.1), (1.2, 1.75), (0.68, 2.3), (0.0, 2.62)];
        let full: Vec<(f32, f32)> = line.iter().map(|&(x, y)| (x, y)).chain(line.iter().rev().skip(1).map(|&(x, y)| (-x, y))).collect();
        let long = hz + 0.45;
        let mut run = 0.0;
        for pair in full.windows(2) {
            let (a, b) = (vec2(pair[0].0, pair[0].1), vec2(pair[1].0, pair[1].1));
            let along = (b - a).normalize();
            let out = vec2(along.y, -along.x);
            let places = [vec3(a.x, floor + a.y, -long), vec3(a.x, floor + a.y, long), vec3(b.x, floor + b.y, long), vec3(b.x, floor + b.y, -long)];
            let next = run + a.distance(b);
            let uvs = [vec2(0.0, -run), vec2(2.0 * long, -run), vec2(2.0 * long, -next), vec2(0.0, -next)];
            self.quad(places, vec3(out.x, out.y, 0.0), uvs, [1.0; 4], thatch);
            // Its edge is thick, and its ends are closed with mats of bamboo.
            for z in [-1.0, 1.0] {
                let inner = 0.86;
                let edge = [vec3(a.x, floor + a.y, z * long), vec3(b.x, floor + b.y, z * long), vec3(b.x * inner, floor + b.y * inner, z * long), vec3(a.x * inner, floor + a.y * inner, z * long)];
                self.face(edge, Vec3::Z * z, 0.85, thatch.shaded(0.75));
                let mat = Paint::new(look::BAMBOO, [176, 146, 100]);
                let set = long - 0.35;
                let tri = [vec3(0.0, floor + 0.6, z * set), vec3(a.x * inner, floor + a.y * inner, z * set), vec3(b.x * inner, floor + b.y * inner, z * set)];
                self.tri(tri, Vec3::Z * z, 0.6, mat);
            }
            run = next;
        }
        if self.near() {
            for z in [-1.0, 1.0] {
                let door = Paint { look: look::PANEL, colour: [168, 118, 56], ..style.wood };
                let z = z * (long - 0.36);
                let ends = if z < 0.0 { [vec2(-0.32, z), vec2(0.32, z)] } else { [vec2(0.32, z), vec2(-0.32, z)] };
                self.panel(ends[0], ends[1], floor + 0.5, floor + 1.3, door);
            }
        }
    }
}

/// A house of today: plaster and tiles, a porch on masonry pillars at its corner, and ornaments on its roof. The others
/// are in houses.rs.
pub(crate) fn porch_house(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    let style = Style::new(&dice.fork(1), &lot.manner, dice.fork(20).chance(lot.manner.tradition * 0.7));
    let mut plan = dice.fork(2);
    let (half, depth) = (0.5 * lot.width, lot.depth);
    kit.yard(lot, if style.yard.look == look::EARTH { Paint::new(look::PAVERS, [124, 116, 105]).aged(style.age) } else { style.yard });
    let floors = if plan.chance((lot.manner.floors - 1.0) * 0.45) { 2 } else { 1 };
    let floors = if floors == 2 && lot.manner.floors > 2.9 && plan.chance(0.16) { 3 } else { floors };

    // Its outline: a gap to the neighbours, a yard in front, another behind.
    let setback = if lot.inner { plan.range(1.6, 3.0) } else { plan.range(3.6, 5.6) }.min(0.28 * depth);
    let gap = plan.range(0.7, 1.2);
    let (x0, x1) = (-half + gap, half - gap);
    let deep = (depth - setback - plan.range(2.2, 4.0)).clamp(5.5, 13.0);
    let (z0, z1) = (setback, setback + deep);
    let open = stands_open(lot);
    fence_and_gates(kit, lot, &dice, &style, plan.chance(0.45), open);

    let floor = plan.range(0.2, 0.5);
    let ground_high = plan.range(3.0, 3.4);
    let upper_high = plan.range(2.9, 3.2);
    let porch_side = plan.sign();
    let porch = plan.range(0.42, 0.6) * (x1 - x0);
    let porch_deep = plan.range(1.6, 2.4);
    // The porch takes a corner out of the front.
    let (px0, px1) = if porch_side < 0.0 { (x0, x0 + porch) } else { (x1 - porch, x1) };
    let trim = style.trim;
    kit.block(vec3(x0 - 0.1, -0.5, z0 - 0.1), vec3(x1 + 0.1, floor, z1 + 0.1), style.masonry.foot);
    kit.level([px0, z0 - 0.05, px1, z0 + porch_deep], floor + 0.01, 0.6, style.floor);
    kit.steps(0.5 * (px0 + px1), 1.8, z0 - 0.1, [0.0, floor], style.floor);

    let accent = plan.chance(0.35 + 0.4 * lot.manner.tradition);
    let mut base = floor;
    let mut top = floor;
    for level in 0..floors {
        let high = if level == 0 { ground_high } else { upper_high };
        top = base + high;
        let last = level + 1 == floors;
        let shade = Shade { ground: (level == 0).then_some(floor), eaves: Some(top + 0.05) };
        let mut windows = dice.fork(30 + level);
        let panes = windows.pick(&[[2, 2], [2, 1], [3, 1], [2, 3]]);
        let fill = if windows.chance(0.12) { Fill::Louvres(style.door) } else { Fill::Window { frame: style.frame, panes } };
        let row = |from: f32, to: f32, sill: f32, tall: f32, wide: f32, dice: &mut Dice| -> Vec<Opening> {
            let long = to - from;
            let count = (long / (wide + dice.range(1.0, 1.8))).floor().max(1.0) as usize;
            (0..count)
                .map(|it| Opening::new((it as f32 + 0.5) * long / count as f32, wide, sill, tall, fill))
                .collect()
        };
        let wide = windows.range(0.9, 1.5);
        let tall = windows.range(1.2, 1.6);
        // The wing beside the porch comes forward, the wall behind the porch stays back.
        let (wx0, wx1) = if porch_side < 0.0 { (px1, x1) } else { (x0, px0) };
        let wing = row(wx0, wx1, 0.85, tall, wide, &mut windows);
        let back_z = z0 + porch_deep;
        let door = if level == 0 {
            Opening::new(0.3 * porch, 1.3, 0.0, 2.25, Fill::Door(style.door))
        } else {
            Opening::new(0.32 * porch, 1.6, 0.0, 2.2, Fill::GlassDoor { frame: style.frame, panes: 2 })
        };
        let beside = Opening::new(0.76 * porch, (0.3 * porch).clamp(0.7, 1.4), 0.7, 1.5, fill);
        let step = if porch_side < 0.0 { [vec2(px1, back_z), vec2(px1, z0)] } else { [vec2(px0, z0), vec2(px0, back_z)] };
        // Sides and back, with the porch open to its own side.
        let (left_from, right_from) = if porch_side < 0.0 { (back_z, z0) } else { (z0, back_z) };
        let side_windows = |from: f32, dice: &mut Dice| row(from, z1, 1.0, 1.1, 0.9, dice);
        let right = side_windows(right_from, &mut windows);
        let left = side_windows(left_from, &mut windows);
        let back = row(x0, x1, 1.0, 1.1, 0.9, &mut windows);
        let sides: [([Vec2; 2], f32, &[Opening]); 6] = [
            ([vec2(wx0, z0), vec2(wx1, z0)], 0.14, &wing),
            ([vec2(px0, back_z), vec2(px1, back_z)], 0.14, &[door, beside]),
            (step, 0.1, &[]),
            ([vec2(x1, right_from), vec2(x1, z1)], 0.12, &right),
            ([vec2(x0, z1), vec2(x0, left_from)], 0.12, &left),
            ([vec2(x1, z1), vec2(x0, z1)], 0.12, &back),
        ];
        if open && level == 0 {
            let outer = sides.iter().flat_map(|(wall, _, openings)| opens_in(*wall, openings)).collect();
            let own = dice.fork(62);
            let plan = floorplan::house([x0, z0, x1, z1], [px0, px1], back_z, outer, Fill::Door(inner_door(&style, &own)), &own);
            let taste = Taste::new(&own, own.fork(2).range(0.25, 0.7), style.frame).with_stairs(floors > 1);
            kit.storey(&Storey { rooms: &plan.rooms, opens: &plan.opens, up: [base, top], wall: style.wall, shade, taste }, &own);
            // They stand beside the door.
            porch_seats(&mut kit.at(vec3(0.0, floor + 0.01, back_z), 0.0), [px0 + 0.6 * porch, px1 - 0.2], porch_deep, &own);
        } else {
            for ([from, to], thick, openings) in sides {
                kit.wall(&Wall { from, to, low: base, high: top, paint: style.wall, shade, thick }, openings);
            }
        }
        // What holds up the porch.
        let columns = if porch > 4.6 { 3 } else { 2 };
        for column in 0..columns {
            let x = px0 + 0.21 + (porch - 0.42) * column as f32 / (columns - 1) as f32;
            let inner = (porch_side < 0.0 && column + 1 == columns) || (porch_side > 0.0 && column == 0);
            if inner {
                continue;
            }
            let body = if accent { style.masonry } else { Masonry { body: style.wall, trim, foot: trim } };
            kit.pillar(vec3(x, base, z0 + 0.2), Vec2::splat(if accent { 0.2 } else { 0.16 }), high - 0.12, &body, 0.0);
        }
        kit.block_shaded(vec3(px0, top - 0.32, z0 + 0.03), vec3(px1, top, z0 + 0.35), trim, [0.7, 0.8], true);
        kit.ceiling([px0, z0, px1, back_z], top - 0.03, 0.3, style.soffit);
        if accent && level == 0 && kit.near() {
            // A field of carving beside the wing's windows.
            let wide = (wx1 - wx0).min(1.0) * 0.5;
            let x = wx0 + 0.12;
            if wx1 - wx0 > 3.4 {
                kit.panel(vec2(x, z0 - 0.02), vec2(x + wide, z0 - 0.02), base + 0.5, base + 2.4, style.masonry.trim);
            }
        }
        if !last {
            // The floor above, with a balcony over the porch and a strip of roof.
            kit.block_shaded(vec3(x0 - 0.06, top - 0.02, z0 - 0.06), vec3(x1 + 0.06, top + 0.14, z1 + 0.06), trim, [0.6, 0.8], false);
            kit.level([px0, z0, px1, back_z], top + 0.15, 0.55, style.floor);
            let rail = dice.fork(33).pick(&[Rail::Balusters, Rail::Bars, Rail::Wall, Rail::Balusters]);
            let paint = if rail == Rail::Bars { style.rail } else { trim };
            let y = top + 0.14;
            kit.railing(vec3(px0, y, z0 + 0.06), vec3(px1, y, z0 + 0.06), 0.95, paint, rail);
            let x = if porch_side < 0.0 { px0 + 0.06 } else { px1 - 0.06 };
            kit.railing(vec3(x, y, z0 + 0.06), vec3(x, y, back_z), 0.95, paint, rail);
            let mut strips = dice.fork(34);
            if strips.chance(0.6) && kit.sees(0.6) {
                // A strip of roof along the front keeps the sun off the windows.
                let reach = 0.85;
                let (a, b) = (vec3(wx0 - 0.15, top + 0.02, z0), vec3(wx1 + 0.15, top + 0.02, z0));
                kit.sheet([a, b], [a + vec3(0.0, -0.42, -reach), b + vec3(0.0, -0.42, -reach)], style.roof, style.soffit);
            }
            base = top + 0.14;
        }
    }
    let over = plan.range(0.75, 1.05);
    let middle = vec2(0.5 * (x0 + x1), 0.5 * (z0 + z1));
    let walls = vec2(0.5 * (x1 - x0), 0.5 * (z1 - z0));
    let ridge = kit.at(vec3(middle.x, 0.0, middle.y), 0.0).balinese_roof(walls + over, walls - 0.02, top, &mut dice.fork(40), &style);
    kit.hook(vec3(if porch_side < 0.0 { x1 } else { x0 } * 0.9, top - 0.25, z0 - 0.1));
    let _ = ridge;

    let mut extras = dice.fork(50);
    if extras.chance(0.75) {
        tank_on_a_stand(kit, vec3(extras.range(x0 + 1.0, x1 - 1.0), 0.0, (z1 + 1.1).min(depth - 0.9)), &mut extras);
    }
    for _ in 0..extras.below(3) {
        let x = extras.range(x0 + 0.8, x1 - 0.8);
        kit.cooler(vec3(x, floor + 2.35, z0 - 0.0));
    }
    // Every home has a shrine.
    if lot.width > 9.5 && !lot.inner {
        let side = -porch_side;
        kit.at(vec3(side * (half - 1.0), 0.0, 1.3), 0.0).shrine(&mut dice.fork(51), &style.masonry, 0.85, extras.chance(0.5));
    }
    if !lot.inner && extras.chance(0.3) {
        let x = extras.range(-0.3, 0.3) * lot.width;
        kit.rubbish(vec3(x, lot.rise(x), -0.28), &mut extras);
    }
    let mut green = dice.fork(52);
    kit.pots(vec3(px0 + 0.4, 0.0, z0 - 0.5), vec3(px1 - 0.4, 0.0, z0 - 0.5), 4, &mut green);
    garden_beside(kit, &mut green, [-half + 0.8, 0.9, half - 0.8, (z0 - 0.9).max(1.2)], [x0, z0, x1, z1], 2);
    garden_beside(kit, &mut green, [-half + 0.9, (z1 + 0.8).min(depth - 1.0), half - 0.9, depth - 0.7], [x0, z0, x1, z1], 3);
}

/// A tank for water behind a house, on a stand of steel that is higher than its eaves.
pub(crate) fn tank_on_a_stand(kit: &mut Kit<'_>, foot: Vec3, dice: &mut Dice) {
    let high = dice.range(3.2, 5.5);
    kit.firm_post(foot, [1.0, high]);
    if kit.sees(0.8) {
        let steel = Paint::new(look::PAINT, [92, 94, 96]).with([60, 0, 0]);
        for (x, z) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
            kit.beam(foot + vec3(x, 0.0, z), foot + vec3(x * 0.85, high, z * 0.85), 0.06, 0.06, steel);
        }
        kit.block_shaded(foot + vec3(-0.6, high, -0.6), foot + vec3(0.6, high + 0.06, 0.6), steel, [0.7, 1.0], true);
    }
    kit.water_tank(foot + Vec3::Y * (high + 0.06), dice);
}

/// What is in a wall whose outer face runs from one place to another, for the rooms behind it.
pub(crate) fn opens_in([from, to]: [Vec2; 2], openings: &[Opening]) -> Vec<Opens> {
    let (way, out) = ((to - from).normalize_or(Vec2::X), out_of(from, to));
    openings
        .iter()
        .map(|it| {
            // People do not climb over sills.
            let foot = if it.sill < 0.1 { 0.0 } else { it.sill };
            Opens { at: from + way * (it.left + 0.5 * it.width) - out * HALF, wide: it.width, up: [foot, it.sill + it.height], fill: it.fill }
        })
        .collect()
}

/// The same for four walls in the order of [`Kit::walls`].
fn opens_of([x0, z0, x1, z1]: Rect, openings: [&[Opening]; 4]) -> Vec<Opens> {
    let [a, b, c, d] = [vec2(x0, z0), vec2(x1, z0), vec2(x1, z1), vec2(x0, z1)];
    [[a, b], [b, c], [c, d], [d, a]].into_iter().zip(openings).flat_map(|(wall, openings)| opens_in(wall, openings)).collect()
}

/// The doors between rooms are plainer than the one to the street, and often white.
pub(crate) fn inner_door(style: &Style, dice: &Dice) -> Paint {
    let colour = dice.fork(63).pick(&[[222, 220, 212], [150, 108, 70], [118, 80, 52], [206, 196, 176]]);
    Paint { colour, age: 0.12, ..style.door }
}

/// How far the leaves of a plant reach, in metres. Those of trees do so high above the heads.
fn spread(asset: &str) -> f32 {
    match asset {
        "banana" => 1.7,
        "slim_tree" | "sapling" => 1.0,
        "taro" => 0.8,
        _ => 0.5,
    }
}

/// How far a place is from a rectangle.
fn away_from([x0, z0, x1, z1]: Rect, at: Vec2) -> f32 {
    (vec2(x0, z0) - at).max(at - vec2(x1, z1)).max(Vec2::ZERO).length()
}

/// Some plants in a free corner.
pub fn garden(kit: &mut Kit<'_>, dice: &mut Dice, area: Rect, count: usize) {
    garden_beside(kit, dice, area, [f32::MAX, f32::MAX, f32::MAX, f32::MAX], count);
}

/// The same beside a building that one walks into: no leaves grow through its walls.
pub fn garden_beside(kit: &mut Kit<'_>, dice: &mut Dice, [x0, z0, x1, z1]: Rect, walls: Rect, count: usize) {
    if x1 - x0 < 0.4 || z1 - z0 < 0.2 {
        return;
    }
    for _ in 0..count {
        let at = vec3(dice.range(x0, x1), -0.03, dice.range(z0, z1));
        let asset = dice.weigh(&[("banana", 1.2), ("sapling", 1.6), ("taro", 1.2), ("slim_tree", 0.7), ("coconut_palm", 0.5), ("calathea", 1.4), ("fern", 1.0)]);
        let scale = match asset {
            "slim_tree" => dice.range(0.35, 0.55),
            "coconut_palm" => dice.range(0.5, 0.8),
            _ => dice.range(0.7, 1.1),
        };
        let luck = dice.seed();
        let fits = away_from(walls, vec2(at.x, at.z)) > spread(asset) * scale;
        kit.plant(if fits { asset } else { "fern" }, at, if fits { scale } else { 0.75 }, luck);
    }
}

/// The wall to the street with a gate for people and one for a car. One of them stands `open` if the home does.
fn fence_and_gates(kit: &mut Kit<'_>, lot: &Lot, dice: &Dice, style: &Style, grand: bool, open: bool) {
    let mut plan = dice.fork(60);
    let half = 0.5 * lot.width;
    let masonry = &style.masonry;
    let front = 0.3;
    let high = plan.range(1.5, 1.95);
    kit.fence_in(lot, high - 0.05, masonry);
    if lot.inner {
        // Alleys are too narrow for cars.
        let gate = plan.range(-0.25, 0.25) * lot.width;
        kit.compound_wall(vec2(-half + 0.1, front), vec2(gate - 0.75, front), high, masonry, false);
        kit.compound_wall(vec2(gate + 0.75, front), vec2(half - 0.1, front), high, masonry, false);
        kit.yard_gates([gate - 0.75, gate + 0.75], front, high - 0.1, style.rail, &mut plan, open.then_some(1.0));
        kit.ramp(lot, gate - 0.7, gate + 0.7);
        return;
    }
    let side = plan.sign();
    let wide = plan.range(2.7, 3.2);
    let (a, b) = if side < 0.0 { (-half + 0.45, -half + 0.45 + wide) } else { (half - 0.45 - wide, half - 0.45) };
    // The rest of the front, with a gate for people if there is room for one.
    let (from, to) = if side < 0.0 { (b + 0.3, half - 0.1) } else { (-half + 0.1, a - 0.3) };
    let small = 0.5 * (from + to) + plan.range(-0.15, 0.15) * (to - from);
    for x in [a - 0.18, b + 0.18] {
        kit.pillar(vec3(x, 0.0, front), Vec2::splat(0.2), high + 0.35, masonry, if grand { 0.55 } else { 0.0 });
    }
    let small_gate = grand && to - from > 4.6;
    kit.yard_gates([a, b], front, high, style.rail, &mut plan, (open && !small_gate).then_some(-side));
    kit.ramp(lot, a, b);
    if small_gate {
        kit.compound_wall(vec2(from, front), vec2(small - 1.35, front), high, masonry, true);
        kit.compound_wall(vec2(small + 1.35, front), vec2(to, front), high, masonry, true);
        let cover = if plan.chance(0.4) { GateRoof::Stone } else { GateRoof::Covered(style.roof, style.ridge, style.crown) };
        kit.at(vec3(small, 0.0, front), 0.0).house_gate(&mut plan, masonry, style.door, cover, open);
        kit.ramp(lot, small - 0.7, small + 0.7);
    } else {
        kit.compound_wall(vec2(from, front), vec2(to, front), high, masonry, plan.chance(0.6));
    }
}

/// White walls, arches, flat roofs, wood and water.
pub fn villa(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    let mut plan = dice.fork(2);
    let (half, depth) = (0.5 * lot.width, lot.depth);
    let mut style = Style::new(&dice.fork(1), &lot.manner, false);
    let white = plan.pick(&[[213, 208, 198], [211, 201, 185], [207, 195, 178], [199, 195, 188]]);
    style.age *= 0.5;
    style.wall = Paint::new(look::PLASTER, white).aged(style.age);
    let stone = plan.weigh(&[
        (Paint::new(look::ROCK, [92, 88, 84]), 2.0),
        (Paint::new(look::STONE, [186, 176, 156]), 2.0),
        (Paint::new(look::PARAS, [150, 146, 136]), 1.5),
        (Paint::new(look::WOOD, [138, 96, 60]), 1.5),
    ]);
    // Some have one large roof of thatch or shingles, which reaches out over a deck on posts of timber.
    let lodge = dice.fork(14).chance(0.45);
    let arched = plan.chance(0.62) && !lodge;
    if lodge {
        style.wall = plan.weigh(&[(style.wall, 2.0), (Paint::new(look::STONE, [188, 174, 146]).aged(0.3), 1.6), (Paint::new(look::ROCK, [128, 118, 104]).aged(0.3), 1.0)]);
    }
    kit.yard(lot, Paint::new(look::PAVERS, [146, 138, 123]).aged(0.2));
    // A high plain wall to the street with a door of wood in it.
    let high = plan.range(2.2, 2.7);
    let plain = Masonry { body: style.wall, trim: style.wall.shaded(0.94), foot: stone };
    kit.fence_in(lot, high - 0.2, &plain);
    let car = plan.sign();
    let wide = 2.9;
    let front = 0.3;
    let (a, b) = if car < 0.0 { (-half + 0.3, -half + 0.3 + wide) } else { (half - 0.3 - wide, half - 0.3) };
    let (from, to) = if car < 0.0 { (b, half - 0.1) } else { (-half + 0.1, a) };
    let long = to - from;
    let open = stands_open(lot);
    let gate = Opening::new(0.5 * long, 1.25, 0.0, 2.15, Fill::Door(style.door)).arched(if arched && !open { 0.6 } else { 0.0 });
    let wall = Wall { from: vec2(from, front - 0.12), to: vec2(to, front - 0.12), low: 0.0, high, paint: style.wall, shade: Shade { ground: Some(0.0), eaves: None }, thick: 0.13 };
    let behind = Wall { from: wall.to + vec2(0.0, 0.24), to: wall.from + vec2(0.0, 0.24), ..wall };
    if open {
        for wall in [wall, behind] {
            kit.wall_with_a_way(&wall, gate);
        }
        kit.hang_two(vec3(from + 0.5 * long, 0.02, front), 0.6, 2.13, Door::new(Make::Wood, style.door), 0.0);
    } else {
        kit.wall(&wall, &[gate]);
        kit.wall(&behind, &[]);
    }
    kit.level([from, front - 0.12, to, front + 0.12], high, 1.0, style.wall.shaded(0.95));
    kit.block(vec3(from, lot.rise(from).min(lot.rise(to)) - 0.4, front - 0.12), vec3(to, 0.02, front + 0.12), stone);
    kit.car_gate(a, b, front, high - 0.15, Paint::new(look::PAINT, [60, 56, 54]), &mut plan);
    kit.ramp(lot, a, b);
    let door = from + 0.5 * long;
    kit.ramp(lot, door - 0.65, door + 0.65);
    // Stone beside the door.
    let side = if plan.chance(0.5) { [from + 0.2, door - 0.8] } else { [door + 0.8, to - 0.2] };
    if side[1] - side[0] > 0.6 && kit.near() {
        kit.block(vec3(side[0], 0.0, front - 0.16), vec3(side[1], high - 0.02, front - 0.11), stone);
    }

    // Two boxes, one on top of the other and moved to the side.
    let setback = plan.range(3.4, 5.2);
    let deep = (depth - setback - plan.range(4.5, 6.5)).clamp(6.0, 11.0);
    let (z0, z1) = (setback, setback + deep);
    let shift = plan.sign();
    let main = plan.range(0.62, 0.78) * lot.width;
    let (x0, x1) = if shift < 0.0 { (-half + 0.8, -half + 0.8 + main) } else { (half - 0.8 - main, half - 0.8) };
    let (floor, first, second) = (0.25, plan.range(3.1, 3.5), plan.range(3.0, 3.3));
    let top = floor + first;
    kit.block(vec3(x0 - 0.1, -0.5, z0 - 0.1), vec3(x1 + 0.1, floor, z1 + 0.1), stone);
    let glass = |count| Fill::GlassDoor { frame: style.frame, panes: count };
    let shade = Shade { ground: Some(floor), eaves: lodge.then_some(top) };
    let count = (main / 2.7).round().max(2.0) as usize;
    let arches: Vec<Opening> = (0..count)
        .map(|it| {
            let middle = (it as f32 + 0.5) * main / count as f32;
            if arched {
                Opening::new(middle, 1.75, 0.02, 2.6, glass(2)).arched(0.85)
            } else {
                Opening::new(middle, 2.05, 0.02, 2.4, glass(2))
            }
        })
        .collect();
    let small = |at: f32| Opening::new(at, 0.7, 1.3, 0.9, Fill::Window { frame: style.frame, panes: [1, 1] }).arched(if arched { 0.35 } else { 0.0 });
    let two = lot.manner.floors > 1.4 && plan.chance(0.75) && !lodge;
    let sides = [small(0.3 * deep), small(0.7 * deep)];
    let outline = [x0, z0, x1, z1];
    if open {
        // Of the doors of glass one is open on either side, and the others are as good as windows.
        let own = dice.fork(62);
        let front = own.fork(1).below(count);
        let doors = |ajar: usize| -> Vec<Opening> {
            let door = |(index, it): (usize, &Opening)| Opening { arch: 0.0, sill: 0.0, fill: if index == ajar { it.fill } else { Fill::Window { frame: style.frame, panes: [2, 1] } }, ..*it };
            arches.iter().enumerate().map(door).collect()
        };
        let sides = sides.map(|it| Opening { arch: 0.0, ..it });
        // Seen from behind they are counted from the other side.
        let outer = opens_of(outline, [&doors(front), &sides, &doors(count - 1 - front), &sides]);
        let plan = floorplan::villa(outline, count, outer, Fill::Door(inner_door(&style, &own)), &own);
        let taste = Taste::new(&own, 1.0, style.frame).with_stairs(two);
        kit.storey(&Storey { rooms: &plan.rooms, opens: &plan.opens, up: [floor, top], wall: style.wall, shade, taste }, &own);
    } else {
        kit.walls(outline, [floor, top], style.wall, shade, [&arches, &sides, &arches, &sides]);
    }
    kit.hook(vec3(if shift < 0.0 { x0 } else { x1 }, top - 0.2, z0));
    if lodge {
        large_roof(kit, outline, floor, top, &style, &mut dice.fork(15));
    } else {
        kit.flat([x0 - 0.05, z0 - 0.05, x1 + 0.05, z1 + 0.05], top + 0.16, 0.3, Paint::new(look::PAVERS, [186, 180, 168]), style.wall);
    }
    if two {
        let share = plan.range(0.55, 0.8);
        let upper = main * share;
        let (u0, u1) = if shift < 0.0 { (x0 + main - upper + 0.6, x0 + main + 0.6) } else { (x1 - main - 0.6, x1 - main - 0.6 + upper) };
        let (v0, v1) = (z0 - plan.range(0.4, 1.0), z1 - plan.range(1.0, 2.4));
        let low = top + 0.16;
        let above = low + second;
        let span = u1 - u0;
        let count = (span / 2.4).round().max(1.0) as usize;
        let windows: Vec<Opening> = (0..count)
            .map(|it| {
                let at = (it as f32 + 0.5) * span / count as f32;
                if arched {
                    Opening::new(at, 1.2, 0.25, 2.2, glass(1)).arched(0.6)
                } else {
                    Opening::new(at, 1.7, 0.4, 2.0, Fill::Window { frame: style.frame, panes: [2, 1] })
                }
            })
            .collect();
        let sides = [small(0.5 * (v1 - v0))];
        kit.block_shaded(vec3(u0, low - 0.18, v0), vec3(u1, low, v1), style.wall, [0.5, 0.7], true);
        kit.walls([u0, v0, u1, v1], [low, above], style.wall, Shade::default(), [&windows, &sides, &windows, &sides]);
        kit.flat([u0 - 0.05, v0 - 0.05, u1 + 0.05, v1 + 0.05], above + 0.02, 0.35, Paint::new(look::CONCRETE, [170, 166, 158]), style.wall);
        if plan.chance(0.6) {
            let mut tank = dice.fork(7);
            kit.water_tank(vec3(0.5 * (u0 + u1), above + 0.05, v1 - 1.0), &mut tank);
        }
        if kit.sees(0.3) && !arched {
            // A screen of upright slats beside the windows.
            let wood = Paint::new(look::WOOD, [146, 104, 66]);
            let from = if shift < 0.0 { u1 - 1.5 } else { u0 + 0.1 };
            let slats = if kit.near() { 12 } else { 5 };
            for slat in 0..slats {
                let x = from + 1.4 * slat as f32 / slats as f32;
                let thick = if kit.near() { 0.05 } else { 0.14 };
                kit.beam(vec3(x, low + 0.02, v0 - 0.08), vec3(x, above, v0 - 0.08), thick, 0.07, wood);
            }
        }
    }

    // A pool behind the house, with a deck of wood and a thatched pavilion.
    let (p0, p1) = (z1 + 1.0, (depth - 1.0).min(z1 + 4.6));
    if p1 - p0 > 1.8 {
        let (q0, q1) = (-half + 1.0, half - 4.4);
        let rim = Paint::new(look::STONE, [196, 188, 170]);
        kit.level([q0 - 0.35, p0 - 0.35, q1 + 0.35, p1 + 0.35], 0.03, 0.95, rim);
        kit.level([q0, p0, q1, p1], 0.045, 1.0, Paint::new(look::WATER, [64, 160, 168]));
        let deck = Paint::new(look::WOOD, [150, 108, 70]);
        kit.level([q1 + 0.35, p0 - 0.35, half - 0.4, p1 + 0.35], 0.04, 0.95, deck);
        let mut rest = dice.fork(9);
        let mut small = style;
        small.roof = Paint::new(look::THATCH, [128, 110, 82]).aged(0.4);
        small.ridge = small.roof.shaded(0.8);
        if p1 - p0 > 2.6 {
            kit.at(vec3(half - 2.0, 0.0, 0.5 * (p0 + p1)), FRAC_PI_2).open_pavilion(&mut rest, vec2(2.5, 2.3), &small, false);
        }
    }
    let mut green = dice.fork(12);
    kit.pots(vec3(x0 + 0.5, 0.0, z0 - 0.6), vec3(x1 - 0.5, 0.0, z0 - 0.6), 5, &mut green);
    garden_beside(kit, &mut green, [-half + 0.8, 1.0, half - 0.8, z0 - 1.2], outline, 4);
    garden_beside(kit, &mut green, [-half + 0.7, depth - 1.0, half - 0.7, depth - 0.5], outline, 3);
    if plan.chance(0.6) {
        let side = -shift * (half - 1.1);
        kit.at(vec3(side, 0.0, z1 - 1.0), 0.0).shrine(&mut dice.fork(13), &Masonry { body: stone, trim: Paint::new(look::PARAS, [150, 146, 136]), foot: stone }, 0.8, false);
    }
}

/// One steep roof over a whole house, far out over the decks before and behind it, where it stands on posts of timber.
fn large_roof(kit: &mut Kit<'_>, [x0, z0, x1, z1]: Rect, floor: f32, top: f32, style: &Style, dice: &mut Dice) {
    let deck = dice.range(1.7, 2.3);
    let timber = Paint::new(look::WOOD, dice.pick(&[[126, 84, 52], [104, 70, 46], [146, 108, 72]])).aged(0.3);
    let thatched = dice.chance(0.6);
    let cover = if thatched { Paint::new(look::THATCH, dice.pick(&[[132, 114, 84], [112, 98, 76]])).aged(0.45) } else { Paint::new(look::FINE_TILES, dice.pick(&[[104, 82, 64], [92, 84, 76], [120, 86, 62]])).aged(0.5) };
    for (from, to) in [(z0 - deck, z0 - 0.1), (z1 + 0.1, z1 + deck)] {
        kit.block(vec3(x0 - 0.1, -0.3, from), vec3(x1 + 0.1, floor - 0.02, to), timber.shaded(1.1));
    }
    let posts = ((x1 - x0) / 2.9).round().max(2.0) as usize;
    let eaves = top - 0.08;
    for z in [z0 - deck + 0.25, z1 + deck - 0.25] {
        for post in 0..=posts {
            kit.post(vec3(x0 + 0.1 + (x1 - x0 - 0.2) * post as f32 / posts as f32, floor - 0.02, z), vec3(0.17, eaves - floor, 0.17), timber);
        }
        kit.beam(vec3(x0, eaves - 0.1, z), vec3(x1, eaves - 0.1, z), 0.14, 0.2, timber);
    }
    let walls = vec2(0.5 * (x1 - x0), 0.5 * (z1 - z0));
    let half = walls + vec2(0.75, deck + 0.35);
    let roof = Roof {
        middle: vec2(0.5 * (x0 + x1), 0.5 * (z0 + z1)),
        half,
        eaves,
        rise: half.min_element() * dice.range(0.72, 0.95),
        cover,
        thick: if thatched { 0.26 } else { 0.06 },
        under: Under::Soffit(walls, Paint::new(look::BAMBOO, [176, 146, 100])),
        board: timber,
        ridge: if thatched { cover.shaded(0.8) } else { Paint::new(look::PLASTER, cover.shaded(0.85).colour).aged(0.4) },
        crown: Some(Crown { paint: style.crown, finial: 0.5, horns: 0.0 }),
    };
    kit.hip(&roof);
}

/// A small home of one floor under a simple roof.
pub(crate) fn cottage(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    let mut plan = dice.fork(2);
    let mut style = Style::new(&dice.fork(1), &lot.manner, plan.chance(0.4));
    if plan.chance(0.35) {
        style.roof = Style::iron(&mut plan);
        style.ridge = Paint { look: look::PAINT, ..style.roof.shaded(0.85) };
    }
    let (half, depth) = (0.5 * lot.width, lot.depth);
    kit.yard(lot, style.yard);
    let gap = plan.range(0.45, 0.9);
    let (x0, x1) = (-half + gap, half - gap);
    let z0 = plan.range(2.2, 3.6).min(0.3 * depth);
    let deep = (depth - z0 - plan.range(1.4, 3.0)).clamp(4.6, 8.5);
    let z1 = z0 + deep;
    let porch = plan.range(1.2, 1.8);
    let floor = plan.range(0.15, 0.4);
    let top = floor + plan.range(2.6, 3.0);
    let open = stands_open(lot);
    if plan.chance(0.55) {
        fence_and_gates(kit, lot, &dice, &style, false, open);
    } else {
        kit.way_in(-1.5, 1.5);
        kit.gate_light(lot, -1.5, 1.5);
        kit.fence_in(lot, 1.3, &style.masonry);
    }
    kit.block(vec3(x0 - 0.05, -0.5, z0), vec3(x1 + 0.05, floor, z1), style.masonry.foot);
    kit.level([x0, z0, x1, z0 + porch], floor + 0.01, 0.6, style.floor);
    let shade = Shade { ground: Some(floor), eaves: Some(top) };
    let long = x1 - x0;
    let fill = Fill::Window { frame: style.frame, panes: [2, 2] };
    let spot = plan.pick(&[0.25, 0.5, 0.75]);
    let front: Vec<Opening> = [0.2, 0.5, 0.8]
        .into_iter()
        .filter(|at: &f32| (at - spot).abs() > 0.2)
        .map(|at| Opening::new(at * long, 1.0, 0.85, 1.2, fill))
        .chain([Opening::new(spot * long, 0.95, 0.0, 2.1, Fill::Door(style.door))])
        .collect();
    let deep_inside = z1 - z0 - porch;
    let side = [Opening::new(0.5 * deep_inside, 0.9, 1.0, 1.1, fill)];
    let outline = [x0, z0 + porch, x1, z1];
    let door = x0 + spot * long;
    if floor > 0.2 {
        kit.steps(door, 1.4, z0, [0.0, floor], style.floor);
    }
    if open {
        let own = dice.fork(62);
        let outer = opens_of(outline, [&front, &side, &[], &side]);
        let plan = floorplan::cottage(outline, door, outer, Fill::Door(inner_door(&style, &own)), &own);
        let taste = Taste::new(&own, own.fork(2).range(0.0, 0.3), style.frame);
        kit.storey(&Storey { rooms: &plan.rooms, opens: &plan.opens, up: [floor, top], wall: style.wall, shade, taste }, &own);
        // The longer piece of the porch beside the door is where one sits.
        let free = if spot > 0.5 { [x0 + 0.3, door - 0.9] } else { [door + 0.9, x1 - 0.3] };
        porch_seats(&mut kit.at(vec3(0.0, floor + 0.01, z0 + porch), 0.0), free, porch, &own);
    } else {
        kit.walls(outline, [floor, top], style.wall, shade, [&front, &side, &[], &side]);
    }
    let posts = (long / 2.6).round().max(1.0) as usize;
    for post in 0..=posts {
        let foot = vec3(x0 + 0.12 + (long - 0.24) * post as f32 / posts as f32, floor, z0 + 0.12);
        kit.firm_post(foot, [0.14, top - floor]);
        if kit.sees(0.3) {
            kit.post(foot, vec3(0.14, top - floor, 0.14), style.trim);
        }
    }
    let middle = vec2(0.0, 0.5 * (z0 + z1));
    let walls = vec2(0.5 * long, 0.5 * (z1 - z0));
    let roof = Roof {
        middle,
        half: walls + 0.6,
        eaves: top,
        rise: (walls.min_element() + 0.6) * plan.range(0.5, 0.75),
        cover: style.roof,
        thick: 0.05,
        under: Under::Soffit(walls, style.soffit),
        board: style.board,
        ridge: style.ridge,
        crown: None,
    };
    if plan.chance(0.55) && walls.x > walls.y * 0.8 {
        kit.gable(&roof, style.wall);
    } else {
        kit.hip(&roof);
    }
    kit.hook(vec3(x1 - 0.3, top - 0.15, z0));
    let mut green = dice.fork(5);
    if plan.chance(0.5) {
        kit.at(vec3(half - 0.9, 0.0, 1.1), 0.0).shrine(&mut dice.fork(6), &style.masonry, 0.72, false);
    }
    kit.pots(vec3(x0, 0.0, z0 - 0.4), vec3(x1, 0.0, z0 - 0.4), 3, &mut green);
    garden_beside(kit, &mut green, [-half + 0.7, 0.8, half - 0.7, z0 - 0.6], outline, 2);
    garden_beside(kit, &mut green, [-half + 0.7, z1 + 0.5, half - 0.7, depth - 0.6], outline, 3);
}

/// Four rusty rods that stick out of the top of a column, for the floor that will come one day.
pub(crate) fn steel_of_a_column(kit: &mut Kit<'_>, top: Vec3, dice: &mut Dice) {
    if !kit.near() {
        return;
    }
    let steel = Paint::new(look::PAINT, [104, 62, 42]).with([30, 0, 0]);
    let mut kit = kit.little();
    for (dx, dz) in [(-0.08, -0.08), (0.08, -0.08), (0.08, 0.08), (-0.08, 0.08)] {
        let rod = top + vec3(dx, -0.05, dz);
        kit.beam(rod, rod + vec3(dice.range(-0.08, 0.08), dice.range(0.5, 0.95), dice.range(-0.08, 0.08)), 0.018, 0.018, steel);
    }
}

/// A building of bare concrete that waits for more money: columns with their
/// steel sticking out at the top, floors, walls of grey blocks here and there,
/// and poles of bamboo that hold up what was poured last.
pub fn unfinished(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    let mut plan = dice.fork(1);
    let (half, depth) = (0.5 * lot.width, lot.depth);
    kit.yard(lot, Paint::new(look::EARTH, [122, 104, 82]).aged(0.5));
    let concrete = Paint::new(look::CONCRETE, [168, 166, 160]).aged(0.35);
    let blocks = Paint::new(look::BRICK, [152, 152, 148]).aged(0.35);
    let bamboo = Paint::new(look::BAMBOO, [170, 146, 96]);
    let (x0, x1) = (-half + 0.5, half - 0.5);
    let z0 = plan.range(0.9, 2.2);
    let z1 = (z0 + plan.range(7.0, 11.0)).min(depth - 1.0);
    let across = ((x1 - x0) / 3.8).round().max(1.0) as usize;
    let along = ((z1 - z0) / 3.8).round().max(1.0) as usize;
    let floors = 1 + plan.below(lot.manner.floors.round().clamp(1.0, 3.0) as usize);
    let high = 3.2;
    let x = |step: usize| x0 + (x1 - x0) * step as f32 / across as f32;
    let z = |step: usize| z0 + (z1 - z0) * step as f32 / along as f32;
    let top = floors as f32 * high;
    for column in 0..=across {
        for row in 0..=along {
            let foot = vec3(x(column), -0.4, z(row));
            let tall = top + 0.4 + if plan.chance(0.6) { 0.0 } else { plan.range(0.4, 1.3) };
            kit.block(foot - vec3(0.15, 0.0, 0.15), foot + vec3(0.15, tall, 0.15), concrete);
            steel_of_a_column(kit, foot + Vec3::Y * tall, &mut dice.fork(80 + (10 * column + row) as u32));
        }
    }
    for floor in 1..=floors {
        let level = floor as f32 * high;
        kit.block_shaded(vec3(x0 - 0.35, level - 0.16, z0 - 0.35), vec3(x1 + 0.35, level, z1 + 0.35), concrete, [0.6, 0.9], true);
        // Beams under it, along both ways.
        if kit.sees(0.3) {
            for row in 0..=along {
                kit.block_shaded(vec3(x0, level - 0.45, z(row) - 0.1), vec3(x1, level - 0.16, z(row) + 0.1), concrete, [0.45, 0.5], true);
            }
        }
        // Walls, as far as the blocks lasted.
        let base = level - high;
        let mut wall = |kit: &mut Kit<'_>, from: Vec2, to: Vec2| {
            if !plan.chance(if floor == 1 { 0.62 } else { 0.4 }) {
                return;
            }
            let tall = if plan.chance(0.6) { high - 0.45 } else { plan.range(0.8, 2.2) };
            let out = crate::mesh::out_of(from, to) * 0.06;
            kit.upright(from + out, to + out, base, base + tall, [0.55, 0.8], blocks);
            kit.upright(to - out, from - out, base, base + tall, [0.35, 0.5], blocks);
        };
        for step in 0..across {
            wall(kit, vec2(x(step), z0), vec2(x(step + 1), z0));
            wall(kit, vec2(x(step + 1), z1), vec2(x(step), z1));
        }
        for step in 0..along {
            wall(kit, vec2(x1, z(step)), vec2(x1, z(step + 1)));
            wall(kit, vec2(x0, z(step + 1)), vec2(x0, z(step)));
        }
    }
    // Bamboo in front of it, and under the floor that was poured last.
    let mut props = dice.fork(2);
    let pole = |kit: &mut Kit<'_>, foot: Vec3, up: Vec3| {
        kit.firm_post(foot, [0.1, up.y]);
        if kit.near() {
            kit.little().tube(&[foot, foot + up], &[0.04], 5, bamboo);
        }
    };
    for column in 0..across * 3 {
        for row in 0..2 {
            let foot = vec3(x0 + (x1 - x0) * (column as f32 + 0.5) / (across * 3) as f32, top - high, z0 + 0.7 + 1.4 * row as f32);
            pole(kit, foot, vec3(props.range(-0.1, 0.1), high - 0.16, props.range(-0.1, 0.1)));
        }
    }
    for column in 0..=across * 2 {
        let foot = vec3(x0 + (x1 - x0) * column as f32 / (across * 2) as f32, -0.1, z0 - 0.75);
        pole(kit, foot, vec3(props.range(-0.05, 0.05), top + 1.0, 0.0));
    }
    if kit.near() {
        let mut kit = kit.little();
        for level in 1..=(top / 1.7) as usize {
            let y = 1.7 * level as f32;
            kit.tube(&[vec3(x0 - 0.5, y, z0 - 0.75), vec3(x1 + 0.5, y + 0.05, z0 - 0.75)], &[0.04], 5, bamboo);
        }
    }
    kit.hook(vec3(x1, top - 0.5, z0));
}
