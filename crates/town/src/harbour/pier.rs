//! The pier: a deck of concrete on piles, mended with planks, with lamps, tyres and bollards along
//! it, the ferry on one side, and steps down to the water at its end. The ferry can leave.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;
use studio_core::harbour::{DECK, EDGE, HEAD, HEAD_HALF, PIER, PIER_HALF, deck};

use super::signs::{self, Rule};
use super::things::{ROPE, own};
use super::{BLUE, BULB, CONCRETE, DAMP, GREY_STEEL, TIMBER, WHITE};
use crate::dice::Dice;
use crate::mesh::{Kit, Paint, look};
use crate::props::Prop;

/// Where the first part ends.
const JOINT: f32 = 153.5;
/// The floor from which one reaches the water, at the foot of the steps.
pub(super) const LANDING: f32 = 0.42;
pub(super) const FOOT: [f32; 2] = [204.5, 206.2];
/// One more step in front of it, which the sea wets: how high it lies and how deep it is. Kneeling
/// on it one has one's hands in the water.
pub(super) const WET: [f32; 2] = [0.07, 0.9];
/// How far from the deck its lamps hang.
const LAMP_HIGH: f32 = 3.3;

/// Its first part, with the boats of fishermen in the west.
pub(super) fn root(kit: &mut Kit<'_>) {
    let mut dice = Dice::new(503);
    span(kit, EDGE, JOINT, &mut dice);
    lamp(kit, 126.0, 1.0);
    lamp(kit, 143.0, -1.0);
    // Before one goes out on it, one reads what is forbidden there.
    let post = vec3(PIER - PIER_HALF - 0.9, deck(EDGE), EDGE - 0.75);
    if kit.sees(0.5) {
        kit.post(post, vec3(0.07, 2.35, 0.07), GREY_STEEL);
        for (x, rule) in [(-0.23, Rule::NoSwimming), (0.23, Rule::LifeJacket)] {
            signs::rule(&mut kit.at(post + vec3(x, 1.95, -0.04), 0.0), rule);
        }
    }
    for (x, z, turn) in [(-12.6, 127.5, 0.12), (-13.2, 137.0, -0.08), (-12.8, 146.5, PI + 0.1)] {
        kit.prop(Prop::Jukung, vec3(x, 0.0, z), turn);
        kit.tied(vec3(x, 0.8, z + 3.2 * turn.cos()), edge(-1.0, z + 3.8));
    }
    for z in [122.0, 137.0, 151.0] {
        kit.bollard(edge(1.0, z));
    }
    kit.fish(vec3(-8.8, deck(133.0), 133.0), FRAC_PI_2 + 0.08, &dice);
    kit.nets(vec3(-8.8, deck(139.0), 139.0), vec3(1.0, 0.45, 1.8), [80, 128, 104], &mut dice);
}

/// Where a bollard stands along one side of it.
fn edge(side: f32, z: f32) -> Vec3 {
    vec3(PIER + side * (PIER_HALF - 0.5), deck(z), z)
}

/// Its middle, with the freighter, and the place where the ferry lies.
pub(super) fn middle(kit: &mut Kit<'_>) {
    let mut dice = Dice::new(509);
    span(kit, JOINT, HEAD[0], &mut dice);
    lamp(kit, 160.0, 1.0);
    lamp(kit, 177.0, -1.0);
    kit.prop(Prop::CargoBoat, vec3(-13.0, 0.0, 175.0), PI);
    for (from, to) in [(vec3(-12.0, 2.6, 165.4), edge(-1.0, 162.8)), (vec3(-11.4, 2.2, 184.2), edge(-1.0, 187.2))] {
        kit.tied(from, to);
    }
    kit.coiled(vec3(-5.35, deck(156.3), 156.3), 0.32, ROPE);
    kit.drums(vec3(-8.8, deck(173.0), 173.0), 0.4, [[40, 88, 146], [142, 58, 40], [40, 88, 146]]);
    kit.fish(vec3(-8.9, deck(182.0), 182.0), FRAC_PI_2 - 0.06, &dice);
}

/// How far out the ferry is no longer seen, in metres of its way.
const FAR: f32 = 1100.0;

/// The ferry, tied to the pier, with planks that lead to it. `gone` is how far it has left it: from
/// 0 to 1, when nobody sees it any more. It begins slowly, straight ahead, and then turns east.
pub(super) fn ferry(kit: &mut Kit<'_>, gone: f32) {
    if gone >= 1.0 {
        return;
    }
    if gone <= 0.0 {
        let ferry = |x: f32, y: f32, z: f32| upon(super::FERRY, y) + vec3(x, 0.0, z);
        kit.prop(Prop::Ferry, ferry(0.0, 0.0, 0.0), 0.0);
        for (from, to) in [
            (ferry(-2.45, 1.7, -11.0), edge(1.0, 154.4)),
            (ferry(-2.55, 1.7, -8.8), edge(1.0, 167.6)),
            (ferry(-1.0, 2.3, 10.4), edge(1.0, 181.4)),
        ] {
            kit.tied(from, to);
        }
        return gangway(kit);
    }
    let way = FAR * gone.powf(1.8);
    let turn = |way: f32| ((way - 70.0) / 330.0).clamp(0.0, 1.25);
    const STEPS: usize = 32;
    let step = way / STEPS as f32;
    let at = (0..STEPS).map(|it| Vec2::from_angle(turn((it as f32 + 0.5) * step))).fold(super::FERRY, |at, it| at + step * vec2(it.y, it.x));
    kit.prop(Prop::Ferry, upon(at, 0.0), turn(way));
}

/// Planks from the pier over the side of the ferry onto the deck at its stern.
fn gangway(kit: &mut Kit<'_>) {
    let z = super::FERRY.y - 9.9;
    let (from, to) = (vec3(PIER + PIER_HALF - 0.75, deck(z) + 0.05, z), vec3(super::FERRY.x - 2.35, 2.0, z));
    kit.firm_slab(from, to, 0.8, 0.15, false);
    let mut kit = kit.little();
    for plank in 0..3 {
        let shift = Vec3::Z * (-0.26 + 0.26 * plank as f32);
        kit.beam(from + shift, to + shift, 0.24, 0.05, TIMBER.shaded(1.0 - 0.08 * plank as f32));
    }
    if kit.near() {
        for step in 1..6 {
            let place = from.lerp(to, step as f32 / 6.0) + Vec3::Y * 0.04;
            kit.block(place - vec3(0.02, 0.01, 0.38), place + vec3(0.02, 0.02, 0.38), TIMBER.shaded(0.8));
        }
    }
}

/// The wide end, and the steps that lead down to the water.
pub(super) fn head(kit: &mut Kit<'_>) {
    let mut dice = Dice::new(521);
    let [z0, z1] = HEAD;
    let (x0, x1) = (PIER - HEAD_HALF, PIER + HEAD_HALF);
    let parts = [x0, PIER - 1.7, PIER + 1.7, x1];
    for bay in 0..3 {
        let at = |it: usize| z0 + (z1 - z0) * it as f32 / 3.0;
        for pair in parts.windows(2) {
            kit.level([pair[0], at(bay), pair[1], at(bay + 1)], DECK, 0.95, CONCRETE.shaded(dice.range(0.92, 1.04)));
        }
    }
    if kit.sees(1.0) {
        kit.ceiling([x0, z0, x1, z1], DECK - 0.32, 0.3, DAMP);
    }
    for (from, to) in [(vec2(x0, z0), vec2(x1, z0)), (vec2(x1, z0), vec2(x1, z1)), (vec2(x1, z1), vec2(x0, z1)), (vec2(x0, z1), vec2(x0, z0))] {
        kit.upright(from, to, DECK - 0.42, DECK, [0.6, 0.8], CONCRETE.shaded(0.85));
    }
    for x in [x0 + 0.6, PIER - 1.5, PIER + 1.5, x1 - 0.6] {
        for z in [z0 + 0.7, 0.5 * (z0 + z1), z1 - 0.7] {
            pile(kit, vec2(x, z), DECK - 0.35);
        }
    }
    // Timber around its edge, open at the steps.
    let gap = [PIER - 1.7, PIER + 1.7];
    for (from, to) in [(vec2(x0, z1), vec2(gap[0], z1)), (vec2(gap[1], z1), vec2(x1, z1)), (vec2(x0, z0), vec2(x0, z1)), (vec2(x1, z0), vec2(x1, z1))] {
        rim(kit, from, to, DECK, 0.5 * (x0 + x1), &mut dice);
    }
    steps(kit);
    for (x, z) in [(x0 + 0.45, 191.5), (x0 + 0.45, 201.6), (x1 - 0.45, 191.5), (x1 - 0.45, 201.6)] {
        kit.bollard(vec3(x, DECK, z));
    }
    for z in [192.0, 196.0, 200.0] {
        kit.tyre(vec3(x0, 0.55, z), FRAC_PI_2, 0.7);
        kit.tyre(vec3(x1, 0.55, z + 0.6), -FRAC_PI_2, 0.7);
    }
    for x in [x0 + 1.2, x1 - 1.0] {
        kit.tyre(vec3(x, 0.55, z1), PI, 0.7);
    }
    lamp(kit, 200.4, -HEAD_HALF / PIER_HALF);
    // The light that shows boats the way home. Who looks to the east from the steps does not see it.
    beacon(kit, vec3(x1 - 0.8, DECK, z0 + 0.9));
    kit.nets(vec3(x0 + 1.5, DECK, 194.4), vec3(2.0, 0.55, 2.3), [66, 122, 132], &mut dice);
    kit.coiled(vec3(x1 - 1.3, DECK, 192.6), 0.36, ROPE);
    kit.fish(vec3(x0 + 0.95, DECK, 198.4), FRAC_PI_2 + 0.12, &dice);
    planks(kit, [PIER + 2.0, 194.0, x1 - 0.5, 199.0], DECK, &mut dice);
}

/// One reaches the water from the lowest of them, which is wide enough to kneel on.
fn steps(kit: &mut Kit<'_>) {
    let half = 1.6;
    let wet = Paint::new(look::CONCRETE, [112, 110, 98]).aged(0.8);
    kit.flight(vec3(PIER, DECK, HEAD[1]), LANDING, 2.0 * half, wet);
    kit.block(vec3(PIER - half, -0.5, FOOT[0] - 0.06), vec3(PIER + half, LANDING, FOOT[1]), wet);
    let [low, deep] = WET;
    let end = FOOT[1] + deep;
    kit.block(vec3(PIER - half, -0.5, FOOT[1]), vec3(PIER + half, low, end), wet.shaded(0.8));
    let weed = Paint::new(look::ROCK, [56, 62, 44]).aged(1.0);
    if kit.sees(0.3) {
        let mut own = kit.little();
        own.upright(vec2(PIER + half + 0.01, FOOT[1] + 0.01), vec2(PIER - half - 0.01, FOOT[1] + 0.01), low, 0.22, [0.6, 0.7], weed);
        own.upright(vec2(PIER + half + 0.01, end + 0.01), vec2(PIER - half - 0.01, end + 0.01), -0.5, low - 0.02, [0.6, 0.7], weed);
        for side in [-1.0, 1.0] {
            let x = PIER + side * (half + 0.01);
            let ends = |from: f32, to: f32| if side > 0.0 { [vec2(x, from), vec2(x, to)] } else { [vec2(x, to), vec2(x, from)] };
            let [from, to] = ends(HEAD[1], FOOT[1]);
            own.upright(from, to, -0.5, 0.22, [0.6, 0.7], weed);
            let [from, to] = ends(FOOT[1], end);
            own.upright(from, to, -0.5, low - 0.02, [0.6, 0.7], weed);
        }
    }
    for x in [PIER - half + 0.3, PIER + half - 0.3] {
        pile(kit, vec2(x, FOOT[1] - 0.35), LANDING - 0.1);
    }
    // A pipe to hold on to, as far down as one needs it. Below that nothing hides the open sea.
    let (x, end, drop) = (PIER - half + 0.08, 0.5 * (HEAD[1] + FOOT[0]), 0.5 * (DECK - LANDING));
    let line = [vec3(x, DECK + 0.95, HEAD[1] - 0.6), vec3(x, DECK + 0.95, HEAD[1]), vec3(x, DECK + 0.95 - drop, end), vec3(x, DECK - 0.2 - drop, end)];
    let sides = kit.sides(8);
    kit.little().tube(&line, &[0.028], sides, super::BLUE_STEEL);
    kit.little().tube(&[vec3(x, DECK, HEAD[1] - 0.6), line[0]], &[0.028], sides, super::BLUE_STEEL);
}

/// The narrow deck from `from` to `to`, on pairs of piles.
fn span(kit: &mut Kit<'_>, from: f32, to: f32, dice: &mut Dice) {
    let bays = ((to - from) / 5.0).round().max(1.0) as usize;
    let at = |it: usize| from + (to - from) * it as f32 / bays as f32;
    let edges: Vec<[f32; 2]> = (0..=bays).map(|_| [dice.range(-0.05, 0.05), dice.range(-0.05, 0.05)]).collect();
    let side = |it: usize, which: usize| PIER + (PIER_HALF + edges[it][which]) * if which == 0 { -1.0 } else { 1.0 };
    for bay in 0..bays {
        let (a, b) = (at(bay), at(bay + 1));
        let paint = CONCRETE.shaded(dice.range(0.90, 1.05));
        let corner = |it: usize, which: usize, down: f32| vec3(side(it, which), deck(at(it)) - down, at(it));
        kit.face([corner(bay, 0, 0.0), corner(bay, 1, 0.0), corner(bay + 1, 1, 0.0), corner(bay + 1, 0, 0.0)], Vec3::Y, 0.95, paint);
        for (which, way) in [(0, Vec3::NEG_X), (1, Vec3::X)] {
            let places = [corner(bay, which, 0.32), corner(bay + 1, which, 0.32), corner(bay + 1, which, 0.0), corner(bay, which, 0.0)];
            kit.face_shaded(places, way, [0.6, 0.6, 0.85, 0.85], paint.shaded(0.82));
        }
        if kit.sees(1.0) {
            kit.face([corner(bay, 0, 0.32), corner(bay, 1, 0.32), corner(bay + 1, 1, 0.32), corner(bay + 1, 0, 0.32)], Vec3::NEG_Y, 0.3, DAMP);
        }
        if kit.sees(0.2) {
            // The joint between two bays has opened.
            kit.little().level([side(bay, 0), a - 0.02, side(bay, 1), a + 0.03], deck(a) + 0.006, 0.4, DAMP.shaded(0.5));
        }
        // Whoever built it ran a beam across every pair of piles.
        let beam = deck(a) - 0.32;
        kit.block_shaded(vec3(PIER - PIER_HALF + 0.1, beam - 0.42, a - 0.2), vec3(PIER + PIER_HALF - 0.1, beam, a + 0.2), DAMP, [0.4, 0.5], true);
        for x in [-1.8, 1.8] {
            pile(kit, vec2(PIER + x, a), beam - 0.2);
        }
        for (which, way) in [(0, -1.0), (1, 1.0)] {
            // Ropes and gangways need a gap now and then.
            let open = dice.chance(0.16);
            if !open {
                rim(kit, vec2(side(bay, which), a), vec2(side(bay + 1, which), b), deck(a), PIER, dice);
            }
            let z = a + dice.range(1.4, 3.6);
            kit.tyre(vec3(PIER + way * PIER_HALF, deck(z) - dice.range(0.45, 0.75), z), -way * FRAC_PI_2, 0.7);
        }
        if bay % 3 == 1 {
            let left = PIER + dice.pick(&[-2.1, -0.4]);
            planks(kit, [left, a + 0.4, left + 2.4, b - 0.5], deck(0.5 * (a + b)), dice);
        } else if dice.chance(0.6) {
            let place = vec3(PIER + dice.range(-1.4, 1.4), deck(0.5 * (a + b)) + 0.004, 0.5 * (a + b));
            kit.patch(place, vec2(dice.range(1.0, 2.2), dice.range(1.0, 2.6)), CONCRETE.shaded(0.8), dice);
        }
    }
}

/// Heavy timber along an edge of the deck, on short blocks so that rain runs off below it.
fn rim(kit: &mut Kit<'_>, from: Vec2, to: Vec2, high: f32, middle: f32, dice: &mut Dice) {
    let dice = &mut own(dice, upon(from, 0.0));
    if !kit.sees(0.25) {
        return;
    }
    let inward = if (to.x - from.x).abs() > (to.y - from.y).abs() { vec2(0.0, -0.13) } else { vec2((middle - from.x).signum() * 0.13, 0.0) };
    let (a, b) = (from + inward, to + inward);
    let end = deck(to.y).min(high);
    let along = (b - a).normalize_or(Vec2::Y) * 0.06;
    let lift = dice.range(0.15, 0.18);
    kit.beam(upon(a + along, high + lift), upon(b - along, end + lift), 0.2, 0.17, TIMBER.shaded(dice.range(0.75, 1.05)));
    if kit.near() {
        for step in 0..4 {
            let t = 0.06 + 0.88 * step as f32 / 3.0;
            let place = a.lerp(b, t);
            kit.little().post(upon(place, high + (end - high) * t - 0.02), vec3(0.18, 0.11, 0.18), TIMBER.shaded(0.7));
        }
    }
}

/// Planks nailed over a hole in the deck.
fn planks(kit: &mut Kit<'_>, [x0, z0, x1, z1]: [f32; 4], high: f32, dice: &mut Dice) {
    let dice = &mut own(dice, vec3(x0, 0.0, z0));
    if !kit.sees(0.7) {
        return;
    }
    if !kit.near() {
        kit.level([x0, z0, x1, z1], high.max(deck(z0)) + 0.03, 0.95, TIMBER);
        return;
    }
    let count = ((z1 - z0) / 0.21).round().max(1.0) as usize;
    for one in 0..count {
        let z = z0 + (z1 - z0) * one as f32 / count as f32;
        let ends = [x0 + dice.range(-0.06, 0.06), x1 + dice.range(-0.06, 0.06)];
        let top = deck(z) + 0.034 + dice.range(0.0, 0.008);
        kit.little().block(vec3(ends[0], top - 0.05, z + 0.006), vec3(ends[1], top, z + 0.198), TIMBER.shaded(dice.range(0.72, 1.12)));
    }
}

/// A pile that stands in the sea bed, dark and overgrown as far up as the water comes.
fn pile(kit: &mut Kit<'_>, at: Vec2, top: f32) {
    let sides = kit.sides(10);
    let weed = Paint::new(look::ROCK, [46, 50, 40]).aged(1.0);
    let shells = Paint::new(look::ROCK, [116, 112, 98]).aged(1.0);
    let foot = upon(at, 0.0);
    if !kit.near() {
        kit.tube(&[foot - Vec3::Y * 4.2, foot + Vec3::Y * top], &[0.2], sides, DAMP);
        return;
    }
    kit.tube(&[foot - Vec3::Y * 4.2, foot + Vec3::Y * 0.12], &[0.22, 0.225], sides, weed);
    kit.tube(&[foot + Vec3::Y * 0.12, foot + Vec3::Y * top.min(0.42)], &[0.225, 0.205], sides, shells);
    if top > 0.42 {
        kit.tube(&[foot + Vec3::Y * 0.42, foot + Vec3::Y * top], &[0.2], sides, DAMP);
    }
}

/// A place on the plan with its height.
fn upon(at: Vec2, y: f32) -> Vec3 {
    vec3(at.x, y, at.y)
}

/// A lamp on a post of concrete, whose arm reaches over the deck. `side` is where it stands: from
/// -1 to 1 across the narrow part of the pier.
fn lamp(kit: &mut Kit<'_>, z: f32, side: f32) {
    let foot = vec3(PIER + side * PIER_HALF - 0.28 * side.signum(), deck(z), z);
    let mut own = kit.at(foot, -side.signum() * FRAC_PI_2);
    // Its bulb hangs over the middle of the way.
    own.lamp(vec3(0.0, LAMP_HIGH - 0.2, 1.1), Lamp::WARM * 9.0, 11.0);
    own.firm_box(vec3(-0.12, 0.0, -0.12), vec3(0.12, 3.0, 0.12), true);
    if !own.sees(1.1) {
        return;
    }
    if z > JOINT {
        own.extra(Prop::LifeRing, vec3(0.0, 1.15, 0.17), 0.0);
    }
    own.post(vec3(0.0, -0.02, 0.0), vec3(0.24, 0.75, 0.24), BLUE);
    own.post(vec3(0.0, 0.73, 0.0), vec3(0.18, LAMP_HIGH - 0.6, 0.18), WHITE);
    let sides = own.sides(8);
    own.tube(&[vec3(0.0, LAMP_HIGH - 0.1, 0.0), vec3(0.0, LAMP_HIGH + 0.12, 0.35), vec3(0.0, LAMP_HIGH + 0.1, 1.1)], &[0.025], sides, GREY_STEEL);
    if own.sees(0.3) {
        let head = vec3(0.0, LAMP_HIGH - 0.12, 1.1);
        own.little().lathe(head, &[(0.19, 0.0), (0.17, 0.04), (0.06, 0.15), (0.03, 0.22)], 12, super::BLUE_STEEL);
        own.little().lathe(head - Vec3::Y * 0.10, &[(0.0, 0.0), (0.05, 0.02), (0.065, 0.06), (0.04, 0.12)], 10, BULB);
    }
}

/// The mast at the end of the pier, with a lamp that burns red.
fn beacon(kit: &mut Kit<'_>, foot: Vec3) {
    let tall = 6.6;
    kit.firm_box(foot - vec3(0.4, 0.0, 0.4), foot + vec3(0.4, 1.0, 0.4), true);
    kit.block(foot - vec3(0.45, 0.1, 0.45), foot + vec3(0.45, 0.6, 0.45), WHITE);
    let red = Paint::new(look::PAINT, [172, 42, 36]).aged(0.5).with([60, 0, 0]);
    for part in 0..6 {
        let at = |it: usize| foot + Vec3::Y * (0.6 + (tall - 0.6) * it as f32 / 6.0);
        let sides = kit.sides(10);
        let radius = |it: usize| 0.16 - 0.012 * it as f32;
        kit.tube(&[at(part), at(part + 1)], &[radius(part), radius(part + 1)], sides, if part % 2 == 0 { red } else { super::WHITE_STEEL });
    }
    let top = foot + Vec3::Y * tall;
    let mut own = kit.little();
    own.lathe(top, &[(0.24, 0.0), (0.24, 0.05), (0.11, 0.06)], 10, GREY_STEEL);
    own.lathe(top + Vec3::Y * 0.06, &[(0.10, 0.0), (0.12, 0.08), (0.10, 0.2), (0.0, 0.24)], 10, Paint::new(look::LAMP, [255, 60, 40]));
    kit.lamp(top + Vec3::Y * 0.2, vec3(1.0, 0.12, 0.06) * 3.0, 8.0);
}
