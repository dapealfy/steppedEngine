//! The way that a car has ahead of it: along its lane, through junctions in one bend
//! from lane to lane, and around what stands in the way. It is laid some hundred metres
//! ahead, so that everybody can see where everybody else is about to go.

use std::collections::VecDeque;

use glam::Vec2;
use studio_core::{Network, RoadKind, Timing, Way, right_of};

use super::guide::{Guide, Stop};
use super::roads::{Arm, Junctions, Lanes, brisk, is_tight, offset, usual_speed};
use crate::crowd::Luck;

/// How far apart the spots of a path are, on a road and in a junction, in metres.
const STEP: f32 = 2.0;
const FINE: f32 = 0.9;
/// How fast a driver takes a bend: so many metres a second, every second, to the side.
const SIDEWAYS: f32 = 2.3;
/// A bend may begin so many metres before its junction and end as many behind it.
const REACHES: f32 = 6.5;
/// It takes so many metres to change lanes.
const CHANGES: f32 = 30.0;
/// The same from the lane to the kerb, how many more one goes along that, and back into the
/// lane.
const PULLS_IN: f32 = 26.0;
const ALONG: f32 = 7.0;
const PULLS_OUT: f32 = 22.0;

/// A place on the path of the front wheels.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub place: Vec2,
    pub height: f32,
    /// Which way the path leads there.
    pub ahead: Vec2,
    /// Metres from the beginning of the path.
    pub at: f32,
    /// The fastest that one goes here, in metres a second.
    pub most: f32,
    /// The road, and how far to the right of its middle the path is for whoever drives
    /// it. In a bend from one road into another there is no road, and that is something in
    /// between.
    pub way: Option<usize>,
    pub aside: f32,
}

/// A junction on the path.
#[derive(Clone, Copy, Debug)]
pub struct Gate {
    pub node: usize,
    /// Where the front of the car stops if it has to wait, and where the junction
    /// begins and ends, in metres from the beginning of the path.
    pub at: f32,
    pub from: f32,
    pub to: f32,
    /// The road that leads up to it.
    pub way: usize,
    pub forward: bool,
    /// How far the path turns there, in radians, to the right.
    pub turn: f32,
    /// Those with a lower one go first.
    pub rank: u8,
    pub light: Option<Timing>,
    /// The driver has made up their mind to go, and it is too late to change it.
    pub going: bool,
}

/// Where the path ends so far.
#[derive(Clone, Copy, Debug)]
struct Tip {
    way: usize,
    forward: bool,
    along: f32,
    /// To the right of the middle of the road as that runs, and in which lane that is.
    aside: f32,
    lane: usize,
}

#[derive(Clone, Debug)]
pub struct Path {
    pub spots: VecDeque<Spot>,
    pub gates: VecDeque<Gate>,
    tip: Tip,
    /// It leads nowhere from its end.
    pub ends: bool,
    /// It is laid for somebody who is on their way with a passenger.
    pub brisk: bool,
    /// How much closer to the kerb than the middle of the lane it leads, in metres.
    left: f32,
}

/// What it takes to lay a path.
pub struct Map<'a> {
    pub roads: &'a Network,
    pub junctions: &'a Junctions,
}

/// Where somebody goes along a lane, to the right of the middle of the road as that runs: so many
/// metres to the left of the middle of the lane, but not over its edge.
fn lane_of(road: &Way, forward: bool, lane: usize, left: f32) -> f32 {
    let middle = offset(road, forward, lane);
    let toward = if forward { -1.0 } else { 1.0 };
    let room = (0.5 * Lanes::of(road).width - 0.6).min(road.half - 0.75 - toward * middle).max(0.0);
    middle + toward * left.min(room)
}

impl Path {
    /// Begins a few metres behind a place on a road.
    pub fn new(map: &Map<'_>, way: usize, forward: bool, along: f32, lane: usize) -> Self {
        Self::beside(map, (way, forward, along), lane, 0.0)
    }

    /// The same so many metres closer to the kerb, for those on two wheels, if the lane is wide
    /// enough.
    pub fn beside(map: &Map<'_>, (way, forward, along): (usize, bool, f32), lane: usize, left: f32) -> Self {
        let along = map.junctions.back(map.roads, way, forward, along, 9.0);
        let aside = lane_of(&map.roads.ways[way], forward, lane, left);
        let mut path = Self {
            spots: VecDeque::new(),
            gates: VecDeque::new(),
            tip: Tip { way, forward, along, aside, lane },
            ends: false,
            brisk: false,
            left,
        };
        let first = path.on_road(map, way, forward, along, aside, 0.0);
        path.spots.push_back(first);
        path
    }

    /// Where the path ends so far, in metres from its beginning.
    pub fn length(&self) -> f32 {
        self.spots.back().map_or(0.0, |it| it.at)
    }

    /// Lays the path on until it is so long, and forgets what lies far behind `at`.
    pub fn extend(&mut self, map: &Map<'_>, luck: &mut Luck, at: f32, until: f32) {
        self.lead(map, luck, None, at, until);
    }

    /// The same for somebody who may have somewhere to go: there the path ends.
    pub fn lead(&mut self, map: &Map<'_>, luck: &mut Luck, guide: Option<&Guide>, at: f32, until: f32) {
        while self.length() < until && !self.ends {
            self.grow(map, luck, guide);
        }
        while self.spots.len() > 3 && self.spots[1].at < at - 9.0 {
            self.spots.pop_front();
        }
        while self.gates.front().is_some_and(|it| it.to < at - 7.0) {
            self.gates.pop_front();
        }
    }

    /// The place on the path so many metres from its beginning.
    pub fn at(&self, at: f32) -> Spot {
        let index = self.spots.partition_point(|it| it.at <= at).clamp(1, self.spots.len().max(2) - 1);
        let (Some(&a), Some(&b)) = (self.spots.get(index - 1), self.spots.get(index)) else { return self.spots[0] };
        let apart = (b.at - a.at).max(1e-3);
        let t = ((at - a.at) / apart).clamp(0.0, 1.0);
        // A smooth line that leads through both in the directions that they have.
        let (t2, t3) = (t * t, t * t * t);
        let place = a.place * (2.0 * t3 - 3.0 * t2 + 1.0)
            + a.ahead * (apart * (t3 - 2.0 * t2 + t))
            + b.place * (3.0 * t2 - 2.0 * t3)
            + b.ahead * (apart * (t3 - t2));
        Spot {
            place,
            height: a.height + (b.height - a.height) * t,
            ahead: a.ahead.lerp(b.ahead, t).normalize_or(a.ahead),
            at,
            most: a.most.min(b.most),
            way: if t < 0.5 { a.way } else { b.way },
            aside: a.aside + (b.aside - a.aside) * t,
        }
    }

    /// Those between two places on it, and the one before them.
    pub fn between(&self, from: f32, to: f32) -> impl Iterator<Item = &Spot> {
        let first = self.spots.partition_point(|it| it.at < from).saturating_sub(1);
        self.spots.range(first..).take_while(move |it| it.at <= to)
    }

    /// Which place on it between two others is the closest to somewhere.
    pub fn nearest(&self, place: Vec2, from: f32, to: f32) -> f32 {
        let mut best = (f32::MAX, from);
        let mut before: Option<&Spot> = None;
        for it in self.between(from, to) {
            if let Some(a) = before {
                let way = it.place - a.place;
                let t = ((place - a.place).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
                let away = place.distance_squared(a.place + way * t);
                if away < best.0 {
                    best = (away, a.at + (it.at - a.at) * t);
                }
            }
            before = Some(it);
        }
        best.1
    }

    /// Lets the path begin where somebody really is who faces along `ahead`, and lead back
    /// to where it was within so many metres.
    pub fn join(&mut self, at: f32, place: Vec2, ahead: Vec2, within: f32) {
        let own = self.at(at);
        let (off, right) = (place - own.place, right_of(own.ahead));
        let leans = (ahead.dot(right) / ahead.dot(own.ahead).max(0.3)).clamp(-1.0, 1.0);
        let first = self.spots.partition_point(|it| it.at < at - 8.0);
        for it in self.spots.range_mut(first..).take_while(|it| it.at < at + within) {
            let far = it.at - at;
            let t = (far / within).clamp(0.0, 1.0);
            let moved = (off + right * leans * far) * (1.0 - t * t * (3.0 - 2.0 * t));
            it.place += moved;
            it.aside += moved.dot(right);
        }
        self.smooth(first);
    }

    /// Leads the path around something: `by` metres further to the right from `from` to
    /// `to`, with so many metres before and behind that to get there.
    pub fn swerve(&mut self, by: f32, (from, to): (f32, f32), (before, behind): (f32, f32)) {
        let ease = |x: f32| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let first = self.spots.partition_point(|it| it.at < from - before);
        for it in self.spots.range_mut(first..) {
            let share = ease((it.at - from + before) / before.max(0.1)) * ease((to + behind - it.at) / behind.max(0.1));
            it.place += right_of(it.ahead) * by * share;
            it.aside += by * share;
        }
        self.smooth(first);
    }

    /// From its end to the kerb, where somebody stops. So many metres are left.
    fn pull_in(&mut self, map: &Map<'_>, stop: &Stop, metres: f32) {
        let begun = self.spots.len();
        let along = ALONG.min(0.3 * metres);
        let over = PULLS_IN.min(metres - along);
        let before = metres - along - over;
        if before > 0.5 {
            let Tip { way, forward, .. } = self.tip;
            self.lay(map, before, lane_of(&map.roads.ways[way], forward, 0, self.left));
        }
        self.lay(map, over, stop.aside);
        self.lay(map, along, stop.aside);
        self.smooth(begun);
        self.ends = true;
    }

    /// From the kerb, where somebody has stopped, back into their lane.
    fn pull_out(&mut self, map: &Map<'_>) {
        let Tip { way, forward, along, aside, lane } = self.tip;
        let own = lane_of(&map.roads.ways[way], forward, lane, self.left);
        if (aside - own).abs() < 0.35 {
            return;
        }
        let begun = self.spots.len();
        let next = map.junctions.next(way, forward, along);
        let room = next.map_or(PULLS_OUT, |it| if forward { it.from - along } else { along - it.to });
        self.lay(map, PULLS_OUT.min(0.7 * room).max(1.0), own);
        self.smooth(begun);
    }

    /// How sharply it bends around a place, over so many metres before and behind it: one
    /// divided by the radius, positive to the right.
    pub fn bend(&self, at: f32, reach: f32) -> f32 {
        let (a, b) = (self.at(at - reach), self.at(at + reach));
        a.ahead.angle_to(b.ahead) / (2.0 * reach)
    }

    /// The road on which it ends so far, which way it leads along that, and how far along.
    pub fn end(&self) -> (usize, bool, f32) {
        (self.tip.way, self.tip.forward, self.tip.along)
    }

    /// One more road, up to the end of the junction behind it.
    fn grow(&mut self, map: &Map<'_>, luck: &mut Luck, guide: Option<&Guide>) {
        self.pull_out(map);
        let Tip { way, forward, along, aside, lane } = self.tip;
        if let Some((stop, metres)) = guide.and_then(|it| Some((&it.stop, it.stop.ahead(map, way, forward, along)?))) {
            return self.pull_in(map, stop, metres);
        }
        let road = &map.roads.ways[way];
        let toward = if forward { 1.0 } else { -1.0 };
        let length = road.course.length;
        let begun = self.spots.len();
        let from = self.length();
        let next = map.junctions.next(way, forward, along);
        let choice = next.and_then(|it| {
            let known = guide.and_then(|guide| guide.best(map, it.node, way, forward));
            known.or_else(|| choose(map, it.node, way, forward, luck)).map(|exit| (it, exit))
        });
        let Some((next, (exit, turn))) = choice else {
            // Nobody gets any further than this.
            let end = match next {
                Some(it) if forward => it.from - 2.0,
                Some(it) => it.to + 2.0,
                None if forward => length,
                None => 0.0,
            };
            self.lay(map, (end - along) * toward, aside);
            self.smooth(begun);
            self.ends = true;
            return;
        };
        let lanes = Lanes::of(road).count;
        let lane = if turn < -0.7 {
            0
        } else if turn > 0.7 && !road.one_way {
            lanes - 1
        } else {
            lane.min(lanes - 1)
        };
        let wanted = lane_of(road, forward, lane, self.left);
        // From here on everything counts in the direction that one drives.
        let edge = if forward { next.from } else { next.to };
        let (enters, leaves) = ((edge - along) * toward, exit.edge);
        let arrival = map.junctions.arrival(next.node, way, forward);
        let stop = arrival.map_or(enters - 1.5, |it| (it.stop - along) * toward);
        let yields = arrival.is_some_and(|it| it.yields);
        let light = arrival.and_then(|it| it.light);
        let rank = u8::from(turn > 0.7) + if yields && light.is_none() { 2 } else { 0 };

        let to = if exit.way == way {
            let passed = (leaves - along) * toward;
            self.lay(map, passed.max(0.5), wanted);
            self.tip.lane = lane;
            self.length()
        } else {
            let other = &map.roads.ways[exit.way];
            let own = if turn < -0.7 {
                0
            } else if turn > 0.7 {
                Lanes::of(other).count - 1
            } else {
                lane.min(Lanes::of(other).count - 1)
            };
            let most = self.pace(road).min(self.pace(other));
            let there = lane_of(other, exit.forward, own, self.left);
            let bend = bend(map, (way, forward, edge, wanted), (exit, there), turn, ((edge - along) * toward, most));
            self.lay(map, ((bend.begins - along) * toward).max(0.3), wanted);
            self.round(map, &bend, if exit.forward { there } else { -there });
            self.tip = Tip { way: exit.way, forward: exit.forward, along: bend.ends, aside: there, lane: own };
            self.length()
        };
        self.gates.push_back(Gate {
            node: next.node,
            at: from + stop.max(0.0),
            from: from + enters.max(0.0),
            to,
            way,
            forward,
            turn,
            rank,
            light,
            going: false,
        });
        self.smooth(begun);
        if yields && light.is_none() {
            // One has to see first who comes.
            let line = from + stop;
            for it in self.spots.iter_mut().filter(|it| (line - 1.0..line + 4.0).contains(&it.at)) {
                it.most = it.most.min(3.6);
            }
        }
    }

    /// Lays the path along the road that it is on, so many metres further, and over to
    /// another distance from its middle.
    fn lay(&mut self, map: &Map<'_>, metres: f32, wanted: f32) {
        let Tip { way, forward, along, aside, .. } = self.tip;
        let length = map.roads.ways[way].course.length;
        let toward = if forward { 1.0 } else { -1.0 };
        let from = self.length();
        let changes = CHANGES.min(0.8 * metres).max(0.1);
        let starts = 0.35 * (metres - changes);
        let count = (metres / STEP).ceil().max(1.0);
        for step in 1..=count as usize {
            let far = metres * step as f32 / count;
            let t = ((far - starts) / changes).clamp(0.0, 1.0);
            let aside = aside + (wanted - aside) * t * t * (3.0 - 2.0 * t);
            let along = (along + far * toward).clamp(0.0, length);
            let spot = self.on_road(map, way, forward, along, aside, from + far);
            self.spots.push_back(spot);
        }
        self.tip.along = (along + metres * toward).clamp(0.0, length);
        self.tip.aside = wanted;
    }

    fn on_road(&self, map: &Map<'_>, way: usize, forward: bool, along: f32, aside: f32, at: f32) -> Spot {
        let road = &map.roads.ways[way];
        let station = road.course.at(along);
        let (ahead, own) = if forward { (station.ahead, aside) } else { (-station.ahead, -aside) };
        Spot {
            place: station.place + right_of(station.ahead) * aside,
            height: station.height,
            ahead,
            at,
            most: self.pace(road),
            way: Some(way),
            aside: own,
        }
    }

    fn pace(&self, road: &studio_core::Way) -> f32 {
        if self.brisk { brisk(road) } else { usual_speed(road) }
    }

    /// Lays a bend through a junction, to a lane that is so far to the right of the middle of its
    /// road.
    fn round(&mut self, map: &Map<'_>, bend: &Bend, aside: f32) {
        let from = self.length();
        let was = self.spots.back().map_or(aside, |it| it.aside);
        let last = self.spots.back().map_or(0.0, |it| it.height);
        let mut far = 0.0;
        let mut before = self.spots.back().map_or(bend.spots[0], |it| it.place);
        for (index, &place) in bend.spots.iter().enumerate() {
            far += place.distance(before);
            before = place;
            let share = (index as f32 + 1.0) / bend.spots.len() as f32;
            let between = last + (bend.height - last) * share;
            // Between two roads the ground follows the closer one.
            let near = map.roads.at_streets(place, between).filter(|it| it.edge < 0.8);
            self.spots.push_back(Spot {
                place,
                height: near.map_or(between, |it| it.station.height),
                ahead: Vec2::ZERO,
                at: from + far,
                most: bend.most,
                way: None,
                aside: was + (aside - was) * share,
            });
        }
    }

    /// Works out from a spot on which way the path leads, and how fast one can follow it.
    fn smooth(&mut self, from: usize) {
        let count = self.spots.len();
        let first = from.saturating_sub(1);
        for index in first..count {
            let before = self.spots[index.saturating_sub(1)].place;
            let behind = self.spots[(index + 1).min(count - 1)].place;
            let own = self.spots[index].ahead;
            let ahead = (behind - before).normalize_or(own);
            // At its two ends the road says where it leads.
            let at_an_end = (index == 0 || index + 1 == count) && own != Vec2::ZERO;
            self.spots[index].ahead = if at_an_end { own } else { ahead };
        }
        for index in first.max(1)..count.saturating_sub(1) {
            let (a, b) = (self.spots[index - 1], self.spots[index + 1]);
            let turned = a.ahead.angle_to(b.ahead).abs();
            let bend = turned / (b.at - a.at).max(0.1);
            let most = (SIDEWAYS / bend.max(1e-4)).sqrt().max(2.6);
            let it = &mut self.spots[index];
            it.most = it.most.min(most);
        }
    }
}

/// From one lane into another.
struct Bend {
    /// Where it leaves the first road and where it joins the second one, in metres from
    /// the beginnings of both.
    begins: f32,
    ends: f32,
    spots: Vec<Vec2>,
    /// Of the road at its end.
    height: f32,
    most: f32,
}

/// Which way to go at a junction: mostly straight on, and rather along big roads.
fn choose<'a>(map: &Map<'a>, node: usize, way: usize, forward: bool, luck: &mut Luck) -> Option<(&'a Arm, f32)> {
    let junctions: &'a Junctions = map.junctions;
    let small = map.roads.ways[way].kind == RoadKind::Lane;
    let worth = |(arm, turn): &(&Arm, f32)| {
        let other = &map.roads.ways[arm.way];
        let road = match other.kind {
            RoadKind::Highway | RoadKind::Main => 1.4,
            RoadKind::Street if other.half > 5.0 => 1.3,
            RoadKind::Street => 0.8,
            RoadKind::Lane if small => 0.5,
            RoadKind::Lane => 0.12,
        };
        road * if turn.abs() < 0.7 { 1.0 } else if *turn < 0.0 { 0.5 } else { 0.42 }
    };
    let exits: Vec<(&'a Arm, f32)> = junctions.exits(node, way, forward).collect();
    let mut left = luck.share() * exits.iter().map(worth).sum::<f32>();
    for it in &exits {
        left -= worth(it);
        if left <= 0.0 {
            return Some(*it);
        }
    }
    exits.last().copied()
}

/// Joins a lane of a road that leads up to a junction to a lane of one that leads away
/// from it. `room` says how many metres of the first one there are before it, and `most` how
/// fast one goes on both.
fn bend(
    map: &Map<'_>,
    (way, forward, edge, aside): (usize, bool, f32, f32),
    (exit, over): (&Arm, f32),
    turn: f32,
    (room, most): (f32, f32),
) -> Bend {
    let (one, two) = (&map.roads.ways[way], &map.roads.ways[exit.way]);
    let signs = [forward, exit.forward].map(|it| if it { 1.0 } else { -1.0 });
    let on = |road: &studio_core::Way, along: f32, sign: f32, aside: f32| {
        let at = road.course.at(along.clamp(0.0, road.course.length));
        (at.place + right_of(at.ahead) * aside, at.ahead * sign)
    };
    let (a, into) = on(one, edge, signs[0], aside);
    let (b, out) = on(two, exit.edge, signs[1], over);
    let (before, behind) = (REACHES.min(0.45 * room).max(0.0), REACHES.min(0.4 * exit.room));
    let cross = into.perp_dot(out);
    let (mut u, mut v) = (0.0, 0.0);
    if cross.abs() > 0.2 {
        // How far the two lanes go on until they meet.
        u = (b - a).perp_dot(out) / cross;
        v = into.perp_dot(b - a) / cross;
    }
    let (first, last, rounds) = if cross.abs() > 0.2 && u > -before && v > -behind && u + v > 0.5 {
        let angle = turn.abs().clamp(0.2, 2.6);
        let tight = if turn < 0.0 { 6.3 } else { 9.5 };
        let radius = tight * (1.45 / angle).max(1.0).powf(1.2);
        let far = (radius * (0.5 * angle).tan()).min(u + before).min(v + behind).max(0.5);
        let handle = 4.0 / 3.0 * (0.25 * angle).tan() / (0.5 * angle).tan();
        (u - far, v - far, Some((a + into * u, handle)))
    } else {
        // Nearly straight over: a long soft curve.
        let more = (0.5 * (11.0 - (b - a).length())).max(0.0);
        (-more.min(before), -more.min(behind), None)
    };
    // The bend may begin and end where the roads themselves are no longer straight.
    let (begins, ends) = (edge + first * signs[0], exit.edge - last * signs[1]);
    let within = |road: &studio_core::Way, along: f32| (0.0..=road.course.length).contains(&along);
    let (start, into) = if within(one, begins) { on(one, begins, signs[0], aside) } else { (a + into * first, into) };
    let (end, out) = if within(two, ends) { on(two, ends, signs[1], over) } else { (b - out * last, out) };
    let (c, d) = match rounds {
        Some((corner, handle)) => (start + into * handle * start.distance(corner), end - out * handle * end.distance(corner)),
        None => (start + into * 0.36 * start.distance(end), end - out * 0.36 * start.distance(end)),
    };
    let count = (start.distance(c) + c.distance(d) + d.distance(end)) / FINE;
    let count = count.ceil().max(3.0) as usize;
    let spots = (1..=count)
        .map(|step| {
            let t = step as f32 / count as f32;
            let s = 1.0 - t;
            start * (s * s * s) + c * (3.0 * s * s * t) + d * (3.0 * s * t * t) + end * (t * t * t)
        })
        .collect();
    Bend {
        begins: begins.clamp(0.0, one.course.length),
        ends: ends.clamp(0.0, two.course.length),
        spots,
        height: two.course.at(ends.clamp(0.0, two.course.length)).height,
        most,
    }
}

/// How far a car can move over on a road for others to get past it, and how far it is
/// from the middle then, if that needs both to make room.
pub fn makes_room(roads: &Network, way: usize, half: f32) -> Option<f32> {
    let road = &roads.ways[way];
    is_tight(road).then_some(road.half - half - 0.06)
}
