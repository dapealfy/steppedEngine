//! What drivers do when somebody shoots close by, or something blows up: they want to get away from there, as fast as they
//! can, and red lights and who goes first no longer matter to them. Those whose way leads away from it race off along it.
//! Whoever would drive towards it turns round in the middle of the road. Whoever cannot, or is stuck, leaves everything
//! there and runs.

use glam::Vec2;

use super::path::Map;
use super::vehicle::Vehicle;
use super::{AHEAD, Traffic};

/// From how far away drivers hear a shot, in metres.
pub(crate) const SHOTS: f32 = 60.0;
/// Seconds until it sinks in, and for which it lasts after the last shot.
const NOTICES: [f32; 2] = [0.10, 0.65];
const LASTS: [f32; 2] = [12.0, 20.0];
/// Once it happens so many metres from where it did before, they think again about where to go.
const MOVES: f32 = 25.0;
/// Nobody drives along a way that comes closer to it than this, in metres, unless it is behind them. Whoever is closer than
/// the second distance already races past it all the same.
const SAFE: f32 = 26.0;
const PAST: f32 = 9.0;
/// Whoever does not get on for so many seconds, or cannot turn round for so many, leaves what they drive, as long as they are
/// no further away from it than so many metres.
const STUCK: [f32; 2] = [1.6, 3.4];
const TURNS: f32 = 3.5;
const NEAR: f32 = 45.0;
/// So many are left like that at the same time at most, or nobody would get through any more.
pub(super) const LEFT_BEHIND: usize = 6;
/// How far front wheels turn at most when somebody turns round in the road, in radians.
const LOCK: f32 = 0.80;
/// Seconds from one swerve to the next of somebody who drives for their life, how far to a side it goes at most, in metres,
/// and how much room is left to the edge of their half of the road.
const SWERVES: [f32; 2] = [0.7, 2.4];
const REELS: f32 = 0.95;
const EDGE: f32 = 0.22;

/// What has frightened somebody who drives, and what they do about it.
#[derive(Clone, Copy, Debug)]
pub struct Fright {
    /// Where that is.
    pub at: Vec2,
    /// Seconds until it sinks in, and until it is over.
    notices: f32,
    left: f32,
    /// What they do about it, once it has sunk in, and for how many seconds they have.
    flight: Option<Flight>,
    pub(super) since: f32,
    /// For how many seconds they have not got on, and how many they put up with.
    stuck: f32,
    patience: f32,
    /// Seconds until they swerve again.
    swerves: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flight {
    /// On along their way, as fast as it goes.
    Races,
    /// They brake, to turn round in the road.
    Turns,
    /// They stop, get out and run.
    Leaves,
}

impl Fright {
    fn does(&mut self, flight: Flight) {
        if self.flight != Some(flight) {
            (self.flight, self.since, self.stuck) = (Some(flight), 0.0, 0.0);
        }
    }
}

impl Vehicle {
    /// Its driver hears shots or an explosion from there, and is afraid for so many seconds.
    pub fn takes_fright(&mut self, at: Vec2, lasts: f32) {
        if let Some(it) = &mut self.fright {
            (it.at, it.left) = (at, it.left.max(lasts));
            return;
        }
        let luck = &mut self.luck;
        let (notices, patience) = (luck.between(NOTICES[0], NOTICES[1]), luck.between(STUCK[0], STUCK[1]));
        self.fright = Some(Fright { at, notices, left: lasts, flight: None, since: 0.0, stuck: 0.0, patience, swerves: 0.0 });
    }

    /// What its driver does because they are afraid, if they are.
    pub fn flight(&self) -> Option<Flight> {
        self.fright.and_then(|it| it.flight)
    }

    /// Its driver has stopped, to leave it there.
    pub(super) fn is_left(&self) -> bool {
        self.flight() == Some(Flight::Leaves) && self.speed < 0.2
    }

    /// The tightest bend for its front wheels, and how far it is from its middle to its sides, in metres.
    pub(super) fn needs(&self) -> (f32, f32) {
        (self.kind.wheelbase() / LOCK.sin(), self.kind.body.x)
    }

    /// Its driver goes on being afraid for one step. Whether one that the physics moves gets on is minded in `settle`.
    pub fn fears(&mut self, map: &Map<'_>, shaken: bool, dt: f32) {
        let Some(mut it) = self.fright else { return };
        (it.left, it.notices, it.since) = (it.left - dt, it.notices - dt, it.since + dt);
        if it.left < 0.0 {
            (self.fright, self.path.shuns) = (None, None);
            return;
        }
        if it.notices > 0.0 {
            self.fright = Some(it);
            return;
        }
        if self.path.shuns.is_none_or(|known| known.distance(it.at) > MOVES) {
            self.path.shuns = Some(it.at);
            let Self { path, luck, at, speed, .. } = self;
            if path.think_again(map, *at + 3.0 + 0.6 * *speed) {
                path.extend(map, luck, *at, *at + AHEAD);
            }
            it.does(self.flees(map, it.at));
        }
        it.stuck = if self.speed < 0.5 && !shaken { it.stuck + dt } else { 0.0 };
        let near = self.path.at(self.at).place.distance(it.at) < NEAR;
        match it.flight {
            Some(Flight::Races) if it.stuck > it.patience && near => it.does(Flight::Leaves),
            Some(Flight::Turns) if it.since > TURNS => it.does(if near { Flight::Leaves } else { Flight::Races }),
            _ => {}
        }
        it.swerves -= dt;
        if it.flight == Some(Flight::Races) && it.swerves < 0.0 && !shaken {
            it.swerves = self.luck.between(SWERVES[0], SWERVES[1]);
            self.swerves(map);
        }
        self.fright = Some(it);
    }

    /// How its driver gets away from a place.
    fn flees(&self, map: &Map<'_>, danger: Vec2) -> Flight {
        let away = self.path.at(self.at).place.distance(danger);
        let least = self.path.between(self.at, self.at + AHEAD).map(|it| it.place.distance(danger)).fold(away, f32::min);
        if away < PAST || least > SAFE.min(away - 4.0) {
            Flight::Races
        } else if self.path.can_turn_back(map, self.at + 0.5 * self.speed, self.needs()) {
            Flight::Turns
        } else {
            Flight::Leaves
        }
    }

    /// It turns round in the road, if there is still room for that.
    pub(super) fn turns_round(&mut self, map: &Map<'_>) {
        let needs = self.needs();
        let Self { path, luck, at, .. } = self;
        if path.turn_back(map, *at, needs) {
            path.extend(map, luck, *at, *at + AHEAD);
            self.fright.iter_mut().for_each(|it| it.does(Flight::Races));
        }
    }

    /// It is in the middle of that right now.
    pub(crate) fn turns_round_now(&self) -> bool {
        self.flight().is_some() && self.path.at(self.at).way.is_none()
    }

    /// It swings over to one side of its half of the road and back, as with somebody who has it only just in their hands.
    fn swerves(&mut self, map: &Map<'_>) {
        let long = (1.4 * self.speed).max(8.0);
        let middle = self.at + 2.0 + long;
        let spot = self.path.at(middle);
        let Some(road) = spot.way.map(|it| &map.roads.ways[it]) else { return };
        // Not in a bend, and not where somebody else is in the way.
        if self.speed < 5.0 || self.whom.is_some() || self.path.between(self.at, middle + long).any(|it| it.way != spot.way) {
            return;
        }
        let room = self.kind.body.x + EDGE;
        let (low, high) = (room - road.half, if road.one_way { road.half - room } else { -road.median - room });
        if low < high && !map.junctions.is_at_toll(map.roads, spot.way.unwrap_or(0), spot.place) {
            let by = (spot.aside + self.luck.between(-REELS, REELS)).clamp(low, high) - spot.aside;
            if by.abs() > 0.2 && by.abs() < 2.0 * REELS {
                self.path.swerve(by, (middle, middle), (long, long));
            }
        }
    }
}

impl Traffic {
    /// Somebody shoots there, or something explodes: whoever drives within so many metres of it wants to get away. Returns the
    /// numbers of those who did not before. Whoever drives for others stays calm.
    pub fn frighten(&mut self, at: Vec2, reach: f32) -> Vec<u32> {
        let mut scared = Vec::new();
        let shaken = self.shaken.iter_mut().filter(|it| !it.is_over()).map(|it| &mut it.vehicle);
        for it in self.vehicles.iter_mut().chain(shaken) {
            if it.hired.is_some() || it.path.at(it.at).place.distance(at) > reach {
                continue;
            }
            if it.fright.is_none() {
                scared.push(it.key);
            }
            let lasts = it.luck.between(LASTS[0], LASTS[1]);
            it.takes_fright(at, lasts);
        }
        scared
    }

    /// Whoever keeps somebody from getting away is afraid as well, for as long as they are, and makes room.
    pub(super) fn spread_fright(&mut self) {
        let pushes = |it: &Vehicle| {
            let fright = it.fright.filter(|_| it.flight() == Some(Flight::Races) && it.speed < 2.0)?;
            Some((it.whom?, fright.at, fright.left))
        };
        let pushed: Vec<(u32, Vec2, f32)> = self.vehicles.iter().filter_map(pushes).collect();
        for (key, at, lasts) in pushed {
            if let Some(it) = self.vehicles.iter_mut().find(|it| it.key == key && it.fright.is_none() && it.hired.is_none()) {
                it.takes_fright(at, lasts);
            }
        }
    }

    /// Where whoever drives the car with this number is afraid of something, or was as they left it there.
    pub fn afraid_of(&self, key: u32) -> Option<Vec2> {
        let all = self.vehicles.iter().chain(self.shaken.iter().map(|it| &it.vehicle));
        all.filter(|it| it.key == key).find_map(|it| it.fright).map(|it| it.at)
    }

    /// The closest one to a place that somebody drives for their life.
    pub(crate) fn races_by(&self, place: Vec2) -> Option<&Vehicle> {
        let away = |it: &&Vehicle| it.flat().distance(place);
        self.vehicles.iter().filter(|it| it.flight().is_some()).min_by(|a, b| away(a).total_cmp(&away(b)))
    }
}
