//! The roads as drivers know them: which lanes they have, where they meet, who goes
//! first there, and where one can turn off into which other road.

use glam::Vec2;
use studio_core::{BuildingKind, Network, RoadKind, Timing, Way, mark};
use studio_town::toll::APART;
use studio_town::{Crowd, Lot};

/// Roads that are narrower than this from their middle to their edge are for people on
/// foot and for motorbikes, in metres.
const NARROW: f32 = 2.05;
/// So close together two meetings of roads are one junction, in metres: anywhere, and
/// along the same road from the end of one to the beginning of the other.
const TOGETHER: f32 = 9.0;
const AT_ONCE: f32 = 5.0;
/// Between two junctions that a car drives through one after the other it needs so many
/// metres.
const ROOM: f32 = 14.0;
/// Roads that pass above each other do not meet.
const STOREY: f32 = 2.5;
/// So many metres before the middle of a toll gate everybody begins to move over to the middle of one of its lanes. Closer
/// than the second distance they are between its islands.
const TOLL: [f32; 2] = [26.0, 8.0];
/// The lanes of one direction. The first is at the kerb, on the left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lanes {
    pub count: usize,
    pub width: f32,
    /// Where the last of them ends, in metres from the middle of the road.
    inner: f32,
}

impl Lanes {
    /// As they are painted. Matches `white_lines` in roads.wgsl.
    pub fn of(way: &Way) -> Self {
        let fit = |inner: f32, outer: f32, count: usize| Self { count, width: (outer - inner) / count as f32, inner };
        let as_many = |room: f32, wide: f32| (room / wide).round().max(1.0) as usize;
        if way.one_way {
            let edge = way.half - if way.kind == RoadKind::Highway { 0.75 } else { 0.6 };
            fit(-edge, edge, as_many(2.0 * edge, 3.4))
        } else if way.kind == RoadKind::Highway {
            fit(0.95, way.half - 1.7, 2)
        } else if way.median > 0.0 {
            let (inner, outer) = (way.median + 0.32, way.half - 0.6);
            fit(inner, outer, as_many(outer - inner, 3.0))
        } else if way.half > 5.0 {
            fit(0.0, way.half - 0.2, 2)
        } else {
            fit(0.0, way.half, 1)
        }
    }
}

/// How far to the right of the middle of a road one of its lanes is, as the road runs
/// from its beginning to its end. `forward` says which way one drives on it.
pub fn offset(way: &Way, forward: bool, lane: usize) -> f32 {
    let lanes = Lanes::of(way);
    let lane = lane.min(lanes.count - 1);
    if way.one_way {
        return lanes.inner + lanes.width * (lane as f32 + 0.5);
    }
    let away = if is_tight(way) { 0.45 } else { lanes.inner + lanes.width * ((lanes.count - lane) as f32 - 0.5) };
    if forward { -away } else { away }
}

/// Whether two cars only get past each other if both make room.
pub fn is_tight(way: &Way) -> bool {
    way.half < 2.7 && !way.one_way
}

/// How fast people drive on it, in metres a second.
pub fn usual_speed(way: &Way) -> f32 {
    match way.kind {
        RoadKind::Highway if way.half < 6.0 => 13.0,
        RoadKind::Highway => 19.5,
        RoadKind::Main => 15.0,
        RoadKind::Street if way.one_way => 9.0,
        RoadKind::Street if way.half > 5.0 => 12.5,
        RoadKind::Street => 10.0,
        RoadKind::Lane => 5.6,
    }
}

/// The same for those who drive others for their living: 45 to 50 km/h in the towns.
pub fn brisk(way: &Way) -> f32 {
    match way.kind {
        RoadKind::Highway if way.half < 6.0 => 14.5,
        RoadKind::Highway => 18.0,
        RoadKind::Main => 14.0,
        RoadKind::Street if way.one_way => 11.5,
        RoadKind::Street if way.half > 5.0 => 13.6,
        RoadKind::Street => 12.6,
        RoadKind::Lane => 7.5,
    }
}

/// The most that [`busy`] says of any road.
pub const BUSIEST: f32 = 24.0;

/// How much traffic belongs on it: so many cars on a kilometre.
pub fn busy(way: &Way) -> f32 {
    match way.kind {
        RoadKind::Highway if way.half < 6.0 => 7.0,
        RoadKind::Highway => 20.0,
        RoadKind::Main => 11.0,
        RoadKind::Street if way.half > 5.0 => BUSIEST,
        RoadKind::Street => 12.0,
        RoadKind::Lane => 3.0,
    }
}

/// How many times as much traffic as elsewhere is around a place. It thins out behind the edges of a town.
pub fn times(crowds: &[Crowd], place: Vec2) -> f32 {
    const EDGE: f32 = 150.0;
    let there = |it: &Crowd| 1.0 + (it.times - 1.0) * (1.0 - (it.middle.distance(place) - it.reach) / EDGE).clamp(0.0, 1.0);
    crowds.iter().map(there).max_by(|a, b| (a - 1.0).abs().total_cmp(&(b - 1.0).abs())).unwrap_or(1.0)
}

/// How full the streets are with so many times as much of it: from 0 as they usually are to 1 in the largest towns.
pub fn fullness(times: f32) -> f32 {
    (0.5 * (times - 1.0)).clamp(0.0, 1.0)
}

/// A road at a junction.
#[derive(Clone, Copy, Debug)]
pub struct Arm {
    pub way: usize,
    /// It leads away from here from its beginning to its end.
    pub forward: bool,
    /// How far from its beginning the junction ends on it, in metres.
    pub edge: f32,
    /// Which way it leads, away from the junction.
    pub out: Vec2,
    /// Whether one may leave the junction here.
    pub leaves: bool,
    /// Those who come from here let others go first.
    pub yields: bool,
    /// Its traffic light, and where the first car stops, in metres from its beginning.
    pub light: Option<Timing>,
    pub stop: f32,
    /// How many metres it is to the next junction, and which that is.
    pub room: f32,
    pub next: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub arms: Vec<Arm>,
}

/// A junction on a road, from its first metre to its last one.
#[derive(Clone, Copy, Debug)]
pub struct Passing {
    pub from: f32,
    pub to: f32,
    pub node: usize,
}

/// A toll gate on a road, so many metres from its beginning.
#[derive(Clone, Copy, Debug)]
pub struct Toll {
    way: usize,
    along: f32,
}

impl Toll {
    /// Those that stand on the roads.
    pub fn all(roads: &Network, lots: &[Lot]) -> Vec<Self> {
        let gates = lots.iter().filter(|it| it.kind == BuildingKind::TollGate);
        gates.filter_map(|it| roads.at(it.middle())).map(|it| Self { way: it.way, along: it.along }).collect()
    }
}

/// Where all roads that cars use meet.
#[derive(Clone, Debug, Default)]
pub struct Junctions {
    /// Directional road closures reported by local traffic.
    pub blocked: Vec<(usize, f32)>,
    pub tolls: Vec<Toll>,
    pub nodes: Vec<Node>,
    /// The junctions of every road, in order.
    pub ways: Vec<Vec<Passing>>,
}

/// Where a road meets another one, before it is known what belongs together.
struct Entry {
    way: usize,
    from: f32,
    to: f32,
    place: Vec2,
    height: f32,
    yields: bool,
}

/// Whether cars use it at all.
pub fn is_open(way: &Way) -> bool {
    !way.river && !way.path && way.half >= NARROW
}

impl Junctions {
    pub fn of(roads: &Network) -> Self {
        let entries = entries(roads);
        let groups = together(&entries);
        let mut nodes: Vec<Node> = Vec::new();
        let mut ways: Vec<Vec<Passing>> = vec![Vec::new(); roads.ways.len()];
        for group in groups {
            let mut spans: Vec<(usize, f32, f32, bool)> = Vec::new();
            for it in group.iter().map(|&it| &entries[it]) {
                match spans.iter_mut().find(|span| span.0 == it.way) {
                    Some(span) => *span = (it.way, span.1.min(it.from), span.2.max(it.to), span.3 | it.yields),
                    None => spans.push((it.way, it.from, it.to, it.yields)),
                }
            }
            let node = nodes.len();
            let mut arms = Vec::new();
            for (way, from, to, yields) in spans {
                ways[way].push(Passing { from, to, node });
                arms.extend(arms_of(roads, way, from, to, yields));
            }
            nodes.push(Node { arms });
        }
        for passings in &mut ways {
            passings.sort_by(|a, b| a.from.total_cmp(&b.from));
        }
        let mut junctions = Self { nodes, ways, ..Self::default() };
        junctions.find_next(roads);
        junctions
    }

    /// Finds out how far the next junction is on every road that leads away from one,
    /// and closes those that lead nowhere.
    fn find_next(&mut self, roads: &Network) {
        for node in 0..self.nodes.len() {
            for arm in 0..self.nodes[node].arms.len() {
                let it = self.nodes[node].arms[arm];
                let next = self.next(it.way, it.forward, it.edge);
                let length = roads.ways[it.way].course.length;
                let it = &mut self.nodes[node].arms[arm];
                (it.room, it.next) = match next {
                    Some(next) => ((if it.forward { next.from - it.edge } else { it.edge - next.to }).max(0.0), Some(next.node)),
                    None => (if it.forward { length - it.edge } else { it.edge }, None),
                };
                it.leaves &= it.next.is_some() && it.room > ROOM;
            }
        }
        // A road that only leads to a junction that nobody gets out of leads nowhere, too.
        loop {
            let closed = |it: &Arm| it.leaves && it.next.is_some_and(|next| self.exits(next, it.way, it.forward).next().is_none());
            let find = |(node, it): (usize, &Node)| it.arms.iter().position(closed).map(|arm| (node, arm));
            let Some((node, arm)) = self.nodes.iter().enumerate().find_map(find) else { break };
            self.nodes[node].arms[arm].leaves = false;
        }
    }

    /// The next junction on a road from a place on it, in the direction one drives.
    pub fn next(&self, way: usize, forward: bool, along: f32) -> Option<Passing> {
        let passings = &self.ways[way];
        if forward {
            passings.iter().find(|it| it.from > along - 0.5 && it.to > along + 0.5).copied()
        } else {
            passings.iter().rev().find(|it| it.to < along + 0.5 && it.from < along - 0.5).copied()
        }
    }

    /// So many metres back from a place on a road, or where the junction behind it ends
    /// or the road begins, if that is closer.
    pub fn back(&self, roads: &Network, way: usize, forward: bool, along: f32, metres: f32) -> f32 {
        let passings = &self.ways[way];
        if forward {
            let last = passings.iter().rev().find(|it| it.to <= along).map_or(0.0, |it| it.to);
            (along - metres).max(last)
        } else {
            let last = passings.iter().find(|it| it.from >= along).map_or(roads.ways[way].course.length, |it| it.from);
            (along + metres).min(last)
        }
    }

    /// The road by which one gets to a junction, driving along a road.
    pub fn arrival(&self, node: usize, way: usize, forward: bool) -> Option<&Arm> {
        self.nodes[node].arms.iter().find(|it| it.way == way && it.forward != forward)
    }

    /// Where one can leave a junction after having got there along a road, with how far
    /// one has to turn for it, in radians, to the right.
    pub fn exits(&self, node: usize, way: usize, forward: bool) -> impl Iterator<Item = (&Arm, f32)> {
        self.exits_anywhere(node, way, forward).filter(|it| it.0.leaves)
    }

    /// The same with those that lead nowhere, for whoever has something to do there.
    pub fn exits_anywhere(&self, node: usize, way: usize, forward: bool) -> impl Iterator<Item = (&Arm, f32)> {
        let from = self.arrival(node, way, forward).map(|it| -it.out);
        self.nodes[node].arms.iter().filter_map(move |it| {
            let from = from?;
            if it.way == way && it.forward != forward {
                return None;
            }
            let turn = from.perp_dot(it.out).atan2(from.dot(it.out));
            (turn.abs() < 2.35).then_some((it, turn))
        })
    }

    /// Where somebody goes who would be so far to the right of the middle of a road at a place on it: at a toll gate
    /// through the middle of one of its lanes. And whether they are between its islands there.
    pub fn through_toll(&self, way: usize, along: f32, aside: f32) -> (f32, bool) {
        let gates = self.tolls.iter().filter(|it| it.way == way);
        let away = gates.map(|it| (it.along - along).abs()).fold(f32::INFINITY, f32::min);
        let t = ((TOLL[0] - away) / (TOLL[0] - TOLL[1])).clamp(0.0, 1.0);
        let lane = if aside.abs() < APART { 0.5 * APART } else { 1.5 * APART };
        (aside + (lane.copysign(aside) - aside) * t * t * (3.0 - 2.0 * t), away < TOLL[1])
    }

    /// Whether a place on a road is so close to a toll gate that nobody gets around anything there.
    pub fn is_at_toll(&self, roads: &Network, way: usize, place: Vec2) -> bool {
        let gates = self.tolls.iter().filter(|it| it.way == way);
        gates.map(|it| roads.ways[way].course.at(it.along).place).any(|it| it.distance(place) < TOLL[0])
    }

    /// Where somebody begins to change lanes who has so many metres of a road ahead of them, and needs so many of those
    /// for it: how far ahead that is. Nothing if there is only room for it at a toll gate.
    pub fn changes_lanes(&self, (way, forward, along): (usize, bool, f32), metres: f32, over: f32) -> Option<f32> {
        let usual = 0.35 * (metres - over);
        let toward = if forward { 1.0 } else { -1.0 };
        let mut gates = self.tolls.iter().filter(|it| it.way == way).map(|it| (it.along - along) * toward);
        let Some(gate) = gates.find(|it| usual + over > it - TOLL[0] && usual < it + TOLL[0]) else { return Some(usual) };
        let (before, behind) = (gate - TOLL[0] - over, gate + TOLL[0]);
        if before > 0.0 { Some(before) } else { (behind + over < metres).then_some(behind) }
    }

    /// Whether one can drive on from a place on a road at all.
    pub fn leads_on(&self, way: usize, forward: bool, along: f32) -> bool {
        self.next(way, forward, along).is_some_and(|it| self.exits(it.node, way, forward).next().is_some())
    }
}

/// Every place where a road that cars use meets another one.
fn entries(roads: &Network) -> Vec<Entry> {
    let mut found: Vec<Entry> = Vec::new();
    let open: Vec<usize> = (0..roads.ways.len()).filter(|&it| is_open(&roads.ways[it])).collect();
    for &way in &open {
        let course = &roads.ways[way].course;
        for it in roads.junctions(way).iter().filter(|it| is_open(&roads.ways[it.with])) {
            let (from, to) = (it.from as f32, (it.to as f32 + 1.0).min(course.length));
            let at = course.at(0.5 * (from + to));
            found.push(Entry { way, from, to, place: at.place, height: at.height, yields: it.yields });
        }
    }
    // Both roads have to know of it.
    let mut more = Vec::new();
    for &way in &open {
        for it in roads.junctions(way).iter().filter(|it| is_open(&roads.ways[it.with])) {
            let at = roads.ways[way].course.at((0.5 * (it.from + it.to + 1) as f32).min(roads.ways[way].course.length));
            let Some((along, _)) = roads.ways[it.with].course.nearest(at.place) else { continue };
            if !found.iter().chain(&more).any(|other| other.way == it.with && covers(other, along, 6.0)) {
                more.push(beside(roads, it.with, along, way, at.ahead));
            }
        }
    }
    found.extend(more);
    // Ends that lead on into another road.
    for &way in &open {
        let course = &roads.ways[way].course;
        for end in [0.0, course.length] {
            if found.iter().any(|it| it.way == way && covers(it, end, 5.0)) {
                continue;
            }
            let at = course.at(end);
            let mut joined = Vec::new();
            for &other in open.iter().filter(|&&it| it != way) {
                let Some((along, across)) = roads.ways[other].course.nearest(at.place) else { continue };
                let there = roads.ways[other].course.at(along);
                if across.abs() > roads.ways[other].half + 1.0
                    || there.place.distance(at.place) > roads.ways[other].half + 1.5
                    || (there.height - at.height).abs() > STOREY
                {
                    continue;
                }
                if !found.iter().any(|it| it.way == other && covers(it, along, 3.0)) {
                    joined.push(beside(roads, other, along, way, at.ahead));
                }
            }
            if !joined.is_empty() || found.iter().any(|it| it.place.distance(at.place) < TOGETHER && it.way != way) {
                found.push(Entry { way, from: end, to: end, place: at.place, height: at.height, yields: false });
                found.extend(joined);
            }
        }
    }
    found
}

fn covers(it: &Entry, along: f32, reach: f32) -> bool {
    along > it.from - reach && along < it.to + reach
}

/// What a road has of the meeting with another one, which runs along `ahead` there.
fn beside(roads: &Network, way: usize, along: f32, other: usize, ahead: Vec2) -> Entry {
    let course = &roads.ways[way].course;
    let at = course.at(along);
    let angle = at.ahead.perp_dot(ahead).abs();
    // Roads that go on in the same direction have nothing of each other.
    let reach = if angle < 0.35 { 0.0 } else { roads.ways[other].half / angle };
    Entry {
        way,
        from: (along - reach).max(0.0),
        to: (along + reach).min(course.length),
        place: at.place,
        height: at.height,
        yields: false,
    }
}

/// Which entries belong to the same junction.
fn together(entries: &[Entry]) -> Vec<Vec<usize>> {
    let mut left: Vec<usize> = (0..entries.len()).collect();
    let mut groups = Vec::new();
    while let Some(first) = left.pop() {
        let mut group = vec![first];
        let mut next = 0;
        while next < group.len() {
            let a = &entries[group[next]];
            let belongs = |&it: &usize| {
                let b = &entries[it];
                let level = (a.height - b.height).abs() < STOREY;
                let close = a.place.distance(b.place) < TOGETHER;
                let gap = (b.from - a.to).max(a.from - b.to);
                level && (close || (a.way == b.way && gap < AT_ONCE))
            };
            let (close, rest): (Vec<usize>, Vec<usize>) = left.iter().partition(|&it| belongs(it));
            group.extend(close);
            left = rest;
            next += 1;
        }
        groups.push(group);
    }
    groups
}

/// The two directions in which a road leads away from a junction, as far as there are
/// any.
fn arms_of(roads: &Network, index: usize, from: f32, to: f32, yields: bool) -> Vec<Arm> {
    let way = &roads.ways[index];
    let mut arms = Vec::new();
    for (forward, edge, exists) in [(true, to, way.course.length - to > 1.0), (false, from, from > 1.0)] {
        if !exists {
            continue;
        }
        let at = way.course.at(edge);
        // Whoever comes from here drives against the way that it leads.
        let near = |it: &&studio_core::Approach| it.forward != forward && (it.before(0.0) - edge).abs() < 14.0;
        let light = roads.approaches(index).find(near);
        let stop = light.map_or_else(|| line_before(roads, index, forward, edge), |it| it.stop());
        arms.push(Arm {
            way: index,
            forward,
            edge,
            out: if forward { at.ahead } else { -at.ahead },
            leaves: forward || !way.one_way,
            yields,
            light: light.map(|it| it.timing),
            stop,
            room: 0.0,
            next: None,
        });
    }
    arms
}

/// Where cars stop before a junction without lights: at the line that is painted there,
/// or a little before the corner.
fn line_before(roads: &Network, index: usize, leads_forward: bool, edge: f32) -> f32 {
    let way = &roads.ways[index];
    let (wanted, toward) = if leads_forward { (mark::STOP_BACK, 1.0) } else { (mark::STOP, -1.0) };
    let metres = way.marks.len() as f32;
    let line = (0..14).map(|step| edge + toward * (step as f32 + 0.5)).find(|&along| {
        (0.0..metres).contains(&along) && roads.marks[way.marks.start + along as usize] & wanted != 0
    });
    let stop = line.map_or(edge + toward * 1.4, |it| it.floor() + 0.5 + toward * 0.8);
    stop.clamp(0.0, way.course.length)
}
