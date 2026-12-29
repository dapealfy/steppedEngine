//! Cars of the traffic that something has hit, or is just about to. For that long each
//! of them is a car like the player's own, with its weight, its springs and its dents.
//! Its driver brakes, gets over the fright, and drives on if the car still can. If not,
//! it stays where it is, with its warning lights on.

use glam::{Vec2, Vec3, vec2};
use rapier3d::prelude::RigidBodyHandle;

use super::fright::{Flight, LEFT_BEHIND};
use super::vehicle::Vehicle;
use super::{GONE, NEAR, Roadbed, Sits, Traffic, UNSEEN};
use crate::car::{Car, Pedals};
use crate::crowd::visible;
use crate::follow::View;
use crate::land::{Surroundings, kind};
use crate::math::from_physics;
use crate::parked::KEPT;
use crate::rolling::Rolling;
use crate::STEP;

/// So many steps of the physics before a crash a car is made ready for it, and that
/// close to each other cars count as touching, in metres.
const BEFORE: usize = 3;
const TOUCH: f32 = 0.10;
/// Whatever has changed the way of a car by so many metres a second is a hit.
const JOLT: f32 = 0.35;
/// Metres a second at which somebody picks their way out after a crash, and backwards.
const CAREFUL: f32 = 3.0;
const BACKWARDS: f32 = 1.1;
/// How long a driver waits for whatever stands in front of them to move away before they back
/// off, and for how long they do, in seconds: far enough to get around it.
const WAITS: f32 = 5.5;
const BACKS: f32 = 2.6;
/// After so many seconds a driver gives up on getting out.
const PATIENCE: f32 = 25.0;
/// Whoever is afraid of something: how fast they go then at most, in metres a second, and how many times as fast as
/// others, after how many seconds they back off, and after how many they leave the car there if it does not get on. For so
/// many seconds an explosion makes them brake.
const FLEES: (f32, f32) = (13.0, 1.4);
const BACKS_SOON: f32 = 1.4;
const HURRIES: f32 = 2.6;
const FREEZES: [f32; 2] = [0.2, 1.0];

pub struct Shaken {
    pub vehicle: Vehicle,
    pub(super) mind: Mind,
    /// Seconds since it was made ready or hit, and since when it has stood still.
    since: f32,
    pub(super) still: f32,
    /// How hard it was hit at worst, and how hard something pushes it right now, both in
    /// metres a second.
    pub(super) hard: f32,
    pushed: f32,
    /// Its driver still sits in it.
    inside: bool,
    /// The player has driven it.
    taken: bool,
}

/// What the driver of such a car is about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Mind {
    /// On along the path as if nothing had happened, or carefully after a crash.
    Goes,
    /// Brakes, and needs so many seconds at a standstill to get over it.
    Shocked(f32),
    /// Backs off from what the car has run into, for so many seconds at most.
    Backs(f32),
    /// Nobody drives it any more.
    Gone,
    /// Whoever drives it is dead, and the car rolls on by itself, with the wheel turned so far to the left.
    Slain(f32),
}

/// What the wheel and the pedals of a car do whose driver has died at the wheel so many seconds ago: a foot still
/// lies on the gas for a moment, the wheel turns a little, and then it rolls until it stops.
pub(super) fn rolls_on(car: &Car, since: f32, turns: f32) -> Pedals {
    /// Seconds for which the foot stays there, and until the engine has slowed it down.
    const GOES: f32 = 1.1;
    const SLOWS: f32 = 2.2;
    if car.speed.abs() < 0.6 && since > 0.3 {
        return Pedals::held();
    }
    let steer = turns * ((since - 0.2) / 0.8).clamp(0.0, 1.0);
    let (throttle, brake) = (if since < GOES && car.speed > 3.0 { 0.22 } else { 0.0 }, if since > SLOWS { 0.10 } else { 0.0 });
    Pedals { throttle, brake, steer, smooth_steering: true, ..Pedals::default() }
}

impl Shaken {
    /// What its driver does.
    fn pedals(&self, car: &Car) -> Pedals {
        match self.mind {
            Mind::Gone | Mind::Shocked(_) => return Pedals::held(),
            Mind::Slain(turns) => return rolls_on(car, self.since, turns),
            // The brake held down at a standstill finds the reverse gear.
            Mind::Backs(_) if car.speed > -BACKWARDS => return Pedals { brake: 0.6, ..Pedals::default() },
            Mind::Backs(_) => return Pedals::default(),
            Mind::Goes => {}
        }
        // To turn round in the road they wait until they have it back in their hands.
        let flight = self.vehicle.flight();
        if car.speed < -0.6 || flight == Some(Flight::Turns) {
            return Pedals::held();
        }
        let (place, turn) = car.now;
        let (ahead, rear) = (turn * Vec3::Z, place + turn * car.kind.wheels[2].with_x(0.0));
        let ahead = vec2(ahead.x, ahead.z).normalize_or(Vec2::Y);
        let aim = self.vehicle.path.at(self.vehicle.at + 3.0 + 0.4 * car.speed.max(0.0)).place;
        let to = aim - vec2(rear.x, rear.z);
        let angle = ahead.perp_dot(to).atan2(ahead.dot(to));
        let steers = (2.0 * car.kind.wheelbase() * angle.sin() / to.length().max(1.0)).atan();
        let wants = if flight.is_some() {
            let soon = self.vehicle.path.between(self.vehicle.at, self.vehicle.at + 4.0 + 1.2 * car.speed.max(0.0));
            soon.map(|it| FLEES.1 * it.most).fold(FLEES.0, f32::min)
        } else if self.hard > 0.0 {
            CAREFUL
        } else {
            self.vehicle.speed
        };
        let lacks = wants - car.speed;
        Pedals {
            throttle: (0.5 * lacks).clamp(0.0, 1.0),
            brake: (-0.35 * lacks).clamp(0.0, 1.0),
            steer: (steers / car.kind.lock(car.speed)).clamp(-1.0, 1.0),
            smooth_steering: true,
            ..Pedals::default()
        }
    }

    /// Feels what the car has run into in the last step of the physics.
    fn feel(&mut self, around: &Surroundings, car: &Car) {
        let world = &around.world;
        let mut push = 0.0;
        for pair in world.contact_pairs_with(car.collider) {
            let other = if pair.collider1 == car.collider { pair.collider2 } else { pair.collider1 };
            let what = world.colliders.get(other).map_or(kind::GROUND, |it| it.user_data);
            if ![kind::GROUND, kind::KERBS, kind::LOOSE].contains(&what) {
                push += pair.total_impulse_magnitude();
            }
        }
        // Small pushes add up, and are forgotten after a while.
        let push = push / car.kind.mass;
        self.pushed = self.pushed * (1.0 - 2.0 * STEP) + push;
        if self.pushed > JOLT && push > 0.02 && !self.is_over() {
            if !matches!(self.mind, Mind::Shocked(_)) {
                self.mind = Mind::Shocked(self.vehicle.luck.between(1.2, 2.6));
                self.since = 0.0;
            }
            self.hard = self.hard.max(self.pushed);
            self.still = 0.0;
        }
    }

    /// Whether nobody drives it any more.
    pub(super) fn is_over(&self) -> bool {
        matches!(self.mind, Mind::Gone | Mind::Slain(_))
    }

    fn is_slain(&self) -> bool {
        matches!(self.mind, Mind::Slain(_))
    }

    /// Whether it can still drive, and gets back into its lane without turning around.
    pub(super) fn is_fit(&self, car: &Car) -> bool {
        let (place, turn) = car.now;
        let damage = &car.damage;
        let runs = damage.engine > 0.3 && !car.fire.is_lost() && damage.bent.iter().all(|it| it.steers.abs() < 0.12 && it.drags < 0.4);
        let stands = (turn * Vec3::Y).y > 0.95 && car.contact().iter().filter(|it| it.0).count() >= 3;
        let front = place + turn * car.kind.wheels[0].with_x(0.0);
        let at = self.vehicle.path.at(self.vehicle.at);
        let ahead = turn * Vec3::Z;
        let along = vec2(ahead.x, ahead.z).normalize_or(Vec2::Y).dot(at.ahead);
        runs && stands && along > 0.8 && at.place.distance(vec2(front.x, front.z)) < 3.2 && (at.height - place.y).abs() < 1.5
    }
}

impl Traffic {
    /// Hands those over to the physics who are about to be hit by one of these cars, or
    /// by one of each other, and those that somebody leaves behind who runs from something. Returns the new cars.
    pub fn wake(&mut self, around: &mut Surroundings, cars: &[Rolling]) -> Vec<Car> {
        let mut solid = cars.to_vec();
        let mut woken = Vec::new();
        while self.shaken.iter().filter(|it| it.mind == Mind::Gone && !it.taken).count() < LEFT_BEHIND
            && let Some(index) = self.vehicles.iter().position(Vehicle::is_left)
        {
            solid.push(self.vehicles[index].rolling());
            woken.push(self.hand_over(around, index));
            if let Some(it) = self.shaken.last_mut() {
                // They do not lose any time.
                (it.mind, it.still) = (Mind::Gone, 0.7);
            }
        }
        let mut next = 0;
        while next < solid.len() {
            let car = solid[next];
            next += 1;
            let close = |it: &Vehicle| {
                let own = it.rolling();
                it.hired.is_none()
                    && own.place.distance(car.place) < 14.0
                    && (0..=BEFORE).any(|step| {
                        let time = step as f32 * STEP;
                        own.after(time).meets(&car.after(time), TOUCH)
                    })
            };
            while let Some(index) = self.vehicles.iter().position(close) {
                let own = self.vehicles[index].rolling();
                woken.push(self.hand_over(around, index));
                solid.push(own);
            }
        }
        woken
    }

    /// Hands those over to the physics that an explosion at a place reaches, so many metres away. Their
    /// drivers brake for a moment. Returns the new cars.
    pub fn startle(&mut self, around: &mut Surroundings, at: Vec2, reach: f32) -> Vec<Car> {
        let mut woken = Vec::new();
        while let Some(index) = self.vehicles.iter().position(|it| it.hired.is_none() && it.flat().distance(at) < reach + it.kind.body.z) {
            woken.push(self.hand_over(around, index));
            if let Some(it) = self.shaken.last_mut() {
                it.mind = Mind::Shocked(it.vehicle.luck.between(FREEZES[0], FREEZES[1]));
            }
        }
        woken
    }

    /// A bullet has hit the one with that body: it is a car like all others from now on, whose driver wants to get away
    /// with it, or gives it up and gets out.
    pub fn is_shot(&mut self, around: &mut Surroundings, body: RigidBodyHandle, gives_up: bool) -> Option<Car> {
        let index = self.vehicles.iter().position(|it| it.body == Some(body))?;
        let car = self.hand_over(around, index);
        let it = self.shaken.last_mut()?;
        if gives_up {
            (it.mind, it.hard) = (Mind::Gone, 3.0);
        }
        Some(car)
    }

    /// The car with this number burns or is about to: its driver stops, and gets out as soon as it stands.
    pub fn gives_up(&mut self, key: u32) {
        self.shaken.iter_mut().filter(|it| it.vehicle.key == key && !it.is_slain()).for_each(|it| it.mind = Mind::Gone);
    }

    /// Whoever drives the car with this number has died at its wheel.
    pub fn dies_at_the_wheel(&mut self, key: u32) {
        if let Some(it) = self.shaken.iter_mut().find(|it| it.vehicle.key == key && it.inside && !it.is_slain()) {
            let turns = it.vehicle.luck.between(0.06, 0.32) * if it.vehicle.luck.chance(0.5) { 1.0 } else { -1.0 };
            (it.mind, it.since) = (Mind::Slain(turns), 0.0);
        }
        self.drivers.dies(key);
    }

    /// Whether whoever sits at the wheel of the car with this number is dead.
    pub fn is_slain(&self, key: u32) -> bool {
        self.drivers.of(key).is_some_and(|it| it.is_dead()) || self.shaken.iter().any(|it| it.vehicle.key == key && it.inside && it.is_slain())
    }

    /// The number of the car of the traffic with that body.
    pub fn key_of(&self, body: RigidBodyHandle) -> Option<u32> {
        self.vehicles.iter().find(|it| it.body == Some(body)).map(|it| it.key)
    }

    /// Hands the one with this number over to the physics.
    pub fn hand_out(&mut self, around: &mut Surroundings, key: u32) -> Option<Car> {
        let index = self.vehicles.iter().position(|it| it.key == key)?;
        Some(self.hand_over(around, index))
    }

    /// Makes a car of its own out of one of them.
    fn hand_over(&mut self, around: &mut Surroundings, index: usize) -> Car {
        let mut vehicle = self.vehicles.remove(index);
        if let Some(body) = vehicle.let_go() {
            around.world.remove_body(body);
        }
        let mut car = Car::going(around, &self.makes[vehicle.make], vehicle.going(), vehicle.paint, vehicle.damage.clone());
        car.key = vehicle.key;
        self.shaken.push(Shaken { vehicle, mind: Mind::Goes, since: 0.0, still: 0.0, hard: 0.0, pushed: 0.0, inside: true, taken: false });
        car
    }

    /// What the driver of a car does, if somebody else than the player drives it.
    pub fn pedals(&self, car: &Car) -> Option<Pedals> {
        self.shaken.iter().find(|it| it.vehicle.key == car.key).map(|it| it.pedals(car)).or_else(|| self.drivers.pedals(car))
    }

    /// How bright the lamps of a car are, if somebody else than the player drives it.
    pub fn lamps(&self, car: &Car) -> Option<[f32; 4]> {
        let Some(it) = self.shaken.iter().find(|it| it.vehicle.key == car.key) else {
            return self.drivers.of(car.key).map(|_| car.lamps(true));
        };
        let warns = it.hard > 0.0 && car.damage.engine > 0.0 && (1.45 * (it.since + it.vehicle.apart)).fract() < 0.5;
        let (brakes, backs) = (matches!(it.mind, Mind::Shocked(_)), matches!(it.mind, Mind::Backs(_)));
        Some([1.0, f32::from(brakes), f32::from(backs), f32::from(warns)])
    }

    /// Whether somebody else sits in a car, who may still drive on.
    pub fn is_driven(&self, car: &Car) -> bool {
        let sent = self.drivers.of(car.key).is_some_and(|it| it.sits != Sits::Out && !it.is_dead());
        sent || self.shaken.iter().any(|it| it.vehicle.key == car.key && !it.is_over() && it.still < 5.0)
    }

    /// Whether somebody else than the player sits in a car, whatever has become of it.
    pub fn has_driver(&self, car: &Car) -> bool {
        self.drivers.drives(car.key) || self.shaken.iter().any(|it| it.vehicle.key == car.key && it.inside)
    }

    /// The cars that will not drive on, whose drivers want to get out now that they stand.
    pub fn given_up(&self) -> Vec<u32> {
        self.shaken.iter().filter(|it| it.inside && it.mind == Mind::Gone && it.still > 1.0).map(|it| it.vehicle.key).collect()
    }

    /// Keep a car the player is getting into from resuming its route.
    pub fn take_over(&mut self, key: u32) {
        self.drivers.remove(key);
        if let Some(it) = self.shaken.iter_mut().find(|it| it.vehicle.key == key) {
            (it.mind, it.inside) = (Mind::Gone, false);
        }
    }

    /// The driver of a car cannot get out right now, and only tries again after a while.
    pub fn stays(&mut self, key: u32) {
        self.drivers.sits(key, Sits::AtTheWheel);
        self.shaken.iter_mut().filter(|it| it.vehicle.key == key).for_each(|it| it.still = -3.0);
    }

    /// The driver of a car has got out.
    pub fn leave(&mut self, key: u32) {
        self.drivers.sits(key, Sits::Out);
        self.shaken.iter_mut().filter(|it| it.vehicle.key == key).for_each(|it| it.inside = false);
    }

    /// After the world has moved on: drivers find out what happened to them, drive on or
    /// give up. The player drives the one at `driving`, and is about to get into the one with
    /// the number `boarded`: its driver waits.
    pub fn settle(
        &mut self,
        around: &mut Surroundings,
        cars: &mut Vec<Car>,
        driving: &mut Option<usize>,
        boarded: Option<u32>,
        (feet, view): (Vec3, &View),
    ) {
        let boxes: Vec<Rolling> = cars.iter().map(|it| it.rolling(around)).collect();
        let (mut fine, mut gone) = (Vec::new(), Vec::new());
        for (own, it) in self.shaken.iter_mut().enumerate() {
            let Some(index) = cars.iter().position(|car| car.key == it.vehicle.key) else {
                gone.push(own);
                continue;
            };
            let car = &cars[index];
            let velocity = around.world.bodies.get(car.body).map_or(Vec3::ZERO, |it| from_physics(it.linvel()));
            it.since += STEP;
            it.still = if velocity.length() < 0.35 { it.still + STEP } else { 0.0 };
            it.feel(around, car);
            let (place, turn) = car.now;
            let front = place + turn * car.kind.wheels[0].with_x(0.0);
            it.vehicle.at = it.vehicle.path.nearest(vec2(front.x, front.z), it.vehicle.at - 4.0, it.vehicle.at + 6.0);
            if Some(index) == *driving {
                (it.mind, it.taken) = (Mind::Gone, true);
                continue;
            }
            if Some(it.vehicle.key) == boarded && !it.is_over() {
                (it.mind, it.since) = (Mind::Goes, 0.0);
                continue;
            }
            // Whether nobody would be in its way if it moved on by so many metres, or
            // everything by so many seconds.
            let mine = &boxes[index];
            let others = || boxes.iter().enumerate().filter(|it| it.0 != index).map(|it| it.1);
            let clear = |seconds: f32| others().all(|it| !mine.after(seconds).meets(&it.after(seconds), 0.2));
            let free = |metres: f32| {
                let there = Rolling { place: mine.place + mine.ahead * metres, ..*mine };
                others().all(|it| !there.meets(it, 0.1))
            };
            let fit = it.is_fit(car);
            // Whoever is afraid of something has no patience.
            let flees = it.vehicle.flight();
            let (backs, stays) = if flees.is_some() { (BACKS_SOON, HURRIES) } else { (WAITS, 8.0) };
            match it.mind {
                Mind::Goes if fit && it.since > 0.25 && clear(0.0) && clear(0.12) => fine.push((own, index)),
                // It has bumped into something again without a jolt.
                Mind::Goes if it.hard > 0.0 && it.still > 1.5 => it.mind = Mind::Shocked(1.0),
                Mind::Shocked(fright) if it.still > fright + 0.2 * it.hard.min(12.0) && fit => {
                    if free(1.6) || !free(-1.6) {
                        it.mind = Mind::Goes;
                    } else if it.still > backs {
                        it.mind = Mind::Backs(BACKS);
                    }
                }
                Mind::Backs(left) if left < 0.0 || free(3.2) || !free(-1.0) => it.mind = Mind::Goes,
                Mind::Backs(left) => it.mind = Mind::Backs(left - STEP),
                _ => {}
            }
            let stuck = it.still > stays && (!fit || flees.is_some());
            if ((it.since > PATIENCE && it.hard > 0.0) || stuck || flees == Some(Flight::Leaves)) && !it.is_slain() {
                it.mind = Mind::Gone;
            }
            let away = place.distance(feet);
            // One that burns stays until it is a cold wreck: see `clear_wrecks`. What he has driven waits where
            // he has left it.
            let over = it.is_over() && !it.taken && !car.fire.is_lost();
            if away > if it.taken { KEPT } else { GONE } || (over && away > NEAR && (away > UNSEEN || !visible(around, view, place + Vec3::Y))) {
                gone.push(own);
            }
        }
        for &(own, index) in &fine {
            let car = &mut cars[index];
            let it = &mut self.shaken[own];
            let land = around.land.clone();
            it.vehicle.resume(around, &Roadbed { land: &land, decks: &self.decks }, car);
        }
        // From the last one to the first, so that all others keep their places.
        let mut leave: Vec<(usize, bool)> = fine.iter().map(|it| (it.0, true)).chain(gone.iter().map(|&it| (it, false))).collect();
        leave.sort_by_key(|it| std::cmp::Reverse(it.0));
        leave.dedup_by_key(|it| it.0);
        for (own, drives_on) in leave {
            let it = self.shaken.remove(own);
            if let Some(index) = cars.iter().position(|car| car.key == it.vehicle.key) {
                let car = cars.remove(index);
                around.world.remove_body(car.body);
                if let Some(driven) = driving.as_mut().filter(|it| **it > index) {
                    *driven -= 1;
                }
            }
            if drives_on {
                self.vehicles.push(it.vehicle);
            }
        }
    }

    /// What there is right here that somebody could get into.
    fn closest(&self, feet: Vec3) -> Option<usize> {
        (self.vehicles.iter().enumerate().filter(|(_, it)| it.hired.is_none()))
            .map(|(index, it)| (index, it.place().distance(feet + Vec3::Y * 0.5), it.speed))
            .filter(|&(_, away, speed)| away < 3.6 && speed < 3.5)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|it| it.0)
    }

    /// Put the nearest slow car under physics control before checking its doors.
    pub fn give_away(&mut self, around: &mut Surroundings, feet: Vec3) -> Option<Car> {
        let index = self.closest(feet)?;
        Some(self.hand_over(around, index))
    }
}
