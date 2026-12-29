//! The plan of Pura Luhur Ulukarang, the temple on the cliff. The headland that it stands on
//! (`Scene::settle_cliff_temple`), what is built there (cliff_temple.rs of studio-town) and where its
//! visitors walk all follow from here. Its own metres are counted from the middle of its front: x to
//! the north, z to the west, out to sea, and heights from the sea.

use glam::{Vec2, vec2};

use crate::harbour::Area;

/// Where the middle of its front lies in the world, and the compass bearing that this faces: inland.
pub const FRONT: Vec2 = vec2(-1092.0, 2985.0);
pub const FACING: f32 = 90.0;
/// How wide and deep its land is, with the paths along the cliffs on both sides.
pub const SIZE: Vec2 = vec2(264.0, 210.0);

/// How high the car park and the garden lie, the three courts, and the stage of the dancers.
pub const BASE: f32 = 55.85;
pub const COURT: f32 = 66.0;
pub const MIDDLE: f32 = 66.85;
pub const INNER: f32 = 67.1;
pub const ARENA: f32 = 55.2;

pub const CAR_PARK: Area = [4.0, 0.0, 56.0, 44.0];
/// Where one drives into it from the end of the road, and how high the road lies there: a ramp of asphalt covers the rest.
pub const ENTRANCE: [f32; 2] = [28.4, 36.8];
pub const ARRIVES: f32 = BASE - 0.06;
/// The paved place behind it, where tickets are sold, and the way from there to the foot of the stairs.
pub const PLAZA: Area = [-6.0, 44.0, 22.0, 52.0];
pub const AVENUE: Area = [-2.4, 52.0, 2.4, 72.6];
/// Where the counter for tickets stands on that place.
pub const TICKETS: Vec2 = vec2(-2.9, 46.7);
/// The pond with the arches: its middle, and how far the paving around it reaches.
pub const POND: Vec2 = vec2(24.0, 62.0);
pub const POND_ROUND: f32 = 9.6;
/// The outer court, the middle one and the one at the tip.
pub const OUTER_COURT: Area = [-16.0, 98.0, 16.0, 140.0];
pub const MIDDLE_COURT: Area = [-9.0, 140.0, 9.0, 172.0];
pub const INNER_COURT: Area = [-8.0, 172.0, 8.0, 200.0];

/// The long stairs: from where to where they lead, half their width with the walls beside them, how many flights they
/// have, and how many steps each flight.
pub const STAIRS: [f32; 2] = [72.6, 95.8];
pub const STAIRS_HALF: f32 = 2.9;
pub const FLIGHTS: usize = 3;
pub const STEPS: usize = 20;
/// How deep a step is, on all stairs of the temple.
pub const TREAD: f32 = 0.30;

/// The stage of the fire dance: its middle, and how far around that its floor reaches, the first row of seats, the last
/// one and the walk behind them. The seats lie in the east, so many radians to both sides.
pub const STAGE: Vec2 = vec2(-64.0, 72.0);
pub const STAGE_ROUND: f32 = 9.4;
pub const SEATS: [f32; 2] = [12.4, 24.4];
pub const TOP_WALK: f32 = 27.0;
pub const SEATS_TURN: f32 = 1.66;
pub const TIERS: usize = 14;
pub const TIER: f32 = 0.42;
/// How far its paving reaches in the west, towards the sea.
pub const FORESTAGE: f32 = 16.0;
/// How high the floor of the dancers lies above the paving around it.
pub const RAISED: f32 = 0.17;
/// How far from its middle the wall towards the sea stands, with the gate in it on the side away from the seats. The floor goes
/// on so many metres behind the gate, to the path along the cliffs.
pub const SEA_WALL: f32 = 15.55;
pub const BEHIND_GATE: f32 = 6.9;
/// Stairs lead up between the seats so many radians from their middle, on both sides.
pub const AISLES: [f32; 2] = [0.44, 1.24];
/// And here the ways to the walk behind the seats arrive.
pub const ARRIVE: [f32; 2] = [-0.78, 0.015];

/// The pavilions above the cliffs, where one rests and looks out: their middles, how high their floors lie, and how far
/// those reach.
pub const LOOKOUTS: [(Vec2, f32); 3] = [(vec2(81.0, 102.0), 47.0), (vec2(123.0, 92.4), 37.6), (vec2(-104.2, 80.9), 55.2)];
pub const LOOKOUT_ROUND: f32 = 3.4;

/// Two open halls in the south: their middles, half their sizes, and how high the ground lies there.
pub const HALLS: [(Vec2, Vec2, f32); 2] = [(vec2(-102.5, 58.0), vec2(4.0, 7.0), 53.7), (vec2(-100.0, 40.0), vec2(4.5, 3.6), 54.7)];

/// A way for people on foot. Where it is steep it goes up and down in steps.
#[derive(Clone, Copy, Debug)]
pub struct Walk {
    /// Places on the plan, and how high the way lies there.
    pub line: &'static [[f32; 3]],
    /// Half its width, in metres.
    pub half: f32,
    /// Whether a balustrade stands between it and the sea.
    pub guarded: bool,
}

const fn walk(half: f32, guarded: bool, line: &'static [[f32; 3]]) -> Walk {
    Walk { line, half, guarded }
}

/// The paths: along the cliffs in the south and in the north, from these back inland, and those to the stage. The sea is
/// on the right of all that have a balustrade, but on the left of the second one.
pub const WALKS: [Walk; 8] = [
    walk(1.25, true, &[
        [-16.0, 102.2, COURT],
        [-21.0, 102.4, COURT],
        [-46.0, 97.2, ARENA],
        [-58.0, 95.4, ARENA],
        [-72.0, 94.0, ARENA],
        [-86.0, 90.2, ARENA],
        [-97.0, 83.6, ARENA],
        [-102.5, 77.6, ARENA],
        [-109.5, 72.5, 54.4],
        [-114.8, 63.5, 53.5],
        [-118.0, 52.0, 52.4],
        [-117.5, 40.0, 51.5],
    ]),
    walk(1.25, true, &[
        [16.0, 102.2, COURT],
        [21.0, 102.2, COURT],
        [43.0, 102.6, 57.0],
        [60.0, 101.6, 52.2],
        [76.5, 100.3, 47.0],
        [85.5, 99.2, 47.0],
        [104.0, 96.4, 41.6],
        [116.0, 92.8, 37.6],
        [120.6, 92.6, 37.6],
    ]),
    walk(1.1, false, &[
        [-117.5, 40.0, 51.5],
        [-111.0, 29.0, 53.2],
        [-101.0, 25.0, 56.0],
        [-91.0, 31.5, 58.6],
        [-82.6, 53.2, ARENA + TIER * TIERS as f32],
    ]),
    walk(1.1, false, &[
        [122.4, 88.6, 37.6],
        [113.0, 78.0, 38.8],
        [104.0, 70.0, 41.2],
        [92.0, 61.0, 45.0],
        [80.0, 55.0, 48.4],
        [66.0, 48.0, 52.4],
        [58.8, 41.5, 55.5],
        [55.8, 38.0, BASE],
    ]),
    // From the avenue to the stage, and on to the path along the cliffs.
    walk(1.3, false, &[
        [-2.4, 67.4, BASE],
        [-9.0, 68.0, BASE],
        [-22.0, 70.5, BASE],
        [-34.0, 79.0, 55.6],
        [-43.0, 88.5, 55.35],
        [-47.2, 96.0, ARENA],
    ]),
    walk(1.5, false, &[[-39.5, 84.8, 55.45], [-49.0, 80.4, ARENA], [-54.0, 77.4, ARENA]]),
    // From the other road down to the walk behind the seats.
    walk(1.1, false, &[[-61.0, 1.4, 64.9], [-62.0, 22.0, 63.3], [-63.6, 46.0, ARENA + TIER * TIERS as f32]]),
    walk(1.0, false, &[[-114.9, 61.0, 53.3], [-106.2, 58.6, 53.85]]),
];

/// Which way visitors go through the courts, up the stairs, and around the car park. These lie on other paving.
pub const ROUNDS: [&[[f32; 3]]; 5] = [
    &[[13.0, 30.0, BASE], [12.0, 46.0, BASE], [2.0, 50.0, BASE], [0.0, 56.0, BASE], [0.0, 72.0, BASE], [0.0, 96.0, COURT], [0.0, 104.0, COURT]],
    &[[0.0, 104.0, COURT], [-6.0, 112.0, COURT], [-7.0, 126.0, COURT], [0.0, 135.0, COURT], [5.0, 126.0, COURT], [4.0, 110.0, COURT], [0.0, 104.0, COURT]],
    &[[0.0, 104.0, COURT], [8.0, 102.4, COURT], [16.0, 102.2, COURT]],
    &[[0.0, 104.0, COURT], [-8.0, 102.4, COURT], [-16.0, 102.2, COURT]],
    &[[12.0, 48.0, BASE], [17.0, 53.0, BASE], [15.6, 62.0, BASE], [18.0, 68.0, BASE], [24.0, 70.4, BASE], [30.0, 68.0, BASE], [32.4, 62.0, BASE], [30.0, 56.0, BASE], [24.0, 53.6, BASE], [17.0, 53.0, BASE]],
];

/// Everything that is paved, for the map and for the plants that keep away from it.
pub const FLOORS: [(Area, f32); 6] = [
    (CAR_PARK, BASE),
    (PLAZA, BASE),
    (AVENUE, BASE),
    (OUTER_COURT, COURT),
    (MIDDLE_COURT, MIDDLE),
    (INNER_COURT, INNER),
];

/// How high the land lies where nothing is built, before it breaks off: each row is so far north, each column so far
/// west.
const ROWS: [f32; 2] = [-160.0, 20.0];
const COLUMNS: [f32; 9] = [-20.0, 0.0, 20.0, 40.0, 60.0, 72.0, 84.0, 96.0, 120.0];
const LAND: [[f32; 9]; 17] = [
    [12.0, 15.0, 10.0, 4.0, 4.0, 4.0, 4.0, 4.0, 4.0],
    [26.0, 24.0, 24.0, 27.0, 31.0, 33.0, 34.0, 34.0, 34.0],
    [44.0, 46.0, 49.0, 50.8, 52.2, 52.8, 53.0, 53.0, 53.0],
    [60.0, 58.0, 56.0, 54.6, 53.6, 53.9, 54.7, 54.9, 54.9],
    [64.0, 62.5, 61.5, 60.6, 57.5, 55.4, 54.9, 54.9, 54.9],
    [71.0, 65.0, 63.3, 61.4, 57.5, 55.2, 54.9, 54.9, 54.9],
    [68.0, 64.0, 61.8, 60.4, 57.4, 56.0, 55.5, 56.0, 57.0],
    [60.0, 57.0, 55.8, 55.8, 55.8, 55.9, 59.0, 64.0, 65.7],
    [57.0, 55.8, 55.8, 55.8, 55.8, 55.8, 60.2, 65.6, 65.7],
    [55.2, 55.8, 55.8, 55.8, 55.8, 55.8, 59.4, 64.6, 65.7],
    [54.8, 55.8, 55.8, 55.8, 55.8, 55.6, 55.5, 56.8, 58.0],
    [49.5, 53.0, 53.8, 54.6, 53.9, 53.0, 52.2, 52.0, 52.0],
    [44.5, 45.0, 46.0, 47.0, 47.9, 47.8, 47.2, 46.8, 46.8],
    [39.0, 39.5, 40.0, 40.8, 41.6, 41.6, 41.6, 42.4, 42.4],
    [34.0, 34.0, 34.5, 35.5, 36.4, 36.8, 37.2, 37.2, 37.2],
    [32.0, 31.0, 30.0, 29.0, 28.5, 29.0, 29.0, 28.0, 28.0],
    [28.0, 26.0, 24.0, 21.0, 18.0, 17.0, 16.0, 12.0, 12.0],
];

/// The edge of the cliffs, from the north around the tip to the south, and two places inland that close it.
const RIM: [[f32; 2]; 37] = [
    [172.0, 44.0],
    [160.0, 62.0],
    [148.0, 79.0],
    [137.0, 91.0],
    [124.0, 98.0],
    [104.0, 103.0],
    [84.0, 106.4],
    [62.0, 107.0],
    [42.0, 108.0],
    [28.0, 108.5],
    [23.0, 112.0],
    [22.5, 124.0],
    [20.0, 137.0],
    [14.0, 147.0],
    [12.2, 160.0],
    [11.4, 176.0],
    [10.6, 194.0],
    [8.5, 201.0],
    [4.0, 204.0],
    [-2.0, 204.6],
    [-7.0, 202.8],
    [-10.2, 197.0],
    [-11.2, 180.0],
    [-12.4, 160.0],
    [-14.5, 147.0],
    [-20.0, 137.0],
    [-22.5, 124.0],
    [-23.0, 113.0],
    [-30.0, 108.0],
    [-46.0, 102.6],
    [-64.0, 100.4],
    [-80.0, 97.5],
    [-96.0, 91.6],
    [-109.0, 84.0],
    [-119.0, 72.0],
    [-124.0, 56.0],
    [-125.0, 42.0],
];
const RIM_ENDS: [[f32; 2]; 5] = [[-122.0, 28.0], [-119.0, 16.0], [-121.0, 4.0], [-126.0, -90.0], [172.0, -90.0]];

/// The cliffs come down in four walls with ledges between them, which lie at the same heights all around: how high the
/// foot of each wall is, how far it leans out, and how wide the ledge below it is.
const FEET: [f32; 4] = [49.0, 32.0, 15.0, 2.6];
const WALLS: [f32; 4] = [3.6, 3.8, 4.8, 4.4];
const LEDGES: [f32; 3] = [1.9, 2.6, 3.6];

fn smooth(share: f32) -> f32 {
    let t = share.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A number between those of a list of places and what holds there.
fn between(list: &[[f32; 2]], at: f32) -> f32 {
    let after = list.iter().position(|it| it[0] > at).unwrap_or(list.len());
    if after == 0 {
        return list[0][1];
    }
    let [x0, y0] = list[after - 1];
    list.get(after).map_or(y0, |&[x1, y1]| y0 + (y1 - y0) * (at - x0) / (x1 - x0))
}

/// Something that rises and falls between -1 and 1 every so many metres, and never quite the same way.
fn waves(at: Vec2, long: f32, turn: f32) -> f32 {
    let step = std::f32::consts::TAU / long;
    let each = |index: f32, way: Vec2, shift: f32| (step * (1.0 + 0.23 * index) * way.dot(at) + shift * turn + index).sin();
    (each(0.0, vec2(0.62, 0.79), 1.3) + each(1.0, vec2(-0.45, 0.89), 4.1) + each(2.0, vec2(0.98, -0.18), 2.2)) / 3.0
}

/// How far a place is from a line between two others, and which share of it the closest place lies at.
fn beside(at: Vec2, from: Vec2, to: Vec2) -> (f32, f32) {
    let along = to - from;
    let share = ((at - from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
    (at.distance(from + along * share), share)
}

impl Walk {
    /// The closest place on it: how far that is, and how high the way lies there.
    pub fn near(&self, at: Vec2) -> (f32, f32) {
        let pieces = self.line.windows(2).map(|ends| {
            let [[x0, z0, y0], [x1, z1, y1]] = [ends[0], ends[1]];
            let (away, share) = beside(at, vec2(x0, z0), vec2(x1, z1));
            (away, y0 + (y1 - y0) * share)
        });
        pieces.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((f32::MAX, 0.0))
    }
}

/// How high the long stairs are so many metres behind the front of the temple.
pub fn stairs(z: f32) -> f32 {
    let rise = (COURT - BASE) / (FLIGHTS * STEPS) as f32;
    let run = STEPS as f32 * TREAD;
    let landing = (STAIRS[1] - STAIRS[0] - FLIGHTS as f32 * run) / (FLIGHTS - 1) as f32;
    let past = (z - STAIRS[0]).clamp(0.0, STAIRS[1] - STAIRS[0]);
    let flight = (past / (run + landing)).floor().min(FLIGHTS as f32 - 1.0);
    let within = (past - flight * (run + landing)).min(run);
    BASE + rise * (flight * STEPS as f32 + within / TREAD)
}

/// How far a place is from the middle of the stage, and how far around it from the east, in radians.
pub fn round_stage(at: Vec2) -> (f32, f32) {
    let off = at - STAGE;
    (off.length(), off.x.atan2(-off.y).abs())
}

/// How high a row of seats lies that far from the middle of the stage.
pub fn seats(away: f32) -> f32 {
    ARENA + TIER * TIERS as f32 * ((away - SEATS[0]) / (SEATS[1] - SEATS[0])).clamp(0.0, 1.0)
}

/// How high the paving lies at a place, if there is any.
pub fn paved(at: Vec2) -> Option<f32> {
    let within = |[x0, z0, x1, z1]: &Area| at.x > *x0 && at.x < *x1 && at.y > *z0 && at.y < *z1;
    if let Some((_, height)) = FLOORS.iter().rev().find(|it| within(&it.0)) {
        return Some(*height);
    }
    if at.x.abs() < STAIRS_HALF && at.y > AVENUE[3] - 0.1 && at.y < OUTER_COURT[1] + 0.1 {
        return Some(stairs(at.y));
    }
    if at.distance(POND) < POND_ROUND {
        return Some(BASE);
    }
    let (away, turn) = round_stage(at);
    if away < SEATS[0] || (at.y > STAGE.y && away < FORESTAGE) {
        return Some(ARENA);
    }
    if away < TOP_WALK && turn < SEATS_TURN {
        return Some(seats(away));
    }
    if let Some((_, height)) = LOOKOUTS.iter().find(|it| at.distance(it.0) < LOOKOUT_ROUND) {
        return Some(*height);
    }
    let ways = WALKS.iter().map(|it| (it.near(at), it.half + 0.2)).filter(|((away, _), half)| away < half);
    ways.min_by(|a, b| a.0.0.total_cmp(&b.0.0)).map(|((_, height), _)| height)
}

/// How high the land lies at a place where nothing is built: as high as the paths, close to them.
fn open(at: Vec2) -> f32 {
    let [first, step] = ROWS;
    let across = ((at.x - first) / step).clamp(0.0, LAND.len() as f32 - 1.001);
    let after = COLUMNS.iter().position(|it| *it > at.y).unwrap_or(COLUMNS.len() - 1).max(1);
    let along = ((at.y - COLUMNS[after - 1]) / (COLUMNS[after] - COLUMNS[after - 1])).clamp(0.0, 1.0);
    let row = |it: usize| LAND[it][after - 1] + (LAND[it][after] - LAND[it][after - 1]) * along;
    let (from, to) = (row(across as usize), row(across as usize + 1));
    let share = across.fract();
    let mut height = from + (to - from) * (0.5 * share + 0.5 * smooth(share));
    for way in &WALKS {
        /// The land takes on the height of a path over so many metres.
        const EASES: f32 = 4.6;
        /// It lies a little lower than that.
        const LOWER: f32 = 0.10;
        let (away, own) = way.near(at);
        height += (own - LOWER - height) * (1.0 - smooth((away - way.half - 0.5) / EASES));
    }
    height
}

/// The top of the land, below everything that is paved.
fn top(at: Vec2) -> f32 {
    /// So far it stays out of sight below the paving. The car park and the garden lie level with the lawn beside them, so there it
    /// comes up to this far below their edges, over so many metres.
    const BELOW: f32 = 0.5;
    const EDGE: f32 = 0.05;
    const RISES: f32 = 3.0;
    /// So many metres before every other edge it gives way.
    const REACH: f32 = 3.0;
    let Some(height) = paved(at) else { return open(at) };
    let below = |height: f32, within: f32| if height == BASE { EDGE + (BELOW - EDGE) * smooth((within - 0.4) / RISES) } else { BELOW };
    let mut low = height - below(height, -beyond_paving(at));
    for ring in [0.5, 1.0] {
        for step in 0..8 {
            let there = at + Vec2::from_angle((step as f32 + ring) * std::f32::consts::FRAC_PI_4) * REACH * ring;
            low = low.min(paved(there).map_or_else(|| open(there), |it| it - below(it, 0.0)));
        }
    }
    low
}

/// How far a place lies out to sea from the edge of the cliffs. Inland it is below zero.
pub fn beyond_rim(at: Vec2) -> f32 {
    let corners = || RIM.iter().chain(&RIM_ENDS).map(|it| Vec2::from(*it));
    let mut away = f32::MAX;
    let mut inland = false;
    for (index, (from, to)) in corners().zip(corners().skip(1).chain(corners().take(1))).enumerate() {
        // The last three sides lie inland, and nothing breaks off there.
        if index + 3 < RIM.len() + RIM_ENDS.len() {
            away = away.min(beside(at, from, to).0);
        }
        if (from.y > at.y) != (to.y > at.y) && at.x < (to.x - from.x) * (at.y - from.y) / (to.y - from.y) + from.x {
            inland = !inland;
        }
    }
    if inland { -away } else { away }
}

/// The land with its cliffs, and how far behind their foot a place lies.
fn land(at: Vec2) -> (f32, f32) {
    let away = beyond_rim(at);
    let mut height = top(at);
    if away < -2.0 {
        return (height, -1.0);
    }
    let (broad, mid, small) = (waves(at, 46.0, 1.7), waves(at, 19.0, 3.1), waves(at, 8.5, 5.3));
    let mut start = 0.8 * mid + 0.45 * small;
    for (wall, (foot, wide)) in FEET.into_iter().zip(WALLS).enumerate() {
        let turn = wall as f32;
        let foot = foot + 1.4 * waves(at, 60.0, 2.0 + turn);
        let wide = wide * (1.0 + 0.3 * waves(at, 31.0, 7.0 + turn));
        let share = (away - start) / wide;
        let share = 0.65 * share.clamp(0.0, 1.0) + 0.35 * smooth(share);
        let goal = height.min(foot - 0.28 * (away - start - wide).max(0.0));
        height += (goal - height) * share;
        start += wide;
        if let Some(ledge) = LEDGES.get(wall) {
            start += (ledge * (1.0 + 0.9 * waves(at, 27.0, 11.0 + turn))).max(0.3) + (turn + 1.0) * 0.5 * (broad + 0.5 * mid + 0.6);
        }
    }
    // Broken rock lies at their foot. Then comes a shelf of reef just below the water, on which the waves turn white, and the bed
    // of the sea goes down.
    const BED: [[f32; 2]; 10] =
        [[0.0, 2.4], [4.0, 1.1], [8.0, -0.35], [13.0, -0.7], [24.0, -1.05], [33.0, -1.8], [46.0, -4.4], [62.0, -8.0], [84.0, -14.0], [110.0, -28.0]];
    let out = away - start;
    if out > 0.0 {
        height = height.min(between(&BED, out) + 0.7 * small * (-out / 14.0).exp());
    }
    (height, out)
}

/// How far the plan counts at a place against the ground of the island, from 0 to 1: it gives way where the roads come in,
/// and at both ends of the cliffs.
fn inland(at: Vec2) -> f32 {
    /// So far behind the front it begins to count, and over so many metres.
    const INLAND: [[f32; 3]; 11] = [
        [-140.0, -6.0, 18.0],
        [-100.0, -6.0, 16.0],
        [-88.0, 5.0, 10.0],
        [-30.0, 4.5, 10.0],
        [-20.0, -4.0, 12.0],
        [0.0, -8.0, 8.0],
        [18.0, -11.0, 9.0],
        [30.0, -11.0, 9.0],
        [46.0, -11.0, 9.0],
        [54.0, -11.0, 10.0],
        [90.0, -4.0, 22.0],
    ];
    let of = |number: usize| between(&INLAND.map(|it| [it[0], it[number]]), at.x);
    let front = smooth((at.y - of(1)) / of(2));
    let north = 1.0 - smooth((at.x - 126.0) / 34.0);
    let south = 1.0 - smooth((-at.x - 118.0) / 40.0);
    front * north * south
}

/// The same so many metres behind the foot of the cliffs. Below the water it changes slowly, or waves would break along a
/// line far out in the sea.
fn share(at: Vec2, out: f32) -> f32 {
    inland(at) * (1.0 - smooth((out - 30.0) / 44.0))
}

/// The ground that belongs to a place on the plan: how high it lies, and how far that counts there against the ground of the
/// island, from 0 to 1.
pub fn ground(at: Vec2) -> (f32, f32) {
    // Nobody needs to know how high it would be where it doesn't count.
    if inland(at) <= 0.0 {
        return (0.0, 0.0);
    }
    let one = |at: Vec2| {
        let (height, out) = land(at);
        (height, share(at, out))
    };
    if beyond_rim(at) < -3.0 {
        return one(at);
    }
    // A cliff that changes from one sample of the ground to the next would look like a saw: so each is an average.
    let parts = [vec2(0.38, 0.12), vec2(-0.12, 0.38), vec2(-0.38, -0.12), vec2(0.12, -0.38)].map(|it| one(at + 1.6 * it));
    let sum = parts.into_iter().fold((0.0, 0.0), |sum, it| (sum.0 + 0.25 * it.0, sum.1 + 0.25 * it.1));
    // Below paving it never gets higher by that.
    (if paved(at).is_some() { sum.0.min(land(at).0) } else { sum.0 }, sum.1)
}

/// How high the ground lies where something stands on it.
pub fn height(at: Vec2) -> f32 {
    ground(at).0
}

/// How far a place on the plan is from everything that is paved. Below zero it lies on it.
pub fn beyond_paving(at: Vec2) -> f32 {
    let area = |[x0, z0, x1, z1]: Area| {
        let out = (at - 0.5 * vec2(x0 + x1, z0 + z1)).abs() - 0.5 * vec2(x1 - x0, z1 - z0);
        out.max(Vec2::ZERO).length() + out.max_element().min(0.0)
    };
    let (away, turn) = round_stage(at);
    let arena = if turn < SEATS_TURN { away - TOP_WALK } else { away - FORESTAGE };
    let mut least = arena.min(at.distance(POND) - POND_ROUND).min(area([-STAIRS_HALF, AVENUE[3], STAIRS_HALF, OUTER_COURT[1]]));
    for (floor, _) in FLOORS {
        least = least.min(area(floor));
    }
    for (middle, half, _) in HALLS {
        least = least.min(area([middle.x - half.x, middle.y - half.y, middle.x + half.x, middle.y + half.y]));
    }
    for (middle, _) in LOOKOUTS {
        least = least.min(at.distance(middle) - LOOKOUT_ROUND);
    }
    for way in &WALKS {
        least = least.min(way.near(at).0 - way.half);
    }
    least
}

fn into() -> Vec2 {
    let (sin, cos) = FACING.to_radians().sin_cos();
    vec2(-sin, cos)
}

/// Where a place on the plan lies in the world.
pub fn world(at: Vec2) -> Vec2 {
    let into = into();
    FRONT + vec2(-into.y, into.x) * at.x + into * at.y
}

/// And the other way round.
pub fn plan(world: Vec2) -> Vec2 {
    let (into, from) = (into(), world - FRONT);
    vec2(from.dot(vec2(-into.y, into.x)), from.dot(into))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every two metres on everything that is paved, with its height.
    fn paving() -> Vec<(Vec2, f32)> {
        let grid = (-130..130).step_by(2).flat_map(|x| (3..204).step_by(2).map(move |z| vec2(x as f32, z as f32)));
        grid.filter_map(|at| paved(at).map(|height| (at, height))).collect()
    }

    #[test]
    fn the_plan_and_the_world_belong_together() {
        let at = vec2(13.0, 57.0);
        assert!(plan(world(at)).distance(at) < 0.01);
        // North is north, and the sea is in the west.
        assert!(world(vec2(50.0, 0.0)).y < FRONT.y - 49.0 && world(vec2(0.0, 200.0)).x < FRONT.x - 199.0);
    }

    #[test]
    fn the_ground_stays_below_everything_that_is_paved() {
        let places = paving();
        assert!(places.len() > 1500, "{}", places.len());
        for (at, height) in places {
            let (ground, share) = ground(at);
            // The lawn comes up to the edges of the car park and of the garden. Everywhere else it stays far below.
            let least = if height == BASE && beyond_paving(at) > -3.2 { 0.04 } else { 0.35 };
            assert!(ground < height - least, "{at}: {ground} below {height}");
            assert!(share > 0.98 || at.y < 16.0, "{at}: {share}");
        }
    }

    /// Whoever comes to the car park sees no gap below its floor, on any side but the one where a wall holds it.
    #[test]
    fn the_floor_of_the_car_park_lies_on_the_ground() {
        let [x0, z0, x1, z1] = CAR_PARK;
        let along = |from: f32, to: f32| (0..=20).map(move |it| from + (to - from) * it as f32 / 20.0);
        let sides = along(x0, x1 - 16.0).map(|x| vec2(x, z0 - 0.4)).chain(along(z0, z1).map(|z| vec2(x0 - 0.4, z))).chain(along(PLAZA[2] + 0.5, x1 - 16.0).map(|x| vec2(x, z1 + 0.4)));
        for at in sides {
            let gap = BASE - height(at);
            assert!((0.03..0.12).contains(&gap), "{at}: {gap}");
        }
    }

    /// Nothing that one walks on hangs over the edge, and all of it is close to it somewhere.
    #[test]
    fn the_cliffs_begin_behind_everything_that_is_paved() {
        let places = paving();
        let closest = places.iter().map(|it| beyond_rim(it.0)).fold(f32::MIN, f32::max);
        assert!((-4.0..-0.8).contains(&closest), "{closest}");
        for way in WALKS.iter().filter(|it| it.guarded) {
            for [x, z, _] in &way.line[2..] {
                assert!((-9.5..-3.0).contains(&beyond_rim(vec2(*x, *z))), "{x} {z}: {}", beyond_rim(vec2(*x, *z)));
            }
        }
    }

    #[test]
    fn the_cliffs_fall_to_the_sea_and_the_island_stays_as_it_is() {
        for at in [vec2(0.0, 244.0), vec2(48.0, 160.0), vec2(-50.0, 160.0)] {
            assert!((-6.0..0.0).contains(&ground(at).0), "{at}: {}", ground(at).0);
        }
        // From the edge of the inner court it is only a few steps to the abyss.
        assert!(ground(vec2(-26.0, 180.0)).0 < 35.0 && ground(vec2(-9.4, 180.0)).0 > 64.0);
        for at in [vec2(36.0, -17.0), vec2(-61.0, -2.8), vec2(170.0, 60.0), vec2(-165.0, 40.0), vec2(0.0, 320.0), vec2(210.0, 120.0)] {
            assert!(ground(at).1 < 0.02, "{at}: {}", ground(at).1);
        }
    }

    #[test]
    fn stairs_lead_from_the_garden_to_the_court() {
        assert_eq!(stairs(60.0), BASE);
        assert!((stairs(97.0) - COURT).abs() < 1e-3);
        let steepest = (0..240).map(|it| stairs(72.0 + 0.1 * it as f32 + 0.1) - stairs(72.0 + 0.1 * it as f32)).fold(0.0, f32::max);
        assert!(steepest < 0.0575, "{steepest}");
        // On every path there is room for its steps.
        for way in &WALKS {
            for ends in way.line.windows(2) {
                let [[x0, z0, y0], [x1, z1, y1]] = [ends[0], ends[1]];
                let long = vec2(x1 - x0, z1 - z0).length();
                let run = (y1 - y0).abs() / 0.168 * TREAD;
                assert!(long > 1.12 * run, "{x0} {z0}: {long} m for {run} m of steps");
            }
        }
    }
}
