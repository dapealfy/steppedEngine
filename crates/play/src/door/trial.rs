//! For films of how he gets in and out, as `PLAY_FILM` makes them: where the car is that he
//! is about, and a scooter that lies on the road for him to pick up.

use glam::{Quat, Vec3};
use studio_assets::cars::Class;

use crate::Play;
use crate::car::Car;

impl Play {
    /// The car, scooter or boat that he gets into, drives, or else stands closest to: where it
    /// is, and how it is turned.
    pub fn beside(&self) -> Option<(Vec3, Quat)> {
        let feet = self.person.feet;
        let key = self.boarding.as_ref().map(|it| it.key);
        let own = self.cars.iter().find(|it| Some(it.key) == key).or_else(|| self.driving.and_then(|it| self.cars.get(it)));
        let near = |a: &&Car, b: &&Car| a.now.0.distance(feet).total_cmp(&b.now.0.distance(feet));
        own.or_else(|| self.cars.iter().min_by(near)).map(|it| it.now)
    }

    /// Lets the scooter closest to him fall over, to its left if `side` is above zero. Whether
    /// there is one.
    pub fn tip_over(&mut self, side: f32) -> bool {
        let feet = self.person.feet;
        let scooters = self.cars.iter_mut().filter(|it| it.kind.class == Class::Scooter);
        let Some(car) = scooters.min_by(|a, b| a.now.0.distance(feet).total_cmp(&b.now.0.distance(feet))) else { return false };
        let (place, turn) = car.now;
        car.ridden = false;
        car.hold_at(&mut self.around, (place, turn * Quat::from_rotation_z(-0.3 * side.signum())));
        car.topple();
        true
    }
}
