//! A test drive without hands: steers a car along a road, keeping left, at the
//! speed a driver would choose there, stops at red lights, and notes every place
//! where a wheel jolts or leaves the ground, the car leaves the road, or it gets
//! stuck.

use glam::{Vec2, Vec3, Vec3Swizzles, vec2};
use studio_core::{Light, Network, RoadKind, Station, right_of};

use crate::car::{Car, Pedals};
use crate::math::heading_of;

/// Metres a second that a driver takes in bends, sideways, and to slow down.
const SIDEWAYS: f32 = 2.6;
const SLOWING: f32 = 2.8;

/// What happened somewhere on the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Happening {
    /// A suspension was pushed in or let out by so many metres within a step.
    Jolt(f32),
    /// A wheel left the ground.
    Airborne,
    /// The middle of the car was so many metres beyond the edge of the asphalt.
    OffRoad(f32),
    Stuck,
}

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub seconds: f32,
    pub place: Vec3,
    pub what: Happening,
}

/// The record of a drive.
#[derive(Clone, Debug, Default)]
pub struct Trip {
    pub road: String,
    /// Of the road, and as far as the car got.
    pub length: f32,
    pub metres: f32,
    pub seconds: f32,
    /// Metres a second.
    pub fastest: f32,
    /// How many seconds it stood at red lights, and at how many of them.
    pub waited: f32,
    pub lights: u32,
    pub events: Vec<Event>,
    pub finished: bool,
    /// It gave up.
    pub failed: bool,
}

/// A part of a road, from one place along it to another: backwards if it ends before it begins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    pub way: usize,
    pub from: f32,
    pub to: f32,
}

impl Leg {
    fn length(self) -> f32 {
        (self.to - self.from).abs()
    }

    fn forwards(self) -> bool {
        self.to >= self.from
    }

    /// How far along this part a place of the road lies. Before its beginning that is less
    /// than nothing.
    fn along(self, at: f32) -> f32 {
        if self.forwards() { at - self.from } else { self.from - at }
    }
}

/// Parts of roads driven one after the other.
#[derive(Clone, Debug, Default)]
pub struct Route {
    pub legs: Vec<Leg>,
}

impl Route {
    /// The roads in the order given, each entered at the end that lies closer to
    /// where the one before ended.
    pub fn through(roads: &Network, ways: &[usize]) -> Self {
        let mut legs = Vec::new();
        let mut end: Option<Vec2> = None;
        for &way in ways {
            let course = &roads.ways[way].course;
            let (first, last) = (course.at(0.0).place, course.at(course.length).place);
            let forwards = end.is_none_or(|end| end.distance(first) <= end.distance(last));
            end = Some(if forwards { last } else { first });
            let (from, to) = if forwards { (0.0, course.length) } else { (course.length, 0.0) };
            legs.push(Leg { way, from, to });
        }
        Self { legs }
    }

    fn length(&self, leg: usize) -> f32 {
        self.legs[leg].length()
    }

    /// A place on a leg, so many metres from where it is entered, with the way
    /// that leads on along the route.
    fn at(&self, roads: &Network, leg: usize, along: f32) -> Station {
        let it = self.legs[leg];
        let along = along.clamp(0.0, it.length());
        let course = &roads.ways[it.way].course;
        if it.forwards() {
            return course.at(it.from + along);
        }
        let at = course.at(it.from - along);
        Station { ahead: -at.ahead, grade: -at.grade, ..at }
    }

    /// The leg and the place on it so many metres further on, or `None` past the end.
    fn on(&self, mut leg: usize, mut along: f32) -> Option<(usize, f32)> {
        loop {
            let length = self.legs.get(leg)?.length();
            if along <= length {
                return Some((leg, along));
            }
            along -= length;
            leg += 1;
        }
    }

    /// From a place on a leg to the end of the route.
    fn left(&self, leg: usize, along: f32) -> f32 {
        let rest: f32 = (leg + 1..self.legs.len()).map(|it| self.length(it)).sum();
        self.length(leg) - along + rest
    }

    pub fn total(&self) -> f32 {
        self.legs.iter().map(|it| it.length()).sum()
    }

    /// Places on its lanes, so many metres apart, from its beginning to its end.
    pub(crate) fn lanes(&self, roads: &Network, every: f32) -> Vec<Vec3> {
        let count = (self.total() / every).ceil().max(1.0) as usize;
        (0..=count).filter_map(|it| self.on(0, (it as f32 * every).min(self.total() - 0.01).max(0.0))).map(|(leg, along)| self.on_lane(roads, leg, along).0).collect()
    }

    /// The place on its lane that is so many metres before the end, as somewhere on the ground
    /// and a heading.
    pub fn before_end(&self, roads: &Network, left: f32) -> Option<(Vec3, f32)> {
        let (leg, along) = self.on(0, (self.total() - left).max(0.0))?;
        Some(self.on_lane(roads, leg, along))
    }

    fn on_lane(&self, roads: &Network, leg: usize, along: f32) -> (Vec3, f32) {
        let at = self.at(roads, leg, along);
        let place = at.place + right_of(at.ahead) * lane(roads, self.legs[leg].way);
        (Vec3::new(place.x, at.height, place.y), heading_of(Vec3::new(at.ahead.x, 0.0, at.ahead.y)))
    }
}

pub struct Autopilot {
    pub route: Route,
    leg: usize,
    along: f32,
    pub trip: Trip,
    stuck: f32,
    /// It stands at a red light.
    waiting: bool,
    off_road: bool,
    /// The suspensions at the step before, and when each kind of event was noted last.
    springs: Option<[(bool, f32); 4]>,
    quiet_until: [f32; 3],
    last: Option<Vec3>,
}

impl Autopilot {
    pub fn new(route: Route, name: &str) -> Self {
        Self {
            trip: Trip {
                road: name.to_owned(),
                length: route.total(),
                ..Trip::default()
            },
            route,
            leg: 0,
            along: start_along(),
            stuck: 0.0,
            waiting: false,
            off_road: false,
            springs: None,
            quiet_until: [0.0; 3],
            last: None,
        }
    }

    /// Where the drive begins: on the left lane, a few metres into the first
    /// road, as the place on the ground and the heading.
    pub fn start(roads: &Network, route: &Route) -> (Vec3, f32) {
        route.on_lane(roads, 0, start_along())
    }

    /// It goes on from so many metres before the end of the route.
    pub fn go_on_from(&mut self, left: f32) {
        if let Some((leg, along)) = self.route.on(0, (self.route.total() - left).max(0.0)) {
            (self.leg, self.along) = (leg, along);
        }
        (self.stuck, self.waiting, self.springs, self.last) = (0.0, false, None, None);
    }

    /// How fast one drives where it is, in metres a second, with these bends ahead.
    pub fn pace(&self, roads: &Network, speed: f32) -> f32 {
        let route = &self.route;
        // As fast as the roads and their bends allow, slowing down in time.
        let limit = |leg: usize| -> f32 {
            match roads.ways[route.legs[leg].way].kind {
                RoadKind::Highway => 22.2,
                RoadKind::Main => 16.7,
                RoadKind::Street => 12.5,
                RoadKind::Lane => 8.3,
            }
        };
        let mut wanted: f32 = limit(self.leg).min((2.0 * SLOWING * (self.left() - 8.0).max(0.0)).sqrt());
        let look = 12.0 + speed.max(limit(self.leg)).powi(2) / (2.0 * SLOWING);
        let mut ahead_by = 0.0;
        while ahead_by < look {
            let Some((leg, at)) = route.on(self.leg, self.along + ahead_by) else { break };
            let before = route.at(roads, leg, at - 3.0);
            let after = route.on(leg, at + 3.0).map(|(leg, at)| route.at(roads, leg, at));
            let after = after.unwrap_or(before);
            let bend = before.ahead.angle_to(after.ahead).abs() / 6.0;
            let fits = (SIDEWAYS / bend.max(1e-4)).sqrt().min(limit(leg));
            wanted = wanted.min((fits * fits + 2.0 * SLOWING * ahead_by).sqrt());
            ahead_by += 3.0;
        }
        wanted
    }

    /// Metres to the end of the route.
    pub fn left(&self) -> f32 {
        self.route.left(self.leg, self.along)
    }

    /// How many metres the car has left to the line where it has to stop, if the next
    /// lights are red, or yellow and it still can.
    fn halt(&self, roads: &Network, car: &Car, time: f32) -> Option<f32> {
        /// It looks no further than this, stops so far before the line, and drives on
        /// once it is that far beyond it.
        const FURTHEST: f32 = 90.0;
        const CLEAR: f32 = 0.9;
        const BEYOND: f32 = 1.5;
        let nose = car.kind.body.z + CLEAR;
        let mut from = -self.along;
        for leg in self.leg..self.route.legs.len() {
            let part = self.route.legs[leg];
            let length = part.length();
            let lines = roads.approaches(part.way).filter(|it| it.forward == part.forwards()).filter_map(|it| {
                let stop = part.along(it.stop());
                (0.0..=length).contains(&stop).then(|| (from + stop - nose, it.timing.at(time).0))
            });
            let red = lines.filter(|(room, light)| match light {
                Light::Green => false,
                Light::Yellow => *room > car.speed * car.speed / (2.0 * SLOWING) + 1.0,
                Light::Red => *room > -CLEAR - BEYOND,
            });
            let next = red.map(|it| it.0).fold(f32::MAX, f32::min);
            from += length;
            if next < f32::MAX || from > FURTHEST {
                return Some(next).filter(|it| *it < FURTHEST);
            }
        }
        None
    }

    /// What the driver does in this step. The clock says what time it is, which the
    /// traffic lights follow, and how long the step takes. Somebody may be on the lane so many
    /// metres ahead.
    pub fn pedals(&mut self, roads: &Network, car: &Car, (time, dt): (f32, f32), room: Option<f32>) -> Pedals {
        let route = &self.route;
        let (place, turn) = car.now;
        let flat = vec2(place.x, place.z);
        let ahead3 = turn * Vec3::Z;
        let ahead = vec2(ahead3.x, ahead3.z).normalize_or(Vec2::Y);
        let speed = car.speed;

        // Where on the route the car is: the closest place a little behind or
        // ahead, on this leg or the next.
        let mut best = (f32::MAX, self.leg, self.along);
        let mut by = -6.0;
        while by <= 30.0 {
            if let Some((leg, along)) = route.on(self.leg, (self.along + by).max(0.0)) {
                let away = route.at(roads, leg, along).place.distance_squared(flat);
                if away < best.0 {
                    best = (away, leg, along);
                }
            }
            by += 0.5;
        }
        (self.leg, self.along) = (best.1, best.2);
        self.trip.seconds += dt;
        if let Some(last) = self.last {
            self.trip.metres += last.distance(place);
        }
        self.last = Some(place);
        self.trip.fastest = self.trip.fastest.max(speed);

        // Steer for a place on the lane ahead.
        let reach = 5.0 + 0.55 * speed.max(0.0);
        let (goal_leg, goal_along) = route
            .on(self.leg, self.along + reach)
            .unwrap_or((route.legs.len() - 1, route.length(route.legs.len() - 1)));
        let toward = route.on_lane(roads, goal_leg, goal_along).0.xz() - flat;
        let angle = toward.dot(right_of(ahead)).atan2(toward.dot(ahead));
        let curve = 2.0 * angle.sin() / toward.length().max(1.0);
        let wheel = (curve * car.kind.wheelbase()).atan();
        let lock = car.kind.lock(speed);
        let steer = (wheel / lock).clamp(-1.0, 1.0);

        let left = route.left(self.leg, self.along);
        let mut wanted = self.pace(roads, speed);
        if left < 8.0 {
            wanted = 0.0;
        }
        let halt = self.halt(roads, car, time);
        if let Some(room) = halt {
            wanted = wanted.min((2.0 * SLOWING * room.max(0.0)).sqrt());
        }
        if let Some(room) = room {
            wanted = wanted.min((2.0 * SLOWING * (room - 5.0).max(0.0)).sqrt());
        }
        let error = wanted - speed;
        let mut pedals = Pedals {
            throttle: (0.35 * error + 0.1).clamp(0.0, 1.0),
            brake: (-0.3 * error).clamp(0.0, 1.0),
            steer,
            smooth_steering: true,
            ..Pedals::default()
        };
        if error > -0.3 && pedals.brake < 0.15 {
            pedals.brake = 0.0;
        } else {
            pedals.throttle = 0.0;
        }

        // At the line it waits.
        let waiting = halt.is_some_and(|room| room < 0.6) && speed.abs() < 1.2;
        if waiting {
            pedals = Pedals { throttle: 0.0, brake: 0.0, handbrake: true, ..pedals };
            self.trip.waited += dt;
            self.trip.lights += u32::from(!self.waiting);
        }
        self.waiting = waiting;

        // Done: standing at the end.
        if left < 10.0 && speed.abs() < 0.3 {
            self.trip.finished = true;
            pedals = Pedals { brake: 0.0, handbrake: true, ..pedals };
        }
        // Stuck.
        self.stuck = if speed.abs() < 0.4 && pedals.throttle > 0.3 { self.stuck + dt } else { 0.0 };
        if self.stuck > 3.0 {
            self.note(Happening::Stuck, place, 2);
            if self.stuck > 8.0 {
                self.trip.finished = true;
                self.trip.failed = true;
            }
        }
        pedals
    }

    /// Looks for what went wrong in the step that just happened.
    pub fn check(&mut self, roads: &Network, car: &Car) {
        let (place, _) = car.now;
        let springs = car.contact();
        if let Some(before) = self.springs {
            let jolt = springs
                .iter()
                .zip(before)
                .filter(|(now, then)| now.0 && then.0)
                .map(|(now, then)| (now.1 - then.1).abs())
                .fold(0.0, f32::max);
            if jolt > 0.04 {
                self.note(Happening::Jolt(jolt), place, 0);
            }
            let up = springs.iter().zip(before).any(|(now, then)| !now.0 && then.0);
            if up && car.speed > 1.0 {
                self.note(Happening::Airborne, place, 0);
            }
        }
        self.springs = Some(springs);
        let flat = vec2(place.x, place.z);
        let edge = roads
            .at_level(flat, place.y - car.kind.ride(), usize::MAX)
            .map_or(f32::MAX, |near| near.edge);
        let off = edge > 0.5;
        if off && !self.off_road {
            self.note(Happening::OffRoad(edge.min(99.0)), place, 1);
        }
        self.off_road = off;
    }

    fn note(&mut self, what: Happening, place: Vec3, kind: usize) {
        let seconds = self.trip.seconds;
        if seconds < self.quiet_until[kind] {
            return;
        }
        self.quiet_until[kind] = seconds + 1.0;
        self.trip.events.push(Event { seconds, place, what });
    }
}

fn start_along() -> f32 {
    6.0
}

/// How far to the right of the middle of a road one drives: on the left lane,
/// since traffic keeps left, or in the middle of a narrow road or a ramp.
fn lane(roads: &Network, way: usize) -> f32 {
    let road = &roads.ways[way];
    if road.one_way || road.half < 2.4 {
        return 0.0;
    }
    let lanes = if road.kind == RoadKind::Highway && road.half > 5.0 { 2.0 } else { 1.0 };
    let median = road.median;
    // The middle of the outer lane on the left side.
    let width = (road.half - median) / lanes;
    -(median + width * (lanes - 0.5))
}

impl Trip {
    /// A few lines for whoever runs the drive.
    pub fn report(&self) -> String {
        let mut lines = Vec::new();
        let whole = self.seconds.round();
        let minutes = (whole / 60.0).floor();
        let average = self.metres / self.seconds.max(1e-3) * 3.6;
        lines.push(format!(
            "{}: {:.2} of {:.2} km in {minutes:.0} min {:.0} s, {average:.0} km/h on average, {:.0} km/h at most{}",
            self.road,
            self.metres / 1000.0,
            self.length / 1000.0,
            whole - minutes * 60.0,
            self.fastest * 3.6,
            if self.failed { ", and gave up" } else if self.finished { "" } else { ", not finished" },
        ));
        let count = |kind: fn(&Happening) -> bool| self.events.iter().filter(|it| kind(&it.what)).count();
        lines.push(format!(
            "{} jolts, {} wheels in the air, {} times off the road, {} times stuck",
            count(|it| matches!(it, Happening::Jolt(_))),
            count(|it| matches!(it, Happening::Airborne)),
            count(|it| matches!(it, Happening::OffRoad(_))),
            count(|it| matches!(it, Happening::Stuck)),
        ));
        if self.lights > 0 {
            let lights = if self.lights == 1 { "light" } else { "lights" };
            lines.push(format!("{:.0} s of it at {} red {lights}", self.waited, self.lights));
        }
        for event in &self.events {
            let what = match event.what {
                Happening::Jolt(metres) => format!("jolt of {:.0} cm", metres * 100.0),
                Happening::Airborne => "a wheel left the ground".into(),
                Happening::OffRoad(metres) => format!("off the road by {metres:.1} m"),
                Happening::Stuck => "stuck".into(),
            };
            let at = event.place;
            lines.push(format!(
                "  {:6.1} s  {what:28} at --eye {:.0},{:.0},{:.0}",
                event.seconds,
                at.x,
                at.y + 3.0,
                at.z
            ));
        }
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use studio_core::{HeightField, Id, Road, RoadPoint, Swell};
    use studio_town::Settled;

    use super::*;
    use crate::{Controls, Land, Play, STEP, Start};

    #[test]
    fn it_waits_at_red_and_drives_on_at_green() {
        let road = |id: u32, places: [(f32, f32); 2]| {
            let points = places.map(|place| RoadPoint { place: place.into(), height: 0.0, bridge: false, tunnel: false });
            Road { id: Id(id), width: 14.0, ..Road::new(RoadKind::Street, points.to_vec()) }
        };
        let roads = [road(1, [(-90.0, 0.0), (60.0, 0.0)]), road(2, [(0.0, -80.0), (0.0, 80.0)])];
        let roads = Arc::new(Network::new(&roads, 1024.0));
        let lights = *roads.approaches(0).find(|it| it.forward).expect("two wide streets have lights");
        let heights = Arc::new(HeightField::level(1024.0, 513));
        // It arrives in different parts of a round.
        let round = f32::from(lights.timing.cycle);
        let waits = [0.0, 0.35, 0.7].map(|part| {
            let land = Land {
                heights: heights.clone(),
                roads: roads.clone(),
                settled: Arc::new(Settled::default()),
                sea: None,
                pools: Vec::new(),
                swell: Swell::default(),
            };
            let route = Route::through(&roads, &[0]);
            let mut play = Play::new(land, Start::Drive { route, name: "Test".into() });
            let mut before = 0.0;
            while !play.arrived() {
                if play.status().loading {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                } else {
                    play.time += STEP;
                }
                play.time = play.time.max(part * round);
                play.update(STEP, &Controls::default());
                let Some(car) = play.cars.first() else { continue };
                // Nobody passes the line at red.
                let nose = car.now.0.x + 90.0 + car.kind.body.z;
                let line = lights.stop() + 0.3;
                if before < line && nose >= line {
                    assert_ne!(lights.timing.at(play.time).0, Light::Red, "{part}: at {} s", play.time);
                }
                before = nose;
                let trip = &play.autopilot.as_ref().expect("it drives").trip;
                assert!(trip.seconds < 40.0 + round, "{}", trip.report());
            }
            let trip = &play.autopilot.as_ref().expect("it drives").trip;
            assert!(trip.finished && !trip.failed && trip.lights < 2, "{}", trip.report());
            trip.waited
        });
        assert!(waits.iter().any(|it| *it > 3.0), "{waits:?}");
        assert!(waits.iter().all(|it| *it < round), "{waits:?}");
    }
}
