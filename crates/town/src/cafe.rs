//! Cafés: halls of timber below thatch, new ones of glass and slats with a terrace, and gardens with a bar under a roof of
//! their own.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use crate::carving::GateRoof;
use crate::dice::Dice;
use crate::facade::{Dress, Face, Front, painted, upper};
use crate::home::{garden, garden_beside};
use crate::layout::Lot;
use crate::mesh::{Detail, Kit, Paint, look};
use crate::parts::{Fill, Opening, Rail, Shade, Wall};
use crate::props::Prop;
use crate::roof::{Crown, Roof, Under};
use crate::rooms::Rect;
use crate::shop::name_of;
use crate::signs::dealt;
use crate::style::Style;
use crate::trade::{Room, Trade};

/// The names of cafés: see `NAMES` in shop.rs.
const NAMES: [usize; 4] = [12, 39, 41, 45];

pub fn cafe(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    let kind = if lot.inner { dice.fork(70).below(3) } else { dealt(lot.hand, 3) };
    let name = NAMES[dealt(lot.hand + lot.seed % 4, NAMES.len())];
    match kind {
        0 => hall(kit, lot, &dice, name),
        1 => house(kit, lot, &dice, name),
        _ => open_air(kit, lot, &dice, name),
    }
}

fn thatch(dice: &mut Dice) -> Paint {
    Paint::new(look::THATCH, dice.pick(&[[130, 111, 82], [112, 99, 78], [142, 122, 90]])).aged(0.5)
}

impl Kit<'_> {
    /// A big umbrella over a table, in two colours whose fields take turns.
    pub(crate) fn umbrella(&mut self, foot: Vec3, reach: f32, colours: [[u8; 3]; 2]) {
        let steel = painted([176, 180, 183], 120);
        let sides = self.sides(16);
        let (low, top) = (2.12, 2.12 + 0.37 * reach);
        self.lathe(foot, &[(0.24, 0.0), (0.23, 0.10), (0.05, 0.13), (0.05, 0.3), (0.0, 0.3)], sides, Paint::new(look::CONCRETE, [150, 147, 140]).aged(0.7));
        self.tube(&[foot, foot + Vec3::Y * (top + 0.06)], &[0.021], 8, steel);
        let fields = 8;
        let at = |angle: f32, share: f32| {
            // Cloth hangs through between its ribs.
            let rib = (angle * fields as f32 / TAU).fract() - 0.5;
            let sag = 0.07 * share * (1.0 - 4.0 * rib * rib);
            let out = Vec2::from_angle(angle) * reach * share * (1.0 - 0.05 * share * (1.0 - 4.0 * rib * rib));
            foot + vec3(out.x, top - (top - low) * share.powf(1.35) - sag, out.y)
        };
        let parts = if self.near() { 4 } else { 2 };
        for field in 0..fields {
            let paint = Paint::new(look::CLOTH, colours[field % 2]);
            let from = field as f32 / fields as f32 * TAU;
            let wide = TAU / fields as f32 * 0.9999;
            let cloth = |u: f32, v: f32| at(from + wide * u, 0.02 + 0.98 * v);
            self.surface([parts, parts], vec2(0.9, 1.3), &cloth, &|_| Vec3::Y, 1.0, paint);
            self.surface([parts, parts], vec2(0.9, 1.3), &|u, v| cloth(u, v) - Vec3::Y * 0.004, &|_| Vec3::NEG_Y, 0.45, paint.shaded(0.75));
            // The strip that hangs down all around.
            let hem = |u: f32, v: f32| cloth(u, 1.0) - Vec3::Y * 0.15 * v;
            for inside in [1.0, -1.0] {
                let out = |it: Vec3| (it - foot) * vec3(inside, 0.0, inside);
                // Between the ribs it swings, at them it is held.
                self.hanging(foot.y + low - 0.07).surface([parts, 1], vec2(0.9, 0.15), &hem, &out, 0.9, paint.shaded(0.94));
            }
            if self.near() {
                let rib = Vec2::from_angle(from) * reach * 0.98;
                let mut kit = self.little();
                kit.tube(&[foot + vec3(rib.x, low, rib.y), foot + vec3(0.0, top - 0.02, 0.0)], &[0.006], 4, steel);
                kit.tube(&[foot + vec3(0.5 * rib.x, low + 0.29, 0.5 * rib.y), foot + vec3(0.0, low - 0.12, 0.0)], &[0.005], 4, steel);
            }
        }
    }

    /// Bulbs on a wire that sags between two places, and what they shed on whatever is below them.
    fn bulbs(&mut self, from: Vec3, to: Vec3, sag: f32) {
        let at = |t: f32| from.lerp(to, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t);
        self.glows(Lamp { ends: 0.6, haze: 0.0, ..Lamp::new(at(0.5) - Vec3::Y * 0.2, Lamp::WARM * 3.4, 7.5) });
        if !self.near() {
            return;
        }
        let mut kit = self.little();
        let dark = painted([34, 34, 36], 30);
        let glass = Paint::new(look::LAMP, [255, 206, 140]);
        let count = (from.distance(to) / 0.62).ceil() as usize;
        let line: Vec<Vec3> = (0..=count).map(|it| at(it as f32 / count as f32)).collect();
        kit.tube(&line, &[0.006], 3, dark);
        for place in &line[1..count] {
            kit.lathe(*place - Vec3::Y * 0.13, &[(0.0, 0.0), (0.028, 0.02), (0.032, 0.05), (0.014, 0.085), (0.0, 0.09)], 6, glass);
            kit.lathe(*place - Vec3::Y * 0.045, &[(0.015, 0.0), (0.015, 0.045)], 5, dark);
        }
    }

    /// Small tables with two folding chairs each in rows over such an area, at most so many, and umbrellas over some.
    fn small_tables(&mut self, [x0, z0, x1, z1]: Rect, floor: f32, most: usize, umbrellas: Option<[[u8; 3]; 2]>, dice: &Dice) {
        let mut plan = dice.fork(1);
        let [columns, rows] = [(x1 - x0) / 2.3, (z1 - z0) / 2.0].map(|it| it.floor().max(1.0) as usize);
        let mut left = most;
        for (row, column) in (0..rows).flat_map(|row| (0..columns).map(move |column| (row, column))) {
            let x = x0 + (x1 - x0) * (column as f32 + 0.5) / columns as f32 + plan.range(-0.15, 0.15);
            let z = z0 + (z1 - z0) * (row as f32 + 0.5) / rows as f32 + plan.range(-0.1, 0.1);
            let (turn, covered, kept) = (plan.range(-0.35, 0.35), plan.chance(0.6), plan.chance(0.85));
            if left == 0 || !kept {
                continue;
            }
            left -= 1;
            self.furnished(|kit| kit.prop_shaded(Prop::CafeSet, vec3(x, floor, z), FRAC_PI_2 + turn, 0.85));
            if let Some(colours) = umbrellas.filter(|_| covered && self.sees(1.2)) {
                self.umbrella(vec3(x + 0.15, floor, z + 0.62), 1.3, colours);
            }
        }
    }

    /// A board with the name between two posts at the street.
    fn board_at_the_street(&mut self, x: f32, size: f32, name: usize, wood: Paint) {
        self.sign(vec3(x, 1.95, 0.5), size, name, true);
        for side in [-0.52, 0.52] {
            let foot = vec3(x + side * size, -0.1, 0.5);
            self.firm_post(foot, [0.1, 2.5]);
            if self.sees(0.3) {
                self.beam(foot, foot.with_y(2.4), 0.1, 0.1, wood);
            }
        }
    }
}

/// The bar at the back of a hall, with a door beside it. `area` is that of the whole front, and `deep` how deep the room
/// behind it is.
fn bar(kit: &mut Kit<'_>, [x0, x1]: [f32; 2], z: f32, deep: f32, floor: f32, top: f32, wall: Paint, door: Paint, dice: &Dice) {
    let long = x1 - x0;
    let wide = (long - 1.7).min(6.4);
    let left = dice.fork(1).chance(0.5);
    let [a, b] = if left { [x0 + 0.2, x0 + 0.2 + wide] } else { [x1 - 0.2 - wide, x1 - 0.2] };
    let high = (top - floor - 0.25).min(2.75);
    let room = Room { half: 0.5 * wide, deep: deep - 0.2, high };
    kit.at(vec3(0.5 * (a + b), floor + 0.012, z + 0.02), 0.0).trade(Trade::Bar, room, &dice.fork(2));
    let shade = Shade { ground: Some(floor), eaves: Some(top) };
    let front = Wall { from: vec2(x0, z), to: vec2(x1, z), low: floor, high: top, paint: wall, shade, thick: 0.1 };
    if kit.detail == Detail::Distant {
        return kit.wall(&front, &[Opening::new(0.5 * (a + b) - x0, wide, 0.0, high, Fill::Open)]);
    }
    let way = |[from, to]: [f32; 2]| Wall { from: vec2(from, z), to: vec2(to, z), ..front };
    let (beside, other) = if left { ([b, x1], [x0, a]) } else { ([x0, a], [b, x1]) };
    kit.wall(&way(beside), &[Opening::new(0.5 * (beside[1] - beside[0]), 0.9, 0.0, 2.05, Fill::Door(door))]);
    kit.wall(&way(other), &[]);
    kit.wall(&Wall { low: floor + high, ..way([a, b]) }, &[]);
}

/// A hall of wood without walls, under thatch or tiles, with tables on a deck.
fn hall(kit: &mut Kit<'_>, lot: &Lot, dice: &Dice, name: usize) {
    let mut plan = dice.fork(2);
    let mut style = Style::new(&dice.fork(1), &lot.manner, true);
    if plan.chance(0.65) {
        style.roof = thatch(&mut plan);
        style.ridge = style.roof.shaded(0.8);
    }
    let thatched = style.roof.look == look::THATCH;
    let (half, depth) = (0.5 * lot.width, lot.depth);
    kit.yard(lot, plan.pick(&[Paint::new(look::PAVERS, [128, 118, 104]).aged(0.4), Paint::new(look::EARTH, [130, 110, 86]), Paint::new(look::LAWN, [110, 130, 70])]));
    kit.fence_in(lot, 1.9, &style.masonry);
    kit.ramp(lot, -1.4, 1.4);
    let z0 = plan.range(1.8, 3.2);
    let deep = plan.range(8.0, 11.0).min(depth - z0 - 2.0).max(5.0);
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
            kit.firm_post(at, [0.2, tall]);
            if kit.sees(0.3) {
                let sides = kit.sides(8);
                kit.tube(&[at, at + Vec3::Y * tall], &[0.11, 0.09], sides, Paint::new(look::WOOD, [120, 82, 54]));
            }
        }
    }
    for (a, b) in [((x0, z0 + 0.25), (x1, z0 + 0.25)), ((x1 - 0.25, z0), (x1 - 0.25, z0 + deep)), ((x0 + 0.25, z0 + deep), (x0 + 0.25, z0))] {
        kit.beam(vec3(a.0, eaves - 0.08, a.1), vec3(b.0, eaves - 0.08, b.1), 0.16, 0.2, style.wood);
    }
    // The bar and the kitchen at the back.
    let back = z0 + deep;
    let wall = plan.pick(&[style.wall, style.masonry.body, Paint::new(look::BAMBOO, [176, 146, 102])]);
    bar(kit, [x0 + 0.45, x1 - 0.45], back - 3.1, 2.75, floor, eaves - 0.2, wall, style.door, &dice.fork(3));
    for z in [z0 + 1.2, z0 + 0.42 * deep] {
        kit.bulbs(vec3(x0 + 0.3, eaves - 0.25, z), vec3(x1 - 0.3, eaves - 0.25, z), 0.22);
    }
    kit.tables([x0 + 0.7, z0 + 0.5, x1 - 0.7, back - 4.4], floor, 7, &dice.fork(4));
    let half_roof = vec2(0.5 * long, 0.5 * deep) + 0.8;
    kit.hip(&Roof {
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
    let mut board = dice.fork(5);
    let x = board.sign() * 0.6 * half;
    kit.board_at_the_street(x, (half * 0.72).clamp(1.8, 3.0), name, style.wood);
    if board.chance(0.5) {
        kit.at(vec3(-x * 1.25, 0.0, 0.9), 0.0).house_gate(&mut dice.fork(6), &style.masonry, style.door, GateRoof::Covered(style.roof, style.ridge, style.crown), true);
    }
    kit.hook(vec3(x1 - 0.2, eaves - 0.1, z0));
    let mut green = dice.fork(7);
    garden(kit, &mut green, [-half + 0.7, 0.9, half - 0.7, z0 - 0.6], 3);
    garden_beside(kit, &mut green, [-half + 1.0, (back + 1.0).min(depth - 0.7), half - 1.0, depth - 0.7], [x0, z0, x1, back], 5);
    kit.pots(vec3(x0 + 0.4, 0.0, z0 - 0.35), vec3(-1.5, 0.0, z0 - 0.35), 3, &mut green);
    kit.pots(vec3(1.5, 0.0, z0 - 0.35), vec3(x1 - 0.4, 0.0, z0 - 0.35), 3, &mut green);
}

/// A new one: a box of plaster, concrete or slats behind glass, with a terrace before it.
fn house(kit: &mut Kit<'_>, lot: &Lot, dice: &Dice, name: usize) {
    let mut plan = dice.fork(2);
    let style = Style::new(&dice.fork(1), &lot.manner, false);
    let face = plan.weigh(&[(Face::Battens, 2.0), (Face::Slats, 1.2), (Face::Raw, 1.4), (Face::Slabs, 0.8), (Face::Gallery, 1.0), (Face::Glass, 0.6)]);
    let dress = Dress::new(face, dice, &style).calm();
    let (half, depth) = (0.5 * lot.width, lot.depth);
    let two = lot.manner.floors > 1.3 && plan.chance(0.6);
    let terrace = plan.range(4.4, 6.2).min(0.36 * depth);
    let (x0, x1) = (-half + 0.5, half - 0.5);
    let (z0, z1) = (terrace, terrace + plan.range(7.0, 9.5).min(depth - terrace - 1.2));
    let long = x1 - x0;
    let paving = plan.pick(&[
        Paint::new(look::CONCRETE, [128, 125, 119]).aged(0.3).with([3, 0, 0]),
        Paint::new(look::FLOOR, [136, 134, 128]).aged(0.35),
        Paint::new(look::PAVERS, [134, 127, 115]).aged(0.3),
    ]);
    kit.yard(lot, paving);
    kit.way_in(-half + 0.3, half - 0.3);
    let (floor, head) = (0.12, 3.05);
    let roof = head + 0.62;
    // The room behind its glass.
    kit.block(vec3(x0 + 0.02, -0.5, z0 - 0.5), vec3(x1 - 0.02, floor, z1 - 0.02), paving.shaded(0.9));
    let (a, b) = (x0 + 0.4, x1 - 0.4);
    // Its walls stand a little inside of the piers beside the glass.
    let room = Room { half: 0.5 * (b - a) - 0.01, deep: 6.0f32.min(z1 - z0 - 0.6), high: head - floor - 0.03 };
    kit.shop_light(vec3(0.5 * (a + b), head - 0.35, z0 + 1.2), 5.0, 9.0, &dice.fork(8));
    kit.at(vec3(0.0, floor + 0.012, z0 + 0.3), 0.0).trade(Trade::Cafe, room, &dice.fork(3));
    let shade = Shade { ground: Some(floor), eaves: Some(head + 0.4) };
    kit.shop_window([a, b], z0 + 0.26, [floor, head], dress.frame, false);
    for (from, to) in [(x0 + 0.005, a), (b, x1 - 0.005)] {
        kit.block_shaded(vec3(from, 0.0, z0 - 0.005), vec3(to, head, z0 + 0.32), dress.trim, [0.7, 0.85], false);
    }
    let window = [Opening::new(0.7 * (z1 - z0), 1.4, 1.5, 0.8, Fill::Window { frame: dress.frame, panes: [2, 1] })];
    for (from, to, openings) in [(vec2(x1, z0), vec2(x1, z1), &window[..]), (vec2(x1, z1), vec2(x0, z1), &[]), (vec2(x0, z1), vec2(x0, z0), &window)] {
        kit.wall(&Wall { from, to, low: 0.0, high: roof, paint: dress.wall, shade, thick: 0.14 }, openings);
    }
    // The band above the glass, out over the terrace, with the name in letters that stand on it.
    let out = plan.range(0.9, 1.5);
    let band = if dress.skin.look == look::WOOD || plan.chance(0.4) { dress.wall } else { dress.accent };
    kit.block_shaded(vec3(x0 - 0.04, head, z0 - out), vec3(x1 + 0.04, roof, z0 + 0.32), band, [0.7, 1.0], true);
    let light = band.colour.iter().map(|it| u32::from(*it)).sum::<u32>() > 420;
    let ink = painted(if light { [38, 38, 42] } else { [244, 242, 236] }, 90);
    let text = name_of(name);
    let x = plan.range(-0.16, 0.16) * long;
    kit.emblem(vec3(x - 0.24 * long - 0.42, head + 0.31, z0 - out - 0.01), 0.25, text, [ink, band]);
    kit.lettered(text, [0.42, 0.48 * long], vec3(x, head + 0.31, z0 - out - 0.01), ink);
    let concrete = Paint::new(look::CONCRETE, [164, 161, 154]).aged(0.4);
    let mut top = roof;
    if two {
        // Another room above, narrower than the one below it, and a terrace beside it.
        let side = plan.sign();
        let span = long * plan.range(0.6, 0.76);
        let [u0, u1] = if side > 0.0 { [x1 - span, x1] } else { [x0, x0 + span] };
        let high = 3.1;
        kit.level([x0, z0 - out, x1, z1], roof + 0.012, 0.9, concrete);
        upper(kit, &Front { x: [u0, u1], z: z0 + 0.1, base: roof, high, floors: 1, units: (span / 4.2).round().max(1.0) as usize, named: false }, &dress, &dice.fork(5));
        let from = z0 + if face == Face::Gallery { 1.3 } else { 0.1 };
        for (from, to) in [(vec2(u1, from), vec2(u1, z1)), (vec2(u1, z1), vec2(u0, z1)), (vec2(u0, z1), vec2(u0, from))] {
            kit.wall(&Wall { from, to, low: roof, high: roof + high, paint: dress.wall, shade: Shade::default(), thick: 0.14 }, &[Opening::new(0.5 * from.distance(to), 1.2, 0.95, 1.2, Fill::Window { frame: dress.frame, panes: [2, 1] })]);
        }
        kit.flat([u0 - 0.04, z0 + 0.05, u1 + 0.04, z1 + 0.04], roof + high + 0.03, 0.34, concrete, dress.trim);
        let rest = if side > 0.0 { [x0, u0] } else { [u1, x1] };
        kit.railing(vec3(x0 + 0.06, roof, z0 - out + 0.08), vec3(x1 - 0.06, roof, z0 - out + 0.08), 0.95, dress.rail, Rail::Bars);
        let edge = if side > 0.0 { x0 + 0.06 } else { x1 - 0.06 };
        kit.railing(vec3(edge, roof, z0 - out + 0.08), vec3(edge, roof, z1), 0.95, dress.rail, Rail::Bars);
        if rest[1] - rest[0] > 2.4 && kit.sees(1.2) {
            kit.umbrella(vec3(0.5 * (rest[0] + rest[1]), roof + 0.012, z0 + 2.4), 1.2, [[236, 232, 220], [236, 232, 220]]);
        }
        top += high;
    } else {
        kit.flat([x0 - 0.02, z0 - out, x1 + 0.02, z1 + 0.02], roof + 0.03, 0.2, concrete, band);
        if plan.chance(0.6) {
            // Beams with the sky between them over a part of the terrace.
            let timber = Paint::new(look::WOOD, [132, 92, 60]);
            let (from, to) = (z0 - out - 2.4, z0 - out);
            for x in [x0 + 0.1, x1 - 0.1] {
                kit.post(vec3(x, 0.0, from + 0.1), vec3(0.13, head, 0.13), timber);
                kit.beam(vec3(x, head - 0.02, from), vec3(x, head - 0.02, to), 0.1, 0.18, timber);
            }
            kit.beam(vec3(x0, head - 0.02, from + 0.1), vec3(x1, head - 0.02, from + 0.1), 0.1, 0.18, timber);
            if kit.sees(0.15) {
                let count = (long / if kit.near() { 0.42 } else { 0.84 }) as usize;
                for one in 1..count {
                    let x = x0 + long * one as f32 / count as f32;
                    kit.little().beam(vec3(x, head + 0.1, from - 0.1), vec3(x, head + 0.1, to), 0.045, 0.1, timber);
                }
            }
        }
    }
    // The terrace, behind plants in boxes of concrete.
    let cloth = plan.pick(&[[[238, 234, 222], [238, 234, 222]], [[52, 74, 66], [52, 74, 66]], [[232, 226, 210], [196, 104, 70]], [[60, 62, 66], [60, 62, 66]]]);
    kit.small_tables([x0 + 0.4, 1.5, x1 - 0.4, z0 - 0.9], 0.0, 8, Some(cloth), &dice.fork(4));
    let mut green = dice.fork(7);
    for side in [-1.0, 1.0] {
        for one in 0..2 {
            kit.planter(vec3(side * (half - 0.75 - 1.55 * one as f32), 0.0, 0.75), 0.5, green.pick(&["shrub", "calathea", "anthurium", "slim_tree"]), green.range(0.5, 0.8), &mut green);
        }
    }
    kit.bulbs(vec3(x0 + 0.1, 2.9, z0 - out), vec3(x1 - 0.1, 2.9, 1.1), 0.35);
    kit.bulbs(vec3(x1 - 0.1, 2.9, z0 - out), vec3(x0 + 0.1, 2.9, 1.1), 0.35);
    for foot in [x0 + 0.1, x1 - 0.1].map(|x| vec3(x, 0.0, 1.1)) {
        kit.firm_post(foot, [0.08, 2.95]);
        if kit.sees(0.2) {
            kit.post(foot, vec3(0.07, 2.95, 0.07), painted([52, 54, 58], 60));
        }
    }
    kit.cooler(vec3(0.3 * long, 2.4, z1 + 0.02));
    kit.hook(vec3(x1 - 0.2, top - 0.2, z0));
    garden_beside(kit, &mut green, [-half + 0.8, (z1 + 0.7).min(depth - 0.6), half - 0.8, depth - 0.6], [x0, z0, x1, z1], 4);
}

/// Tables under umbrellas on gravel and grass, and at the back a bar under a roof of its own.
fn open_air(kit: &mut Kit<'_>, lot: &Lot, dice: &Dice, name: usize) {
    let mut plan = dice.fork(2);
    let mut style = Style::new(&dice.fork(1), &lot.manner, true);
    let thatched = plan.chance(0.6);
    if thatched {
        style.roof = thatch(&mut plan);
        style.ridge = style.roof.shaded(0.8);
    }
    let (half, depth) = (0.5 * lot.width, lot.depth);
    kit.yard(lot, plan.pick(&[Paint::new(look::EARTH, [146, 126, 100]), Paint::new(look::LAWN, [108, 130, 70]), Paint::new(look::PAVERS, [136, 126, 110]).aged(0.4)]));
    kit.fence_in(lot, 1.8, &style.masonry);
    kit.ramp(lot, -1.3, 1.3);
    let timber = Paint::new(look::WOOD, plan.pick(&[[128, 88, 56], [104, 72, 48], [150, 112, 74]])).aged(0.3);
    let deep = 4.2;
    let (z0, z1) = (depth - deep - 1.0, depth - 1.0);
    let (x0, x1) = (-half + 1.1, half - 1.1);
    let (floor, eaves) = (0.16, 3.0);
    kit.block(vec3(x0 - 0.1, -0.4, z0 - 1.5), vec3(x1 + 0.1, floor, z1 + 0.1), Paint::new(look::FLOOR, [160, 154, 142]).aged(0.4));
    let wall = plan.pick(&[style.wall, style.masonry.body, Paint::new(look::BAMBOO, [180, 152, 106])]);
    bar(kit, [x0, x1], z0 + 0.6, 3.2, floor, eaves, wall, style.door, &dice.fork(3));
    let shade = Shade { ground: Some(floor), eaves: Some(eaves) };
    for (from, to) in [(vec2(x1, z0 + 0.6), vec2(x1, z1)), (vec2(x1, z1), vec2(x0, z1)), (vec2(x0, z1), vec2(x0, z0 + 0.6))] {
        kit.wall(&Wall { from, to, low: 0.0, high: eaves, paint: wall, shade, thick: 0.12 }, &[]);
    }
    let posts = ((x1 - x0) / 3.0).round().max(2.0) as usize;
    for post in 0..=posts {
        kit.post(vec3(x0 + 0.1 + (x1 - x0 - 0.2) * post as f32 / posts as f32, floor, z0 - 1.25), vec3(0.14, eaves - floor - 0.01, 0.14), timber);
    }
    kit.beam(vec3(x0, eaves - 0.1, z0 - 1.25), vec3(x1, eaves - 0.1, z0 - 1.25), 0.12, 0.2, timber);
    let walls = vec2(0.5 * (x1 - x0), 0.5 * (z1 - z0 + 1.4));
    let roof = walls + 0.55;
    kit.hip(&Roof {
        middle: vec2(0.0, 0.5 * (z0 - 1.4 + z1)),
        half: roof,
        eaves,
        rise: roof.min_element() * if thatched { 0.85 } else { 0.62 },
        cover: style.roof,
        thick: if thatched { 0.24 } else { 0.06 },
        under: Under::Rafters(Paint::new(look::BAMBOO, [166, 136, 94])),
        board: style.board,
        ridge: style.ridge,
        crown: Some(Crown { paint: style.crown, finial: 0.6, horns: if thatched { 0.0 } else { 0.5 } }),
    });
    // Flat stones from the gate to the bar.
    let stone = Paint::new(look::STONE, [156, 152, 142]).aged(0.4);
    let end = z0 - 1.6;
    if kit.sees(0.5) {
        let count = ((end - 0.6) / 0.95) as usize;
        for one in 0..count {
            let z = 0.7 + 0.95 * one as f32;
            kit.level([-0.75, z, 0.75, z + 0.72], 0.022, 0.95, stone);
        }
    }
    let cloth = plan.pick(&[[[238, 234, 222], [238, 234, 222]], [[224, 218, 204], [92, 124, 108]], [[232, 226, 210], [196, 104, 70]], [[236, 214, 160], [236, 214, 160]]]);
    for (index, [from, to]) in [[x0, -1.0], [1.0, x1]].into_iter().enumerate() {
        let own = dice.fork(40 + index as u32);
        if plan.chance(0.5) {
            kit.small_tables([from, 1.7, to, end], 0.0, 7, Some(cloth), &own);
        } else {
            kit.tables([from, 1.7, to, end], 0.0, 5, &own);
        }
    }
    // Poles with bulbs on wires from the street to the bar.
    let pole = painted([58, 56, 54], 40);
    for side in [-1.0, 1.0] {
        let x = side * (half - 0.5);
        kit.firm_post(vec3(x, 0.0, 1.0), [0.08, 3.2]);
        if kit.sees(0.2) {
            kit.post(vec3(x, 0.0, 1.0), vec3(0.08, 3.2, 0.08), pole);
        }
        kit.bulbs(vec3(x, 3.1, 1.0), vec3(-side * 1.2, eaves - 0.05, z0 - 1.6), 0.5);
        kit.bulbs(vec3(x, 3.1, 1.0), vec3(side * (half - 1.4), eaves - 0.05, z0 - 1.6), 0.45);
    }
    let mut board = dice.fork(5);
    kit.board_at_the_street(board.sign() * 0.58 * half, (half * 0.66).clamp(1.8, 2.8), name, timber);
    kit.hook(vec3(x1 - 0.2, eaves - 0.1, z0 - 1.3));
    let mut green = dice.fork(7);
    for side in [-1.0, 1.0] {
        let place = vec3(side * (half - 1.3), 0.0, green.range(0.35, 0.6) * depth);
        kit.plant(green.pick(&["frangipani", "coconut_palm", "round_tree", "banana"]), place, green.range(0.75, 1.0), green.seed());
    }
    garden(kit, &mut green, [-half + 0.7, 1.0, half - 0.7, 1.3], 4);
}
