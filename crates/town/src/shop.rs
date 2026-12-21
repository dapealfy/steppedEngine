//! Buildings for business: rows of shops with homes above, food stalls, mini
//! markets, guesthouses, offices and cafés.

use glam::{Vec2, Vec3, vec2, vec3};

use crate::carving::{GateRoof, Masonry};
use crate::dice::Dice;
use crate::home::garden;
use crate::layout::Lot;
use crate::mesh::{Kit, Paint, look};
use crate::parts::{Fill, Opening, Rail, Shade, Wall};
use crate::roof::{Crown, Roof, Under};
use crate::style::Style;

/// How many wide signs there are, 16 on a page, and how many square ones on the
/// page after those. They match scripts/make-signs.py.
const WIDE_SIGNS: usize = 48;
const SQUARE_SIGNS: usize = 16;

/// Signs that suit different kinds of business, by their number.
const FOOD: [usize; 13] = [0, 12, 16, 17, 18, 32, 33, 34, 39, 41, 45, 0, 12];
const GOODS: [usize; 15] = [1, 6, 15, 19, 22, 23, 26, 27, 13, 35, 37, 1, 6, 19, 32];
const SERVICES: [usize; 17] = [2, 3, 4, 5, 7, 8, 14, 24, 25, 28, 29, 30, 31, 36, 40, 42, 47];

impl Kit<'_> {
    /// A sign on a wall or a board, four times as wide as high.
    pub fn sign(&mut self, middle: Vec3, wide: f32, which: usize, both_sides: bool) {
        if !self.sees(wide * 0.3) {
            return;
        }
        let which = which % WIDE_SIGNS;
        let (page, spot) = (which / 16, which % 16);
        let (u, v) = ((spot % 2) as f32 * 0.5, (spot / 2) as f32 * 0.125);
        // A little inside its edges, so that no other sign shows.
        let part = [u + 0.004, v + 0.004, u + 0.496, v + 0.121];
        self.board(middle, vec2(wide, wide * 0.25), page as u8, part, both_sides);
    }

    pub fn square_sign(&mut self, middle: Vec3, side: f32, which: usize, both_sides: bool) {
        if !self.sees(side) {
            return;
        }
        let which = which % SQUARE_SIGNS;
        let (u, v) = ((which % 4) as f32 * 0.25, (which / 4) as f32 * 0.25);
        let part = [u + 0.004, v + 0.004, u + 0.246, v + 0.246];
        self.board(middle, vec2(side, side), 3, part, both_sides);
    }

    fn board(&mut self, middle: Vec3, size: Vec2, page: u8, part: [f32; 4], both_sides: bool) {
        let half = 0.5 * size;
        let paint = Paint::new(look::SIGN, [255; 3]).with([page, 0, 0]);
        let deep = 0.07;
        let (low, high) = (middle.y - half.y, middle.y + half.y);
        let (a, b) = (middle.x - half.x, middle.x + half.x);
        let front = middle.z - deep;
        self.picture(vec2(a, front), vec2(b, front), low, high, part, paint);
        let back = if both_sides { middle.z + deep } else { middle.z };
        if both_sides {
            self.picture(vec2(b, back), vec2(a, back), low, high, part, paint);
        }
        if self.sees(0.3) {
            let metal = Paint::new(look::PAINT, [120, 120, 118]).with([80, 0, 0]);
            for (from, to) in [(vec2(b, front), vec2(b, back)), (vec2(a, back), vec2(a, front))] {
                self.upright(from, to, low, high, [0.8, 0.9], metal);
            }
            self.level([a, front, b, back], high, 1.0, metal);
            self.ceiling([a, front, b, back], low, 0.5, metal);
        }
    }

    /// A shop that one can look into: walls, a floor, shelves full of goods, and
    /// a counter. `[x0, z0, x1, z1]` is its inside.
    pub fn stocked(&mut self, [x0, z0, x1, z1]: [f32; 4], floor: f32, high: f32, dice: &mut Dice) {
        let wall = Paint::new(look::PLASTER, dice.pick(&[[200, 196, 186], [190, 204, 206], [206, 192, 160]]));
        let shelves = Paint::new(look::SHELVES, [255; 3]);
        self.level([x0, z0, x1, z1], floor + 0.01, 0.35, Paint::new(look::FLOOR, [190, 186, 176]));
        self.ceiling([x0, z0, x1, z1], high, 0.16, wall);
        let goods = dice.chance(0.8);
        let shift = dice.unit();
        for (from, to) in [(vec2(x1, z1), vec2(x0, z1)), (vec2(x0, z1), vec2(x0, z0)), (vec2(x1, z0), vec2(x1, z1))] {
            // These walls are seen from inside.
            let (a, b) = (to, from);
            let long = a.distance(b);
            self.upright(a, b, floor, high, [0.34, 0.2], wall);
            if goods && self.sees(0.4) {
                let push = crate::mesh::out_of(a, b) * 0.28;
                let along = (b - a) / long * 0.12;
                let top = (floor + 2.1).min(high - 0.1);
                let part = [shift, 0.0, shift + long / 2.1, 1.0];
                self.picture(a + push + along, b + push - along, floor + 0.05, top, part, shelves);
            }
        }
        if self.near() {
            let mut kit = self.little();
            let wood = Paint::new(look::PAINT, dice.pick(&[[150, 104, 66], [206, 202, 194], [70, 96, 130]])).with([70, 0, 0]);
            let x = dice.range(0.3, 0.6);
            let (from, to) = (x0 + (x1 - x0) * x * 0.5, x0 + (x1 - x0) * (x * 0.5 + 0.42));
            kit.block_shaded(vec3(from, floor, z0 + 0.7), vec3(to, floor + 0.95, z0 + 1.25), wood, [0.35, 0.55], false);
            kit.goods([x0 + 0.3, z0 + 0.2, x1 - 0.3, z0 + 0.55], floor, 5, dice);
        }
    }

    /// What a shop puts out in front: crates, sacks, cartons, racks and drums of water.
    pub fn goods(&mut self, [x0, z0, x1, z1]: [f32; 4], floor: f32, count: usize, dice: &mut Dice) {
        let mut kit = self.little();
        let wide = (x1 - x0) / count as f32;
        for one in 0..count {
            if dice.chance(0.2) {
                continue;
            }
            let x = x0 + wide * (one as f32 + dice.range(0.3, 0.7));
            let foot = vec3(x, floor, dice.range(z0, z1));
            match dice.below(6) {
                0 | 1 => {
                    // Crates with fruit in them, one on top of the other.
                    let crate_paint = dice.pick(&[Paint::new(look::WOOD, [150, 116, 78]), Paint::new(look::PAINT, [58, 92, 128]).with([50, 0, 0]), Paint::new(look::PAINT, [128, 60, 48]).with([50, 0, 0])]);
                    let fruit = dice.pick(&[[190, 130, 40], [120, 140, 50], [160, 50, 40], [196, 176, 90]]);
                    for level in 0..1 + dice.below(3) {
                        let foot = foot + Vec3::Y * 0.27 * level as f32;
                        kit.post(foot, vec3(0.5, 0.25, 0.34), crate_paint);
                        kit.post(foot + Vec3::Y * 0.22, vec3(0.44, 0.06, 0.28), Paint::new(look::PARAS, fruit).aged(0.2));
                    }
                }
                2 => {
                    // Sacks of rice.
                    for level in 0..2 + dice.below(3) {
                        let foot = foot + Vec3::Y * 0.13 * level as f32;
                        let turn = 0.03 * (level % 2) as f32;
                        kit.post(foot + vec3(turn, 0.0, -turn), vec3(0.62, 0.13, 0.36), Paint::new(look::PARAS, [206, 198, 176]).aged(0.15));
                    }
                }
                3 => {
                    // Cartons.
                    for level in 0..1 + dice.below(4) {
                        let size = vec3(dice.range(0.36, 0.46), 0.26, dice.range(0.28, 0.34));
                        kit.post(foot + Vec3::Y * 0.26 * level as f32, size, Paint::new(look::PARAS, [164, 126, 88]).aged(0.1));
                    }
                }
                4 => {
                    // A rack.
                    let half = 0.4;
                    let tall = dice.range(1.1, 1.5);
                    let shift = dice.unit();
                    let front = foot.z - 0.14;
                    kit.picture(vec2(x - half, front), vec2(x + half, front), floor + 0.08, floor + tall, [shift, 0.0, shift + 0.42, 0.625], Paint::new(look::SHELVES, [255; 3]));
                    kit.block(vec3(x - half, floor, front + 0.01), vec3(x + half, floor + tall + 0.03, foot.z + 0.14), Paint::new(look::PAINT, [170, 172, 170]).with([80, 0, 0]));
                }
                _ => {
                    let blue = Paint::new(look::PAINT, [86, 140, 176]).with([140, 0, 0]);
                    for drum in 0..2 {
                        let foot = foot + vec3(0.29 * drum as f32 - 0.14, 0.0, 0.0);
                        kit.lathe(foot, &[(0.13, 0.0), (0.135, 0.3), (0.09, 0.37), (0.03, 0.41), (0.03, 0.46), (0.0, 0.46)], 9, blue);
                    }
                }
            }
        }
    }

    /// An awning over a shop: cloth in stripes, or a sheet of iron, on brackets.
    fn awning(&mut self, from: f32, to: f32, z: f32, high: f32, reach: f32, dice: &mut Dice) {
        if !self.sees(0.6) {
            return;
        }
        let cloth = dice.chance(0.55);
        let paint = if cloth {
            let colour = dice.pick(&[[176, 36, 36], [28, 92, 62], [30, 74, 140], [214, 132, 40], [92, 56, 40]]);
            Paint::new(look::CLOTH, colour).with([if dice.chance(0.6) { 2 } else { 0 }, 0, 0])
        } else {
            Style::iron(dice)
        };
        let drop = reach * dice.range(0.22, 0.4);
        let (a, b) = (vec3(from, high, z), vec3(to, high, z));
        let (c, d) = (vec3(from, high - drop, z - reach), vec3(to, high - drop, z - reach));
        self.sheet([a, b], [c, d], paint, paint.shaded(0.7));
        if cloth && self.sees(0.22) {
            let (c, d) = (vec2(c.x, c.z), vec2(d.x, d.z));
            self.upright(c, d, high - drop - 0.24, high - drop, [0.8, 0.9], paint);
        }
        let steel = Paint::new(look::PAINT, [80, 80, 82]).with([70, 0, 0]);
        let mut kit = self.little();
        if reach > 1.7 {
            // Posts at its edge.
            for x in [from + 0.06, to - 0.06] {
                kit.tube(&[vec3(x, -0.1, z - reach + 0.05), vec3(x, high - drop, z - reach + 0.05)], &[0.025], 6, steel);
            }
        } else if kit.near() {
            for x in [from + 0.05, 0.5 * (from + to), to - 0.05] {
                kit.beam(vec3(x, high - 0.75, z), vec3(x, high - drop - 0.02, z - reach + 0.06), 0.03, 0.03, steel);
            }
        }
    }

    /// Plastic chairs and a table, as in front of every food stall.
    pub fn tables(&mut self, [x0, z0, x1, z1]: [f32; 4], floor: f32, count: usize, dice: &mut Dice) {
        if !self.near() {
            return;
        }
        let plastic = Paint::new(look::PAINT, dice.pick(&[[176, 34, 34], [34, 86, 160], [214, 210, 200], [30, 110, 70]])).with([80, 0, 0]);
        let top = Paint::new(look::WOOD, dice.pick(&[[150, 108, 70], [116, 78, 50]]));
        for _ in 0..count {
            let at = vec3(dice.range(x0, x1), floor, dice.range(z0, z1));
            let turn = dice.range(0.0, 1.5);
            let stools = 2 + dice.below(3);
            let mut kit = self.at(at, turn);
            let mut kit = kit.little();
            kit.post(vec3(0.0, 0.70, 0.0), vec3(1.0, 0.04, 0.62), top);
            for (x, z) in [(-0.42, -0.24), (0.42, -0.24), (0.42, 0.24), (-0.42, 0.24)] {
                kit.post(vec3(x, 0.0, z), vec3(0.045, 0.70, 0.045), top);
            }
            for stool in 0..stools {
                let side = if stool % 2 == 0 { -1.0 } else { 1.0 };
                let x = if stool < 2 { -0.24 } else { 0.26 };
                let foot = vec3(x, 0.0, side * 0.62);
                kit.lathe(foot, &[(0.17, 0.0), (0.13, 0.40), (0.15, 0.42), (0.15, 0.45), (0.0, 0.45)], 8, plastic);
            }
        }
    }
}

/// Shops side by side, each with its own colours, and homes above them.
pub fn shophouses(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    let mut plan = dice.fork(2);
    let (half, depth) = (0.5 * lot.width, lot.depth);
    kit.yard(lot, Paint::new(look::CONCRETE, [158, 154, 146]).aged(0.6));
    let units = (lot.width / 4.6).round().max(1.0) as usize;
    let wide = lot.width / units as f32;
    // A row was built in one go, or house by house.
    let together = plan.chance(0.4);
    let shared = Style::new(&dice.fork(1), &lot.manner, plan.chance(lot.manner.tradition));
    let most = lot.manner.floors.round().clamp(2.0, 4.0) as u32;
    let common = 2 + u32::from(most > 2 && plan.chance(0.5 * lot.manner.urban + 0.1));
    // As many steps as it takes from the street up to the shops.
    let drop = lot.street - lot.level;
    let steps = ((-drop + 0.08) / 0.17).round().max(1.0);
    let z0 = 0.35 + 0.28 * (steps - 1.0);
    let deep = plan.range(9.0, 12.0).min(depth - z0 - 1.2);
    let ground_high = plan.range(3.3, 3.8);
    let upper_high = plan.range(3.0, 3.3);
    let mut left = 0;
    while left < units {
        // Neighbours that share a roof and a face.
        let count = if together { units } else { 1 + plan.below(2) }.min(units - left);
        let own = dice.fork(100 + left as u32);
        let style = if together { shared } else { Style::new(&own, &lot.manner, own.fork(1).chance(0.6 * lot.manner.tradition)) };
        let floors = if together { common } else { 2 + u32::from(most > 2 && own.fork(2).chance(0.45)) + u32::from(most > 3 && own.fork(3).chance(0.3)) };
        let x0 = -half + left as f32 * wide;
        let x1 = x0 + count as f32 * wide;
        block_of_shops(kit, &own, &style, [x0, z0, x1, z0 + deep], count, floors, [ground_high, upper_high], lot);
        left += count;
    }
    kit.way_in(-half, half);
    if kit.sees(0.4) {
        let paint = Paint::new(look::FLOOR, [170, 164, 152]);
        let rise = (0.08 - drop) / steps;
        for step in 0..steps as usize {
            let front = -0.15 + 0.28 * step as f32;
            kit.block(vec3(-half, drop - 0.4, front), vec3(half, drop + rise * (step + 1) as f32, z0 + 0.02), paint);
        }
    }
    if !lot.inner {
        // Customers park on the pavement, wherever there is a gap.
        let mut parked = dice.fork(31);
        let mut x = -half + parked.range(0.3, 2.0);
        while x < half - 1.6 {
            let count = 1 + parked.below(4);
            let wide = 0.72 * count as f32;
            if x + wide < half - 0.3 && parked.chance(0.35 + 0.35 * lot.manner.urban) {
                let turn = parked.sign() * parked.range(0.0, 0.5);
                kit.scooters(vec3(x, drop, -0.98), vec3(x + wide, drop, -0.98), count, turn, &mut parked);
            }
            x += wide + parked.range(1.2, 4.0);
        }
        if parked.chance(0.22) {
            let sign = parked.pick(&[16, 34, 17, 33]);
            kit.food_cart(vec3(parked.range(-half + 1.2, half - 1.2), drop, -0.75), 0.0, sign, &mut parked);
        }
    }
    if depth - z0 - deep > 1.6 {
        let mut back = dice.fork(7);
        kit.compound_wall(vec2(half - 0.1, z0 + deep), vec2(half - 0.1, depth - 0.1), 2.0, &shared.masonry, false);
        kit.compound_wall(vec2(half - 0.1, depth - 0.1), vec2(-half + 0.1, depth - 0.1), 2.0, &shared.masonry, false);
        kit.compound_wall(vec2(-half + 0.1, depth - 0.1), vec2(-half + 0.1, z0 + deep), 2.0, &shared.masonry, false);
        // Sheds and kitchens under sheets of iron.
        for unit in 0..units {
            if !back.chance(0.6) {
                continue;
            }
            let x = -half + unit as f32 * wide;
            let z = z0 + deep;
            let reach = back.range(2.0, 4.5).min(depth - z - 0.5);
            let iron = Style::iron(&mut back);
            let wall = Paint::new(look::PLASTER, [178, 172, 160]).aged(0.85);
            kit.walls([x + 0.15, z, x + wide - 0.15, z + reach], [0.0, 2.3], wall, Shade { ground: Some(0.0), eaves: Some(2.4) }, [&[], &[], &[Opening::new(0.5 * wide, 0.9, 0.0, 2.0, Fill::Door(shared.door))], &[]]);
            kit.sheet([vec3(x, 2.9, z), vec3(x + wide, 2.9, z)], [vec3(x, 2.3, z + reach + 0.4), vec3(x + wide, 2.3, z + reach + 0.4)], iron, iron.shaded(0.7));
        }
        garden(kit, &mut back, [-half + 0.8, (z0 + deep + 2.0).min(depth - 1.0), half - 0.8, depth - 0.8], units / 2);
    }
}

#[allow(clippy::too_many_arguments)]
fn block_of_shops(
    kit: &mut Kit<'_>,
    dice: &Dice,
    style: &Style,
    [x0, z0, x1, z1]: [f32; 4],
    units: usize,
    floors: u32,
    [ground_high, upper_high]: [f32; 2],
    lot: &Lot,
) {
    let wide = (x1 - x0) / units as f32;
    let floor = 0.1;
    let sign_high = 0.95;
    let trim = style.trim;
    let wall = style.wall;
    let top = floor + ground_high + upper_high * (floors - 1) as f32;
    let mut plan = dice.fork(5);
    let mut last_sign = usize::MAX;
    let ornate = plan.chance(0.3 + 0.6 * lot.manner.tradition);
    // Shops: a pier on each side, and between them whatever the shop has.
    for unit in 0..units {
        let mut shop = dice.fork(200 + unit as u32);
        let (a, b) = (x0 + unit as f32 * wide, x0 + (unit + 1) as f32 * wide);
        let clear = [a + 0.18, b - 0.18];
        let head = floor + ground_high - sign_high;
        let state = shop.weigh(&[(0, 3.0), (1, 2.2), (2, 2.0), (3, 0.8)]);
        let span = clear[1] - clear[0];
        let paint = Paint::new(look::SHUTTER, shop.pick(&[[126, 134, 138], [70, 104, 140], [92, 122, 98], [150, 142, 124], [138, 60, 50], [180, 178, 170]])).aged(shop.range(0.2, 0.9));
        let shade = Shade { ground: Some(floor), eaves: Some(head + 0.5) };
        let front = Wall { from: vec2(clear[0], z0 + 0.12), to: vec2(clear[1], z0 + 0.12), low: floor, high: head, paint: wall, shade, thick: 0.05 };
        let inside = [clear[0], z0 + 0.16, clear[1], z0 + 4.6];
        match state {
            // Closed.
            0 => kit.wall(&front, &[Opening::new(0.5 * span, span, 0.0, head - floor, Fill::Shutter(paint, 0.0))]),
            // Open to the street.
            1 => {
                if kit.sees(0.3) {
                    kit.stocked(inside, floor, head, &mut shop);
                    let rolled = head - 0.35;
                    kit.block_shaded(vec3(clear[0], rolled, z0 + 0.1), vec3(clear[1], head, z0 + 0.4), paint, [0.5, 0.6], true);
                } else {
                    kit.wall(&front, &[Opening::new(0.5 * span, span, 0.0, head - floor, Fill::Open)]);
                }
            }
            // Half shut.
            3 => {
                let up = shop.range(0.35, 0.62);
                if kit.sees(0.3) {
                    kit.stocked(inside, floor, head, &mut shop);
                    let edge = floor + (head - floor) * up;
                    kit.picture(front.from, front.to, edge, head, [0.0, 0.0, span, head - edge], paint);
                } else {
                    kit.wall(&front, &[Opening::new(0.5 * span, span, 0.0, head - floor, Fill::Shutter(paint, up))]);
                }
            }
            // Windows and a glass door.
            _ => {
                let door = Opening::new(span * 0.24, span * 0.40, 0.0, head - floor - 0.25, Fill::GlassDoor { frame: style.frame, panes: 2 });
                let window = Opening::new(span * 0.71, span * 0.48, 0.45, head - floor - 0.7, Fill::Window { frame: style.frame, panes: [2, 1] });
                kit.wall(&front, &[door, window]);
            }
        }
        // The board above, with the shop's sign.
        let z = z0 + 0.02;
        kit.upright(vec2(a, z), vec2(b, z), head, floor + ground_high, [0.75, 0.9], wall.shaded(0.94));
        let kinds: &[usize] = match shop.below(3) {
            0 => &FOOD,
            1 => &GOODS,
            _ => &SERVICES,
        };
        let mut sign = shop.pick(kinds);
        while sign == last_sign {
            sign = shop.pick(kinds);
        }
        last_sign = sign;
        let size = (span * shop.range(0.78, 1.0)).min((sign_high - 0.1) * 4.0);
        if shop.chance(0.9) {
            kit.sign(vec3(0.5 * (a + b), head + 0.5 * sign_high, z), size, sign, false);
        }
        if shop.chance(0.4) && kit.sees(0.5) {
            // Another one sticks out above the pavement.
            let mut side = kit.at(vec3(b - 0.1, head + 1.25, z0 - 0.62), std::f32::consts::FRAC_PI_2);
            side.square_sign(Vec3::ZERO, 0.85, shop.below(SQUARE_SIGNS), true);
        }
        if shop.chance(0.55) {
            kit.awning(a + 0.05, b - 0.05, z0, head + 0.05, shop.range(1.0, 1.7), &mut shop);
        }
        if state == 1 && kit.near() {
            // What does not fit inside stands on the pavement.
            kit.goods([clear[0] + 0.2, z0 - 0.3, clear[1] - 0.2, z0 - 0.02], 0.08, 4, &mut shop);
        }
    }
    for pier in 0..=units {
        let x = (x0 + pier as f32 * wide).clamp(x0 + 0.17, x1 - 0.17);
        let body = if ornate { style.masonry } else { Masonry { body: trim, trim, foot: trim } };
        let mut at = kit.at(vec3(x, floor, z0 + 0.16), 0.0);
        at.pillar(Vec3::ZERO, vec2(0.17, 0.16), ground_high - sign_high, &body, 0.0);
    }

    // The floors above.
    let mut base = floor + ground_high;
    let kind = plan.below(4);
    for level in 1..floors {
        let high = upper_high;
        let shade = Shade { ground: None, eaves: Some(base + high + if level + 1 == floors { 0.2 } else { 1.0 }) };
        let recessed = kind == 1 || kind == 3;
        let face = if recessed { z0 + 1.15 } else { z0 };
        kit.block_shaded(vec3(x0, base - 0.12, z0 - 0.08), vec3(x1, base + 0.06, z0 + 1.2), trim, [0.6, 0.85], true);
        for unit in 0..units {
            let mut rooms = dice.fork(300 + unit as u32 + 20 * level);
            let (a, b) = (x0 + unit as f32 * wide, x0 + (unit + 1) as f32 * wide);
            let window = |at: f32, wide: f32, tall: f32, sill: f32| Opening::new(at, wide, sill, tall, Fill::Window { frame: style.frame, panes: [2, 1] });
            let openings = if recessed {
                vec![Opening::new(0.3 * wide, 1.3, 0.05, 2.25, Fill::GlassDoor { frame: style.frame, panes: 2 }), window(0.74 * wide, 1.1, 1.3, 0.9)]
            } else if kind == 0 {
                let arch = if ornate { 0.35 } else { 0.0 };
                vec![window(0.27 * wide, 1.05, 1.6, 0.8).arched(arch), window(0.73 * wide, 1.05, 1.6, 0.8).arched(arch)]
            } else {
                vec![window(0.5 * wide, wide * 0.62, 1.55, 0.85)]
            };
            kit.wall(&Wall { from: vec2(a, face), to: vec2(b, face), low: base + 0.06, high: base + high, paint: wall, shade, thick: 0.12 }, &openings);
            if recessed {
                kit.upright(vec2(a, z0 + 1.15), vec2(a, z0), base, base + high, [0.6, 0.5], wall.shaded(0.95));
                let rail = [Rail::Bars, Rail::Balusters, Rail::Wall][plan.fork(4).below(3)];
                let paint = if rail == Rail::Bars { style.rail } else { trim };
                kit.railing(vec3(a + 0.05, base + 0.06, z0 + 0.04), vec3(b - 0.05, base + 0.06, z0 + 0.04), 0.95, paint, rail);
                if rooms.chance(0.5) && kit.near() {
                    // Washing on a line.
                    let mut wash = kit.little();
                    let y = base + 1.9;
                    for one in 0..5 {
                        let x = a + 0.5 + one as f32 * 0.62;
                        let colour = rooms.pick(&[[214, 210, 200], [60, 90, 140], [180, 60, 60], [90, 130, 100], [220, 180, 90], [50, 50, 56]]);
                        let cloth = Paint::new(look::CLOTH, colour);
                        let drop = rooms.range(0.5, 0.85);
                        wash.upright(vec2(x, z0 + 0.5), vec2(x + 0.5, z0 + 0.5), y - drop, y, [0.6, 0.7], cloth);
                    }
                }
            } else if rooms.chance(0.6) {
                let x = 0.5 * (a + b) + rooms.range(-0.3, 0.3) * wide;
                kit.cooler(vec3(x, base + 0.12, face));
            }
        }
        if recessed {
            kit.ceiling([x0, z0, x1, z0 + 1.15], base + high - 0.02, 0.3, style.soffit);
            kit.block_shaded(vec3(x0, base + high - 0.3, z0), vec3(x1, base + high, z0 + 0.16), trim, [0.7, 0.85], true);
        } else if ornate && kit.near() {
            kit.band(vec2(x0 + 0.1, z0 - 0.012), vec2(x1 - 0.1, z0 - 0.012), base + high - 0.42, base + high - 0.1, 0, style.masonry.trim);
        }
        if ornate {
            for pier in 0..=units {
                let x = (x0 + pier as f32 * wide).clamp(x0 + 0.16, x1 - 0.16);
                kit.pillar(vec3(x, base + 0.06, z0 + 0.02), vec2(0.15, 0.13), high - 0.1, &style.masonry, 0.0);
            }
        }
        base += high;
    }
    // Sides and back are plain, with stains from the rain.
    let plain = wall.aged((style.age + 0.3).min(1.0));
    let mut backs = dice.fork(9);
    let rows: Vec<Opening> = (0..units)
        .map(|it| Opening::new((it as f32 + 0.5) * wide, 0.9, ground_high + 0.9, 1.1, Fill::Window { frame: style.frame, panes: [2, 1] }))
        .collect();
    let shade = Shade { ground: Some(floor), eaves: None };
    kit.wall(&Wall { from: vec2(x1, z1), to: vec2(x0, z1), low: 0.0, high: top, paint: plain, shade, thick: 0.1 }, &rows);
    // The walls at both ends of the row can be seen from far away. Some have
    // windows, others carry a painted advertisement.
    let end = 0.5 * lot.width - 0.1;
    let deep = z1 - z0;
    for (side, from, to) in [(1.0, vec2(x1, z0), vec2(x1, z1)), (-1.0, vec2(x0, z1), vec2(x0, z0))] {
        let wall = Wall { from, to, low: -0.3, high: top, paint: plain, shade, thick: 0.1 };
        let outer = if side > 0.0 { x1 > end } else { x0 < -end };
        let mut some = dice.fork(if side > 0.0 { 41 } else { 42 });
        let mut windows = Vec::new();
        let kind = some.below(5);
        if outer && kind < 3 {
            for level in 1..floors {
                let sill = 0.3 + floor + ground_high + upper_high * (level - 1) as f32 + 1.0;
                let count = 2 + some.below(2);
                for one in 0..count {
                    let at = deep * (one as f32 + 0.5) / count as f32;
                    windows.push(Opening::new(at, 1.0, sill, 1.2, Fill::Window { frame: style.frame, panes: [2, 1] }));
                }
            }
        }
        kit.wall(&wall, &windows);
        if outer && kind >= 3 && kit.sees(1.2) {
            let sign = some.pick(&[1, 6, 8, 14, 19, 25, 26, 36]);
            let size = (deep * some.range(0.6, 0.85)).min(8.0);
            let y = floor + ground_high + 0.5 * (top - floor - ground_high) - 0.1;
            let turn = if side > 0.0 { -std::f32::consts::FRAC_PI_2 } else { std::f32::consts::FRAC_PI_2 };
            let x = if side > 0.0 { x1 } else { x0 };
            kit.at(vec3(x, y, 0.5 * (z0 + z1)), turn).sign(Vec3::ZERO, size, sign, false);
        }
    }

    // A hipped roof with its ornaments, or a flat one behind a crowned parapet.
    if plan.chance(0.55) {
        let walls = vec2(0.5 * (x1 - x0), 0.5 * (z1 - z0));
        let half = walls + vec2(0.35, 0.7);
        kit.hip(&Roof {
            middle: vec2(0.5 * (x0 + x1), 0.5 * (z0 + z1)),
            half,
            eaves: top,
            rise: half.min_element() * plan.range(0.5, 0.7),
            cover: style.roof,
            thick: 0.06,
            under: Under::Soffit(walls, style.soffit),
            board: style.board,
            ridge: style.ridge,
            crown: ornate.then_some(Crown { paint: style.crown, finial: 0.7, horns: 0.55 }),
        });
    } else {
        let wall_high = plan.range(0.6, 1.1);
        kit.flat([x0, z0, x1, z1], top, wall_high, Paint::new(look::CONCRETE, [150, 146, 138]).aged(0.8), wall);
        if ornate {
            for pier in 0..=units {
                let x = (x0 + pier as f32 * wide).clamp(x0 + 0.2, x1 - 0.2);
                kit.pillar(vec3(x, top, z0 + 0.1), vec2(0.18, 0.16), wall_high + 0.15, &style.masonry, 0.6);
            }
            let middle = 0.5 * (x0 + x1);
            if kit.sees(1.2) {
                kit.at(vec3(middle, top + wall_high, z0 + 0.1), 0.0).steeple(Vec3::ZERO, vec2(0.85, 0.16), 1.1, &style.masonry);
            }
        }
        for unit in 0..units {
            if backs.chance(0.7) {
                let x = x0 + (unit as f32 + 0.5) * wide;
                let stand = backs.range(0.2, 1.4);
                let foot = vec3(x, top, z1 - backs.range(1.2, 3.0));
                if kit.sees(1.0) {
                    let block = Paint::new(look::BRICK, [150, 84, 62]).aged(0.7);
                    kit.post(foot, vec3(0.9, stand, 0.9), block);
                }
                kit.water_tank(foot + Vec3::Y * stand, &mut backs);
            }
        }
    }
    for unit in 0..units {
        kit.hook(vec3(x0 + (unit as f32 + 0.85) * wide, floor + ground_high + 0.35, z0 - 0.1));
    }
}

/// A food stall or a small shop under a sheet of iron, with a home behind it.
pub fn warung(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    let mut plan = dice.fork(2);
    let mut style = Style::new(&dice.fork(1), &lot.manner, plan.chance(0.4));
    if plan.chance(0.5) {
        style.roof = Style::iron(&mut plan);
        style.ridge = Paint { look: look::PAINT, ..style.roof.shaded(0.85) };
    }
    let (half, depth) = (0.5 * lot.width, lot.depth);
    kit.yard(lot, Paint::new(look::CONCRETE, [156, 150, 140]).aged(0.7));
    kit.way_in(-half, half);
    let (x0, x1) = (-half + 0.3, half - 0.3);
    let z0 = plan.range(1.4, 2.4);
    let deep = plan.range(4.0, 6.0).min(depth - z0 - 1.0);
    let z1 = z0 + deep;
    let floor = 0.12;
    let top = floor + plan.range(2.5, 2.9);
    let food = plan.chance(0.65);
    let wall = plan.weigh(&[(style.wall, 3.0), (Paint::new(look::BAMBOO, [176, 148, 104]).aged(0.4), 1.4), (Paint::new(look::WOOD, [122, 92, 66]).aged(0.6), 1.0)]);
    kit.block(vec3(x0, -0.5, z0 - 1.2), vec3(x1, floor, z1), Paint::new(look::FLOOR, [150, 76, 60]).aged(0.6));
    let long = x1 - x0;
    let shade = Shade { ground: Some(floor), eaves: Some(top) };
    let gap = long * plan.range(0.6, 0.8);
    let counter = 0.95;
    if kit.sees(0.35) {
        // Open above a counter.
        let from = x0 + 0.15;
        kit.stocked([from, z0 + 0.1, from + gap, z0 + 2.4], floor, top - 0.15, &mut dice.fork(3));
        let tiles = Paint::new(look::FLOOR, plan.pick(&[[196, 190, 178], [120, 150, 160], [170, 90, 70]]));
        kit.block_shaded(vec3(from, floor, z0 - 0.35), vec3(from + gap * 0.62, floor + counter, z0 + 0.12), tiles, [0.6, 0.85], false);
        if food {
            // Dishes behind glass.
            let case = Paint::new(look::JOINERY, [196, 194, 186]).with([40, 40, 0]);
            let (a, b) = (from + 0.15, from + gap * 0.42);
            kit.block_shaded(vec3(a, floor + counter, z0 - 0.3), vec3(b, floor + counter + 0.55, z0 + 0.05), case, [0.7, 0.9], false);
        }
        kit.wall(&Wall { from: vec2(from + gap, z0), to: vec2(x1, z0), low: floor, high: top, paint: wall, shade, thick: 0.1 }, &[Opening::new(0.5 * (x1 - from - gap), 0.85, 0.0, 2.05, Fill::Door(style.door))]);
        kit.upright(vec2(x0, z0), vec2(from, z0), floor, top, [0.7, 0.5], wall);
        kit.upright(vec2(x0, z0), vec2(x1, z0), top - 0.15, top, [0.5, 0.5], wall);
    } else {
        kit.wall(&Wall { from: vec2(x0, z0), to: vec2(x1, z0), low: floor, high: top, paint: wall, shade, thick: 0.1 }, &[Opening::new(0.15 + 0.5 * gap, gap, counter, top - floor - counter - 0.2, Fill::Open)]);
    }
    let side = [Opening::new(0.6 * deep, 0.8, 1.1, 0.9, Fill::Window { frame: style.frame, panes: [2, 1] })];
    kit.wall(&Wall { from: vec2(x1, z0), to: vec2(x1, z1), low: 0.0, high: top, paint: wall, shade, thick: 0.1 }, &side);
    kit.wall(&Wall { from: vec2(x1, z1), to: vec2(x0, z1), low: 0.0, high: top, paint: wall, shade, thick: 0.1 }, &[]);
    kit.wall(&Wall { from: vec2(x0, z1), to: vec2(x0, z0), low: 0.0, high: top, paint: wall, shade, thick: 0.1 }, &side);
    let walls = vec2(0.5 * long, 0.5 * deep);
    kit.gable(
        &Roof {
            middle: vec2(0.0, 0.5 * (z0 + z1)),
            half: walls + vec2(0.35, 0.5),
            eaves: top,
            rise: (walls.y + 0.5) * plan.range(0.4, 0.7),
            cover: style.roof,
            thick: 0.05,
            under: Under::Soffit(walls, style.soffit),
            board: style.board,
            ridge: style.ridge,
            crown: None,
        },
        wall,
    );
    // The awning over the tables, almost down to the street.
    let mut front = dice.fork(4);
    let reach = (z0 + front.range(-0.1, 0.5)).max(1.75);
    kit.awning(x0 - 0.1, x1 + 0.1, z0 - 0.05, top - 0.05, reach, &mut front);
    let sign = front.pick(if food { &FOOD } else { &GOODS });
    let size = (long * 0.72).min(3.4);
    if front.chance(0.5) {
        // On top of the roof's edge, on two posts.
        let y = top + 0.5 + 0.125 * size;
        kit.sign(vec3(0.0, y, z0 - 0.62), size, sign, true);
        let steel = Paint::new(look::PAINT, [90, 90, 92]).with([60, 0, 0]);
        for x in [-0.4 * size, 0.4 * size] {
            kit.little().beam(vec3(x, top - 0.1, z0 - 0.62), vec3(x, y, z0 - 0.62), 0.05, 0.05, steel);
        }
    } else {
        kit.sign(vec3(0.0, top - 0.35 - 0.125 * size, z0 - reach + 0.12), size, sign, true);
    }
    if food {
        kit.tables([x0 + 0.7, z0 - 0.95, x1 - 0.7, z0 - 0.75], floor, 2, &mut front);
    }
    if kit.near() && front.chance(0.6) {
        // Gas bottles, green ones as everywhere in Indonesia.
        let green = Paint::new(look::PAINT, [92, 150, 60]).with([70, 0, 0]);
        for one in 0..3 {
            let foot = vec3(x1 - 0.35 - 0.34 * one as f32, floor, z0 - 0.3);
            kit.little().lathe(foot, &[(0.12, 0.0), (0.15, 0.06), (0.15, 0.26), (0.08, 0.36), (0.08, 0.44), (0.0, 0.44)], 10, green);
        }
    }
    kit.hook(vec3(x0 + 0.2, top + 0.1, z0 - 0.4));
    if !lot.inner {
        let mut parked = dice.fork(31);
        let count = parked.below(4);
        let drop = lot.street - lot.level;
        kit.scooters(vec3(x0 + 0.5, drop, -0.95), vec3(x0 + 0.5 + 0.75 * count as f32, drop, -0.95), count, 0.2, &mut parked);
    }
    let mut green = dice.fork(6);
    garden(kit, &mut green, [-half + 0.8, z1 + 0.8, half - 0.8, depth - 0.8], 4);
}

/// A small supermarket with glass across its front and a wide band of colour.
pub fn mini_mart(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    let mut plan = dice.fork(2);
    let style = Style::new(&dice.fork(1), &lot.manner, false);
    let (half, depth) = (0.5 * lot.width, lot.depth);
    kit.yard(lot, Paint::new(look::PAVERS, [150, 146, 138]).aged(0.5));
    kit.ramp(lot, -half + 0.6, half - 0.6);
    let z0 = (0.32 * depth).clamp(4.5, 7.0);
    let z1 = (z0 + plan.range(9.0, 12.0)).min(depth - 0.8);
    let (x0, x1) = (-half + 0.9, half - 0.9);
    let (floor, top) = (0.18, 4.1);
    let white = Paint::new(look::PLASTER, [226, 224, 216]).aged(0.3);
    let long = x1 - x0;
    let frame = Paint::new(look::JOINERY, [206, 206, 202]);
    kit.block(vec3(x0 - 0.1, -0.4, z0 - 1.3), vec3(x1 + 0.1, floor, z1), Paint::new(look::FLOOR, [186, 182, 172]));
    let front = Wall { from: vec2(x0, z0), to: vec2(x1, z0), low: floor, high: top, paint: white, shade: Shade { ground: Some(floor), eaves: Some(3.2) }, thick: 0.08 };
    let glass = Opening::new(0.5 * long, long - 0.8, 0.05, 2.65, Fill::GlassDoor { frame, panes: (long / 1.4) as u8 });
    kit.wall(&front, &[glass]);
    let shade = Shade { ground: Some(0.0), eaves: None };
    for (from, to) in [(vec2(x1, z0), vec2(x1, z1)), (vec2(x1, z1), vec2(x0, z1)), (vec2(x0, z1), vec2(x0, z0))] {
        kit.wall(&Wall { from, to, low: 0.0, high: top, paint: white.aged(0.6), shade, thick: 0.1 }, &[]);
    }
    // The band runs around the front and sticks out over the entrance.
    let colours = plan.pick(&[[[198, 28, 36], [22, 78, 160], [240, 196, 40]], [[26, 118, 70], [236, 120, 36], [240, 240, 236]], [[24, 70, 150], [240, 200, 50], [204, 40, 40]]]);
    let reach = 1.2;
    let (low, high) = (2.95, 3.95);
    let tall = (high - low) / 3.0;
    for (stripe, colour) in colours.into_iter().enumerate() {
        let paint = Paint::new(look::PAINT, colour).with([120, 0, 0]);
        let y = high - tall * (stripe + 1) as f32;
        kit.block_shaded(vec3(x0 - 0.15, y, z0 - reach), vec3(x1 + 0.15, y + tall, z0), paint, [0.85, 0.95], stripe == 2);
    }
    kit.sign(vec3(0.0, 0.5 * (low + high), z0 - reach - 0.01), 3.7, 15, false);
    if plan.chance(0.5 + 0.4 * lot.manner.tradition) {
        // The council wants Balinese roofs, even here.
        let walls = vec2(0.5 * long, 0.5 * (z1 - z0));
        kit.hip(&Roof {
            middle: vec2(0.0, 0.5 * (z0 + z1)),
            half: walls + 0.5,
            eaves: top,
            rise: (walls.min_element() + 0.5) * 0.55,
            cover: style.roof,
            thick: 0.06,
            under: Under::Soffit(walls, white),
            board: white,
            ridge: style.ridge,
            crown: Some(Crown { paint: style.crown, finial: 0.75, horns: 0.6 }),
        });
    } else {
        kit.flat([x0, z0, x1, z1], top, 0.35, Paint::new(look::CONCRETE, [150, 146, 138]), white);
    }
    if kit.sees(0.6) {
        // A sign on a pole at the street, and a box with a cash machine.
        let steel = Paint::new(look::PAINT, [170, 172, 174]).with([110, 0, 0]);
        let x = -half + 0.8;
        kit.tube(&[vec3(x, 0.0, 0.6), vec3(x, 5.6, 0.6)], &[0.09, 0.07], 8, steel);
        kit.square_sign(vec3(x, 5.0, 0.6), 1.5, 8, true);
        let box_paint = Paint::new(look::PAINT, [24, 48, 104]).with([110, 0, 0]);
        kit.block(vec3(x1 - 1.6, floor, z0 - 1.15), vec3(x1 - 0.5, 2.35, z0 - 0.02), box_paint);
        kit.square_sign(vec3(x1 - 1.05, 1.85, z0 - 1.16), 0.8, 0, false);
    }
    for one in 0..3 {
        kit.at(vec3(x1, 0.4 + 0.9 * one as f32, z0 + 2.0), -std::f32::consts::FRAC_PI_2).cooler(Vec3::ZERO);
    }
    let mut parked = dice.fork(31);
    let count = 3 + parked.below(6);
    let from = x0 + 1.4;
    kit.scooters(vec3(from, 0.0, z0 - 2.6), vec3((from + 0.75 * count as f32).min(x1 - 2.0), 0.0, z0 - 2.6), count, 0.0, &mut parked);
    kit.hook(vec3(x1, top - 0.2, z0));
    let mut green = dice.fork(6);
    garden(kit, &mut green, [half - 0.7, 1.0, half - 0.5, z0 - 1.0], 2);
}

/// Rooms along open corridors, on two or three floors under a Balinese roof.
pub fn guesthouse(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    let mut plan = dice.fork(2);
    let style = Style::new(&dice.fork(1), &lot.manner, true);
    let (half, depth) = (0.5 * lot.width, lot.depth);
    kit.yard(lot, Paint::new(look::PAVERS, [156, 148, 136]).aged(0.4));
    let masonry = &style.masonry;
    let high = 1.9;
    let front = 0.35;
    kit.fence_in(lot, high, masonry);
    if lot.inner {
        kit.compound_wall(vec2(-half + 0.1, front), vec2(-1.0, front), high, masonry, false);
        kit.compound_wall(vec2(1.0, front), vec2(half - 0.1, front), high, masonry, false);
        kit.ramp(lot, -0.9, 0.9);
    } else {
        // A split gate wide enough for a car, between grand walls.
        let tall = plan.range(4.0, 5.2);
        let passage = 3.2;
        let wing = 0.5 * passage + tall * 0.34 + 0.25;
        kit.at(vec3(0.0, 0.0, front + 0.4), 0.0).split_gate(passage, tall, masonry);
        if half - wing > 0.5 {
            kit.compound_wall(vec2(-half + 0.1, front), vec2(-wing, front), high, masonry, true);
            kit.compound_wall(vec2(wing, front), vec2(half - 0.1, front), high, masonry, true);
        }
        kit.ramp(lot, -1.6, 1.6);
        let mut board = dice.fork(21);
        let sign = board.pick(&[9, 38, 44, 10, 9, 38]);
        kit.sign(vec3(-half * 0.5 - 0.5, high + 0.7, front - 0.1), (half - 1.4).clamp(1.8, 3.2), sign, true);
    }
    let floors = (lot.manner.floors.round() as usize).clamp(2, 3);
    let z0 = (0.26 * depth).clamp(3.8, 7.5);
    let deep = plan.range(7.0, 9.0).min(depth - z0 - 1.5);
    let (x0, x1) = (-half + 1.0, half - 1.0);
    let floor = 0.45;
    let story = 3.1;
    let walk = 1.5;
    let long = x1 - x0;
    let rooms = (long / 3.7).round().max(2.0) as usize;
    let wide = long / rooms as f32;
    kit.block(vec3(x0, -0.5, z0), vec3(x1, floor, z0 + deep), masonry.foot);
    kit.steps(0.0, 2.4, z0, [0.0, floor], style.floor);
    let rail = plan.pick(&[Rail::Balusters, Rail::Balusters, Rail::Wall, Rail::Bars]);
    let arched = plan.chance(0.4);
    for level in 0..floors {
        let base = floor + story * level as f32;
        let top = base + story;
        kit.level([x0, z0, x1, z0 + walk], base + 0.02, 0.5, style.floor);
        let shade = Shade { ground: Some(base), eaves: Some(top) };
        let openings: Vec<Opening> = (0..rooms)
            .flat_map(|it| {
                let from = it as f32 * wide;
                [
                    Opening::new(from + 0.3 * wide, 0.95, 0.02, 2.15, Fill::Door(style.door)),
                    Opening::new(from + 0.7 * wide, 1.1, 0.8, 1.3, Fill::Window { frame: style.frame, panes: [2, 1] }),
                ]
            })
            .collect();
        kit.walls([x0, z0 + walk, x1, z0 + deep], [base, top], style.wall, shade, [&openings, &[], &[], &[]]);
        kit.ceiling([x0, z0, x1, z0 + walk], top - 0.1, 0.3, style.soffit);
        kit.block_shaded(vec3(x0 - 0.05, top - 0.1, z0 - 0.05), vec3(x1 + 0.05, top + 0.02, z0 + walk), style.trim, [0.7, 0.85], false);
        // Columns, with arches between them.
        if arched {
            let bays: Vec<Opening> = (0..rooms)
                .map(|it| Opening::new((it as f32 + 0.5) * wide, wide - 0.45, 0.0, story - 0.3, Fill::Through).arched(0.8))
                .collect();
            let face = Wall { from: vec2(x0, z0), to: vec2(x1, z0), low: base, high: top - 0.1, paint: style.wall, shade: Shade::default(), thick: 0.24 };
            kit.wall(&face, &bays);
        } else {
            for column in 0..=rooms {
                let x = (x0 + column as f32 * wide).clamp(x0 + 0.2, x1 - 0.2);
                kit.pillar(vec3(x, base, z0 + 0.2), Vec2::splat(0.19), story - 0.1, masonry, 0.0);
            }
        }
        if level > 0 {
            let paint = if rail == Rail::Bars { style.rail } else { style.trim };
            kit.railing(vec3(x0 + 0.1, base + 0.02, z0 + 0.12), vec3(x1 - 0.1, base + 0.02, z0 + 0.12), 0.95, paint, rail);
        }
        for room in 0..rooms {
            if plan.fork((level * 20 + room) as u32).chance(0.7) {
                kit.cooler(vec3(x0 + (room as f32 + 0.7) * wide, top - 0.75, z0 + walk));
            }
        }
    }
    let top = floor + story * floors as f32;
    let walls = vec2(0.5 * long, 0.5 * deep);
    let over = walls + 0.95;
    kit.hip(&Roof {
        middle: vec2(0.0, z0 + 0.5 * deep),
        half: over,
        eaves: top,
        rise: over.min_element() * plan.range(0.6, 0.8),
        cover: style.roof,
        thick: if style.roof.look == look::THATCH { 0.24 } else { 0.06 },
        under: Under::Soffit(walls, style.soffit),
        board: style.board,
        ridge: style.ridge,
        crown: Some(Crown { paint: style.crown, finial: 0.95, horns: 0.75 }),
    });
    kit.hook(vec3(x1 - 0.2, top - 0.4, z0 - 0.05));
    let mut extras = dice.fork(8);
    let count = 2 + extras.below(4);
    let along = vec3(-half + 0.9, 0.0, z0 - 1.4);
    kit.scooters(along, along + vec3(0.8 * count as f32, 0.0, 0.0), count, 0.1, &mut extras);
    kit.at(vec3(half - 1.4, 0.0, 1.9), 0.0).shrine(&mut dice.fork(9), masonry, 0.95, true);
    let z = z0 + deep;
    if depth - z > 4.5 {
        let (a, b) = (z + 1.0, (depth - 1.0).min(z + 5.0));
        kit.level([x0 + 0.5, a - 0.35, x1 - 0.5, b + 0.35], 0.03, 0.95, Paint::new(look::STONE, [184, 172, 150]));
        kit.level([x0 + 0.85, a, x1 - 0.85, b], 0.045, 1.0, Paint::new(look::WATER, [60, 156, 166]));
    }
    kit.pots(vec3(x0 + 0.6, 0.0, z0 - 0.5), vec3(-1.6, 0.0, z0 - 0.5), 3, &mut extras);
    kit.pots(vec3(1.6, 0.0, z0 - 0.5), vec3(x1 - 0.6, 0.0, z0 - 0.5), 3, &mut extras);
    garden(kit, &mut extras, [-half + 0.9, 1.2, -2.2, z0 - 1.2], 3);
    garden(kit, &mut extras, [2.2, 1.2, half - 2.4, z0 - 1.2], 2);
    garden(kit, &mut extras, [-half + 0.8, depth - 1.0, half - 0.8, depth - 0.6], 4);
}

/// A bank or an office: columns and glass below a roof with all its ornaments.
pub fn office(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    let mut plan = dice.fork(2);
    let style = Style::new(&dice.fork(1), &lot.manner, plan.chance(0.6));
    let (half, depth) = (0.5 * lot.width, lot.depth);
    kit.yard(lot, Paint::new(look::PAVERS, [158, 152, 142]).aged(0.35));
    let masonry = &style.masonry;
    // Open to the street between low walls, with a split gate on each side.
    let front = 0.35;
    kit.fence_in(lot, 1.7, masonry);
    kit.compound_wall(vec2(-half * 0.42, front), vec2(half * 0.42, front), 0.75, masonry, true);
    for side in [-1.0, 1.0] {
        let x = side * half * 0.7;
        kit.at(vec3(x, 0.0, front + 0.25), 0.0).split_gate(3.0, 3.2, masonry);
        kit.ramp(lot, x - 1.5, x + 1.5);
    }
    let floors = (lot.manner.floors.round() as usize).clamp(2, 4);
    let z0 = (0.27 * depth).clamp(4.5, 7.5);
    let deep = plan.range(11.0, 14.0).min(depth - z0 - 1.2);
    let (x0, x1) = (-half + 1.3, half - 1.3);
    let long = x1 - x0;
    let floor = 0.7;
    let (first, story) = (4.0, 3.4);
    let bays = (long / 3.6).round().max(3.0) as usize;
    let wide = long / bays as f32;
    kit.block(vec3(x0 - 0.3, -0.5, z0 - 0.5), vec3(x1 + 0.3, floor, z0 + deep), masonry.trim);
    kit.steps(0.0, 5.0, z0 - 0.5, [0.0, floor], Paint::new(look::STONE, [170, 164, 150]));
    let stone = plan.chance(0.5);
    let wall = if stone { Paint::new(look::STONE, [196, 186, 164]).aged(0.3) } else { style.wall };
    let mut base = floor;
    for level in 0..floors {
        let high = if level == 0 { first } else { story };
        let openings: Vec<Opening> = (0..bays)
            .map(|it| {
                let at = (it as f32 + 0.5) * wide;
                if level == 0 && it == bays / 2 {
                    Opening::new(at, 2.2, 0.0, 2.9, Fill::GlassDoor { frame: style.frame, panes: 2 })
                } else {
                    Opening::new(at, wide * 0.55, 0.9, high - 1.7, Fill::Window { frame: style.frame, panes: [2, 2] })
                }
            })
            .collect();
        let sides: Vec<Opening> = (0..3)
            .map(|it| Opening::new((it as f32 + 0.5) * deep / 3.0, 1.6, 0.9, high - 1.8, Fill::Window { frame: style.frame, panes: [2, 2] }))
            .collect();
        let shade = Shade { ground: (level == 0).then_some(floor), eaves: Some(base + high + 0.8) };
        kit.walls([x0, z0, x1, z0 + deep], [base, base + high], wall, shade, [&openings, &sides, &openings, &sides]);
        kit.block_shaded(vec3(x0 - 0.18, base + high - 0.3, z0 - 0.18), vec3(x1 + 0.18, base + high, z0 + deep + 0.18), style.trim, [0.7, 0.9], true);
        if kit.near() {
            kit.band(vec2(x0, z0 - 0.195), vec2(x1, z0 - 0.195), base + high - 0.29, base + high - 0.02, level, masonry.trim);
        }
        base += high;
    }
    // Pillars over the whole height, down to the steps.
    for column in 0..=bays {
        let x = x0 + column as f32 * wide;
        kit.pillar(vec3(x, floor, z0 - 0.12), vec2(0.28, 0.24), base - floor - 0.35, masonry, 0.0);
    }
    let walls = vec2(0.5 * long, 0.5 * deep);
    let middle = vec3(0.0, 0.0, z0 + 0.5 * deep);
    let over = walls + 1.0;
    let crown = Some(Crown { paint: style.crown, finial: 1.1, horns: 0.95 });
    // Two roofs, one above the other.
    let neck = walls * 0.55;
    let rise = (over.min_element() - neck.min_element()) * 0.6;
    let mut roof = kit.at(middle, 0.0);
    roof.skirt(over, neck, base, rise, 0.12, style.roof, style.soffit);
    let deck = base + rise;
    roof.walls([-neck.x, -neck.y, neck.x, neck.y], [deck - 0.1, deck + 1.0], wall, Shade::default(), [&[], &[], &[], &[]]);
    let upper = neck + 0.9;
    roof.hip(&Roof {
        middle: Vec2::ZERO,
        half: upper,
        eaves: deck + 1.0,
        rise: upper.min_element() * 0.68,
        cover: style.roof,
        thick: 0.08,
        under: Under::Soffit(neck, style.soffit),
        board: style.board,
        ridge: style.ridge,
        crown,
    });
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let out = vec2(x, z).normalize();
        roof.horn(vec3(over.x * x, base + 0.06, over.y * z), out, 0.9, style.crown);
    }
    let sign = plan.pick(&[21, 25, 20, 2, 29, 24, 21]);
    kit.sign(vec3(0.0, floor + first + 0.55, z0 - 0.42), 4.6, sign, false);
    let mut extras = dice.fork(8);
    let count = 4 + extras.below(6);
    let along = vec3(-half + 0.8, 0.0, z0 - 2.0);
    kit.scooters(along, along + vec3((0.75 * count as f32).min(half - 2.0), 0.0, 0.0), count, 0.0, &mut extras);
    if kit.sees(0.5) {
        // A flag in front.
        let steel = Paint::new(look::PAINT, [196, 198, 200]).with([120, 0, 0]);
        let foot = vec3(0.0, 0.0, 1.8);
        kit.tube(&[foot, foot + Vec3::Y * 7.5], &[0.05, 0.03], 6, steel);
        for (y, colour) in [(7.0, [186, 24, 30]), (6.6, [236, 234, 228])] {
            let cloth = Paint::new(look::CLOTH, colour);
            kit.upright(vec2(0.03, 1.8), vec2(1.25, 1.95), y - 0.4, y, [0.95; 2], cloth);
        }
    }
    kit.at(vec3(half - 1.5, 0.0, 2.6), 0.0).shrine(&mut dice.fork(9), masonry, 1.1, true);
    kit.hook(vec3(x1, floor + first - 0.5, z0 - 0.2));
    garden(kit, &mut extras, [-half * 0.4, 1.1, half * 0.4, 1.5], 4);
    garden(kit, &mut extras, [-half + 0.7, z0, -half + 0.9, z0 + deep], 3);
    kit.pots(vec3(-3.4, floor, z0 - 0.3), vec3(3.4, floor, z0 - 0.3), 4, &mut extras);
}

/// A hall of wood without walls, under thatch or tiles, with tables on a deck.
pub fn cafe(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    let mut plan = dice.fork(2);
    let mut style = Style::new(&dice.fork(1), &lot.manner, true);
    if plan.chance(0.65) {
        style.roof = Paint::new(look::THATCH, plan.pick(&[[130, 111, 82], [112, 99, 78]])).aged(0.5);
        style.ridge = style.roof.shaded(0.8);
    }
    let thatched = style.roof.look == look::THATCH;
    let (half, depth) = (0.5 * lot.width, lot.depth);
    kit.yard(lot, plan.pick(&[Paint::new(look::PAVERS, [156, 146, 130]).aged(0.4), Paint::new(look::EARTH, [130, 110, 86]), Paint::new(look::LAWN, [110, 130, 70])]));
    kit.fence_in(lot, 1.9, &style.masonry);
    kit.ramp(lot, -1.4, 1.4);
    let z0 = plan.range(1.8, 3.2);
    let deep = plan.range(8.0, 11.0).min(depth - z0 - 4.0).max(5.0);
    let (x0, x1) = (-half + 0.9, half - 0.9);
    let floor = plan.range(0.3, 0.6);
    let long = x1 - x0;
    let deck = Paint::new(look::WOOD, [146, 104, 68]);
    kit.block(vec3(x0, -0.5, z0), vec3(x1, floor - 0.02, z0 + deep), Paint::new(look::ROCK, [104, 98, 92]));
    kit.level([x0 - 0.05, z0 - 0.05, x1 + 0.05, z0 + deep], floor, 0.6, deck);
    kit.steps(0.0, 2.4, z0, [0.0, floor], deck);
    let tall = plan.range(2.9, 3.5);
    let eaves = floor + tall;
    let (nx, nz) = ((long / 3.2).round().max(2.0) as usize, (deep / 3.2).round().max(1.0) as usize);
    for i in 0..=nx {
        for j in 0..=nz {
            if i != 0 && i != nx && j != 0 && j != nz {
                continue;
            }
            let at = vec3(x0 + 0.25 + (long - 0.5) * i as f32 / nx as f32, floor, z0 + 0.25 + (deep - 0.5) * j as f32 / nz as f32);
            if kit.sees(0.3) {
                kit.tube(&[at, at + Vec3::Y * tall], &[0.11, 0.09], if kit.near() { 8 } else { 4 }, Paint::new(look::WOOD, [120, 82, 54]));
            }
        }
    }
    for (a, b) in [((x0, z0 + 0.25), (x1, z0 + 0.25)), ((x1 - 0.25, z0), (x1 - 0.25, z0 + deep)), ((x0 + 0.25, z0 + deep), (x0 + 0.25, z0))] {
        kit.beam(vec3(a.0, eaves - 0.08, a.1), vec3(b.0, eaves - 0.08, b.1), 0.16, 0.2, style.wood);
    }
    // The kitchen and the bar at the back.
    let back = z0 + deep;
    let shade = Shade { ground: Some(floor), eaves: Some(eaves) };
    let wall = plan.pick(&[style.wall, style.masonry.body, Paint::new(look::BAMBOO, [176, 146, 102])]);
    let inside = Wall { from: vec2(x0 + 0.3, back - 2.4), to: vec2(x1 - 0.3, back - 2.4), low: floor, high: eaves - 0.2, paint: wall, shade, thick: 0.1 };
    let hatch = Opening::new(0.35 * long, 0.42 * long, 1.05, 1.2, Fill::Open);
    let door = Opening::new(0.8 * long, 0.95, 0.0, 2.1, Fill::Door(style.door));
    kit.wall(&inside, &[hatch, door]);
    if kit.near() {
        let bar = Paint::new(look::WOOD, [104, 70, 46]);
        kit.block_shaded(vec3(x0 + 0.1 * long, floor, back - 3.4), vec3(x0 + 0.62 * long, floor + 1.05, back - 2.8), bar, [0.5, 0.7], false);
        // Bulbs on wires below the roof.
        let lamp = Paint::new(look::LAMP, [255, 206, 140]);
        for one in 0..6 {
            let x = x0 + long * (one as f32 + 0.5) / 6.0;
            for z in [z0 + 1.2, z0 + 0.45 * deep] {
                let y = eaves - 0.55;
                let mut kit = kit.little();
                kit.lathe(vec3(x, y, z), &[(0.0, 0.0), (0.05, 0.03), (0.055, 0.08), (0.02, 0.14)], 6, lamp);
                kit.tube(&[vec3(x, y + 0.13, z), vec3(x, eaves + 0.3, z)], &[0.006], 3, Paint::new(look::PAINT, [30, 30, 30]));
            }
        }
    }
    kit.tables([x0 + 1.0, z0 + 1.0, x1 - 1.0, back - 4.2], floor, 6, &mut dice.fork(4));
    let half_roof = vec2(0.5 * long, 0.5 * deep) + 0.8;
    let top = kit.hip(&Roof {
        middle: vec2(0.0, z0 + 0.5 * deep),
        half: half_roof,
        eaves: eaves + if thatched { 0.15 } else { 0.0 },
        rise: half_roof.min_element() * if thatched { 0.9 } else { 0.7 },
        cover: style.roof,
        thick: if thatched { 0.28 } else { 0.06 },
        under: Under::Rafters(Paint::new(look::BAMBOO, [166, 136, 94])),
        board: style.board,
        ridge: style.ridge,
        crown: Some(Crown { paint: style.crown, finial: 0.7, horns: if thatched { 0.0 } else { 0.6 } }),
    });
    let _ = top;
    // A sign between posts at the street.
    let mut board = dice.fork(5);
    let sign = board.pick(&[12, 39, 41, 45, 12, 41]);
    let x = if board.chance(0.5) { -half * 0.6 } else { half * 0.6 };
    let size = (half * 0.72).clamp(1.8, 3.0);
    kit.sign(vec3(x, 2.0, 0.55), size, sign, true);
    if kit.sees(0.3) {
        for side in [-0.52, 0.52] {
            kit.beam(vec3(x + side * size, -0.1, 0.55), vec3(x + side * size, 2.5, 0.55), 0.1, 0.1, style.wood);
        }
    }
    if board.chance(0.5) {
        kit.at(vec3(-x * 1.25, 0.0, 0.9), 0.0).house_gate(
            &mut dice.fork(6),
            &style.masonry,
            style.door,
            GateRoof::Covered(style.roof, style.ridge, style.crown),
        );
    }
    kit.hook(vec3(x1 - 0.2, eaves - 0.1, z0));
    let mut green = dice.fork(7);
    garden(kit, &mut green, [-half + 0.7, 0.9, half - 0.7, z0 - 0.6], 3);
    garden(kit, &mut green, [-half + 1.0, back + 1.4, half - 1.0, depth - 1.0], 6);
    kit.pots(vec3(x0 + 0.4, 0.0, z0 - 0.35), vec3(-1.5, 0.0, z0 - 0.35), 3, &mut green);
    kit.pots(vec3(1.5, 0.0, z0 - 0.35), vec3(x1 - 0.4, 0.0, z0 - 0.35), 3, &mut green);
}
