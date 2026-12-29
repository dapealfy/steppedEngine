//! Offices of the government: long halls of two or three floors behind pillars,
//! with a portico and a roof in tiers, on a lawn with a flag.

use glam::{Vec2, Vec3, vec2, vec3};

use crate::carving::Masonry;
use crate::dice::Dice;
use crate::layout::Lot;
use crate::mesh::{Kit, Paint, look};
use crate::parts::{Fill, Opening, Shade};
use crate::roof::{Crown, Roof, Under};
use crate::style::Style;

/// Whether an office gets such a building instead of one that fits between shops.
pub fn is_grand(lot: &Lot) -> bool {
    lot.width >= 32.0 && lot.depth >= 26.0
}

pub fn bureau(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    let mut plan = dice.fork(2);
    let style = Style::new(&dice.fork(1), &lot.manner, true);
    let (half, depth) = (0.5 * lot.width, lot.depth);
    // Brick and grey stone, white or sand-coloured walls, and red or brown tiles.
    let paras = Paint::new(look::PARAS, plan.pick(&[[146, 142, 132], [132, 128, 120]])).aged(0.5);
    let masonry = Masonry {
        body: Paint::new(look::BRICK, plan.pick(&[[168, 88, 62], [152, 78, 56]])).aged(0.45),
        trim: paras,
        foot: Paint::new(look::ROCK, [104, 100, 94]).aged(0.5),
    };
    let wall = plan.pick(&[
        Paint::new(look::PLASTER, [226, 220, 204]).aged(0.3),
        Paint::new(look::PLASTER, [214, 200, 172]).aged(0.3),
        Paint::new(look::STONE, [198, 188, 166]).aged(0.3),
    ]);
    let tiles = Paint::new(look::TILES, plan.pick(&[[150, 74, 48], [128, 66, 46], [112, 62, 48], [168, 86, 54]])).aged(plan.range(0.35, 0.65));
    let frame = Paint::new(look::PAINT, plan.pick(&[[232, 230, 222], [86, 62, 46], [60, 62, 64]])).with([60, 0, 0]);
    let stone = Paint::new(look::STONE, [170, 164, 150]).aged(0.35);
    let paving = Paint::new(look::PAVERS, [126, 120, 111]).aged(0.4);

    let (z0, floors) = ((0.27 * depth).clamp(6.5, 11.0), (lot.manner.floors.round() as usize).clamp(2, 3));
    kit.yard(lot, Paint::new(look::LAWN, [104, 126, 66]));
    kit.way_in(-3.0, 3.0);
    kit.level([-3.6, 0.0, 3.6, z0 - 3.4], 0.03, 0.95, paving);
    kit.level([-half + 0.4, z0 - 4.6, half - 0.4, z0 - 1.2], 0.035, 0.95, paving);
    if !lot.in_park {
        kit.fence_in(lot, 1.8, &masonry);
        for side in [-1.0, 1.0] {
            let (a, b) = (side * 6.2, side * (half - 0.15));
            kit.compound_wall(vec2(a.min(b), 0.4), vec2(a.max(b), 0.4), 1.05, &masonry, true);
        }
        kit.at(vec3(0.0, 0.0, 0.6), 0.0).split_gate(6.6, 5.6, &masonry);
        kit.ramp(lot, -3.3, 3.3);
    }

    // The hall: a floor as high as a step up for a king, then storey on storey.
    let deep = (depth - z0 - 1.6).min(24.0);
    let (x0, x1) = (-half + 1.8, half - 1.8);
    let long = x1 - x0;
    let floor = 0.95;
    let bays = ((long / 5.0).round() as usize / 2 * 2 + 1).max(5);
    let wide = long / bays as f32;
    kit.block(vec3(x0 - 0.6, -0.5, z0 - 0.9), vec3(x1 + 0.6, floor, z0 + deep + 0.4), masonry.foot);
    kit.level([x0 - 0.62, z0 - 0.92, x1 + 0.62, z0 + 0.1], floor + 0.005, 0.8, stone);
    let mut base = floor;
    for level in 0..floors {
        let high = if level == 0 { 4.3 } else { 3.7 };
        let openings: Vec<Opening> = (0..bays)
            .map(|it| {
                let at = (it as f32 + 0.5) * wide;
                if level == 0 && it == bays / 2 {
                    Opening::new(at, 3.0, 0.0, 3.1, Fill::GlassDoor { frame, panes: 4 })
                } else {
                    Opening::new(at, wide * 0.52, 0.85, high - 1.75, Fill::Window { frame, panes: [3, 2] })
                }
            })
            .collect();
        let back: Vec<Opening> = (0..bays)
            .map(|it| Opening::new((it as f32 + 0.5) * wide, wide * 0.42, 0.95, high - 1.95, Fill::Window { frame, panes: [2, 2] }))
            .collect();
        let rooms = (deep / 5.0).round().max(2.0) as usize;
        let sides: Vec<Opening> = (0..rooms)
            .map(|it| Opening::new((it as f32 + 0.5) * deep / rooms as f32, 2.0, 0.9, high - 1.85, Fill::Window { frame, panes: [2, 2] }))
            .collect();
        let shade = Shade { ground: (level == 0).then_some(floor), eaves: Some(base + high + if level + 1 == floors { 0.0 } else { 0.9 }) };
        kit.walls([x0, z0, x1, z0 + deep], [base, base + high], wall, shade, [&openings, &sides, &back, &sides]);
        // A ledge with a carved band around every floor.
        let top = base + high;
        kit.block_shaded(vec3(x0 - 0.25, top - 0.42, z0 - 0.25), vec3(x1 + 0.25, top, z0 + deep + 0.25), paras, [0.7, 0.9], true);
        if kit.near() {
            for z in [z0 - 0.262, z0 + deep + 0.262] {
                let ends = if z < z0 { [vec2(x0, z), vec2(x1, z)] } else { [vec2(x1, z), vec2(x0, z)] };
                kit.band(ends[0], ends[1], top - 0.38, top - 0.04, level, paras);
            }
        }
        base = top;
    }
    // Pillars over the whole height between the windows, in front and at the back.
    for column in 0..=bays {
        let x = x0 + column as f32 * wide;
        for (z, deep) in [(z0 - 0.42, 0.42), (z0 + deep + 0.3, 0.3)] {
            kit.pillar(vec3(x, floor, z), vec2(0.42, deep), base - floor - 0.4, &masonry, 0.0);
        }
        if kit.sees(0.5) {
            // Balinese houses end in such stones below their eaves.
            kit.block_shaded(vec3(x - 0.62, base - 0.42, z0 - 1.05), vec3(x + 0.62, base, z0 - 0.2), paras, [0.7, 0.9], true);
        }
    }

    let walls = vec2(0.5 * long, 0.5 * deep);
    let middle = vec3(0.0, 0.0, z0 + 0.5 * deep);
    let crown = |finial: f32, horns: f32| Some(Crown { paint: style.crown, finial, horns });
    // Its roof carries a second one, and that a third one if it is long.
    let over = walls + 1.7;
    let neck = vec2((walls.x - 0.62 * walls.y).max(0.45 * walls.x), 0.42 * walls.y);
    let rise = (over.y - neck.y) * 0.60;
    let mut roof = kit.at(middle, 0.0);
    roof.skirt(over, neck, base, rise, 0.14, tiles, style.soffit);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        if roof.sees(0.4) {
            roof.ridge(vec3(neck.x * x, base + rise, neck.y * z), vec3(over.x * x, base + 0.05, over.y * z), 0.34, style.ridge);
        }
        roof.horn(vec3(over.x * x, base + 0.08, over.y * z), vec2(x, z).normalize(), 1.15, style.crown);
    }
    let deck = base + rise;
    roof.walls([-neck.x, -neck.y, neck.x, neck.y], [deck - 0.1, deck + 1.15], paras, Shade::default(), [&[], &[], &[], &[]]);
    let upper = neck + 1.2;
    roof.hip(&Roof {
        middle: Vec2::ZERO,
        half: upper,
        eaves: deck + 1.15,
        rise: upper.y * 0.66,
        cover: tiles,
        thick: 0.1,
        under: Under::Soffit(neck, style.soffit),
        board: style.board,
        ridge: style.ridge,
        crown: crown(1.5, 1.1),
    });

    // The portico: thick pillars, a roof of its own, and a carved gate behind it.
    let (hx, out) = ((0.13 * long).clamp(4.2, 7.0), 4.6);
    let front = z0 - 0.9 - out;
    kit.block(vec3(-hx, -0.5, front), vec3(hx, floor, z0 - 0.85), masonry.foot);
    kit.level([-hx - 0.02, front - 0.02, hx + 0.02, z0 - 0.5], floor + 0.008, 0.75, stone);
    let count = (floor / 0.17).round();
    kit.steps(0.0, 2.0 * hx - 1.0, front, [0.0, floor], stone);
    let head = floor + 4.7;
    for x in [-1.0, -0.36, 0.36, 1.0] {
        let x = x * (hx - 0.6);
        kit.pillar(vec3(x, floor, front + 0.65), Vec2::splat(0.46), head - floor - 0.3, &masonry, 0.0);
    }
    // It ends in the wall, behind the backs of the pillars that stand against it.
    kit.block_shaded(vec3(-hx + 0.1, head - 0.55, front + 0.2), vec3(hx - 0.1, head, z0 + 0.02), paras, [0.55, 0.85], true);
    if kit.near() {
        kit.band(vec2(-hx + 0.1, front + 0.188), vec2(hx - 0.1, front + 0.188), head - 0.5, head - 0.05, 0, paras);
    }
    let size = vec2(hx + 0.9, 0.5 * (z0 - front) + 1.0);
    let rise = size.y * 0.72;
    kit.hip(&Roof {
        middle: vec2(0.0, 0.5 * (front + z0) - 0.2),
        half: size,
        eaves: head,
        rise,
        cover: tiles,
        thick: 0.1,
        under: Under::Soffit(vec2(hx - 0.2, 0.5 * (z0 - front)), style.soffit),
        board: style.board,
        ridge: style.ridge,
        crown: crown(1.2, 1.0),
    });
    let sign = plan.pick(&[21, 25, 20, 2, 29, 24]);
    kit.sign(vec3(0.0, head - 1.0, front + 0.3), 4.8, sign, false);

    // A mast for the radio, on some of them.
    if plan.chance(0.18) && lot.width > 45.0 {
        let tall = plan.range(44.0, 56.0);
        kit.at(vec3(half - 5.0, 0.0, depth - 5.0), 0.0).lattice_mast(tall);
    }
    // Lanterns beside the steps, flags, and a garden.
    for side in [-1.0, 1.0] {
        kit.at(vec3(side * (hx + 0.8), 0.0, front - 0.3 * count), 0.0).stone_lantern(paras);
    }
    kit.national_flag(vec3(-half * 0.42, 0.0, 2.6), 9.0);
    kit.hook(vec3(x1 + 0.2, floor + 3.6, z0 - 0.3));
    let mut green = dice.fork(9);
    for side in [-1.0, 1.0] {
        let mut x = 5.4;
        while x < half - 1.6 {
            let luck = green.next() % 16;
            let place = vec3(side * x + green.range(-0.5, 0.5), -0.03, green.range(1.6, z0 - 5.8).max(1.4));
            let (asset, scale) = green.weigh(&[(("frangipani", 0.85), 2.0), (("coconut_palm", 0.55), 1.2), (("slim_tree", 0.5), 1.0), (("round_tree", 0.30), 0.8)]);
            kit.plant(asset, place, scale * green.range(0.85, 1.15), luck);
            x += green.range(6.0, 9.5);
        }
        // Shrubs at the foot of the building.
        let mut x = hx + 1.4;
        let form = green.pick(&[0, 1, 3, 5, 6]);
        while x < half - 2.4 {
            kit.plant("shrub", vec3(side * x, 0.0, z0 - 1.05 - 0.45), green.range(0.55, 0.75), form);
            x += green.range(0.75, 1.0);
        }
    }
}

impl Kit<'_> {
    /// A lattice mast in red and white, held by nothing but its own three legs.
    fn lattice_mast(&mut self, tall: f32) {
        let paint = |section: usize| {
            let colour = if section.is_multiple_of(2) { [186, 44, 38] } else { [228, 226, 220] };
            Paint::new(look::PAINT, colour).with([70, 0, 0])
        };
        let sections = 11;
        let reach = |t: f32| 1.9 * (1.0 - t) + 0.32 * t;
        let leg = |index: usize, t: f32| {
            let way = Vec2::from_angle(index as f32 / 3.0 * std::f32::consts::TAU + 0.5) * reach(t);
            vec3(way.x, tall * t, way.y)
        };
        if !self.sees(1.6) {
            for section in 0..sections {
                let (a, b) = (section as f32 / sections as f32, (section + 1) as f32 / sections as f32);
                self.tube(&[Vec3::Y * tall * a, Vec3::Y * tall * b], &[0.45 * reach(a), 0.45 * reach(b)], 3, paint(section));
            }
            return;
        }
        for section in 0..sections {
            let (a, b) = (section as f32 / sections as f32, (section + 1) as f32 / sections as f32);
            let paint = paint(section);
            for index in 0..3 {
                self.tube(&[leg(index, a), leg(index, b)], &[0.075, 0.065], self.sides(6), paint);
                if !self.sees(0.2) {
                    continue;
                }
                let mut kit = self.little();
                let next = (index + 1) % 3;
                // Braces go up in a zigzag.
                let steps = 3;
                for step in 0..steps {
                    let at = |it: usize| a + (b - a) * it as f32 / steps as f32;
                    let (from, to) = if step % 2 == 0 { (index, next) } else { (next, index) };
                    kit.beam(leg(from, at(step)), leg(to, at(step + 1)), 0.045, 0.045, paint);
                    kit.beam(leg(index, at(step)), leg(next, at(step)), 0.04, 0.04, paint);
                }
            }
        }
        // Dishes and rods near its top.
        let white = Paint::new(look::PAINT, [226, 226, 222]).with([110, 0, 0]);
        for (t, turn) in [(0.72, 0.4), (0.80, 2.6), (0.88, 4.4)] {
            let mut dish = self.at(vec3(0.0, tall * t, 0.0), turn);
            let r = reach(t) + 0.35;
            dish.tube(&[vec3(0.0, 0.0, -r), vec3(0.0, 0.0, -r - 0.35)], &[0.55, 0.62], dish.sides(12), white);
            dish.tube(&[vec3(0.0, 0.0, 0.0), vec3(0.0, 0.0, -r)], &[0.05], 4, white);
        }
        self.tube(&[Vec3::Y * tall, Vec3::Y * (tall + 5.0)], &[0.08, 0.03], self.sides(6), white);
        self.post(vec3(0.0, -0.5, 0.0), vec3(4.6, 0.62, 4.6), Paint::new(look::CONCRETE, [158, 154, 146]).aged(0.5));
    }
}
