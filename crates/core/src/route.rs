//! Finds out where a new road can run. It looks for a way that is not too steep,
//! smooths it, and then chooses heights that cut and fill as little as possible.
//! Over water and deep gullies the road goes onto a bridge.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use glam::{Vec2, vec2};

use crate::profile::{self, Aim};
use crate::{
    Course, HeightField, Network, Pool, RiverPoint, Road, RoadKind, RoadPoint, STOREY, Station, right_of,
};

/// The ground that a road has to deal with.
#[derive(Clone, Copy)]
pub struct Land<'a> {
    pub heights: &'a HeightField,
    pub sea: Option<f32>,
    pub pools: &'a [Pool],
    /// The roads that are there already.
    pub roads: &'a Network,
}

/// What the road should be like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wishes {
    pub kind: RoadKind,
    pub width: f32,
    /// Rise per metre.
    pub steepest: f32,
    /// How far above water the road runs, in metres.
    pub clearance: f32,
    /// All of it stands on pillars, at the height of the clearance or above.
    pub raised: bool,
}

impl Wishes {
    pub fn of(kind: RoadKind) -> Self {
        Self {
            kind,
            width: kind.width(),
            steepest: kind.steepest(),
            clearance: match kind {
                RoadKind::Highway => 7.0,
                _ => 3.0,
            },
            raised: false,
        }
    }
}

/// A road that was planned, and what it takes to build it.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub points: Vec<RoadPoint>,
    pub length: f32,
    /// The steepest grade it has in the end, as rise per metre.
    pub steepest: f32,
    /// The radius of its tightest bend.
    pub tightest: f32,
    /// How far it cuts into the ground at most, and how high it is filled up.
    pub deepest_cut: f32,
    pub highest_fill: f32,
    /// The length of every bridge.
    pub bridges: Vec<f32>,
}

/// Metres between the places that a search tries.
const STEP: f32 = 16.0;
/// Metres between the samples of a line.
const SAMPLE: f32 = 4.0;
/// A road that stands this high above the ground needs a bridge.
const BRIDGE: f32 = 5.0;

impl Land<'_> {
    /// Height of the water at a place, if there is any.
    fn water(&self, place: Vec2) -> Option<f32> {
        let ground = self.heights.height(place.x, place.y);
        let pools = self.pools.iter();
        let pools = pools.filter(|pool| ground < pool.surface && pool.covers(place));
        let lake = pools.map(|pool| pool.surface).fold(f32::MIN, f32::max);
        let level = lake.max(self.sea.unwrap_or(f32::MIN));
        if ground < level {
            return Some(level);
        }
        // A road over a river needs a bridge, even where its bed is shallow.
        self.roads.river_at(place).map(|(surface, _)| surface)
    }

    /// Where a road begins or ends: on another road if there is one, or else
    /// just there. The second place makes the new road leave the other one at a
    /// right angle, towards a third place.
    fn joint(&self, place: Vec2, towards: Vec2) -> Joint {
        const CLOSE: f32 = 5.0;
        let near = self.roads.at(place).filter(|near| near.edge < CLOSE);
        let Some(near) = near else {
            return Joint {
                place,
                height: None,
                stub: None,
                leave: None,
            };
        };
        let way = &self.roads.ways[near.way];
        let station = near.station;
        // At the end of a road the new one simply goes on.
        let left = (way.course.length - near.along).min(near.along);
        let right = right_of(station.ahead);
        let side = (towards - station.place).dot(right);
        let out = if side < 0.0 { -right } else { right };
        let at_end = left <= 2.0 * way.half;
        let onward = if near.along > 0.5 * way.course.length {
            station.ahead
        } else {
            -station.ahead
        };
        Joint {
            place: station.place,
            height: Some(station.height),
            stub: (!at_end).then(|| station.place + out * (way.half + 12.0)),
            leave: at_end.then_some(onward),
        }
    }
}

struct Joint {
    place: Vec2,
    height: Option<f32>,
    stub: Option<Vec2>,
    /// At the end of a road: the way it went on, which the new one keeps.
    leave: Option<Vec2>,
}

/// Looks for a way from each place to the next one.
pub fn find(land: &Land<'_>, through: &[Vec2], wishes: &Wishes) -> Result<Plan, String> {
    let joints = joints(land, through)?;
    let line = &joints.line;
    let (first, last) = (
        usize::from(joints.stubs[0]),
        line.len() - 1 - usize::from(joints.stubs[1]),
    );
    // Next to another road it goes straight, and the search begins behind that.
    let mut whole: Vec<Vec2> = line[..=first].to_vec();
    let mut heading = joints.stubs[0].then(|| line[1] - line[0]).or(joints.leave);
    let arrive = joints.stubs[1].then(|| line[last + 1] - line[last]);
    for leg in first..last {
        let arrive = arrive.filter(|_| leg + 1 == last);
        let way = search(land, [line[leg], line[leg + 1]], [heading, arrive], wishes)?;
        whole.extend(&way[1..]);
        heading = Some(way[way.len() - 1] - way[way.len() - 2]);
    }
    whole.extend(&line[last + 1..]);
    let keep = [&line[..=first], &line[last..]].concat();
    let line = Line::of(smoothed(&whole, &keep, wishes));
    plan(land, line, Some(joints.ends), wishes, &|_| 0.0)
}

/// Runs straight through the places, in a smooth curve.
pub fn direct(land: &Land<'_>, through: &[Vec2], wishes: &Wishes) -> Result<Plan, String> {
    let Joints { line, ends, .. } = joints(land, through)?;
    let level: Vec<(Vec2, f32)> = line.iter().map(|&place| (place, 0.0)).collect();
    let whole = sampled(&Course::through(&level), [line[0], line[line.len() - 1]]);
    plan(land, Line::of(whole), Some(ends), wishes, &|_| 0.0)
}

/// Runs exactly along a line, which may leave and join other roads in their own
/// direction, as the ramps of a highway do. `ends` are the heights of the roads
/// it meets.
pub fn along(
    land: &Land<'_>,
    line: &[Vec2],
    ends: [Option<f32>; 2],
    wishes: &Wishes,
) -> Result<Plan, String> {
    if line.len() < 2 || line.iter().any(|place| !place.is_finite()) {
        return Err("a road needs at least two places".into());
    }
    plan(land, Line::of(resampled(line, SAMPLE)), Some(ends), wishes, &|_| 0.0)
}

/// Gives a road new heights that suit the ground as it is now, and new bridges.
/// Where it meets other roads, it keeps to theirs. Its course stays the same.
pub fn follow_ground(land: &Land<'_>, road: &Road, wishes: &Wishes) -> Result<Plan, String> {
    level_out(land, road, wishes, &|_| 0.0)
}

/// The same, on an embankment that may be higher at some places than at others.
pub fn level_out(
    land: &Land<'_>,
    road: &Road,
    wishes: &Wishes,
    embankment: &dyn Fn(Vec2) -> f32,
) -> Result<Plan, String> {
    const APART: f32 = 2.0;
    let course = road.course();
    if course.length < 1.0 {
        return Err("a road needs at least two places".into());
    }
    let mut line = Line::default();
    let last = course.points.len() - 1;
    for (index, pair) in course.points.windows(2).enumerate() {
        let long = pair[1] - pair[0];
        if long < 0.05 {
            continue;
        }
        line.add(road.points[index].place, true);
        let parts = (long / APART).ceil() as usize;
        for part in 1..parts {
            let along = pair[0] + long * part as f32 / parts as f32;
            line.add(course.at(along).place, false);
        }
    }
    line.add(road.points[last].place, true);
    plan(land, line, None, wishes, embankment)
}

type Ends = [Option<f32>; 2];

/// The places that a road runs through, with both of its ends on the roads
/// they touch.
struct Joints {
    line: Vec<Vec2>,
    /// The heights of the roads at both ends.
    ends: Ends,
    /// Whether the line has an extra place behind its start, and before its end.
    stubs: [bool; 2],
    /// Which way it leaves its start, if that is the end of another road.
    leave: Option<Vec2>,
}

fn joints(land: &Land<'_>, through: &[Vec2]) -> Result<Joints, String> {
    if through.iter().any(|place| !place.is_finite()) {
        return Err("a place is not a number".into());
    }
    let [first, .., last] = through else {
        return Err("a road needs at least two places".into());
    };
    let (start, end) = (
        land.joint(*first, through[1]),
        land.joint(*last, through[through.len() - 2]),
    );
    if start.place.distance(end.place) < 4.0 && through.len() == 2 {
        return Err("both ends are at the same place".into());
    }
    let inner = through[1..through.len() - 1].iter().copied();
    let line = std::iter::once(start.place)
        .chain(start.stub)
        .chain(inner)
        .chain(end.stub)
        .chain([end.place]);
    Ok(Joints {
        line: line.collect(),
        ends: [start.height, end.height],
        stubs: [start.stub.is_some(), end.stub.is_some()],
        leave: start.leave,
    })
}

/// A place that a search has reached with some heading, ordered by how long the
/// way through it is.
struct Open {
    estimate: f32,
    state: usize,
}

impl PartialEq for Open {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Open {}
impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Open {
    fn cmp(&self, other: &Self) -> Ordering {
        // The heap gives back the largest first.
        other.estimate.total_cmp(&self.estimate)
    }
}

/// All directions that a step of at most three squares can take.
fn ways() -> Vec<(i32, i32)> {
    let all = (-3..=3).flat_map(|y| (-3..=3).map(move |x| (x, y)));
    let shortest = |&(x, y): &(i32, i32)| {
        let shares = |by: i32| x % by == 0 && y % by == 0;
        (x, y) != (0, 0) && !shares(2) && !shares(3)
    };
    all.filter(shortest).collect()
}

/// The easiest way from one place to another (A*, Hart, Nilsson and Raphael,
/// 1968). It knows which way it is heading, so it never turns more sharply than
/// such a road can. Headings for the start and the end are only kept roughly.
fn search(
    land: &Land<'_>,
    [from, to]: [Vec2; 2],
    [leave, arrive]: [Option<Vec2>; 2],
    wishes: &Wishes,
) -> Result<Vec<Vec2>, String> {
    let distance = from.distance(to);
    let step = if distance < 3000.0 { STEP } else { 1.5 * STEP };
    if distance < 3.0 * step {
        return Ok(vec![from, to]);
    }
    // Ways around mountains need room to either side.
    let room = (0.5 * distance).clamp(300.0, 2000.0);
    let half = 0.5 * land.heights.size() - 1.0;
    let low = (from.min(to) - room).max(Vec2::splat(-half));
    // The start lies on the grid.
    let low = from - ((from - low) / step).floor() * step;
    let high = (from.max(to) + room).min(Vec2::splat(half));
    let count = ((high - low) / step).floor().as_usizevec2() + 1;
    let inside = |place: Vec2| place.cmpge(low).all() && place.cmple(high).all();
    if !inside(from) || !inside(to) {
        return Err("a road can't run outside the world".into());
    }
    let place = |node: usize| low + vec2((node % count.x) as f32, (node / count.x) as f32) * step;
    let nodes = count.x * count.y;
    let height = |at: Vec2| land.heights.height(at.x, at.y);
    let heights: Vec<f32> = (0..nodes).map(|node| height(place(node))).collect();
    let closest = |at: Vec2| {
        let cell = ((at - low) / step).round().as_usizevec2().min(count - 1);
        cell.y * count.x + cell.x
    };
    let (start, goal) = (closest(from), closest(to));

    // Water and other roads make a place expensive.
    let dear = |node: usize| {
        let at = place(node);
        let mut factor = 1.0;
        if let Some(sea) = land.sea {
            let above = heights[node] - sea;
            factor *= match above {
                _ if above < 0.8 => 14.0,
                _ if above < 3.0 => 1.8,
                _ => 1.0,
            };
        }
        let mut pools = land.pools.iter();
        if pools.any(|pool| heights[node] < pool.surface && pool.covers(at)) {
            factor *= 14.0;
        }
        let ends = at.distance(from).min(at.distance(to));
        if ends > 70.0 && land.roads.at(at).is_some_and(|near| near.edge < 8.0) {
            factor *= 5.0;
        }
        factor
    };

    let ways = ways();
    let count_ways = ways.len();
    let steps: Vec<Vec2> = ways
        .iter()
        .map(|&(x, y)| vec2(x as f32, y as f32) * step)
        .collect();
    // Which step can follow which, and how much worse that is than going straight.
    let radius = 0.85 * wishes.kind.tightest();
    let turns: Vec<f32> = steps
        .iter()
        .flat_map(|a| steps.iter().map(move |b| (*a, *b)))
        .map(|(a, b)| {
            let angle = a.angle_to(b).abs();
            let chord = 0.5 * (a.length() + b.length());
            // Long steps would allow a U-turn at once, so no step turns more than
            // this, and a hairpin takes several.
            let most = (2.0 * (chord / (2.0 * radius)).min(1.0).asin()).min(0.9);
            if angle <= most + 0.02 {
                9.0 * angle * angle
            } else {
                f32::INFINITY
            }
        })
        .collect();

    // Smoothing cuts corners, which makes the way shorter and steeper. Without
    // something in reserve the road would fall behind the ground on a long climb.
    let gentle = 0.82 * wishes.steepest;
    let price = |node: usize, next: usize, way: usize, factor: f32| {
        let long = steps[way].length();
        let there = place(node) + 0.5 * steps[way];
        let halfway = height(there);
        let rise = (heights[next] - halfway).abs();
        let rise = 2.0 * rise.max((halfway - heights[node]).abs()) / long / gentle;
        // A little too steep can be cut and filled. Much too steep can't.
        let over = (rise - 1.0).max(0.0);
        let climb = 1.2 * rise.min(1.0).powi(2) + 10.0 * over + 30.0 * over * over;
        // On a slope that falls to the side, half of the road has to be dug out.
        let right = right_of(steps[way] / long) * STEP;
        let aside = (height(there + right) - height(there - right)).abs() / (2.0 * STEP);
        long * (1.0 + climb + 2.2 * aside * aside) * factor
    };

    const NONE: u8 = u8::MAX;
    let mut cost = vec![f32::MAX; nodes * count_ways];
    let mut before = vec![NONE; nodes * count_ways];
    let mut prices = vec![0.0_f32; nodes * count_ways];
    let mut factors = vec![0.0_f32; nodes];
    let mut done = vec![false; nodes * count_ways];
    let mut open = BinaryHeap::new();
    // Standing at the start it has no heading yet, or any that is close enough.
    let fits = |wanted: Option<Vec2>, way: usize| {
        wanted.is_none_or(|wanted| wanted.angle_to(steps[way]).abs() < 0.75)
    };
    for way in (0..count_ways).filter(|&way| fits(leave, way)) {
        cost[start * count_ways + way] = 0.0;
        open.push(Open {
            estimate: 0.0,
            state: start * count_ways + way,
        });
    }
    let mut end = None;
    while let Some(Open { state, .. }) = open.pop() {
        if std::mem::replace(&mut done[state], true) {
            continue;
        }
        let (node, heading) = (state / count_ways, state % count_ways);
        if node == goal && fits(arrive, heading) {
            end = Some(state);
            break;
        }
        let (x, y) = ((node % count.x) as i32, (node / count.x) as i32);
        for (way, &(dx, dy)) in ways.iter().enumerate() {
            let turn = turns[heading * count_ways + way];
            // At the very start the first step decides about the heading.
            let turn = match (node == start, heading == way) {
                (true, false) => continue,
                (true, true) => 0.0,
                (false, _) => turn,
            };
            let (nx, ny) = (x + dx, y + dy);
            if turn.is_infinite() || nx < 0 || ny < 0 {
                continue;
            }
            if nx >= count.x as i32 || ny >= count.y as i32 {
                continue;
            }
            let next = ny as usize * count.x + nx as usize;
            let reached = next * count_ways + way;
            if done[reached] {
                continue;
            }
            let edge = node * count_ways + way;
            if prices[edge] == 0.0 {
                if factors[next] == 0.0 {
                    factors[next] = dear(next);
                }
                prices[edge] = price(node, next, way, factors[next]);
            }
            let total = cost[state] + prices[edge] + turn;
            if total < cost[reached] {
                cost[reached] = total;
                before[reached] = heading as u8;
                open.push(Open {
                    estimate: total + place(next).distance(to),
                    state: reached,
                });
            }
        }
    }
    let mut state = end.ok_or("no way was found")?;
    let mut line = vec![place(goal)];
    loop {
        let (node, heading) = (state / count_ways, state % count_ways);
        let (dx, dy) = ways[heading];
        let last = node as i64 - i64::from(dy) * count.x as i64 - i64::from(dx);
        if before[state] == NONE || last as usize == start {
            break;
        }
        line.push(place(last as usize));
        state = last as usize * count_ways + usize::from(before[state]);
    }
    line.push(from);
    // The goal hardly ever does, so the last stretch moves over to it.
    let off = to - place(goal);
    let moving = line.len().min(9) - 1;
    for (index, place) in line.iter_mut().enumerate().take(moving) {
        let t = 1.0 - index as f32 / moving as f32;
        *place += off * t * t * (3.0 - 2.0 * t);
    }
    line.reverse();
    Ok(line)
}

/// A line with a place every few metres.
fn resampled(line: &[Vec2], step: f32) -> Vec<Vec2> {
    let mut result = vec![line[0]];
    let mut left = step;
    for pair in line.windows(2) {
        let long = pair[0].distance(pair[1]);
        let mut at = left;
        while at < long {
            result.push(pair[0].lerp(pair[1], at / long));
            at += step;
        }
        left = at - long;
    }
    let last = line[line.len() - 1];
    if result
        .last()
        .is_some_and(|it| it.distance(last) < 0.5 * step)
        && result.len() > 1
    {
        result.pop();
    }
    result.push(last);
    result
}

/// Takes the corners of the search's grid out of a line. It stays close to
/// where it was, and goes on through the places in `keep`.
fn smoothed(line: &[Vec2], keep: &[Vec2], wishes: &Wishes) -> Vec<Vec2> {
    const SPACE: f32 = 8.0;
    // Wider bends for faster roads. Too much of it would pull serpentines apart.
    let (rounds, most) = match wishes.kind {
        RoadKind::Highway => (900, 60.0),
        RoadKind::Main => (36, 7.0),
        RoadKind::Street => (20, 5.0),
        RoadKind::Lane => (20, 5.0),
    };
    let original = resampled(line, SPACE);
    let count = original.len();
    let fixed: Vec<bool> = (0..count)
        .map(|index| {
            index == 0
                || index + 1 == count
                || keep
                    .iter()
                    .any(|it| it.distance(original[index]) < 0.5 * SPACE)
        })
        .collect();
    let mut places = original.clone();
    for _ in 0..rounds {
        let last = places.clone();
        for index in 1..count - 1 {
            if fixed[index] {
                continue;
            }
            let middle = 0.5 * (last[index - 1] + last[index + 1]);
            let moved = last[index].lerp(middle, 0.6);
            places[index] = original[index] + (moved - original[index]).clamp_length_max(most);
        }
    }
    // Bends that are smooth between the remaining corners, too.
    let level: Vec<(Vec2, f32)> = places.iter().map(|&place| (place, 0.0)).collect();
    sampled(&Course::through(&level), [places[0], places[count - 1]])
}

/// Places along a course, with its exact ends.
fn sampled(course: &Course, ends: [Vec2; 2]) -> Vec<Vec2> {
    let steps = (course.length / SAMPLE).ceil().max(1.0) as usize;
    let inner = (1..steps).map(|step| course.length * step as f32 / steps as f32);
    let inner = inner.map(|along| course.at(along).place);
    std::iter::once(ends[0])
        .chain(inner)
        .chain([ends[1]])
        .collect()
}

/// The places that a road runs through, close together.
#[derive(Clone, Debug, Default)]
struct Line {
    places: Vec<Vec2>,
    /// Those that stay a point of the road.
    kept: Vec<bool>,
}

impl Line {
    fn of(places: Vec<Vec2>) -> Self {
        let mut kept = vec![false; places.len()];
        if let [first, .., last] = &mut kept[..] {
            (*first, *last) = (true, true);
        }
        Self { places, kept }
    }

    fn add(&mut self, place: Vec2, kept: bool) {
        self.places.push(place);
        self.kept.push(kept);
    }

    /// Which way it leads at one of its places.
    fn ahead(&self, index: usize) -> Vec2 {
        let last = self.places.len() - 1;
        let step = self.places[(index + 1).min(last)] - self.places[index.saturating_sub(1)];
        step.normalize_or(Vec2::X)
    }
}

/// Where a line meets a road that is there already.
#[derive(Clone, Copy, Debug)]
struct Meeting {
    /// Which of its places it is.
    index: usize,
    height: f32,
    /// If it goes on in the other road: how much that rises with every metre, in
    /// the direction of the line.
    grade: Option<f32>,
    /// So many metres around it the line is nearly level.
    landing: f32,
}

impl Meeting {
    /// A road that leads away from another one follows its surface at first.
    fn new(line: &Line, index: usize, on: Station, half: f32, at_end: bool) -> Self {
        const LANDING: f32 = 11.0;
        let ahead = line.ahead(index);
        let same_way = ahead.dot(on.ahead);
        let onward = at_end && same_way.abs() > 0.9;
        let across = ahead.perp_dot(on.ahead).abs() > 0.35;
        Self {
            index,
            height: on.height,
            grade: onward.then(|| on.grade * same_way.signum()),
            landing: if across { half + LANDING } else { 0.0 },
        }
    }
}

/// Finds where a line meets roads that matter as much as itself or more, and
/// gives it a place exactly there. `wanted` is about how high it will be, so that
/// roads far above or below it do not count.
fn meetings(
    line: &mut Line,
    roads: &Network,
    ends: Option<Ends>,
    wishes: &Wishes,
    wanted: &dyn Fn(Vec2) -> f32,
) -> Vec<Meeting> {
    let level = |on: &Station| (on.height - wanted(on.place)).abs() < STOREY + 1.0;
    let mut found: Vec<Meeting> = Vec::new();
    // At its ends.
    for (end, index) in [0, line.places.len() - 1].into_iter().enumerate() {
        let place = line.places[index];
        let height = ends.and_then(|ends| ends[end]);
        let near = roads.roads_at(place).filter(|it| it.edge < 1.5);
        let near = near.map(|it| {
            let way = &roads.ways[it.way];
            (it.across.abs(), way, it.along, way.course.at(it.along))
        });
        let near = near.filter(|(_, _, _, on)| match height {
            Some(height) => (on.height - height).abs() < 0.05,
            None => ends.is_none() && level(on),
        });
        match near.min_by(|a, b| a.0.total_cmp(&b.0)) {
            Some((_, way, along, on)) => {
                let at_end = along.min(way.course.length - along) < 2.0;
                found.push(Meeting::new(line, index, on, way.half, at_end));
            }
            None => found.extend(height.map(|height| Meeting { index, height, grade: None, landing: 0.0 })),
        }
    }
    if wishes.kind == RoadKind::Highway {
        return found;
    }
    // Between them, wherever it changes to the other side of a road.
    let last = line.places.len() - 1;
    let joined = [found.iter().any(|it| it.index == 0), found.iter().any(|it| it.index == last)];
    let sides = |place: Vec2| -> Vec<(usize, f32, f32)> {
        let near = roads.roads_at(place).filter(|it| it.edge < 4.0);
        let near = near.filter(|it| roads.ways[it.way].kind.rank() >= wishes.kind.rank());
        near.map(|it| (it.way, it.along, it.across)).collect()
    };
    let mut crossings: Vec<(usize, f32, usize, f32)> = Vec::new();
    let mut before = sides(line.places[0]);
    for index in 1..=last {
        let now = sides(line.places[index]);
        for &(way, along, across) in &now {
            let Some(old) = before.iter().find(|it| it.0 == way) else { continue };
            if old.2.signum() == across.signum() {
                continue;
            }
            let share = old.2.abs() / (old.2.abs() + across.abs()).max(1e-4);
            let there = old.1 + (along - old.1) * share;
            crossings.push((index, share, way, there));
        }
        before = now;
    }
    for &(index, share, way, there) in crossings.iter().rev() {
        let way = &roads.ways[way];
        let on = way.course.at(there);
        let place = line.places[index - 1].lerp(line.places[index], share);
        // Its ends have met theirs already.
        let close = |end: usize| joined[end] && place.distance(line.places[[0, last][end].min(line.places.len() - 1)]) < 4.0;
        let beside = on.place.distance(place) > 0.5 * wishes.width + 1.0;
        if close(0) || place.distance(*line.places.last().expect("it has places")) < 4.0 && joined[1] || beside || !level(&on) {
            continue;
        }
        let near = |other: usize| line.places[other].distance(place) < 0.8;
        let index = if near(index - 1) {
            index - 1
        } else if near(index) {
            index
        } else {
            line.places.insert(index, place);
            line.kept.insert(index, true);
            for it in &mut found {
                it.index += usize::from(it.index >= index);
            }
            index
        };
        line.kept[index] = true;
        if found.iter().all(|it| it.index != index) {
            let at_end = there.min(way.course.length - there) < 2.0;
            found.push(Meeting { grade: None, ..Meeting::new(line, index, on, way.half, at_end) });
        }
    }
    found.sort_by_key(|it| it.index);
    found
}

/// What the ground is like along a line.
struct Below {
    /// Over its whole width, so that no single bump decides.
    natural: Vec<f32>,
    /// The same, but without what the rivers take away.
    ground: Vec<f32>,
    /// The height of the water, where there is any.
    water: Vec<Option<f32>>,
}

impl Below {
    fn new(land: &Land<'_>, line: &Line, width: f32) -> Self {
        let mut below = Self { natural: Vec::new(), ground: Vec::new(), water: Vec::new() };
        for (index, &place) in line.places.iter().enumerate() {
            let aside = right_of(line.ahead(index));
            let height = |at: Vec2| land.heights.height(at.x, at.y);
            let sides = [place, place + aside * 0.4 * width, place - aside * 0.4 * width];
            let natural = 0.5 * height(sides[0]) + 0.25 * (height(sides[1]) + height(sides[2]));
            // Rivers may touch it on one side only.
            let reach = 0.5 * width + 0.6;
            let edges = [place, place + aside * reach, place - aside * reach];
            let bank = edges.iter().filter_map(|&it| land.roads.bank(it));
            let water = edges.iter().filter_map(|&it| land.water(it));
            below.natural.push(natural);
            below.ground.push(bank.fold(natural, f32::min));
            below.water.push(water.reduce(f32::max));
        }
        below
    }
}

/// How sharply a road may bend up and down: how much its rise per metre changes
/// with every metre at most.
fn sharpest(kind: RoadKind) -> f32 {
    1.0 / match kind {
        RoadKind::Highway => 1500.0,
        RoadKind::Main => 260.0,
        RoadKind::Street => 150.0,
        RoadKind::Lane => 90.0,
    }
}

/// Chooses heights along a line, and where it needs bridges.
fn plan(
    land: &Land<'_>,
    mut line: Line,
    ends: Option<Ends>,
    wishes: &Wishes,
    embankment: &dyn Fn(Vec2) -> f32,
) -> Result<Plan, String> {
    let half = 0.5 * land.heights.size();
    if line.places.iter().any(|at| at.abs().max_element() > half) {
        return Err("a road can't run outside the world".into());
    }
    let wanted = |at: Vec2| land.heights.height(at.x, at.y) + embankment(at);
    let meetings = meetings(&mut line, land.roads, ends, wishes, &wanted);
    let count = line.places.len();
    let steps: Vec<f32> = line.places.windows(2).map(|pair| pair[0].distance(pair[1]).max(1e-2)).collect();
    let stations: Vec<f32> = std::iter::once(0.0)
        .chain(steps.iter().scan(0.0, |sum, step| {
            *sum += step;
            Some(*sum)
        }))
        .collect();
    let below = Below::new(land, &line, wishes.width);
    let bend = sharpest(wishes.kind);

    let mut aims: Vec<Aim> = (0..count)
        .map(|index| {
            let place = line.places[index];
            let (natural, water) = (below.natural[index], below.water[index]);
            // A river goes under it, whatever it did to the ground.
            let cut = water.is_some() || below.ground[index] < natural - 0.3;
            let mut aim = Aim {
                height: natural + embankment(place),
                weight: if cut && !wishes.raised { 0.0 } else { 1.0 },
                least: water.map_or(f32::MIN, |level| level + wishes.clearance),
                fixed: None,
                steepest: wishes.steepest,
            };
            if wishes.raised {
                aim.least = land.sea.unwrap_or(f32::MIN).max(natural) + wishes.clearance;
                aim.height = aim.height.max(aim.least);
            }
            aim
        })
        .collect();
    for (index, at) in [(0, 0), (1, count - 1)] {
        // Without another road it ends on the ground, even beside water.
        if meetings.iter().all(|it| it.index != at) && (wishes.raised || below.water[at].is_some()) {
            let _ = index;
            aims[at].fixed = Some(below.natural[at].max(below.water[at].unwrap_or(f32::MIN)));
        }
    }
    for meeting in &meetings {
        aims[meeting.index].fixed = Some(meeting.height);
        if let Some(grade) = meeting.grade {
            let next = if meeting.index == 0 { 1 } else { meeting.index - 1 };
            let along = stations[next] - stations[meeting.index];
            aims[next].fixed.get_or_insert(meeting.height + grade * along);
        }
        for (index, aim) in aims.iter_mut().enumerate() {
            if (stations[index] - stations[meeting.index]).abs() < meeting.landing {
                aim.steepest = aim.steepest.min(0.045);
            }
        }
    }
    // If fixed heights are too far apart, it has to be steeper than wanted.
    let fixed: Vec<(usize, f32)> = (0..count).filter_map(|at| Some((at, aims[at].fixed?))).collect();
    let mut needed = 0.0_f32;
    for pair in fixed.windows(2) {
        let ((from, low), (to, high)) = (pair[0], pair[1]);
        let rise = 1.15 * (high - low).abs() / (stations[to] - stations[from]);
        for aim in &mut aims[from..to] {
            aim.steepest = aim.steepest.max(rise);
        }
        needed = needed.max(rise);
    }
    // Nor can it be high above water right behind a place with a fixed height.
    for &(at, height) in &fixed {
        for (index, aim) in aims.iter_mut().enumerate() {
            let away = (stations[index] - stations[at]).abs();
            let grade = wishes.steepest.max(needed);
            let gentle = grade / bend;
            let climb = if away < gentle { 0.5 * bend * away * away } else { grade * (away - 0.5 * gentle) };
            aim.least = aim.least.min(height + 0.9 * climb);
        }
    }

    // Long bridges have higher beams, and need more room above the water.
    const LONG: f32 = 46.0;
    let mut heights = profile::heights(&aims, &steps, bend);
    let mut bridge = bridges(&heights, &below, &stations);
    let mut higher = false;
    for run in runs(&bridge).into_iter().filter(|run| run.2 && stations[run.1] - stations[run.0] > LONG) {
        for (aim, water) in aims[run.0..=run.1].iter_mut().zip(&below.water[run.0..=run.1]) {
            if water.is_some() && wishes.kind != RoadKind::Highway && aim.fixed.is_none() {
                aim.least += 0.9;
                higher = true;
            }
        }
    }
    if higher {
        heights = profile::heights(&aims, &steps, bend);
        bridge = bridges(&heights, &below, &stations);
    }

    // The finished curve is a little steeper than its points here and there. If
    // that is too much, they have to keep more distance from the limit.
    let limits: Vec<f32> = aims.iter().map(|aim| aim.steepest).collect();
    let mut share = 1.0;
    let (points, course) = loop {
        let points = fitted(&line, &heights, &bridge);
        let outline: Vec<(Vec2, f32)> = points.iter().map(|it| (it.place, it.height)).collect();
        let course = Course::through(&outline);
        if course.steepest() < 1.04 * wishes.steepest.max(needed) || share < 0.8 {
            break (points, course);
        }
        share *= 0.94;
        for (aim, limit) in aims.iter_mut().zip(&limits) {
            aim.steepest = share * limit;
        }
        heights = profile::heights(&aims, &steps, bend);
        bridge = bridges(&heights, &below, &stations);
    };
    let mut lengths: Vec<f32> = Vec::new();
    let mut last_one = false;
    for (index, pair) in course.points.windows(2).enumerate() {
        let on = points[index].bridge;
        match lengths.last_mut() {
            Some(length) if on && last_one => *length += pair[1] - pair[0],
            _ if on => lengths.push(pair[1] - pair[0]),
            _ => {}
        }
        last_one = on;
    }
    let dry = (0..count).filter(|&index| !bridge[index]);
    let gaps: Vec<f32> = dry.map(|index| heights[index] - below.natural[index]).collect();
    Ok(Plan {
        length: course.length,
        steepest: course.steepest(),
        tightest: course.tightest(),
        deepest_cut: gaps.iter().fold(0.0, |most: f32, gap| most.max(-gap)),
        highest_fill: gaps.iter().fold(0.0, |most: f32, gap| most.max(*gap)),
        bridges: lengths,
        points,
    })
}

/// Stretches of the same value, with their first and last index.
fn runs(values: &[bool]) -> Vec<(usize, usize, bool)> {
    let mut runs: Vec<(usize, usize, bool)> = Vec::new();
    for (index, &on) in values.iter().enumerate() {
        match runs.last_mut() {
            Some(run) if run.2 == on => run.1 = index,
            _ => runs.push((index, index, on)),
        }
    }
    runs
}

/// Where a road needs bridges: from where it leaves the ground to where it
/// comes back.
fn bridges(heights: &[f32], below: &Below, stations: &[f32]) -> Vec<bool> {
    /// How high a road may stand where a bridge begins: on a bank next to water,
    /// and elsewhere.
    const ABUTMENT: [f32; 2] = [1.0, 0.35 * BRIDGE];
    let count = heights.len();
    let gap = |index: usize| heights[index] - below.ground[index];
    let high = |index: usize| {
        let bank = below.ground[index] < below.natural[index] - 0.3;
        gap(index) > if bank { ABUTMENT[0] } else { ABUTMENT[1] }
    };
    let mut bridge: Vec<bool> = (0..count)
        .map(|index| below.water[index].is_some() || gap(index) > BRIDGE)
        .collect();
    for index in 1..count {
        bridge[index] |= bridge[index - 1] && high(index);
    }
    for index in (0..count - 1).rev() {
        bridge[index] |= bridge[index + 1] && high(index);
    }
    // Short stretches of ground between two bridges are not worth it, and a
    // very short bridge isn't either.
    let runs = runs(&bridge);
    let last = runs.len() - 1;
    for (place, &(from, to, on)) in runs.iter().enumerate() {
        let metres = stations[(to + 1).min(count - 1)] - stations[from];
        let inner = place > 0 && place < last;
        let wet = below.water[from..=to].iter().any(Option::is_some);
        if (!on && inner && metres < 24.0) || (on && metres < 10.0 && !wet) {
            bridge[from..=to].fill(!on);
        }
    }
    bridge
}

/// As few points as it takes for a road to run along a line at the given heights:
/// one more wherever the road is furthest from it, until it is close enough.
fn fitted(line: &Line, heights: &[f32], bridge: &[bool]) -> Vec<RoadPoint> {
    /// How far it may be off to the side, and up or down, in metres.
    const ASIDE: f32 = 0.3;
    const OFF: f32 = 0.05;
    /// Points are at least this far apart.
    const APART: f32 = 5.0;
    let last = line.places.len() - 1;
    let mut stations = vec![0.0; last + 1];
    for index in 1..=last {
        stations[index] = stations[index - 1] + line.places[index].distance(line.places[index - 1]);
    }
    // Bridges begin and end exactly at a point, and nothing else is close to it.
    let mut kept = line.kept.clone();
    let ends: Vec<usize> = (1..=last)
        .filter(|&index| bridge[index] != bridge[index - 1])
        .map(|index| if bridge[index] { index - 1 } else { index })
        .collect();
    for &end in &ends {
        for index in 1..last {
            if (stations[index] - stations[end]).abs() < APART && !ends.contains(&index) {
                kept[index] = false;
            }
        }
        kept[end] = true;
    }
    (kept[0], kept[last]) = (true, true);
    let points = |kept: &[bool]| -> Vec<usize> { (0..=last).filter(|&index| kept[index]).collect() };
    for _ in 0..60 {
        let chosen = points(&kept);
        let outline: Vec<(Vec2, f32)> = chosen.iter().map(|&it| (line.places[it], heights[it])).collect();
        let course = Course::through(&outline);
        let mut added = false;
        for (span, pair) in chosen.windows(2).enumerate() {
            let (from, to) = (course.points[span], course.points[span + 1]);
            let mut worst = (1.0, 0);
            for index in pair[0] + 1..pair[1] {
                let room = (stations[index] - stations[pair[0]]).min(stations[pair[1]] - stations[index]);
                if room < APART {
                    continue;
                }
                let share = (stations[index] - stations[pair[0]]) / (stations[pair[1]] - stations[pair[0]]);
                let mut along = from + (to - from) * share;
                for _ in 0..3 {
                    let on = course.at(along);
                    along = (along + (line.places[index] - on.place).dot(on.ahead)).clamp(from, to);
                }
                let on = course.at(along);
                let off = (heights[index] - on.height).abs() / OFF;
                let off = off.max(on.place.distance(line.places[index]) / ASIDE);
                if off > worst.0 {
                    worst = (off, index);
                }
            }
            if worst.1 > 0 {
                kept[worst.1] = true;
                added = true;
            }
        }
        if !added {
            break;
        }
    }
    let chosen = points(&kept);
    let onto = |index: usize| {
        let next = chosen.iter().find(|&&it| it > index).copied();
        next.is_some_and(|next| (index + 1..next).any(|it| bridge[it]) || bridge[index] && bridge[next])
    };
    chosen
        .iter()
        .map(|&index| RoadPoint {
            place: line.places[index],
            height: heights[index],
            // What counts is what comes after the point.
            bridge: onto(index),
            tunnel: false,
        })
        .collect()
}

/// A moving average that leaves both ends where they are.
fn blurred(values: &[f32], reach: usize) -> Vec<f32> {
    let last = values.len() as isize - 1;
    let value = |at: isize| {
        // Beyond an end the line goes on turned around.
        if at < 0 {
            2.0 * values[0] - values[(-at).min(last) as usize]
        } else if at > last {
            2.0 * values[last as usize] - values[(2 * last - at).max(0) as usize]
        } else {
            values[at as usize]
        }
    };
    let reach = reach as isize;
    (0..=last)
        .map(|at| {
            let mut sum = 0.0;
            let mut whole = 0.0;
            for offset in -reach..=reach {
                let t = offset as f32 / (reach as f32 + 1.0);
                let weight = (1.0 - t * t).powi(2);
                sum += weight * value(at + offset);
                whole += weight;
            }
            sum / whole
        })
        .collect()
}

/// As few points as it takes to keep a line where it is (Ramer, Douglas and
/// Peucker, 1972).
fn thinned(line: &[Vec2], heights: &[f32], bridge: &[bool]) -> Vec<RoadPoint> {
    /// Never further apart, in samples.
    const APART: usize = 20;
    // A metre up or down counts as much as seven to the side, because it makes
    // the road steeper than it was meant to be.
    let at = |index: usize| line[index].extend(heights[index] * 7.0);
    let last = line.len() - 1;
    let mut kept = vec![false; line.len()];
    (kept[0], kept[last]) = (true, true);
    for index in 1..=last {
        // Bridges begin and end exactly at a point.
        kept[index] |= bridge[index] != bridge[index - 1];
    }
    let fixed: Vec<usize> = (0..=last).filter(|&index| kept[index]).collect();
    let mut spans: Vec<(usize, usize)> = fixed.windows(2).map(|it| (it[0], it[1])).collect();
    while let Some((from, to)) = spans.pop() {
        if to - from < 4 {
            continue;
        }
        let (a, b) = (at(from), at(to));
        let chord = (b - a).normalize_or_zero();
        let off = |index: usize| {
            let offset = at(index) - a;
            (offset - chord * offset.dot(chord)).length()
        };
        let worst = (from + 2..to - 1).max_by(|&i, &j| off(i).total_cmp(&off(j)));
        let Some(worst) = worst else { continue };
        let split = if off(worst) > 0.8 {
            worst
        } else if to - from > APART {
            (from + to) / 2
        } else {
            continue;
        };
        kept[split] = true;
        spans.extend([(from, split), (split, to)]);
    }
    (0..=last)
        .filter(|&index| kept[index])
        .map(|index| RoadPoint {
            place: line[index],
            height: heights[index],
            // What counts is what comes after the point.
            bridge: index < last && bridge[index] && bridge[index + 1],
            tunnel: false,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Id;

    /// Ground with a height for every place, two kilometres wide.
    fn ground(height: impl Fn(f32, f32) -> f32) -> HeightField {
        const SIDE: usize = 1025;
        let at = |index: usize| (index as f32 - 512.0) * 2.0;
        let heights = (0..SIDE * SIDE).map(|it| height(at(it % SIDE), at(it / SIDE)));
        HeightField::new(2048.0, SIDE, heights.collect())
    }

    fn plan_on(heights: &HeightField, sea: Option<f32>, ends: [(f32, f32); 2]) -> Plan {
        let roads = Network::default();
        let land = Land {
            heights,
            sea,
            pools: &[],
            roads: &roads,
        };
        let through = ends.map(Vec2::from);
        find(&land, &through, &Wishes::of(RoadKind::Main)).unwrap()
    }

    #[test]
    fn a_way_up_a_steep_slope_is_not_steep() {
        // A hill 120 m high with slopes twice as steep as a main road may be.
        let hill = ground(|x, _| (0.2 * (x + 300.0)).clamp(0.0, 120.0));
        let plan = plan_on(&hill, None, [(-500.0, 0.0), (500.0, 0.0)]);
        assert!(plan.steepest < 0.115, "{}", plan.steepest);
        assert!(plan.length > 1300.0, "it has to wind up: {}", plan.length);
        assert!(
            plan.deepest_cut < 9.0 && plan.highest_fill < 6.0,
            "{plan:?}"
        );
        assert!(plan.tightest > 8.0, "{}", plan.tightest);
        assert!(plan.bridges.is_empty(), "{:?}", plan.bridges);
        let (first, last) = (plan.points[0], plan.points[plan.points.len() - 1]);
        assert_eq!((first.place.x, last.place.x), (-500.0, 500.0));
    }

    #[test]
    fn bridges_cross_water_and_gullies() {
        // An inlet 80 m wide that goes all the way across.
        let inlet = ground(|x, _| ((x.abs() - 40.0) * 0.4).clamp(-6.0, 5.0));
        let plan = plan_on(&inlet, Some(0.0), [(-300.0, 0.0), (300.0, 20.0)]);
        assert_eq!(plan.bridges.len(), 1, "{plan:?}");
        assert!((70.0..150.0).contains(&plan.bridges[0]), "{plan:?}");
        let roads = [Road {
            id: Id(1),
            ..Road::new(RoadKind::Main, plan.points)
        }];
        let network = Network::new(&roads, 2048.0);
        let way = &network.ways[0];
        let [bridge] = &way.bridges[..] else {
            panic!("{:?}", way.bridges);
        };
        let middle = way.course.at(0.5 * (bridge.start + bridge.end));
        assert!(
            middle.place.x.abs() < 30.0 && middle.height > 2.0,
            "{middle:?}"
        );
        assert!(network.at(middle.place).unwrap().bridge);
        assert!(!network.at(way.course.at(20.0).place).unwrap().bridge);
    }

    #[test]
    fn water_is_avoided_if_there_is_a_way_around() {
        let lake = ground(|x, z| if x.hypot(z) < 150.0 { -5.0 } else { 6.0 });
        let plan = plan_on(&lake, Some(0.0), [(-400.0, 0.0), (400.0, 0.0)]);
        assert!(plan.bridges.is_empty(), "{:?}", plan.bridges);
        let closest = plan.points.iter().map(|it| it.place.length());
        assert!(closest.fold(f32::MAX, f32::min) > 150.0);
    }

    #[test]
    fn a_new_road_joins_another_one() {
        let level = ground(|x, _| 10.0 + x * 0.02);
        let main = Road::new(
            RoadKind::Main,
            [-400.0, 400.0]
                .map(|x: f32| RoadPoint {
                    place: vec2(x, 0.0),
                    height: 10.0 + x * 0.02,
                    bridge: false,
                    tunnel: false,
                })
                .into(),
        );
        let roads = Network::new(&[main], 2048.0);
        let land = Land {
            heights: &level,
            sea: None,
            pools: &[],
            roads: &roads,
        };
        let through = [vec2(100.0, 5.0), vec2(160.0, 300.0)];
        let plan = find(&land, &through, &Wishes::of(RoadKind::Lane)).unwrap();
        let first = plan.points[0];
        assert!(first.place.distance(vec2(100.0, 0.0)) < 0.01, "{first:?}");
        assert!((first.height - 12.0).abs() < 0.01);
        let course = Course::through(
            &plan
                .points
                .iter()
                .map(|it| (it.place, 0.0))
                .collect::<Vec<_>>(),
        );
        assert!(course.at(2.0).ahead.y > 0.97, "it leaves at a right angle");
    }

    #[test]
    fn the_impossible_is_refused() {
        let level = ground(|_, _| 0.0);
        let roads = Network::default();
        let land = Land {
            heights: &level,
            sea: None,
            pools: &[],
            roads: &roads,
        };
        let wishes = Wishes::of(RoadKind::Lane);
        for through in [
            vec![],
            vec![Vec2::ZERO],
            vec![Vec2::ZERO, Vec2::ZERO],
            vec![Vec2::ZERO, vec2(5000.0, 0.0)],
            vec![Vec2::ZERO, Vec2::NAN],
        ] {
            assert!(find(&land, &through, &wishes).is_err(), "{through:?}");
            assert!(direct(&land, &through, &wishes).is_err(), "{through:?}");
        }
    }
}

/// Where a river from a source runs: always the way that has to climb least,
/// which fills hollows until they spill over, until it reaches the sea, a lake,
/// another river or the edge of the world (Barnes, Lehman and Mulla, 2014).
pub fn trace_river(land: &Land<'_>, source: Vec2) -> Result<Vec<RiverPoint>, String> {
    const STEP: f32 = 8.0;
    let size = land.heights.size();
    let half = 0.5 * size;
    if source.abs().max_element() >= half {
        return Err("a river can't begin outside the world".into());
    }
    let side = (size / STEP) as usize + 1;
    let place = |node: usize| vec2((node % side) as f32, (node / side) as f32) * STEP - half;
    let height = |node: usize| {
        let at = place(node);
        land.heights.height(at.x, at.y)
    };
    let cell = ((source + half) / STEP).round().as_usizevec2();
    let start = cell.y * side + cell.x;
    let mut before = vec![u32::MAX; side * side];
    let mut open = BinaryHeap::new();
    before[start] = start as u32;
    open.push(Open {
        estimate: height(start),
        state: start,
    });
    let ends = |node: usize| {
        let at = place(node);
        let (x, y) = (node % side, node / side);
        let edge = x == 0 || y == 0 || x == side - 1 || y == side - 1;
        let far = at.distance(source) > 40.0;
        edge || (far && land.water(at).is_some())
    };
    let mut mouth = None;
    let mut steps = 0;
    while let Some(Open { state, .. }) = open.pop() {
        if ends(state) {
            mouth = Some(state);
            break;
        }
        steps += 1;
        if steps > side * side / 2 {
            break;
        }
        let (x, y) = ((state % side) as i64, (state / side) as i64);
        for (dx, dy) in [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
        ] {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= side as i64 || ny >= side as i64 {
                continue;
            }
            let next = ny as usize * side + nx as usize;
            if before[next] != u32::MAX {
                continue;
            }
            before[next] = state as u32;
            // The lowest place that the water has reached goes under next.
            open.push(Open {
                estimate: height(next),
                state: next,
            });
        }
    }
    let mouth = mouth.ok_or("the water finds no way out of here")?;
    let mut line = vec![place(mouth)];
    let mut node = mouth;
    while node != start {
        node = before[node] as usize;
        line.push(place(node));
    }
    line.reverse();
    line[0] = source;
    river_through(land, &line)
}

/// How far the water of a river lies below its banks, in metres.
const BANKS: f32 = 3.2;

/// A river through places in turn, in a smooth curve. Its water only runs
/// downhill, some metres below the land beside it: where the ground rises, it
/// cuts a deeper bed.
pub fn river_through(land: &Land<'_>, through: &[Vec2]) -> Result<Vec<RiverPoint>, String> {
    river_to(land, through, None)
}

/// The same, for a river that ends at a waterfall, whose lip has a height.
pub fn river_to(
    land: &Land<'_>,
    through: &[Vec2],
    lip: Option<f32>,
) -> Result<Vec<RiverPoint>, String> {
    if through.len() < 2 || through.iter().any(|it| !it.is_finite()) {
        return Err("a river needs at least two places".into());
    }
    let half = 0.5 * land.heights.size();
    if through.iter().any(|at| at.abs().max_element() > half) {
        return Err("a river can't run outside the world".into());
    }
    // Corners of the grid smoothed away, as for roads.
    let wishes = Wishes::of(RoadKind::Lane);
    let line = smoothed(
        &resampled(through, SAMPLE),
        &[through[0], through[through.len() - 1]],
        &wishes,
    );
    let count = line.len();
    let ground: Vec<f32> = line
        .iter()
        .map(|at| {
            let height = land.heights.height(at.x, at.y) - 0.15;
            // Where it meets the sea or a lake, at its level.
            land.water(*at).map_or(height, |level| height.max(level))
        })
        .collect();
    // Water never runs uphill. Through a hollow it could cut its bed into the
    // rise behind, or fill the hollow up to where it spills over. It does half
    // of each.
    let mut carved = ground.clone();
    for index in 1..count {
        carved[index] = carved[index].min(carved[index - 1]);
    }
    let mut filled = ground.clone();
    for index in (0..count - 1).rev() {
        filled[index] = filled[index].max(filled[index + 1]);
    }
    let middle: Vec<f32> = carved
        .iter()
        .zip(&filled)
        .map(|(a, b)| 0.5 * (a + b))
        .collect();
    // From its source on it digs itself in, until it lies well below both banks.
    let mut run = vec![0.0; count];
    for index in 1..count {
        run[index] = run[index - 1] + line[index].distance(line[index - 1]);
    }
    let sunk: Vec<f32> = (0..count)
        .map(|index| {
            let (before, behind) = (index.saturating_sub(1), (index + 1).min(count - 1));
            let aside = right_of((line[behind] - line[before]).normalize_or(Vec2::X));
            let beside = [-13.0, -8.0, 8.0, 13.0].map(|metres| {
                let at = line[index] + aside * metres;
                land.heights.height(at.x, at.y)
            });
            let bank = beside.into_iter().fold(f32::MAX, f32::min);
            let ease = |metres: f32| {
                let t = (metres / 60.0).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            };
            let mut share = ease(run[index]);
            if lip.is_some() {
                share *= ease(run[count - 1] - run[index]);
            }
            let wanted = (bank - BANKS * share).min(middle[index]);
            // It never lies below the water that it flows into.
            let least = lip.or(land.water(line[index])).or(land.sea).unwrap_or(f32::MIN);
            wanted.max(least)
        })
        .collect();
    let mut smooth = blurred(&sunk, 3);
    for index in 1..count {
        smooth[index] = smooth[index].min(smooth[index - 1]);
    }
    if let Some(lip) = lip {
        smooth[count - 1] = lip;
    }
    let bridge = vec![false; count];
    let points = thinned(&line, &smooth, &bridge);
    Ok(points
        .into_iter()
        .map(|point| RiverPoint {
            place: point.place,
            height: point.height,
        })
        .collect())
}

#[cfg(test)]
mod rivers {
    use super::*;

    #[test]
    fn a_river_runs_down_to_the_sea_and_never_uphill() {
        // A slope down to the sea in the south, with a hollow on the way.
        const SIDE: usize = 1025;
        let at = |index: usize| (index as f32 - 512.0) * 2.0;
        let heights = (0..SIDE * SIDE).map(|it| {
            let (x, z) = (at(it % SIDE), at(it / SIDE));
            let hollow = 6.0 * (-((x - 30.0).powi(2) + (z + 100.0).powi(2)) / 4000.0).exp();
            40.0 - 0.05 * (z + 1024.0) - hollow + 0.01 * x.abs()
        });
        let heights = HeightField::new(2048.0, SIDE, heights.collect());
        let roads = Network::default();
        let land = Land {
            heights: &heights,
            sea: Some(0.0),
            pools: &[],
            roads: &roads,
        };
        let river = trace_river(&land, vec2(0.0, -800.0)).unwrap();
        let last = river[river.len() - 1];
        // The coast lies where the ground falls below the sea, at z = -224.
        assert!(last.height < 0.6 && last.place.y > -260.0, "{last:?}");
        for pair in river.windows(2) {
            assert!(pair[1].height <= pair[0].height + 1e-3, "{pair:?}");
        }
        // It stays close to the ground: it neither floats nor cuts a canyon.
        let ground = |point: &RiverPoint| heights.height(point.place.x, point.place.y);
        let off = river
            .iter()
            .map(|point| (point.height - ground(point)).abs());
        let off = off.fold(0.0, f32::max);
        assert!(off < BANKS + 4.0, "{off} {river:?}");
        // Half way down it lies well below the land beside it.
        let middle = &river[river.len() / 2];
        assert!(ground(middle) - middle.height > 0.7 * BANKS, "{middle:?}");
        assert!(trace_river(&land, vec2(5000.0, 0.0)).is_err());
    }
}
