//! His own car on its way to a place that he has marked on the map, without his hands at the wheel. For whoever drives
//! around him it is one of them then, and it drives as they do: it keeps to its lane, waits at red lights and for whoever
//! goes first, gets around what stands in the way, and stops at the kerb. Only what its wheels do is up to the physics.
//!
//! If its lane is not simply ahead of it, it first has to get there: see shunt.rs.

use std::f32::consts::FRAC_PI_2;

use glam::{Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use studio_assets::cars::Class;
use studio_core::right_of;

use super::guide::{Guide, Parked, Stop};
use super::hired::{is_there, still_ahead};
use super::path::{Map, Path};
use super::roads::{Lanes, brisk, is_open, offset};
use super::shunt::{Room, Search, Shunt, Stand, press};
use super::vehicle::{Hired, Vehicle};
use super::{AHEAD, Roadbed, Traffic, Walking};
use crate::STEP;
use crate::car::{Car, Pedals};
use crate::crowd::Luck;
use crate::land::Surroundings;
use crate::math::{approach, heading_of};
use crate::rolling::Rolling;

/// So many times as fast as others it goes, and so many seconds behind whoever is ahead of it. A scooter rides so many
/// metres closer to the kerb than the middle of its lane.
const HASTE: f32 = 1.1;
const APART: f32 = 1.2;
const LEFT: f32 = 0.45;
/// It finds its way from a road whose edge is no further away than this, in metres, and no higher or lower than that.
const REACHES: f32 = 26.0;
const LEVEL: f32 = 3.5;
/// To turn round is as bad as so many metres more: from a standstill, and while it moves. A metre between it and the road is
/// as bad as so many, and a metre that he has to walk in the end.
const ROUND: [f32; 2] = [110.0, 260.0];
const AWAY: f32 = 3.0;
const WALKS: f32 = 6.0;
/// It looks at so many roads around the place where it is to go.
const ROADS: usize = 6;
/// It gets into its lane as it goes if it faces that way by so many radians, and is no further away from it than so many
/// metres. Whoever is faster than this, in metres a second, has no choice.
const MERGES: (f32, f32) = (0.75, 6.5);
const ROLLS: f32 = 4.0;
/// A bend that it could not brake for any more by so many metres a second, every second, is too close. It goes past that.
const LATE: f32 = 3.0;
/// It has lost its lane once it is so many metres away from it, or faces so many radians away from that.
const LOST: (f32, f32) = (2.6, 1.0);
/// The front wheels turn towards the lane as much as it takes to get back to it with so many metres a second for each metre.
const HOLDS: f32 = 1.5;
/// How soon the pedals and the wheel follow what its driver wants: metres a second, every second, more in every second, with
/// care and in need, and parts of a full lock in every second.
const FEET: [f32; 2] = [5.0, 45.0];
const HANDS: f32 = 3.2;
/// Whoever pushes for so many seconds without getting anywhere looks for another way, and pushes harder until then: by so many
/// metres a second, every second, for each second. Whoever stands behind something that nobody moves away looks for one after
/// so many. After so many times without any it gives up, and once it has tried to get into its lane for so many seconds.
const STUCK: f32 = 1.6;
const HEAVES: f32 = 4.0;
const STANDS: f32 = 7.0;
const TRIES: u32 = 3;
const VAIN: f32 = 45.0;
/// On its way into its lane it lets others through for so many seconds. Then it leaves them less room, and after more of them it
/// looks for a way around them.
const PATIENT: [f32; 2] = [3.0, 7.0];
/// Whoever sits in a car that stands no more than so many metres ahead of it will drive on.
const QUEUES: f32 = 12.0;
/// How softly it stops if it does not drive on, in metres a second, every second.
const SOFTLY: f32 = 2.6;
/// So many metres before its end it looks whether there is room.
const LOOKS: f32 = 65.0;

/// What a car that drives itself has in mind, besides what all others in the streets have.
pub(super) struct Own {
    pub key: u32,
    to: Vec2,
    does: Does,
    /// How fast it should be by now, in metres a second, how fast that changes, and how far the wheel is turned.
    pace: f32,
    push: f32,
    steer: f32,
    /// For how many seconds it has pushed in vain, and for how many it has stood for others, or behind something with nobody in
    /// it. How often it has looked for another way since it got on, and for how many seconds it has not been in its lane.
    stuck: f32,
    waits: f32,
    tries: u32,
    vain: f32,
    /// Once it is past that place on its path it finds the best way anew.
    missed: Option<f32>,
    /// There was no room for it to turn round.
    tight: bool,
    /// What it has pushed against in vain, such as a high kerb: it does not try that again.
    bumps: Vec<Rolling>,
    /// It knows whether there is room at the end.
    looked: bool,
    /// Seconds since it began.
    clock: f32,
}

/// What it is about.
enum Does {
    /// It brakes, and then looks for the way into its lane, so many metres ahead of where that is.
    Looks(f32, Option<Search>),
    Shunts(Shunt),
    /// On along its lane.
    Drives,
    /// It stops where it is, and stays there.
    Stops(Ends),
}

/// How it is about a car that drives itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ends {
    /// It is where it was to go.
    There,
    /// It can't get any further.
    Stuck,
    /// It has been told to stop.
    Told,
}

/// The way that it takes.
struct Way {
    path: Path,
    guide: Guide,
    from: (usize, bool, f32),
    missed: Option<f32>,
}

impl Way {
    /// The best one from where a car is to where one gets closest to a place. If it is too `tight` there to turn round, only
    /// one that goes on where the car faces.
    fn find(map: &Map<'_>, car: &Car, to: Vec2, parked: &[Parked], tight: bool) -> Option<Self> {
        let (place, turn) = car.now;
        let (flat, ahead) = (place.xz(), (turn * Vec3::Z).xz().normalize_or(Vec2::Y));
        let level = place.y - car.kind.ride();
        // Where it could set off: how far from the edge of a road, which one that is, and where on it.
        let open = || map.roads.ways.iter().enumerate().filter(|(_, it)| is_open(it));
        let starts: Vec<(f32, usize, f32)> = open().filter_map(|(way, road)| {
            let (along, across) = road.course.nearest(flat)?;
            let edge = (across.abs() - road.half_at(along)).max(0.0);
            (edge < REACHES && (road.course.at(along).height - level).abs() < LEVEL).then_some((edge, way, along))
        }).collect();
        let mut ends: Vec<(f32, usize, f32)> = open().filter_map(|(way, road)| {
            let (along, across) = road.course.nearest(to)?;
            Some(((across.abs() - road.half_at(along)).max(0.0), way, along))
        }).collect();
        ends.sort_by(|a, b| a.0.total_cmp(&b.0));
        let sizes = [car.kind.body.x, 2.0 * car.kind.body.z, car.kind.body.z + 1.0];
        let round = ROUND[usize::from(car.speed > ROLLS)];
        for &(_, way, along) in ends.iter().take(ROADS) {
            let at = map.roads.ways[way].course.at(along);
            let mut best: Option<(f32, Guide, (usize, bool, f32))> = None;
            for stop in Stop::anywhere_beside(map, vec3(at.place.x, at.height, at.place.y), sizes, parked) {
                let walks = WALKS * map.roads.ways[stop.way].course.at(stop.along).place.distance(to);
                let guide = Guide::to(map, stop);
                let mut least: Option<(f32, (usize, bool, f32))> = None;
                for &(edge, way, along) in &starts {
                    let road = &map.roads.ways[way];
                    for forward in [true, false].into_iter().filter(|it| *it || !road.one_way) {
                        let Some(left) = guide.left(map, way, forward, along) else { continue };
                        let faces = road.course.at(along).ahead.dot(ahead) * if forward { 1.0 } else { -1.0 };
                        if tight && faces < 0.0 {
                            continue;
                        }
                        // From beside the road it has to turn into it anyway.
                        let turns = if faces > 0.5 { 0.0 } else if edge > 1.0 { 0.2 * round } else { round };
                        let cost = left + turns + AWAY * edge + 2.0 * (1.0 - faces) + walks;
                        if least.is_none_or(|it| cost < it.0) {
                            least = Some((cost, (way, forward, along)));
                        }
                    }
                }
                if let Some((cost, from)) = least.filter(|it| best.as_ref().is_none_or(|best| it.0 < best.0)) {
                    best = Some((cost, guide, from));
                }
            }
            if let Some((_, guide, from)) = best {
                return Some(Self::lay(map, car, guide, from));
            }
        }
        None
    }

    /// Lays the path, past all bends that are too close by now.
    fn lay(map: &Map<'_>, car: &Car, mut guide: Guide, from: (usize, bool, f32)) -> Self {
        let mut missed = None;
        let mut path = lay(map, car, &guide, from);
        for _ in 0..3 {
            let brakes = (car.speed * car.speed - ROLLS * ROLLS) / (2.0 * LATE);
            let at = path.nearest(front(car), 0.0, 40.0);
            let late = path.gates.front().filter(|it| it.turn.abs() > 0.5 && it.from - at < brakes);
            let Some((node, to)) = late.map(|it| (it.node, it.to)) else { break };
            let spot = path.at(to + 2.0);
            let Some(way) = spot.way else { break };
            let along = map.roads.ways[way].course.nearest(spot.place).map_or(0.0, |it| it.0);
            guide.misses(node, way, map.roads.ways[way].course.at(along).ahead.dot(spot.ahead) > 0.0, map);
            if guide.left(map, from.0, from.1, from.2).is_none() {
                guide = Guide::to(map, guide.stop);
                break;
            }
            path = lay(map, car, &guide, from);
            missed = path.gates.front().map(|it| it.to);
        }
        Self { path, guide, from, missed }
    }
}

/// A path from a place on a road to where a guide knows the way, in the lane that is closest to a car.
fn lay(map: &Map<'_>, car: &Car, guide: &Guide, (way, forward, along): (usize, bool, f32)) -> Path {
    let road = &map.roads.ways[way];
    let across = road.course.nearest(front(car)).map_or(0.0, |it| it.1);
    let off = |lane: &usize| (offset(road, forward, *lane) - across).abs();
    let lane = (0..Lanes::of(road).count).min_by(|a, b| off(a).total_cmp(&off(b))).unwrap_or(0);
    let left = if car.kind.class == Class::Scooter { LEFT } else { 0.0 };
    let mut path = Path::beside(map, (way, forward, along), lane, left);
    path.brisk = true;
    path.spots.iter_mut().for_each(|it| it.most = brisk(road));
    // It knows the way everywhere, and leaves nothing to luck.
    path.lead(map, &mut Luck::default(), Some(guide), 0.0, AHEAD);
    path
}

/// Between the front wheels of a car.
fn front(car: &Car) -> Vec2 {
    (car.now.0 + car.now.1 * car.kind.wheels[0].with_x(0.0)).xz()
}

/// Whether a car is no longer in its lane.
fn is_lost(it: &Vehicle, car: &Car) -> bool {
    let on = it.path.at(it.at);
    front(car).distance(on.place) > LOST.0 || it.ahead().angle_to(on.ahead).abs() > LOST.1
}

/// Something right in front of a car, or behind it, as wide as that.
fn bump(car: &Car, behind: bool) -> Rolling {
    let own = Stand::of(car).takes(car.kind);
    let toward = if behind { -1.0 } else { 1.0 };
    Rolling { place: own.place + own.ahead * toward * (own.half.y + 0.25), half: vec2(own.half.x, 0.15), ..own }
}

/// What stands there, for whoever looks for a place at the kerb.
fn parked(cars: &[Rolling]) -> Vec<Parked> {
    cars.iter().map(|it| (it.place, it.ahead, it.half)).collect()
}

impl Own {
    /// Gets into its lane as it goes, if nothing is in the way of that.
    fn merges(it: &mut Vehicle, car: &Car, room: &Room<'_>) -> bool {
        let (on, front, ahead) = (it.path.at(it.at), front(car), it.ahead());
        let off = front.distance(on.place);
        if ahead.angle_to(on.ahead).abs() > MERGES.0 || off > MERGES.1 {
            return false;
        }
        let within = 5.0 + 2.5 * off + 1.2 * it.speed;
        let mut path = it.path.clone();
        path.join(it.at, front, ahead, within);
        let base = it.kind.wheelbase();
        let holds = |at: f32| {
            let (spot, rear) = (path.at(at), path.at((at - base).max(0.0)).place);
            let faces = (spot.place - rear).normalize_or(spot.ahead).to_angle();
            let stand = Stand { place: spot.place - Vec2::from_angle(faces) * base, faces, level: spot.height };
            room.holds(stand, 0.05).is_some()
        };
        let free = it.speed > ROLLS || (2..).map(|step| it.at + 1.5 * step as f32).take_while(|at| *at < it.at + within).all(holds);
        if free {
            it.path = path;
        }
        free
    }

    /// Goes on along another way, or looks for how to get there first.
    fn sets_off(&mut self, it: &mut Vehicle, way: Way, car: &Car, room: &Room<'_>) {
        it.put_on(way.path);
        it.at = it.path.nearest(front(car), 0.0, 40.0);
        it.is_at(car);
        it.hired = Some(Hired { guide: Some(way.guide), from: Some(way.from), parks: false, sets_off: car.speed < 1.0 });
        (self.pace, self.push, self.missed, self.looked) = (car.speed.max(0.0), 0.0, way.missed, false);
        self.does = if Self::merges(it, car, room) { Does::Drives } else { Does::Looks(3.0, None) };
    }

    /// The places in its lane where it could get into that, from so many metres ahead on.
    fn goals(it: &Vehicle, from: f32) -> Vec<(Vec2, Vec2)> {
        (0..12).map(|step| it.path.at(it.at + from + 3.0 * step as f32)).map(|it| (it.place, it.ahead)).collect()
    }

    /// One step. `cars` are all but itself, and `queues` tells that somebody waits ahead of it.
    fn goes_on(&mut self, it: &mut Vehicle, map: &Map<'_>, mut room: Room<'_>, car: &Car, (cars, queues): (&[Rolling], bool), people: &[Walking]) {
        room.cars.extend(&self.bumps);
        let goes = car.speed.abs() > 0.3;
        self.clock += STEP;
        self.vain += if matches!(self.does, Does::Looks(..) | Does::Shunts(_)) { STEP } else { 0.0 };
        if self.vain > VAIN && !matches!(self.does, Does::Stops(_)) {
            self.does = Does::Stops(Ends::Stuck);
        }
        match &mut self.does {
            Does::Stops(_) => {}
            Does::Looks(from, search) => {
                if goes {
                    return;
                }
                let search = search.get_or_insert_with(|| Search::new(Stand::of(car), &Self::goals(it, *from), car.kind));
                let Some(found) = search.goes_on(&room) else { return };
                self.stuck = 0.0;
                self.does = match found {
                    Some(way) => Does::Shunts(way),
                    // It may be that whatever is in the way goes away.
                    None if self.tries > 0 && self.tries < 2 * TRIES && !is_lost(it, car) => Does::Drives,
                    None if !self.tight => {
                        // A long one can't turn round in a narrow lane. It goes on to where the lane leads, and turns there.
                        self.tight = true;
                        match Way::find(map, car, self.to, &[], true) {
                            Some(way) => return self.sets_off(it, way, car, &room),
                            None => Does::Stops(Ends::Stuck),
                        }
                    }
                    None => Does::Stops(Ends::Stuck),
                };
            }
            Does::Shunts(way) => {
                way.goes_on(car);
                way.waits = !way.is_over() && way.is_held_up(car.kind, cars, people, self.waits < PATIENT[0]);
                self.waits = if goes { 0.0 } else { self.waits + STEP };
                self.stuck = if goes || way.waits { 0.0 } else { self.stuck + STEP };
                if way.is_over() {
                    self.stuck = 0.0;
                    it.waits = 0.0;
                    if let Some(hired) = &mut it.hired {
                        hired.sets_off = true;
                    }
                    self.does = if Self::merges(it, car, &room) { Does::Drives } else { self.looks_again(3.0) };
                } else if self.stuck > STUCK {
                    let backwards = way.wants(car).1;
                    self.bumps.push(bump(car, backwards));
                    self.does = self.looks_again(3.0);
                } else if self.waits > PATIENT[1] {
                    self.does = self.looks_again(3.0);
                }
            }
            Does::Drives => {
                if is_lost(it, car) {
                    self.does = match Way::find(map, car, self.to, &[], false) {
                        Some(way) => return self.sets_off(it, way, car, &room),
                        None => Does::Stops(Ends::Stuck),
                    };
                    return;
                }
                if is_there(it) {
                    self.does = Does::Stops(Ends::There);
                    return;
                }
                if it.speed > 3.0 {
                    (self.tries, self.vain, self.tight) = (0, 0.0, false);
                    self.bumps.clear();
                }
                if self.missed.is_some_and(|to| it.at > to) {
                    self.missed = None;
                    if let Some(hired) = &mut it.hired {
                        hired.guide = hired.guide.take().map(|guide| Guide::to(map, guide.stop));
                    }
                }
                self.finds_room(it, map, &room);
                self.waits = if it.waits > 0.0 && it.whom.is_none() && !queues { self.waits + STEP } else { 0.0 };
                self.stuck = if goes || self.pace < 0.8 { 0.0 } else { self.stuck + STEP };
                if self.stuck > STUCK {
                    self.bumps.push(bump(car, false));
                    self.does = self.looks_again(3.0);
                } else if self.waits > STANDS * (1.0 + self.tries as f32) {
                    // Something stands there for good. There may be a way around it all the same.
                    self.does = self.looks_again(7.0);
                }
            }
        }
    }

    /// Looks for a way that begins so many metres ahead, or gives up.
    fn looks_again(&mut self, from: f32) -> Does {
        (self.stuck, self.waits) = (0.0, 0.0);
        self.tries += 1;
        if self.tries > 2 * TRIES { Does::Stops(Ends::Stuck) } else { Does::Looks(from, None) }
    }

    /// Stops somewhere else if something stands by now where it was to stop.
    fn finds_room(&mut self, it: &mut Vehicle, map: &Map<'_>, room: &Room<'_>) {
        if self.looked || !it.path.ends || it.path.length() - it.at > LOOKS {
            return;
        }
        self.looked = true;
        let Some(old) = it.hired.as_ref().and_then(|it| it.guide.as_ref()).map(|it| it.stop) else { return };
        let at = map.roads.ways[old.way].course.at(old.along);
        let sizes = [it.kind.body.x, 2.0 * it.kind.body.z, 0.0];
        let stops = Stop::anywhere_beside(map, vec3(at.place.x, at.height, at.place.y), sizes, &parked(&room.cars));
        let (way, forward, along) = (old.way, old.forward, map.roads.ways[old.way].course.nearest(it.flat()).map_or(0.0, |it| it.0));
        let toward = if forward { 1.0 } else { -1.0 };
        let ahead = |stop: &&Stop| stop.way == way && stop.forward == forward && (stop.along - along) * toward > 20.0;
        let Some(new) = stops.iter().find(ahead).filter(|it| (it.along - old.along).abs() > 1.0).copied() else { return };
        if it.path.think_again(map, it.at + 3.0 + 0.6 * it.speed)
            && let Some(hired) = &mut it.hired
        {
            hired.guide = Some(Guide::to(map, new));
        }
    }

    /// What the wheel and the pedals do.
    fn pedals(&mut self, it: &Vehicle, car: &Car) -> Pedals {
        let (wants, turned, backwards) = match &self.does {
            Does::Stops(_) | Does::Looks(..) => (None, None, false),
            Does::Shunts(way) => {
                let (gains, backwards, turned) = way.wants(car);
                (gains, Some(turned), backwards)
            }
            Does::Drives => {
                let wants = it.wants();
                self.push = approach(self.push, wants, FEET[usize::from(wants < -4.0)] * STEP);
                self.pace = (self.pace + self.push * STEP).clamp(car.speed - 1.0, car.speed + 1.2).max(0.0);
                let stands = wants <= 0.0 && self.pace < 0.3 && car.speed.abs() < 0.3;
                ((!stands).then(|| self.push + 1.6 * (self.pace - car.speed)), Some(keeps(it, car)), false)
            }
        };
        if let Some(turned) = turned {
            self.steer = approach(self.steer, (turned / car.kind.lock(car.speed)).clamp(-1.0, 1.0), HANDS * STEP);
        }
        let own = match wants {
            Some(gains) => press(car, gains + HEAVES * self.stuck, backwards),
            // Softly, until it stands.
            None if car.speed.abs() > 0.4 && matches!(self.does, Does::Stops(_) | Does::Looks(..)) => press(car, -SOFTLY, car.speed < 0.0),
            None => Pedals::held(),
        };
        Pedals { steer: self.steer, smooth_steering: true, ..own }
    }
}

/// How far the front wheels have to be turned to the right, in radians, so that they stay on the path (Thrun and others 2006).
fn keeps(it: &Vehicle, car: &Car) -> f32 {
    let speed = car.speed.max(0.0);
    let (on, soon) = (it.path.at(it.at), it.path.at(it.at + 0.4 + 0.16 * speed));
    let off = (front(car) - on.place).dot(right_of(on.ahead));
    (it.ahead().angle_to(soon.ahead) - (HOLDS * off / (2.0 + speed)).atan()).clamp(-FRAC_PI_2, FRAC_PI_2)
}

impl Traffic {
    /// Lets a car that the physics moves drive itself to wherever one gets closest to a place. `cars` are all that there
    /// are. Returns whether there is a way.
    pub(crate) fn takes_the_wheel(&mut self, around: &Surroundings, car: &Car, to: Vec2, cars: &[Rolling]) -> bool {
        let Some(make) = self.makes.first() else { return false };
        let land = around.land.clone();
        let map = Map { roads: &land.roads, junctions: &self.junctions };
        let room = Room { around, bed: &Roadbed { land: &land, decks: &self.decks }, kind: car.kind, cars: stands(car, cars) };
        let Some(way) = Way::find(&map, car, to, &parked(&room.cars), false) else { return false };
        let mut it = Vehicle::of(car, make, way.path.clone(), Luck::new(self.luck.draw()));
        (it.haste, it.apart) = (HASTE, APART);
        let steer = self.own.as_ref().map_or(0.0, |it| it.1.steer);
        let mut own = Own { key: car.key, to, does: Does::Drives, pace: 0.0, push: 0.0, steer, stuck: 0.0, waits: 0.0, tries: 0, vain: 0.0, missed: None, tight: false, bumps: Vec::new(), looked: false, clock: 0.0 };
        own.sets_off(&mut it, way, car, &room);
        self.own = Some((it, own));
        true
    }

    /// Nobody but its driver steers it any more.
    pub(crate) fn leaves_the_wheel(&mut self) {
        self.own = None;
    }

    /// It stops where it is.
    pub(crate) fn stops_itself(&mut self) {
        if let Some((_, own)) = self.own.as_mut().filter(|it| !matches!(it.1.does, Does::Stops(_))) {
            own.does = Does::Stops(Ends::Told);
        }
    }

    /// Whether it has stopped for good, and why.
    pub(crate) fn has_stopped_itself(&self) -> Option<Ends> {
        match self.own.as_ref()?.1.does {
            Does::Stops(why) => Some(why),
            _ => None,
        }
    }

    /// One step for the car that drives itself, before the others look at where it is. `cars` are all that there are.
    pub(crate) fn drives_itself(&mut self, around: &Surroundings, car: &Car, cars: &[(Rolling, bool)], people: &[Walking]) {
        let Some((mut it, mut own)) = self.own.take() else { return };
        if own.key == car.key {
            let others: Vec<Rolling> = cars.iter().map(|it| it.0).chain(self.rolling()).filter(|it| it.key != car.key).collect();
            let (nose, ahead) = (front(car), (car.now.1 * Vec3::Z).xz());
            let is_ahead = |to: Vec2| (0.0..QUEUES).contains(&to.dot(ahead)) && to.perp_dot(ahead).abs() < 2.0;
            let queues = cars.iter().any(|(it, driven)| *driven && it.key != car.key && it.ahead.dot(ahead) > 0.3 && is_ahead(it.place - nose));
            let land = around.land.clone();
            let map = Map { roads: &land.roads, junctions: &self.junctions };
            let mut there = stands(car, &others);
            let stays = people.iter().filter(|it| it.velocity.length() < 0.2);
            there.extend(stays.map(|it| Rolling { key: 0, place: it.place, level: it.level, velocity: Vec2::ZERO, ahead: Vec2::Y, half: Vec2::splat(0.3), turns: 0.0, minds: false }));
            let room = Room { around, bed: &Roadbed { land: &land, decks: &self.decks }, kind: car.kind, cars: there };
            it.is_at(car);
            own.goes_on(&mut it, &map, room, car, (&others, queues), people);
        }
        self.own = Some((it, own));
    }

    /// What the wheel and the pedals of a car do, if it drives itself.
    pub(crate) fn own_pedals(&mut self, car: &Car) -> Option<Pedals> {
        let (it, own) = self.own.as_mut().filter(|it| it.1.key == car.key)?;
        Some(own.pedals(it, car))
    }

    /// As long as it is on its way along its lane it is one of the others. Returns what else there is to it.
    pub(super) fn joins_in(&mut self) -> Option<Own> {
        let (it, own) = self.own.take_if(|it| matches!(it.1.does, Does::Drives))?;
        self.vehicles.push(it);
        Some(own)
    }

    /// The others have looked at it, and it is on its own again.
    pub(super) fn leaves_them(&mut self, own: Option<Own>) {
        let Some(own) = own else { return };
        if let Some(index) = self.vehicles.iter().position(|it| it.key == own.key) {
            self.own = Some((self.vehicles.remove(index), own));
        }
    }

    /// How bright the lamps of a car are, if it drives itself. It blinks before it turns, as all of them do.
    pub(crate) fn own_lamps(&self, car: &Car) -> Option<[f32; 4]> {
        let (it, own) = self.own.as_ref().filter(|it| it.1.key == car.key)?;
        let [ahead, behind, reverse, _] = car.lamps(true);
        let blinks = if matches!(own.does, Does::Drives) { it.blinks(own.clock) } else { 0.0 };
        Some([ahead, behind, reverse, blinks])
    }

    /// Where it will be in so many metres, and which way it faces there, while it drives itself.
    pub(crate) fn own_way(&self, metres: f32) -> Option<(Vec3, f32)> {
        let (it, _) = self.own.as_ref().filter(|it| matches!(it.1.does, Does::Drives))?;
        let spot = it.path.at(it.at + metres);
        Some((vec3(spot.place.x, spot.height, spot.place.y), heading_of(vec3(spot.ahead.x, 0.0, spot.ahead.y))))
    }

    /// What it is up to, for finding faults: that, how many times it has looked for another way, how far it is to the right of
    /// its lane, in metres, how far it is turned away from that, in radians, and what one tells of the others.
    pub(crate) fn tell_of_own(&self, car: &Car) -> Option<String> {
        let (it, own) = self.own.as_ref()?;
        let does = match &own.does {
            Does::Looks(..) => "looks",
            Does::Shunts(way) if way.waits => "waits",
            Does::Shunts(_) => "shunts",
            Does::Drives => "drives",
            Does::Stops(_) => "stops",
        };
        let on = it.path.at(it.at);
        let off = (front(car) - on.place).dot(right_of(on.ahead));
        Some(format!("{does},{},{off:.2},{:.2},{}", own.tries, on.ahead.angle_to(it.ahead()), it.tell()))
    }

    /// How many metres of its way are left.
    pub(crate) fn own_left(&self, around: &Surroundings) -> Option<f32> {
        still_ahead(&Map { roads: &around.land.roads, junctions: &self.junctions }, &self.own.as_ref()?.0)
    }
}

/// Everything that stands around a car.
fn stands(car: &Car, cars: &[Rolling]) -> Vec<Rolling> {
    let near = |it: &&Rolling| it.key != car.key && it.velocity.length() < 0.5;
    cars.iter().filter(near).copied().collect()
}
