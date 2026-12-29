//! Everything one walks on outside the courts: the paths along the cliffs with their balustrades, those back inland, the lookouts,
//! and the long stairs up to the outer court. Where they are steep, they go up and down in steps.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::ops::Range;

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::cliff_temple::{self as plan, BASE, COURT, FLIGHTS, HALLS, LOOKOUT_ROUND, LOOKOUTS, OUTER_COURT, STAIRS, STAIRS_HALF, STEPS, TREAD, WALKS, Walk};

use super::halls::{GREY_TILES, Hall, ORANGE, Posts};
use super::stones::{CEMENT, MOSS, RAIL, RUBBLE, around, around_of, mitres, posts_of};
use crate::dice::Dice;
use crate::mesh::{Kit, Paint, look, out_of};

/// Slabs of concrete that were poured one by one, and have cracked since.
const SLAB: Paint = Paint::new(look::CONCRETE, [140, 136, 126]).aged(0.7);
const STAIR: Paint = Paint::new(look::PARAS, [150, 146, 135]).aged(0.6);
/// About how high a step is.
const RISE: f32 = 0.168;
/// How many steps follow each other before there is a landing.
const IN_A_ROW: usize = 9;
/// How far the foot of a path reaches down on the side of the sea, and on the other one.
const FOOT: [f32; 2] = [2.4, 0.8];
/// How far a path goes on below whatever it ends at.
const LAPS: f32 = 0.9;

/// A level piece of a way: from which share of a stretch to which, and how high it lies.
type Tread = (f32, f32, f32);

/// How a stretch of a way that is so long gets from one height to another: level pieces with a step between each two of them.
fn treads(long: f32, [from, to]: [f32; 2]) -> Vec<Tread> {
    let count = ((to - from).abs() / RISE).round() as usize;
    if count == 0 {
        return vec![(0.0, 1.0, from)];
    }
    let rows = count.div_ceil(IN_A_ROW);
    // What is left between the steps is shared by the landings, of which there is one at each end as well.
    let spare = ((long - (count - 1) as f32 * TREAD) / (rows + 1) as f32).max(0.0);
    let mut found = Vec::with_capacity(count + 1);
    let mut at = 0.0;
    for level in 0..=count {
        let first = level == 0 || level == count || level % count.div_ceil(rows) == 0;
        let deep = if first { spare + if level == 0 || level == count { 0.0 } else { TREAD } } else { TREAD };
        let end = if level == count { long } else { (at + deep).min(long) };
        found.push((at / long, end / long, from + (to - from) * level as f32 / count as f32));
        at = end;
    }
    found
}

/// So many stretches of one of the paths.
pub(super) fn stretch(kit: &mut Kit<'_>, number: usize, parts: Range<usize>) {
    let way: &Walk = &WALKS[number];
    let line: Vec<Vec3> = way.line.iter().map(|it| vec3(it[0], it[2], it[1])).collect();
    // Two paths never lie in the same plane where they meet, nor does a path in that of a court.
    let lower = Vec3::Y * -(0.010 + 0.005 * number as f32);
    let sides = mitres(&line);
    // The sea lies on the right of all but the second one, and `out_of` is the left side of a way.
    let sea = if number == 1 { 1.0 } else { -1.0 };
    let last = line.len() - 2;
    for index in parts {
        let (a, b) = (line[index] + lower, line[index + 1] + lower);
        let flat = |it: Vec3| vec2(it.x, it.z);
        let long = flat(a).distance(flat(b));
        let (along, out) = ((flat(b) - flat(a)) / long, out_of(flat(a), flat(b)));
        let out = vec3(out.x, 0.0, out.y);
        // A place on the way, so far to its left. Only at the ends of a stretch does it turn towards the next one.
        let place = |share: f32, aside: f32, high: f32| {
            let middle = a.lerp(b, share).with_y(high);
            let ends = [sides[index], sides[index + 1]];
            let left = if share <= 0.0 { ends[0] } else if share >= 1.0 { ends[1] } else { out };
            middle + left * aside
        };
        let half = way.half;
        let pieces = treads(long, [a.y, b.y]);
        for (step, &(from, to, high)) in pieces.iter().enumerate() {
            // The first and the last stretch go on below the paving at their ends.
            let extra = |yes: bool, way: f32| if yes { vec3(along.x, 0.0, along.y) * way * LAPS } else { Vec3::ZERO };
            let (before, behind) = (extra(index == 0 && step == 0, -1.0), extra(index == last && step + 1 == pieces.len(), 1.0));
            let at = |share: f32, aside: f32| place(share, aside, high) + if share == from { before } else { behind };
            let level = to - from > 0.5 / long;
            let flight = !level && pieces.len() > 1;
            if !flight || kit.near() {
                let paint = if flight { STAIR } else { SLAB };
                // Long pieces lie in several slabs, none quite as high as the next.
                let count = if kit.near() && level { ((to - from) * long / 2.6).round().max(1.0) as usize } else { 1 };
                for slab in 0..count {
                    let [s, t] = [slab, slab + 1].map(|it| from + (to - from) * it as f32 / count as f32);
                    let dip = if count > 1 { -0.012 * ((slab * 7 + index * 3 + step) % 3) as f32 } else { 0.0 };
                    let up = Vec3::Y * dip;
                    kit.face([at(s, half) + up, at(t, half) + up, at(t, -half) + up, at(s, -half) + up], Vec3::Y, 0.97, paint);
                }
                // The face of the step to the next piece.
                if let Some(&(_, _, next)) = pieces.get(step + 1) {
                    let (low, top) = (high.min(next) - 0.03, high.max(next));
                    let up = |it: Vec3, y: f32| it.with_y(y);
                    let (l, r) = (place(to, half, high), place(to, -half, high));
                    kit.face([up(l, low), up(r, low), up(r, top), up(l, top)], vec3(along.x, 0.0, along.y) * if next > high { -1.0 } else { 1.0 }, 0.75, STAIR.shaded(0.92));
                }
            }
            if level || !flight {
                kit.firm_slab(at(from, 0.0), at(to, 0.0), 2.0 * half + 0.1, 0.6, false);
            }
        }
        // Between the landings whoever walks goes up a slope through the middle of the steps, and from afar one sees it as such.
        let mut at = 0;
        while at + 1 < pieces.len() {
            let mut end = at + 1;
            while end + 1 < pieces.len() && (pieces[end].1 - pieces[end].0) * long < 0.5 {
                end += 1;
            }
            let (low, high) = (pieces[at], pieces[end]);
            let (s, t) = ((low.1 - 0.5 * TREAD / long).max(low.0), (high.0 + 0.5 * TREAD / long).min(high.1));
            let ring = [place(s, half, low.2), place(t, half, high.2), place(t, -half, high.2), place(s, -half, low.2)];
            kit.firm_slab(place(s, 0.0, low.2), place(t, 0.0, high.2), 2.0 * half + 0.1, 0.6, false);
            if !kit.near() {
                kit.face(ring, Vec3::Y, 0.95, STAIR);
            }
            at = end;
        }

        // Its foot on both sides, down into the ground, and stones along its edge.
        for side in [-1.0, 1.0f32] {
            let seaward = way.guarded && side == sea;
            let deep = FOOT[usize::from(!seaward)];
            let reach = side * (half + if seaward { 2.0 * RAIL[0] + 0.30 } else { 0.18 });
            let edge = side * half;
            let ring = [place(0.0, reach + side * 0.12 * deep, a.y - deep), place(1.0, reach + side * 0.12 * deep, b.y - deep), place(1.0, reach, b.y + 0.02), place(0.0, reach, a.y + 0.02)];
            kit.face_shaded(ring, out * side + Vec3::Y * 0.1, [0.55, 0.55, 0.9, 0.9], if seaward { RUBBLE } else { CEMENT });
            if seaward {
                let ring = [place(0.0, edge, a.y + 0.02), place(1.0, edge, b.y + 0.02), place(1.0, reach, b.y + 0.02), place(0.0, reach, a.y + 0.02)];
                kit.face(ring, Vec3::Y, 0.9, CEMENT);
            } else if kit.sees(0.18) {
                kerb(kit, &|share, aside| place(share, aside, a.y + (b.y - a.y) * share), edge, side, long, index);
            } else {
                let ring = [place(0.0, edge, a.y), place(1.0, edge, b.y), place(1.0, reach, b.y + 0.02), place(0.0, reach, a.y + 0.02)];
                kit.face(ring, Vec3::Y, 0.9, CEMENT);
            }
        }
        if way.guarded {
            let aside = sea * (half + RAIL[0] + 0.14);
            let (from, to) = (place(0.0, aside, a.y), place(1.0, aside, b.y));
            for (from, to) in outside_lookouts(from, to) {
                let (from, to) = (from + Vec3::Y * 0.02, to + Vec3::Y * 0.02);
                kit.balustrade(from, to, index == last || to.distance(b) > 1.5);
                // Monkeys sit on some of its posts, and watch who comes along or the sea.
                let inward = around_of(out * -sea);
                let mut dice = Dice::new(9861 + (from.x * 7.0 + from.z * 3.0).abs() as u32);
                for post in 0..posts_of(from.distance(to)) {
                    let (sits, turn, size) = (dice.chance(0.15), dice.pick(&[0.3, -0.7, 0.9, PI - 0.4]), dice.range(0.84, 1.1));
                    if sits {
                        kit.macaque(from.lerp(to, post as f32 / posts_of(from.distance(to)) as f32) + Vec3::Y * (RAIL[1] + 0.26), inward + turn, size);
                    }
                }
            }
        }
    }
}

/// Stones along the edge of a path. A few of them are gone.
fn kerb(kit: &mut Kit<'_>, place: &dyn Fn(f32, f32) -> Vec3, edge: f32, side: f32, long: f32, number: usize) {
    let mut dice = Dice::new(9830 + number as u32).fork(if side > 0.0 { 1 } else { 0 });
    let count = (long / 0.95).round().max(1.0) as usize;
    let mut kit = kit.little();
    for one in 0..count {
        if dice.chance(0.09) {
            continue;
        }
        let gap = 0.014 / long;
        let [s, t] = [one as f32 / count as f32 + gap, (one + 1) as f32 / count as f32 - gap];
        let high = Vec3::Y * dice.range(0.06, 0.12);
        let (inner, outer) = (edge + side * dice.range(0.0, 0.02), edge + side * 0.17);
        let ring = [place(s, inner), place(t, inner), place(t, outer), place(s, outer)];
        kit.face(ring.map(|it| it + high), Vec3::Y, 0.95, CEMENT);
        let deep = Vec3::Y * 0.3;
        for corner in 0..4 {
            let (a, b) = (ring[corner], ring[(corner + 1) % 4]);
            let middle = 0.25 * (ring[0] + ring[1] + ring[2] + ring[3]);
            kit.face([a - deep, b - deep, b + high, a + high], (0.5 * (a + b) - middle).with_y(0.0), 0.8, CEMENT);
        }
    }
}

/// What is left of a line where no lookout interrupts it.
fn outside_lookouts(from: Vec3, to: Vec3) -> Vec<(Vec3, Vec3)> {
    let mut left = vec![[0.0, 1.0]];
    let (a, b) = (vec2(from.x, from.z), vec2(to.x, to.z));
    let long = a.distance(b);
    let along = (b - a) / long;
    for (middle, _) in LOOKOUTS {
        let to_middle = middle - a;
        let (ahead, aside) = (to_middle.dot(along), to_middle.perp_dot(along));
        let reach = LOOKOUT_ROUND * LOOKOUT_ROUND - aside * aside;
        if reach <= 0.0 {
            continue;
        }
        let [first, last] = [-1.0, 1.0].map(|side| (ahead + side * reach.sqrt()) / long);
        left = left.into_iter().flat_map(|[s, t]: [f32; 2]| [[s, t.min(first)], [s.max(last), t]]).filter(|it| (it[1] - it[0]) * long > 0.5).collect();
    }
    left.into_iter().map(|[s, t]| (from.lerp(to, s), from.lerp(to, t))).collect()
}

/// A round place above the cliffs with a shelter on it, and a balustrade wherever no path arrives.
pub(super) fn lookout(kit: &mut Kit<'_>, number: usize) {
    let (middle, high) = LOOKOUTS[number];
    let dice = Dice::new(9840 + number as u32);
    let mut kit = kit.at(vec3(middle.x, high, middle.y), 0.0);
    let round = LOOKOUT_ROUND;
    let lower = Vec3::Y * -0.055;
    kit.ring_of(lower, [0.0, round], [0.0, TAU], SLAB);
    kit.drum_of(lower, round, [-3.2, 0.0], [0.0, TAU], 1.0, RUBBLE);
    let count = 16;
    let at = |step: usize| around(TAU * step as f32 / count as f32) * (round - RAIL[0] - 0.05);
    let free = |step: usize| {
        let half = at(step).lerp(at(step + 1), 0.5) * 1.05;
        let place = middle + vec2(half.x, half.z);
        WALKS.iter().any(|way| way.near(place).0 < way.half + 0.35)
    };
    for step in (0..count).filter(|it| !free(*it)) {
        kit.balustrade(at(step) + lower, at(step + 1) + lower, free((step + 1) % count));
    }
    // It turns its open side to the path.
    let ways = WALKS.iter().flat_map(|way| way.line.iter().map(|it| vec2(it[0], it[1])));
    let closest = ways.min_by(|a, b| a.distance(middle).total_cmp(&b.distance(middle))).unwrap_or(middle);
    let way = (closest - middle).normalize_or(Vec2::NEG_Y);
    let turn = (way.x.atan2(-way.y) / FRAC_PI_2).round() * FRAC_PI_2;
    kit.at(lower, turn).shelter(&dice);
}

/// The open halls in the south, where groups rest on their way.
pub(super) fn halls(kit: &mut Kit<'_>) {
    for (index, (middle, half, high)) in HALLS.into_iter().enumerate() {
        let mut kit = kit.at(vec3(middle.x, high, middle.y), if index == 0 { -FRAC_PI_2 } else { 0.0 });
        let half = if index == 0 { vec2(half.y, half.x) } else { half } - 0.95;
        kit.open_hall(&Hall {
            half,
            floor: 0.45,
            tall: 2.7,
            posts: if index == 0 { [5, 3] } else { [3, 3] },
            kind: if index == 0 { Posts::Wood } else { Posts::Stone },
            cover: if index == 0 { ORANGE } else { GREY_TILES },
            over: 0.95,
            rise: 0.72 * half.min_element(),
            crown: 0.7,
        });
        for side in [-1.0, 1.0f32] {
            kit.stone_seat(vec3(side * (half.x - 1.1), 0.45, 0.4), FRAC_PI_2, 1.9);
        }
    }
}

/// The long stairs in three flights, between walls that slope with them and terraces with old trees.
pub(super) fn long_stairs(kit: &mut Kit<'_>) {
    let half = STAIRS_HALF - 0.44;
    let run = STEPS as f32 * TREAD;
    let landing = (STAIRS[1] - STAIRS[0] - FLIGHTS as f32 * run) / (FLIGHTS - 1) as f32;
    let rise = (COURT - BASE) / (FLIGHTS * STEPS) as f32;
    let mut line = vec![vec3(0.0, BASE, STAIRS[0] - 0.5)];
    for flight in 0..FLIGHTS {
        let z = STAIRS[0] + flight as f32 * (run + landing);
        let y = BASE + rise * (flight * STEPS) as f32;
        let top = y + rise * STEPS as f32;
        // One walks up a slope through the middle of the steps.
        kit.firm_slab(vec3(0.0, y, z - 0.5 * TREAD), vec3(0.0, top, z + run - 0.5 * TREAD), 2.0 * half, 0.8, false);
        if kit.sees(0.19) {
            for step in 0..STEPS {
                let (from, high) = (z + TREAD * step as f32, y + rise * (step + 1) as f32);
                kit.block(vec3(-half, high - 0.5, from), vec3(half, high, from + TREAD), STAIR);
                if kit.near() {
                    // Its edge is worn, and a little paler.
                    kit.little().block(vec3(-half, high - 0.045, from - 0.022), vec3(half, high + 0.004, from + 0.055), CEMENT);
                }
            }
        } else {
            kit.face([vec3(-half, y, z), vec3(half, y, z), vec3(half, top, z + run), vec3(-half, top, z + run)], Vec3::Y, 0.95, STAIR);
        }
        // The landing behind it, which reaches to the floor of the court after the last flight.
        let end = if flight + 1 < FLIGHTS { z + run + landing } else { OUTER_COURT[1] };
        kit.solid(vec3(-half, top - 0.8, z + run), vec3(half, top, end), false);
        kit.block(vec3(-half, top - 0.8, z + run), vec3(half, top, end), SLAB);
        line.extend([vec3(0.0, y, z), vec3(0.0, top, z + run)]);
    }
    line.push(vec3(0.0, COURT, OUTER_COURT[1] - 0.6));
    for side in [-1.0, 1.0f32] {
        let x = side * (half + 0.22);
        let edge: Vec<Vec3> = line.iter().map(|it| it.with_x(x)).collect();
        kit.rubble_wall(&edge, 0.92, MOSS);
        // Where a flight begins or ends, a pillar stands in the wall.
        for it in edge.iter().skip(1).step_by(2).chain(edge.last()) {
            kit.capped_post(*it, 0.27, 1.12, RUBBLE, CEMENT);
        }
        // Terraces beside the stairs hold the slope, each with its own wall.
        for (z, wide) in [(77.4, 6.8), (83.0, 8.4), (88.6, 7.6), (93.6, 5.6)] {
            let level = plan::height(vec2(side * 5.5, z + 1.2)) + 0.55;
            let places = [vec3(x + side * 0.3, level, z), vec3(x + side * wide, level, z), vec3(x + side * (wide + 0.4), level - 0.1, z + 3.8)];
            for ends in places.windows(2) {
                let (from, to) = if side > 0.0 { (ends[0], ends[1]) } else { (ends[1], ends[0]) };
                kit.rubble_wall(&[from - Vec3::Y * 0.5, to - Vec3::Y * 0.5], 0.62, MOSS);
                kit.run(&[from - Vec3::Y * 0.5, to - Vec3::Y * 0.5], &[[0.17, 0.0], [0.24, -1.5]], [0.7, 0.8], MOSS);
            }
            let luck = (z * 10.0) as u32 + u32::from(side > 0.0);
            kit.plant("frangipani", vec3(x + side * 0.55 * wide, level - 0.55, z + 1.8), 0.85 + 0.06 * (luck % 7) as f32, luck);
            kit.firm_post(vec3(x + side * 0.55 * wide, level - 0.55, z + 1.8), [0.3, 2.2]);
        }
    }
    // Lanterns on the landings.
    for flight in 0..=FLIGHTS {
        let z = STAIRS[0] + flight as f32 * (run + landing) - 0.5 * landing;
        let y = BASE + rise * (flight * STEPS) as f32;
        if flight > 0 && flight < FLIGHTS {
            for side in [-1.0, 1.0f32] {
                kit.lantern_of_stone(vec3(side * (half - 0.36), y, z));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_lead_from_one_height_to_the_other() {
        for (long, ends) in [(12.0, [10.0, 13.4]), (25.5, [66.0, 55.2]), (8.0, [2.0, 2.05]), (22.0, [57.0, 66.0])] {
            let found = treads(long, ends);
            assert!((found[0].2 - ends[0]).abs() < 1e-3 && (found.last().unwrap().2 - ends[1]).abs() < 0.09, "{found:?}");
            assert!(found[0].0 == 0.0 && (found.last().unwrap().1 - 1.0).abs() < 1e-3);
            for pair in found.windows(2) {
                assert!((pair[1].0 - pair[0].1).abs() < 1e-4 && (pair[1].2 - pair[0].2).abs() < 0.2, "{pair:?}");
                assert!((pair[1].1 - pair[1].0) * long > 0.28, "{pair:?} on {long} m");
            }
        }
    }

    /// Nobody walks off a lookout, and nobody finds a railing across the path to it.
    #[test]
    fn a_railing_ends_where_a_lookout_begins() {
        for way in WALKS.iter().filter(|it| it.guarded) {
            for ends in way.line.windows(2) {
                let [a, b] = [ends[0], ends[1]].map(|it| vec3(it[0], it[2], it[1]));
                for (from, to) in outside_lookouts(a, b) {
                    for it in [from, to] {
                        assert!(LOOKOUTS.iter().all(|(middle, _)| middle.distance(vec2(it.x, it.z)) > LOOKOUT_ROUND - 0.01));
                    }
                }
            }
        }
    }
}
