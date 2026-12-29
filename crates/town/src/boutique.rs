//! Shops for clothes. Four chains have them, and each has a house of its own: see the files in boutique/. What they
//! share is here: what hangs, lies and stands in all of them, each time in other materials and colours.
//!
//! x runs to the right as seen from the street, y up from the floor, and z from the front into the shop.

mod arigon;
mod nirwana;
mod sixty;
mod trigger;

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use crate::dice::Dice;
use crate::lamplit::{Stands, walls_of};
use crate::leaf::{Door, Make};
use crate::lettering::Hand;
use crate::mesh::{Detail, Kit, Paint, floor, look, room};
use crate::props::Dye;
use crate::store::{GLASS, yard};
use crate::{Lot, Prop};

/// The chains that sell clothes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Brand {
    SixtySecond,
    Arigon,
    Trigger,
    NirwanaCulture,
}

impl Brand {
    pub const ALL: [Self; 4] = [Self::SixtySecond, Self::Arigon, Self::Trigger, Self::NirwanaCulture];

    pub fn name(self) -> &'static str {
        match self {
            Self::SixtySecond => "60second",
            Self::Arigon => "Arigon",
            Self::Trigger => "Trigger",
            Self::NirwanaCulture => "Nirwana Culture",
        }
    }

    /// The colour of its board, and that of what is written on it.
    pub fn colours(self) -> [[u8; 3]; 2] {
        match self {
            Self::SixtySecond => [[204, 22, 30], [255, 255, 255]],
            Self::Arigon => [[62, 68, 54], [238, 230, 210]],
            Self::Trigger => [[246, 190, 22], [18, 18, 20]],
            Self::NirwanaCulture => [[12, 82, 86], [242, 202, 116]],
        }
    }

    /// Whose shop stands there. They take turns: see layout.rs.
    fn of(lot: &Lot) -> Self {
        Self::ALL[lot.hand as usize % Self::ALL.len()]
    }
}

/// The floor of a shop lies so much above its yard, and its walls are so thick.
const STEP: f32 = 0.15;
const THICK: f32 = 0.15;
/// How far rails and shelves reach into the room, and how high the bar of a rail is.
const RAIL: f32 = 0.62;
const SHELF: f32 = 0.38;
const BAR: f32 = 1.76;

const MIRROR: Paint = Paint::new(look::PAINT, [214, 221, 224]).aged(0.0).with([250, 0, 0]);
/// A lamp in a room, which is on all day, and what shines outside once it gets dark.
const BULB: Paint = Paint::new(look::LAMP, [255, 246, 228]).with([1, 0, 0]);
const LIT: Paint = Paint::new(look::LAMP, [255, 250, 240]);

const fn cloth(colour: [u8; 3]) -> Paint {
    Paint::new(look::CLOTH, colour).aged(0.08)
}

/// A smooth colour with so much gloss.
const fn enamel(colour: [u8; 3], gloss: u8) -> Paint {
    Paint::new(look::PAINT, colour).aged(0.06).with([gloss, 0, 0])
}

/// The land around a shop: half of its width, and how far away the street is.
#[derive(Clone, Copy)]
struct Plot {
    half: f32,
    front: f32,
}

pub fn boutique(kit: &mut Kit<'_>, lot: &Lot) {
    let brand = Brand::of(lot);
    let (deep, paving) = match brand {
        Brand::SixtySecond => (sixty::DEEP, Paint::new(look::PAVERS, [118, 118, 120]).aged(0.35)),
        Brand::Arigon => (arigon::DEEP, Paint::new(look::PAVERS, [138, 131, 117]).aged(0.4)),
        Brand::Trigger => (trigger::DEEP, Paint::new(look::CONCRETE, [118, 118, 116]).aged(0.6)),
        Brand::NirwanaCulture => (nirwana::DEEP, Paint::new(look::PAVERS, [138, 120, 99]).aged(0.5)),
    };
    yard(kit, lot, paving);
    let plot = Plot { half: 0.5 * lot.width, front: (lot.depth - deep - 0.5).clamp(3.6, 8.5) };
    let mut kit = kit.at(vec3(0.0, STEP, plot.front), 0.0);
    for bay in 0..4 {
        kit.bay(vec3(4.4 - 0.9 * bay as f32, -STEP, -2.85));
    }
    let build = match brand {
        Brand::SixtySecond => sixty::shop,
        Brand::Arigon => arigon::shop,
        Brand::Trigger => trigger::shop,
        Brand::NirwanaCulture => nirwana::shop,
    };
    kit.chain(brand);
    build(&mut kit, plot, &Dice::new(lot.seed).fork(83));
}

/// What shines on the yard once it is dark, and on those who come in. The room itself is lit without them: see rooms.wgsl.
fn lamps(kit: &mut Kit<'_>, outside: [Vec3; 2], tint: Vec3, inside: [Vec3; 3]) {
    for place in outside {
        kit.lamp(place, tint * 5.0, 8.0);
    }
    for place in inside {
        kit.glows(Lamp { starts: Lamp::STEADY, haze: 0.0, ..Lamp::new(place, vec3(1.0, 0.95, 0.87) * 6.5, 6.5) });
    }
}

/// The room of a shop, open towards the street: half of its width, how deep it is, and how high its ceiling is.
struct Room {
    half: f32,
    deep: f32,
    high: f32,
}

impl Room {
    /// Its walls from outside, up to that height, and all of it as something that nobody gets through.
    fn stands(&self, kit: &mut Kit<'_>, high: f32, paint: Paint) {
        let (half, deep, low) = (self.half + THICK, self.deep + THICK, -STEP - 0.3);
        let around = [vec2(half, 0.0), vec2(half, deep), vec2(-half, deep), vec2(-half, 0.0)];
        for pair in around.windows(2) {
            kit.upright(pair[0], pair[1], low, high, [0.75, 1.0], paint);
        }
        for (low, high) in [
            (vec3(-half, low, 0.0), vec3(-self.half, high, deep)),
            (vec3(self.half, low, 0.0), vec3(half, high, deep)),
            (vec3(-half, low, self.deep), vec3(half, high, deep)),
            (vec3(-half, self.high, 0.0), vec3(half, high, deep)),
        ] {
            kit.solid(low, high, false);
        }
    }

    /// The same from within: its floor, and its walls on the left, at the back and on the right, with a strip along
    /// their feet. It gets darker around all that `things` puts into it.
    fn within(&self, kit: &mut Kit<'_>, floor: Paint, walls: [Paint; 3], foot: Option<Paint>, things: impl Fn(&mut Kit<'_>)) {
        let stands = kit.standing(|kit| {
            kit.furnished(|kit| {
                if kit.detail < Detail::Far {
                    things(&mut kit.indoors());
                }
            });
        });
        let stands: Vec<Stands> = stands.iter().map(|(low, high)| Stands::new([low.x, low.z, high.x, high.z], high.y)).collect();
        let area = [-self.half, 0.0, self.half, self.deep];
        kit.lit_floor(area, 0.0, &[&stands[..], &walls_of(area, self.high)].concat(), floor);
        let around = [vec2(-self.half, 0.0), vec2(-self.half, self.deep), vec2(self.half, self.deep), vec2(self.half, 0.0)];
        for (pair, paint) in around.windows(2).zip(walls) {
            let (pair, up) = ([pair[0], pair[1]], [0.0, self.high]);
            kit.lit_wall(pair, up, up, &stands, paint);
            if let Some(foot) = foot {
                kit.skirting(pair, 0.0, 0.1, foot);
            }
        }
    }
}

/// From afar nobody builds what is in a shop, but one has to know there as well where its clothes are.
fn clothes_of(kit: &mut Kit<'_>, things: impl FnOnce(&mut Kit<'_>)) {
    if kit.detail >= Detail::Far {
        let told = kit.told_of(things);
        kit.mesh.facts.clothes.extend(told.clothes);
    }
}

/// The raised way in front of a shop: half of its width, and how deep it is.
fn doorstep(kit: &mut Kit<'_>, half: f32, deep: f32, top: Paint, edge: Paint) {
    kit.level([-half, -deep, half, 0.0], 0.0, 0.8, top);
    for (from, to) in [(vec2(-half, 0.0), vec2(-half, -deep)), (vec2(-half, -deep), vec2(half, -deep)), (vec2(half, -deep), vec2(half, 0.0))] {
        kit.upright(from, to, -STEP - 0.05, 0.0, [0.7, 0.9], edge);
    }
}

/// Glass along the front, between two places and two heights, with a post after each of so many panes.
fn glazing(kit: &mut Kit<'_>, [from, to]: [f32; 2], [low, high]: [f32; 2], panes: usize, frame: Paint) {
    kit.solid(vec3(from, low, -0.05), vec3(to, high, 0.1), true);
    if kit.detail == Detail::Far {
        return;
    }
    kit.pane(vec2(from, 0.0), vec2(to, 0.0), low, high, 0.75, GLASS);
    let mut kit = kit.little();
    for y in [low, high - 0.05] {
        kit.block_shaded(vec3(from, y, -0.04), vec3(to, y + 0.05, 0.04), frame, [0.65, 0.75], true);
    }
    for post in 0..=panes {
        let x = from + (to - from) * post as f32 / panes as f32;
        kit.block_shaded(vec3(x - 0.025, low, -0.04), vec3(x + 0.025, high, 0.04), frame, [0.7, 0.6], false);
    }
}

/// What the things in a shop are made of, and what its clothes look like: tops, and what is worn below them.
struct Ware {
    /// What is printed on some of its tops.
    print: &'static str,
    board: Paint,
    /// Its bars, and how thick they are.
    bar: Paint,
    thick: f32,
    tops: &'static [Paint],
    below: &'static [Paint],
}

/// What hangs on a hanger.
#[derive(Clone, Copy, PartialEq)]
enum Hung {
    Shirt,
    Shorts,
    Trousers,
}

/// Cloth that goes all the way around something while `u` goes from 0 to 1, and down while `v` does.
fn draped(kit: &mut Kit<'_>, [around, down]: [usize; 2], at: &dyn Fn(f32, f32) -> Vec3, light: &dyn Fn(Vec3) -> f32, paint: Paint) {
    const NEAR: f32 = 0.02;
    let mut corners = Vec::with_capacity((around + 1) * (down + 1));
    for (row, column) in (0..=down).flat_map(|row| (0..=around).map(move |it| (row, it))) {
        let (u, v) = (column as f32 / around as f32, row as f32 / down as f32);
        let place = at(u, v);
        let onwards = at(u, (v + NEAR).min(1.0)) - at(u, (v - NEAR).max(0.0));
        let normal = (at(u + NEAR, v) - at(u - NEAR, v)).cross(onwards).normalize_or(Vec3::NEG_Z);
        corners.push(kit.corner(place, normal, vec2(place.x, -place.y), light(place), paint));
    }
    for (row, column) in (0..down).flat_map(|row| (0..around).map(move |it| (row, it))) {
        let first = row * (around + 1) + column;
        let [a, b, c, d] = [first, first + 1, first + around + 2, first + around + 1].map(|it| corners[it]);
        kit.triangle([a, b, c]);
        kit.triangle([a, c, d]);
    }
}

/// How something hangs: which of its folds are where, whether one sees it from the front, and how much light there is
/// at each place of it.
struct Way<'a> {
    folds: f32,
    front: bool,
    light: &'a dyn Fn(Vec3) -> f32,
}

/// Something on a hanger, whose neck or waist is at the origin of this frame, and which shows its front along -z. Its
/// weight gives it folds.
fn hung(kit: &mut Kit<'_>, what: Hung, paint: Paint, way: &Way<'_>) {
    let [around, down] = if way.front { [20, 6] } else { [12, 3] };
    let circle = |u: f32| (u * TAU).sin_cos();
    if what == Hung::Shirt {
        let body = |u: f32, v: f32| {
            let (sin, cos) = circle(u);
            let x = -(0.190 + 0.016 * v) * cos;
            // Its shoulders lie on the hanger, and its neck is open, further down in front.
            let shoulder = -0.052 * ((x.abs() - 0.07) / 0.12).clamp(0.0, 1.0);
            let neck = (1.0 - (x / 0.078).powi(2)).max(0.0).sqrt() * if sin > 0.0 { 0.072 } else { 0.022 };
            let folds = 0.011 * v.sqrt() * (41.0 * x + way.folds).sin();
            let thick = 0.008 + 0.016 * (2.5 * v).min(1.0);
            vec3(x, (shoulder - neck) * (1.0 - v) - 0.70 * v, folds - thick * sin)
        };
        draped(kit, [around, down], &body, way.light, paint);
        for side in [-1.0f32, 1.0] {
            let sleeve = |u: f32, v: f32| {
                let (sin, cos) = circle(u);
                let outer = vec2(0.184, -0.047).lerp(vec2(0.276, -0.246), v);
                let inner = vec2(0.190, -0.168).lerp(vec2(0.206, -0.286), v);
                let at = 0.5 * (outer + inner) - 0.5 * (outer - inner) * cos;
                // Flat at its hem, and with a fold or two of its own.
                let folds = v * (0.007 * (way.folds + side).sin() + 0.006 * (3.1 * cos + 2.0 * way.folds).sin());
                at.extend(folds - (0.011 + 0.010 * v * (1.0 - v) - 0.003 * v) * sin)
            };
            let light = |it: Vec3| (way.light)(vec3(side * it.x, it.y, it.z));
            draped(&mut kit.facing(side), [2 * around / 3, 2], &sleeve, &light, paint.shaded(0.97));
        }
        return;
    }
    // Both legs, each from the waist down.
    let (long, crotch, inner, outer) = if what == Hung::Shorts { (0.46, 0.22, 0.035, 0.238) } else { (0.95, 0.24, 0.078, 0.200) };
    for side in [-1.0f32, 1.0] {
        let leg = |u: f32, v: f32| {
            let (sin, cos) = circle(u);
            let from = inner * ((long * v - crotch) / (long - crotch)).clamp(0.0, 1.0);
            let to = 0.178 + (outer - 0.178) * v;
            let x = 0.5 * (from + to) - 0.5 * (to - from) * cos;
            let folds = 0.008 * v.sqrt() * (47.0 * x + way.folds + side).sin();
            vec3(x, -long * v, folds - (0.013 + 0.015 * (3.0 * v).min(1.0)) * sin)
        };
        let light = |it: Vec3| (way.light)(vec3(side * it.x, it.y, it.z));
        draped(&mut kit.facing(side), [2 * around / 3, down + 1], &leg, &light, paint);
        // The waistband, which is sewn on.
        let band = |u: f32, v: f32| {
            let (sin, cos) = circle(u);
            vec3(0.090 - 0.091 * cos, 0.006 - 0.044 * v, -0.0165 * sin)
        };
        draped(&mut kit.facing(side), [8, 1], &band, &light, paint.shaded(0.84));
    }
}

/// How high the bar is over the neck or the waist of what hangs on it.
const HOOK: f32 = 0.055;

/// A hanger, whose hook goes over a bar that is so thick. What is worn below the waist is held by two clips.
fn hanger(kit: &mut Kit<'_>, thick: f32, what: Hung) {
    let (steel, wood) = (enamel([168, 170, 174], 170), Paint::new(look::WOOD, [150, 108, 70]).aged(0.1));
    let round = thick + 0.004;
    let bar = HOOK + thick;
    let line = [vec3(0.0, -0.02, 0.0), vec3(0.0, bar - round - 0.012, 0.0), vec3(round, bar, 0.0), vec3(0.0, bar + round, 0.0), vec3(-round, bar, 0.0)];
    kit.tube(&line, &[0.0022], 3, steel);
    if what == Hung::Shirt {
        return kit.beam(vec3(-0.085, -0.022, 0.0), vec3(0.085, -0.022, 0.0), 0.012, 0.026, wood);
    }
    kit.beam(vec3(-0.15, 0.008, 0.0), vec3(0.15, 0.008, 0.0), 0.005, 0.005, steel);
    for x in [-0.125, 0.125] {
        kit.block(vec3(x - 0.012, -0.028, -0.018), vec3(x + 0.012, 0.012, 0.018), steel);
    }
}

/// Folded clothes, so many packs of three on top of each other, with their folded edges towards -z.
fn folded(kit: &mut Kit<'_>, at: Vec3, packs: usize, what: Hung, paint: Paint, light: f32, dice: &mut Dice) {
    let prop = match (what, paint.extra[0]) {
        (Hung::Shorts | Hung::Trousers, _) => Prop::FoldedJeans,
        (_, 4) => Prop::FoldedStripes,
        (_, 3) => Prop::FoldedBatik,
        _ => Prop::FoldedShirts,
    };
    let (size, mut own) = (prop.size(), dice.fork(5));
    dice.next();
    if !kit.near() {
        let half = 0.5 * size;
        return kit.block_shaded(at - vec3(half.x, 0.0, half.z), at + vec3(half.x, size.y * packs as f32, half.z), paint, [0.55, 0.85], false);
    }
    for pack in 0..packs {
        let place = at + vec3(own.range(-0.008, 0.008), size.y * pack as f32, own.range(-0.008, 0.008));
        // What has a pattern keeps its own colours.
        let dye = matches!(prop, Prop::FoldedShirts | Prop::FoldedJeans).then_some(Dye::Colour(paint.colour));
        kit.prop_there(prop, place, PI + own.range(-0.05, 0.05), -light * (0.86 + 0.14 * pack as f32 / packs as f32), dye);
    }
}

/// Clothes on hangers along a bar, whose left end is the origin of this frame. If it is at a wall, that is where z is
/// larger, and only their edges on the other side get much light.
fn hangers(kit: &mut Kit<'_>, long: f32, kinds: &[Hung], ware: &Ware, walled: bool, dice: &mut Dice) {
    const APART: f32 = 0.052;
    let light = |it: Vec3| {
        let out = if walled { (0.5 + it.x / 0.48).clamp(0.0, 1.0) } else { (it.x.abs() / 0.23).min(1.0) };
        let above = 0.16 * (it.y / 0.07).exp() * if walled { out } else { 1.0 };
        ((0.27 + 0.60 * out * out + above) * (1.0 + 0.14 * it.y)).min(0.95)
    };
    let mut x = 0.1;
    while x < long - 0.12 {
        let what = dice.pick(kinds);
        let paint = dice.pick(if what == Hung::Shirt { ware.tops } else { ware.below });
        let count = (dice.below(5) + 5).min(((long - 0.08 - x) / APART) as usize).max(1);
        let mut own = dice.fork(3);
        dice.next();
        let end = x + APART * count as f32;
        if kit.near() {
            for index in 0..count {
                let x = x + APART * index as f32 + own.range(-0.006, 0.006);
                let mut kit = kit.at(vec3(x, -HOOK - ware.thick, 0.0), FRAC_PI_2 + own.range(-0.13, 0.13));
                hanger(&mut kit, ware.thick, what);
                let way = Way { folds: own.range(0.0, TAU), front: false, light: &light };
                // They come in several sizes.
                hung(&mut kit.sized(own.range(0.93, 1.05)), what, paint.shaded(own.range(0.93, 1.04)), &way);
            }
        } else {
            let foot = match what {
                Hung::Shirt => -0.76,
                Hung::Shorts => -0.52,
                Hung::Trousers => -1.0,
            };
            kit.block_shaded(vec3(x - 0.02, foot, -0.2), vec3(end - 0.03, -0.08, 0.2), paint, [0.45, 0.7], false);
        }
        x = end + dice.range(0.05, 0.12);
    }
}

/// A rail along a wall with a board over it. In this frame x runs along the wall for `long` metres, and -z points into
/// the room.
fn rail(kit: &mut Kit<'_>, long: f32, kinds: &[Hung], ware: &Ware, dice: &mut Dice) {
    let z = -0.5 * RAIL;
    kit.clothes(vec3(0.0, 0.0, -RAIL), vec3(long, 2.1, 0.0));
    kit.block_shaded(vec3(0.0, 2.0, -SHELF), vec3(long, 2.04, 0.0), ware.board, [0.55, 0.85], true);
    kit.tube(&[vec3(0.0, BAR, z), vec3(long, BAR, z)], &[ware.thick], 8, ware.bar);
    let mut kit = kit.little();
    let posts = (long / 1.6).ceil();
    for post in 0..=posts as usize {
        let x = 0.03 + (long - 0.06) * post as f32 / posts;
        kit.tube(&[vec3(x, BAR, z), vec3(x, BAR, 0.0)], &[0.8 * ware.thick], 6, ware.bar);
        // Where it is screwed to the wall.
        kit.block_shaded(vec3(x - 0.035, BAR - 0.05, -0.012), vec3(x + 0.035, BAR + 0.05, 0.0), ware.bar, [0.4, 0.6], true);
    }
    let mut x = 0.24;
    while x < long - 0.2 {
        let (packs, paint) = (dice.below(2) + 1, dice.pick(ware.tops));
        folded(&mut kit, vec3(x, 2.04, -0.19), packs, Hung::Shirt, paint, 0.86, dice);
        x += dice.range(0.33, 0.62);
    }
    hangers(&mut kit.at(vec3(0.0, BAR, z), 0.0), long, kinds, ware, true, dice);
}

/// A rail with clothes that belong to no chain, for a small shop, in the frame of a wall.
pub(crate) fn everyday(kit: &mut Kit<'_>, long: f32, dice: &mut Dice) {
    const TOPS: [Paint; 10] = [
        cloth([228, 226, 218]),
        cloth([40, 44, 54]),
        cloth([168, 44, 48]),
        cloth([58, 98, 142]),
        cloth([206, 176, 112]),
        cloth([88, 122, 92]),
        cloth([214, 122, 66]),
        cloth([146, 96, 134]),
        cloth([120, 52, 38]).with([3, 0, 0]),
        cloth([22, 74, 92]).with([3, 0, 0]),
    ];
    const BELOW: [Paint; 4] = [cloth([52, 68, 98]), cloth([34, 36, 42]), cloth([150, 132, 102]), cloth([96, 104, 88])];
    let (bar, board) = dice.pick(&[(enamel([188, 191, 194], 170), Paint::new(look::WOOD, [172, 132, 90]).aged(0.2)), (enamel([44, 46, 50], 80), enamel([232, 232, 228], 60))]);
    let ware = Ware { print: "", board, bar, thick: 0.014, tops: &TOPS, below: &BELOW };
    rail(kit, long, dice.pick(&[&[Hung::Shirt][..], &[Hung::Shirt, Hung::Shorts], &[Hung::Shirt, Hung::Trousers]]), &ware, dice);
}

/// A rack that stands in the room, around the origin of this frame, with its bar along x.
fn rack(kit: &mut Kit<'_>, long: f32, kinds: &[Hung], ware: &Ware, dice: &mut Dice) {
    const HIGH: f32 = 1.42;
    let half = 0.5 * long;
    kit.clothes(vec3(-half, 0.0, -0.28), vec3(half, HIGH, 0.28));
    let mut kit = kit.little();
    kit.tube(&[vec3(-half, HIGH, 0.0), vec3(half, HIGH, 0.0)], &[ware.thick], 8, ware.bar);
    for x in [-half, half] {
        kit.tube(&[vec3(x, 0.02, 0.0), vec3(x, HIGH, 0.0)], &[ware.thick], 8, ware.bar);
        kit.tube(&[vec3(x, 0.02, -0.28), vec3(x, 0.02, 0.28)], &[ware.thick], 8, ware.bar);
    }
    hangers(&mut kit.at(vec3(-half, HIGH, 0.0), 0.0), long, kinds, ware, false, dice);
}

/// Tops on a wall that show their fronts, with their shoulders at the height of this frame's origin. Every other one
/// has something printed on it.
fn shown(kit: &mut Kit<'_>, long: f32, ware: &Ware, dice: &mut Dice) {
    let count = (long / 0.9) as usize;
    for index in 0..count {
        let x = long * (index as f32 + 0.5) / count as f32;
        let (paint, folds) = (dice.pick(ware.tops), dice.range(0.0, TAU));
        let mut kit = kit.little();
        let mut kit = kit.at(vec3(x, 0.0, -0.07), 0.0);
        // Upon a pin in the wall, which throws a soft shadow to its foot.
        let light = |it: Vec3| 0.92 + 0.12 * it.y - 0.5 * it.z.max(0.0) / 0.03;
        hung(&mut kit, Hung::Shirt, paint, &Way { folds, front: true, light: &light });
        if !kit.near() {
            continue;
        }
        hanger(&mut kit, 0.006, Hung::Shirt);
        kit.beam(vec3(0.0, HOOK + 0.006, -0.02), vec3(0.0, HOOK + 0.006, 0.07), 0.01, 0.01, ware.bar);
        if index % 2 == 0 && paint.extra[0] == 0 {
            let bright = paint.colour.iter().map(|it| u32::from(*it)).sum::<u32>() > 420;
            let ink = if bright { cloth([34, 35, 38]) } else { cloth([232, 230, 222]) };
            kit.centred(Hand::Heavy, ware.print, [0.10, 0.24], &|it| vec3(it.x, it.y - 0.30, -0.036), Vec3::NEG_Z, ink);
        }
    }
}

/// Boards along a wall, with shoes below and folded clothes above, in the frame of a rail.
fn shelves(kit: &mut Kit<'_>, long: f32, ware: &Ware, dice: &mut Dice) {
    const HIGH: f32 = 2.05;
    kit.clothes(vec3(0.0, 0.0, -SHELF), vec3(long, 2.1, 0.0));
    let fields = (long / 1.5).ceil();
    for side in 0..=fields as usize {
        let x = (long - 0.04) * side as f32 / fields;
        kit.block_shaded(vec3(x, 0.0, -SHELF), vec3(x + 0.04, HIGH + 0.01, 0.0), ware.board.shaded(0.95), [0.45, 0.8], false);
    }
    let tops = [0.15, 0.47, 0.79, 1.21, 1.63, HIGH];
    kit.boards([long, SHELF - 0.01, HIGH], &tops, 0.03, [ware.board, ware.board.shaded(0.9)]);
    let mut kit = kit.little();
    for (row, y) in tops.into_iter().enumerate() {
        let light = 0.70 + 0.25 * y / HIGH;
        let mut x = 0.22;
        while x < long - 0.2 {
            let at = vec3(x, y, -0.2);
            if row < 3 {
                let turn = dice.range(-0.08, 0.08);
                pair(&mut kit, at, turn, light, dice);
                x += dice.range(0.27, 0.33);
            } else {
                let what = if dice.chance(0.3) { Hung::Trousers } else { Hung::Shirt };
                let paint = dice.pick(if what == Hung::Shirt { ware.tops } else { ware.below });
                let packs = dice.below(if row == 5 { 2 } else { 3 }) + 1;
                folded(&mut kit, at, packs, what, paint, light, dice);
                x += dice.range(0.30, 0.37);
            }
        }
    }
}

/// Two shoes of one kind beside each other, whose tips point along -z.
fn pair(kit: &mut Kit<'_>, at: Vec3, turn: f32, light: f32, dice: &mut Dice) {
    let prop = dice.pick(&[Prop::Sneakers, Prop::Sneakers, Prop::SneakersBlack, Prop::SneakersNavy, Prop::SneakersOlive]);
    if kit.near() {
        return kit.prop_shaded(prop, at, PI + turn, -light);
    }
    let paint = if prop == Prop::Sneakers { [226, 224, 218] } else { [62, 64, 70] };
    kit.block_shaded(at - vec3(0.1, 0.0, 0.13), at + vec3(0.1, 0.09, 0.13), enamel(paint, 30), [0.5, 0.8], false);
}

/// A shoe on its sole, whose tip points along -z.
fn shoe(kit: &mut Kit<'_>, paint: [u8; 3], sole: [u8; 3]) {
    kit.block(vec3(-0.044, 0.0, -0.14), vec3(0.044, 0.024, 0.14), enamel(sole, 60));
    let upper = |u: f32, v: f32| {
        let (angle, along) = (PI * u, 2.0 * v - 1.0);
        let wide = 0.043 * (1.0 - along.powi(6)).max(0.0).sqrt();
        let high = (0.045 + 0.05 * (0.5 + 0.5 * along)) * (1.0 - along.powi(8)).max(0.0).sqrt();
        vec3(wide * angle.cos(), 0.022 + high * angle.sin(), 0.138 * along)
    };
    kit.surface([7, 9], vec2(0.12, 0.28), &upper, &|it| vec3(it.x, it.y - 0.03, 0.15 * it.z), 0.85, enamel(paint, 60));
}

/// A table with folded clothes on it: how far it reaches from the origin of this frame, and how high it is.
fn table(kit: &mut Kit<'_>, half: Vec3, ware: &Ware, dice: &mut Dice) {
    let top = half.y;
    kit.clothes(vec3(-half.x, 0.0, -half.z), half);
    kit.block_shaded(vec3(-half.x, top - 0.04, -half.z), half, ware.board, [0.6, 0.9], true);
    kit.block_shaded(vec3(-half.x, 0.26, -half.z), vec3(half.x, 0.29, half.z), ware.board.shaded(0.8), [0.3, 0.5], true);
    let mut kit = kit.little();
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let foot = vec3(x * (half.x - 0.03), 0.0, z * (half.z - 0.03));
        kit.beam(foot, foot + Vec3::Y * (top - 0.04), 0.04, 0.04, ware.bar);
    }
    let across = (2.0 * half.x / 0.36) as usize;
    for (index, side) in (0..across).flat_map(|it| [(it, -1.0), (it, 1.0f32)]) {
        let x = half.x * ((2 * index + 1) as f32 / across as f32 - 1.0);
        let (packs, paint) = (dice.below(2) + 1, dice.pick(ware.tops));
        // Both rows show their folds to whoever stands on their side.
        let mut kit = kit.at(vec3(x, top, side * (half.z - 0.2)), if side < 0.0 { 0.0 } else { PI });
        folded(&mut kit, Vec3::ZERO, packs, Hung::Shirt, paint, 0.9, dice);
    }
}

/// A tall mirror at a wall, which is at 0 along z in this frame. -z points into the room.
fn mirror(kit: &mut Kit<'_>, frame: Paint) {
    kit.block_shaded(vec3(-0.33, 0.05, -0.05), vec3(0.33, 2.15, 0.0), frame, [0.7, 0.8], true);
    kit.upright(vec2(-0.28, -0.055), vec2(0.28, -0.055), 0.10, 2.10, [0.8, 0.9], MIRROR);
}

/// A cabin in which one changes, in the frame of a mirror: from there on it reaches to the right and into the room. It
/// has a wall on its left, and a curtain in front.
fn cabin(kit: &mut Kit<'_>, [wide, deep]: [f32; 2], wall: Paint, curtain: Paint, bar: Paint) {
    kit.solid(vec3(-0.04, 0.0, -deep - 0.08), vec3(wide, 2.35, 0.0), false);
    kit.block_shaded(vec3(-0.04, 0.0, -deep), vec3(0.0, 2.35, 0.0), wall, [0.6, 0.8], false);
    kit.tube(&[vec3(-0.04, 2.3, -deep), vec3(wide, 2.3, -deep)], &[0.014], 8, bar);
    let folds = |u: f32, v: f32| vec3(wide * u, 2.28 - 2.2 * v, -deep - 0.012 + (0.03 + 0.02 * v) * (u * TAU * (5.5 * wide).round()).sin());
    let parts = (43.0 * wide) as usize;
    kit.surface([parts, 2], vec2(wide, 2.2), &folds, &|_| Vec3::NEG_Z, 0.8, curtain);
}

/// Somebody made for a shop window, without a face, who looks along -z and has these on.
fn dummy(kit: &mut Kit<'_>, skin: Paint, top: Paint, (below, legs): (Hung, Paint)) {
    // From below: how high, half as wide and half as deep, and how far back.
    const BODY: [[f32; 4]; 5] = [[1.36, 0.150, 0.095, 0.0], [1.46, 0.110, 0.070, 0.0], [1.51, 0.056, 0.056, 0.006], [1.62, 0.050, 0.053, 0.0], [1.63, 0.0, 0.0, 0.0]];
    const SHIRT: [[f32; 4]; 7] = [
        [0.80, 0.186, 0.134, 0.0],
        [0.98, 0.180, 0.130, 0.0],
        [1.14, 0.172, 0.124, 0.0],
        [1.30, 0.190, 0.134, -0.008],
        [1.41, 0.182, 0.112, 0.0],
        [1.475, 0.108, 0.080, 0.004],
        [1.485, 0.068, 0.066, 0.004],
    ];
    const HIPS: [[f32; 4]; 3] = [[0.76, 0.150, 0.110, 0.0], [0.86, 0.176, 0.126, 0.0], [1.02, 0.166, 0.120, 0.0]];
    kit.solid(vec3(-0.24, 0.0, -0.2), vec3(0.24, 1.8, 0.2), true);
    let mut kit = kit.little();
    let round = kit.sides(18);
    let mut wound = |rows: &[[f32; 4]], paint: Paint| {
        let last = rows.len() - 1;
        let at = |u: f32, v: f32| {
            let row = v * last as f32;
            let (one, share) = ((row as usize).min(last - 1), row - (row as usize).min(last - 1) as f32);
            let [y, wide, deep, back] = std::array::from_fn(|it| rows[one][it] + share * (rows[one + 1][it] - rows[one][it]));
            let way = Vec2::from_angle(u * TAU);
            vec3(way.x * wide, y, way.y * deep + back)
        };
        kit.surface([round, last], vec2(1.0, rows[last][0] - rows[0][0]), &at, &|it| it.with_y(0.0), 0.85, paint);
    };
    wound(&HIPS, legs);
    wound(&BODY, skin);
    wound(&SHIRT, top);
    kit.lathe(Vec3::ZERO, &[(0.23, 0.0), (0.23, 0.012), (0.0, 0.013)], 24, enamel([96, 98, 100], 150));
    kit.lathe(Vec3::Y * 1.60, &[(0.0, 0.0), (0.050, 0.016), (0.074, 0.07), (0.080, 0.13), (0.070, 0.19), (0.040, 0.23), (0.0, 0.243)], round, skin);
    let sides = kit.sides(12);
    for side in [-1.0, 1.0] {
        let at = |x: f32, y: f32, z: f32| vec3(side * x, y, z);
        kit.tube(&[at(0.150, 1.415, 0.0), at(0.225, 1.31, 0.0), at(0.262, 1.17, 0.0)], &[0.060, 0.070, 0.076], sides, top);
        kit.tube(&[at(0.225, 1.31, 0.0), at(0.268, 1.13, 0.01), at(0.285, 0.91, -0.05), at(0.283, 0.84, -0.07), at(0.278, 0.76, -0.085)], &[0.046, 0.039, 0.026, 0.034, 0.010], sides, skin);
        let (knee, ankle) = (at(0.100, 0.49, -0.012), at(0.108, 0.07, 0.03));
        kit.tube(&[at(0.092, 0.80, 0.0), knee, ankle], &[0.075, 0.054, 0.036], sides, skin);
        match below {
            Hung::Trousers => kit.tube(&[at(0.088, 0.86, 0.0), at(0.100, 0.49, -0.006), at(0.108, 0.06, 0.02)], &[0.094, 0.080, 0.068], sides, legs),
            _ => kit.tube(&[at(0.088, 0.86, 0.0), at(0.102, 0.53, -0.004)], &[0.096, 0.104], sides, legs),
        }
        shoe(&mut kit.at(at(0.108, 0.013, -0.03), side * 0.12), [44, 44, 46], [232, 230, 224]);
    }
}

/// The cash register on a counter that has whoever works there on its left.
fn till(kit: &mut Kit<'_>, place: Vec3, counter: f32) {
    kit.prop_shaded(Prop::CashRegister, place.with_y(counter), -FRAC_PI_2, -0.9);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inside::ways::Ways;
    use crate::mesh::{Display, Mesh};
    use crate::tests::some_lot;
    use studio_core::BuildingKind;

    fn built(brand: Brand, detail: Detail) -> Mesh {
        let lot = Lot { front: Vec2::ZERO, into: vec2(0.0, 1.0), level: 0.0, street: 0.0, low: 0.0, width: 15.0, depth: 22.0, hand: brand as u32, ..some_lot(BuildingKind::ClothesShop, 1) };
        let mut mesh = Mesh::default();
        boutique(&mut Kit::new(&mut mesh, detail, Vec3::ZERO, lot.into), &lot);
        mesh
    }

    #[test]
    fn one_gets_to_the_counter_and_to_all_clothes() {
        for brand in Brand::ALL {
            let mesh = built(brand, Detail::Far);
            assert_eq!(mesh.facts.chain, Some(brand));
            let flat = |it: Vec3| vec2(it.x, it.z);
            // Seen along z, x runs to the other side than in the world.
            let counter = flat(mesh.facts.register.expect("one can pay")) - vec2(0.85, 0.0);
            let ways = Ways::new(&mesh, [vec2(-7.0, -1.0), vec2(7.0, 21.0)], vec2(0.0, 1.5), 0.28);
            let customers = mesh.facts.customers.iter().map(|it| ("a customer", flat(it.0)));
            for (name, place) in [("the counter", counter)].into_iter().chain(customers) {
                assert!(ways.get_to(place), "{brand:?}: {name} at {place}\n{}", ways.plan());
            }
            assert!(mesh.facts.clothes.len() >= 4, "{brand:?} has only {} rails and tables", mesh.facts.clothes.len());
            for it in &mesh.facts.clothes {
                // Somebody at arm's length from one of its sides.
                let mut around = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)].into_iter().map(|(a, b)| {
                    flat(it.foot) + it.along * a * (it.half.x + 0.5) + it.along.perp() * b * (it.half.y + 0.5)
                });
                assert!(around.any(|place| ways.get_to(place)), "{brand:?}: nobody gets to {it:?}\n{}", ways.plan());
            }
        }
    }

    #[test]
    fn one_knows_from_everywhere_where_the_clothes_are() {
        for brand in Brand::ALL {
            let near = built(brand, Detail::Near).facts.clothes;
            for detail in [Detail::Middle, Detail::Far, Detail::Distant] {
                assert_eq!(built(brand, detail).facts.clothes, near, "{brand:?} at {detail:?}");
            }
        }
    }

    #[test]
    fn the_closest_place_of_a_table_is_on_its_edge() {
        let table = Display { foot: vec3(3.0, 1.0, 5.0), along: Vec2::Y, half: vec2(2.0, 0.5) };
        assert!(table.closest(vec3(9.0, 1.3, 6.0)).distance(vec3(3.5, 1.0, 6.0)) < 1e-5);
        assert!(table.closest(vec3(3.2, 1.3, 1.0)).distance(vec3(3.2, 1.0, 3.0)) < 1e-5);
        assert!(table.closest(vec3(3.1, 1.0, 4.0)).distance(vec3(3.1, 1.0, 4.0)) < 1e-5);
    }

    #[test]
    fn each_chain_has_a_house_of_its_own() {
        let names: Vec<_> = Brand::ALL.iter().map(|it| it.name()).collect();
        assert_eq!(names, ["60second", "Arigon", "Trigger", "Nirwana Culture"]);
        let mut tops: Vec<_> = Brand::ALL.map(|it| (100.0 * built(it, Detail::Distant).bounds().1.y) as i32).to_vec();
        tops.sort_unstable();
        assert!(tops.windows(2).all(|it| it[1] - it[0] > 25), "as high as each other: {tops:?}");
    }
}
