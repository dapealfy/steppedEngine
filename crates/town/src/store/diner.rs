//! A restaurant of the chain Kilat, which sells burgers and fried chicken: a box of glass under a red board, with a slab
//! beside it that carries the flash of lightning after which it is named. One orders at the counter or at a screen, and
//! eats in booths, at tables, at the window or on the terrace. The frame of its house begins on its floor, in the middle
//! of its front, and z leads into it. What is printed in it comes from scripts/banners/fastfood.py.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use super::letters::Board;
use super::room::{CEILED, CERAMIC, PLASTER, PLASTERED, TILES, cooler, hanging};
use super::{Brand, FRAME, GLASS, LINES, STEEL, STEP, WHITE, enamel, part, yard};
use crate::dice::Dice;
use crate::facade::panels;
use crate::lamplit::{Stands, tubes_in, walls_of};
use crate::layout::Lot;
use crate::leaf::{Door, Make};
use crate::masks::disc;
use crate::mesh::{Detail, Kit, Paint, cladding, floor, look};
use crate::props::Prop;
use crate::trade::pendant;

const KILAT: Brand = Brand {
    board: Board { sign: "kilat", page: 45, row: 0.0 },
    main: [204, 28, 34],
    trim: [255, 198, 26],
    dark: [92, 12, 20],
    shirt: [196, 30, 34],
    posters: &[[0.0, 0.0, 256.0, 384.0], [256.0, 0.0, 512.0, 384.0], [512.0, 0.0, 768.0, 384.0], [768.0, 0.0, 1024.0, 384.0]],
    door: [512.0, 736.0, 768.0, 992.0],
    menu: None,
    aisles: None,
};

/// Pixels of its first page: the screens over the counter, its emblem, whose order is ready, the paper on its trays, and
/// the screen at which one orders.
const MENUS: [[f32; 4]; 4] = [[0.0, 160.0, 512.0, 448.0], [512.0, 160.0, 1024.0, 448.0], [0.0, 448.0, 512.0, 736.0], [512.0, 448.0, 1024.0, 736.0]];
const EMBLEM: [f32; 4] = [0.0, 736.0, 256.0, 992.0];
const READY: [f32; 4] = [256.0, 736.0, 512.0, 880.0];
const PAPER: [f32; 4] = [256.0, 880.0, 512.0, 1024.0];
const ORDER: [f32; 4] = [768.0, 736.0, 912.0, 992.0];
/// What hangs on its walls is on a page of its own, together with the posters: the picture above the booths, boards that
/// say where one orders, waits, washes one's hands and finds a toilet, a sticker for the floor, and the flap of a bin.
const WALLS: u8 = 46;
const MURAL: [f32; 4] = [0.0, 384.0, 1024.0, 768.0];
const ORDER_HERE: [f32; 4] = [0.0, 768.0, 312.0, 832.0];
const FETCH_HERE: [f32; 4] = [0.0, 832.0, 312.0, 896.0];
const WASH_HERE: [f32; 4] = [320.0, 768.0, 632.0, 832.0];
const TOILET: [f32; 4] = [320.0, 832.0, 632.0, 896.0];
const QUEUE: [f32; 4] = [640.0, 768.0, 832.0, 960.0];
const THANKS: [f32; 4] = [0.0, 896.0, 256.0, 1024.0];

/// Heights above its floor: where the ceiling hangs, where the board begins and ends, and where its roof is.
const CEILING: f32 = 3.3;
const BOARD: [f32; 2] = [3.35, 4.75];
const ROOF: f32 = 3.75;
const PARAPET: f32 = 0.7;
const THICK: f32 = 0.16;
/// So far the board sticks out, and the way in front of the glass, onto which a terrace follows on the right.
const OUT: f32 = 0.9;
const WALK: f32 = 1.6;
const TERRACE: f32 = 2.6;
/// The door: half of its width, and its height. The glass beside it begins above a low rim.
const DOOR: f32 = 1.05;
const LINTEL: f32 = 2.4;
const RIM: f32 = 0.12;
/// How wide and how high the slab is.
const SLAB: [f32; 2] = [2.6, 6.4];

/// How deep the kitchen is, the room for those who work behind the counter, and the counter itself, and how high that is.
const KITCHEN: f32 = 2.7;
const BEHIND: f32 = 1.85;
const DESK: [f32; 2] = [0.65, 1.0];
/// How wide the box with the toilets on the left of the counter is, and the flap on its right.
const TOILETS: f32 = 2.5;
const FLAP: f32 = 0.95;
/// A bench, a table and another bench along the wall, and how far they reach into the room.
const BOOTH: [f32; 2] = [1.9, 1.15];
/// How high one sits at a table and at a bar, and how high these are.
const SEAT: f32 = 0.45;
const TABLE: f32 = 0.775;
const STOOL: f32 = 0.77;
const BAR: f32 = 1.12;
/// A table for four, with those who sit at it.
const FOR_FOUR: Vec2 = vec2(1.2, 1.86);
/// How much of all seats is taken.
const TAKEN: f32 = 0.36;

const RED: Paint = enamel(KILAT.main, 60);
const YELLOW: Paint = enamel(KILAT.trim, 60);
const WINE: Paint = enamel(KILAT.dark, 40);
const TOP: Paint = enamel([214, 208, 196], 120);
const LEATHER: Paint = enamel([178, 26, 30], 46);
const WOOD: Paint = Paint::new(look::WOOD, [182, 134, 90]).aged(0.08);
/// Battens of the same wood along the lower part of the walls.
const PANELLED: Paint = Paint::new(look::CLADDING, [176, 130, 88]).aged(0.05).with([cladding::BATTENS, 8, 1]);
const TILED: Paint = Paint::new(look::GLAZED, [206, 205, 197]).aged(0.05).with([0, 0, 0]);
/// The line of light below the top of the counter, and lamps that keep warm what is ready.
const GLOW: Paint = Paint::new(look::LAMP, [255, 214, 140]).with([1, 0, 0]);
const EMBER: Paint = Paint::new(look::LAMP, [255, 132, 48]).with([1, 0, 0]);

/// Something from the page of its walls. What is lit has a lamp behind it.
fn hung(lit: bool) -> Paint {
    Paint::new(look::SIGN, [255; 3]).with([WALLS, if lit { 2 } else { 1 }, 0])
}

pub fn restaurant(kit: &mut Kit<'_>, lot: &Lot) {
    let paving = Paint::new(look::CONCRETE, [122, 120, 115]).aged(0.4).with([4, 0, 0]);
    let level = yard(kit, lot, paving);
    let front = (lot.depth - 12.4).clamp(7.4, 11.0);
    let house = House {
        half: (0.5 * lot.width - 0.45).min(8.2),
        deep: (lot.depth - front - 0.4).min(13.4),
        // Where the land in front of it is short, there is no room for a terrace.
        terrace: front - WALK - TERRACE - level > 2.0,
        dice: Dice::new(lot.seed).fork(73),
    };
    house.build(&mut kit.at(vec3(0.0, STEP, front), 0.0));
    house.parking(kit, lot, level, front);
    kit.totem(vec3(0.5 * lot.width - 0.95, 0.0, level.max(1.0)), 5.4, 1.4, &KILAT, EMBLEM);
}

struct House {
    /// Half of its width, and from the glass to its back, both outside.
    half: f32,
    deep: f32,
    terrace: bool,
    dice: Dice,
}

impl House {
    fn inner(&self) -> f32 {
        self.half - THICK
    }

    fn hall(&self) -> f32 {
        self.deep - THICK
    }

    /// Where the wall of the kitchen is.
    fn pass(&self) -> f32 {
        self.hall() - KITCHEN
    }

    /// Where the front of the counter is, and from where to where it goes.
    fn counter(&self) -> f32 {
        self.pass() - BEHIND - DESK[0]
    }

    fn along(&self) -> [f32; 2] {
        [TOILETS - self.inner(), self.inner() - FLAP]
    }

    /// The front of the box with the toilets, at which one washes one's hands.
    fn washing(&self) -> f32 {
        self.counter() + 0.3
    }

    /// From where to where the slab beside the front goes, and the glass on both sides of the door.
    fn slab(&self) -> [f32; 2] {
        [self.half - SLAB[0] - 0.1, self.half - 0.1]
    }

    fn glass(&self) -> [[f32; 2]; 2] {
        [[0.32 - self.half, -DOOR], [DOOR, self.slab()[0]]]
    }

    fn build(&self, kit: &mut Kit<'_>) {
        kit.hook(vec3(0.3 - self.half, 4.2, 0.4));
        self.lamps(kit);
        kit.hang_two(Vec3::ZERO, DOOR - 0.03, LINTEL, Door::new(Make::Framed, FRAME), 0.0);
        if self.terrace {
            self.seats_outside(kit);
        }
        let stands = kit.filled(|kit| self.furnish(kit));
        if kit.detail == Detail::Distant {
            return self.far_away(kit);
        }
        self.shell(kit);
        self.board(kit);
        self.emblem(kit);
        self.walk(kit);
        self.front(kit);
        self.room(kit, &stands);
    }

    /// What shines on the yard, and on those who are in there. The room and all that stands in it are lit without them:
    /// see rooms.wgsl.
    fn lamps(&self, kit: &mut Kit<'_>) {
        for x in [-0.6 * self.half, 0.15 * self.half] {
            kit.lamp(vec3(x, BOARD[0] - 0.15, -0.75), Lamp::WHITE * 6.0, 8.0);
        }
        kit.lamp(vec3(self.half - 1.4, 4.4, -1.5), vec3(1.0, 0.42, 0.22) * 4.0, 6.5);
        let (inner, front) = (self.inner(), self.counter());
        for (x, z) in [(-0.55 * inner, 0.4 * front), (0.5 * inner, 0.4 * front), (0.0, front + 0.2)] {
            let lamp = Lamp::new(vec3(x, CEILING - 0.3, z), vec3(1.0, 0.95, 0.87) * 6.0, 6.5);
            kit.glows(Lamp { starts: Lamp::STEADY, haze: 0.0, ..lamp });
        }
    }

    /// Its walls, its board and its slab, as one sees them from the other end of the town.
    fn far_away(&self, kit: &mut Kit<'_>) {
        let [from, to] = self.slab();
        kit.block(vec3(-self.half, -STEP - 0.3, 0.0), vec3(self.half, ROOF + PARAPET, self.deep), PLASTER);
        kit.block(vec3(-self.half, BOARD[0], -OUT), vec3(from, BOARD[1], 0.0), RED);
        kit.block(vec3(from, -STEP - 0.3, -0.55), vec3(to, SLAB[1], THICK), RED);
    }

    /// Walls and roof.
    fn shell(&self, kit: &mut Kit<'_>) {
        let (half, deep, low) = (self.half, self.deep, -STEP - 0.3);
        let around = [vec2(half, 0.0), vec2(half, deep), vec2(-half, deep), vec2(-half, 0.0)];
        for pair in around.windows(2) {
            kit.upright(pair[0], pair[1], low, ROOF, [0.75, 1.0], PLASTER);
        }
        kit.flat([-half, 0.0, half, deep], ROOF, PARAPET, Paint::new(look::CONCRETE, [150, 149, 144]).aged(0.7), PLASTER);
        // The red of the board goes on along both sides, with a yellow line below it.
        for (from, to) in [(vec2(half + 0.012, 0.0), vec2(half + 0.012, deep)), (vec2(-half - 0.012, deep), vec2(-half - 0.012, 0.0))] {
            kit.upright(from, to, BOARD[0] + 0.1, ROOF + PARAPET, [0.95, 1.0], RED);
            kit.upright(from, to, BOARD[0], BOARD[0] + 0.1, [0.9, 0.95], YELLOW);
            if kit.sees(0.45) {
                kit.upright(from, to, low, 0.42, [0.65, 0.8], WINE.aged(0.5));
            }
        }
        for (low, high) in [
            (vec3(-half, low, 0.0), vec3(THICK - half, ROOF, deep)),
            (vec3(half - THICK, low, 0.0), vec3(half, ROOF, deep)),
            (vec3(-half, low, self.hall()), vec3(half, ROOF, deep)),
            (vec3(-half, CEILING, -OUT), vec3(half, ROOF, deep)),
        ] {
            kit.solid(low, high, false);
        }
        let mut dice = self.dice.fork(2);
        for index in 0..3 {
            kit.cooler(vec3(half - 1.3 - 1.4 * index as f32, ROOF, deep - 1.2));
        }
        kit.water_tank(vec3(1.2 - half, ROOF, deep - 1.4), &mut dice);
        // The pipe through which the smell of the kitchen leaves.
        if kit.sees(0.5) {
            let foot = vec3(-0.35 * half, ROOF, deep - 1.7);
            kit.post(foot, vec3(1.1, 0.75, 0.9), STEEL);
            let sides = kit.sides(12);
            kit.tube(&[foot + Vec3::Y * 0.7, foot + Vec3::Y * 1.75, foot + vec3(0.0, 1.95, -0.2), foot + vec3(0.0, 1.98, -0.55)], &[0.22], sides, STEEL);
        }
    }

    /// The board over the front, with a line of light along its lower edge and lamps in its underside.
    fn board(&self, kit: &mut Kit<'_>) {
        let ([from, to], [low, high], board) = ([-self.half - 0.06, self.slab()[0]], BOARD, &KILAT.board);
        kit.fascia(board, [vec2(from, -OUT), vec2(to, -OUT)], low, high);
        kit.picture(vec2(from, 0.25), vec2(from, -OUT), low, high, board.plain(), board.paint());
        kit.level([from, -OUT, to, 0.0], high, 1.0, STEEL);
        kit.upright(vec2(to, 0.0), vec2(from, 0.0), ROOF, high, [0.8, 1.0], STEEL);
        kit.ceiling([from, -OUT, to, 0.0], low, 0.5, WHITE);
        if !kit.near() {
            return;
        }
        let mut kit = kit.little();
        kit.block_shaded(vec3(from, low - 0.05, -OUT - 0.02), vec3(to, low + 0.03, 0.05 - OUT), Paint::new(look::LAMP, KILAT.trim), [0.9; 2], true);
        let count = ((to - from) / 1.7) as usize;
        for index in 0..count {
            let middle = vec3(from + (to - from) * (index as f32 + 0.5) / count as f32, low, -0.45);
            kit.lathe(middle, &[(0.1, 0.0), (0.085, -0.02)], 10, STEEL);
            let rim: Vec<Vec3> = (0..10).map(|it| Vec2::from_angle(it as f32 * 0.2 * PI) * 0.085).map(|it| middle + vec3(it.x, -0.012, it.y)).collect();
            kit.fan(&rim, Vec3::NEG_Y, 0.6, Paint::new(look::LAMP, [255, 244, 222]));
        }
    }

    /// The slab beside the front, with the emblem at its head and a poster behind glass at its foot.
    fn emblem(&self, kit: &mut Kit<'_>) {
        let ([from, to], front, high) = (self.slab(), -0.55, SLAB[1]);
        let (low, middle) = (vec3(from, -STEP - 0.3, front), 0.5 * (from + to));
        kit.solid(low, vec3(to, high, THICK), false);
        let skin = if kit.near() { panels(KILAT.main, [1.3, 0.85], 0.12).with([cladding::PANELS, 26, 17]) } else { RED };
        kit.block_shaded(low, vec3(to, high, THICK), skin, [0.75, 1.0], false);
        // A yellow edge that is lit from dusk on.
        let glow = Paint::new(look::LAMP, KILAT.trim);
        kit.block_shaded(vec3(from - 0.05, 0.1, front - 0.05), vec3(from + 0.05, high + 0.05, front + 0.05), glow, [0.9, 1.0], true);
        kit.block_shaded(vec3(from + 0.05, high - 0.05, front - 0.05), vec3(to, high + 0.05, front + 0.05), glow, [0.95, 1.0], true);
        let (half, z, foot) = (0.98, front - 0.09, high - 2.35);
        kit.block_shaded(vec3(middle - half - 0.04, foot - 0.04, z), vec3(middle + half + 0.04, foot + 2.0 * half + 0.04, front), WINE, [0.9, 1.0], true);
        kit.picture(vec2(middle - half, z - 0.012), vec2(middle + half, z - 0.012), foot, foot + 2.0 * half, part(EMBLEM), KILAT.printed());
        if !kit.sees(0.4) {
            return;
        }
        let cell = KILAT.posters[self.dice.fork(4).below(3)];
        kit.block_shaded(vec3(middle - 0.62, 0.62, front - 0.07), vec3(middle + 0.62, 2.48, front), FRAME, [0.75, 0.9], true);
        kit.picture(vec2(middle - 0.56, front - 0.075), vec2(middle + 0.56, front - 0.075), 0.71, 2.39, part(cell), hung(true).with([WALLS, 0, 0]));
    }

    /// The raised way in front of the glass, and the deck of the terrace.
    fn walk(&self, kit: &mut Kit<'_>) {
        let kerb = Paint::new(look::CONCRETE, [146, 143, 134]).aged(0.5);
        let out = -WALK - TERRACE;
        let edge = if self.terrace { 1.55 } else { self.half };
        let line = [vec2(-self.half, 0.0), vec2(-self.half, -WALK), vec2(edge, -WALK), vec2(edge, out), vec2(self.half, out), vec2(self.half, 0.0)];
        // Without a terrace it is as deep everywhere.
        let line: Vec<Vec2> = if self.terrace { line.to_vec() } else { [line[0], line[1], line[2], line[5]].to_vec() };
        kit.level([-self.half, -WALK, self.half, 0.0], 0.0, 0.7, TILES);
        if self.terrace {
            kit.level([edge, out, self.half, -WALK], 0.0, 0.95, TILES);
        }
        for pair in line.windows(2) {
            kit.upright(pair[0], pair[1], -STEP - 0.05, 0.0, [0.7, 0.9], kerb);
        }
        // Its edge is painted, so that nobody stumbles.
        kit.stripe(vec2(-self.half, 0.05 - WALK), vec2(edge, 0.05 - WALK), 0.1, YELLOW.aged(0.6));
    }

    fn front(&self, kit: &mut Kit<'_>) {
        let panes = self.glass();
        // It sticks out a little, so that it does not share a plane with the wall.
        kit.block_shaded(vec3(-self.half - 0.02, -STEP, -0.1), vec3(panes[0][0], BOARD[0], THICK), RED, [0.7, 0.55], false);
        for [from, to] in panes {
            kit.solid(vec3(from, 0.0, -0.05), vec3(to, CEILING, 0.1), true);
        }
        kit.solid(vec3(-DOOR, LINTEL, -0.05), vec3(DOOR, CEILING, 0.1), true);
        if kit.detail == Detail::Far {
            // What one sees of the room from there is that it is lit.
            let glow = Paint::new(look::PAINT, [176, 164, 148]).aged(0.0).with([90, 0, 0]);
            for [from, to] in panes {
                kit.indoors().upright(vec2(from, 0.0), vec2(to, 0.0), 0.0, CEILING, [0.5, 0.75], glow);
            }
            return;
        }
        for [from, to] in panes {
            kit.block_shaded(vec3(from, 0.0, -0.05), vec3(to, RIM, 0.05), FRAME, [0.65, 0.8], true);
            let count = ((to - from) / 1.4).round().max(1.0);
            let mut frames = kit.little();
            for index in 0..=count as usize {
                let x = from + (to - from) * index as f32 / count;
                frames.block_shaded(vec3(x - 0.03, RIM, -0.05), vec3(x + 0.03, CEILING, 0.05), FRAME, [0.7, 0.55], false);
            }
            for y in [LINTEL + 0.05, CEILING - 0.06] {
                frames.block_shaded(vec3(from, y, -0.045), vec3(to, y + 0.06, 0.045), FRAME, [0.7, 0.6], true);
            }
            kit.pane(vec2(from, 0.0), vec2(to, 0.0), RIM, CEILING, 0.75, GLASS);
        }
        self.door(kit);
    }

    /// The frame of the door, a mat before it, and what hangs beside it.
    fn door(&self, kit: &mut Kit<'_>) {
        {
            let mut kit = kit.little();
            kit.block_shaded(vec3(-DOOR, LINTEL, -0.09), vec3(DOOR, LINTEL + 0.16, 0.12), FRAME, [0.6, 0.6], true);
            kit.block_shaded(vec3(-DOOR, CEILING - 0.06, -0.045), vec3(DOOR, CEILING, 0.045), FRAME, [0.6, 0.6], true);
            kit.block(vec3(-0.95, 0.0, -1.2), vec3(0.95, 0.012, -0.12), Paint::new(look::CLOTH, [48, 50, 54]).aged(0.4));
        }
        kit.pane(vec2(-DOOR, 0.0), vec2(DOOR, 0.0), LINTEL + 0.16, CEILING, 0.6, GLASS);
        // When it is open, on both sides of the glass.
        let (from, to) = (-DOOR - 0.82, -DOOR - 0.24);
        kit.picture(vec2(from, 0.012), vec2(to, 0.012), 1.2, 1.78, part(KILAT.door), KILAT.printed());
        kit.indoors().upright(vec2(to, 0.02), vec2(from, 0.02), 1.2, 1.78, [0.7, 0.8], WHITE);
    }

    /// Tables below umbrellas, and plants in boxes along the edge.
    fn seats_outside(&self, kit: &mut Kit<'_>) {
        let (from, to, z) = (1.55, self.half, -WALK - 0.5 * TERRACE + 0.1);
        let count = ((to - from) / 2.4) as usize;
        for index in 0..count {
            let (x, mut dice) = (from + (to - from) * (index as f32 + 0.5) / count as f32, self.dice.fork(10 + index as u32));
            kit.furnished(|kit| for_four(&mut kit.at(vec3(x, 0.0, z), 0.0), &mut dice.clone()));
            if kit.sees(1.2) {
                kit.umbrella(vec3(x + 0.72, 0.0, z), 1.25, [KILAT.main, KILAT.trim]);
            }
            let plant = dice.pick(&["shrub", "calathea", "anthurium"]);
            kit.planter(vec3(x, 0.0, -WALK - TERRACE + 0.3), 0.28, plant, dice.range(0.4, 0.55), &mut dice);
        }
    }

    /// Bays for cars on the left, and narrow ones for scooters on the right, before the terrace if there is one.
    fn parking(&self, kit: &mut Kit<'_>, lot: &Lot, level: f32, front: f32) {
        let far = front - WALK - 0.35;
        let edge = 0.45 - 0.5 * lot.width;
        let bays = ((1.2 - edge) / 2.5).floor().max(1.0) as usize;
        let near = (far - 5.0).max(level + 0.1);
        for bay in 0..=bays {
            let x = edge + 2.5 * bay as f32;
            kit.stripe(vec2(x, near), vec2(x, far), 0.1, LINES);
            if bay == bays {
                break;
            }
            if kit.sees(0.15) {
                let stop = Paint::new(look::CONCRETE, [150, 146, 136]).aged(0.5);
                kit.little().block(vec3(x + 0.45, 0.0, far - 0.55), vec3(x + 2.05, 0.11, far - 0.4), stop);
            }
            kit.car_bay(vec3(x + 1.25, 0.0, far - 0.55 - 2.2), Vec2::Y);
        }
        // The box on a pole at the street needs the last corner on the right.
        let (from, to) = (1.7, 0.5 * lot.width - if self.terrace { 1.9 } else { 0.5 });
        let far = far - if self.terrace { TERRACE } else { 0.0 };
        let (bays, long) = (((to - from) / 0.85).floor() as usize, (far - level).min(2.05));
        for bay in 0..=bays {
            let x = from + 0.85 * bay as f32;
            kit.stripe(vec2(x, far - long), vec2(x, far), 0.08, LINES);
            if bay < bays {
                kit.bay(vec3(x + 0.42, 0.0, far - 0.5 * long));
            }
        }
    }

    /// Floor, walls and ceiling of the room, what hangs there, and the kitchen behind it.
    fn room(&self, kit: &mut Kit<'_>, stands: &[Stands]) {
        let (inner, pass) = (self.inner(), self.pass());
        let area = [-inner, 0.0, inner, pass];
        // The shader has to know where its lamps are, since it mirrors them.
        let (lines, lamps) = tubes_in([inner, pass], self.counter());
        let size = [floor::CERAMIC + floor::LINES + 2 - (lines % 2) as u8, (10.0 * inner) as u8, (10.0 * pass) as u8];
        let ground = Paint { colour: [180, 168, 148], ..CERAMIC };
        kit.lit_floor(area, 0.0, &[stands, &walls_of(area, CEILING)].concat(), ground.with(size));
        if kit.detail == Detail::Far {
            return;
        }
        let kit = &mut kit.indoors();
        kit.lit_ceiling(area, CEILING, &lamps, CEILED);
        kit.tubes(&lamps, CEILING);
        for (x, z) in [(-0.5 * inner, 0.42 * pass), (0.5 * inner, 0.42 * pass)] {
            // Between two lines of lamps.
            let x = ((x / 1.8).round() + if lines % 2 == 1 { 0.5 } else { 0.0 }) * 1.8;
            if kit.near() {
                cooler(&mut kit.at(vec3(x, CEILING, z), 0.0).little());
            }
        }
        self.walls(kit, stands);
        self.pictures(kit);
        self.screens(kit);
        self.cooking(kit);
    }

    fn walls(&self, kit: &mut Kit<'_>, stands: &[Stands]) {
        let (inner, pass, washing) = (self.inner(), self.pass(), self.washing());
        let box_end = TOILETS - inner;
        let slab = self.slab()[0];
        let wood = 1.12;
        // Beside where one eats there is wood up to one's shoulders, and paint above it.
        for (from, to) in [(vec2(-inner, 0.05), vec2(-inner, washing)), (vec2(inner, pass), vec2(inner, 0.05)), (vec2(inner, THICK + 0.005), vec2(slab, THICK + 0.005))] {
            kit.lit_wall([from, to], [0.0, wood], [0.0, CEILING], stands, PANELLED);
            kit.lit_wall([from, to], [wood, CEILING], [0.0, CEILING], stands, Paint { colour: [220, 205, 176], ..PLASTERED });
            kit.skirting([from, to], 0.0, 0.09, FRAME);
            kit.skirting([from, to], wood - 0.02, 0.04, WINE);
        }
        // The box with the toilets, and the wall of the kitchen beside and around the opening in it.
        kit.solid(vec3(-inner, 0.0, washing), vec3(box_end, CEILING, self.hall()), false);
        for (from, to) in [(vec2(-inner, washing), vec2(box_end, washing)), (vec2(box_end, washing), vec2(box_end, pass))] {
            kit.lit_wall([from, to], [0.0, CEILING], [0.0, CEILING], stands, TILED);
            kit.skirting([from, to], 0.0, 0.09, FRAME);
        }
        kit.solid(vec3(box_end, 0.0, pass), vec3(inner, CEILING, pass + 0.12), false);
        let ([a, b], [low, high]) = (self.opening(), OPENING);
        for (from, to, low, high) in [(box_end, a, 0.0, CEILING), (b, inner, 0.0, CEILING), (a, b, 0.0, low), (a, b, high, CEILING)] {
            kit.lit_wall([vec2(from, pass), vec2(to, pass)], [low, high], [0.0, CEILING], stands, TILED);
        }
    }

    /// Over the booths a picture along the whole wall, and on the other wall posters with a lamp behind them.
    fn pictures(&self, kit: &mut Kit<'_>) {
        let (inner, mut dice) = (self.inner(), self.dice.fork(20));
        let (count, from) = self.booths();
        let long = BOOTH[0] * count as f32;
        let wide = (long + 0.7).min(4.6);
        let (z, high) = (from + 0.5 * long - 0.5 * wide, wide * 384.0 / 1024.0);
        let x = 0.03 - inner;
        kit.block_shaded(vec3(-inner, 1.3, z - 0.03), vec3(x, 1.36 + high, z + wide + 0.03), WINE, [0.8, 0.9], true);
        kit.picture(vec2(x + 0.004, z), vec2(x + 0.004, z + wide), 1.33, 1.33 + high, part(MURAL), hung(false));
        let first = dice.below(4);
        let (from, to) = (0.9, self.counter() - 0.9);
        let count = ((to - from) / 1.5) as usize;
        for index in 0..count {
            let z = from + (to - from) * (index as f32 + 0.5) / count as f32;
            let x = inner - 0.05;
            kit.block_shaded(vec3(x, 1.3, z - 0.47), vec3(inner, 2.72, z + 0.47), FRAME, [0.75, 0.9], true);
            kit.picture(vec2(x - 0.004, z + 0.43), vec2(x - 0.004, z - 0.43), 1.365, 2.655, part(KILAT.posters[(first + index) % 4]), hung(true));
        }
        // Where one orders, waits, washes one's hands and finds a toilet.
        let ([from, to], front, washing) = (self.along(), self.counter(), self.washing());
        for (x, cell) in [(from + TILL[0] + 0.5 * TILL[1], ORDER_HERE), (to - FETCH, FETCH_HERE)] {
            hanging(kit, vec3(x, 2.8, front + 0.1), [1.3, 0.0], CEILING, cell, hung(true));
        }
        for (x, wide, cell) in [(1.72 - inner, 1.2, WASH_HERE), (0.62 - inner, 0.8, TOILET)] {
            let high = wide * 64.0 / 312.0;
            kit.block_shaded(vec3(x - 0.5 * wide, 2.2, washing - 0.03), vec3(x + 0.5 * wide, 2.2 + high, washing), FRAME, [0.8, 0.9], true);
            kit.picture(vec2(x - 0.5 * wide, washing - 0.034), vec2(x + 0.5 * wide, washing - 0.034), 2.2, 2.2 + high, part(cell), hung(true));
        }
    }

    /// What can be had, over the counter, and whose order is ready.
    fn screens(&self, kit: &mut Kit<'_>) {
        let ([from, to], back) = (self.along(), self.pass());
        let (front, low, middle) = (back - 0.55, 2.24, self.middle());
        kit.block_shaded(vec3(from + 0.002, low - 0.12, front), vec3(self.inner() - 0.002, CEILING - 0.002, back - 0.002), WINE, [0.72, 0.8], true);
        kit.block_shaded(vec3(from + 0.002, low - 0.16, front - 0.02), vec3(self.inner() - 0.002, low - 0.12, back - 0.002), YELLOW, [0.8, 0.8], true);
        let mut screen = |x: f32, wide: f32, cell: [f32; 4]| {
            let tall = wide * (cell[3] - cell[1]) / (cell[2] - cell[0]);
            let foot = low + 0.5 * (0.844 - tall);
            kit.block_shaded(vec3(x - 0.5 * wide - 0.018, foot - 0.018, front - 0.05), vec3(x + 0.5 * wide + 0.018, foot + tall + 0.018, front), FRAME, [0.75, 0.85], true);
            kit.picture(vec2(x - 0.5 * wide, front - 0.053), vec2(x + 0.5 * wide, front - 0.053), foot, foot + tall, part(cell), KILAT.lit());
        };
        for (index, cell) in MENUS.into_iter().enumerate() {
            screen(middle + 1.56 * (index as f32 - 1.5), 1.5, cell);
        }
        screen((middle + 3.12 + 0.62).min(to - 0.5), 1.0, READY);
    }

    /// The middle of the opening to the kitchen and of the screens above it. On its right there is one more screen.
    fn middle(&self) -> f32 {
        let [from, to] = self.along();
        0.5 * (from + to) - 0.45
    }

    fn opening(&self) -> [f32; 2] {
        [self.middle() - 1.7, self.middle() + 1.7]
    }

    /// The kitchen, as one sees it through the opening: a hood over fryers and a hot plate, and shelves on both sides.
    fn cooking(&self, kit: &mut Kit<'_>) {
        let ([a, b], [low, high], back, hall) = (self.opening(), OPENING, self.pass(), self.hall());
        let ends = [TOILETS - self.inner(), self.inner()];
        // Its frame is of steel, and one puts on its sill what is ready.
        for (from, to, down, up) in [(a - 0.05, a, low, high), (b, b + 0.05, low, high), (a - 0.05, b + 0.05, high, high + 0.05)] {
            kit.block_shaded(vec3(from, down, back - 0.02), vec3(to, up, back + 0.14), STEEL, [0.7, 0.8], true);
        }
        kit.block_shaded(vec3(a - 0.05, low - 0.04, back - 0.2), vec3(b + 0.05, low, back + 0.4), STEEL, [0.7, 0.9], true);
        kit.level([ends[0], back + 0.12, ends[1], hall], 0.0, 0.6, Paint::new(look::PAINT, [150, 146, 140]).aged(0.3).with([60, 0, 0]));
        for (from, to) in [(vec2(ends[0], back + 0.12), vec2(ends[0], hall)), (vec2(ends[0], hall), vec2(ends[1], hall)), (vec2(ends[1], hall), vec2(ends[1], back + 0.12))] {
            kit.upright(from, to, 0.0, CEILING, [0.5, 0.72], TILED);
        }
        kit.ceiling([ends[0], back + 0.12, ends[1], hall], CEILING, 0.7, CEILED);
        if !kit.sees(0.3) {
            return;
        }
        // The hood, with a line of light below it.
        let mut kit = kit.little();
        let (x0, x1, z) = (a - 0.3, b + 0.3, hall - 1.05);
        kit.block_shaded(vec3(x0, 2.05, z), vec3(x1, 2.55, hall), STEEL, [0.75, 0.85], true);
        kit.block_shaded(vec3(x0 + 0.1, 2.55, z + 0.3), vec3(x1 - 0.1, CEILING, hall), STEEL.shaded(0.9), [0.8, 0.7], false);
        kit.block_shaded(vec3(x0 + 0.2, 2.03, z + 0.35), vec3(x1 - 0.2, 2.05, z + 0.45), GLOW, [1.0; 2], true);
        kit.block_shaded(vec3(x0, 0.0, z + 0.25), vec3(x1, 0.9, hall), STEEL, [0.35, 0.85], true);
        // Fryers with their baskets, and the plate for the burgers.
        for one in 0..3 {
            let (x, wide) = (x0 + 0.35 + 0.56 * one as f32, 0.44);
            kit.level([x, z + 0.32, x + wide, hall - 0.2], 0.905, 0.6, enamel([62, 40, 18], 220));
            kit.block_shaded(vec3(x + 0.03, 0.9, z + 0.4), vec3(x + wide - 0.03, 1.0, hall - 0.35), STEEL.shaded(0.75), [0.6, 0.9], true);
            kit.beam(vec3(x + 0.5 * wide, 0.99, z + 0.4), vec3(x + 0.5 * wide, 1.07, z + 0.16), 0.03, 0.02, FRAME);
        }
        let from = x0 + 2.15;
        kit.block_shaded(vec3(from, 0.9, z + 0.3), vec3(x1 - 0.1, 0.95, hall - 0.1), FRAME, [0.7, 0.85], true);
        for one in 0..8 {
            let at = vec3(from + 0.2 + 0.24 * (one % 4) as f32, 0.95, z + 0.45 + 0.22 * (one / 4) as f32);
            kit.lathe(at, &[(0.055, 0.0), (0.058, 0.012), (0.05, 0.02), (0.0, 0.021)], 8, enamel([84, 48, 30], 40));
        }
        // What is ready lies below warm lamps.
        for x in [a + 0.45, 0.5 * (a + b), b - 0.45] {
            kit.block_shaded(vec3(x - 0.4, high - 0.12, back - 0.02), vec3(x + 0.4, high - 0.06, back + 0.16), STEEL, [0.7, 0.8], true);
            kit.block_shaded(vec3(x - 0.36, high - 0.135, back + 0.02), vec3(x + 0.36, high - 0.12, back + 0.10), EMBER, [1.0; 2], true);
        }
        if !kit.near() {
            return;
        }
        let mut dice = self.dice.fork(30);
        for one in 0..14 {
            let at = vec3(a + 0.2 + (b - a - 0.4) * (one as f32 + 0.5) / 14.0, low, back + dice.range(-0.08, 0.2));
            let kept = dice.chance(0.75);
            let paper = dice.pick(&[YELLOW, RED, TOP]);
            if kept {
                kit.lathe(at, &[(0.046, 0.0), (0.054, 0.02), (0.05, 0.05), (0.03, 0.068), (0.0, 0.07)], 9, paper);
            }
        }
    }

    /// How many booths there are along the left wall, and where the first one begins.
    fn booths(&self) -> (usize, f32) {
        let from = 1.0;
        (((self.washing() - 1.45 - from) / BOOTH[0]) as usize, from)
    }

    /// All that stands on the floor, and everybody who is there.
    fn furnish(&self, kit: &mut Kit<'_>) {
        let (inner, front) = (self.inner(), self.counter());
        let (count, from) = self.booths();
        for index in 0..count {
            booth(&mut kit.at(vec3(-inner, 0.0, from + BOOTH[0] * index as f32), -FRAC_PI_2), &mut self.dice.fork(100 + index as u32));
        }
        self.at_the_window(kit);
        // Tables between the booths and the way from the door to the counter, and on its other side a high one with more of
        // them behind it if there is room.
        self.tables(kit, [BOOTH[1] + 0.95 - inner, 1.95, -1.5, front - 2.0], 120);
        let (left, right, until) = (2.75, inner - 0.75, front - 1.9);
        let more = until - 3.7 > FOR_FOUR.y;
        let z = if more { 2.45 } else { 0.5 * (1.7 + until) };
        self.high_table(&mut kit.at(vec3(0.5 * (left + right), 0.0, z), 0.0), (right - left).clamp(1.8, 3.0));
        if more {
            self.tables(kit, [left - 0.4, 3.7, right + 0.4, until], 140);
        }
        for (index, z) in [2.2, 3.15].into_iter().enumerate() {
            order_screen(&mut kit.at(vec3(1.58, 0.0, z), -FRAC_PI_2), index);
        }
        bins(&mut kit.at(vec3(self.slab()[0] + 0.95, 0.0, THICK + 0.01), PI));
        sauces(&mut kit.at(vec3(inner, 0.0, front - 0.75), FRAC_PI_2));
        basins(&mut kit.at(vec3(1.72 - inner, 0.0, self.washing()), 0.0));
        door_of_the_toilets(&mut kit.at(vec3(0.62 - inner, 0.0, self.washing()), 0.0));
        self.desk(kit);
        self.behind_the_desk(kit);
    }

    /// Tables for four in rows over such an area.
    fn tables(&self, kit: &mut Kit<'_>, [x0, z0, x1, z1]: [f32; 4], number: u32) {
        // One gets to every chair between two columns of them, so the rows may stand closer.
        let columns = ((x1 - x0) / (FOR_FOUR.x + 0.62)) as usize;
        let rows = ((z1 - z0 + 0.35) / (FOR_FOUR.y + 0.35)) as usize;
        for index in 0..columns * rows {
            let (column, row) = ((index % columns) as f32, (index / columns) as f32);
            let mut dice = self.dice.fork(number + index as u32);
            let place = vec3(x0 + (x1 - x0) * (column + 0.5) / columns as f32, 0.0, z0 + (z1 - z0) * (row + 0.5) / rows as f32);
            for_four(&mut kit.at(place, dice.range(-0.03, 0.03)), &mut dice);
        }
    }

    /// On the right of the door a board along the glass with stools before it, from which one looks at the street, and on
    /// its left small tables for two.
    fn at_the_window(&self, kit: &mut Kit<'_>) {
        let mut dice = self.dice.fork(40);
        let (from, to) = (DOOR + 0.45, self.slab()[0] - 0.04);
        let (near, far) = (0.18, 0.58);
        kit.solid(vec3(from, 0.0, near), vec3(to, BAR, far), true);
        kit.block_shaded(vec3(from, BAR - 0.045, near), vec3(to, BAR, far), WOOD, [0.7, 0.95], true);
        for x in [from + 0.08, to - 0.08] {
            kit.stave(vec3(x, 0.0, near + 0.1), vec3(0.06, BAR - 0.045, 0.06), FRAME);
        }
        let count = ((to - from) / 0.62) as usize;
        for index in 0..count {
            let x = from + (to - from) * (index as f32 + 0.5) / count as f32;
            let mut kit = kit.at(vec3(x, 0.0, far + 0.18), PI);
            stool(&mut kit);
            meal(&mut kit, [STOOL, BAR], 0.18, &mut dice);
            if index % 2 == 0 {
                pendant(&mut kit.at(vec3(0.0, 2.2, 0.38), 0.0), CEILING - 2.2);
            }
        }
        let (from, to) = (BOOTH[1] + 0.35 - self.inner(), -DOOR - 0.35);
        let count = ((to - from) / 1.75) as usize;
        for index in 0..count {
            let mut kit = kit.at(vec3(from + (to - from) * (index as f32 + 0.5) / count as f32, 0.0, 0.62), 0.0);
            table(&mut kit, vec2(0.62, 0.66), TABLE);
            for turn in [FRAC_PI_2, -FRAC_PI_2] {
                let mut kit = kit.at(vec3(-0.55 * turn.signum(), 0.0, 0.0), turn);
                chair(&mut kit, YELLOW);
                meal(&mut kit, [SEAT, TABLE], 0.24, &mut dice);
            }
        }
    }

    /// A long one at which one sits on stools, below lamps that hang from the ceiling. Its frame begins below its middle.
    fn high_table(&self, kit: &mut Kit<'_>, long: f32) {
        let (mut dice, half) = (self.dice.fork(50), vec2(0.5 * long, 0.36));
        kit.solid(vec3(-half.x, 0.0, -half.y), vec3(half.x, BAR, half.y), true);
        kit.block_shaded(vec3(-half.x, BAR - 0.05, -half.y), vec3(half.x, BAR, half.y), WOOD, [0.7, 0.95], true);
        for x in [0.18 - half.x, half.x - 0.18] {
            for z in [-0.24, 0.24] {
                kit.stave(vec3(x, 0.0, z), vec3(0.06, BAR - 0.05, 0.06), FRAME);
            }
            kit.stave(vec3(x, 0.24, 0.0), vec3(0.05, 0.05, 0.48), FRAME);
        }
        let seats = (long / 0.66) as usize;
        for index in 0..seats {
            let x = long * ((index as f32 + 0.5) / seats as f32 - 0.5);
            for side in [-1.0, 1.0] {
                let mut kit = kit.at(vec3(x, 0.0, side * (half.y + 0.17)), if side < 0.0 { 0.0 } else { PI });
                stool(&mut kit);
                meal(&mut kit, [STOOL, BAR], 0.17, &mut dice);
            }
        }
        for lamp in 0..3 {
            pendant(&mut kit.at(vec3(long * 0.31 * (lamp as f32 - 1.0), 2.05, 0.0), 0.0), CEILING - 2.05);
        }
    }

    /// The counter, with those who take orders behind it.
    fn desk(&self, kit: &mut Kit<'_>) {
        let ([from, to], front, [deep, high]) = (self.along(), self.counter(), DESK);
        let inner = self.inner();
        kit.solid(vec3(from, 0.0, front), vec3(to, high, front + deep), true);
        kit.block_shaded(vec3(from, 0.0, front + 0.07), vec3(to, 0.1, front + deep - 0.05), FRAME, [0.35, 0.45], false);
        kit.block_shaded(vec3(from, 0.1, front + 0.03), vec3(to, high - 0.05, front + deep - 0.02), RED, [0.55, 0.85], true);
        kit.block_shaded(vec3(from, high - 0.05, front - 0.02), vec3(to, high, front + deep), TOP, [0.75, 0.95], true);
        // The flap through which those who work there come and go.
        kit.solid(vec3(to, 0.0, front + 0.24), vec3(inner, high, front + 0.3), true);
        kit.block_shaded(vec3(to + 0.01, 0.14, front + 0.24), vec3(inner - 0.01, high - 0.05, front + 0.28), RED, [0.55, 0.85], true);
        kit.block_shaded(vec3(to + 0.01, high - 0.05, front + 0.2), vec3(inner - 0.01, high, front + 0.32), TOP, [0.8, 0.95], true);
        kit.battens([from + 0.02, to - 0.02], [0.12, high - 0.17], front + 0.004, 8, WOOD);
        if kit.near() {
            kit.little().block_shaded(vec3(from, high - 0.075, front + 0.005), vec3(to, high - 0.05, front + 0.03), GLOW, [0.9; 2], true);
        }
        let mut dice = self.dice.fork(60);
        for till in 0..TILLS {
            let x = from + TILL[0] + TILL[1] * till as f32;
            kit.prop_shaded(Prop::CashRegister, vec3(x + 0.12, high, front + 0.38), 0.0, -0.9);
            if till < 2 {
                kit.keeper(vec3(x + 0.05, 0.0, front + deep + 0.42), vec2(0.0, -1.0), KILAT.shirt);
            }
            kit.order_point(vec3(x, 0.0, front - 0.45));
            kit.customer(vec3(x + dice.range(-0.1, 0.1), 0.0, front - 0.45), vec2(0.0, 1.0));
            sticker(&mut kit.at(vec3(x, 0.0, front - 1.4), 0.0));
            // What can be had lies on the counter as well, for those who cannot read what is far away.
            let (wide, near) = (0.21, front + 0.04);
            let at = |x: f32, z: f32| vec3(x, high + 0.003, z);
            let left = x - 0.5;
            let places = [at(left - wide, near), at(left + wide, near), at(left + wide, near + 0.236), at(left - wide, near + 0.236)];
            lying(kit, places, MENUS[till % 4], KILAT.hung());
        }
        // Whoever has ordered waits here, where trays are filled.
        let x = to - FETCH;
        kit.keeper(vec3(x + 0.2, 0.0, front + deep + 0.42), vec2(0.0, -1.0), KILAT.shirt);
        kit.customer(vec3(x - 0.1, 0.0, front - 0.5), vec2(0.0, 1.0));
        trays(&mut kit.at(vec3(x + 0.72, high, front + 0.3), 0.0), 9);
        for (at, turn) in [(x - 0.42, 0.06), (x + 0.12, -0.05)] {
            kit.prop_shaded(Prop::BurgerTray, vec3(at, high, front + 0.24), PI + turn, -0.9);
        }
    }

    /// What stands along the wall of the kitchen: machines for drinks and for ice cream, cups, and fries.
    fn behind_the_desk(&self, kit: &mut Kit<'_>) {
        let ([from, to], back) = (self.along(), self.pass());
        let (deep, high) = (0.6, 0.9);
        kit.solid(vec3(from, 0.0, back - deep), vec3(to, high, back), true);
        kit.block_shaded(vec3(from, 0.0, back - deep), vec3(to, high, back), STEEL, [0.45, 0.85], true);
        // Whoever cooks stands behind the opening.
        kit.keeper(vec3(self.middle() + 0.4, 0.0, back + 0.85), vec2(0.0, -1.0), [228, 228, 222]);
        if !kit.sees(0.15) {
            return;
        }
        let [a, b] = self.opening();
        drinks(&mut kit.at(vec3(0.5 * (from + a) + 0.1, high, back), 0.0));
        ice_cream(&mut kit.at(vec3(b + 0.55, high, back), 0.0));
        let mut dice = self.dice.fork(61);
        for one in 0..5 {
            fries(&mut kit.at(vec3(a + 0.35 + 0.16 * one as f32, high, back - 0.36 + dice.range(-0.04, 0.04)), dice.range(-0.2, 0.2)), &mut dice);
        }
        for one in 0..3 {
            cups(&mut kit.at(vec3(b - 0.7 + 0.13 * one as f32, high, back - 0.38), 0.0), 9 - 2 * one);
        }
    }
}

/// The opening between the kitchen and the counter: how high its sill and its head are.
const OPENING: [f32; 2] = [1.18, 1.98];
/// How many tills there are, how far the first one is from the left end of the counter, and how far apart they are. The
/// place where one fetches one's order is so far from its right end.
const TILLS: usize = 3;
const TILL: [f32; 2] = [1.3, 1.75];
const FETCH: f32 = 1.35;

/// A part of a page on something that lies: its places are the lower left corner of the picture, the lower right one, and
/// so on around it, as one sees it from above.
fn lying(kit: &mut Kit<'_>, places: [Vec3; 4], cell: [f32; 4], paint: Paint) {
    let [left, top, right, bottom] = part(cell);
    kit.little().quad(places, Vec3::Y, [vec2(left, bottom), vec2(right, bottom), vec2(right, top), vec2(left, top)], [0.9; 4], paint);
}

/// A round sticker on the floor, where one waits.
fn sticker(kit: &mut Kit<'_>) {
    const RADIUS: f32 = 0.27;
    if !kit.sees(0.25) {
        return;
    }
    let ([left, top, right, bottom], sides) = (part(QUEUE), 20);
    let mut kit = kit.little();
    let mut corner = |way: Vec2| {
        let on = 0.5 + 0.49 * way;
        kit.corner(vec3(way.x * RADIUS, 0.003, way.y * RADIUS), Vec3::Y, vec2(left + (right - left) * on.x, bottom + (top - bottom) * on.y), 0.85, hung(false))
    };
    let middle = corner(Vec2::ZERO);
    let rim: Vec<u32> = (0..sides).map(|it| corner(Vec2::from_angle(it as f32 / sides as f32 * TAU))).collect();
    for side in 0..sides {
        kit.triangle([middle, rim[side], rim[(side + 1) % sides]]);
    }
}

/// Whoever sits here, so high above the floor, with their meal before them on a table or a bar that is so high. They look
/// along z, and it begins so far before them.
fn meal(kit: &mut Kit<'_>, [seat, table]: [f32; 2], reach: f32, dice: &mut Dice) {
    let (taken, left, turn) = (dice.chance(TAKEN), dice.chance(0.12), dice.range(-0.08, 0.08));
    if taken {
        kit.guest(Vec3::ZERO, Vec2::Y, seat);
    }
    // Some have gone and not carried their tray away.
    if taken || left {
        kit.prop_shaded(Prop::BurgerTray, vec3(0.0, table, reach + 0.17), PI + turn, -0.9);
    }
}

/// A cushion: a block whose edges along z are round.
fn pad(kit: &mut Kit<'_>, low: Vec3, high: Vec3, paint: Paint) {
    if !kit.near() {
        return kit.block_shaded(low, high, paint, [0.6, 0.85], false);
    }
    const CORNER: usize = 4;
    let (half, middle) = (0.5 * (high - low), 0.5 * (low + high));
    let round = 0.8 * half.x.min(half.y);
    let sides = 4 * CORNER;
    let on = |it: usize| {
        let (corner, step) = (it % sides / CORNER, it % CORNER);
        let way = Vec2::from_angle((corner as f32 + step as f32 / (CORNER - 1) as f32) * FRAC_PI_2);
        let [x, y] = [[1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]][corner];
        vec2(x * (half.x - round), y * (half.y - round)) + round * way
    };
    let outline: Vec<Vec2> = (0..=sides).map(on).collect();
    let at = |u: f32, v: f32| {
        let along = u * sides as f32;
        let first = (along as usize).min(sides - 1);
        let on = outline[first].lerp(outline[first + 1], along - first as f32);
        vec3(middle.x + on.x, middle.y + on.y, low.z + (high.z - low.z) * v)
    };
    kit.surface([sides, 1], vec2(4.0 * (half.x + half.y), high.z - low.z), &at, &|it| (it - middle) * vec3(1.0, 1.0, 0.0), 0.8, paint);
    for (z, out) in [(low.z, Vec3::NEG_Z), (high.z, Vec3::Z)] {
        let end: Vec<Vec3> = outline[..sides].iter().map(|it| vec3(middle.x + it.x, middle.y + it.y, z)).collect();
        kit.fan(&end, out, 0.75, paint);
    }
}

/// Two benches that look at each other across a table, for four. x runs from the back of one to the back of the other, and
/// -z points into the room, away from the wall behind them.
fn booth(kit: &mut Kit<'_>, dice: &mut Dice) {
    let [long, deep] = BOOTH;
    for (place, turn) in [(Vec3::ZERO, 0.0), (vec3(long, 0.0, -deep), PI)] {
        let mut kit = kit.at(place, turn);
        bench(&mut kit, deep);
        for z in [-0.29, -0.85] {
            meal(&mut kit.at(vec3(0.33, 0.0, z), FRAC_PI_2), [SEAT, TABLE], 0.27, dice);
        }
    }
    table(&mut kit.at(vec3(0.5 * long, 0.0, -0.5 * deep), 0.0), vec2(long - 1.2, deep - 0.06), TABLE);
}

/// A bench for two along z, whose back is at x = 0.
fn bench(kit: &mut Kit<'_>, deep: f32) {
    kit.solid(vec3(0.0, 0.0, -deep), vec3(0.54, SEAT, 0.0), true);
    kit.solid(vec3(0.0, SEAT, -deep), vec3(0.14, 1.12, 0.0), true);
    kit.block_shaded(vec3(0.03, 0.0, 0.04 - deep), vec3(0.47, 0.09, 0.0), FRAME, [0.3, 0.4], false);
    kit.block_shaded(vec3(0.0, 0.09, -deep), vec3(0.53, SEAT - 0.11, 0.0), WOOD, [0.5, 0.7], true);
    kit.block_shaded(vec3(0.0, SEAT - 0.11, -deep), vec3(0.055, 1.12, 0.0), WOOD, [0.6, 0.95], true);
    let mut soft = |low: Vec2, high: Vec2| pad(kit, vec3(low.x, low.y, 0.012 - deep), vec3(high.x, high.y, -0.012), LEATHER);
    soft(vec2(0.06, SEAT - 0.11), vec2(0.57, SEAT + 0.012));
    for y in [SEAT + 0.03, SEAT + 0.34] {
        soft(vec2(0.056, y), vec2(0.15, y + 0.3));
    }
}

/// A table with a top of that size on one leg, or on two if it is long.
fn table(kit: &mut Kit<'_>, size: Vec2, high: f32) {
    let half = 0.5 * size;
    kit.solid(vec3(-half.x, 0.0, -half.y), vec3(half.x, high, half.y), true);
    kit.block_shaded(vec3(-half.x, high - 0.032, -half.y), vec3(half.x, high, half.y), TOP, [0.7, 0.95], true);
    // Its edge is red.
    let lip = vec3(0.003, 0.0, 0.003);
    kit.little().block_shaded(vec3(-half.x, high - 0.028, -half.y) - lip, vec3(half.x, high - 0.004, half.y) + lip, RED, [0.7, 0.8], false);
    let long = if size.x > size.y { Vec3::X * (half.x - 0.24) } else { Vec3::Z * (half.y - 0.24) };
    let legs = if size.max_element() > 0.9 { vec![-long, long] } else { vec![Vec3::ZERO] };
    let sides = kit.round(12);
    for foot in legs {
        kit.lathe(foot, &[(0.2, 0.0), (0.2, 0.012), (0.05, 0.028), (0.034, 0.05), (0.034, high - 0.03)], sides, FRAME);
    }
}

/// A table for four, who sit before and behind it.
fn for_four(kit: &mut Kit<'_>, dice: &mut Dice) {
    table(kit, vec2(FOR_FOUR.x, 0.7), TABLE);
    let shell = dice.pick(&[RED, YELLOW, WOOD.aged(0.02)]);
    for (x, side) in [(-0.3, -1.0), (0.3, -1.0), (0.3, 1.0), (-0.3, 1.0)] {
        let away = 0.59 + dice.range(0.0, 0.05);
        let mut kit = kit.at(vec3(x, 0.0, side * away), if side < 0.0 { 0.0 } else { PI });
        chair(&mut kit, shell);
        meal(&mut kit, [SEAT, TABLE], away - 0.35, dice);
    }
}

/// A chair with a shell in one piece on four thin legs. Whoever sits on it looks along z.
fn chair(kit: &mut Kit<'_>, shell: Paint) {
    /// From the front edge of its seat to the top of its back: how far ahead, and how high.
    const LINE: [Vec2; 8] =
        [vec2(0.215, 0.425), vec2(0.19, 0.447), vec2(0.06, 0.442), vec2(-0.10, 0.436), vec2(-0.175, 0.455), vec2(-0.215, 0.52), vec2(-0.245, 0.66), vec2(-0.262, 0.80)];
    kit.solid(vec3(-0.2, 0.0, -0.24), vec3(0.2, 0.8, 0.2), true);
    let at = |u: f32, v: f32| {
        let along = v * (LINE.len() - 1) as f32;
        let first = (along as usize).min(LINE.len() - 2);
        let on = LINE[first].lerp(LINE[first + 1], along - first as f32);
        // The sides of the seat come up a little around whoever sits there, and those of the back come forward.
        let (aside, back) = (2.0 * u - 1.0, ((v - 0.5) / 0.3).clamp(0.0, 1.0));
        let bow = aside * aside;
        vec3(aside * (0.215 - 0.02 * back), on.y + 0.02 * bow * (1.0 - back), on.x + 0.035 * bow * back)
    };
    let parts = if kit.near() { [6, 14] } else { [2, 7] };
    let (size, behind) = (vec2(0.43, 0.85), vec3(0.0, -0.7, -0.7));
    kit.surface(parts, size, &at, &|_| -behind, 0.85, shell);
    kit.surface(parts, size, &|u, v| at(u, v) + 0.014 * behind, &|_| behind, 0.55, shell.shaded(0.85));
    let sides = if kit.near() { 6 } else { 3 };
    let mut kit = kit.little();
    for x in [-1.0, 1.0] {
        for (z, out) in [(0.13, 0.19), (-0.12, -0.23)] {
            kit.tube(&[vec3(0.14 * x, 0.436, z), vec3(0.19 * x, 0.0, out)], &[0.0105], sides, STEEL);
        }
    }
}

/// A high stool with a red cushion, and a ring for one's feet.
fn stool(kit: &mut Kit<'_>) {
    kit.solid(vec3(-0.17, 0.0, -0.17), vec3(0.17, STOOL, 0.17), true);
    let sides = kit.round(16);
    kit.lathe(Vec3::ZERO, &[(0.205, 0.0), (0.205, 0.012), (0.05, 0.03), (0.026, 0.05), (0.026, STOOL - 0.07)], sides, STEEL);
    kit.lathe(Vec3::Y * (STOOL - 0.078), &[(0.0, 0.0), (0.165, 0.0), (0.178, 0.02), (0.178, 0.052), (0.16, 0.074), (0.0, 0.078)], sides, LEATHER);
    if kit.near() {
        let ring: Vec<Vec3> = (0..=12).map(|it| Vec2::from_angle(it as f32 / 12.0 * TAU) * 0.15).map(|it| vec3(it.x, 0.32, it.y)).collect();
        let mut kit = kit.little();
        kit.tube(&ring, &[0.009], 5, STEEL);
        kit.beam(vec3(-0.15, 0.32, 0.0), vec3(0.15, 0.32, 0.0), 0.012, 0.012, STEEL);
    }
}

/// A tall screen at which one orders by oneself, and whoever does. -z points to them.
fn order_screen(kit: &mut Kit<'_>, index: usize) {
    let (half, high) = (0.29, 1.78);
    kit.solid(vec3(-half, 0.0, -0.2), vec3(half, high, 0.2), true);
    kit.block_shaded(vec3(-0.27, 0.0, -0.2), vec3(0.27, 0.018, 0.2), FRAME, [0.4, 0.6], true);
    kit.block_shaded(vec3(-half, 0.018, -0.05), vec3(half, high, 0.05), WHITE, [0.5, 0.95], true);
    kit.block_shaded(vec3(-half, high, -0.055), vec3(half, high + 0.05, 0.055), RED, [0.9, 0.95], true);
    kit.picture(vec2(-0.235, -0.054), vec2(0.235, -0.054), 0.88, 0.88 + 0.47 * 256.0 / 144.0, part(ORDER), KILAT.lit());
    kit.order_point(vec3(0.0, 0.0, -0.72));
    kit.customer(vec3(if index == 0 { 0.05 } else { -0.05 }, 0.0, -0.72), vec2(0.0, 1.0));
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    // Below it one pays with a card, and gets a slip with one's number.
    kit.block_shaded(vec3(0.04, 0.68, -0.10), vec3(0.16, 0.84, -0.05), FRAME, [0.7, 0.8], true);
    kit.upright(vec2(0.055, -0.102), vec2(0.145, -0.102), 0.77, 0.825, [0.9; 2], Paint::new(look::LAMP, [120, 200, 255]).with([1, 0, 0]));
    kit.block_shaded(vec3(-0.17, 0.72, -0.062), vec3(-0.03, 0.78, -0.05), enamel([150, 152, 154], 90), [0.7, 0.8], true);
    kit.block_shaded(vec3(-0.14, 0.745, -0.064), vec3(-0.06, 0.752, -0.05), FRAME, [0.3, 0.3], true);
    kit.upright(vec2(-half, -0.052), vec2(half, -0.052), 0.10, 0.56, [0.6, 0.8], RED);
}

/// Two bins in a box with flaps, on which trays are left. -z points into the room.
fn bins(kit: &mut Kit<'_>) {
    let (half, high, deep) = (0.62, 1.08, 0.5);
    kit.solid(vec3(-half, 0.0, -deep), vec3(half, high, 0.0), true);
    kit.block_shaded(vec3(0.02 - half, 0.0, 0.03 - deep), vec3(half - 0.02, 0.08, 0.0), FRAME, [0.3, 0.4], false);
    kit.block_shaded(vec3(-half, 0.08, -deep), vec3(half, high - 0.03, 0.0), WOOD, [0.5, 0.85], true);
    kit.block_shaded(vec3(-half - 0.01, high - 0.03, -deep - 0.01), vec3(half + 0.01, high, 0.0), TOP, [0.75, 0.95], true);
    // A rim keeps the trays from sliding off.
    kit.block_shaded(vec3(-half, high, -0.03), vec3(half, high + 0.16, 0.0), WOOD, [0.7, 0.9], true);
    for x in [-0.31, 0.31] {
        let z = -deep - 0.004;
        kit.block_shaded(vec3(x - 0.245, 0.66, z - 0.01), vec3(x + 0.245, 0.94, -deep), FRAME, [0.6, 0.8], true);
        kit.picture(vec2(x - 0.225, z - 0.014), vec2(x + 0.225, z - 0.014), 0.685, 0.91, part(THANKS), hung(false));
        kit.little().upright(vec2(x - 0.28, z), vec2(x + 0.28, z), 0.12, 0.60, [0.55, 0.75], RED);
        trays(&mut kit.at(vec3(x, high, -0.2), 0.0), if x < 0.0 { 6 } else { 3 });
    }
}

/// Trays in a pile, with a sheet of paper on the upper one.
fn trays(kit: &mut Kit<'_>, count: usize) {
    if !kit.sees(0.2) {
        return;
    }
    let (half, thick) = (vec2(0.205, 0.145), 0.014);
    let mut kit = kit.little();
    let brown = enamel([70, 34, 30], 70);
    let top = thick * count as f32;
    if kit.near() {
        for one in 0..count {
            let (y, slip) = (thick * one as f32, 0.004 * (one % 3) as f32);
            kit.block_shaded(vec3(slip - half.x, y + 0.004, slip - half.y), vec3(half.x + slip, y + thick, half.y + slip), brown, [0.6, 0.8], true);
        }
    } else {
        kit.block_shaded(vec3(-half.x, 0.0, -half.y), vec3(half.x, top, half.y), brown, [0.6, 0.8], true);
    }
    let (x, z, y) = (half.x - 0.015, half.y - 0.015, top + 0.002);
    lying(&mut kit, [vec3(-x, y, -z), vec3(x, y, -z), vec3(x, y, z), vec3(-x, y, z)], PAPER, KILAT.hung());
}

/// A cupboard along the wall with chili and tomato sauce to pump, and napkins and straws. -z points into the room.
fn sauces(kit: &mut Kit<'_>) {
    let (long, deep, high) = (1.1, 0.48, 1.0);
    kit.solid(vec3(0.0, 0.0, -deep), vec3(long, high, 0.0), true);
    kit.block_shaded(vec3(0.02, 0.0, 0.03 - deep), vec3(long - 0.02, 0.08, 0.0), FRAME, [0.3, 0.4], false);
    kit.block_shaded(vec3(0.0, 0.08, -deep), vec3(long, high - 0.04, 0.0), RED, [0.5, 0.85], true);
    kit.block_shaded(vec3(-0.01, high - 0.04, -deep - 0.01), vec3(long + 0.01, high, 0.0), TOP, [0.75, 0.95], true);
    kit.customer(vec3(0.5 * long, 0.0, -deep - 0.5), vec2(0.0, 1.0));
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    for x in [0.01, 0.55] {
        kit.block_shaded(vec3(x, 0.12, -deep - 0.012), vec3(x + 0.53, high - 0.08, -deep), WOOD, [0.55, 0.8], true);
        kit.block_shaded(vec3(x + 0.2, high - 0.17, -deep - 0.03), vec3(x + 0.33, high - 0.155, -deep - 0.012), STEEL, [0.7, 0.8], true);
    }
    // Each stands in a can of steel, and its pump has the colour of what comes out.
    for (index, colour) in [[186, 28, 20], [206, 44, 26], [232, 150, 30]].into_iter().enumerate() {
        let foot = vec3(0.17 + 0.21 * index as f32, high, -0.24);
        let own = enamel(colour, 120);
        kit.lathe(foot, &[(0.085, 0.0), (0.085, 0.2), (0.075, 0.215), (0.0, 0.218)], 14, STEEL);
        kit.lathe(foot + Vec3::Y * 0.216, &[(0.02, 0.0), (0.016, 0.05), (0.03, 0.055), (0.03, 0.075), (0.0, 0.08)], 8, own);
        kit.tube(&[foot + vec3(0.0, 0.26, 0.0), foot + vec3(0.0, 0.265, -0.09), foot + vec3(0.0, 0.225, -0.125)], &[0.008], 6, STEEL);
        kit.upright(vec2(foot.x - 0.045, foot.z - 0.087), vec2(foot.x + 0.045, foot.z - 0.087), high + 0.06, high + 0.14, [0.9; 2], own);
    }
    kit.block_shaded(vec3(0.74, high, -0.33), vec3(0.88, high + 0.17, -0.15), FRAME, [0.7, 0.9], true);
    kit.block_shaded(vec3(0.76, high + 0.03, -0.342), vec3(0.86, high + 0.12, -0.33), enamel([240, 240, 236], 10), [0.85, 0.9], true);
    kit.lathe(vec3(0.99, high, -0.24), &[(0.045, 0.0), (0.045, 0.12), (0.0, 0.12)], 10, STEEL);
    for one in 0..7 {
        let way = Vec2::from_angle(0.9 * one as f32) * 0.026;
        let foot = vec3(0.99 + way.x, high + 0.1, -0.24 + way.y);
        kit.tube(&[foot, foot + vec3(0.5 * way.x, 0.13, 0.5 * way.y)], &[0.0035], 4, [RED, TOP, YELLOW][one % 3]);
    }
}

/// Two basins in a white top below a mirror, for those who eat with their hands.
fn basins(kit: &mut Kit<'_>) {
    let (half, deep, high) = (0.62, 0.48, 0.84);
    kit.solid(vec3(-half, 0.0, -deep), vec3(half, high, 0.0), true);
    kit.block_shaded(vec3(-half, 0.3, 0.03 - deep), vec3(half, high - 0.05, 0.0), WOOD, [0.5, 0.75], true);
    kit.block_shaded(vec3(-half, high - 0.05, -deep), vec3(half, high, 0.0), TOP, [0.75, 0.95], true);
    kit.upright(vec2(-half, -0.012), vec2(half, -0.012), 1.12, 2.02, [0.9; 2], Paint::new(look::PAINT, [176, 188, 194]).aged(0.0).with([250, 0, 0]));
    kit.customer(vec3(-0.3, 0.0, -deep - 0.42), vec2(0.0, 1.0));
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    let white = enamel([218, 218, 212], 170);
    for x in [-0.3, 0.3] {
        let foot = vec3(x, high, -0.26);
        kit.lathe(foot, &[(0.10, 0.0), (0.17, 0.05), (0.185, 0.11), (0.178, 0.113), (0.16, 0.055), (0.05, 0.02), (0.0, 0.018)], 18, white);
        kit.tube(&[vec3(x, high, -0.05), vec3(x, high + 0.22, -0.05), vec3(x, high + 0.25, -0.1), vec3(x, high + 0.22, -0.18)], &[0.012], 8, STEEL);
        // Soap in a box on the wall.
        kit.block_shaded(vec3(x + 0.21, 1.16, -0.1), vec3(x + 0.3, 1.34, -0.012), WHITE, [0.7, 0.9], true);
        kit.block_shaded(vec3(x + 0.225, 1.13, -0.09), vec3(x + 0.285, 1.16, -0.03), FRAME, [0.6, 0.7], true);
    }
}

/// It is shut. -z points into the room.
fn door_of_the_toilets(kit: &mut Kit<'_>) {
    let (half, high) = (0.42, 2.08);
    let mut kit = kit.little();
    kit.block_shaded(vec3(-half - 0.05, 0.0, -0.035), vec3(half + 0.05, high + 0.05, 0.0), FRAME, [0.5, 0.8], false);
    kit.block_shaded(vec3(-half, 0.01, -0.05), vec3(half, high, -0.03), WOOD, [0.5, 0.85], false);
    kit.block_shaded(vec3(-half + 0.02, 0.03, -0.054), vec3(half - 0.02, 0.28, -0.05), STEEL, [0.5, 0.6], true);
    if kit.near() {
        kit.tube(&[vec3(half - 0.08, 1.02, -0.05), vec3(half - 0.08, 1.02, -0.1), vec3(half - 0.2, 1.02, -0.1)], &[0.01], 6, STEEL);
        disc(&mut kit, vec2(0.0, 1.55), Vec2::splat(0.09), [-0.056, 0.005], [WINE, WINE]);
    }
}

/// A machine from which six kinds of drinks come, on a shelf at the wall behind it.
fn drinks(kit: &mut Kit<'_>) {
    let (half, deep, high) = (0.52, 0.5, 0.78);
    kit.block_shaded(vec3(-half, 0.0, -deep), vec3(half, 0.06, 0.0), FRAME, [0.5, 0.7], true);
    kit.block_shaded(vec3(-half, 0.06, 0.2 - deep), vec3(half, 0.4, 0.0), STEEL, [0.6, 0.75], true);
    kit.block_shaded(vec3(-half, 0.4, -deep), vec3(half, high, 0.0), STEEL, [0.8, 0.95], true);
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    let drinks = [[70, 30, 16], [226, 110, 20], [54, 150, 60], [196, 40, 90], [236, 200, 60], [120, 180, 214]];
    for (index, colour) in drinks.into_iter().enumerate() {
        let x = (index as f32 - 2.5) * 0.165;
        kit.block_shaded(vec3(x - 0.07, 0.47, -deep - 0.008), vec3(x + 0.07, 0.72, -deep), enamel(colour, 160), [0.8, 0.95], true);
        kit.block_shaded(vec3(x - 0.025, 0.3, 0.06 - deep), vec3(x + 0.025, 0.4, 0.12 - deep), FRAME, [0.6, 0.7], true);
    }
    for one in 0..9 {
        let x = 0.11 * (one as f32 - 4.0);
        kit.block_shaded(vec3(x - 0.04, 0.06, 0.03 - deep), vec3(x + 0.04, 0.064, 0.19 - deep), STEEL, [0.6, 0.8], false);
    }
}

/// A machine for soft ice cream, with two levers.
fn ice_cream(kit: &mut Kit<'_>) {
    let (half, deep, high) = (0.27, 0.52, 0.86);
    kit.block_shaded(vec3(-half, 0.0, -deep), vec3(half, high, 0.0), WHITE, [0.6, 0.95], true);
    kit.block_shaded(vec3(0.02 - half, 0.36, -deep - 0.03), vec3(half - 0.02, 0.62, -deep), STEEL, [0.7, 0.9], true);
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    for x in [-0.11, 0.11] {
        kit.lathe(vec3(x, 0.32, -deep - 0.045), &[(0.012, 0.0), (0.03, 0.04), (0.03, 0.12)], 8, STEEL);
        kit.beam(vec3(x, 0.52, -deep - 0.03), vec3(x, 0.58, -deep - 0.12), 0.02, 0.014, FRAME);
        kit.lathe(vec3(x, 0.565, -deep - 0.125), &[(0.0, 0.0), (0.02, 0.012), (0.02, 0.028), (0.0, 0.04)], 8, RED);
    }
    kit.block_shaded(vec3(0.04 - half, 0.04, -deep - 0.12), vec3(half - 0.04, 0.07, -deep), STEEL, [0.6, 0.8], true);
    kit.upright(vec2(0.03 - half, -deep - 0.003), vec2(half - 0.03, -deep - 0.003), 0.67, 0.83, [0.9; 2], enamel([240, 150, 170], 90));
}

/// Fries in a red box.
fn fries(kit: &mut Kit<'_>, dice: &mut Dice) {
    let sticks = [0, 1, 2, 3, 4, 5, 6, 7].map(|_| [dice.range(-0.8, 0.8), dice.range(-0.5, 0.5), dice.range(0.03, 0.065)]);
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    kit.block_shaded(vec3(-0.045, 0.0, -0.022), vec3(0.045, 0.085, 0.022), RED, [0.7, 0.9], false);
    for [x, z, high] in sticks {
        let foot = vec3(0.036 * x, 0.075, 0.016 * z);
        kit.beam(foot, foot + vec3(0.012 * x, high, 0.01 * z), 0.008, 0.008, enamel([240, 196, 92], 20));
    }
}

/// So many cups in each other, upside down.
fn cups(kit: &mut Kit<'_>, count: usize) {
    let sides = kit.round(12);
    let mut kit = kit.little();
    let tall = 0.13 + 0.012 * count as f32;
    kit.lathe(Vec3::ZERO, &[(0.044, 0.0), (0.043, 0.012), (0.041, tall - 0.11), (0.03, tall), (0.0, tall)], sides, TOP);
    if kit.near() {
        for one in 0..count {
            kit.lathe(Vec3::Y * (0.012 * one as f32), &[(0.0455, 0.0), (0.0455, 0.004), (0.043, 0.005)], sides, if one % 2 == 0 { RED } else { TOP });
        }
    }
}

#[cfg(test)]
mod tests {
    use studio_core::BuildingKind;

    use super::*;
    use crate::inside::ways::Ways;
    use crate::mesh::Mesh;
    use crate::tests::some_lot;

    /// Widths and depths of lots, as the island has them.
    const SIZES: [[f32; 2]; 6] = [[14.0, 20.0], [14.6, 22.0], [15.4, 23.5], [16.2, 25.0], [17.6, 26.5], [19.0, 29.0]];

    fn built([width, depth]: [f32; 2], detail: Detail) -> Mesh {
        let seed = (width * 10.0) as u32;
        let lot = Lot { front: Vec2::ZERO, into: Vec2::Y, level: 0.0, low: -0.4, street: -0.1, width, depth, ..some_lot(BuildingKind::FastFood, seed) };
        let mut mesh = Mesh::default();
        crate::build(&mut mesh, detail, &lot);
        mesh
    }

    fn flat(it: Vec3) -> Vec2 {
        vec2(it.x, it.z)
    }

    /// Whoever comes from the street gets to the tills, to every seat and to everything else.
    #[test]
    fn one_gets_everywhere_in_a_restaurant() {
        let mut problems = Vec::new();
        for size in SIZES {
            let mesh = built(size, Detail::Far);
            let half = 0.5 * size[0];
            let ways = Ways::over_steps(&mesh, [vec2(-half, -1.0), vec2(half, size[1])], vec2(0.0, 0.2), 0.26);
            assert!(mesh.facts.customers.len() >= 7, "{size:?}: only {} customers", mesh.facts.customers.len());
            assert_eq!(mesh.facts.keepers.len(), 4, "{size:?}");
            assert!((5..40).contains(&mesh.facts.guests.len()), "{size:?}: {} guests", mesh.facts.guests.len());
            for (place, _) in mesh.facts.customers.iter().filter(|it| !ways.get_to(flat(it.0))) {
                problems.push(format!("{size:?}: no customer gets to {place}\n{}", ways.plan()));
            }
            for (place, way, _) in &mesh.facts.guests {
                // From a side, or from beside whoever sits next to them.
                let near = |step: usize| flat(*place) + Vec2::from_angle(0.4 * (step % 16) as f32).rotate(*way) * (0.4 + 0.15 * (step / 16) as f32);
                if !(0..64).any(|step| ways.get_to(near(step))) {
                    problems.push(format!("{size:?}: nobody gets to the seat at {place}\n{}", ways.plan()));
                }
            }
        }
        assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.join("\n"));
    }

    /// Chairs may be pushed a little below their tables, but nothing else shares its place with anything.
    #[test]
    fn nothing_in_a_restaurant_stands_in_something_else() {
        for size in SIZES {
            let house = House { half: (0.5 * size[0] - 0.45).min(8.2), deep: 12.0f32.max(size[1] - 11.4).min(13.4), terrace: true, dice: Dice::new(size[0] as u32) };
            let mut mesh = Mesh::default();
            house.furnish(&mut Kit::new(&mut mesh, Detail::Far, Vec3::ZERO, Vec2::Y));
            let bounds = |it: &crate::Firm| (it.places.into_iter().fold(Vec3::MAX, Vec3::min), it.places.into_iter().fold(Vec3::MIN, Vec3::max));
            let around: Vec<(Vec3, Vec3)> = mesh.firm.iter().map(bounds).collect();
            assert!(around.len() > 40, "{size:?} is empty");
            for (index, (low, high)) in around.iter().enumerate() {
                assert!(low.x > -house.inner() - 0.01 && high.x < house.inner() + 0.01 && low.z > 0.1 && high.z < house.hall(), "{size:?}: {low} to {high} is in a wall");
                for (from, to) in &around[..index] {
                    let shared = (high.min(*to) - low.max(*from)).min_element();
                    assert!(shared < 0.09, "{size:?}: what stands from {low} to {high} is {shared} m deep in what stands from {from} to {to}");
                }
            }
        }
    }

    #[test]
    fn the_same_people_are_in_a_restaurant_from_everywhere() {
        for size in SIZES {
            let near = built(size, Detail::Near).facts;
            for detail in [Detail::Middle, Detail::Far, Detail::Distant] {
                let facts = built(size, detail).facts;
                assert_eq!((&facts.keepers, &facts.customers, &facts.guests), (&near.keepers, &near.customers, &near.guests), "{size:?} at {detail:?}");
                assert_eq!((&facts.bays, &facts.car_bays), (&near.bays, &near.car_bays), "{size:?} at {detail:?}");
            }
        }
    }
}
