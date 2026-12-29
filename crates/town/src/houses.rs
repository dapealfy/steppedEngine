//! Houses of today, in the ways that people build them: boxes of plaster, stone and slats with a roof for the car, gables
//! as they stand side by side in the estates, two floors of balconies on columns, low ones behind a veranda, and those
//! that wait under bare columns for the money for another floor. The one with horns on its roof and a porch at its corner
//! is in home.rs, and so are the other homes. Which of them stands on a lot is dealt out like cards, so that neighbours
//! hardly ever have the same.

use std::f32::consts::FRAC_PI_2;

use glam::{Vec2, Vec3, vec2, vec3};

use crate::dice::Dice;
use crate::facade::{Dress, Face, Front, painted, panels, upper};
use crate::floorplan;
use crate::furniture::{Taste, porch_seats};
use crate::home::{self, garden_beside, inner_door, opens_in};
use crate::layout::Lot;
use crate::mesh::{Kit, Paint, cladding, look};
use crate::parts::{Fill, Opening, Rail, Shade, Wall};
use crate::roof::{Crown, Roof, Under};
use crate::rooms::{Rect, Storey, stands_open};
use crate::signs::six;
use crate::style::Style;

/// The ways to build a house.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    /// A porch at its corner, and horns on its roof.
    Porch,
    /// Boxes with flat roofs.
    Boxes,
    Gabled,
    /// Two floors, the upper one with a balcony over the whole front.
    Balconies,
    Veranda,
    /// The next floor has been begun.
    Growing,
}

use Form::{Balconies, Boxes, Gabled, Growing, Porch, Veranda};

fn form(lot: &Lot, forms: [Form; 6]) -> Form {
    // Nobody counts the lots at an alley.
    six(if lot.inner { Dice::new(lot.seed).fork(70).below(12) as u32 } else { lot.hand }, forms)
}

pub fn house(kit: &mut Kit<'_>, lot: &Lot) {
    // Where people keep to the old ways, every third one is as it always was.
    let forms = if lot.manner.tradition > 0.6 { [Porch, Gabled, Veranda, Porch, Growing, Balconies] } else { [Boxes, Gabled, Porch, Balconies, Growing, Veranda] };
    match form(lot, forms) {
        Porch => home::porch_house(kit, lot),
        other => Site::new(lot).build(kit, other),
    }
}

pub fn cottage(kit: &mut Kit<'_>, lot: &Lot) {
    match form(lot, [Porch, Gabled, Growing, Boxes, Veranda, Balconies]) {
        Porch => home::cottage(kit, lot),
        other => Site::new(lot).build(kit, other),
    }
}

/// How far behind the front of the lot the fence stands.
const FRONT: f32 = 0.3;
/// How long a car is with some room around it.
const CAR: f32 = 5.0;

/// A lot, and what was decided about it before anything is built.
struct Site<'a> {
    lot: &'a Lot,
    dice: Dice,
    style: Style,
    half: f32,
    /// Whether one can walk in.
    open: bool,
    /// On which side the car stands: -1 left, 1 right.
    side: f32,
    /// From where to where its gate reaches.
    gate: [f32; 2],
}

/// The ground floor of a house. The room behind the front door reaches from `hall[0]` to `hall[1]` along its front, and
/// its wall stands back at `behind`. The rest of the front is where the outline begins.
struct Plan {
    outline: Rect,
    hall: [f32; 2],
    behind: f32,
    up: [f32; 2],
    /// Where the front door is along x.
    door: f32,
}

/// What is in the walls of a floor: beside the hall and before it, and on the right, at the back and on the left.
struct Holes {
    wing: Vec<Opening>,
    hall: Vec<Opening>,
    right: Vec<Opening>,
    back: Vec<Opening>,
    left: Vec<Opening>,
}

/// What stands between a house and the street.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fence {
    /// Brick and carved stone.
    Carved,
    /// Bars of steel between pillars, on a low wall.
    Bars,
    /// Slats between pillars.
    Slats,
    /// Blocks that let the wind through.
    Blocks,
    /// A plain wall with a field of stone.
    Plain,
}

/// Windows of the same size with equal gaps, in a wall that is so long.
fn row(long: f32, [wide, tall]: [f32; 2], sill: f32, fill: Fill, dice: &mut Dice) -> Vec<Opening> {
    let count = (long / (wide + dice.range(1.0, 1.9))).floor() as usize;
    (0..count).map(|it| Opening::new((it as f32 + 0.5) * long / count as f32, wide, sill, tall, fill)).collect()
}

/// Concrete as it was poured.
fn concrete(age: f32) -> Paint {
    Paint::new(look::CONCRETE, [144, 140, 132]).aged(age)
}

impl<'a> Site<'a> {
    fn new(lot: &'a Lot) -> Self {
        let dice = Dice::new(lot.seed);
        let mut plan = dice.fork(71);
        let half = 0.5 * lot.width;
        let side = plan.sign();
        let gate = if lot.inner {
            let middle = plan.range(-0.25, 0.25) * lot.width;
            [middle - 0.75, middle + 0.75]
        } else {
            let (wide, edge) = (plan.range(3.0, 3.5).min(0.4 * lot.width), half - 0.42);
            if side > 0.0 { [edge - wide, edge] } else { [-edge, wide - edge] }
        };
        Self { lot, dice, style: Style::new(&dice.fork(1), &lot.manner, false), half, open: stands_open(lot), side, gate }
    }

    fn build(&self, kit: &mut Kit<'_>, form: Form) {
        match form {
            Boxes => self.boxes(kit),
            Gabled => self.gabled(kit),
            Balconies => self.balconies(kit),
            Veranda => self.veranda(kit),
            _ => self.growing(kit),
        }
    }

    fn floors(&self, plan: &mut Dice) -> usize {
        1 + usize::from(plan.chance((self.lot.manner.floors - 1.0) * 0.5))
    }

    /// Where the house begins: behind the car if there is a place for one.
    fn setback(&self, plan: &mut Dice) -> f32 {
        let (car, garden) = (plan.range(CAR + 0.45, CAR + 1.1), plan.range(1.8, 3.2));
        if !self.lot.inner && self.lot.depth > 15.5 { car.min(0.34 * self.lot.depth) } else { garden }
    }

    /// The land without the house: paving, a lawn beside the way of the car, and the fence with its gate.
    fn land(&self, kit: &mut Kit<'_>, front: f32, fence: Fence, dress: &Dress) {
        let mut plan = self.dice.fork(74);
        let (lot, half) = (self.lot, self.half);
        let paving = plan.weigh(&[
            (Paint::new(look::PAVERS, [126, 120, 110]).aged(0.4), 2.0),
            (Paint::new(look::CONCRETE, [122, 120, 115]).aged(0.4).with([4, 0, 0]), 2.4),
            (concrete(0.45), 1.4),
        ]);
        kit.yard(lot, paving);
        let [a, b] = self.gate;
        // The longer piece beside the gate.
        let garden = if half - b > a + half { [b + 0.35, half - 0.2] } else { [0.2 - half, a - 0.35] };
        if plan.chance(0.6) && garden[1] - garden[0] > 1.5 && front > 2.2 {
            kit.level([garden[0], FRONT + 0.2, garden[1], front - 0.9], 0.02, 0.92, Paint::new(look::LAWN, [104, 128, 66]));
            if kit.sees(0.12) {
                let kerb = concrete(0.4);
                let (z0, z1) = (FRONT + 0.2, front - 0.9);
                for [x0, z0, x1, z1] in [[garden[0], z1, garden[1], z1 + 0.09], [garden[0] - 0.09, z0, garden[0], z1 + 0.09], [garden[1], z0, garden[1] + 0.09, z1 + 0.09]] {
                    kit.little().block(vec3(x0, -0.05, z0), vec3(x1, 0.06, z1), kerb);
                }
            }
        }
        self.fence(kit, fence, dress);
    }

    fn fence(&self, kit: &mut Kit<'_>, kind: Fence, dress: &Dress) {
        let mut plan = self.dice.fork(72);
        let (lot, [a, b]) = (self.lot, self.gate);
        let high = plan.range(1.4, 1.95);
        let plaster = Paint { look: look::PLASTER, ..dress.wall };
        let around = if kind == Fence::Carved { self.style.masonry.body } else { plaster.shaded(0.94) };
        let (side, back) = (self.half - 0.08, lot.depth - 0.08);
        for (from, to) in [(vec2(side, 0.24), vec2(side, back)), (vec2(side, back), vec2(-side, back)), (vec2(-side, back), vec2(-side, 0.24))] {
            kit.railing(vec3(from.x, 0.0, from.y), vec3(to.x, 0.0, to.y), high, around, Rail::Wall);
        }
        let edge = self.half - 0.1;
        for [from, to] in [[-edge, a - 0.3], [b + 0.3, edge]] {
            if to - from > 0.25 {
                self.piece_of_fence(kit, kind, [from, to], high, dress, &mut plan.fork(5));
            }
        }
        for x in [a - 0.15, b + 0.15] {
            if kind == Fence::Carved {
                kit.pillar(vec3(x, 0.0, FRONT), Vec2::splat(0.19), high + 0.3, &self.style.masonry, 0.0);
            } else {
                self.pillar(kit, x, high + 0.12, dress);
            }
        }
        let paint = if plan.chance(0.6) { dress.rail } else { painted(plan.pick(&[[38, 38, 40], [92, 66, 46], [150, 152, 154], [226, 224, 218]]), 90) };
        kit.yard_gates([a, b], FRONT, high - 0.08, paint, &mut plan, self.open.then_some(self.toward()));
        kit.ramp(lot, a, b);
    }

    /// To which side of the gate the longer piece of the fence is. There people go in and out.
    fn toward(&self) -> f32 {
        if self.half - self.gate[1] > self.gate[0] + self.half { 1.0 } else { -1.0 }
    }

    /// A pillar of a fence, with a slab on its top.
    fn pillar(&self, kit: &mut Kit<'_>, x: f32, high: f32, dress: &Dress) {
        kit.block(vec3(x - 0.15, -0.5, FRONT - 0.15), vec3(x + 0.15, high, FRONT + 0.15), Paint { look: look::PLASTER, ..dress.wall });
        if kit.sees(0.12) {
            kit.block_shaded(vec3(x - 0.19, high, FRONT - 0.19), vec3(x + 0.19, high + 0.07, FRONT + 0.19), dress.trim, [0.8, 1.0], true);
        }
    }

    fn piece_of_fence(&self, kit: &mut Kit<'_>, kind: Fence, [from, to]: [f32; 2], high: f32, dress: &Dress, dice: &mut Dice) {
        let plaster = Paint { look: look::PLASTER, ..dress.wall };
        let stone = panels(dice.pick(&[[96, 95, 93], [142, 136, 126], [70, 70, 73], [176, 160, 136]]), dice.pick(&[[0.6, 0.15], [0.3, 0.1], [0.4, 0.4]]), 0.35);
        match kind {
            Fence::Carved => return kit.compound_wall(vec2(from, FRONT), vec2(to, FRONT), high, &self.style.masonry, true),
            Fence::Plain => {
                kit.block(vec3(from, -0.5, FRONT - 0.08), vec3(to, high, FRONT + 0.08), plaster);
                if kit.sees(0.25) {
                    kit.block_shaded(vec3(from, high, FRONT - 0.13), vec3(to, high + 0.06, FRONT + 0.13), dress.trim, [0.85, 1.0], true);
                    if to - from > 2.0 {
                        let (long, at) = ((to - from) * dice.range(0.25, 0.45), dice.range(0.15, 0.55));
                        let left = from + (to - from) * at;
                        kit.block_shaded(vec3(left, 0.0, FRONT - 0.115), vec3((left + long).min(to), high - 0.16, FRONT - 0.08), stone, [0.75, 0.95], false);
                    }
                }
                return;
            }
            _ => {}
        }
        // Whatever is between the pillars stands on a low wall.
        let low = dice.range(0.4, 0.62);
        let foot = if dice.chance(0.5) { stone } else { plaster.shaded(0.92) };
        kit.block(vec3(from, -0.5, FRONT - 0.09), vec3(to, low, FRONT + 0.09), foot);
        let blocks = Paint::new(look::CLADDING, dress.trim.colour).aged(0.3).with([cladding::BLOCKS, 20, dice.below(3) as u8]);
        let bays = ((to - from) / 2.6).round().max(1.0);
        let wide = (to - from) / bays;
        for bay in 0..bays as usize {
            let (p, q) = (from + wide * bay as f32, from + wide * (bay + 1) as f32);
            if bay > 0 {
                self.pillar(kit, p, high + 0.12, dress);
            }
            match kind {
                Fence::Bars => {
                    kit.railing(vec3(p, low, FRONT), vec3(q, low, FRONT), high - low, dress.rail, Rail::Bars);
                    kit.solid(vec3(p, low - 0.02, FRONT - 0.03), vec3(q, high, FRONT + 0.03), true);
                }
                Fence::Slats => kit.slats([p + 0.14, q - 0.14], [low + 0.04, high], FRONT, 12, if dress.skin.look == look::PAINT { dress.skin } else { dress.rail }),
                _ => {
                    for (a, b, z) in [(p, q, FRONT - 0.05), (q, p, FRONT + 0.05)] {
                        kit.upright(vec2(a, z), vec2(b, z), low, high, [0.85, 0.95], blocks);
                    }
                    kit.block_shaded(vec3(p, high, FRONT - 0.08), vec3(q, high + 0.06, FRONT + 0.08), plaster, [0.9, 1.0], false);
                }
            }
        }
    }

    /// Whoever has a car keeps it in front of the house, which begins at `until`. Often there is a roof over it, so high.
    fn carport(&self, kit: &mut Kit<'_>, until: f32, high: f32, covered: bool, dress: &Dress) {
        let mut plan = self.dice.fork(73);
        let [a, b] = [self.gate[0] - 0.1, self.gate[1] + 0.1];
        let middle = 0.5 * (a + b);
        if self.lot.inner {
            if self.open && until > 2.9 {
                kit.bay(vec3(self.gate[0] - 0.9, 0.0, until - 1.2));
            }
            return;
        }
        // The leaf of the gate for people swings in before its posts.
        let from = plan.range(0.75, 1.5).max(if self.open { 1.2 } else { 0.0 });
        let kind = plan.weigh(&[(0, 1.4), (1, 1.6), (2, 1.0), (3, 0.8)]);
        let steel = if plan.chance(0.6) { dress.rail } else { painted([150, 152, 154], 90) };
        let iron = Style::iron(&mut plan);
        let deep = until - from;
        if covered && deep > 1.6 {
            let posts = |kit: &mut Kit<'_>, wide: f32, paint: Paint, top: f32| {
                for foot in [a + 0.14, b - 0.14].map(|x| vec3(x, 0.0, from + 0.2)) {
                    kit.firm_post(foot, [wide, top]);
                    if kit.sees(wide) {
                        kit.post(foot, vec3(wide, top, wide), paint);
                    }
                }
            };
            match kind {
                // A slab of concrete.
                0 => {
                    kit.block_shaded(vec3(a, high, from), vec3(b, high + 0.17, until + 0.02), dress.trim, [0.5, 1.0], true);
                    posts(kit, 0.2, dress.trim, high);
                }
                // Sheets on a frame of steel.
                1 => {
                    kit.sheet([vec3(a, high + 0.34, until), vec3(b, high + 0.34, until)], [vec3(a, high, from), vec3(b, high, from)], iron, iron.shaded(0.65));
                    posts(kit, 0.08, steel, high);
                    if kit.sees(0.1) {
                        for x in [a + 0.14, middle, b - 0.14] {
                            kit.little().beam(vec3(x, high - 0.07, from + 0.05), vec3(x, high + 0.25, until), 0.06, 0.09, steel);
                        }
                        kit.little().beam(vec3(a + 0.1, high - 0.04, from + 0.2), vec3(b - 0.1, high - 0.04, from + 0.2), 0.06, 0.1, steel);
                    }
                }
                // Beams with the sky between them.
                2 => {
                    let timber = if plan.chance(0.5) { Paint { look: look::WOOD, ..self.style.wood } } else { steel };
                    posts(kit, 0.12, timber, high);
                    if kit.sees(0.15) {
                        for z in [from + 0.2, until - 0.1] {
                            kit.beam(vec3(a, high, z), vec3(b, high, z), 0.09, 0.16, timber);
                        }
                        let count = (deep / if kit.near() { 0.34 } else { 0.7 }) as usize;
                        for one in 0..=count {
                            let z = from + deep * one as f32 / count as f32;
                            kit.little().beam(vec3(a - 0.1, high + 0.12, z), vec3(b + 0.1, high + 0.12, z), 0.05, 0.11, timber);
                        }
                    }
                }
                _ => {}
            }
        }
        // The gate for cars is shut: whatever stands behind it has not been driven for long.
        if until > CAR + 0.4 && plan.chance(0.26) {
            // Beside the way of the people.
            let aside = if self.open { 0.28 * self.toward() } else { 0.0 };
            kit.covered_car(vec3(middle - aside, 0.0, until - 0.5 * CAR - 0.25), plan.range(-0.03, 0.03), &mut plan.fork(9));
        } else if self.open && until > 2.9 {
            kit.bay(vec3(middle, 0.0, until - 1.2));
        }
    }

    /// The walls of a floor, with rooms inside if it is the one at the ground and the home stands open.
    fn walls(&self, kit: &mut Kit<'_>, plan: &Plan, holes: &Holes, wall: Paint, frame: Paint, [ground, eaves]: [Option<f32>; 2], rooms: Option<([f32; 2], bool)>) {
        let [x0, z0, x1, z1] = plan.outline;
        let left = plan.hall[0] < x0 + 0.01;
        let wing = if left { [plan.hall[1], x1] } else { [x0, plan.hall[0]] };
        // Its sides begin where the front beside them does.
        let (from_left, from_right) = if left { (plan.behind, z0) } else { (z0, plan.behind) };
        let step = if left { [vec2(plan.hall[1], plan.behind), vec2(plan.hall[1], z0)] } else { [vec2(plan.hall[0], z0), vec2(plan.hall[0], plan.behind)] };
        let sides: [([Vec2; 2], f32, &[Opening]); 6] = [
            ([vec2(wing[0], z0), vec2(wing[1], z0)], 0.14, &holes.wing),
            ([vec2(plan.hall[0], plan.behind), vec2(plan.hall[1], plan.behind)], 0.14, &holes.hall),
            (step, 0.1, &[]),
            ([vec2(x1, from_right), vec2(x1, z1)], 0.12, &holes.right),
            ([vec2(x1, z1), vec2(x0, z1)], 0.12, &holes.back),
            ([vec2(x0, z1), vec2(x0, from_left)], 0.12, &holes.left),
        ];
        let shade = Shade { ground, eaves };
        let Some((rich, stairs)) = rooms.filter(|_| self.open) else {
            for ([from, to], thick, openings) in sides {
                kit.wall(&Wall { from, to, low: plan.up[0], high: plan.up[1], paint: wall, shade, thick }, openings);
            }
            return;
        };
        let outer = sides.iter().flat_map(|(wall, _, openings)| opens_in(*wall, openings)).collect();
        let own = self.dice.fork(62);
        let inner = Fill::Door(inner_door(&self.style, &own));
        let small = x1 - x0 < 7.8 || z1 - plan.behind < 5.4;
        let floor = if small && plan.behind < z0 + 0.01 { floorplan::cottage(plan.outline, plan.door, outer, inner, &own) } else { floorplan::house(plan.outline, plan.hall, plan.behind, outer, inner, &own) };
        let taste = Taste::new(&own, own.fork(2).range(rich[0], rich[1]), frame).with_stairs(stairs);
        kit.storey(&Storey { rooms: &floor.rooms, opens: &floor.opens, up: plan.up, wall, shade, taste }, &own);
    }

    /// Windows at the sides and at the back of a floor that is so long and so deep.
    fn around(&self, [long, deep]: [f32; 2], short: [f32; 2], size: [f32; 2], fill: Fill, dice: &mut Dice) -> [Vec<Opening>; 3] {
        let sill = 2.15 - size[1];
        [row(deep - short[0], size, sill, fill, dice), row(long, size, sill, fill, dice), row(deep - short[1], size, sill, fill, dice)]
    }

    /// A shrine in the corner away from the car, plants, a tank for water and a place for the cables: what every home has.
    fn things(&self, kit: &mut Kit<'_>, outline: Rect, hook: Vec3) {
        let mut plan = self.dice.fork(75);
        let [x0, z0, x1, z1] = outline;
        let (lot, half) = (self.lot, self.half);
        kit.hook(hook);
        if !lot.inner && lot.width > 9.0 && plan.chance(0.75) {
            kit.at(vec3(-self.side * (half - 0.95), 0.0, 1.25), 0.0).shrine(&mut self.dice.fork(51), &self.style.masonry, 0.82, plan.chance(0.5));
        }
        let mut green = self.dice.fork(52);
        // Whoever comes in walks past them.
        let free = if self.gate[0] + half > half - self.gate[1] { [0.8 - half, self.gate[0] - 0.8] } else { [self.gate[1] + 0.8, half - 0.8] };
        garden_beside(kit, &mut green, [free[0], 1.0, free[1], (z0 - 1.1).max(1.25)], outline, 3);
        garden_beside(kit, &mut green, [0.9 - half, (z1 + 0.8).min(lot.depth - 1.0), half - 0.9, lot.depth - 0.7], outline, 3);
        if free[1] - free[0] > 1.2 {
            let z = z0 - 0.45;
            kit.pots(vec3(free[0].max(x0 + 0.2), 0.0, z), vec3(free[1].min(x1 - 0.2), 0.0, z), 1 + plan.below(3), &mut green);
        }
        if !lot.inner && plan.chance(0.3) {
            let x = plan.range(-0.3, 0.3) * lot.width;
            kit.rubbish(vec3(x, lot.rise(x), -0.28), &mut plan);
        }
    }

    /// Boxes of plaster with flat roofs, one of them out over the car or over the garden, with slats, stone or concrete.
    fn boxes(&self, kit: &mut Kit<'_>) {
        let (lot, half, side) = (self.lot, self.half, self.side);
        let mut plan = self.dice.fork(2);
        let floors = self.floors(&mut plan);
        let face = plan.weigh(&[(Face::Slats, 1.4), (Face::Battens, 1.8), (Face::Slabs, 1.5), (Face::Panels, 0.7), (Face::Raw, 1.2), (Face::Screen, 0.9), (Face::Plain, 1.3), (Face::Glass, 0.5)]);
        let dress = self.dress(face);
        let front = self.setback(&mut plan);
        let gap = plan.range(0.4, 0.9);
        let [x0, x1] = [gap - half, half - gap];
        let deep = (lot.depth - front - plan.range(1.6, 3.4)).clamp(4.6, 11.5);
        let (z0, z1) = (front, front + deep);
        let long = x1 - x0;
        let floor = plan.range(0.14, 0.32);
        let top = floor + plan.range(2.95, 3.3);
        let share = plan.range(0.5, 0.57) * long;
        let hall = if side > 0.0 { [x1 - share, x1] } else { [x0, x0 + share] };
        // The door is at the inner end of the hall, clear of the car.
        let door = if side > 0.0 { hall[0] + 1.05 } else { hall[1] - 1.05 };
        let fences = [(Fence::Slats, 2.0), (Fence::Plain, 1.6), (Fence::Bars, 1.4), (Fence::Blocks, 0.7)];
        self.land(kit, front, plan.weigh(&fences), &dress);

        let stone = plan.weigh(&[
            (panels([92, 91, 90], [0.6, 0.15], 0.3), 2.0),
            (panels([168, 152, 128], [0.45, 0.15], 0.3), 1.4),
            (Paint::new(look::BRICK, [158, 92, 68]).aged(0.2), 1.0),
            (Paint::new(look::ROCK, [104, 100, 96]).aged(0.3), 0.8),
            (dress.skin, 1.0),
        ]);
        kit.block(vec3(x0 - 0.08, -0.5, z0 - 0.08), vec3(x1 + 0.08, floor, z1 + 0.08), dress.trim.shaded(0.85));
        let window = |wide: f32| Fill::Window { frame: dress.frame, panes: [(wide / 0.95).round().max(1.0) as u8, 1] };
        // Beside the hall a slab of stone rises above the roof, and next to it is the large window of a bedroom.
        let wing = long - share;
        let pier = if wing > 3.6 { plan.range(0.9, 1.4) } else { 0.0 };
        let wide = plan.range(1.5, 2.7).min(wing - pier - 0.75);
        let at = if side > 0.0 { pier + 0.5 * (wing - pier) } else { 0.5 * (wing - pier) };
        let [sill, tall] = plan.pick(&[[0.5, 1.75], [0.85, 1.4], [0.3, 2.05]]);
        let inward = |x: f32| x - hall[0];
        let beside = 0.5 * (inward(door) + if side > 0.0 { share } else { 0.0 }) + 0.35 * side;
        let small = plan.pick(&[[0.6, 1.3], [1.1, 1.0], [0.5, 1.6]]);
        let [right, back, left] = self.around([long, deep], [0.0; 2], small, window(small[0]), &mut plan);
        let holes = Holes {
            wing: vec![Opening::new(at, wide, sill, tall, window(wide))],
            hall: vec![Opening::new(inward(door), 1.1, 0.0, 2.3, Fill::Door(self.style.door)), Opening::new(beside, (share - 3.1).clamp(0.6, 1.7), 0.9, 1.35, window(1.2))],
            right,
            back,
            left,
        };
        let ground = Plan { outline: [x0, z0, x1, z1], hall, behind: z0, up: [floor, top], door };
        self.walls(kit, &ground, &holes, dress.wall, dress.frame, [Some(floor), None], Some(([0.45, 0.95], floors > 1)));
        let left_of_wing = if side > 0.0 { x0 } else { hall[1] };
        if plan.chance(0.7) {
            let ends = [left_of_wing + at - 0.5 * wide - 0.12, left_of_wing + at + 0.5 * wide + 0.12];
            kit.portal(ends, [floor + sill - 0.12, floor + sill + tall + 0.12], z0, [plan.range(0.25, 0.5), 0.11], dress.trim);
        }
        kit.steps(door, 1.7, z0 - 0.08, [0.0, floor], dress.trim.shaded(0.9));
        // A slab over the door.
        if kit.sees(0.5) {
            kit.block_shaded(vec3(door - 0.85, floor + 2.5, z0 - 0.9), vec3(door + 0.85, floor + 2.62, z0), dress.trim, [0.6, 1.0], true);
        }
        let pier_from = if side > 0.0 { x0 - 0.075 } else { x1 - pier + 0.075 };
        let mut highest = top + 0.45;
        let covered = plan.chance(0.75);
        let over = 0.17;
        if floors == 1 {
            if plan.chance(0.55) {
                // The roof is a slab that reaches out over the front, and a part of the house is higher.
                let reach = plan.range(0.6, 1.1);
                kit.block_shaded(vec3(x0 - 0.2, top, z0 - reach), vec3(x1 + 0.2, top + 0.24, z1 + 0.2), dress.trim, [0.55, 1.0], true);
                let share = plan.range(0.35, 0.5) * long;
                let [u0, u1] = if side > 0.0 { [x0 + 0.05, x0 + share] } else { [x1 - share, x1 - 0.05] };
                highest = top + plan.range(0.8, 1.15);
                kit.block_shaded(vec3(u0, top + 0.2, z0 + 0.02), vec3(u1, highest, z1 - 0.4), dress.wall, [0.85, 1.0], false);
            } else {
                kit.flat([x0 - 0.05, z0 - 0.05, x1 + 0.05, z1 + 0.05], top + 0.03, 0.42, concrete(0.4), dress.wall);
                if kit.sees(0.2) {
                    kit.block_shaded(vec3(x0 - 0.09, top + 0.36, z0 - 0.12), vec3(x1 + 0.09, top + 0.48, z0 + 0.12), dress.trim, [0.85, 1.0], true);
                }
            }
            self.carport(kit, z0, floor + 2.4, covered, &dress);
        } else {
            let low = top + over;
            kit.block_shaded(vec3(x0 - 0.06, top, z0 - 0.06), vec3(x1 + 0.06, low, z1 + 0.06), dress.trim, [0.6, 0.9], true);
            // The upper box stands out over the car, or over the garden on the other side.
            let above_the_car = plan.chance(0.5) && !lot.inner && front > CAR;
            let toward = if above_the_car { side } else { -side };
            let span = (plan.range(0.56, 0.78) * long).max(4.2).min(long);
            let [u0, u1] = if toward > 0.0 { [x1 - span, x1 + 0.03] } else { [x0 - 0.03, x0 + span] };
            let v0 = z0 - if above_the_car { plan.range(2.0, 2.8) } else { plan.range(0.35, 0.85) };
            let v1 = z1 - plan.range(0.0, 0.25) * deep;
            let high = plan.range(2.9, 3.2);
            kit.block_shaded(vec3(u0, low - 0.24, v0), vec3(u1, low, z0 + 0.05), dress.trim, [0.5, 0.85], true);
            let units = (span / 4.4).round().max(1.0) as usize;
            upper(kit, &Front { x: [u0, u1], z: v0, base: low, high, floors: 1, units, named: false }, &dress, &self.dice.fork(5));
            let mut windows = self.dice.fork(31);
            let lit = [row(v1 - v0, small, 1.0, window(small[0]), &mut windows), row(span, small, 1.0, window(small[0]), &mut windows), row(v1 - v0, small, 1.0, window(small[0]), &mut windows)];
            highest = low + high;
            for ((from, to), openings) in [(vec2(u1, v0), vec2(u1, v1)), (vec2(u1, v1), vec2(u0, v1)), (vec2(u0, v1), vec2(u0, v0))].into_iter().zip(&lit) {
                kit.wall(&Wall { from, to, low, high: highest, paint: dress.wall, shade: Shade::default(), thick: 0.12 }, openings);
            }
            kit.flat([u0 - 0.04, v0 - 0.04, u1 + 0.04, v1 + 0.04], highest + 0.03, 0.34, concrete(0.4), dress.wall);
            // One steps out onto the rest of the roof.
            let rest = if toward > 0.0 { [x0, u0] } else { [u1, x1] };
            if rest[1] - rest[0] > 0.9 {
                let rail = plan.pick(&[Rail::Bars, Rail::Bars, Rail::Bars, Rail::Wall]);
                let paint = if rail == Rail::Bars { dress.rail } else { dress.trim };
                kit.level([rest[0], z0, rest[1], z1], low + 0.012, 0.9, concrete(0.4));
                kit.railing(vec3(rest[0], low, z0), vec3(rest[1], low, z0), 0.95, paint, rail);
                let x = if toward > 0.0 { rest[0] } else { rest[1] };
                kit.railing(vec3(x, low, z0), vec3(x, low, z1), 0.95, paint, rail);
            }
            if above_the_car {
                for foot in [u0 + 0.2, u1 - 0.2].map(|x| vec3(x, -0.05, v0 + 0.25)) {
                    kit.firm_post(foot, [0.22, low - 0.18]);
                    if kit.sees(0.22) {
                        kit.post(foot, vec3(0.22, low - 0.18, 0.22), dress.trim);
                    }
                }
                self.carport(kit, z0, floor + 2.4, false, &dress);
            } else {
                self.carport(kit, z0, floor + 2.4, covered, &dress);
            }
        }
        if pier > 0.0 && kit.sees(0.5) {
            // Next to the higher box it ends below its roof.
            let tall = if floors == 1 { highest + 0.25 } else { top + over + 1.2 };
            kit.block(vec3(pier_from, 0.0, z0 - 0.2), vec3(pier_from + pier, tall, z0 + 0.25), stone);
        }
        let mut extras = self.dice.fork(50);
        if extras.chance(0.7) {
            kit.water_tank(vec3(extras.range(-0.2, 0.2) * long, if floors == 1 { top + 0.24 } else { highest }, z1 - 0.25 * deep - 1.0), &mut extras);
        }
        self.things(kit, [x0, z0, x1, z1], vec3(-side * (half - gap - 0.4), top - 0.3, z0 - 0.1));
    }

    /// One floor below a gable that looks at the street, or below a long roof with a smaller gable over the bedroom.
    fn gabled(&self, kit: &mut Kit<'_>) {
        let (lot, half, side) = (self.lot, self.half, self.side);
        let mut plan = self.dice.fork(2);
        let dress = self.dress(Face::Plain);
        let front = self.setback(&mut plan);
        let gap = plan.range(0.5, 1.0);
        let [x0, x1] = [gap - half, half - gap];
        let deep = (lot.depth - front - plan.range(1.8, 3.6)).clamp(4.4, 11.0);
        let (z0, z1) = (front, front + deep);
        let long = x1 - x0;
        let floor = plan.range(0.16, 0.4);
        let top = floor + plan.range(2.7, 3.1);
        let share = plan.range(0.52, 0.6) * long;
        let hall = if side > 0.0 { [x1 - share, x1] } else { [x0, x0 + share] };
        // With a gable over the bedroom, which stands further forward, there is a porch beside it.
        let crossed = long > 8.4 && deep > 7.4 && plan.chance(0.5);
        let porch = if crossed { plan.range(1.3, 1.9) } else { 0.0 };
        let behind = z0 + porch;
        let door = if side > 0.0 { hall[0] + 1.1 } else { hall[1] - 1.1 };
        let fences = [(Fence::Bars, 2.2), (Fence::Plain, 1.2), (Fence::Blocks, 1.2), (Fence::Carved, 0.4 + lot.manner.tradition)];
        self.land(kit, front, plan.weigh(&fences), &dress);
        let tiles = self.style.roof;
        let ridge = self.style.ridge;

        let stone = plan.weigh(&[(panels([112, 108, 104], [0.3, 0.12], 0.3), 1.6), (Paint::new(look::ROCK, [108, 104, 98]).aged(0.3), 1.2), (Paint::new(look::PLASTER, dress.accent.colour).aged(0.2), 1.6), (Paint::new(look::BRICK, [160, 94, 70]).aged(0.3), 1.0)]);
        kit.block(vec3(x0 - 0.08, -0.5, z0 - 0.08), vec3(x1 + 0.08, floor, z1 + 0.08), dress.trim.shaded(0.8));
        let panes = plan.pick(&[[2, 1], [2, 2], [3, 1], [3, 2]]);
        let window = Fill::Window { frame: dress.frame, panes };
        let wing = long - share;
        let (wide, tall) = (plan.range(1.3, 2.1).min(wing - 0.8), plan.range(1.2, 1.5));
        let inward = |x: f32| x - hall[0];
        let beside = 0.5 * (inward(door) + if side > 0.0 { share } else { 0.0 }) + 0.35 * side;
        let [right, back, left] = self.around([long, deep], if side > 0.0 { [porch, 0.0] } else { [0.0, porch] }, [0.9, 1.1], Fill::Window { frame: dress.frame, panes: [2, 1] }, &mut plan);
        let holes = Holes {
            wing: vec![Opening::new(0.5 * wing, wide, 0.85, tall, window)],
            hall: vec![Opening::new(inward(door), 1.0, 0.0, 2.2, Fill::Door(self.style.door)), Opening::new(beside, (share - 3.0).clamp(0.6, 1.5), 0.85, tall, window)],
            right,
            back,
            left,
        };
        let ground = Plan { outline: [x0, z0, x1, z1], hall, behind, up: [floor, top], door };
        self.walls(kit, &ground, &holes, dress.wall, dress.frame, [Some(floor), Some(top)], Some(([0.2, 0.7], false)));
        let from = if side > 0.0 { x0 } else { hall[1] };
        if kit.sees(0.3) {
            // Stone or another colour below the window, and a frame around it.
            kit.block_shaded(vec3(from, floor - 0.02, z0 - 0.035), vec3(from + wing, floor + 0.72, z0), stone, [0.7, 0.9], false);
        }
        let (a, b) = (from + 0.5 * (wing - wide), from + 0.5 * (wing + wide));
        kit.portal([a - 0.13, b + 0.13], [floor + 0.72, floor + 0.98 + tall], z0, [0.11, 0.12], dress.trim);
        kit.steps(door, 1.7, z0 - 0.08, [0.0, floor], dress.trim.shaded(0.85));
        let under = |walls: Vec2| Under::Soffit(walls, self.style.soffit);
        let whole = Roof { middle: Vec2::ZERO, half: Vec2::ONE, eaves: top, rise: 1.0, cover: tiles, thick: 0.06, under: Under::Nothing, board: self.style.board, ridge, crown: None };
        let (middle, steep) = (vec2(0.0, 0.5 * (z0 + z1)), plan.range(0.55, 0.78));
        // What fills its gable: plaster, boards, or the colour of the door.
        let gable = plan.weigh(&[(dress.wall, 2.0), (dress.trim, 1.4), (Paint { look: look::WOOD, ..self.style.wood }, 1.6), (stone, 0.7)]);
        if crossed {
            kit.level([hall[0], z0 - 0.06, hall[1], behind], floor + 0.012, 0.6, self.style.floor);
            let walls = vec2(0.5 * long, 0.5 * deep);
            kit.gable(&Roof { middle, half: walls + vec2(0.45, 0.65), rise: (walls.y + 0.65) * steep, under: under(walls), ..whole }, dress.wall);
            // The smaller one runs from before the eaves of the large one to below its ridge.
            let (fore, aside) = (z0 - 1.0, 0.45);
            let along = 0.5 * (middle.y - fore);
            let small = Roof { half: vec2(along, 0.5 * wing + aside), eaves: top + 0.03, rise: (0.5 * wing + aside) * steep, under: under(vec2(along - 1.0, 0.5 * wing)), ..whole };
            kit.at(vec3(from + 0.5 * wing, 0.0, fore + along), FRAC_PI_2).gable(&small, gable);
            self.vent(kit, vec3(from + 0.5 * wing, top + 0.42 * small.rise, z0), 0.2 * wing, dress.trim);
            // The porch stands on its corner.
            let x = if side > 0.0 { x1 - 0.2 } else { x0 + 0.2 };
            kit.post(vec3(x, floor, z0 + 0.14), vec3(0.26, top - floor, 0.26), dress.trim);
            kit.block_shaded(vec3(hall[0], top - 0.26, z0 + 0.03), vec3(hall[1], top - 0.01, z0 + 0.25), dress.trim, [0.7, 0.8], true);
            kit.ceiling([hall[0], z0, hall[1], behind], top - 0.03, 0.35, self.style.soffit);
        } else {
            let walls = vec2(0.5 * deep, 0.5 * long);
            let large = Roof { half: walls + vec2(0.75, 0.5), rise: (walls.y + 0.5) * steep, under: under(walls), ..whole };
            kit.at(vec3(middle.x, 0.0, middle.y), FRAC_PI_2).gable(&large, gable);
            self.vent(kit, vec3(0.0, top + 0.4 * large.rise, z0), 0.09 * long, dress.trim);
            if kit.sees(0.2) {
                // A board of plaster divides the gable from the wall below it.
                kit.block_shaded(vec3(x0, top - 0.24, z0 - 0.07), vec3(x1, top - 0.06, z0), dress.trim, [0.7, 0.9], true);
            }
            // A small roof over the door.
            let (reach, y) = (1.15, floor + 2.42);
            kit.sheet([vec3(door - 1.0, y + 0.42, z0), vec3(door + 1.0, y + 0.42, z0)], [vec3(door - 1.0, y, z0 - reach), vec3(door + 1.0, y, z0 - reach)], tiles, self.style.soffit);
            if kit.sees(0.08) {
                for x in [door - 0.88, door + 0.88] {
                    kit.little().beam(vec3(x, floor + 1.75, z0), vec3(x, y - 0.03, z0 - reach + 0.2), 0.07, 0.07, Paint { look: look::WOOD, ..self.style.wood });
                }
            }
        }
        let covered = plan.chance(0.6);
        self.carport(kit, if crossed { z0 - 0.7 } else { z0 }, floor + 2.25, covered, &dress);
        if self.open && crossed {
            let seats = if side > 0.0 { [door + 0.9, x1 - 0.3] } else { [x0 + 0.3, door - 0.9] };
            porch_seats(&mut kit.at(vec3(0.0, floor + 0.012, behind), 0.0), seats, porch, &self.dice.fork(62));
        }
        let mut extras = self.dice.fork(50);
        if extras.chance(0.6) {
            home::tank_on_a_stand(kit, vec3(extras.range(x0 + 1.0, x1 - 1.0), 0.0, (z1 + 1.1).min(lot.depth - 0.9)), &mut extras);
        }
        self.things(kit, [x0, z0, x1, z1], vec3(-side * (half - gap - 0.4), top - 0.25, z0 - 0.1));
    }

    /// A few slats across a gable, where the heat gets out from under the roof.
    fn vent(&self, kit: &mut Kit<'_>, middle: Vec3, half: f32, paint: Paint) {
        if !kit.sees(half) {
            return;
        }
        let (x, y, z) = (middle.x, middle.y, middle.z);
        let half = half.clamp(0.3, 0.55);
        kit.little().upright(vec2(x - half, z - 0.012), vec2(x + half, z - 0.012), y - 0.6 * half, y + 0.6 * half, [0.35; 2], Paint::new(look::PAINT, [44, 42, 40]).with([20, 0, 0]));
        if kit.near() {
            kit.portal([x - half - 0.07, x + half + 0.07], [y - 0.6 * half - 0.07, y + 0.6 * half + 0.07], z, [0.06, 0.07], paint);
            kit.little().slats([x - half, x + half], [y - 0.6 * half, y + 0.6 * half], z - 0.03, 8, paint);
        }
    }

    fn dress(&self, face: Face) -> Dress {
        Dress::new(face, &self.dice, &self.style).calm()
    }

    /// Balconies over the whole front, on columns that stand in a row before the rooms at the ground.
    fn balconies(&self, kit: &mut Kit<'_>) {
        let (lot, half, side) = (self.lot, self.half, self.side);
        let mut plan = self.dice.fork(2);
        let face = plan.weigh(&[(Face::Gallery, 3.0), (Face::Classic, 1.3), (Face::Carved, 1.6 * lot.manner.tradition)]);
        let dress = self.dress(face);
        let front = self.setback(&mut plan);
        let gap = plan.range(0.3, 0.8);
        let [x0, x1] = [gap - half, half - gap];
        let porch = plan.range(1.5, 2.0);
        let deep = (lot.depth - front - plan.range(1.8, 3.4)).clamp(6.4, 11.5);
        let (z0, z1) = (front, front + deep);
        let long = x1 - x0;
        let floor = plan.range(0.18, 0.42);
        let top = floor + plan.range(3.0, 3.3);
        let behind = z0 + porch;
        let share = plan.range(0.54, 0.62) * long;
        let hall = if side > 0.0 { [x1 - share, x1] } else { [x0, x0 + share] };
        let door = if side > 0.0 { hall[0] + plan.range(1.1, 0.5 * share) } else { hall[1] - plan.range(1.1, 0.5 * share) };
        let fences = [(Fence::Carved, 0.8 + lot.manner.tradition), (Fence::Bars, 1.8), (Fence::Blocks, 0.9), (Fence::Plain, 0.8)];
        self.land(kit, front, plan.weigh(&fences), &dress);

        kit.block(vec3(x0 - 0.08, -0.5, z0 - 0.08), vec3(x1 + 0.08, floor, z1 + 0.08), dress.trim.shaded(0.8));
        kit.level([x0, z0 - 0.06, x1, behind], floor + 0.012, 0.55, self.style.floor);
        let panes = plan.pick(&[[2, 1], [2, 2], [3, 1]]);
        let window = Fill::Window { frame: dress.frame, panes };
        let wing = long - share;
        let wide = plan.range(1.2, 1.9);
        let inward = |x: f32| x - hall[0];
        let beside = 0.5 * (inward(door) + if side > 0.0 { share } else { 0.0 }) + 0.4 * side;
        let [right, back, left] = self.around([long, z1 - behind], [0.0; 2], [0.9, 1.15], window, &mut plan);
        let holes = Holes {
            wing: vec![Opening::new(0.5 * wing, wide.min(wing - 0.8), 0.8, 1.45, window)],
            hall: vec![Opening::new(inward(door), 1.25, 0.0, 2.25, Fill::Door(self.style.door)), Opening::new(beside, 1.1f32.min(0.5 * share - 0.9).max(0.5), 0.8, 1.45, window)],
            right,
            back,
            left,
        };
        let ground = Plan { outline: [x0, behind, x1, z1], hall, behind, up: [floor, top], door };
        self.walls(kit, &ground, &holes, dress.wall, dress.frame, [Some(floor), Some(top)], Some(([0.3, 0.8], true)));
        kit.steps(door, 2.0, z0 - 0.08, [0.0, floor], self.style.floor);
        // Columns, with a beam or arches between them.
        let units = (long / 3.9).round().max(2.0) as usize;
        let at = |column: usize| (x0 + long * column as f32 / units as f32).clamp(x0 + 0.17, x1 - 0.17);
        let head = top - 0.12;
        if plan.chance(0.42) {
            let bays: Vec<Opening> = (0..units).map(|unit| Opening::new((unit as f32 + 0.5) * long / units as f32, long / units as f32 - 0.42, 0.0, head - floor - 0.25, Fill::Through).arched(0.8)).collect();
            for (from, to, z) in [(x0, x1, z0 + 0.02), (x1, x0, z0 + 0.26)] {
                kit.wall(&Wall { from: vec2(from, z), to: vec2(to, z), low: floor, high: head, paint: dress.wall, shade: Shade { ground: Some(floor), eaves: None }, thick: 0.24 }, &bays);
            }
        } else {
            let (round, carved) = (plan.chance(0.45), face == Face::Carved);
            for column in 0..=units {
                let foot = vec3(at(column), floor, z0 + 0.17);
                if carved {
                    kit.pillar(foot, Vec2::splat(0.17), head - floor, &self.style.masonry, 0.0);
                } else if round && kit.sees(0.3) {
                    let sides = kit.sides(14);
                    kit.lathe(foot, &[(0.21, 0.0), (0.21, 0.12), (0.15, 0.16), (0.13, head - floor - 0.22), (0.19, head - floor - 0.12), (0.19, head - floor)], sides, dress.trim);
                } else {
                    kit.post(foot, vec3(0.3, head - floor, 0.3), dress.trim);
                }
            }
            kit.block_shaded(vec3(x0, head - 0.24, z0 + 0.05), vec3(x1, head, z0 + 0.29), dress.trim, [0.7, 0.8], true);
        }
        kit.ceiling([x0, z0, x1, behind], head - 0.01, 0.3, self.style.soffit);
        let high = plan.range(3.0, 3.2);
        kit.block_shaded(vec3(x0 - 0.04, head, z0 - 0.04), vec3(x1 + 0.04, top, z1 + 0.04), dress.trim, [0.6, 0.85], false);
        upper(kit, &Front { x: [x0, x1], z: z0, base: top, high, floors: 1, units, named: false }, &dress, &self.dice.fork(5));
        let mut windows = self.dice.fork(31);
        let size = [0.9, 1.2];
        let highest = top + high;
        let lit = [row(deep, size, 0.95, window, &mut windows), row(long, size, 0.95, window, &mut windows), row(deep, size, 0.95, window, &mut windows)];
        // Before the balcony the sides are open.
        let from = if face == Face::Gallery { z0 + 1.2 } else { z0 };
        for ((from, to), openings) in [(vec2(x1, from), vec2(x1, z1)), (vec2(x1, z1), vec2(x0, z1)), (vec2(x0, z1), vec2(x0, from))].into_iter().zip(&lit) {
            let inside: Vec<Opening> = openings.iter().filter(|it| it.left > 1.4 && it.left + it.width < from.distance(to) - 1.4).copied().collect();
            kit.wall(&Wall { from, to, low: top, high: highest, paint: dress.wall, shade: Shade { ground: None, eaves: Some(highest) }, thick: 0.12 }, &inside);
        }
        // Tiles on top. Only who keeps to the old ways puts horns on them.
        let walls = vec2(0.5 * long, 0.5 * deep);
        let roof = Roof {
            middle: vec2(0.0, 0.5 * (z0 + z1)),
            half: walls + plan.range(0.6, 0.95),
            eaves: highest,
            rise: (walls.min_element() + 0.7) * plan.range(0.5, 0.72),
            cover: self.style.roof,
            thick: 0.06,
            under: Under::Soffit(walls - 0.02, self.style.soffit),
            board: self.style.board,
            ridge: self.style.ridge,
            crown: plan.chance(0.5 * lot.manner.tradition).then_some(Crown { paint: self.style.crown, finial: 0.55, horns: 0.45 }),
        };
        if plan.chance(0.72) {
            kit.hip(&roof);
        } else {
            kit.flat([x0 - 0.05, z0 - 0.05, x1 + 0.05, z1 + 0.05], highest + 0.03, 0.5, concrete(0.4), dress.trim);
            kit.water_tank(vec3(plan.range(-0.25, 0.25) * long, highest + 0.03, z1 - 1.4), &mut plan.fork(3));
        }
        let covered = plan.chance(0.4);
        self.carport(kit, z0, floor + 2.3, covered, &dress);
        if self.open {
            let seats = if side > 0.0 { [door + 1.0, x1 - 0.3] } else { [x0 + 0.3, door - 1.0] };
            porch_seats(&mut kit.at(vec3(0.0, floor + 0.012, behind), 0.0), seats, porch, &self.dice.fork(62));
        }
        self.things(kit, [x0, z0, x1, z1], vec3(-side * (half - gap - 0.4), top + 0.3, z0 - 0.1));
    }

    /// A low house of the time before air conditioning: a deep veranda before all of its rooms, shutters, and one large roof.
    fn veranda(&self, kit: &mut Kit<'_>) {
        let (lot, half, side) = (self.lot, self.half, self.side);
        let mut plan = self.dice.fork(2);
        let mut dress = self.dress(Face::Plain);
        let white = plan.pick(&[[212, 207, 194], [215, 211, 202], [212, 198, 164], [190, 200, 190]]);
        dress.wall = Paint::new(look::PLASTER, white).aged(plan.range(0.2, 0.55));
        let shutters = Paint::new(look::JOINERY, plan.pick(&[[62, 104, 82], [58, 96, 128], [112, 70, 44], [150, 58, 44], [196, 190, 176]])).aged(0.35);
        let front = self.setback(&mut plan).min(0.27 * lot.depth);
        let gap = plan.range(0.7, 1.2);
        let [x0, x1] = [gap - half, half - gap];
        let long = x1 - x0;
        let porch = plan.range(1.7, 2.4).min(0.3 * (lot.depth - front));
        let deep = (lot.depth - front - plan.range(1.9, 3.6)).clamp(5.6, 11.0);
        let (z0, z1) = (front, front + deep);
        let behind = z0 + porch;
        let floor = plan.range(0.28, 0.55);
        let top = floor + plan.range(2.7, 3.1);
        let share = 0.62 * long;
        let hall = if side > 0.0 { [x1 - share, x1] } else { [x0, x0 + share] };
        // The door is in the middle of the front.
        let door = 0.0;
        let fences = [(Fence::Blocks, 1.4), (Fence::Bars, 1.6), (Fence::Carved, 0.8 + lot.manner.tradition), (Fence::Plain, 0.6)];
        self.land(kit, front, plan.weigh(&fences), &dress);

        let tiles = Paint::new(look::FLOOR, plan.pick(&[[156, 72, 50], [120, 114, 104], [178, 158, 122], [96, 108, 102]])).aged(0.45);
        kit.block(vec3(x0 - 0.1, -0.5, z0 - 0.1), vec3(x1 + 0.1, floor, z1 + 0.1), self.style.masonry.foot);
        kit.level([x0 - 0.08, z0 - 0.08, x1 + 0.08, behind], floor + 0.012, 0.55, tiles);
        let louvres = Fill::Louvres(shutters);
        let inward = |x: f32| x - hall[0];
        let wing = long - share;
        let outer = if side > 0.0 { share - 1.0 } else { 1.0 };
        let [right, back, left] = self.around([long, z1 - behind], [0.0; 2], [0.9, 1.3], louvres, &mut plan);
        let holes = Holes {
            wing: vec![Opening::new(0.5 * wing, 1.2f32.min(wing - 0.7), 0.7, 1.55, louvres)],
            hall: vec![Opening::new(inward(door), 1.3, 0.0, 2.3, Fill::Door(shutters)), Opening::new(outer, 1.1f32.min(0.5 * long - 1.75).max(0.5), 0.7, 1.55, louvres)],
            right,
            back,
            left,
        };
        let ground = Plan { outline: [x0, behind, x1, z1], hall, behind, up: [floor, top], door };
        self.walls(kit, &ground, &holes, dress.wall, shutters, [Some(floor), Some(top)], Some(([0.1, 0.55], false)));
        kit.steps(door, 1.8, z0 - 0.1, [0.0, floor], tiles);
        // Posts of timber on stones, or white columns, with a low rail between them but at the steps.
        let timber = plan.chance(0.6);
        let rail = plan.weigh(&[(None, 1.2), (Some(Rail::Balusters), 1.0), (Some(Rail::Bars), 0.6)]);
        let bays = 2 * ((long / 4.8).round().max(1.0) as usize) + 1;
        let at = |post: usize| x0 + 0.12 + (long - 0.24) * post as f32 / bays as f32;
        for post in 0..=bays {
            let foot = vec3(at(post), floor, z0 + 0.12);
            if timber {
                if kit.sees(0.2) {
                    kit.post(foot, vec3(0.24, 0.3, 0.24), self.style.masonry.trim);
                }
                kit.post(foot, vec3(0.14, top - floor, 0.14), self.style.wood);
            } else {
                let sides = kit.sides(12);
                kit.lathe(foot, &[(0.17, 0.0), (0.17, 0.1), (0.12, 0.14), (0.105, top - floor - 0.14), (0.16, top - floor - 0.05), (0.16, top - floor)], sides, dress.trim);
            }
            if let Some(rail) = rail.filter(|_| post < bays && post != bays / 2) {
                let (from, to) = (vec3(at(post) + 0.1, floor, z0 + 0.12), vec3(at(post + 1) - 0.1, floor, z0 + 0.12));
                kit.railing(from, to, 0.72, if rail == Rail::Bars { dress.rail } else { dress.trim }, rail);
                kit.solid(from - vec3(0.0, 0.02, 0.04), to + vec3(0.0, 0.72, 0.04), true);
            }
        }
        kit.beam(vec3(x0, top - 0.09, z0 + 0.12), vec3(x1, top - 0.09, z0 + 0.12), 0.12, 0.18, if timber { self.style.wood } else { dress.trim });
        let walls = vec2(0.5 * long, 0.5 * deep);
        let (cover, ridge) = if plan.chance(0.25) {
            let iron = Style::iron(&mut plan);
            (iron, Paint { look: look::PAINT, ..iron.shaded(0.85) })
        } else {
            (self.style.roof, self.style.ridge)
        };
        let roof = Roof {
            middle: vec2(0.0, 0.5 * (z0 + z1)),
            half: walls + 0.75,
            eaves: top,
            rise: (walls.min_element() + 0.75) * plan.range(0.5, 0.68),
            cover,
            thick: 0.06,
            under: Under::Soffit(vec2(walls.x, 0.0), self.style.soffit),
            board: self.style.board,
            ridge,
            crown: None,
        };
        // The ceiling of the veranda goes on below the eaves.
        kit.hip(&Roof { under: Under::Nothing, ..roof });
        let [hx, hz] = (roof.half - 0.02).to_array();
        let (x, z) = (roof.middle.x, roof.middle.y);
        for strip in [[x - hx, z - hz, x + hx, behind], [x - hx, z1, x + hx, z + hz], [x - hx, behind, x0, z1], [x1, behind, x + hx, z1]] {
            kit.ceiling(strip, top - 0.02, 0.4, self.style.soffit);
        }
        self.carport(kit, z0 - 0.7, 2.3, false, &dress);
        if self.open {
            for seats in [[door + 1.0, x1 - 0.4], [x0 + 0.4, door - 1.0]] {
                porch_seats(&mut kit.at(vec3(0.0, floor + 0.012, behind), 0.0), seats, porch, &self.dice.fork(62 + u32::from(seats[0] < 0.0)));
            }
        }
        let mut extras = self.dice.fork(50);
        if extras.chance(0.6) {
            home::tank_on_a_stand(kit, vec3(extras.range(x0 + 1.0, x1 - 1.0), 0.0, (z1 + 1.1).min(lot.depth - 0.9)), &mut extras);
        }
        self.things(kit, [x0, z0, x1, z1], vec3(-side * (half - gap - 0.4), top - 0.25, z0));
    }

    /// Somebody lives at the ground already. Above that stand columns with their steel, and perhaps walls of bare bricks
    /// under a roof of iron, until there is money for the rest.
    fn growing(&self, kit: &mut Kit<'_>) {
        let (lot, half, side) = (self.lot, self.half, self.side);
        let mut plan = self.dice.fork(2);
        let mut dress = self.dress(Face::Plain);
        if plan.chance(0.35) {
            // Nobody has painted it yet.
            dress.wall = Paint::new(look::CONCRETE, [158, 154, 146]).aged(0.5);
        }
        let front = self.setback(&mut plan);
        let gap = plan.range(0.35, 0.8);
        let [x0, x1] = [gap - half, half - gap];
        let deep = (lot.depth - front - plan.range(1.7, 3.6)).clamp(4.6, 10.5);
        let (z0, z1) = (front, front + deep);
        let long = x1 - x0;
        let floor = plan.range(0.14, 0.34);
        let top = floor + plan.range(2.85, 3.2);
        let share = plan.range(0.52, 0.6) * long;
        let hall = if side > 0.0 { [x1 - share, x1] } else { [x0, x0 + share] };
        let door = if side > 0.0 { hall[0] + 1.1 } else { hall[1] - 1.1 };
        let fences = [(Fence::Plain, 1.8), (Fence::Bars, 1.2), (Fence::Blocks, 1.4)];
        self.land(kit, front, plan.weigh(&fences), &dress);
        let grey = concrete(0.4);
        kit.block(vec3(x0 - 0.08, -0.5, z0 - 0.08), vec3(x1 + 0.08, floor, z1 + 0.08), grey);
        let window = Fill::Window { frame: dress.frame, panes: plan.pick(&[[2, 1], [2, 2], [3, 1]]) };
        let wing = long - share;
        let wide = plan.range(1.2, 1.8).min(wing - 0.8);
        let inward = |x: f32| x - hall[0];
        let beside = 0.5 * (inward(door) + if side > 0.0 { share } else { 0.0 }) + 0.35 * side;
        let [right, back, left] = self.around([long, deep], [0.0; 2], [0.85, 1.05], window, &mut plan);
        let holes = Holes {
            wing: vec![Opening::new(0.5 * wing, wide, 0.85, 1.35, window)],
            hall: vec![Opening::new(inward(door), 1.0, 0.0, 2.15, Fill::Door(self.style.door)), Opening::new(beside, (share - 3.0).clamp(0.6, 1.4), 0.85, 1.35, window)],
            right,
            back,
            left,
        };
        let ground = Plan { outline: [x0, z0, x1, z1], hall, behind: z0, up: [floor, top], door };
        self.walls(kit, &ground, &holes, dress.wall, dress.frame, [Some(floor), Some(top)], Some(([0.05, 0.45], true)));
        kit.steps(door, 1.6, z0 - 0.08, [0.0, floor], grey);
        // The floor above reaches out over the front, and keeps the sun off it.
        let reach = plan.range(0.7, 1.2);
        let deck = top + 0.16;
        kit.block_shaded(vec3(x0 - 0.12, top, z0 - reach), vec3(x1 + 0.12, deck, z1 + 0.12), grey, [0.5, 0.9], true);
        let across = (long / 3.6).round().max(2.0) as usize;
        let along = (deep / 3.6).round().max(1.0) as usize;
        let x = |step: usize| x0 + 0.13 + (long - 0.26) * step as f32 / across as f32;
        let z = |step: usize| z0 + 0.13 + (deep - 0.26) * step as f32 / along as f32;
        let walled = plan.chance(0.6);
        let high = 2.75;
        // Only the rooms at the back have walls and a roof already.
        let first = if walled && along > 1 && plan.chance(0.5) { 1 } else { 0 };
        for column in 0..=across {
            for line in 0..=along {
                let tall = if walled && line >= first { high } else { plan.range(0.3, 0.9) + if plan.chance(0.3) { 1.6 } else { 0.0 } };
                let foot = vec3(x(column), deck - 0.05, z(line));
                kit.post(foot, vec3(0.24, tall + 0.05, 0.24), grey);
                if !walled || line < first {
                    home::steel_of_a_column(kit, foot + Vec3::Y * tall, &mut plan.fork((8 * column + line) as u32));
                }
            }
        }
        if walled {
            let bricks = if plan.chance(0.6) { Paint::new(look::BRICK, [172, 100, 74]).aged(0.25) } else { Paint::new(look::BRICK, [154, 154, 150]).aged(0.3) };
            let (w0, w1) = (z(first) - 0.05, z1 - 0.08);
            let mut holes = self.dice.fork(32);
            let shade = Shade { ground: Some(deck), eaves: Some(deck + high) };
            for (from, to) in [(vec2(x0 + 0.05, w0), vec2(x1 - 0.05, w0)), (vec2(x1 - 0.05, w0), vec2(x1 - 0.05, w1)), (vec2(x1 - 0.05, w1), vec2(x0 + 0.05, w1)), (vec2(x0 + 0.05, w1), vec2(x0 + 0.05, w0))] {
                // Windows will come later.
                let openings = row(from.distance(to), [1.2, 1.2], 0.9, Fill::Open, &mut holes);
                kit.wall(&Wall { from, to, low: deck, high: deck + high, paint: bricks, shade, thick: 0.13 }, &openings);
            }
            let iron = Style::iron(&mut plan);
            let y = deck + high + 0.05;
            kit.sheet([vec3(x0 - 0.3, y + 0.65, w0 - 0.5), vec3(x1 + 0.3, y + 0.65, w0 - 0.5)], [vec3(x0 - 0.3, y, w1 + 0.4), vec3(x1 + 0.3, y, w1 + 0.4)], iron, iron.shaded(0.6));
            // What is open below its higher side.
            kit.upright(vec2(x0 + 0.05, w0 + 0.01), vec2(x1 - 0.05, w0 + 0.01), deck + high, y + 0.55, [0.6, 0.4], Paint::new(look::WOOD, [120, 92, 66]).aged(0.6));
        } else {
            kit.water_tank(vec3(plan.range(-0.3, 0.3) * long, deck, z1 - 1.3), &mut plan.fork(3));
        }
        if kit.sees(0.4) && plan.chance(0.6) {
            // A rail of bamboo until there is a real one.
            let bamboo = Paint::new(look::BAMBOO, [170, 146, 96]);
            for y in [0.5, 0.95] {
                kit.little().beam(vec3(x0, deck + y, z0 - reach + 0.15), vec3(x1, deck + y, z0 - reach + 0.15), 0.06, 0.06, bamboo);
            }
            for step in 0..=2 * across {
                let x = x0 + long * step as f32 / (2 * across) as f32;
                kit.little().beam(vec3(x, deck, z0 - reach + 0.15), vec3(x, deck + 1.05, z0 - reach + 0.15), 0.06, 0.06, bamboo);
            }
        }
        let covered = plan.chance(0.3);
        self.carport(kit, z0, floor + 2.25, covered, &dress);
        self.things(kit, [x0, z0, x1, z1], vec3(-side * (half - gap - 0.4), top - 0.25, z0 - 0.1));
    }
}
