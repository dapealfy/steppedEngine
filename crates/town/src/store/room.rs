//! A shop: a house with a front of glass under a wide board, and the room behind it. Its
//! frame begins on its floor, in the middle of the glass, and z leads into it.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use super::chest::chest;
use super::{Brand, FRAME, GLASS, STEEL, STEP, WHITE, enamel, goods, part};
use crate::dice::Dice;
use crate::mesh::{Detail, Kit, Paint, look, out_of};
use crate::props::Prop;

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
/// The band in the colour of the shop that runs around the room below its ceiling.
const BAND: f32 = 2.25;
/// Half of the way that leads from the door to the fridges.
const AISLE: f32 = 0.95;
/// Baskets stand behind the glass on the left of the door.
const BASKETS: Vec3 = vec3(-2.6, 0.0, 0.45);
/// How deep fridges are, and shelves on a wall.
const FRIDGES: f32 = 0.74;
const SHELF: f32 = 0.5;
const SHELVES: [Prop; 3] = [Prop::SnackShelf, Prop::NoodleShelf, Prop::SoapShelf];
/// How high up and how far behind their middle two of them have an empty board over the goods.
const HEADS: [Option<[f32; 2]>; 3] = [Some([1.36, -0.119]), Some([1.40, -0.093]), None];

/// Pixels of the page of goods.
const PACKS: [f32; 4] = [0.0, 0.0, 1024.0, 512.0];
const PAPERS: [f32; 4] = [0.0, 768.0, 512.0, 1024.0];
const PAY: [f32; 4] = [768.0, 768.0, 1024.0, 896.0];

const TILES: Paint = Paint::new(look::FLOOR, [226, 224, 217]).aged(0.1);
const PLASTER: Paint = Paint::new(look::PLASTER, [224, 221, 212]).aged(0.35);
const GRANITE: Paint = Paint::new(look::PAINT, [58, 60, 64]).aged(0.2).with([140, 0, 0]);
const PAPER: Paint = Paint::new(look::PAINT, [236, 236, 230]).aged(0.05).with([10, 0, 0]);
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
        let kerb = Paint::new(look::CONCRETE, [166, 163, 154]).aged(0.5);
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

    /// Two leaves that stand open behind the glass next to them.
    fn door(&self, kit: &mut Kit<'_>) {
        {
            let mut kit = kit.little();
            for side in [-1.0, 1.0] {
                let x = side * DOOR;
                kit.block_shaded(vec3(x - 0.04, 0.0, -0.06), vec3(x + 0.04, CEILING, 0.1), FRAME, [0.7, 0.55], false);
            }
            kit.block_shaded(vec3(-DOOR, LINTEL, -0.09), vec3(DOOR, LINTEL + 0.16, 0.12), FRAME, [0.6, 0.6], true);
            kit.block_shaded(vec3(-DOOR, CEILING - 0.05, -0.04), vec3(DOOR, CEILING, 0.04), FRAME, [0.6, 0.6], true);
            for side in [-1.0f32, 1.0] {
                let (a, b) = (side * (DOOR + 0.03), side * (2.0 * DOOR - 0.06));
                let (from, to) = (a.min(b), a.max(b));
                for x in [from, to - 0.05] {
                    kit.block(vec3(x, 0.02, 0.11), vec3(x + 0.05, LINTEL, 0.15), FRAME);
                }
                for y in [0.02, LINTEL - 0.06] {
                    kit.block(vec3(from, y, 0.112), vec3(to, y + 0.06, 0.148), FRAME);
                }
            }
        }
        kit.pane(vec2(-DOOR, 0.0), vec2(DOOR, 0.0), LINTEL + 0.16, CEILING, 0.6, GLASS);
        for side in [-1.0f32, 1.0] {
            let (a, b) = (side * (DOOR + 0.03), side * (2.0 * DOOR - 0.06));
            kit.pane(vec2(a.min(b), 0.13), vec2(a.max(b), 0.13), 0.02, LINTEL, 0.5, GLASS);
        }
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
        // The shader has to know where its lamps are, since it mirrors them.
        let room = [self.lamps_across() as u8, (10.0 * inner) as u8, (10.0 * hall) as u8];
        kit.indoors().level([-inner, 0.0, inner, hall], 0.0, 0.95, TILES.with(room));
        self.solids(kit);
        if kit.detail == Detail::Far {
            return;
        }
        let kit = &mut kit.indoors();
        self.walls(kit);
        self.ceiling(kit);
        self.till(kit);
        self.beside_the_door(kit);
        self.shelves(kit);
        self.fridges(kit);
    }

    /// Where nobody walks. Cameras look past shelves and over the counter.
    fn solids(&self, kit: &mut Kit<'_>) {
        let (inner, hall, offer) = (self.inner(), self.hall(), self.offer());
        kit.solid(vec3(-inner, 0.0, hall - FRIDGES), vec3(inner, 2.1, hall), true);
        kit.solid(vec3(-inner, 0.0, 0.5), vec3(0.45 - inner, 2.2, 3.4), true);
        kit.solid(offer + vec3(-0.66, 0.0, -0.18), offer + vec3(0.66, 0.9, 0.54), true);
        kit.solid(BASKETS + vec3(-0.24, 0.0, -0.17), BASKETS + vec3(0.24, 0.65, 0.17), true);
        for (prop, place, turn) in self.stands() {
            let half = prop.size() * vec3(0.5, 0.0, 0.5);
            kit.at(place, turn).solid(-half, half + prop.size() * Vec3::Y, true);
        }
        for row in self.rows() {
            let half = 0.5 * row.wide;
            kit.solid(vec3(row.x - half, 0.0, row.from), vec3(row.x + half, 1.6, row.to), true);
        }
    }

    fn walls(&self, kit: &mut Kit<'_>) {
        let (inner, hall) = (self.inner(), self.hall());
        let around = [vec2(-inner, 0.05), vec2(-inner, hall), vec2(inner, hall), vec2(inner, 0.05)];
        for pair in around.windows(2) {
            kit.upright(pair[0], pair[1], 0.0, BAND, [0.55, 0.8], WHITE);
            kit.upright(pair[0], pair[1], BAND + 0.04, CEILING, [0.85, 0.85], enamel(self.brand.main, 60));
            kit.upright(pair[0], pair[1], BAND, BAND + 0.04, [0.85, 0.85], enamel(self.brand.trim, 60));
            if kit.near() {
                let out = out_of(pair[0], pair[1]) * 0.012;
                kit.little().upright(pair[0] + out, pair[1] + out, 0.0, 0.1, [0.5, 0.6], enamel([74, 76, 80], 60));
            }
        }
        // The pillars at both ends of the front, from inside.
        for (from, to) in [(PILLAR - THICK - inner, -inner), (inner, inner - PILLAR + THICK)] {
            kit.upright(vec2(from, THICK + 0.005), vec2(to, THICK + 0.005), 0.0, CEILING, [0.5, 0.7], WHITE);
        }
    }

    fn lamps_across(&self) -> usize {
        ((2.0 * self.inner() - 0.6) / 2.4) as usize + 1
    }

    /// White boards in a grid, with long lamps among them. Matches `ceiling_mirrored` in
    /// rooms.wgsl.
    fn ceiling(&self, kit: &mut Kit<'_>) {
        let (inner, hall) = (self.inner(), self.hall());
        kit.ceiling([-inner, 0.0, inner, hall], CEILING, 0.8, WHITE);
        let mut kit = kit.little();
        if kit.near() {
            let line = enamel([186, 188, 190], 40);
            for index in 1..(2.0 * inner / 0.6) as usize {
                let x = -inner + 0.6 * index as f32;
                kit.ceiling([x - 0.012, 0.0, x + 0.012, hall], CEILING - 0.004, 0.8, line);
            }
            for index in 1..(hall / 0.6) as usize {
                let z = 0.6 * index as f32;
                kit.ceiling([-inner, z - 0.012, inner, z + 0.012], CEILING - 0.005, 0.8, line);
            }
        }
        let (across, along) = (self.lamps_across(), ((hall - 0.6) / 1.8) as usize + 1);
        for column in 0..across {
            for row in 0..along {
                let x = (column as f32 - 0.5 * (across as f32 - 1.0)) * 2.4;
                let z = 1.2 + 1.8 * row as f32;
                if z + 0.6 < hall - 0.2 {
                    kit.ceiling([x - 0.3, z - 0.6, x + 0.3, z + 0.6], CEILING - 0.008, 1.0, TUBE);
                }
            }
        }
        if kit.near() {
            // Between the lamps hang what cools the air, and two cameras.
            let x = if across % 2 == 0 { 2.4 } else { 3.6 };
            for (x, z) in [(-x, 3.9), (x, 3.9), (-x, 7.5), (x, 7.5)] {
                if z + 1.0 < hall {
                    cooler(&mut kit.at(vec3(x, CEILING, z), 0.0));
                }
            }
            for (x, z) in [(1.2 - inner, 0.6), (0.0, hall - FRIDGES - 0.6)] {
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
        // A cupboard with cigarettes behind glass above it.
        kit.block_shaded(vec3(-inner, 0.0, 0.55), vec3(0.42 - inner, 0.92, 3.35), WHITE, [0.5, 0.8], false);
        kit.block_shaded(vec3(-inner, 1.02, 0.6), vec3(0.28 - inner, 2.2, 3.3), WHITE, [0.7, 0.8], true);
        kit.picture(vec2(0.285 - inner, 0.63), vec2(0.285 - inner, 3.27), 1.05, 2.17, part(PACKS), goods(true));
        // Over it the name of the shop, and what is hot.
        let x = 0.03 - inner;
        let wide = brand.menu.map_or(2.6, |_| 1.35);
        let high = (wide / Kit::name_wide(&brand.board, 1.0)).min(0.62);
        let long = Kit::name_wide(&brand.board, high);
        let middle = 0.5 * (BAND + 0.04 + CEILING);
        kit.printed_name(&brand.board, [vec2(x, 0.45), vec2(x, 0.45 + long)], middle - 0.5 * high, middle + 0.5 * high);
        if let Some(menu) = brand.menu {
            kit.block_shaded(vec3(-inner, BAND + 0.03, 1.95), vec3(0.1 - inner, CEILING - 0.02, 3.27), FRAME, [0.7, 0.8], true);
            kit.picture(vec2(0.105 - inner, 1.97), vec2(0.105 - inner, 3.25), BAND + 0.05, CEILING - 0.04, part(menu), brand.lit());
        }
        self.hanging(kit, vec3(counter.x + 0.1, 2.3, counter.z), 1.5, turn, brand.till);
    }

    /// A board on two wires, printed on both sides. With `turn` 0 one side looks to the door.
    fn hanging(&self, kit: &mut Kit<'_>, foot: Vec3, wide: f32, turn: f32, cell: [f32; 4]) {
        if !kit.sees(0.2 * wide) {
            return;
        }
        let high = wide * (cell[3] - cell[1]) / (cell[2] - cell[0]);
        let mut kit = kit.at(foot, turn);
        let half = 0.5 * wide;
        for side in [-1.0, 1.0] {
            let (from, to) = (vec2(-side * half, -0.012 * side), vec2(side * half, -0.012 * side));
            kit.picture(from, to, 0.0, high, part(cell), self.brand.lit());
        }
        let mut kit = kit.little();
        for x in [-0.8 * half, 0.8 * half] {
            kit.tube(&[vec3(x, high, 0.0), vec3(x, CEILING - foot.y, 0.0)], &[0.004], 3, FRAME);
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
        // A little pyramid of cartons on offer.
        let (kind, middle) = (dice.below(4), self.offer());
        for (row, count) in [3, 2, 1].into_iter().enumerate() {
            for index in 0..count {
                let x = (index as f32 - 0.5 * (count as f32 - 1.0)) * 0.44;
                let which = if row == 2 { (kind + 1) % 4 } else { kind };
                carton(kit, middle + vec3(x, 0.29 * row as f32, 0.0), dice.range(-0.08, 0.08), which);
                if row == 0 {
                    carton(kit, middle + vec3(x, 0.0, 0.36), dice.range(-0.05, 0.05), kind);
                }
            }
        }
        if let Some(aisles) = &self.brand.aisles {
            self.hanging(kit, vec3(ice.x, 2.35, ice.z), 1.5, FRAC_PI_2, aisles.ice);
            self.hanging(kit, vec3(middle.x + 0.1, 2.35, middle.z), 1.7, 0.0, aisles.offers);
            let x = 0.02 - inner;
            kit.picture(vec2(x, 3.5), vec2(x, 5.2), 2.5, 2.686, part(aisles.coffee), self.brand.lit());
        }
        // Papers on the wall, and what can be paid here.
        let x = inner - 0.12;
        kit.block_shaded(vec3(x, 0.55, 0.5), vec3(inner, 1.45, 2.1), STEEL, [0.6, 0.8], true);
        kit.picture(vec2(x - 0.005, 2.08), vec2(x - 0.005, 0.52), 0.6, 1.4, part(PAPERS), goods(false));
        kit.picture(vec2(inner - 0.01, 1.85), vec2(inner - 0.01, 0.75), 1.58, 2.13, part(PAY), goods(false));
    }

    /// The rows of shelves in the middle, two on each side of the way from the door, and those
    /// along both walls.
    fn rows(&self) -> Vec<Row> {
        let (inner, back) = (self.inner(), self.hall() - FRIDGES - 1.45);
        let wide = 0.86;
        let room = inner - SHELF - AISLE;
        let count = (room / (wide + 1.25)).floor().max(1.0);
        let gap = room / count - wide;
        let mut rows = Vec::new();
        for side in [-1.0f32, 1.0] {
            let from = if side < 0.0 { 4.3 } else { 2.95 };
            for index in 0..count as usize {
                let x = side * (AISLE + 0.5 * wide + index as f32 * (wide + gap));
                rows.push(Row { x, wide, from, to: back, kind: RowKind::Both });
            }
            // Those on the walls end where the doors of the fridges still open.
            let from = if side < 0.0 { 5.1 } else { 2.1 };
            let kind = if side < 0.0 { RowKind::Right } else { RowKind::Left };
            rows.push(Row { x: side * (inner - 0.5 * SHELF), wide: SHELF, from, to: back + 0.58, kind });
        }
        rows.retain(|it| it.to - it.from > 1.65);
        rows
    }

    fn shelves(&self, kit: &mut Kit<'_>) {
        let (rows, start) = (self.rows(), self.dice.fork(30).below(6));
        for (index, row) in rows.iter().enumerate() {
            // Each begins with something else than the one before it.
            let before = rows[..index].iter().filter(|it| it.kinds() == row.kinds()).count();
            let first = (start + before) % row.kinds();
            match row.kind {
                RowKind::Both => {
                    self.side_of_row(kit, row, -1.0, first);
                    self.side_of_row(kit, row, 1.0, first + 1);
                    self.end_of_row(kit, row, index, first);
                }
                RowKind::Left => self.side_of_row(kit, row, -1.0, first),
                RowKind::Right => self.side_of_row(kit, row, 1.0, first),
            }
        }
    }

    /// Shelves of all kinds next to each other, as many as there is room for, which look to
    /// the left (-1) or to the right (1).
    fn side_of_row(&self, kit: &mut Kit<'_>, row: &Row, face: f32, first: usize) {
        let mut kinds = Vec::new();
        let mut long = 0.0;
        for index in first.. {
            let kind = index % row.kinds();
            let size = SHELVES[kind].size();
            if long + size.x > row.to - row.from {
                break;
            }
            kinds.push((kind, size, long + 0.5 * size.x));
            long += size.x;
        }
        let start = 0.5 * (row.from + row.to - long);
        for (kind, size, along) in kinds {
            let x = row.x + face * 0.5 * (row.wide - size.z);
            let mut kit = kit.at(vec3(x, 0.0, start + along), face * FRAC_PI_2);
            kit.prop_shaded(SHELVES[kind], Vec3::ZERO, 0.0, -0.9);
            if let (Some(aisles), Some([y, z])) = (&self.brand.aisles, HEADS[kind])
                && kit.sees(0.3)
            {
                let (cell, half) = (aisles.shelves[kind], 0.5 * size.x - 0.05);
                let high = 2.0 * half * (cell[3] - cell[1]) / (cell[2] - cell[0]);
                kit.picture(vec2(half, z), vec2(-half, z), y, y + high, part(cell), self.brand.hung());
            }
        }
    }

    /// The end of a row that looks to the door: a board that says what is there, over a poster.
    fn end_of_row(&self, kit: &mut Kit<'_>, row: &Row, index: usize, first: usize) {
        let (half, z) = (0.5 * row.wide, row.from - 0.01);
        kit.block_shaded(vec3(row.x - half, 0.0, row.from - 0.005), vec3(row.x + half, 1.62, row.from + 0.03), enamel(self.brand.main, 70), [0.6, 0.9], false);
        let cell = self.brand.posters[(index + 1) % self.brand.posters.len()];
        kit.picture(vec2(row.x - 0.3, z), vec2(row.x + 0.3, z), 0.45, 1.35, part(cell), self.brand.hung());
        if let Some(aisles) = &self.brand.aisles {
            self.hanging(kit, vec3(row.x, 2.32, row.from + 0.4), 1.7, 0.0, aisles.shelves[first]);
        }
    }

    /// A wall of fridges at the back, and the door for those who fill them.
    fn fridges(&self, kit: &mut Kit<'_>) {
        let (inner, hall, brand) = (self.inner(), self.hall(), self.brand);
        let size = Prop::Fridge.size();
        let count = ((2.0 * inner - 1.0) / size.x) as usize;
        let front = hall - FRIDGES;
        let from = inner - 0.05 - count as f32 * size.x;
        for index in 0..count {
            let x = from + (index as f32 + 0.5) * size.x;
            let place = vec3(x, 0.0, hall - 0.5 * size.z);
            kit.prop_shaded(Prop::Fridge, place, PI, -1.0);
            doors(&mut kit.at(place, PI));
        }
        // The wall over them, with a long lit board.
        let top = size.y;
        kit.upright(vec2(-inner, front + 0.03), vec2(inner, front + 0.03), top, BAND, [0.8, 0.85], WHITE);
        kit.upright(vec2(-inner, front + 0.03), vec2(inner, front + 0.03), BAND, CEILING, [0.85, 0.85], enamel(brand.main, 60));
        let [left, up, right, down] = brand.drinks;
        let high = 0.44;
        let wide = high * (right - left) / (down - up);
        let middle = 0.5 * (from + inner);
        let y = 0.5 * (BAND + CEILING - high);
        kit.picture(vec2(middle - 0.5 * wide, front + 0.02), vec2(middle + 0.5 * wide, front + 0.02), y, y + high, part(brand.drinks), brand.lit());
        // The corner beside them, with its door.
        kit.upright(vec2(-inner, front), vec2(from - 0.02, front), 0.0, top, [0.6, 0.8], WHITE);
        kit.upright(vec2(from - 0.02, front), vec2(from - 0.02, hall), 0.0, top, [0.5, 0.7], WHITE);
        let x = 0.5 * (from - inner);
        if from + inner > 0.95 {
            let mut kit = kit.little();
            kit.block(vec3(x - 0.42, 0.0, front - 0.03), vec3(x + 0.42, 2.02, front), enamel([150, 156, 160], 70));
            kit.block(vec3(x + 0.28, 0.98, front - 0.08), vec3(x + 0.36, 1.02, front - 0.03), STEEL);
        }
    }
}

/// Which sides of a row one takes things from.
#[derive(Clone, Copy, Debug, PartialEq)]
enum RowKind {
    Both,
    Left,
    Right,
}

/// Shelves that run into the shop.
#[derive(Clone, Copy, Debug)]
struct Row {
    x: f32,
    wide: f32,
    from: f32,
    to: f32,
    kind: RowKind,
}

impl Row {
    /// How many of the `SHELVES` stand in it. Those with soap are too deep to stand back to back.
    fn kinds(&self) -> usize {
        if self.kind == RowKind::Both { 2 } else { SHELVES.len() }
    }
}

/// A flat box in the ceiling that blows cold air to all four sides.
fn cooler(kit: &mut Kit<'_>) {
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

/// The panes in both doors of a fridge.
fn doors(kit: &mut Kit<'_>) {
    let z = 0.26;
    for (from, to) in [(-0.625, -0.055), (0.055, 0.625)] {
        kit.glass([vec3(from, 0.2, z), vec3(to, 0.2, z), vec3(to, 1.63, z), vec3(from, 1.63, z)], Vec3::Z, 0.9, GLASS);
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

/// A carton of one of the four kinds on the page of goods.
fn carton(kit: &mut Kit<'_>, foot: Vec3, turn: f32, which: usize) {
    if !kit.sees(0.4) {
        return;
    }
    let mut kit = kit.at(foot, turn);
    let (x, z, high) = (0.21, 0.16, 0.285);
    let left = 256.0 * which as f32;
    let front = part([left, 512.0, left + 256.0, 768.0]);
    let around = [vec2(-x, -z), vec2(x, -z), vec2(x, z), vec2(-x, z)];
    for side in 0..4 {
        kit.picture(around[side], around[(side + 1) % 4], 0.0, high, front, goods(false));
    }
    let top = Paint::new(look::PAINT, [196, 154, 106]).aged(0.2).with([10, 0, 0]);
    kit.level([-x, -z, x, z], high, 0.95, top);
}
