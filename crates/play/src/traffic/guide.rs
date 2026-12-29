//! The way to a place, for a driver who has somewhere to go: from every road that leads away
//! from a junction the quickest way there, so that at each junction they only have to ask
//! which road is the best one. And where one can stop beside the kerb.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use glam::{Vec2, Vec3, vec2};
use studio_core::{Way, right_of};

use super::path::Map;
use super::roads::{Arm, brisk, is_open, is_tight};

/// So far from a place one looks for a road to stop at, in metres, and so much higher or
/// lower it may be.
const NEAR: f32 = 45.0;
const LEVEL: f32 = 4.0;
/// Nobody stops so close before a junction or behind one, in metres.
const BEFORE: f32 = 6.0;
const BEHIND: f32 = 3.0;
/// How far the side of a car is from the kerb once it has stopped, in metres.
const KERB: f32 = 0.28;
/// So much room is left to whatever is parked there, and so much further away one looks for that.
const APART: f32 = 1.6;
const LOOKS: f32 = 60.0;
/// To cross the road in order to get in is as bad as so many metres more to walk.
const ACROSS: f32 = 12.0;
/// What a traffic light costs on the average, a junction where others go first, and a turn to
/// the left or to the right, in seconds.
const LIGHT: f32 = 9.0;
const YIELDS: f32 = 4.0;
const TURNS: [f32; 2] = [2.0, 6.0];

/// A place beside the kerb where somebody stops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    pub way: usize,
    pub forward: bool,
    /// Where the path ends that leads there, in metres from the beginning of the road, and how
    /// far to the right of its middle that is, as the road runs.
    pub along: f32,
    pub aside: f32,
}

/// Something that stands somewhere for longer, such as a car that nobody is in: where, which way it
/// faces, and half its width and half its length.
pub type Parked = (Vec2, Vec2, Vec2);

impl Stop {
    /// Where something can stop next to a place that is so wide to each side and so long, with
    /// its path ending so many metres ahead of the place. The best one comes first. It keeps away
    /// from whatever is parked there.
    pub fn beside(map: &Map<'_>, place: Vec3, sizes: [f32; 3], parked: &[Parked]) -> Vec<Self> {
        let mut found = Self::anywhere_beside(map, place, sizes, parked);
        found.retain(|it| map.junctions.leads_on(it.way, it.forward, it.along));
        found
    }

    /// The same for whoever does not have to get on from there: on a road that leads nowhere as well.
    pub fn anywhere_beside(map: &Map<'_>, place: Vec3, [half, long, ahead]: [f32; 3], parked: &[Parked]) -> Vec<Self> {
        let flat = vec2(place.x, place.z);
        let parked: Vec<&Parked> = parked.iter().filter(|it| it.0.distance(flat) < NEAR + LOOKS).collect();
        let mut found: Vec<(f32, Self)> = Vec::new();
        for (way, road) in map.roads.ways.iter().enumerate().filter(|(_, it)| is_open(it)) {
            let Some((along, across)) = road.course.nearest(flat).filter(|it| it.1.abs() < NEAR + road.half) else { continue };
            if (road.course.at(along).height - place.y).abs() > LEVEL {
                continue;
            }
            for forward in [true, false] {
                if !forward && road.one_way {
                    continue;
                }
                let toward = if forward { 1.0 } else { -1.0 };
                let kerb = -toward * (road.half_at(along) - half - KERB);
                // From where to where on the road nobody else can stand at that kerb.
                let taken: Vec<[f32; 2]> = parked.iter().filter_map(|it| takes(road, it, kerb, half)).collect();
                let Some(ends) = clear_of_junctions(map, way, forward, along + toward * ahead, long, &taken) else { continue };
                let aside = -toward * (road.half_at(ends) - half - KERB);
                let at = road.course.at((ends - toward * ahead).clamp(0.0, road.course.length));
                let kerb = at.place + right_of(at.ahead) * -toward * road.half;
                let wrong = if across * toward > -0.3 * road.half { ACROSS + across.abs() } else { 0.0 };
                let narrow = if is_tight(road) { 6.0 } else { 0.0 };
                found.push((kerb.distance(flat) + wrong + narrow, Self { way, forward, along: ends, aside }));
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.into_iter().map(|it| it.1).collect()
    }

    /// How many metres it is from a place on a road to the stop, if no junction is in between.
    pub fn ahead(&self, map: &Map<'_>, way: usize, forward: bool, along: f32) -> Option<f32> {
        if way != self.way || forward != self.forward {
            return None;
        }
        let toward = if forward { 1.0 } else { -1.0 };
        let metres = (self.along - along) * toward;
        let next = map.junctions.next(way, forward, along);
        let free = next.map_or(f32::MAX, |it| (if forward { it.from } else { it.to } - along) * toward);
        (metres > 0.5 && metres < free).then_some(metres)
    }
}

/// Which metres of a road something takes that is parked so close to a line along it that somebody who
/// is so wide to each side can't stand there.
fn takes(road: &Way, &(place, ahead, size): &Parked, line: f32, half: f32) -> Option<[f32; 2]> {
    let (along, across) = road.course.nearest(place)?;
    let own = road.course.at(along).ahead;
    let (with, over) = (ahead.dot(own).abs(), ahead.dot(right_of(own)).abs());
    let (long, wide) = (with * size.y + over * size.x, over * size.y + with * size.x);
    ((across - line).abs() < wide + half + 0.3).then_some([along - long - APART, along + long + APART])
}

/// The closest place on a road where nothing of a car that ends there stands in a junction or
/// right in front of one, or where it is taken, if there is room for it at all.
fn clear_of_junctions(map: &Map<'_>, way: usize, forward: bool, ends: f32, long: f32, taken: &[[f32; 2]]) -> Option<f32> {
    let length = map.roads.ways[way].course.length;
    let toward = if forward { 1.0 } else { -1.0 };
    let free = |ends: f32| {
        let back = ends - toward * (long + 1.0);
        let (low, high) = (ends.min(back), ends.max(back));
        let [below, above] = if forward { [BEFORE, BEHIND] } else { [BEHIND, BEFORE] };
        low > 2.0
            && high < length - 2.0
            && map.junctions.ways[way].iter().all(|it| high < it.from - below || low > it.to + above)
            && taken.iter().all(|it| high < it[0] || low > it[1])
    };
    (0..60).flat_map(|step| [ends - toward * step as f32, ends + toward * step as f32]).find(|&it| free(it))
}

/// The ways to a stop from everywhere.
pub struct Guide {
    pub stop: Stop,
    /// For every road that leads away from a junction how many seconds and metres it is from
    /// there to the stop.
    arms: Vec<Vec<[f32; 2]>>,
}

/// A junction and its arm by which one gets to a road, and the seconds and metres that takes.
type Before = (usize, usize, [f32; 2]);

impl Guide {
    pub fn to(map: &Map<'_>, stop: Stop) -> Self {
        let nodes = &map.junctions.nodes;
        // Nobody drives along a road that leads nowhere, but for those who want to get to somewhere on it.
        let nowhere = !map.junctions.leads_on(stop.way, stop.forward, stop.along);
        let is_open = |it: &Arm| it.leaves || nowhere && (it.forward || !map.roads.ways[it.way].one_way);
        let mut arms: Vec<Vec<[f32; 2]>> = nodes.iter().map(|it| vec![[f32::INFINITY; 2]; it.arms.len()]).collect();
        // Who leads to whom, the other way round: from every road away from a junction those by
        // which one gets there.
        let mut before: HashMap<(usize, usize), Vec<Before>> = HashMap::new();
        let mut open = BinaryHeap::new();
        let millis = |seconds: f32| (seconds * 1000.0) as u64;
        for (node, it) in nodes.iter().enumerate() {
            for (number, arm) in it.arms.iter().enumerate().filter(|(_, it)| is_open(it)) {
                let pace = pace(map, arm.way);
                if let Some(metres) = stop.ahead(map, arm.way, arm.forward, arm.edge) {
                    arms[node][number] = [metres / pace, metres];
                    open.push(Reverse((millis(metres / pace), node, number)));
                }
                let Some(next) = arm.next else { continue };
                for (exit, turn) in map.junctions.exits_anywhere(next, arm.way, arm.forward).filter(|it| is_open(it.0)) {
                    let own = nodes[next].arms.iter().position(|it| std::ptr::eq(it, exit)).unwrap_or(0);
                    let metres = arm.room + across(map, next, (arm.way, arm.forward), exit);
                    let seconds = metres / pace + crossing(map, next, (arm.way, arm.forward), turn);
                    before.entry((next, own)).or_default().push((node, number, [seconds, metres]));
                }
            }
        }
        while let Some(Reverse((time, node, number))) = open.pop() {
            let [seconds, metres] = arms[node][number];
            if time > millis(seconds) {
                continue;
            }
            for &(node, number, own) in before.get(&(node, number)).into_iter().flatten() {
                let all = [seconds + own[0], metres + own[1]];
                if all[0] < arms[node][number][0] {
                    arms[node][number] = all;
                    open.push(Reverse((millis(all[0]), node, number)));
                }
            }
        }
        Self { stop, arms }
    }

    /// Which way to go at a junction, coming along a road, and how far one turns for it.
    pub fn best<'a>(&self, map: &Map<'a>, node: usize, way: usize, forward: bool) -> Option<(&'a Arm, f32)> {
        let junctions = map.junctions;
        let cost = |(arm, turn): &(&Arm, f32)| self.of(map, node, arm)[0] + crossing(map, node, (way, forward), *turn);
        let exits = junctions.exits_anywhere(node, way, forward).filter(|it| cost(it).is_finite());
        exits.min_by(|a, b| cost(a).total_cmp(&cost(b)))
    }

    /// It is too late to take that way out of a junction.
    pub fn misses(&mut self, node: usize, way: usize, forward: bool, map: &Map<'_>) {
        for (arm, own) in map.junctions.nodes[node].arms.iter().zip(&mut self.arms[node]) {
            if arm.way == way && arm.forward == forward {
                *own = [f32::INFINITY; 2];
            }
        }
    }

    fn of(&self, map: &Map<'_>, node: usize, arm: &Arm) -> [f32; 2] {
        let number = map.junctions.nodes[node].arms.iter().position(|it| std::ptr::eq(it, arm));
        number.map_or([f32::INFINITY; 2], |it| self.arms[node][it])
    }

    /// How many metres it is to the stop from a place on a road, if one gets there at all.
    pub fn left(&self, map: &Map<'_>, way: usize, forward: bool, along: f32) -> Option<f32> {
        if let Some(metres) = self.stop.ahead(map, way, forward, along) {
            return Some(metres);
        }
        let next = map.junctions.next(way, forward, along)?;
        let (exit, _) = self.best(map, next.node, way, forward)?;
        let toward = if forward { 1.0 } else { -1.0 };
        let before = (if forward { next.from } else { next.to } - along) * toward;
        Some(before + across(map, next.node, (way, forward), exit) + self.of(map, next.node, exit)[1])
    }
}

impl Guide {
    /// For how many seconds somebody stands in front of red lights who sets off from a place on
    /// a road at that time.
    pub fn stands(&self, map: &Map<'_>, from: (usize, bool, f32), time: f32) -> f32 {
        let ((mut way, mut forward, mut along), mut now) = (from, time);
        let mut stood = 0.0;
        // Nobody is called from further away than that.
        for _ in 0..40 {
            if self.stop.ahead(map, way, forward, along).is_some() {
                break;
            }
            let Some(next) = map.junctions.next(way, forward, along) else { break };
            let toward = if forward { 1.0 } else { -1.0 };
            now += (if forward { next.from } else { next.to } - along) * toward / pace(map, way);
            if let Some(light) = map.junctions.arrival(next.node, way, forward).and_then(|it| it.light) {
                let holds_up = light.holds_up(now);
                (stood, now) = (stood + holds_up, now + holds_up);
            }
            let Some((exit, _)) = self.best(map, next.node, way, forward) else { break };
            now += across(map, next.node, (way, forward), exit) / pace(map, exit.way);
            (way, forward, along) = (exit.way, exit.forward, exit.edge);
        }
        stood
    }

    /// The place on the way from somewhere to the stop that is so many metres before that.
    pub fn before(&self, map: &Map<'_>, from: (usize, bool, f32), left: f32) -> Option<(usize, bool, f32)> {
        let (mut way, mut forward, mut along) = from;
        let mut more = (self.left(map, way, forward, along)? - left).max(0.0);
        // More junctions than any way has.
        for _ in 0..500 {
            let toward = if forward { 1.0 } else { -1.0 };
            let ahead = self.stop.ahead(map, way, forward, along);
            let next = map.junctions.next(way, forward, along);
            let room = ahead.or_else(|| next.map(|it| (if forward { it.from } else { it.to } - along) * toward))?;
            if more <= room || ahead.is_some() {
                return Some((way, forward, along + toward * more.min(room)));
            }
            let node = next?.node;
            let (exit, _) = self.best(map, node, way, forward)?;
            more = (more - room - across(map, node, (way, forward), exit)).max(0.0);
            (way, forward, along) = (exit.way, exit.forward, exit.edge);
        }
        None
    }
}

/// How fast one gets on along a road. Through narrow lanes nobody goes who doesn't have to.
fn pace(map: &Map<'_>, way: usize) -> f32 {
    let road = &map.roads.ways[way];
    brisk(road) * if is_tight(road) { 0.4 } else { 1.0 }
}

/// How many seconds one loses at a junction, coming along a road.
fn crossing(map: &Map<'_>, node: usize, (way, forward): (usize, bool), turn: f32) -> f32 {
    let arrival = map.junctions.arrival(node, way, forward);
    let waits = arrival.map_or(0.0, |it| if it.light.is_some() { LIGHT } else if it.yields { YIELDS } else { 0.5 });
    waits + if turn.abs() < 0.5 { 0.0 } else { TURNS[usize::from(turn > 0.0)] }
}

/// How many metres it is from one side of a junction to another.
fn across(map: &Map<'_>, node: usize, (way, forward): (usize, bool), exit: &Arm) -> f32 {
    let Some(arrival) = map.junctions.arrival(node, way, forward) else { return 0.0 };
    let edge = |it: &Arm| -> Vec2 { map.roads.ways[it.way].course.at(it.edge).place };
    edge(arrival).distance(edge(exit))
}
