//! A shop: a house with a front of glass under a wide board, and the room behind it. Its
//! frame begins on its floor, in the middle of the glass, and z leads into it.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use super::chest::chest;
use super::{Brand, FRAME, GLASS, STEEL, STEP, WHITE, enamel, goods, part};
use crate::dice::Dice;
use crate::lamplit::{LINES_APART, Stands, tubes_in, walls_of};
use crate::leaf::{Door, Make};
use crate::lettering::Hand;
use crate::masks::{disc, ribbon};
use crate::mesh::{Detail, Kit, Paint, floor, look, room};
use crate::props::{Dye, Prop};
use crate::rack::{Back, Goods, Rack, Stuff};

pub struct Shop<'a> {
    pub brand: &'a Brand,
    /// Half of its width, and from the glass to its back, both outside.
    pub half: f32,
    pub deep: f32,
    pub dice: Dice,
}

/// Heights above its floor: where the ceiling hangs, where the board begins and ends, and
/// where its roof is.
const CEILING: f32 = 2.95;
const BOARD: [f32; 2] = [3.0, 4.25];
const ROOF: f32 = 3.35;
const PARAPET: f32 = 0.4;
/// So far the board sticks out over the way in front of the shop.
const OUT: f32 = 0.95;
const THICK: f32 = 0.15;
/// The door: half of its width, and its height.
const DOOR: f32 = 1.05;
const LINTEL: f32 = 2.3;
/// The wall below the glass, and how wide what stands at both ends of the front is.
const SILL: f32 = 0.38;
const PILLAR: f32 = 0.4;
/// Above this the wall behind the counter has the colour of the shop.
const BAND: f32 = 2.25;
/// Half of the way that leads from the door to the fridges.
const AISLE: f32 = 0.95;
/// Baskets stand behind the glass on the left of the door.
const BASKETS: Vec3 = vec3(-2.6, 0.0, 0.45);
/// How deep and how high fridges are.
const FRIDGES: f32 = 0.74;
const FRIDGE_TOP: f32 = 2.05;
/// The boards of wood above them end here.
const SLATS_TOP: f32 = 2.64;
/// Racks in the middle of the room, and those along its walls: how deep and how high they are, and their boards.
const ISLAND: f32 = 0.43;
const ISLAND_HIGH: f32 = 1.62;
const ISLAND_BOARDS: [f32; 5] = [0.15, 0.47, 0.78, 1.08, 1.36];
const SHELF: f32 = 0.45;
const SHELF_HIGH: f32 = 2.04;
const SHELF_BOARDS: [f32; 6] = [0.15, 0.50, 0.84, 1.16, 1.47, 1.77];
/// What the boards of a brand say about shelves, in that order.
const SHELVES: [Goods; 3] = [Goods::Snacks, Goods::Kitchen, Goods::Washing];
/// How deep the baskets at the end of a row are.
const ENDS: f32 = 0.36;

/// Pixels of the page of goods.
const PAPERS: [f32; 4] = [0.0, 768.0, 512.0, 1024.0];
const PAY: [f32; 4] = [768.0, 768.0, 1024.0, 896.0];

pub(super) const TILES: Paint = Paint::new(look::FLOOR, [184, 179, 168]).aged(0.15);
/// Pale tiles, walls and ceiling of the room. Nothing in there is as bright as its lamps, or one would see no shape.
pub(super) const CERAMIC: Paint = Paint::new(look::FLOOR, [188, 185, 176]).aged(0.1);
pub(super) const PLASTERED: Paint = Paint::new(look::PAINT, [216, 211, 199]).aged(0.05).with([36, room::ROLLED, 0]);
pub(super) const CEILED: Paint = Paint::new(look::PAINT, [226, 223, 214]).aged(0.0).with([8, 0, 0]);
pub(super) const PLASTER: Paint = Paint::new(look::PLASTER, [212, 206, 193]).aged(0.35);
const GRANITE: Paint = Paint::new(look::PAINT, [58, 60, 64]).aged(0.2).with([140, 0, 0]);
const PAPER: Paint = Paint::new(look::PAINT, [222, 219, 208]).aged(0.05).with([10, 0, 0]);
/// Its lamps are always on.
pub const TUBE: Paint = Paint::new(look::LAMP, [255, 251, 242]).with([1, 0, 0]);
const BULB: Paint = Paint::new(look::LAMP, [255, 244, 222]);

impl Shop<'_> {
    /// How deep the way in front of the glass is.
    pub const WALK: f32 = 1.6;

    fn inner(&self) -> f32 {
        self.half - THICK
    }

    /// How deep its room is. Behind that is where the fridges are filled from.
    fn hall(&self) -> f32 {
        (self.deep - THICK).min(10.0)
    }

    /// Where the counter stands, whose front looks to the way from the door.
    fn counter(&self) -> Vec3 {
        vec3(1.8 - self.inner(), 0.0, 1.95)
    }

    /// What stands by itself, where, and which way it looks: the counter, the ice chest and the
    /// coffee.
    fn stands(&self) -> [(Prop, Vec3, f32); 3] {
        [
            (Prop::Counter, self.counter(), FRAC_PI_2),
            (Prop::IceChest, vec3(2.3, 0.0, 1.45), -FRAC_PI_2),
            (Prop::CoffeeMachine, vec3(0.46 - self.inner(), 0.0, 4.3), FRAC_PI_2),
        ]
    }

    /// Where cartons are piled up.
    fn offer(&self) -> Vec3 {
        vec3(0.5 * (2.1 + self.inner()), 0.0, 1.35)
    }

    pub fn build(&self, kit: &mut Kit<'_>) {
        kit.hook(vec3(self.half - 0.3, 3.85, 0.4));
        kit.register(self.counter() + Vec3::Y * 1.05, self.brand.shirt);
        self.customers(kit);
        self.lamps(kit);
        kit.hang_two(Vec3::ZERO, DOOR - 0.04, LINTEL, Door::new(Make::Framed, FRAME), 0.0);
        if kit.detail == Detail::Distant {
            self.far_away(kit);
            return;
        }
        self.shell(kit);
        self.board(kit);
        self.walk(kit);
        self.front(kit);
        self.room(kit);
    }

    /// Where they stand: at the counter, at the fridges, and at the shelves on the right wall.
    fn customers(&self, kit: &mut Kit<'_>) {
        kit.customer(self.counter() + vec3(0.92, 0.0, -0.3), vec2(-1.0, 0.0));
        kit.customer(vec3(0.42 * self.half, 0.0, self.hall() - FRIDGES - 0.5), vec2(0.0, 1.0));
        kit.customer(vec3(self.inner() - SHELF - 0.42, 0.0, 4.6), vec2(1.0, 0.0));
    }

    /// What shines on the yard, and on those who come in. The room and all that stands in it
    /// are lit without them: see rooms.wgsl.
    fn lamps(&self, kit: &mut Kit<'_>) {
        for side in [-0.55, 0.55] {
            kit.lamp(vec3(side * self.half, BOARD[0] - 0.15, -0.8), Lamp::WHITE * 6.0, 8.0);
        }
        let back = self.hall() - 2.8;
        for (x, z) in [(-0.55 * self.half, 3.0), (0.55 * self.half, 3.0), (0.0, back)] {
            let lamp = Lamp::new(vec3(x, CEILING - 0.3, z), vec3(1.0, 0.98, 0.94) * 6.0, 6.5);
            kit.glows(Lamp { starts: Lamp::STEADY, haze: 0.0, ..lamp });
        }
    }

    /// Its board and its walls, as one sees them from the other end of the town.
    fn far_away(&self, kit: &mut Kit<'_>) {
        kit.block(vec3(-self.half, -STEP - 0.3, 0.0), vec3(self.half, ROOF + PARAPET, self.deep), PLASTER);
        kit.block(vec3(-self.half, BOARD[0], -OUT), vec3(self.half, BOARD[1], 0.0), enamel(self.brand.main, 40));
    }

    /// Walls and roof.
    fn shell(&self, kit: &mut Kit<'_>) {
        let (half, deep, low) = (self.half, self.deep, -STEP - 0.3);
        let around = [vec2(half, 0.0), vec2(half, deep), vec2(-half, deep), vec2(-half, 0.0)];
        for pair in around.windows(2) {
            kit.upright(pair[0], pair[1], low, ROOF, [0.75, 1.0], PLASTER);
        }
        kit.flat([-half, 0.0, half, deep], ROOF, PARAPET, Paint::new(look::CONCRETE, [150, 149, 144]).aged(0.7), PLASTER);
        // The colours of the board go on along both sides.
        for (from, to) in [(vec2(half + 0.012, 0.0), vec2(half + 0.012, deep)), (vec2(-half - 0.012, deep), vec2(-half - 0.012, 0.0))] {
            kit.upright(from, to, BOARD[0] + 0.07, ROOF + PARAPET, [0.95, 1.0], enamel(self.brand.main, 40));
            kit.upright(from, to, BOARD[0], BOARD[0] + 0.07, [0.9, 0.95], enamel(self.brand.trim, 40));
            if kit.sees(0.45) {
                kit.upright(from, to, low, 0.42, [0.65, 0.8], enamel(self.brand.dark, 30).aged(0.5));
            }
        }
        let wall = |x: f32, z: f32, wide: f32, long: f32| (vec3(x, low, z), vec3(x + wide, ROOF, z + long));
        for (low, high) in [
            wall(-half, 0.0, THICK, deep),
            wall(half - THICK, 0.0, THICK, deep),
            wall(-half, self.hall(), 2.0 * half, deep - self.hall()),
            (vec3(-half, CEILING, -OUT), vec3(half, ROOF, deep)),
        ] {
            kit.solid(low, high, false);
        }
        let mut dice = self.dice.fork(2);
        for index in 0..dice.below(2) + 2 {
            let at = vec3(half - 1.3 - 1.4 * index as f32, ROOF, deep - 1.6);
            kit.cooler(at);
        }
        kit.water_tank(vec3(1.2 - half, ROOF, deep - 1.4), &mut dice);
    }

    /// The board over the front, with lamps in its underside.
    fn board(&self, kit: &mut Kit<'_>) {
        let (half, [low, high]) = (self.half + 0.06, BOARD);
        let board = &self.brand.board;
        kit.fascia(board, [vec2(-half, -OUT), vec2(half, -OUT)], low, high);
        kit.picture(vec2(-half, 0.25), vec2(-half, -OUT), low, high, board.plain(), board.paint());
        kit.picture(vec2(half, -OUT), vec2(half, 0.25), low, high, board.plain(), board.paint());
        kit.level([-half, -OUT, half, 0.0], high, 1.0, STEEL);
        kit.upright(vec2(half, 0.0), vec2(-half, 0.0), ROOF, high, [0.8, 1.0], STEEL);
        kit.ceiling([-half, -OUT, half, 0.0], low, 0.5, WHITE);
        if !kit.near() {
            return;
        }
        let mut kit = kit.little();
        let count = (2.0 * half / 1.9) as usize;
        for index in 0..count {
            let middle = vec3(((index as f32 + 0.5) / count as f32 - 0.5) * 2.0 * half, low, -0.5);
            kit.lathe(middle, &[(0.1, 0.0), (0.085, -0.02)], 10, STEEL);
            let rim: Vec<Vec3> = (0..10).map(|it| Vec2::from_angle(it as f32 * 0.2 * PI) * 0.085).map(|it| middle + vec3(it.x, -0.012, it.y)).collect();
            kit.fan(&rim, Vec3::NEG_Y, 0.6, BULB);
        }
        // Seams between its plates.
        for index in 1..(2.0 * half / 1.22) as usize {
            let x = -half + 1.22 * index as f32;
            kit.block(vec3(x - 0.004, low + 0.1, -OUT - 0.004), vec3(x + 0.004, high - 0.06, -OUT), enamel(self.brand.main, 10).shaded(0.55));
        }
    }

    /// The raised way in front of the glass.
    fn walk(&self, kit: &mut Kit<'_>) {
        let (half, out) = (self.half, -Self::WALK);
        kit.level([-half, out, half, 0.0], 0.0, 0.7, TILES);
        let kerb = Paint::new(look::CONCRETE, [146, 143, 134]).aged(0.5);
        for (from, to) in [(vec2(-half, 0.0), vec2(-half, out)), (vec2(-half, out), vec2(half, out)), (vec2(half, out), vec2(half, 0.0))] {
            kit.upright(from, to, -STEP - 0.05, 0.0, [0.7, 0.9], kerb);
        }
        // Its edge is painted, so that nobody stumbles.
        kit.stripe(vec2(-half, out + 0.05), vec2(half, out + 0.05), 0.1, enamel(self.brand.trim, 20).aged(0.6));
    }

    fn front(&self, kit: &mut Kit<'_>) {
        let edge = self.half - PILLAR;
        // They stick out a little, so that they do not share a plane with the walls.
        for (from, to) in [(-self.half - 0.02, -edge), (edge, self.half + 0.02)] {
            kit.block_shaded(vec3(from, -STEP, -0.1), vec3(to, BOARD[0], THICK), enamel(self.brand.main, 90), [0.7, 0.55], false);
        }
        for (from, to) in [(-edge, -DOOR), (DOOR, edge)] {
            kit.solid(vec3(from, 0.0, -0.05), vec3(to, CEILING, 0.1), true);
        }
        kit.solid(vec3(-DOOR, LINTEL, -0.05), vec3(DOOR, CEILING, 0.1), true);
        if kit.detail == Detail::Far {
            // What one sees of the room from there is that it is lit.
            let glow = Paint::new(look::PAINT, [168, 176, 172]).aged(0.0).with([90, 0, 0]);
            for (from, to) in [(-edge, -DOOR), (DOOR, edge)] {
                kit.upright(vec2(from, 0.0), vec2(to, 0.0), 0.0, SILL, [0.7, 0.8], GRANITE);
                kit.indoors().upright(vec2(from, 0.0), vec2(to, 0.0), SILL, CEILING, [0.5, 0.75], glow);
            }
            return;
        }
        for (side, (from, to)) in [(-edge, -DOOR), (DOOR, edge)].into_iter().enumerate() {
            kit.block_shaded(vec3(from, 0.0, -0.05), vec3(to, SILL, 0.05), GRANITE, [0.65, 0.8], false);
            kit.indoors().upright(vec2(to, 0.055), vec2(from, 0.055), 0.0, SILL, [0.5, 0.7], WHITE);
            self.frames(kit, from, to);
            kit.pane(vec2(from, 0.0), vec2(to, 0.0), SILL, CEILING, 0.75, GLASS);
            self.posters(kit, from, to, side);
        }
        self.door(kit);
    }

    /// Bars of dark metal around the panes.
    fn frames(&self, kit: &mut Kit<'_>, from: f32, to: f32) {
        let count = ((to - from) / 1.35).round().max(1.0);
        let mut kit = kit.little();
        for index in 0..=count as usize {
            let x = from + (to - from) * index as f32 / count;
            kit.block_shaded(vec3(x - 0.025, SILL, -0.045), vec3(x + 0.025, CEILING, 0.045), FRAME, [0.7, 0.55], false);
        }
        for y in [SILL, LINTEL, CEILING - 0.05] {
            kit.block_shaded(vec3(from, y, -0.04), vec3(to, y + 0.05, 0.04), FRAME, [0.7, 0.6], true);
        }
    }

    /// The frame of the door, and what hangs beside it.
    fn door(&self, kit: &mut Kit<'_>) {
        {
            let mut kit = kit.little();
            for side in [-1.0, 1.0] {
                let x = side * DOOR;
                kit.block_shaded(vec3(x - 0.04, 0.0, -0.06), vec3(x + 0.04, CEILING, 0.1), FRAME, [0.7, 0.55], false);
            }
            kit.block_shaded(vec3(-DOOR, LINTEL, -0.09), vec3(DOOR, LINTEL + 0.16, 0.12), FRAME, [0.6, 0.6], true);
            kit.block_shaded(vec3(-DOOR, CEILING - 0.05, -0.04), vec3(DOOR, CEILING, 0.04), FRAME, [0.6, 0.6], true);
        }
        kit.pane(vec2(-DOOR, 0.0), vec2(DOOR, 0.0), LINTEL + 0.16, CEILING, 0.6, GLASS);
        // When it is open, on both sides of the glass, and a mat to wipe one's feet on.
        let (x, y) = (DOOR + 0.42, 1.28);
        self.sheet(kit, x, y, vec2(0.52, 0.52 * (self.brand.door[3] - self.brand.door[1]) / 256.0), self.brand.door);
        let mut kit = kit.little();
        kit.block(vec3(-0.95, 0.0, -1.15), vec3(0.95, 0.012, -0.12), Paint::new(look::CLOTH, [48, 50, 54]).aged(0.4));
    }

    /// Something printed that sticks to the inside of the glass, white behind.
    fn sheet(&self, kit: &mut Kit<'_>, x: f32, y: f32, size: Vec2, cell: [f32; 4]) {
        let (from, to) = (x - 0.5 * size.x, x + 0.5 * size.x);
        kit.picture(vec2(from, 0.012), vec2(to, 0.012), y, y + size.y, part(cell), self.brand.printed());
        kit.indoors().upright(vec2(to, 0.02), vec2(from, 0.02), y, y + size.y, [0.7, 0.8], PAPER);
    }

    fn posters(&self, kit: &mut Kit<'_>, from: f32, to: f32, side: usize) {
        let mut dice = self.dice.fork(10 + side as u32);
        let count = ((to - from - 0.3) / 0.86) as usize;
        let first = dice.below(self.brand.posters.len());
        // Next to the door hang the hours on the right.
        for index in 0..count {
            let x = from + (index as f32 + 0.5) * (to - from) / count as f32;
            if dice.chance(0.2) || (side == 1 && x < DOOR + 1.0) {
                continue;
            }
            let cell = self.brand.posters[(first + index + 2 * side) % self.brand.posters.len()];
            self.sheet(kit, x, 0.5, vec2(0.6, 0.9), cell);
        }
    }

    /// What is behind the glass.
    fn room(&self, kit: &mut Kit<'_>) {
        let (inner, hall) = (self.inner(), self.hall());
        let stands = self.in_the_way();
        for &(low, high) in &stands {
            kit.solid(low, high, true);
        }
        let stands: Vec<Stands> = stands.iter().map(|(low, high)| Stands::new([low.x, low.z, high.x, high.z], high.y)).collect();
        let area = [-inner, 0.0, inner, hall];
        // The shader has to know where its lamps are, since it mirrors them.
        let (lines, lamps) = tubes_in([inner, hall], hall - FRIDGES);
        let lines = [floor::LINES + 2 - (lines % 2) as u8, lines as u8];
        let size = [floor::CERAMIC + lines[0], (10.0 * inner) as u8, (10.0 * hall) as u8];
        kit.lit_floor(area, 0.0, &[&stands[..], &walls_of(area, CEILING)].concat(), CERAMIC.with(size));
        if kit.detail == Detail::Far {
            return;
        }
        let kit = &mut kit.indoors();
        self.walls(kit, &stands);
        self.ceiling(kit, usize::from(lines[1]), &lamps);
        self.till(kit);
        self.beside_the_door(kit);
        self.shelves(kit);
        self.fridges(kit);
    }

    /// The lowest and the highest corner of all that nobody walks through. Cameras look past it. Racks and fridges are
    /// solid by themselves.
    fn in_the_way(&self) -> Vec<(Vec3, Vec3)> {
        let (inner, hall, offer) = (self.inner(), self.hall(), self.offer());
        let cold = if self.pays_out() { self.first_fridge() } else { -inner };
        let mut all = vec![
            (vec3(cold, 0.0, hall - FRIDGES), vec3(inner, FRIDGE_TOP, hall)),
            (vec3(-inner, 0.0, 0.5), vec3(0.45 - inner, 2.2, 3.4)),
            (offer + vec3(-0.24, 0.0, -0.80), offer + vec3(0.24, 0.9, 0.80)),
            (BASKETS + vec3(-0.24, 0.0, -0.17), BASKETS + vec3(0.24, 0.65, 0.17)),
        ];
        for (prop, place, turn) in self.stands() {
            // All of them look along x.
            debug_assert!((turn.abs() - FRAC_PI_2).abs() < 0.01);
            let half = 0.5 * vec3(prop.size().z, 0.0, prop.size().x);
            all.push((place - half, place + half + prop.size() * Vec3::Y));
        }
        for row in self.rows() {
            all.push((vec3(row.x[0], 0.0, row.from - row.begins()), vec3(row.x[1], row.high(), row.to)));
        }
        if self.pays_out() {
            let half = 0.5 * Prop::CashMachine.size() * vec3(1.0, 2.0, 1.0);
            let place = self.cash_machine();
            all.push((place - half * vec3(1.0, 0.0, 1.0), place + half));
        }
        all
    }

    fn walls(&self, kit: &mut Kit<'_>, stands: &[Stands]) {
        let (inner, hall) = (self.inner(), self.hall());
        let around = [vec2(-inner, 0.05), vec2(-inner, hall), vec2(inner, hall), vec2(inner, 0.05)];
        for pair in around.windows(2) {
            let pair = [pair[0], pair[1]];
            kit.lit_wall(pair, [0.0, CEILING], [0.0, CEILING], stands, PLASTERED);
            kit.skirting(pair, 0.0, 0.09, enamel([176, 178, 177], 110));
        }
        // Behind the counter it has the colour of the shop, with a line below it.
        let [near, far] = [0.3, 3.45];
        kit.block_shaded(vec3(-inner, BAND + 0.04, near), vec3(0.02 - inner, CEILING - 0.02, far), enamel(self.brand.main, 60), [0.86, 0.80], false);
        kit.block_shaded(vec3(-inner, BAND, near), vec3(0.03 - inner, BAND + 0.04, far), enamel(self.brand.trim, 60), [0.86, 0.86], true);
        // The pillars at both ends of the front, from inside.
        for (from, to) in [(PILLAR - THICK - inner, -inner), (inner, inner - PILLAR + THICK)] {
            kit.upright(vec2(from, THICK + 0.005), vec2(to, THICK + 0.005), 0.0, CEILING, [0.5, 0.7], WHITE);
        }
    }

    /// Smooth and white, with long lamps below it.
    fn ceiling(&self, kit: &mut Kit<'_>, lines: usize, lamps: &[[f32; 4]]) {
        let (inner, hall) = (self.inner(), self.hall());
        kit.lit_ceiling([-inner, 0.0, inner, hall], CEILING, lamps, CEILED);
        kit.tubes(lamps, CEILING);
        let mut kit = kit.little();
        if kit.near() {
            // Between the lines hang what cools the air, and a camera.
            let x = LINES_APART * if lines.is_multiple_of(2) { 1.0 } else { 1.5 };
            for (x, z) in [(-x, 3.3), (x, 3.3), (-x, 6.3), (x, 6.3)] {
                if z + 1.0 < hall - FRIDGES {
                    cooler(&mut kit.at(vec3(x, CEILING, z), 0.0));
                }
            }
            for (x, z) in [(1.2 - inner, 0.6), (0.3 * self.half, hall - FRIDGES - 0.5)] {
                let dome = [(0.075, 0.0), (0.075, -0.02), (0.055, -0.06), (0.0, -0.08)];
                kit.lathe(vec3(x, CEILING, z), &dome, 10, enamel([22, 22, 25], 200));
            }
        }
    }

    /// The counter on the left, with what is sold behind it.
    fn till(&self, kit: &mut Kit<'_>) {
        let (inner, brand) = (self.inner(), self.brand);
        let [(prop, counter, turn), ..] = self.stands();
        kit.prop_shaded(prop, counter, turn, -0.9);
        // A cupboard, and cigarettes on narrow boards above it.
        kit.block_shaded(vec3(-inner, 0.0, 0.55), vec3(0.42 - inner, 0.92, 3.35), WHITE, [0.5, 0.8], false);
        smokes(&mut kit.at(vec3(-inner, 1.02, 0.6), -FRAC_PI_2), 2.7, &self.dice.fork(24));
        // Over it the name of the shop, and what is hot.
        let x = 0.03 - inner;
        let wide = brand.menu.map_or(2.6, |_| 1.35);
        let high = (wide / Kit::name_wide(&brand.board, 1.0)).min(0.62);
        let long = Kit::name_wide(&brand.board, high);
        let middle = 0.5 * (BAND + 0.04 + CEILING);
        kit.printed_name(&brand.board, [vec2(x, 0.45), vec2(x, 0.45 + long)], middle - 0.5 * high, middle + 0.5 * high);
        if let Some(menu) = brand.menu {
            kit.block_shaded(vec3(-inner, BAND + 0.03, 1.95), vec3(0.1 - inner, CEILING - 0.026, 3.27), FRAME, [0.7, 0.8], true);
            kit.picture(vec2(0.105 - inner, 1.97), vec2(0.105 - inner, 3.25), BAND + 0.05, CEILING - 0.04, part(menu), brand.lit());
        }
    }

    /// Ice cream, cartons and papers on the right, and coffee on the left.
    fn beside_the_door(&self, kit: &mut Kit<'_>) {
        let inner = self.inner();
        let mut dice = self.dice.fork(20);
        let [_, (_, ice, turn), (coffee, place, way)] = self.stands();
        chest(kit, ice, turn, &mut self.dice.fork(21));
        kit.prop_shaded(coffee, place, way, -0.85);
        baskets(&mut kit.at(BASKETS, 0.08), self.brand.trim);
        // What is on offer looks to the way from the door.
        let middle = self.offer();
        water(&mut kit.at(middle, FRAC_PI_2), &mut dice);
        if let Some(aisles) = &self.brand.aisles {
            hanging(kit, vec3(ice.x, 2.35, ice.z), [1.5, FRAC_PI_2], CEILING, aisles.ice, self.brand.lit());
            hanging(kit, vec3(middle.x, 2.35, middle.z), [1.7, FRAC_PI_2], CEILING, aisles.offers, self.brand.lit());
            let x = 0.02 - inner;
            kit.picture(vec2(x, 3.5), vec2(x, 5.2), 2.5, 2.686, part(aisles.coffee), self.brand.lit());
        }
        // Papers on the wall, and what can be paid here.
        let x = inner - 0.12;
        kit.block_shaded(vec3(x, 0.55, 0.5), vec3(inner, 1.45, 2.1), STEEL, [0.6, 0.8], true);
        kit.picture(vec2(x - 0.005, 2.08), vec2(x - 0.005, 0.52), 0.6, 1.4, part(PAPERS), goods(false));
        kit.picture(vec2(inner - 0.01, 1.85), vec2(inner - 0.01, 0.75), 1.58, 2.13, part(PAY), goods(false));
    }

    /// The rows of racks in the middle, two on each side of the way from the door, and those
    /// along both walls.
    fn rows(&self) -> Vec<Row> {
        let (inner, back) = (self.inner(), self.hall() - FRIDGES - 1.45);
        let wide = 2.0 * ISLAND;
        let room = inner - SHELF - AISLE;
        let count = (room / (wide + 1.25)).floor().max(1.0);
        let gap = room / count - wide;
        let mut rows = Vec::new();
        for side in [-1.0f32, 1.0] {
            let from = if side < 0.0 { 4.3 } else { 2.95 };
            for index in 0..count as usize {
                let x = side * (AISLE + 0.5 * wide + index as f32 * (wide + gap));
                // Two of three begin with baskets.
                let baskets = (rows.len() + self.dice.fork(33).below(3)) % 3 != 2;
                let from = from + if baskets { ENDS } else { 0.0 };
                rows.push(Row { x: [x - ISLAND, x + ISLAND], from, to: back, kind: RowKind::Both, baskets });
            }
            // Those on the walls end where the doors of the fridges still open.
            let from = if side < 0.0 { 5.1 } else { 2.2 };
            let (x, kind) = if side < 0.0 { ([-inner, SHELF - inner], RowKind::Right) } else { ([inner - SHELF, inner], RowKind::Left) };
            rows.push(Row { x, from, to: back + 0.58, kind, baskets: false });
        }
        for row in &mut rows {
            // What is left over goes to the way in front of the fridges.
            row.to = row.from + Rack::fitting(row.to - row.from);
        }
        rows.retain(|it| it.to - it.from > 1.1);
        rows
    }

    fn shelves(&self, kit: &mut Kit<'_>) {
        let (rows, start) = (self.rows(), self.dice.fork(30).below(6));
        for (index, row) in rows.iter().enumerate() {
            // Each begins with something else than the one before it.
            let first = (start + index) % SHELVES.len();
            let dice = self.dice.fork(31 + index as u32);
            match row.kind {
                RowKind::Both => {
                    self.side_of_row(kit, row, -1.0, first, &dice.fork(1));
                    self.side_of_row(kit, row, 1.0, first + 1, &dice.fork(2));
                    self.ends_of_row(kit, row, [index, first], &dice);
                    kit.at(vec3(row.x[0], row.high(), row.from), -FRAC_PI_2).heaps([row.to - row.from, row.x[1] - row.x[0]], &dice.fork(4));
                }
                RowKind::Left => self.side_of_row(kit, row, -1.0, first, &dice),
                RowKind::Right => self.side_of_row(kit, row, 1.0, first, &dice),
            }
        }
    }

    /// The side of a row that looks to the left (-1) or to the right (1), with goods of all
    /// kinds, beginning with one of them at the door.
    fn side_of_row(&self, kit: &mut Kit<'_>, row: &Row, face: f32, first: usize, dice: &Dice) {
        let long = row.to - row.from;
        let parts = (long / 2.3).round().max(1.0) as usize;
        let mut kinds: Vec<usize> = (0..parts).map(|it| (first + it) % SHELVES.len()).collect();
        // Seen from the front, that begins on the other side on the right wall.
        if face < 0.0 {
            kinds.reverse();
        }
        let goods: Vec<Goods> = kinds.iter().map(|it| SHELVES[*it]).collect();
        let island = row.kind == RowKind::Both;
        let back = if island { 0.5 * (row.x[0] + row.x[1]) } else if face > 0.0 { row.x[0] } else { row.x[1] };
        let mut kit = kit.at(vec3(back, 0.0, if face > 0.0 { row.from } else { row.to }), -face * FRAC_PI_2);
        let (deep, boards): (f32, &[f32]) = if island { (ISLAND, &ISLAND_BOARDS) } else { (SHELF, &SHELF_BOARDS) };
        let behind = match (island, face > 0.0) {
            (false, _) => Back::Panel,
            (true, true) => Back::Grid,
            (true, false) => Back::Open,
        };
        kit.rack(&Rack { long, deep, boards, high: row.high(), stuff: Stuff::STEEL, back: behind, goods: &goods }, dice);
        if let (Some(aisles), false) = (&self.brand.aisles, island) {
            // A board over each kind says what it is.
            let part_long = long / parts as f32;
            for (index, kind) in kinds.iter().enumerate() {
                let cell = aisles.shelves[*kind];
                let half = 0.5 * (part_long - 0.12).min(1.7);
                let high = 2.0 * half * (cell[3] - cell[1]) / (cell[2] - cell[0]);
                let middle = part_long * (index as f32 + 0.5);
                kit.block_shaded(vec3(middle - half - 0.02, row.high() + 0.04, -0.05), vec3(middle + half + 0.02, row.high() + 0.08 + high, -0.015), WHITE, [0.8, 0.9], true);
                kit.picture(vec2(middle - half, -0.052), vec2(middle + half, -0.052), row.high() + 0.06, row.high() + 0.06 + high, part(cell), self.brand.hung());
            }
        }
    }

    /// Both ends of a row. At that one which looks to the door there are baskets full of chips, or a poster, and over it
    /// hangs a board that says what is there.
    fn ends_of_row(&self, kit: &mut Kit<'_>, row: &Row, [index, first]: [usize; 2], dice: &Dice) {
        let (x, z) = (0.5 * (row.x[0] + row.x[1]), row.from - 0.032);
        kit.block_shaded(vec3(row.x[0], 0.0, row.to + 0.002), vec3(row.x[1], ISLAND_HIGH - 0.02, row.to + 0.03), WHITE, [0.5, 0.95], true);
        if row.baskets {
            let goods = if dice.fork(5).chance(0.75) { Goods::Chips } else { Goods::Washing };
            kit.at(vec3(row.x[0], 0.0, row.from), 0.0).baskets([row.x[1] - row.x[0], ENDS, ISLAND_HIGH - 0.02], goods, &dice.fork(6));
        } else {
            kit.block_shaded(vec3(row.x[0], 0.0, row.from - 0.03), vec3(row.x[1], ISLAND_HIGH + 0.02, row.from - 0.002), enamel(self.brand.main, 70), [0.5, 0.95], true);
            let cell = self.brand.posters[(index + 1) % self.brand.posters.len()];
            kit.picture(vec2(x - 0.3, z), vec2(x + 0.3, z), 0.45, 1.35, part(cell), self.brand.hung());
        }
        if let Some(aisles) = &self.brand.aisles {
            hanging(kit, vec3(x, 2.32, row.from + 0.4), [1.7, 0.0], CEILING, aisles.shelves[first], self.brand.lit());
        }
    }

    /// How long the wall of fridges at the back is, whose doors come in pairs, and where it begins.
    fn cold(&self) -> f32 {
        ((2.0 * self.inner() - 1.0) / 1.44).floor() * 1.44
    }

    fn first_fridge(&self) -> f32 {
        self.inner() - 0.05 - self.cold()
    }

    /// In some shops a cash machine stands in the corner beside the fridges, in others there is a door for those who
    /// fill them.
    fn pays_out(&self) -> bool {
        self.dice.fork(52).chance(0.6)
    }

    fn cash_machine(&self) -> Vec3 {
        vec3(0.5 * (self.first_fridge() - self.inner()), 0.0, self.hall() - 0.03 - 0.5 * Prop::CashMachine.size().z)
    }

    fn fridges(&self, kit: &mut Kit<'_>) {
        let (inner, hall, brand) = (self.inner(), self.hall(), self.brand);
        let (front, long, from) = (hall - FRIDGES, self.cold(), self.first_fridge());
        kit.at(vec3(from, 0.0, hall - 0.02), 0.0).fridges(long, FRIDGES - 0.02, FRIDGE_TOP, &self.dice.fork(50));
        // The wall over them, with boards of wood on it.
        let paid = self.pays_out();
        let left = if paid { from - 0.02 } else { -inner };
        kit.lit_wall([vec2(left, front + 0.03), vec2(inner, front + 0.03)], [FRIDGE_TOP, CEILING], [0.0, CEILING], &[], PLASTERED);
        slats(&mut kit.at(vec3(from, 0.0, front + 0.03), 0.0), long, &self.dice.fork(53));
        let signs = (long / 2.88).round().max(1.0);
        for index in 0..signs as usize {
            let x = from + long * (index as f32 + 0.5) / signs;
            bottle(&mut kit.at(vec3(x, 0.5 * (FRIDGE_TOP + SLATS_TOP), front - 0.03), 0.0), enamel(brand.main, 120));
        }
        if paid {
            // One sees the side of the first fridge and of what is above it.
            kit.upright(vec2(from - 0.02, front + 0.03), vec2(from - 0.02, hall), FRIDGE_TOP, CEILING, [0.8, 0.8], WHITE);
            let place = self.cash_machine();
            kit.prop_shaded(Prop::CashMachine, place, PI, -0.85);
            kit.picture(vec2(place.x - 0.36, hall - 0.01), vec2(place.x + 0.36, hall - 0.01), 1.98, 2.34, part(PAY), goods(false));
            if kit.near() {
                camera(&mut kit.at(vec3(from - 0.34, 2.62, hall), 0.0));
            }
            return;
        }
        kit.upright(vec2(-inner, front), vec2(from - 0.02, front), 0.0, FRIDGE_TOP, [0.6, 0.8], WHITE);
        kit.upright(vec2(from - 0.02, front), vec2(from - 0.02, hall), 0.0, FRIDGE_TOP, [0.5, 0.7], WHITE);
        let x = 0.5 * (from - inner);
        let mut kit = kit.little();
        kit.block(vec3(x - 0.42, 0.0, front - 0.03), vec3(x + 0.42, 2.02, front), enamel([150, 156, 160], 70));
        kit.block(vec3(x + 0.28, 0.98, front - 0.08), vec3(x + 0.36, 1.02, front - 0.03), STEEL);
    }
}

/// Boards of wood in different tones above the fridges, one over the other with dark gaps between them, so long. Its frame
/// begins at their left end, on the floor, and -z looks into the room.
fn slats(kit: &mut Kit<'_>, long: f32, dice: &Dice) {
    const TONES: [[u8; 3]; 6] = [[178, 138, 104], [160, 120, 88], [194, 154, 120], [142, 104, 76], [186, 144, 108], [206, 168, 134]];
    const HIGH: f32 = 0.049;
    let (low, high) = (FRIDGE_TOP + 0.01, SLATS_TOP);
    let deep = 0.05;
    let behind = Paint::new(look::PAINT, [46, 32, 24]).aged(0.0).with([20, 0, 0]);
    if !kit.near() {
        return kit.block_shaded(vec3(0.0, low, -deep), vec3(long, high, 0.0), Paint::new(look::WOOD, TONES[0]), [0.8, 0.9], true);
    }
    kit.block_shaded(vec3(0.0, low, 0.012 - deep), vec3(long, high, 0.0), behind, [0.6, 0.7], true);
    let mut kit = kit.little();
    let parts = (long / 2.88).round().max(1.0) as usize;
    let count = ((high - low) / (HIGH + 0.0075)) as usize;
    let step = (high - low) / count as f32;
    for part in 0..parts {
        let [from, to] = [part, part + 1].map(|it| long * it as f32 / parts as f32);
        let mut dice = dice.fork(part as u32);
        for row in 0..count {
            let y = low + step * row as f32;
            let wood = Paint::new(look::WOOD, dice.pick(&TONES)).aged(0.12);
            let (from, to) = (from + 0.004, to - 0.004);
            kit.upright(vec2(from, -deep), vec2(to, -deep), y, y + HIGH, [0.84, 0.90], wood);
            kit.ceiling([from, -deep, to, 0.012 - deep], y, 0.5, wood);
        }
    }
}

/// A round sign with the outline of a bottle, held by two screws. Its frame begins in its middle.
fn bottle(kit: &mut Kit<'_>, paint: Paint) {
    if !kit.sees(0.5) {
        return;
    }
    const RADIUS: f32 = 0.262;
    disc(kit, Vec2::ZERO, Vec2::splat(RADIUS), [-0.018, 0.016], [paint, STEEL]);
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    let white = enamel([244, 244, 240], 90);
    // Its right half from its cap down to its foot, for a bottle that is 2 high.
    let half = [(0.10, 0.99), (0.115, 0.86), (0.10, 0.74), (0.20, 0.55), (0.285, 0.34), (0.285, 0.10), (0.235, -0.06), (0.285, -0.24), (0.295, -0.86), (0.23, -0.96)];
    let right = half.iter().map(|&(x, y)| vec2(x, y));
    let left = half.iter().rev().map(|&(x, y)| vec2(-x, y));
    let mut line: Vec<Vec2> = right.chain(left).map(|it| it * 0.185).collect();
    line.push(line[0]);
    ribbon(&mut kit, &line, &[0.0125], [-0.023, 0.005], [white, white]);
    for y in [0.72, 0.86] {
        ribbon(&mut kit, &[vec2(-0.11, y) * 0.185, vec2(0.11, y) * 0.185], &[0.010], [-0.023, 0.005], [white, white]);
    }
    let label = [vec2(-0.16, 0.26), vec2(0.16, 0.26), vec2(0.16, -0.20), vec2(-0.16, -0.20), vec2(-0.16, 0.26)].map(|it| it * 0.185);
    ribbon(&mut kit, &label, &[0.0085], [-0.023, 0.005], [white, white]);
    for x in [-0.80, 0.80] {
        disc(&mut kit, vec2(x * RADIUS, 0.0), Vec2::splat(0.011), [-0.025, 0.007], [STEEL, STEEL]);
    }
}

/// Cigarettes behind the counter, on narrow boards so long. In the frame of a rack.
pub(crate) fn smokes(kit: &mut Kit<'_>, long: f32, dice: &Dice) {
    const DEEP: f32 = 0.22;
    const HIGH: f32 = 1.18;
    const APART: f32 = 0.155;
    let mut kit = kit.indoors();
    if !kit.near() {
        return kit.block_shaded(vec3(0.0, 0.0, -DEEP), vec3(long, HIGH, 0.0), enamel([150, 140, 134], 30), [0.6, 0.8], true);
    }
    let boards: Vec<f32> = (0..7).map(|it| 0.03 + APART * it as f32).collect();
    kit.boards([long, DEEP, HIGH], &boards, 0.014, [WHITE, WHITE.shaded(0.9)]);
    kit.block_shaded(vec3(0.0, HIGH - 0.02, -DEEP), vec3(long, HIGH, 0.0), WHITE, [0.8, 0.9], true);
    for x in [0.0, 0.5 * long - 0.01, long - 0.02] {
        kit.block_shaded(vec3(x, 0.0, -DEEP), vec3(x + 0.02, HIGH, 0.0), WHITE, [0.7, 0.85], false);
    }
    for (row, &y) in boards.iter().enumerate() {
        let light = 0.76 + 0.2 * y / HIGH;
        for (side, from) in [0.02, 0.5 * long + 0.01].into_iter().enumerate() {
            let mut dice = dice.fork((10 * row + side) as u32);
            kit.fill([from, from + 0.5 * long - 0.03], vec3(0.0, y, 0.02 - DEEP), [DEEP - 0.04, APART - 0.016], Goods::Smokes, light, &mut dice);
        }
    }
}

/// Red crates full of bottles of water on top of empty ones, with a price that somebody wrote by hand, and cartons beside
/// them. They look to -z.
fn water(kit: &mut Kit<'_>, dice: &mut Dice) {
    let red = Some(Dye::Colour([176, 38, 28]));
    let empty = Prop::PlasticCrate.size();
    for index in 0..4 {
        let x = -0.50 + 0.52 * (index % 2) as f32;
        kit.prop_there(Prop::PlasticCrate, vec3(x, empty.y * (index / 2) as f32, 0.0), PI + dice.range(-0.02, 0.02), -0.8, red);
    }
    for x in [-0.475, -0.005] {
        kit.prop_shaded(Prop::WaterCrate, vec3(x, 2.0 * empty.y, -0.02), PI + dice.range(-0.03, 0.03), -0.92);
    }
    for index in 0..3 {
        let turn = if index < 2 { dice.range(-0.04, 0.04) } else { dice.range(-0.2, 0.2) };
        kit.prop_shaded(Prop::Carton, vec3(0.55, Prop::Carton.size().y * index as f32, -0.03), PI + turn, -0.84);
    }
    if !kit.near() {
        return;
    }
    // A sheet of paper with the price, tied to the upper crate.
    let mut kit = kit.little();
    let (low, high, z) = (2.0 * empty.y - 0.14, 2.0 * empty.y + 0.12, -0.5 * empty.z - 0.016);
    kit.upright(vec2(-0.45, z), vec2(-0.02, z), low, high, [0.88, 0.92], PAPER);
    kit.upright(vec2(-0.45, z - 0.001), vec2(-0.02, z - 0.001), low, low + 0.035, [0.9; 2], enamel([206, 62, 32], 40));
    let ink = Paint::new(look::PAINT, [22, 24, 34]).aged(0.0).with([10, 0, 0]);
    for (words, size, up) in [("AIR 1,5 L", [0.055, 0.36], 0.205), ("4K", [0.115, 0.36], 0.105)] {
        kit.centred(Hand::Marker, words, size, &|it| vec3(it.x - 0.235, low + up + it.y, z - 0.002), Vec3::NEG_Z, ink);
    }
}

/// A white camera that looks into the room from a wall.
fn camera(kit: &mut Kit<'_>) {
    let (white, glass) = (enamel([226, 227, 224], 80), enamel([18, 19, 22], 230));
    kit.block(vec3(-0.035, -0.045, -0.02), vec3(0.035, 0.045, 0.0), white);
    kit.tube(&[vec3(0.0, 0.0, -0.02), vec3(0.0, 0.02, -0.07)], &[0.011], 6, white);
    kit.tube(&[vec3(0.0, 0.035, -0.03), vec3(0.03, 0.0, -0.16)], &[0.034, 0.036], 10, white);
    kit.tube(&[vec3(0.030, 0.0, -0.16), vec3(0.031, -0.001, -0.164)], &[0.029], 10, glass);
}

/// Which sides of a row one takes things from.
#[derive(Clone, Copy, Debug, PartialEq)]
enum RowKind {
    Both,
    Left,
    Right,
}

/// Racks that run into the shop: from where to where along both walls and from the door.
#[derive(Clone, Copy, Debug)]
struct Row {
    x: [f32; 2],
    from: f32,
    to: f32,
    kind: RowKind,
    /// At its end there are baskets that look to the door.
    baskets: bool,
}

impl Row {
    fn high(&self) -> f32 {
        if self.kind == RowKind::Both { ISLAND_HIGH } else { SHELF_HIGH }
    }

    /// So much before its racks it begins.
    fn begins(&self) -> f32 {
        if self.baskets { ENDS } else { 0.0 }
    }
}

/// A board on two wires below a ceiling, printed on both sides: a cell of a page, so wide, and turned by so much. With 0
/// one side looks to the door.
pub(super) fn hanging(kit: &mut Kit<'_>, foot: Vec3, [wide, turn]: [f32; 2], ceiling: f32, cell: [f32; 4], paint: Paint) {
    if !kit.sees(0.2 * wide) {
        return;
    }
    let high = wide * (cell[3] - cell[1]) / (cell[2] - cell[0]);
    let mut kit = kit.at(foot, turn);
    let half = 0.5 * wide;
    for side in [-1.0, 1.0] {
        let (from, to) = (vec2(-side * half, -0.012 * side), vec2(side * half, -0.012 * side));
        kit.picture(from, to, 0.0, high, part(cell), paint);
    }
    let mut kit = kit.little();
    for x in [-0.8 * half, 0.8 * half] {
        kit.tube(&[vec3(x, high, 0.0), vec3(x, ceiling - foot.y, 0.0)], &[0.004], 3, FRAME);
    }
}

/// A flat box in the ceiling that blows cold air to all four sides.
pub(super) fn cooler(kit: &mut Kit<'_>) {
    kit.block_shaded(vec3(-0.475, -0.035, -0.475), vec3(0.475, 0.0, 0.475), WHITE, [0.8, 0.8], true);
    let (slot, grille) = (enamel([64, 68, 72], 20), enamel([176, 180, 182], 40));
    kit.ceiling([-0.27, -0.27, 0.27, 0.27], -0.037, 0.7, grille);
    for index in 0..6 {
        let x = -0.225 + 0.09 * index as f32;
        kit.ceiling([x - 0.012, -0.25, x + 0.012, 0.25], -0.039, 0.6, slot);
    }
    for turn in 0..4 {
        kit.at(Vec3::ZERO, turn as f32 * FRAC_PI_2).ceiling([-0.33, 0.36, 0.33, 0.42], -0.037, 0.6, slot);
    }
}

/// Baskets in each other, for those who buy more than they can carry.
fn baskets(kit: &mut Kit<'_>, colour: [u8; 3]) {
    if !kit.sees(0.4) {
        return;
    }
    let mut kit = kit.little();
    let (foot, rim, high) = (vec2(0.17, 0.11), vec2(0.215, 0.15), 0.23);
    let (plastic, dark) = (enamel(colour, 60), enamel(colour, 40).shaded(0.6));
    let corners = |half: Vec2, y: f32| [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| vec3(x * half.x, y, z * half.y));
    kit.block(vec3(-0.2, 0.0, -0.13), vec3(0.2, 0.03, 0.13), FRAME);
    let count = 7;
    for index in 0..count {
        let y = 0.03 + 0.062 * index as f32;
        let (low, top) = (corners(foot, y), corners(rim, y + high));
        for side in 0..4 {
            let next = (side + 1) % 4;
            let wall = [low[side], low[next], top[next], top[side]];
            let out = (low[side] + low[next]) * vec3(1.0, 0.0, 1.0);
            kit.face_shaded(wall, out, [0.4, 0.4, 0.8, 0.8], plastic);
            if index + 1 == count {
                kit.face_shaded(wall.map(|it| it * vec3(0.98, 1.0, 0.98)), -out, [0.3, 0.3, 0.8, 0.8], dark);
            }
        }
        let (x, z, y) = (rim.x, rim.y, y + high);
        for [x0, z0, x1, z1] in [[-x, -z, x, 0.014 - z], [-x, z - 0.014, x, z], [-x, -z, 0.014 - x, z], [x - 0.014, -z, x, z]] {
            kit.block_shaded(vec3(x0 * 1.03, y - 0.022, z0 * 1.03), vec3(x1 * 1.03, y, z1 * 1.03), plastic, [0.6, 0.9], true);
        }
        if index + 1 == count {
            kit.level([-foot.x, -foot.y, foot.x, foot.y], y - high + 0.004, 0.4, dark);
        }
    }
}
