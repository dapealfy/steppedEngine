//! Somebody else sits at the wheel. The player opens their door, takes them by the shoulder and
//! the arm, drags them out onto the road, and only then gets in. Whoever rides a scooter he pushes
//! off it to the other side. And whoever gives up on their car opens the door themselves and gets
//! out of it.

use glam::{Mat4, Vec3, vec3};
use studio_assets::cars::{Class, PartPose};

use super::{Boarding, Pause, ease};
use crate::car::Car;
use crate::crowd::{Exit, Leaving, Streets, Way};
use crate::land::Surroundings;
use crate::math::from_physics;
use crate::traffic::Sits;
use crate::{Play, STEP};

/// Once so much of the way in is done, the door is open, and he drags them out for so many
/// seconds. He lets go of them after some of those.
const OPENED: f32 = 0.36;
const LASTS: f32 = 1.42;
const LETS_GO: f32 = 1.0;
/// So fast they fly then: away from the car, up and ahead, in metres a second, and so fast they
/// tip over, in radians a second.
const THROWS: Vec3 = vec3(2.5, 0.35, -0.7);
const TIPS: f32 = 1.5;
/// The same for whoever is pushed off a scooter, away from him.
const FLIES: Vec3 = vec3(-2.1, 0.45, 0.15);
const ROLLS_OVER: f32 = 1.9;
/// Nobody gets out of a car that rolls faster than this, in metres a second.
const ROLLS: f32 = 1.2;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Theft {
    class: Class,
    /// He has let go of them.
    threw: bool,
    /// What he holds on to: their shoulder and their arm, in the car's frame.
    grips: Option<[Vec3; 2]>,
}

/// How far he has got with dragging somebody out.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Haul {
    pub grips: Option<[Vec3; 2]>,
    /// From 0 to 1: how firmly he holds them, how far he leans in to them, how far he has gone
    /// back with them, and how far he has turned to throw them past him.
    pub holds: f32,
    pub dives: f32,
    pub drags: f32,
    pub throws: f32,
    /// How far each foot has stepped back with that, the one next to the car first.
    pub back: [f32; 2],
    /// The handle of the door that he has let go of for that.
    pub lets_go: f32,
}

impl Haul {
    fn at(time: f32, grips: Option<[Vec3; 2]>) -> Self {
        let there_and_back = |[a, b]: [f32; 2], [c, d]: [f32; 2]| ease(a, b, time) * (1.0 - ease(c, d, time));
        Self {
            grips,
            holds: there_and_back([0.0, 0.32], [LETS_GO, LETS_GO + 0.18]),
            dives: there_and_back([0.0, 0.32], [0.38, 0.70]),
            drags: there_and_back([0.40, 0.88], [1.08, LASTS]),
            throws: there_and_back([0.70, 0.98], [1.06, LASTS]),
            back: [there_and_back([0.40, 0.60], [1.18, 1.34]), there_and_back([0.58, 0.80], [1.05, 1.21])],
            lets_go: ease(0.0, 0.16, time),
        }
    }
}

/// How far he has got with pushing somebody off a scooter.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shove {
    /// Seconds since he has begun.
    pub time: f32,
    pub grips: Option<[Vec3; 2]>,
    /// Where he stands, on which side of it: 1 for its left one.
    pub outside: Vec3,
    pub side: f32,
}

impl Shove {
    /// It takes so many seconds, and he lets go of them after so many.
    pub const LASTS: f32 = 1.30;
    pub const LETS_GO: f32 = 0.80;
}

impl Theft {
    pub fn of(class: Class) -> Self {
        Self { class, threw: false, grips: None }
    }

    /// Whether what he takes is a scooter.
    pub fn rides(&self) -> bool {
        self.class == Class::Scooter
    }

    /// After how many seconds of the way in it begins, which takes `seconds` without it, and how
    /// many more it takes.
    pub fn waits(&self, seconds: f32) -> [f32; 2] {
        if self.rides() { [0.0, Shove::LASTS] } else { [OPENED * seconds, LASTS] }
    }
}

impl Boarding {
    /// How far he has got with dragging out whoever sits there, if anybody does.
    pub fn haul(&self, share: f32) -> Option<Haul> {
        let Some(Pause::Robs(theft)) = self.pause.as_ref().filter(|_| self.part.is_some()) else { return None };
        Some(Haul::at(self.paused(share)?, theft.grips))
    }

    /// How far he has got with pushing somebody off a scooter, if he does that right now.
    pub fn shoves(&self, share: f32) -> Option<Shove> {
        let Some(Pause::Robs(theft)) = &self.pause else { return None };
        let time = self.paused(share).filter(|it| theft.rides() && *it < Shove::LASTS)?;
        Some(Shove { time: time.max(0.0), grips: theft.grips, outside: self.outside, side: self.side })
    }
}

impl Play {
    /// Whoever sits in the car that the player gets into is thrown out of it once he has dragged
    /// them so far.
    pub(super) fn rob(&mut self, door: &mut Boarding, index: usize) {
        let time = door.paused(1.0).unwrap_or(0.0);
        let Some(Pause::Robs(theft)) = &mut door.pause else { return };
        if theft.threw || time < if theft.rides() { Shove::LETS_GO } else { LETS_GO } {
            return;
        }
        theft.threw = true;
        let car = &self.cars[index];
        let (Some(traffic), Some(streets)) = (&mut self.traffic, &mut self.streets) else { return };
        if !traffic.has_driver(car) {
            // Something else has thrown them off meanwhile.
            return;
        }
        traffic.take_over(car.key);
        let (throws, tips) = if theft.rides() { (FLIES, ROLLS_OVER) } else { (THROWS, TIPS) };
        let (out, velocity) = (car.now.1 * vec3(door.side * throws.x.signum(), 0.0, 0.0), velocity(&self.around, car));
        let flies = car.now.1 * (throws * vec3(door.side, 1.0, 1.0));
        let spin = Vec3::Y.cross(out.with_y(0.0).normalize_or(Vec3::X)) * tips;
        if !streets.throw_out(&mut self.around, car.key, (car.body, car.kind.body), (velocity + flies, spin), 0.0) {
            // Nobody was drawn there.
            streets.get_out(&mut self.around, (car.key, car.body), car.door() + out * 0.25, out, true);
        }
        streets.is_taken();
    }

    /// He holds on to whoever he drags out, wherever they are drawn now.
    pub(crate) fn take_hold(&mut self, streets: &Streets) {
        let share = self.behind / STEP;
        let Some(door) = &mut self.boarding else { return };
        let (key, side) = (door.key, door.side);
        let Some(Pause::Robs(theft)) = &mut door.pause else { return };
        let Some(car) = self.cars.iter().find(|it| it.key == key) else { return };
        if let Some(grips) = streets.grips(key, side) {
            let (place, turn) = car.shown(share);
            theft.grips = Some(grips.map(|it| turn.inverse() * (it - place)));
        }
    }

    /// Everybody who is on their way out of a car in this frame, or whose door is being opened.
    pub(crate) fn leaving(&self, share: f32) -> Vec<Leaving> {
        let robbed = self.boarding.iter().filter(|it| matches!(it.pause, Some(Pause::Robs(_))));
        let leaving = |door: &Boarding| {
            let car = self.cars.iter().find(|it| it.key == door.key)?;
            let phase = door.phase(share);
            let panel = door.part.map(|it| &car.damage.parts[it]);
            let moved = door.part.map_or(Mat4::IDENTITY, |it| door.panel(car, it, phase));
            let way = if matches!(door.pause, Some(Pause::Robs(_))) { Way::Dragged(door.paused(share)?) } else { Way::Out(phase, moved) };
            let [low, high] = panel.map_or([Vec3::ZERO; 2], |it| [it.low, it.high]);
            Some(Leaving { key: door.key, exit: Exit { side: door.side, outside: door.outside, low, high }, way })
        };
        self.exits.iter().filter(|it| !it.leaps).chain(robbed).filter_map(leaving).collect()
    }

    /// The way by which whoever sits at the wheel of a car or on a scooter can get out of it or
    /// off it by themselves.
    pub(crate) fn way_out(&self, car: &Car) -> Option<Boarding> {
        let mut door = self.doorway(car, false)?;
        door.elapsed = Some(0.0);
        Some(door)
    }

    /// Where somebody else stands who gets into the car with that number, if there is room.
    pub(crate) fn way_into(&self, key: u32) -> Option<Vec3> {
        let index = self.cars.iter().position(|it| it.key == key).filter(|it| Some(*it) != self.driving)?;
        let car = &self.cars[index];
        self.doorway(car, false).map(|it| it.world(car))
    }

    /// Whoever drives the car with that number begins to get out of it, or is out of it at once if there
    /// is no other way and it has to be. Returns whether they do.
    pub(crate) fn gets_somebody_out(&mut self, key: u32, anyway: bool) -> bool {
        if self.is_at_door(key) {
            return false;
        }
        let Some(car) = self.cars.iter().find(|it| it.key == key) else { return false };
        let seated = self.streets.as_ref().is_some_and(|it| it.is_seated(key));
        if let Some(door) = self.way_out(car).filter(|_| seated) {
            self.exits.push(door);
            if let Some(traffic) = &mut self.traffic {
                traffic.drivers.sits(key, Sits::Boards);
            }
            return true;
        }
        let (Some(streets), Some(traffic)) = (self.streets.as_mut().filter(|_| anyway), &mut self.traffic) else { return false };
        let (place, turn) = car.now;
        let door = car.door() - place;
        let other = turn * (turn.inverse() * door * vec3(-1.0, 1.0, 1.0));
        let out = [door, other].into_iter().any(|door| streets.get_out(&mut self.around, (key, car.body), place + door, door, false));
        if out {
            traffic.leave(key);
        }
        out
    }

    /// Somebody in the street who stands at its door begins to get into the car with that number, and
    /// drives it from then on. `open` is a door that they hold open already. Returns whether they do.
    pub(crate) fn gets_somebody_in(&mut self, key: u32, number: u32, open: Option<&Boarding>) -> bool {
        if self.is_at_door(key) {
            return false;
        }
        let door = open.cloned().map(|mut it| {
            it.elapsed = Some(0.30 * it.seconds);
            it
        });
        let Some(mut door) = door.or_else(|| self.way_out(self.cars.iter().find(|it| it.key == key)?)) else { return false };
        let (Some(streets), Some(traffic)) = (&mut self.streets, &mut self.traffic) else { return false };
        if !streets.gets_in(number, key) {
            return false;
        }
        door.entering = true;
        self.exits.push(door);
        traffic.drivers.add(key).sits = Sits::Boards;
        true
    }

    /// Whoever has that number in the streets sits at the wheel of that car at once: something is in front of its doors.
    pub(crate) fn slips_in(&mut self, key: u32, number: u32) -> bool {
        let (Some(streets), Some(traffic)) = (&mut self.streets, &mut self.traffic) else { return false };
        if !streets.gets_in(number, key) {
            return false;
        }
        traffic.drivers.add(key).sits = Sits::AtTheWheel;
        true
    }

    /// Whether anybody is on their way into the car with that number or out of it.
    fn is_at_door(&self, key: u32) -> bool {
        self.boarding.iter().chain(self.exits.iter().filter(|it| !it.is_empty())).any(|it| it.key == key)
    }

    /// Others get on with getting out of their cars or into them, and stand in the street or drive on
    /// at the end.
    pub(crate) fn let_out(&mut self) {
        for mut door in std::mem::take(&mut self.exits) {
            let Some(car) = self.cars.iter().find(|it| it.key == door.key) else { continue };
            if door.is_empty() {
                // The player has jumped out of it, and it falls shut behind him.
                door.elapsed = door.elapsed.map(|it| it + STEP);
                if !door.is_shut() {
                    self.exits.push(door);
                }
                continue;
            }
            if !self.traffic.as_ref().is_some_and(|it| it.has_driver(car)) {
                continue;
            }
            let elapsed = door.elapsed.unwrap_or(0.0) + STEP;
            door.elapsed = Some(elapsed);
            let rolls = velocity(&self.around, car).length() > ROLLS;
            if elapsed < door.seconds && !rolls {
                self.exits.push(door);
                continue;
            }
            if door.entering {
                if let Some(traffic) = &mut self.traffic {
                    traffic.stays(door.key);
                }
                continue;
            }
            let (at, out) = (door.world(car), car.now.1 * vec3(door.side, 0.0, 0.0));
            let (Some(traffic), Some(streets)) = (&mut self.traffic, &mut self.streets) else { continue };
            // Whoever has not got far sits down again if something pushes the car.
            if door.phase(1.0) < 0.5 && streets.get_out(&mut self.around, (door.key, car.body), at, out, false) {
                traffic.leave(door.key);
                streets.runs_off(&self.around, door.key, traffic.afraid_of(door.key));
            } else {
                traffic.stays(door.key);
            }
        }
    }

    /// How the door of a car has moved by which somebody gets into it or out of it.
    pub(crate) fn open_doors(&self, car: &Car, parts: &mut [Option<PartPose>], share: f32) {
        for door in self.boarding.iter().chain(&self.exits).chain(self.pulled_door()).filter(|it| it.key == car.key && it.active()) {
            door.swing(car, parts, share);
        }
    }
}

fn velocity(around: &Surroundings, car: &Car) -> Vec3 {
    around.world.bodies.get(car.body).map_or(Vec3::ZERO, |it| from_physics(it.linvel()))
}
