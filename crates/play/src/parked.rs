//! Scooters that stand in front of the shops, for whoever needs one. Where they stand is part
//! of the shop: see `Facts::bays` in studio-town.

use std::collections::HashMap;

use glam::{Vec3, vec3};
use studio_assets::cars::Class;

use crate::crowd::{Luck, visible};
use crate::math::heading_of;
use crate::{Play, STEP};

/// They are there once the player is this close, and gone beyond the second distance.
const THERE: [f32; 2] = [115.0, 150.0];
/// Closer than this none appears where somebody could see it.
const SEEN: f32 = 95.0;
/// How many of the bays are taken, more or less.
const TAKEN: f32 = 0.6;
/// Seconds from one look around to the next.
const LOOK: f32 = 0.5;

#[derive(Default)]
pub struct Parked {
    /// Those that stand there by their keys: from which lot, and from which bay of it.
    out: HashMap<(usize, usize), u32>,
    rest: f32,
    begun: bool,
}

impl Play {
    /// Lets scooters come and go with the player.
    pub(crate) fn park_at_shops(&mut self) {
        self.parked.rest -= STEP;
        if self.parked.rest > 0.0 {
            return;
        }
        self.parked.rest = LOOK;
        let scooters: Vec<usize> = (1..self.makes.len()).filter(|&it| self.makes[it].kind.class == Class::Scooter).collect();
        if scooters.is_empty() {
            return;
        }
        let middle = self.focus().0;
        let kept = [self.boarding.as_ref().map(|it| it.key), self.driving.map(|it| self.cars[it].key)];
        let leaves = |play: &Self, key: u32| {
            let scooter = play.cars.iter().find(|it| it.key == key);
            scooter.is_none_or(|it| it.now.0.distance(middle) > THERE[1] && !kept.contains(&Some(key)))
        };
        let gone: Vec<((usize, usize), u32)> = self.parked.out.iter().map(|it| (*it.0, *it.1)).filter(|it| leaves(self, it.1)).collect();
        for (bay, key) in gone {
            self.parked.out.remove(&bay);
            if let Some(index) = self.cars.iter().position(|it| it.key == key) {
                let scooter = self.cars.remove(index);
                self.around.world.remove_body(scooter.body);
                self.driving = self.driving.map(|it| if it > index { it - 1 } else { it });
            }
        }
        let begun = std::mem::replace(&mut self.parked.begun, true);
        let land = self.around.land.clone();
        for (lot, facts) in land.settled.facts.iter().enumerate() {
            for (index, &(place, ahead)) in facts.bays.iter().enumerate() {
                let far = place.distance(middle);
                if far > THERE[0] || self.parked.out.contains_key(&(lot, index)) {
                    continue;
                }
                let mut luck = Luck::new((lot as u64) << 8 | index as u64);
                let taken = self.cars.iter().any(|it| it.now.0.distance(place) < 1.6);
                let seen = begun && far < SEEN && visible(&self.around, &self.view(), place + Vec3::Y * 0.6);
                if !luck.chance(TAKEN) || taken || seen {
                    continue;
                }
                let make = *luck.pick(&scooters);
                let paint = *luck.pick(self.makes[make].kind.paints);
                // Nobody parks quite straight.
                let heading = heading_of(vec3(ahead.x, 0.0, ahead.y)) + luck.between(-0.09, 0.09);
                let key = self.put(make, place + Vec3::Y * 0.02, heading, paint);
                self.parked.out.insert((lot, index), key);
            }
        }
    }
}
