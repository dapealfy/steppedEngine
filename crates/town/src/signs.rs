//! Banners and billboards: posters on poles over the pavement, round signs and
//! ones that stand on a corner, boards of sponsors, printed pylons, flags, and
//! huge billboards on empty plots. They face along the street, so that whoever
//! drives by can read them. `scripts/make-signs.py` draws what is on them.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use crate::dice::Dice;
use crate::layout::Lot;
use crate::mesh::{Detail, Kit, Paint, look};

// Pages of pictures, as make-signs.py fills them, and how many there are of each kind.
/// The first page of posters, two on each.
const POSTER_PAGE: u8 = 4;
const POSTERS: usize = 48;
/// On the three pages of badges: round ones first, then those that stand on a
/// corner, and then square ones. Each row tells its page and where they begin.
const BADGE_PAGES: [(u8, [usize; 4]); 3] = [(28, [0, 8, 11, 16]), (29, [0, 8, 12, 16]), (30, [0, 6, 9, 16])];
const ROUND: usize = 22;
const DIAMONDS: usize = 10;
const SQUARES: usize = 16;
/// The first page of sponsors, eight on each.
const SPONSOR_PAGE: u8 = 31;
const SPONSORS: usize = 24;
/// The first page of pylons, two on each with two faces side by side.
const PYLON_PAGE: u8 = 34;
const PYLONS: usize = 6;

/// Deals out designs like cards: whoever counts on along a street gets every one
/// of them before any comes back.
pub fn dealt(turn: u32, count: usize) -> usize {
    let divides = |a: usize, b: usize| (2..=a.min(b)).any(|it| a.is_multiple_of(it) && b.is_multiple_of(it));
    let mut step = (count * 3 / 8).max(1);
    while divides(step, count) {
        step += 1;
    }
    turn as usize % count * step % count
}

/// The page and the cell of a badge: `kind` is 0 for round ones, 1 for those on
/// a corner, and 2 for square ones.
fn badge_cell(kind: usize, mut which: usize) -> (u8, usize) {
    for (page, starts) in BADGE_PAGES {
        let count = starts[kind + 1] - starts[kind];
        if which < count {
            return (page, starts[kind] + which);
        }
        which -= count;
    }
    (BADGE_PAGES[0].0, BADGE_PAGES[0].1[kind])
}

/// A little inside of a picture's edges, so that its neighbour does not show.
const RIM: f32 = 0.003;

const BLACK: Paint = Paint::new(look::PAINT, [34, 34, 37]).with([110, 0, 0]);
const STEEL: Paint = Paint::new(look::PAINT, [150, 152, 154]).with([120, 0, 0]);

/// Where a picture lies on its page: its column, its row, its width and its height.
fn part(column: usize, row: usize, wide: f32, high: f32) -> [f32; 4] {
    let (u, v) = (column as f32 * wide, row as f32 * high);
    [u + RIM, v + RIM, u + wide - RIM, v + high - RIM]
}

/// The page of a poster, and where it lies on it.
fn poster_cell(which: usize) -> (u8, [f32; 4]) {
    let which = which % POSTERS;
    (POSTER_PAGE + which as u8 / 2, part(which % 2, 0, 0.5, 1.0))
}

impl Kit<'_> {
    /// A box with pictures on its front and its back, around a place.
    fn panel_of(&mut self, middle: Vec3, size: Vec2, page: u8, part: [f32; 4], deep: f32, frame: Paint) {
        let paint = Paint::new(look::SIGN, [255; 3]).with([page, 0, 0]);
        let (a, b) = (middle.x - 0.5 * size.x, middle.x + 0.5 * size.x);
        let (low, high) = (middle.y - 0.5 * size.y, middle.y + 0.5 * size.y);
        let (front, back) = (middle.z - 0.5 * deep, middle.z + 0.5 * deep);
        self.picture(vec2(a, front), vec2(b, front), low, high, part, paint);
        self.picture(vec2(b, back), vec2(a, back), low, high, part, paint);
        if self.sees(0.3) {
            for (from, to) in [(vec2(b, front), vec2(b, back)), (vec2(a, back), vec2(a, front))] {
                self.upright(from, to, low, high, [0.8, 0.9], frame);
            }
            self.level([a, front, b, back], high, 1.0, frame);
            self.ceiling([a, front, b, back], low, 0.5, frame);
        }
    }

    /// A poster, twice as high as wide.
    fn poster(&mut self, middle: Vec3, wide: f32, which: usize, deep: f32, frame: Paint) {
        let (page, part) = poster_cell(which);
        self.panel_of(middle, vec2(wide, 2.0 * wide), page, part, deep, frame);
    }

    /// A sponsor's board with the name of the shop, twice as wide as high.
    fn sponsor(&mut self, middle: Vec3, wide: f32, which: usize) {
        let which = which % SPONSORS;
        let part = part(which % 2, which % 8 / 2, 0.5, 0.25);
        self.panel_of(middle, vec2(wide, 0.5 * wide), SPONSOR_PAGE + which as u8 / 8, part, 0.12, STEEL);
    }

    fn badge(&mut self, middle: Vec3, side: f32, which: usize) {
        let (page, cell) = badge_cell(2, which % SQUARES);
        let part = part(cell % 4, cell / 4, 0.25, 0.25);
        self.panel_of(middle, Vec2::splat(side), page, part, 0.14, BLACK);
    }

    /// A square board that stands on one of its corners.
    fn diamond(&mut self, middle: Vec3, side: f32, which: usize) {
        let (page, cell) = badge_cell(1, which % DIAMONDS);
        let [left, top, right, bottom] = part(cell % 4, cell / 4, 0.25, 0.25);
        let paint = Paint::new(look::SIGN, [255; 3]).with([page, 0, 0]);
        let reach = side * std::f32::consts::FRAC_1_SQRT_2;
        let ends = [vec2(0.0, reach), vec2(reach, 0.0), vec2(0.0, -reach), vec2(-reach, 0.0)];
        let uvs = [vec2(left, top), vec2(right, top), vec2(right, bottom), vec2(left, bottom)];
        for side in [-1.0, 1.0] {
            // Seen from behind, left is on the right.
            let places = ends.map(|it| middle + vec3(it.x * -side, it.y, side * 0.05));
            self.quad(places, vec3(0.0, 0.0, side), uvs, [0.95; 4], paint);
        }
        if self.sees(0.3) {
            for corner in 0..4 {
                let (a, b) = (ends[corner], ends[(corner + 1) % 4]);
                let at = |it: Vec2, z: f32| middle + vec3(it.x, it.y, z);
                let out = (a + b).extend(0.0);
                self.face([at(a, -0.05), at(b, -0.05), at(b, 0.05), at(a, 0.05)], out, 0.9, BLACK);
            }
        }
    }

    /// A round box with a picture on both of its sides.
    fn disc(&mut self, middle: Vec3, radius: f32, which: usize, deep: f32, rim: Paint) {
        let (page, cell) = badge_cell(0, which % ROUND);
        let centre = vec2(cell as f32 % 4.0 + 0.5, (cell / 4) as f32 + 0.5) * 0.25;
        let paint = Paint::new(look::SIGN, [255; 3]).with([page, 0, 0]);
        let sides = match self.detail {
            Detail::Near => 28,
            Detail::Middle => 14,
            _ => 8,
        };
        let ring: Vec<Vec2> = (0..sides).map(|it| Vec2::from_angle(it as f32 / sides as f32 * TAU)).collect();
        for side in [-1.0, 1.0] {
            // Fans of four corners each, from the middle outwards.
            for step in (0..sides).step_by(2) {
                let three = [0, 1, 2].map(|it| ring[(step + it) % sides]);
                let at = |it: Vec2| middle + vec3(it.x * -side * radius, it.y * radius, side * 0.5 * deep);
                let uv = |it: Vec2| centre + vec2(it.x, -it.y) * (0.125 - RIM);
                let places = [at(Vec2::ZERO), at(three[0]), at(three[1]), at(three[2])];
                let uvs = [uv(Vec2::ZERO), uv(three[0]), uv(three[1]), uv(three[2])];
                self.quad(places, vec3(0.0, 0.0, side), uvs, [0.95; 4], paint);
            }
        }
        if self.sees(0.3) {
            for step in 0..sides {
                let (a, b) = (ring[step], ring[(step + 1) % sides]);
                let at = |it: Vec2, z: f32| middle + vec3(it.x * radius, it.y * radius, z * 0.5 * deep);
                self.face([at(a, -1.0), at(b, -1.0), at(b, 1.0), at(a, 1.0)], (a + b).extend(0.0), 0.9, rim);
            }
        }
    }

    /// A column with four printed sides, perhaps with a round sign on top.
    fn pylon(&mut self, foot: Vec3, wide: f32, which: usize, crowned: Option<usize>) {
        let tall = 3.6 * wide;
        let half = 0.5 * wide;
        let low = foot.y + 0.35;
        let which = which % PYLONS;
        let paint = Paint::new(look::SIGN, [255; 3]).with([PYLON_PAGE + which as u8 / 2, 0, 0]);
        let around = [vec2(-half, -half), vec2(half, -half), vec2(half, half), vec2(-half, half)];
        for side in 0..4 {
            let (a, b) = (around[side], around[(side + 1) % 4]);
            let at = vec2(foot.x, foot.z);
            let face = part(which % 2 * 2 + side % 2, 0, 0.25, 1.0);
            self.picture(at + a, at + b, low, low + tall, face, paint);
        }
        self.level([foot.x - half, foot.z - half, foot.x + half, foot.z + half], low + tall, 1.0, BLACK);
        self.block(foot + vec3(-half - 0.05, -0.2, -half - 0.05), foot + vec3(half + 0.05, 0.35, half + 0.05), Paint::new(look::CONCRETE, [150, 148, 142]));
        if let Some(which) = crowned {
            let radius = 0.85 * wide;
            let rim = Paint::new(look::PAINT, if which % 2 == 0 { [96, 206, 198] } else { [226, 224, 216] }).with([140, 0, 0]);
            self.mast(vec3(foot.x, low + tall, foot.z), 0.45, 0.07, rim);
            self.disc(vec3(foot.x, low + tall + 0.35 + radius, foot.z), radius, which, 0.32, rim);
        }
    }

    fn mast(&mut self, foot: Vec3, tall: f32, radius: f32, paint: Paint) {
        if self.sees(3.0 * radius) {
            let sides = self.sides(8);
            self.tube(&[foot, foot + Vec3::Y * tall], &[radius], sides, paint);
        }
    }

    /// A lamp on a thin arm that lights a board.
    fn spot(&mut self, from: Vec3, to: Vec3) {
        if !self.sees(0.2) {
            return;
        }
        let mut kit = self.little();
        let bend = from.lerp(to, 0.6) + Vec3::Y * 0.18;
        kit.tube(&[from, bend, to], &[0.018], 4, BLACK);
        kit.block_shaded(to - vec3(0.13, 0.07, 0.09), to + vec3(0.13, 0.07, 0.09), BLACK, [0.8, 1.0], true);
    }

    /// Cloth on a pole whose top bends over.
    fn flag(&mut self, foot: Vec3, tall: f32, dice: &mut Dice) {
        if !self.sees(0.7) {
            return;
        }
        let colour = dice.pick(&[[206, 36, 38], [250, 190, 40], [34, 104, 180], [28, 140, 84], [236, 110, 40], [232, 228, 218], [130, 44, 140]]);
        let cloth = Paint::new(look::CLOTH, colour).with([if dice.chance(0.4) { 2 } else { 0 }, 0, 0]);
        self.little().tube(&[foot, foot + vec3(0.0, 0.8 * tall, 0.0), foot + vec3(0.12, 0.97 * tall, 0.0), foot + vec3(0.6, tall, 0.0)], &[0.022, 0.018, 0.012, 0.008], 5, STEEL);
        // It bulges in the wind.
        let steps = if self.near() { 5 } else { 2 };
        let swing = dice.range(0.1, 0.3);
        let at = |step: usize, x: f32| {
            let t = step as f32 / steps as f32;
            let lift = foot.y + tall * (0.24 + 0.72 * t);
            vec3(foot.x + x * 0.66 * (0.75 + 0.25 * t), lift, foot.z + swing * x * (t * PI).sin())
        };
        for step in 0..steps {
            let places = [at(step, 0.02), at(step, 1.0), at(step + 1, 1.0), at(step + 1, 0.02)];
            let long = |y: f32| vec2(0.0, y);
            let uvs = [long(places[0].y), long(places[1].y) + Vec2::X * 0.66, long(places[2].y) + Vec2::X * 0.66, long(places[3].y)];
            self.quad(places, Vec3::NEG_Z, uvs, [0.95; 4], cloth);
        }
    }

    /// Two boards that lean against each other on the pavement.
    fn easel(&mut self, foot: Vec3, which: usize) {
        if !self.sees(0.45) {
            return;
        }
        let (page, [left, top, right, bottom]) = poster_cell(which);
        let paint = Paint::new(look::SIGN, [255; 3]).with([page, 0, 0]);
        let mut kit = self.little();
        for side in [-1.0, 1.0] {
            let at = |x: f32, y: f32| foot + vec3(-side * x * 0.29, y * 1.05, side * (0.30 - 0.27 * y));
            let places = [at(-1.0, 0.06), at(1.0, 0.06), at(1.0, 1.0), at(-1.0, 1.0)];
            let uvs = [vec2(left, bottom), vec2(right, bottom), vec2(right, top), vec2(left, top)];
            kit.quad(places, vec3(0.0, 0.25, side), uvs, [0.8, 0.8, 0.95, 0.95], paint);
        }
    }

    /// A stall of bamboo poles under a sheet of plastic, with a table of goods.
    fn stall(&mut self, middle: Vec3, wide: f32, dice: &mut Dice) {
        if !self.sees(0.9) {
            return;
        }
        let colours = dice.pick(&[[[28, 86, 168], [214, 74, 40]], [[226, 118, 40], [36, 96, 170]], [[40, 120, 190], [40, 120, 190]]]);
        let deep = 1.5;
        let (front, back) = (dice.range(1.95, 2.15), dice.range(2.35, 2.7));
        let bamboo = Paint::new(look::BAMBOO, [168, 142, 92]);
        let half = 0.5 * wide;
        for (side, colour) in colours.into_iter().enumerate() {
            // Two sheets that hang through a little between the poles.
            let sheet = Paint::new(look::CLOTH, colour);
            let (a, b) = (-half + half * side as f32, half * side as f32);
            let sag = 0.10;
            let edge = |x: f32, y: f32, z: f32| middle + vec3(x, y, z);
            self.sheet([edge(a, back - sag * side as f32, deep), edge(b, back - sag * (1.0 - side as f32), deep)], [edge(a, front - sag * side as f32, -deep), edge(b, front - sag * (1.0 - side as f32), -deep)], sheet, sheet.shaded(0.55));
        }
        if self.near() {
            let mut kit = self.little();
            for (x, z, tall) in [(-half, -deep, front), (half, -deep, front), (-half, deep, back), (half, deep, back)] {
                let foot = middle + vec3(0.96 * x, -0.1, 0.96 * z);
                kit.tube(&[foot, foot + Vec3::Y * (tall + 0.1)], &[0.035], 6, bamboo);
            }
            let wood = Paint::new(look::WOOD, [142, 108, 74]);
            kit.post(middle + vec3(0.0, 0.0, 0.1), vec3(0.8 * wide, 0.78, 0.8), wood);
            let mid = [middle.x - 0.36 * wide, middle.z - 0.2, middle.x + 0.36 * wide, middle.z + 0.3];
            kit.goods(mid, middle.y + 0.78, 4, dice);
        }
    }

    /// A heap of stones, as they lie wherever somebody wants to build.
    fn rubble(&mut self, middle: Vec3, wide: f32, dice: &mut Dice) {
        if !self.sees(0.5) {
            return;
        }
        let stone = Paint::new(look::ROCK, [150, 146, 136]).aged(0.3);
        let count = if self.near() { 22 } else { 7 };
        for one in 0..count {
            let way = Vec2::from_angle(dice.range(0.0, TAU)) * dice.unit().sqrt() * 0.5 * wide;
            let heap = (1.0 - way.length() / (0.5 * wide)) * 0.32 * wide;
            let size = dice.range(0.22, 0.5) * if self.near() { 1.0 } else { 1.7 };
            let at = middle + vec3(way.x, heap * dice.range(0.5, 1.0) - 0.05, 0.7 * way.y);
            let mut kit = self.at(at, dice.range(0.0, 3.0) + one as f32);
            kit.beam(vec3(-0.5 * size, 0.0, 0.0), vec3(0.45 * size, dice.range(0.0, 0.4) * size, 0.1 * size), 0.7 * size, 0.55 * size, stone);
        }
    }

    /// The banners in front of a shop. They stand on the strip between the lot
    /// and the road, which is as wide as `lot.verge`.
    pub fn banners(&mut self, lot: &Lot, dice: &mut Dice) {
        if lot.inner || lot.manner.signs <= 0.02 || lot.verge < 0.8 {
            return;
        }
        let half = 0.5 * lot.width;
        let ground = lot.street - lot.level;
        let signs = lot.manner.signs;
        let mut guard = dice.fork(77);
        if lot.width > 9.0 && guard.chance(0.4) {
            let count = 2 + guard.below(4);
            let from = guard.range(-half + 0.6, half - 1.35 * count as f32);
            self.posts(vec3(from, ground, -0.16), count, &mut guard);
        }
        let places = (lot.width / 4.3).round().max(1.0) as usize;
        let wide = lot.width / places as f32;
        for place in 0..places {
            if !dice.chance((0.16 + 0.84 * signs) * signs.sqrt()) {
                continue;
            }
            let x = -half + wide * (place as f32 + dice.range(0.2, 0.8));
            // Its number along the street decides which designs it gets.
            let turn_of = lot.hand + place as u32;
            let [poster, round, corner, square, sponsor, column, wide_one] =
                [POSTERS, ROUND, DIAMONDS, SQUARES, SPONSORS, PYLONS, crate::shop::WIDE_SIGNS].map(|it| dealt(turn_of, it));
            // How far a board may reach over the pavement from its pole, which
            // stands close to the lot.
            let room = lot.verge - 0.3;
            let pole = -0.22;
            let most = (room + pole).clamp(0.4, 1.3);
            let turn = FRAC_PI_2 + dice.range(-0.16, 0.16);
            let kind = dice.weigh(&[(0, 3.2), (1, 2.4), (2, 2.4), (3, 1.3), (4, 1.0), (5, if lot.verge > 1.6 { 0.9 * signs } else { 0.0 }), (6, 0.7), (7, 0.9), (8, 1.1), (9, 1.0)]);
            self.way_in(x - 0.3, x + 0.3);
            let foot = vec3(x, ground, pole);
            match kind {
                0 => {
                    // A poster in a box on one pole.
                    let size = dice.range(0.95, 1.45).min(1.6 * most);
                    let low = dice.range(2.5, 3.4);
                    let shift = (0.5 * size - 0.2).min(most - 0.5 * size).max(0.0);
                    let mut kit = self.at(foot, turn);
                    kit.mast(Vec3::NEG_Y * 0.2, low + 0.4, 0.07, BLACK);
                    kit.poster(vec3(shift, low + size, 0.0), size, poster, 0.2, BLACK);
                    if dice.chance(0.5) {
                        for side in [-1.0, 1.0] {
                            kit.spot(vec3(shift, low + 2.0 * size, 0.0), vec3(shift, low + 2.0 * size + 0.35, side * 0.8));
                        }
                    }
                }
                1 => {
                    // A round one, perhaps with another board below it.
                    let radius = dice.range(0.55, 0.9).min(most);
                    let low = dice.range(2.9, 4.0);
                    let mut kit = self.at(foot, turn);
                    kit.mast(Vec3::NEG_Y * 0.2, low + 0.2, 0.055, BLACK);
                    let rim = dice.pick(&[BLACK, STEEL, Paint::new(look::PAINT, [226, 224, 216]).with([140, 0, 0])]);
                    kit.disc(vec3(0.0, low + radius, 0.0), radius, round, 0.18, rim);
                    if dice.chance(0.6) {
                        let side = dice.range(0.7, 0.95);
                        if dice.chance(0.4) {
                            kit.badge(vec3(0.0, low - 0.1 - 0.5 * side, 0.0), side, square);
                        } else {
                            // A small picture of what there is to eat.
                            let wide = 0.62 * side;
                            kit.poster(vec3(0.0, low - 0.1 - wide, 0.0), wide, poster, 0.1, STEEL);
                        }
                    }
                }
                2 => {
                    // A sponsor's board high up, and what else there is below it.
                    let size = dice.range(1.7, 2.6).min(2.0 * most);
                    let low = dice.range(3.4, 4.6);
                    let mut kit = self.at(foot, turn);
                    kit.mast(vec3(0.0, -0.2, 0.0), low + 0.3 + 0.5 * size, 0.06, STEEL);
                    let shift = (most - 0.5 * size).max(0.0);
                    kit.sponsor(vec3(shift, low + 0.25 * size, -0.1), size, sponsor);
                    let side = dice.range(0.75, 1.05).min(most);
                    let below = low - 0.12;
                    match dice.below(5) {
                        0 => {}
                        1 | 2 => kit.badge(vec3(0.35 * side, below - 0.5 * side, -0.1), side, square),
                        3 => kit.sponsor(vec3(0.2 * side, below - 0.3 * side, -0.1), 1.2 * side, sponsor + 11),
                        _ => kit.sign(vec3(0.3 * side, below - 0.2 * side, -0.1), 1.6 * side, wide_one, true),
                    }
                }
                3 => {
                    // Two panels on a thick post.
                    let side = dice.range(1.0, 1.5).min(1.8 * most);
                    let low = dice.range(2.3, 2.9);
                    let mut kit = self.at(foot, turn);
                    kit.block(vec3(-0.09, -0.2, -0.05), vec3(0.09, low + 0.1, 0.05), BLACK);
                    // Its own name on top, and a card or a wide sign below it.
                    if dice.chance(0.5) {
                        kit.badge(vec3(0.0, low + 0.31 * side, 0.0), side * 0.62, square + 7);
                    } else {
                        kit.sign(vec3(0.0, low + 0.31 * side, 0.0), 1.15 * side, wide_one, true);
                    }
                    kit.badge(vec3(0.0, low + 1.16 * side, 0.0), side, square);
                }
                4 => {
                    // One that stands on its corner, at the end of an arm.
                    let side = dice.range(0.95, 1.35).min(1.3 * most);
                    let high = dice.range(4.0, 4.8);
                    let mut kit = self.at(foot, turn);
                    kit.mast(Vec3::NEG_Y * 0.2, high + 1.0, 0.055, BLACK);
                    let reach = (0.71 * side + 0.12).min(most - 0.2 * side);
                    kit.beam(vec3(0.0, high, 0.0), vec3(reach, high, 0.0), 0.06, 0.06, BLACK);
                    kit.diamond(vec3(reach, high, -0.02), side, corner);
                }
                5 => {
                    let size = dice.range(0.85, 1.2).min(most);
                    let crowned = dice.chance(0.6).then_some(round);
                    self.at(vec3(x, ground, -0.55 * size - 0.1), turn).pylon(Vec3::ZERO, size, column, crowned);
                }
                6 => {
                    for number in 0..2 + dice.below(2) {
                        let at = foot + vec3(0.9 * number as f32 - 0.9, 0.0, 0.0);
                        let tall = dice.range(3.2, 4.4);
                        self.at(at, turn).flag(Vec3::ZERO, tall, &mut dice.fork(600 + number as u32));
                    }
                }
                7 => {
                    self.at(vec3(x, ground, -0.5), turn + dice.range(-0.3, 0.3)).easel(Vec3::ZERO, poster);
                }
                8 => {
                    // Planks on one post, for everybody who lives down the alley.
                    let count = 3 + dice.below(4);
                    let size = dice.range(1.05, 1.35);
                    let mut kit = self.at(foot, turn);
                    kit.mast(Vec3::NEG_Y * 0.2, 2.2 + 0.32 * count as f32, 0.05, Paint::new(look::WOOD, [120, 84, 54]));
                    for plank in 0..count {
                        let shift = if (plank + place) % 2 == 0 { 0.18 } else { -0.18 };
                        let high = 2.1 + 0.32 * plank as f32;
                        kit.sign(vec3(shift, high, -0.08), size, wide_one + 29 * (plank + 1), true);
                    }
                }
                _ => {
                    // Printed cloth between two poles of bamboo, along the street.
                    let size = dice.range(2.3, 3.2).min(0.9 * lot.width);
                    let low = dice.range(1.9, 2.6);
                    let bamboo = Paint::new(look::BAMBOO, [170, 146, 96]);
                    let x = x.clamp(-half + 0.5 * size, half - 0.5 * size);
                    let mut kit = self.at(vec3(x, ground, pole), dice.range(-0.06, 0.06));
                    for side in [-0.5, 0.5] {
                        kit.mast(vec3(side * size, -0.2, 0.0), low + 0.25 * size + 0.55, 0.035, bamboo);
                    }
                    kit.sign(vec3(0.0, low + 0.125 * size, 0.0), size - 0.1, wide_one, true);
                }
            }
        }
    }
}

/// A huge billboard on an empty plot, lit by lamps on arms. Below it somebody
/// sells something, or stones wait for a house.
pub fn billboard(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    let mut plan = dice.fork(1);
    let (half, depth) = (0.5 * lot.width, lot.depth);
    kit.yard(lot, Paint::new(look::EARTH, [118, 100, 78]).aged(0.5));
    let wide = plan.range(2.5, 4.2).min(0.62 * lot.width).min(0.5 * depth);
    let low = plan.range(3.0, 4.2);
    let tall = 2.0 * wide;
    // It stands across the street's direction, a little turned towards it.
    let turn = FRAC_PI_2 + plan.sign() * plan.range(0.05, 0.4);
    let foot = vec3(plan.range(-0.25, 0.25) * half, 0.0, 0.5 * wide + plan.range(0.1, 0.5));
    let which = dealt(lot.hand, POSTERS);
    {
        let mut kit = kit.at(foot, turn);
        for x in [-0.30, 0.30] {
            kit.tube(&[vec3(x * wide, -0.4, 0.0), vec3(x * wide, low + 0.9 * tall, 0.0)], &[0.13], if kit.near() { 10 } else { 5 }, BLACK);
        }
        kit.poster(vec3(0.0, low + 0.5 * tall, 0.0), wide, which, 0.34, Paint::new(look::PAINT, [206, 208, 210]).with([90, 0, 0]));
        // Lamps above it, or up along both of its edges.
        if plan.chance(0.5) {
            for x in [-0.3, 0.3] {
                for side in [-1.0, 1.0] {
                    kit.spot(vec3(x * wide, low + tall, 0.0), vec3(x * wide, low + tall + 0.7, side * 1.5));
                }
            }
        } else {
            for row in 0..4 {
                for x in [-0.5, 0.5] {
                    let at = vec3(x * wide, low + tall * (0.14 + 0.24 * row as f32), 0.0);
                    kit.spot(at, at + vec3(x.signum() * 0.45, 0.1, plan.sign() * 0.6));
                }
            }
        }
    }
    let mut below = dice.fork(2);
    let ground = 0.0;
    let back = depth - 1.9;
    match below.below(4) {
        0 | 1 => {
            let size = below.range(2.6, 3.8).min(lot.width - 1.4);
            let at = vec3(below.range(-0.3, 0.3) * half, ground, back.min(0.5 * wide + 3.0));
            kit.stall(at, size, &mut below.fork(1));
        }
        2 => {
            let at = vec3(below.sign() * 0.45 * half, ground, back);
            kit.rubble(at, below.range(1.8, 3.0), &mut below.fork(2));
        }
        _ => {
            // Stacks of blocks for a wall.
            let blocks = Paint::new(look::BRICK, [150, 150, 146]).aged(0.3);
            for stack in 0..2 + below.below(3) {
                let at = vec3(-0.7 * half + 1.35 * stack as f32, ground, back + below.range(-0.3, 0.3));
                if at.x < half - 0.8 {
                    kit.post(at, vec3(1.15, below.range(0.6, 1.3), 0.8), blocks);
                }
            }
        }
    }
    if below.chance(0.6) {
        let at = vec3(below.range(-0.8, 0.8) * half, lot.street - lot.level, -0.35);
        kit.at(at, FRAC_PI_2 + below.range(-0.4, 0.4)).easel(Vec3::ZERO, which + 13);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_lie_on_their_page() {
        for (kind, count) in [ROUND, DIAMONDS, SQUARES].into_iter().enumerate() {
            let cells: std::collections::HashSet<_> = (0..count).map(|it| badge_cell(kind, it)).collect();
            assert!(cells.len() == count && cells.iter().all(|it| it.1 < 16));
        }
    }

    #[test]
    fn every_design_is_used_before_one_comes_back() {
        for count in [POSTERS, ROUND, DIAMONDS, SQUARES, SPONSORS, PYLONS, 33, 37, 39, 112] {
            let row: std::collections::HashSet<_> = (500..500 + count as u32).map(|it| dealt(it, count)).collect();
            assert_eq!(row.len(), count);
        }
    }
}
