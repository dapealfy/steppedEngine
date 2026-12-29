//! Somebody wants their car back, or the police want whoever drives it: they run to its door, open it,
//! and drag the player out. That only works as long as he is slow. If he drives faster they have to let
//! go of it, and fall. The owner gets in then and drives away with it.

use glam::{Vec2, Vec3, Vec3Swizzles, vec3};
use studio_assets::cars::Class;

use super::{Boarding, ease};
use crate::car::Car;
use crate::math::heading_of;
use crate::traffic::Goal;
use crate::{Play, STEP};

/// Somebody gets hold of its door as long as it goes no faster than this, and has to let go of it once
/// it is faster than that, in metres a second.
const CATCHES: f32 = 2.8;
const LETS_GO: f32 = 4.4;
/// So close to its door they have to be for that, in metres.
const REACHES: f32 = 0.95;
/// Seconds until the player is out of it, and the same on two wheels, where there is no door.
const LASTS: [f32; 2] = [1.9, 1.1];
/// How far the door is open while they pull, as a part of the way in.
const OPEN: f32 = 0.36;
/// So fast he flies then: away from the car, up and ahead, in metres a second, and so fast he tips over,
/// in radians a second. It costs him so much of his health.
const THROWS: Vec3 = vec3(2.4, 0.4, -0.6);
const TIPS: f32 = 1.5;
const BRUISES: f32 = 0.05;
/// After so many seconds the owner gets in, as soon as he is out of their way, and gives up on that after
/// so many.
const GETS_IN: [f32; 2] = [0.7, 5.0];
/// They drive away so fast, in metres a second, and that far. Once they are so far away and out of sight
/// they are gone.
const DRIVES: f32 = 13.0;
const AWAY: f32 = 350.0;
const GONE: f32 = 120.0;

pub(crate) struct Grab {
    /// Who does it, by their number in the street, and whether they are of the police.
    who: u32,
    officer: bool,
    /// The door by which they drag him out.
    door: Boarding,
    /// Seconds for which they have pulled, or since he is out of it.
    time: f32,
    out: bool,
}

/// Those that somebody has got back.
#[derive(Default)]
pub(crate) struct Retakes {
    grab: Option<Grab>,
    /// Cars whose owners drive away with them.
    returned: Vec<u32>,
}

impl Grab {
    fn lasts(&self) -> f32 {
        LASTS[usize::from(self.door.part.is_none())]
    }
}

impl Play {
    /// Whether somebody pulls at him right now, and how far they have got, from 0 to 1.
    pub fn is_grabbed(&self) -> Option<f32> {
        self.retakes.grab.as_ref().filter(|it| !it.out).map(|it| (it.time / it.lasts()).clamp(0.0, 1.0))
    }

    /// The door by which somebody drags him out, or gets in after that.
    pub(super) fn pulled_door(&self) -> Option<&Boarding> {
        self.retakes.grab.as_ref().map(|it| &it.door)
    }

    /// Where somebody stands who wants whoever drives a car out of it.
    pub(crate) fn beside_driver(car: &Car) -> Option<Vec3> {
        let spot = match car.kind.class {
            // Those who drive sit on the right, since traffic keeps left.
            Class::Car => vec3(-car.kind.body.x - 0.48, 0.0, Self::front_door(car, -1.0)?.1.low.z - 0.12),
            Class::Scooter => vec3(car.kind.body.x + 0.45, 0.0, car.kind.seat[0].z),
            // Its middle is higher above the ground than that of a car.
            Class::Aircraft => vec3(-car.kind.body.x - 0.60, 0.65 - car.kind.ride(), Self::front_door(car, -1.0)?.1.low.z - 0.12),
            Class::Boat => return None,
        };
        Some(car.now.0 + car.now.1 * spot)
    }

    /// One step of whoever wants him out of what he drives.
    pub(crate) fn tend_retakes(&mut self) {
        self.clears_returned();
        match self.retakes.grab.take() {
            Some(grab) if grab.out => self.takes_back(grab),
            Some(grab) => self.pulls(grab),
            None => self.retakes.grab = self.gets_hold(),
        }
    }

    /// Whoever has come to his door gets hold of it.
    fn gets_hold(&self) -> Option<Grab> {
        if self.is_over() || self.autopilot.is_some() || self.boarding.is_some() || self.story.as_ref().is_some_and(|it| it.leads()) {
            return None;
        }
        let car = &self.cars[self.driving?];
        let spot = Self::beside_driver(car).filter(|_| car.speed.abs() < CATCHES)?;
        let (who, officer) = self.streets.as_ref()?.at_the_door(car.key, spot, REACHES)?;
        let door = self.way_out(car)?;
        // Not through the other one.
        (door.world(car).distance(spot) < 0.8).then_some(Grab { who, officer, door, time: 0.0, out: false })
    }

    /// They pull at him, as long as he does not drive away from them.
    fn pulls(&mut self, mut grab: Grab) {
        let Some(index) = self.driving.filter(|it| self.cars[*it].key == grab.door.key) else {
            // He has got out by himself.
            return self.lets_go(&grab, None);
        };
        let car = &self.cars[index];
        let (place, turn) = car.now;
        let speed = car.speed;
        let away = turn * vec3(grab.door.side, 0.0, 0.0);
        if speed.abs() > LETS_GO || car.is_airborne() {
            let push = (turn * Vec3::Z * speed * 0.6 + away * 1.2).xz();
            return self.lets_go(&grab, Some(push));
        }
        let spot = grab.door.world(car) + away * 0.06;
        let facing = heading_of(place + turn * car.kind.seat[0] - spot);
        if !self.streets.as_mut().is_some_and(|it| it.pulls_at(grab.who, spot, facing)) {
            // Something has knocked them down.
            return;
        }
        // They only get on with it while they do not have to run along.
        let slow = speed.abs() < CATCHES;
        grab.time = (grab.time + if slow { STEP } else { -0.5 * STEP }).max(0.0);
        // The door opens, and stays open.
        let open = ease(0.15, 0.75, grab.time) * OPEN;
        grab.door.elapsed = Some((1.0 - open) * grab.door.seconds);
        if grab.time < grab.lasts() {
            self.retakes.grab = Some(grab);
            return;
        }
        let throws = turn * (THROWS * vec3(grab.door.side, 1.0, 1.0));
        let spin = Vec3::Y.cross(away.with_y(0.0).normalize_or(Vec3::X)) * TIPS;
        let velocity = turn * Vec3::Z * speed;
        self.hurts(BRUISES);
        self.hurl(Some(index), (velocity + throws, spin));
        (grab.out, grab.time) = (true, 0.0);
        self.retakes.grab = (!grab.officer).then_some(grab);
    }

    /// He is out of it, and the owner gets in.
    fn takes_back(&mut self, mut grab: Grab) {
        grab.time += STEP;
        let key = grab.door.key;
        let taken = self.driving.is_some_and(|it| self.cars[it].key == key) || self.boarding.as_ref().is_some_and(|it| it.key == key);
        if taken || grab.time > GETS_IN[1] || !self.cars.iter().any(|it| it.key == key) {
            return;
        }
        if grab.time > GETS_IN[0] && self.gets_somebody_in(key, grab.who, Some(&grab.door)) {
            self.drives_away(key);
            self.retakes.returned.push(key);
            return;
        }
        if let Some(streets) = &mut self.streets {
            streets.waits_at_the_door(grab.who);
        }
        self.retakes.grab = Some(grab);
    }

    /// They let go of the door, and fall if they are pushed.
    fn lets_go(&mut self, grab: &Grab, push: Option<Vec2>) {
        if let Some(streets) = &mut self.streets {
            streets.lets_go_of(&mut self.around, grab.who, push);
        }
    }

    /// Somebody drives a car away from here along the roads.
    pub(crate) fn drives_away(&mut self, key: u32) {
        let Some(car) = self.cars.iter().find(|it| it.key == key) else { return };
        let ahead = (car.now.1 * Vec3::Z).xz().normalize_or(Vec2::Y);
        let ground = car.now.0 - Vec3::Y * car.kind.ride();
        let there = ground.xz() + ahead * AWAY;
        let line = self.lanes_between(ground, there).map(|it| it.into_iter().map(|it| it.xz()).collect());
        let goal = match line {
            Some(line) => Goal::Road { line, most: DRIVES },
            None => Goal::Straight { to: ground.xz() + ahead * 80.0, most: 0.5 * DRIVES, stops: 4.0 },
        };
        if let Some(traffic) = &mut self.traffic {
            traffic.drivers.send(key, goal);
        }
    }

    /// Those that have been driven away are gone once nobody sees them any more.
    fn clears_returned(&mut self) {
        if self.retakes.returned.is_empty() {
            return;
        }
        let feet = self.focus().0;
        let mut returned = std::mem::take(&mut self.retakes.returned);
        returned.retain(|&key| {
            let Some(index) = self.cars.iter().position(|it| it.key == key).filter(|it| self.driving != Some(*it)) else { return false };
            let place = self.cars[index].now.0;
            let gone = place.distance(feet) > GONE && !crate::crowd::visible(&self.around, &self.view(), place + Vec3::Y);
            if gone {
                self.let_go_of(key);
                self.take_away(key);
            }
            !gone
        });
        self.retakes.returned = returned;
    }
}
