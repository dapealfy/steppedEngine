//! What the stalls of the flea market sell, and how it hangs, lies and stands in them. A stall is as full as a real
//! one: rails packed with dresses, walls of bags and shirts, shelves crowded with carvings and heaps of baskets are
//! props of many things each, and single bags, hats, figures and lamps hang and stand between them.
//!
//! In the frame of a stall x runs along its row, -z points out of it to those who pass, and its origin is the middle
//! of its floor. Its back wall is at z = 1.45, and its side walls are at x = -1.5 and 1.5.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use super::{EAVE, HALF, SHADE};
use crate::dice::Dice;
use crate::mesh::{Kit, Paint, look};
use crate::props::{Dye, Prop};

/// What a stall sells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ware {
    Dresses,
    Shirts,
    Bags,
    /// And sunglasses.
    Hats,
    Carvings,
    /// Dreamcatchers and what else is knotted of white cord, and small things to take home.
    Dreams,
    Sarongs,
    Baskets,
}

const STEEL: Paint = Paint::new(look::PAINT, [196, 198, 200]).aged(0.2).with([200, 0, 0]);
const WHITE: Paint = Paint::new(look::PAINT, [232, 232, 228]).aged(0.25).with([90, 0, 0]);
const WOOD: Paint = Paint::new(look::WOOD, [112, 74, 46]).aged(0.3);
const MIRROR: Paint = Paint::new(look::PAINT, [214, 221, 224]).aged(0.0).with([250, 0, 0]);
const BULB: Paint = Paint::new(look::LAMP, [255, 232, 186]);
const CLOTH: Paint = Paint::new(look::CLOTH, [226, 222, 210]).aged(0.1);
const RED_CLOTH: Paint = Paint::new(look::CLOTH, [138, 36, 40]).aged(0.1);

/// Where things hang from the pipe along the front of a tent. Its middle stays free for whoever walks in.
const FRONT: [f32; 4] = [-1.22, -0.8, 0.8, 1.22];

impl Ware {
    /// Fills a stall with it. `open` is the side on which it looks at the yard in front of the market as well:
    /// there it has no wall, and shows what it sells to whoever arrives. Whoever sells there stands at
    /// (0.35, -0.15), so that place stays free.
    pub(super) fn lay_out(self, kit: &mut Kit<'_>, open: Option<f32>, dice: &mut Dice) {
        match self {
            Self::Dresses => dresses(kit, dice),
            Self::Shirts => shirts(kit, open, dice),
            Self::Bags => bags(kit, open, dice),
            Self::Hats => hats(kit, dice),
            Self::Carvings => carvings(kit, dice),
            Self::Dreams => dreams(kit, dice),
            Self::Sarongs => cloths(kit, open, dice),
            Self::Baskets => baskets(kit, dice),
        }
    }
}

/// The frame of what stands along a side wall: x runs along the wall there, and -z points into the stall. The one on
/// the right begins at the back, the one on the left at the front.
fn beside<'a>(kit: &'a mut Kit<'_>, right: bool, away: f32, high: f32, [front, back]: [f32; 2]) -> Kit<'a> {
    if right { kit.at(vec3(HALF - away, high, back), FRAC_PI_2) } else { kit.at(vec3(away - HALF, high, front), -FRAC_PI_2) }
}

/// The same thing in other colours, so that no two rails look alike: as it is, or with all its colours turned around
/// the wheel of colours.
fn turned(dice: &mut Dice) -> Option<Dye> {
    let share = dice.pick(&[0.0, 0.0, 0.06, 0.12, 0.9, 0.95]);
    (share > 0.0).then_some(Dye::Turned(share))
}

/// Stands something large in a stall, where people run into it.
fn stand(kit: &mut Kit<'_>, prop: Prop, place: Vec2, turn: f32, dye: Option<Dye>) {
    kit.prop_there(prop, vec3(place.x, 0.0, place.y), turn, 0.85, dye);
}

/// Stands something along a side of a stall, at `away` from its middle: its front looks into the stall, or out of
/// it on a side that is open.
fn flank(kit: &mut Kit<'_>, prop: Prop, side: f32, [away, z]: [f32; 2], outward: bool, dye: Option<Dye>) {
    let turn = if outward { side * FRAC_PI_2 } else { -side * FRAC_PI_2 };
    stand(kit, prop, vec2(side * away, z), turn, dye);
}

/// Rails packed with dresses along the back, along the left and at the lane, two dresses on forms, and hats on the
/// back wall.
fn dresses(kit: &mut Kit<'_>, dice: &mut Dice) {
    stand(kit, Prop::DressRail, vec2(0.0, 1.2), dice.sign() * 0.03, turned(dice));
    flank(kit, Prop::DressRail, -1.0, [1.24, -0.05], false, turned(dice));
    stand(kit, Prop::DressRail, vec2(0.62, -1.2), dice.sign() * 0.04, turned(dice));
    for (x, z) in [(-1.15, -1.22), (0.98, 0.3)] {
        kit.prop_shaded(Prop::DressForm, vec3(x, 0.0, z), PI + dice.range(-0.3, 0.3), 0.8);
    }
    for column in 0..5 {
        // They hang by their brims, with their crowns out into the stall.
        kit.lies(Prop::StrawHat, vec3(-1.08 + 0.54 * column as f32, 1.92, 1.43), dice.range(0.0, TAU), 60.0, dice.range(0.9, 1.0), SHADE);
    }
}

/// A wall of T-shirts at the back, rails of them along the sides, a table piled with folded ones, and more that
/// hang from the pipe at the front. On a side that is open another wall of them looks at the yard.
fn shirts(kit: &mut Kit<'_>, open: Option<f32>, dice: &mut Dice) {
    stand(kit, Prop::TeeWall, vec2(0.0, 1.26), PI, turned(dice));
    for side in [-1.0, 1.0] {
        if open == Some(side) {
            flank(kit, Prop::TeeWall, side, [1.3, 0.0], true, turned(dice));
        } else {
            // The one on the right stands at the lane, the one on the left leaves the way in free.
            flank(kit, Prop::ShirtRail, side, [1.2, if side > 0.0 { -0.55 } else { 0.25 }], false, turned(dice));
        }
    }
    stand(kit, Prop::ClothTable, vec2(0.25, -1.0), PI, turned(dice));
    for x in FRONT {
        hang(kit, Prop::RattanBag, vec3(x, EAVE - 0.06, 0.07 - HALF), PI + dice.range(-0.5, 0.5), dice.range(0.9, 1.1));
    }
}

/// A wall of bags at the back, handbags on boards along one side, a heap of baskets at the front, and round bags in
/// bunches at the pipe above it. On a side that is open another wall of bags looks at the yard.
fn bags(kit: &mut Kit<'_>, open: Option<f32>, dice: &mut Dice) {
    stand(kit, Prop::BagWall, vec2(0.0, 1.19), PI, None);
    if let Some(side) = open {
        flank(kit, Prop::BagWall, side, [1.24, -0.03], true, None);
    }
    let heights = [0.38, 0.88, 1.38];
    // The boards stand at the wall that the stall has.
    let mut boards = beside(kit, open != Some(1.0), 0.06, 0.0, [-0.5, 0.75]);
    shelves(&mut boards, 1.25, 0.36, &heights);
    for high in heights {
        for place in 0..3 {
            let at = vec3(0.2 + 0.42 * place as f32 + dice.range(-0.03, 0.03), high + 0.02, -0.18);
            set(&mut boards, Prop::RattanTote, at, PI + dice.range(-0.25, 0.25), dice.range(0.85, 1.1));
        }
    }
    stand(kit, Prop::BasketPile, vec2(-0.6, -0.98), PI + dice.range(-0.06, 0.06), None);
    for (bag, x) in [-1.3, -1.18, -1.06, -0.94, 0.98, 1.1, 1.22].into_iter().enumerate() {
        let hook = vec3(x, EAVE - 0.06 - 0.09 * (bag % 2) as f32, -1.4);
        hang(kit, Prop::RattanBag, hook, PI + dice.range(-0.6, 0.6), dice.range(0.9, 1.1));
    }
}

/// Two towers of sunglasses at the front, two stands full of hats behind them, hats in stacks on a table, on the
/// back wall and on strings at the front, and a mirror to see oneself in them.
fn hats(kit: &mut Kit<'_>, dice: &mut Dice) {
    for side in [-1.0, 1.0] {
        kit.prop_shaded(Prop::SunglassTower, vec3(side * 1.05, 0.0, -1.1), dice.range(0.0, TAU), 0.8);
        kit.prop_shaded(Prop::HatStand, vec3(side * 1.0, 0.0, 0.02), dice.range(0.0, TAU), 0.8);
    }
    table(kit, [vec2(-1.3, 0.55), vec2(1.3, 1.3)], 0.74, CLOTH);
    for stack in 0..5 {
        let middle = vec2(-1.04 + 0.52 * stack as f32, 0.92);
        for hat in 0..dice.below(5) + 4 {
            let at = vec3(middle.x + dice.range(-0.012, 0.012), 0.74 + 0.034 * hat as f32, middle.y + dice.range(-0.012, 0.012));
            set(kit, Prop::StrawHat, at, dice.range(0.0, TAU), 1.0);
        }
    }
    for high in [1.42, 1.9] {
        for column in 0..5 {
            // They hang by their brims, with their crowns out into the stall.
            let at = vec3(-1.08 + 0.54 * column as f32, high, 1.43);
            kit.lies(Prop::StrawHat, at, dice.range(0.0, TAU), 60.0, dice.range(0.92, 1.05), SHADE);
        }
    }
    for x in [-0.58, 0.58] {
        for hat in 0..4 {
            kit.lies(Prop::StrawHat, vec3(x, EAVE - 0.34 - 0.3 * hat as f32, 0.02 - HALF), dice.range(0.0, TAU), 60.0, 0.9, SHADE);
        }
        if kit.near() {
            kit.little().tube(&[vec3(x, EAVE - 0.02, 0.05 - HALF), vec3(x, EAVE - 1.42, 0.05 - HALF)], &[0.004], 4, WHITE);
        }
    }
    if kit.near() {
        let mut kit = kit.little();
        kit.block_shaded(vec3(1.41, 1.16, -0.74), vec3(1.45, 1.8, -0.26), WOOD, [0.7, 0.8], true);
        let glass = [vec3(1.405, 1.2, -0.7), vec3(1.405, 1.2, -0.3), vec3(1.405, 1.76, -0.3), vec3(1.405, 1.76, -0.7)];
        kit.face(glass, Vec3::NEG_X, 0.8, MIRROR);
    }
}

/// Two shelves crowded with carvings at the back, single figures and elephants on a low table, masks and carved discs
/// on the walls, and chimes of bamboo that hang from the pipe at the front.
fn carvings(kit: &mut Kit<'_>, dice: &mut Dice) {
    for x in [-0.735, 0.735] {
        stand(kit, Prop::CarvingShelf, vec2(x, 1.06), PI, None);
    }
    table(kit, [vec2(-0.72, -1.32), vec2(0.72, -0.78)], 0.5, RED_CLOTH);
    for figure in 0..7 {
        let at = vec3(-0.6 + 0.2 * figure as f32, 0.5, -1.05 + dice.range(-0.1, 0.1));
        let prop = if figure % 2 == 0 { Prop::Buddha } else { Prop::WoodElephant };
        set(kit, prop, at, PI + dice.range(-0.4, 0.4), dice.range(0.4, 0.62));
    }
    // Discs and masks on both side walls, which look into the stall, and on the back wall over the shelves.
    for (x, turn) in [(-1.41, FRAC_PI_2), (1.41, -FRAC_PI_2)] {
        for (place, z) in [-0.75, -0.3, 0.15, 0.6].into_iter().enumerate() {
            let prop = if place % 2 == 1 { Prop::WoodMask } else { Prop::WoodMandala };
            set(kit, prop, vec3(x, 1.5 + dice.range(-0.12, 0.12), z), turn, dice.range(0.8, 1.05));
        }
    }
    for (place, x) in [-1.2, -0.72, -0.24, 0.24, 0.72, 1.2].into_iter().enumerate() {
        let prop = if place % 2 == 0 { Prop::WoodMandala } else { Prop::WoodMask };
        set(kit, prop, vec3(x, 1.74, 1.4), PI, 0.92);
    }
    for x in [-1.25, -1.0, -0.75, 0.75, 1.0, 1.25] {
        hang(kit, Prop::WindChime, vec3(x, EAVE - 0.05, -1.43), dice.range(0.0, TAU), dice.range(0.7, 1.0));
    }
    bulb(kit, vec3(0.0, EAVE + 0.5, -0.3));
}

/// Rows of dreamcatchers across the stall and on its back wall, single ones at the corners of its front, and a table
/// full of small things to take home.
fn dreams(kit: &mut Kit<'_>, dice: &mut Dice) {
    for (z, high) in [(0.3, 2.24), (1.4, 2.2)] {
        if kit.near() {
            kit.little().tube(&[vec3(-1.42, high, z), vec3(1.42, high, z)], &[0.011], 6, STEEL);
        }
        hang(kit, Prop::DreamRow, vec3(0.0, high, z), PI, 1.0);
    }
    for x in FRONT {
        hang(kit, Prop::DreamCatcher, vec3(x, EAVE - 0.05, -1.43), PI + dice.range(-0.3, 0.3), dice.range(0.6, 0.82));
    }
    stand(kit, Prop::TrinketTable, vec2(-0.71, 0.95), PI, None);
    stand(kit, Prop::TrinketTable, vec2(0.71, 0.95), PI, Some(Dye::Turned(0.45)));
    for side in [-1.0, 1.0] {
        for place in 0..2 {
            hang(kit, Prop::RattanLamp, vec3(side * 1.05, EAVE + 0.05 - 0.3 * place as f32, -0.45 + 0.5 * place as f32), dice.range(0.0, TAU), dice.range(0.6, 0.8));
        }
    }
}

/// A rail of sarongs at the back and one at the lane, tables piled with folded ones along the sides, and lamps at
/// the pipe at the front. On a side that is open another rail looks at the yard.
fn cloths(kit: &mut Kit<'_>, open: Option<f32>, dice: &mut Dice) {
    stand(kit, Prop::SarongRail, vec2(0.0, 1.15), PI, turned(dice));
    for side in [-1.0, 1.0] {
        if open == Some(side) {
            flank(kit, Prop::SarongRail, side, [1.2, -0.2], true, turned(dice));
        } else {
            flank(kit, Prop::ClothTable, side, [1.1, -0.05], false, turned(dice));
        }
    }
    if open != Some(1.0) {
        stand(kit, Prop::SarongRail, vec2(0.55, -1.15), dice.sign() * 0.04, turned(dice));
    }
    for x in FRONT {
        hang(kit, Prop::RattanLamp, vec3(x, EAVE - 0.04, 0.07 - HALF), dice.range(0.0, TAU), dice.range(0.55, 0.75));
    }
}

/// Handbags, bowls of wood and hats on boards along the back, two heaps of baskets across the front, round bags on
/// bars at the left, and lamps of rattan that hang at the front and below the roof.
fn baskets(kit: &mut Kit<'_>, dice: &mut Dice) {
    let heights = [0.3, 0.8, 1.28, 1.74];
    let mut boards = kit.at(vec3(-1.36, 0.0, 1.42), 0.0);
    shelves(&mut boards, 2.72, 0.42, &heights);
    for place in 0..6 {
        let x = 0.26 + 0.44 * place as f32;
        set(&mut boards, Prop::RattanTote, vec3(x, heights[0] + 0.02, -0.2), PI + dice.range(-0.25, 0.25), dice.range(0.95, 1.2));
        set(&mut boards, Prop::RattanTote, vec3(x, heights[1] + 0.02, -0.2), PI + dice.range(-0.25, 0.25), dice.range(0.85, 1.1));
        if boards.near() {
            let mut boards = boards.little();
            for bowl in 0..dice.below(4) + 2 {
                bowl_at(&mut boards, vec3(x + dice.range(-0.01, 0.01), heights[2] + 0.02 + 0.034 * bowl as f32, -0.2));
            }
        }
        for hat in 0..dice.below(3) + 1 {
            set(&mut boards, Prop::StrawHat, vec3(x, heights[3] + 0.02 + 0.034 * hat as f32, -0.21), dice.range(0.0, TAU), 0.95);
        }
    }
    for high in [2.1, 1.5] {
        if kit.near() {
            kit.little().tube(&[vec3(-1.36, high, -0.9), vec3(-1.36, high, 0.9)], &[0.009], 6, STEEL);
        }
        for z in [-0.75, -0.25, 0.25, 0.75] {
            hang(kit, Prop::RattanBag, vec3(-1.33, high - 0.01, z + dice.range(-0.05, 0.05)), FRAC_PI_2 + dice.range(-0.3, 0.3), dice.range(0.9, 1.1));
        }
    }
    for x in [-0.72, 0.72] {
        stand(kit, Prop::BasketPile, vec2(x, -0.98), PI + dice.range(-0.06, 0.06), None);
    }
    // Lamps hang on cords of different lengths: four from the pipe at the front, three from the frame below the roof.
    let lamps = FRONT.map(|x| vec3(x, EAVE - 0.04, 0.07 - HALF)).into_iter().chain([vec3(-0.5, EAVE + 0.3, 0.3), vec3(0.15, EAVE + 0.45, -0.2), vec3(0.7, EAVE + 0.3, 0.4)]);
    for top in lamps {
        let (cord, size) = (dice.range(0.06, 0.34), dice.range(0.7, 1.0));
        hang(kit, Prop::RattanLamp, top - Vec3::Y * cord, dice.range(0.0, TAU), size);
        if kit.near() {
            kit.little().tube(&[top, top - Vec3::Y * cord], &[0.004], 4, WOOD);
        }
    }
}

/// Puts a prop where nobody runs into it: on a table, a board or a wall, with the middle of its foot at `place`.
fn set(kit: &mut Kit<'_>, prop: Prop, place: Vec3, turn: f32, size: f32) {
    kit.lies(prop, place, turn, 0.0, size, SHADE);
}

/// Hangs a prop by its top.
fn hang(kit: &mut Kit<'_>, prop: Prop, hook: Vec3, turn: f32, size: f32) {
    set(kit, prop, hook - Vec3::Y * prop.size().y * size, turn, size);
}

/// A bulb on its cable, which hangs from the frame below the roof.
fn bulb(kit: &mut Kit<'_>, top: Vec3) {
    if kit.near() {
        let mut kit = kit.little();
        kit.tube(&[top, top - Vec3::Y * 0.6], &[0.004], 4, WOOD);
        kit.lathe(top - Vec3::Y * 0.73, &[(0.0, 0.0), (0.045, 0.03), (0.045, 0.075), (0.02, 0.13)], 10, BULB);
    }
}

/// A table below a cloth that reaches the floor: two corners of it, and how high it is.
fn table(kit: &mut Kit<'_>, [low, high]: [Vec2; 2], tall: f32, cloth: Paint) {
    kit.solid(vec3(low.x, 0.0, low.y), vec3(high.x, tall, high.y), true);
    if kit.sees(0.7) {
        kit.block_shaded(vec3(low.x, 0.0, low.y), vec3(high.x, tall, high.y), cloth, [0.5, 0.9], false);
    }
}

/// White boards on posts along a wall, which is where z is 0 in this frame: they run along x for `long` metres at
/// these heights, and reach `deep` into the stall.
fn shelves(kit: &mut Kit<'_>, long: f32, deep: f32, heights: &[f32]) {
    let top = heights.last().copied().unwrap_or(0.0);
    kit.solid(vec3(0.0, 0.0, -deep), vec3(long, top + 0.3, 0.0), true);
    if !kit.sees(0.8) {
        return;
    }
    for &high in heights {
        kit.block_shaded(vec3(0.0, high - 0.02, -deep), vec3(long, high, 0.0), WHITE, [0.6, 0.85], true);
    }
    if kit.near() {
        let mut kit = kit.little();
        for x in [0.02, long - 0.02] {
            for z in [-deep + 0.02, -0.02] {
                kit.tube(&[vec3(x, 0.0, z), vec3(x, top, z)], &[0.014], 6, WHITE);
            }
        }
    }
}

/// A bowl of dark wood.
fn bowl_at(kit: &mut Kit<'_>, foot: Vec3) {
    kit.lathe(foot, &[(0.035, 0.0), (0.09, 0.03), (0.112, 0.07), (0.1, 0.07), (0.0, 0.045)], 10, WOOD);
}
