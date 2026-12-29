//! Food stalls and small shops with the home of their owner behind them. Everybody builds with what there is: under iron
//! or tiles, below thatch on walls of bamboo, behind a straight front that is higher than the roof, or under the floor
//! where the family lives.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Vec2, Vec2Swizzles, Vec3, vec2, vec3};

use crate::dice::Dice;
use crate::facade::{Dress, Face, Front, painted, upper};
use crate::home::garden_beside;
use crate::layout::Lot;
use crate::mesh::{Detail, Kit, Paint, floor, look};
use crate::parts::{Fill, Opening, Shade, Wall};
use crate::props::{Dye, Prop};
use crate::roof::{Roof, Under};
use crate::rooms::Rect;
use crate::shop::{FOOD, GOODS, next_of};
use crate::signs::six;
use crate::style::Style;
use crate::trade::{Room, Trade};

/// What is above a shop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Above {
    /// A roof whose ridge runs along the street.
    Ridge,
    /// One with a gable at the street.
    Gable,
    /// The floor where its owner lives.
    Home,
    /// Sheets of iron that slope to the back, behind a straight front.
    Front,
    /// Thatch, on walls of bamboo.
    Thatch,
    /// A slab of concrete, which reaches out over the step.
    Slab,
}

/// A small shop, and what was decided about it before anything is built.
struct Small<'a> {
    lot: &'a Lot,
    dice: Dice,
    style: Style,
    above: Above,
    /// Where its walls stand, and where the step before them begins.
    outline: Rect,
    step: f32,
    /// From where to where it is open to the street. The door of the home is in the rest of the front.
    shop: [f32; 2],
    floor: f32,
    top: f32,
    wall: Paint,
    /// What the lower part of its walls is painted with, and its front.
    band: Paint,
    sign: usize,
    trade: Trade,
}

/// How wide the wall is at the end of a front where no door is.
const EDGE: f32 = 0.15;

pub fn warung(kit: &mut Kit<'_>, lot: &Lot) {
    let it = Small::new(lot);
    it.ground(kit);
    it.walls(kit);
    it.cover(kit);
    it.outside(kit);
    let [x0, z0, x1, z1] = it.outline;
    let half = 0.5 * lot.width;
    garden_beside(kit, &mut it.dice.fork(6), [0.8 - half, z1 + 0.8, half - 0.8, lot.depth - 0.8], [x0, z0, x1, z1], 4);
}

impl<'a> Small<'a> {
    fn new(lot: &'a Lot) -> Self {
        let dice = Dice::new(lot.seed);
        let mut plan = dice.fork(2);
        let above = six(if lot.inner { dice.fork(70).below(12) as u32 } else { lot.hand }, [Above::Ridge, Above::Gable, Above::Home, Above::Front, Above::Thatch, Above::Slab]);
        let mut style = Style::new(&dice.fork(1), &lot.manner, plan.chance(0.35));
        if matches!(above, Above::Ridge | Above::Gable) && plan.chance(0.45) {
            style.roof = Style::iron(&mut plan);
            style.ridge = Paint { look: look::PAINT, ..style.roof.shaded(0.85) };
        }
        // Some leave a strip for scooters between the street and their step.
        let strip = if !lot.inner && lot.depth > 10.5 && plan.chance(0.6) { plan.range(2.35, 2.9) } else { plan.range(0.2, 0.8) };
        let z0 = strip + plan.range(1.15, 1.6);
        let gap = plan.range(0.15, 0.45);
        let [x0, x1] = [gap - 0.5 * lot.width, 0.5 * lot.width - gap];
        let outline = [x0, z0, x1, z0 + plan.range(4.2, 6.4).min(lot.depth - z0 - 1.0)];
        let wide = ((x1 - x0) * plan.range(0.6, 0.8)).min(x1 - x0 - EDGE - 1.25).max(3.1);
        let shop = if plan.chance(0.5) { [x0 + EDGE, x0 + EDGE + wide] } else { [x1 - EDGE - wide, x1 - EDGE] };
        let floor = plan.range(0.1, 0.24);
        let sign = next_of(if plan.chance(0.65) { &FOOD } else { &GOODS }, lot.hand);
        // Some sell over a counter at the street. One walks into the others.
        let trade = if dice.fork(5).chance(0.45) { Trade::named(sign).over_a_counter() } else { Trade::named(sign) };
        // The upper part of a wall is pale and the lower one is dark, where scooters and feet leave their marks.
        let [pale, dark] = plan.pick(&[
            [[236, 232, 222], [62, 100, 82]],
            [[186, 210, 190], [66, 96, 78]],
            [[238, 214, 164], [146, 80, 52]],
            [[180, 204, 214], [54, 86, 120]],
            [[230, 200, 182], [132, 70, 58]],
            [[218, 216, 208], [96, 96, 94]],
            [[236, 226, 188], [168, 112, 56]],
            [[228, 228, 224], [140, 52, 50]],
            [[204, 196, 212], [96, 82, 118]],
        ]);
        let plaster = |colour| Paint::new(look::PLASTER, colour).aged(0.4);
        let (wall, band) = match above {
            Above::Thatch => {
                let bamboo = Paint::new(look::BAMBOO, plan.pick(&[[178, 150, 106], [160, 134, 96], [190, 160, 112]])).aged(0.4);
                (bamboo, bamboo.shaded(0.8))
            }
            _ => (plaster(pale), if plan.chance(0.75) { plaster(dark) } else { plaster(pale) }),
        };
        Self { lot, dice, style, above, outline, step: strip, shop, floor, top: floor + plan.range(2.6, 2.95), wall, band, sign, trade }
    }

    fn ground(&self, kit: &mut Kit<'_>) {
        let mut plan = self.dice.fork(7);
        let (half, [x0, _, x1, z1]) = (0.5 * self.lot.width, self.outline);
        let grey = Paint::new(look::CONCRETE, [138, 134, 126]).aged(0.7);
        kit.yard(self.lot, plan.weigh(&[(grey, 3.0), (Paint::new(look::PAVERS, [122, 116, 107]).aged(0.5), 1.4), (Paint::new(look::EARTH, [130, 110, 86]), 0.7)]));
        kit.way_in(-half, half);
        let tiles = |colour, kind| Paint::new(look::FLOOR, colour).aged(0.45).with([kind, 0, 0]);
        let step = plan.weigh(&[
            (grey.shaded(1.05), 2.4),
            (tiles([182, 176, 163], floor::CERAMIC), 1.8),
            (tiles([170, 146, 110], floor::CERAMIC), 1.0),
            (tiles([146, 76, 54], floor::CLAY), 0.9),
            (tiles([128, 128, 124], floor::GRANITE), 1.0),
            (tiles([112, 140, 124], floor::CERAMIC), 0.5),
        ]);
        // The walls stand around it, down to the ground.
        kit.block(vec3(x0 + 0.03, -0.5, self.step), vec3(x1 - 0.03, self.floor, z1 - 0.03), step);
    }

    /// Where the door of the home is: the rest of the front beside the shop.
    fn rest(&self) -> [f32; 2] {
        let [x0, _, x1, _] = self.outline;
        if self.shop[0] < x0 + EDGE + 0.01 { [self.shop[1], x1] } else { [x0, self.shop[0]] }
    }

    fn walls(&self, kit: &mut Kit<'_>) {
        let ([x0, z0, x1, z1], [a, b], [p, q]) = (self.outline, self.shop, self.rest());
        let (floor, top) = (self.floor, self.top);
        let mut plan = self.dice.fork(8);
        let shade = Shade { ground: Some(floor), eaves: Some(top) };
        // The tiles of the shop lie on that of the step.
        let tiles = floor + 0.015;
        // Whoever keeps cool air inside has a front of glass.
        let glass = !self.trade.is_airy() && plan.chance(0.85);
        kit.shop_light(vec3(0.5 * (a + b), top - 0.35, z0 + 0.4), if glass { 4.0 } else { 5.0 }, 8.5, &self.dice);
        let room = Room { half: 0.5 * (b - a), deep: self.trade.deep().min(z1 - z0 - 0.3), high: top - 0.12 - tiles };
        kit.at(vec3(0.5 * (a + b), tiles, z0 + 0.12), 0.0).trade(self.trade, room, &self.dice.fork(3));
        let sill = plan.chance(0.6);
        if glass {
            kit.shop_window([a, b], z0 + 0.08, [tiles, top - 0.15], Paint { look: look::JOINERY, ..self.style.frame }, sill);
        }
        if kit.detail < Detail::Distant {
            let door = Opening::new(0.5 * (q - p), 0.85, 0.0, 2.05, Fill::Door(self.style.door));
            kit.wall(&Wall { from: vec2(p, z0), to: vec2(q, z0), low: floor, high: top, paint: self.wall, shade, thick: 0.12 }, &[door]);
            let end = if a < x0 + EDGE + 0.01 { [x0, a] } else { [b, x1] };
            kit.upright(vec2(end[0], z0), vec2(end[1], z0), floor, top, [0.7, 0.5], self.wall);
            kit.upright(vec2(a, z0), vec2(b, z0), top - 0.15, top, [0.5, 0.5], self.wall);
            if !glass && self.above != Above::Thatch && kit.sees(0.3) {
                // The box into which the shutter rolls.
                let steel = Paint::new(look::SHUTTER, plan.pick(&[[126, 134, 138], [92, 112, 132], [150, 142, 124], [118, 74, 62], [176, 174, 166]])).aged(0.5);
                kit.block_shaded(vec3(a, top - 0.42, z0 + 0.02), vec3(b, top - 0.14, z0 + 0.3), Paint { look: look::PAINT, ..steel }, [0.5, 0.6], true);
                kit.picture(vec2(a, z0 + 0.05), vec2(b, z0 + 0.05), top - 0.62, top - 0.42, [0.0, 0.0, b - a, 0.2], steel);
            }
            for [from, to] in [[p, 0.5 * (p + q) - 0.5], [0.5 * (p + q) + 0.5, q]] {
                self.foot(kit, [vec2(from, z0), vec2(to, z0)], floor);
            }
        } else {
            let open = Opening::new(0.5 * (a + b) - x0, b - a, 0.0, top - floor - 0.2, Fill::Open);
            kit.wall(&Wall { from: vec2(x0, z0), to: vec2(x1, z0), low: floor, high: top, paint: self.wall, shade, thick: 0.12 }, &[open]);
        }
        let window = Fill::Window { frame: self.style.frame, panes: [2, 1] };
        let sides = [Opening::new(0.6 * (z1 - z0), 0.8, 1.25, 0.85, window)];
        for (from, to, openings) in [(vec2(x1, z0), vec2(x1, z1), &sides[..]), (vec2(x1, z1), vec2(x0, z1), &[]), (vec2(x0, z1), vec2(x0, z0), &sides)] {
            kit.wall(&Wall { from, to, low: 0.0, high: top, paint: self.wall, shade, thick: 0.12 }, openings);
            self.foot(kit, [from, to], 0.0);
        }
    }

    /// The lower part of a wall in its own colour.
    fn foot(&self, kit: &mut Kit<'_>, [from, to]: [Vec2; 2], low: f32) {
        if self.band == self.wall || !kit.sees(0.9) || from.distance(to) < 0.06 {
            return;
        }
        let along = (to - from).normalize();
        let out = 0.018 * vec2(along.y, -along.x);
        kit.little().upright(from + out, to + out, low, 1.05, [0.55, 0.9], self.band);
    }

    fn cover(&self, kit: &mut Kit<'_>) {
        let ([x0, z0, x1, z1], top) = (self.outline, self.top);
        let (long, deep) = (x1 - x0, z1 - z0);
        let mut plan = self.dice.fork(4);
        let walls = vec2(0.5 * long, 0.5 * deep);
        let middle = vec2(0.0, 0.5 * (z0 + z1));
        let style = &self.style;
        let roof = Roof { middle, half: walls + vec2(0.35, 0.5), eaves: top, rise: (walls.y + 0.5) * plan.range(0.42, 0.7), cover: style.roof, thick: 0.05, under: Under::Soffit(walls, style.soffit), board: style.board, ridge: style.ridge, crown: None };
        let size = (long * plan.range(0.42, 0.6)).clamp(2.2, 3.3);
        let reach = z0 - self.step + plan.range(-0.1, 0.4);
        let iron = Style::iron(&mut plan);
        let hook = vec3(x0 + 0.2, top + 0.1, z0 - 0.4);
        // Where the name is.
        let mut name = |kit: &mut Kit<'_>, y: f32, z: f32, size: f32, both: bool| kit.sign(vec3(plan.range(-0.2, 0.2) * (long - size), y, z), size, self.sign, both);
        let mut front = self.dice.fork(9);
        let awning = |kit: &mut Kit<'_>, dice: &mut Dice| kit.awning(x0 - 0.05, x1 + 0.05, z0 - 0.05, top - 0.05, reach, dice);
        match self.above {
            Above::Ridge => {
                kit.gable(&roof, self.wall);
                let edge = awning(kit, &mut front);
                if front.chance(0.5) {
                    self.on_posts(kit, top + 0.05, z0 - 0.62, size);
                } else {
                    // On the edge of the awning, above the heads of those who come in.
                    name(kit, edge + 0.03 + 0.125 * size, z0 - 0.06 - reach, size, true);
                }
                kit.hook(hook);
            }
            Above::Gable => {
                let slope = front.range(0.5, 0.72);
                let half = walls.yx() + vec2(front.range(0.45, 0.9), 0.35);
                let gable = if front.chance(0.5) { self.wall } else { Paint::new(look::WOOD, [128, 92, 62]).aged(0.5) };
                kit.at(vec3(middle.x, 0.0, middle.y), FRAC_PI_2).gable(&Roof { middle: Vec2::ZERO, half, rise: half.y * slope, under: Under::Soffit(walls.yx(), style.soffit), ..roof }, gable);
                awning(kit, &mut front);
                // Its name is in the gable, or below its tip if that is low.
                kit.sign(vec3(0.0, top + 0.12 + 0.125 * size, z0 - 0.05), size, self.sign, false);
                kit.hook(hook);
            }
            Above::Home => self.home(kit, &mut front, size),
            Above::Front => {
                let tall = front.range(0.95, 1.3);
                let paint = if front.chance(0.6) { self.band } else { self.wall };
                kit.block_shaded(vec3(x0 - 0.04, top - 0.08, z0 - 0.07), vec3(x1 + 0.04, top + tall, z0 + 0.07), paint, [0.75, 1.0], true);
                if kit.sees(0.15) {
                    kit.block_shaded(vec3(x0 - 0.08, top + tall, z0 - 0.11), vec3(x1 + 0.08, top + tall + 0.07, z0 + 0.11), self.wall, [0.85, 1.0], true);
                }
                let (high, low, end) = (top + 0.62 * tall, top + 0.08, z1 + 0.4);
                kit.sheet([vec3(x0 - 0.15, high, z0 + 0.06), vec3(x1 + 0.15, high, z0 + 0.06)], [vec3(x0 - 0.15, low, end), vec3(x1 + 0.15, low, end)], iron, iron.shaded(0.6));
                // What is open below it at the sides and at the back.
                let back = low + (high - low) * (end - z1) / (end - z0) - 0.02;
                for (x, out) in [(x0, Vec3::NEG_X), (x1, Vec3::X)] {
                    kit.face([vec3(x, top, z0), vec3(x, top, z1), vec3(x, back, z1), vec3(x, high - 0.02, z0)], out, 0.6, self.wall);
                }
                kit.upright(vec2(x1, z1), vec2(x0, z1), top, back, [0.5, 0.4], self.wall);
                let size = size.min(4.0 * (tall - 0.16));
                name(kit, top + 0.5 * tall, z0 - 0.1, size, false);
                awning(kit, &mut front);
                kit.hook(hook);
            }
            Above::Thatch => {
                let thatch = Paint::new(look::THATCH, front.pick(&[[134, 116, 86], [114, 100, 78]])).aged(0.5);
                let half = walls + vec2(0.55, 0.95);
                let middle = middle - vec2(0.0, 0.45);
                kit.hip(&Roof { middle, half, rise: half.min_element() * front.range(0.75, 0.95), cover: thatch, thick: 0.22, under: Under::Rafters(Paint::new(look::BAMBOO, [166, 136, 94])), board: style.wood, ridge: thatch.shaded(0.8), ..roof });
                let bamboo = Paint::new(look::BAMBOO, [176, 150, 98]).aged(0.2);
                let z = middle.y - half.y + 0.32;
                let count = (long / 2.6).round().max(2.0) as usize;
                for post in 0..=count {
                    let foot = vec3(x0 + 0.06 + (long - 0.12) * post as f32 / count as f32, if z > self.step { self.floor } else { 0.0 }, z);
                    kit.firm_post(foot, [0.1, top - foot.y]);
                    if kit.sees(0.25) {
                        let sides = kit.sides(8);
                        kit.tube(&[foot, foot.with_y(top + 0.12)], &[0.05], sides, bamboo);
                    }
                }
                if kit.sees(0.25) {
                    kit.beam(vec3(x0 - 0.3, top - 0.04, z), vec3(x1 + 0.3, top - 0.04, z), 0.09, 0.09, bamboo);
                }
                // It hangs from the beam at the edge.
                let size = size.min(2.5);
                name(kit, top - 0.1 - 0.125 * size, z - 0.07, size, true);
                kit.hook(hook);
            }
            Above::Slab => {
                let deck = top + 0.15;
                let grey = Paint::new(look::CONCRETE, [168, 165, 158]).aged(0.4);
                let canopy = front.chance(0.6);
                let out = if canopy { front.range(0.9, 1.25) } else { 0.12 };
                kit.block_shaded(vec3(x0 - 0.12, top, z0 - out), vec3(x1 + 0.12, deck, z1 + 0.12), grey, [0.5, 0.9], true);
                kit.flat([x0, z0, x1, z1], deck + 0.02, 0.55, grey, self.wall);
                if canopy {
                    self.on_posts(kit, deck - 0.12, z0 - out + 0.12, size);
                } else {
                    let edge = awning(kit, &mut front);
                    name(kit, edge + 0.03 + 0.125 * size, z0 - 0.06 - reach, size, true);
                }
                if front.chance(0.7) {
                    kit.water_tank(vec3(front.range(-0.25, 0.25) * long, deck + 0.02, z1 - 1.1), &mut front);
                }
                kit.hook(hook.with_y(deck + 0.4));
            }
        }
    }

    /// The name of the shop on two posts, whose feet are so high.
    fn on_posts(&self, kit: &mut Kit<'_>, foot: f32, z: f32, size: f32) {
        let y = foot + 0.42 + 0.125 * size;
        kit.sign(vec3(0.0, y, z), size, self.sign, true);
        let steel = painted([90, 90, 92], 60);
        for x in [-0.4 * size, 0.4 * size] {
            kit.little().beam(vec3(x, foot, z), vec3(x, y, z), 0.05, 0.05, steel);
        }
    }

    /// The floor above the shop, where its owner lives.
    fn home(&self, kit: &mut Kit<'_>, front: &mut Dice, size: f32) {
        let ([x0, z0, x1, z1], top) = (self.outline, self.top);
        let face = front.pick(&[Face::Plain, Face::Gallery, Face::Plain, Face::Classic, Face::Slats]);
        let dress = Dress { wall: self.wall, ..Dress::new(face, &self.dice, &self.style).calm() };
        let (base, high) = (top + 0.16, front.range(2.7, 3.0));
        kit.block_shaded(vec3(x0 - 0.05, top, z0 - 0.05), vec3(x1 + 0.05, base, z1 + 0.05), dress.trim, [0.6, 0.85], true);
        upper(kit, &Front { x: [x0, x1], z: z0, base, high, floors: 1, units: if x1 - x0 > 6.4 { 2 } else { 1 }, named: false }, &dress, &self.dice.fork(5));
        let window = Fill::Window { frame: dress.frame, panes: [2, 1] };
        let from = if face == Face::Gallery { z0 + 1.2 } else { z0 };
        let shade = Shade { ground: None, eaves: Some(base + high) };
        for (from, to) in [(vec2(x1, from), vec2(x1, z1)), (vec2(x1, z1), vec2(x0, z1)), (vec2(x0, z1), vec2(x0, from))] {
            let middle = Opening::new(0.55 * from.distance(to), 0.9, 0.95, 1.15, window);
            kit.wall(&Wall { from, to, low: base, high: base + high, paint: dress.wall, shade, thick: 0.12 }, &[middle]);
        }
        let walls = vec2(0.5 * (x1 - x0), 0.5 * (z1 - z0));
        let half = walls + front.range(0.45, 0.75);
        kit.hip(&Roof {
            middle: vec2(0.0, 0.5 * (z0 + z1)),
            half,
            eaves: base + high,
            rise: half.min_element() * front.range(0.5, 0.7),
            cover: self.style.roof,
            thick: 0.05,
            under: Under::Soffit(walls, self.style.soffit),
            board: self.style.board,
            ridge: self.style.ridge,
            crown: None,
        });
        let reach = z0 - self.step + front.range(-0.1, 0.3);
        let edge = kit.awning(x0 - 0.05, x1 + 0.05, z0 - 0.05, top - 0.05, reach, front);
        // On the edge of the awning, so that nobody has it before a window.
        kit.sign(vec3(0.0, edge + 0.03 + 0.125 * size, z0 - 0.06 - reach), size, self.sign, true);
        kit.hook(vec3(x0 + 0.2, base + 0.2, z0 - 0.1));
    }

    /// What stands on the step and before it.
    fn outside(&self, kit: &mut Kit<'_>) {
        let ([_, z0, ..], [a, b], [p, q]) = (self.outline, self.shop, self.rest());
        let (floor, wide) = (self.floor, b - a);
        let mut plan = self.dice.fork(10);
        // Everything for the shop stands away from the door of the home.
        let away = if p > a { -1.0 } else { 1.0 };
        let outer = if away < 0.0 { a } else { b };
        match self.trade {
            // One eats at the counter. A bar has stools of its own.
            Trade::Stall => {
                let colour = plan.pick(&[[196, 60, 52], [44, 92, 158], [226, 226, 220], [40, 118, 84]]);
                let count = ((wide - 1.3) / 0.62).floor().clamp(2.0, 5.0) as usize;
                let own = plan.fork(1);
                kit.furnished(|kit| {
                    let mut dice = own;
                    for seat in 0..count {
                        let place = vec3(outer - away * (0.45 + 0.62 * seat as f32), floor, z0 - 0.42 + dice.range(-0.05, 0.05));
                        kit.prop_there(Prop::Stool, place, dice.range(-0.4, 0.4), 0.6, Some(Dye::Colour(colour)));
                    }
                });
                kit.customer(vec3(outer - away * (wide - 0.45), floor, z0 - 0.55), Vec2::Y);
            }
            Trade::Daily | Trade::Kiosk if wide > 3.5 => {
                if plan.chance(0.55) {
                    // Ice cream, which one takes out of the chest oneself.
                    kit.furnished(|kit| kit.prop_shaded(Prop::IceChest, vec3(outer - away * 0.78, floor, z0 - 0.5), PI, 0.7));
                } else {
                    kit.goods([outer - away * if away < 0.0 { 0.2 } else { 1.5 }, z0 - 0.45, outer - away * if away < 0.0 { 1.5 } else { 0.2 }, z0 - 0.3], floor, 3, &mut plan.fork(2));
                }
            }
            Trade::Tools => {
                kit.goods([outer - away * if away < 0.0 { 0.2 } else { 1.5 }, z0 - 0.45, outer - away * if away < 0.0 { 1.5 } else { 0.2 }, z0 - 0.3], floor, 2, &mut plan.fork(2));
            }
            _ => {}
        }
        // Beside the door of the home, at its hinges.
        let corner = if away < 0.0 { q - 0.2 } else { p + 0.2 };
        if q - p > 1.7 && plan.chance(0.6) {
            // Gas in green bottles, the smallest that one can buy.
            let count = 2 + plan.below(3);
            kit.furnished(|kit| {
                for one in 0..count {
                    let place = vec3(corner + away * 0.3 * (one % 2) as f32, floor, z0 - 0.2 - 0.29 * (one / 2) as f32);
                    kit.prop_there(Prop::GasTank, place, 0.7 * one as f32, 0.6, Some(Dye::Colour([104, 158, 84])));
                }
            });
        }
        if plan.chance(0.65) {
            kit.canang(vec3(plan.range(p + 0.35, q - 0.35), floor, self.step + 0.24), 1 + plan.below(2), &plan.fork(3));
        }
        if self.step > 2.3 {
            let bays = ((self.lot.width - 1.0) / 0.95) as usize;
            for bay in 0..bays {
                kit.bay(vec3((bay as f32 + 0.5 - 0.5 * bays as f32) * 0.95, 0.0, self.step - 1.15));
            }
        }
    }
}
