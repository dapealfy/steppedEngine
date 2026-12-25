//! The vehicles that stand in the harbour of Macanraja: trucks that wait for the next boat, pickups
//! that fetch the catch, and what brought those who work there or want to sail. One can take them.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Vec3, vec3};
use studio_assets::cars::Class;
use studio_core::BuildingKind;
use studio_core::harbour::{LOWER, QUAY, UPPER};

use crate::crowd::visible;
use crate::math::heading_of;
use crate::{Play, STEP};

/// They are there once the player is this close, and gone beyond the second distance.
const THERE: [f32; 2] = [140.0, 200.0];
/// Closer than this none appears where somebody could see it.
const SEEN: f32 = 95.0;
/// Seconds from one look around to the next.
const LOOK: f32 = 0.5;

/// The name of each, where on the plan of the harbour it stands, which way its nose points,
/// clockwise from the sea, and which of its colours it has.
const VEHICLES: [(&str, Vec3, f32, usize); 13] = [
    ("Suryaka Kerbau", vec3(18.3, QUAY, 54.6), -FRAC_PI_2 + 0.02, 0),
    ("Suryaka Kerbau", vec3(18.7, QUAY, 61.8), -FRAC_PI_2 - 0.03, 4),
    ("Kitamori Tagaya", vec3(21.4, QUAY, 80.3), PI + 0.04, 2),
    ("Suryaka Semut", vec3(25.6, QUAY, 80.9), PI - 0.07, 1),
    ("Suryaka Penyu", vec3(-6.6, QUAY, 80.2), PI + 0.03, 1),
    ("Kitamori Kogane", vec3(-7.0, QUAY, 89.0), 0.04, 1),
    ("Falkstad Vind", vec3(-8.6, LOWER, 45.9), -FRAC_PI_2, 0),
    ("Suryaka Lebah", vec3(-14.4, QUAY, 85.0), 0.12, 0),
    ("Suryaka Lebah", vec3(-13.5, QUAY, 84.9), -0.05, 2),
    ("Suryaka Lebah", vec3(-11.4, QUAY, 85.1), 0.22, 3),
    ("Suryaka Lebah", vec3(-17.0, QUAY, 78.2), FRAC_PI_2 + 0.2, 1),
    ("Suryaka Lebah", vec3(-9.3, UPPER, 29.2), -FRAC_PI_2 + 0.1, 2),
    ("Suryaka Lebah", vec3(-9.2, UPPER, 30.2), -FRAC_PI_2 - 0.12, 1),
];

#[derive(Default)]
pub struct Yard {
    /// The keys of those that are there.
    out: [Option<u32>; VEHICLES.len()],
    rest: f32,
    begun: bool,
}

impl Play {
    /// Lets them come and go with the player.
    pub(crate) fn tend_yard(&mut self) {
        self.yard.rest -= STEP;
        if self.yard.rest > 0.0 {
            return;
        }
        self.yard.rest = LOOK;
        let land = self.around.land.clone();
        let Some(lot) = land.settled.lots.iter().find(|it| it.kind == BuildingKind::Harbour) else { return };
        let middle = self.focus().0;
        let begun = std::mem::replace(&mut self.yard.begun, true);
        let kept = [self.boarding.as_ref().map(|it| it.key), self.driving.map(|it| self.cars[it].key)];
        for (index, &(name, spot, turn, paint)) in VEHICLES.iter().enumerate() {
            if let Some(key) = self.yard.out[index] {
                let found = self.cars.iter().position(|it| it.key == key);
                match found {
                    Some(car) if self.cars[car].now.0.distance(middle) < THERE[1] || kept.contains(&Some(key)) => continue,
                    Some(car) => self.clear_away(car),
                    None => (),
                }
                self.yard.out[index] = None;
                continue;
            }
            let Some(make) = self.makes.iter().position(|it| it.kind.name == name) else { continue };
            let kind = self.makes[make].kind;
            let at = lot.at(spot.x, spot.z);
            let place = vec3(at.x, lot.level + spot.y, at.y);
            let far = place.distance(middle);
            let room = if kind.class == Class::Scooter { 0.7 } else { 3.0 };
            let taken = self.cars.iter().any(|it| it.now.0.distance(place) < room);
            if far > THERE[0] || taken || !self.around.is_ready(place) {
                continue;
            }
            if begun && far < SEEN && visible(&self.around, &self.view(), place + Vec3::Y) {
                continue;
            }
            let heading = heading_of(vec3(lot.into.x, 0.0, lot.into.y)) + turn;
            let key = self.put(make, place + Vec3::Y * 0.02, heading, kind.paints[paint % kind.paints.len()]);
            self.yard.out[index] = Some(key);
        }
    }

    /// Takes one of the cars out of the world.
    fn clear_away(&mut self, index: usize) {
        let car = self.cars.remove(index);
        self.around.world.remove_body(car.body);
        self.driving = self.driving.map(|it| if it > index { it - 1 } else { it });
    }
}

#[cfg(test)]
mod tests {
    use glam::{Vec2, vec2};
    use studio_town::harbour::harbour;
    use studio_town::mesh::Kit;
    use studio_town::{Detail, Mesh};

    use super::*;

    /// Half as wide and half as long as it is.
    fn half(name: &str) -> Vec2 {
        match name {
            "Suryaka Kerbau" => vec2(1.1, 3.0),
            "Suryaka Lebah" => vec2(0.32, 0.9),
            _ => vec2(0.9, 2.6),
        }
    }

    #[test]
    fn everything_in_the_yard_has_room_where_it_stands() {
        let mut mesh = Mesh::default();
        // This kit looks to the north with the east on its left.
        harbour(&mut Kit::new(&mut mesh, Detail::Near, Vec3::ZERO, vec2(0.0, 1.0)));
        for (name, spot, turn, _) in VEHICLES {
            let own = |x: f32, z: f32| Vec2::from_angle(turn).rotate(vec2(x - spot.x, z - spot.z)).abs() - half(name);
            for corner in &mesh.corners {
                let [x, y, z] = corner.position;
                let above = y - spot.y;
                let inside = own(-x, z).max_element() < 0.0 && (0.25..1.8).contains(&above);
                assert!(!inside, "{name} stands on {} at {} {z}, {above} m high", spot, -x);
            }
            for (other, there, ..) in VEHICLES.iter().filter(|it| it.1 != spot) {
                assert!(own(there.x, there.z).max_element() > 0.3, "{name} and {other} touch each other");
            }
        }
    }
}
