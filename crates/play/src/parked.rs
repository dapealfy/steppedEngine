//! Cars and scooters that stand in front of the shops, for whoever needs one. Where they stand is part
//! of the shop: see `Facts::bays` and `Facts::car_bays` in studio-town.
//!
//! What he takes from there, or from any other place where vehicles wait, stays where he leaves it, and
//! nothing else comes to where it stood, until he has gone far away.

use std::collections::HashMap;

use glam::{Vec2, Vec3, Vec3Swizzles, vec3};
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
/// How many scooters and cars stand around the player at most, more or less. Where there are more bays,
/// fewer of them are taken.
const MOST: [f32; 2] = [22.0, 13.0];
/// Half the length of what fits into a bay for cars, in metres.
const FITS: f32 = 2.45;
/// Seconds from one look around to the next.
const LOOK: f32 = 0.5;
/// Whoever is further from where he was at the last look than this has not got there by himself, in metres.
const LEAPS: f32 = 60.0;
/// What he has taken waits where he has left it until he is this far away from it, in metres. One sees a
/// boat and a helicopter from further away.
pub(crate) const KEPT: f32 = 320.0;
const KEPT_AFLOAT: f32 = 430.0;
const KEPT_TO_FLY: f32 = 780.0;
/// Where it stood nothing stands again until he is this far away from there, in metres.
const AGAIN: f32 = 420.0;
/// What is further than this from its place has been taken from there, or has been pushed away. A boat
/// swings around its anchor.
const STRAYS: f32 = 3.0;
const STRAYS_AFLOAT: f32 = 18.0;

/// What there is at a place where vehicles wait for whoever takes them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Spot {
    /// He has only just come, and nobody has looked yet.
    #[default]
    New,
    /// The one with this number stands there.
    Holds(u32),
    /// Nobody has parked there today.
    Empty,
    /// What stood there has been taken.
    Taken,
}

/// Whether a bay is one for cars, which lot it belongs to, and which of its bays it is.
type Bay = (bool, usize, usize);

#[derive(Default)]
pub struct Parked {
    /// The bays around him, and where they are. Each is looked after once when he comes, and stays like that.
    bays: HashMap<Bay, (Vec3, Spot)>,
    /// The numbers of those that have been taken from their places, here or anywhere else.
    taken: Vec<u32>,
    rest: f32,
    /// Where he was at the last look.
    was: Option<Vec3>,
}

impl Parked {
    /// Whether the one with that number stands in its bay.
    pub fn has(&self, key: u32) -> bool {
        self.bays.values().any(|it| it.1 == Spot::Holds(key))
    }
}

impl Play {
    /// Whether he sits in that one, or is about to.
    fn has_boarded(&self, key: u32) -> bool {
        self.boarding.as_ref().is_some_and(|it| it.key == key) || self.driving.is_some_and(|it| self.cars[it].key == key)
    }

    /// What has become of a place where a vehicle waits. What stands there goes once he is further away than
    /// `gone`, and comes back with him.
    pub(crate) fn looks_after(&mut self, spot: Spot, place: Vec3, gone: f32) -> Spot {
        let away = place.distance(self.focus().0);
        match spot {
            Spot::Holds(key) => {
                // It has burnt, or somebody has come and fetched it.
                let Some(vehicle) = self.cars.iter().find(|it| it.key == key) else { return Spot::Taken };
                let strays = if vehicle.kind.class == Class::Boat { STRAYS_AFLOAT } else { STRAYS };
                if vehicle.now.0.xz().distance(place.xz()) > strays {
                    self.parked.taken.push(key);
                    Spot::Taken
                } else if away > gone && !self.has_boarded(key) {
                    self.take_away(key);
                    Spot::New
                } else {
                    spot
                }
            }
            Spot::Empty if away > gone => Spot::New,
            Spot::Taken if away > gone.max(AGAIN) => Spot::New,
            _ => spot,
        }
    }

    /// Those that he has taken from such places, and has left far behind, are gone.
    fn forgets_taken(&mut self) {
        let middle = self.focus().0;
        let mut taken = std::mem::take(&mut self.parked.taken);
        taken.retain(|&key| {
            let Some(vehicle) = self.cars.iter().find(|it| it.key == key) else { return false };
            let waits = match vehicle.kind.class {
                Class::Boat => KEPT_AFLOAT,
                Class::Aircraft => KEPT_TO_FLY,
                _ => KEPT,
            };
            let stays = vehicle.now.0.distance(middle) < waits || self.has_boarded(key);
            if !stays {
                self.take_away(key);
            }
            stays
        });
        self.parked.taken = taken;
    }

    /// Lets cars and scooters come and go with the player.
    pub(crate) fn park_at_shops(&mut self) {
        self.parked.rest -= STEP;
        if self.parked.rest > 0.0 {
            return;
        }
        self.parked.rest = LOOK;
        self.forgets_taken();
        let mut bays = std::mem::take(&mut self.parked.bays);
        bays.retain(|_, (place, spot)| {
            *spot = self.looks_after(*spot, *place, THERE[1]);
            *spot != Spot::New
        });
        let middle = self.focus().0;
        // Nobody has seen yet what is around him where he has only just appeared.
        let leaps = self.parked.was.replace(middle).is_none_or(|it| it.distance(middle) > LEAPS);
        let land = self.around.land.clone();
        for for_cars in [false, true] {
            let class = if for_cars { Class::Car } else { Class::Scooter };
            let fits = |it: &usize| {
                let kind = self.makes[*it].kind;
                kind.class == class && !kind.police && kind.body.z < FITS && kind.often > 0.0
            };
            let makes: Vec<usize> = (1..self.makes.len()).filter(fits).collect();
            if makes.is_empty() {
                continue;
            }
            let mut near: Vec<(Bay, (Vec3, Vec2))> = Vec::new();
            for (lot, facts) in land.settled.facts.iter().enumerate() {
                let own = if for_cars { &facts.car_bays } else { &facts.bays };
                near.extend(own.iter().enumerate().filter(|it| it.1.0.distance(middle) < THERE[0]).map(|(index, it)| ((for_cars, lot, index), *it)));
            }
            let share = TAKEN.min(MOST[usize::from(for_cars)] / near.len().max(1) as f32);
            for (bay, (place, ahead)) in near {
                if bays.contains_key(&bay) {
                    continue;
                }
                let mut luck = Luck::new((bay.1 as u64) << 8 | bay.2 as u64 | u64::from(for_cars) << 40);
                let room = if for_cars { 2.4 } else { 1.6 };
                let stands = self.cars.iter().any(|it| it.now.0.distance(place) < room);
                let seen = !leaps && place.distance(middle) < SEEN && visible(&self.around, &self.view(), place + Vec3::Y * 0.6);
                let spot = if !luck.chance(share) || stands || seen {
                    Spot::Empty
                } else {
                    let make = self.one_of(&makes, luck.between(0.0, 1.0));
                    let paint = *luck.pick(self.makes[make].kind.paints);
                    // Nobody parks quite straight.
                    let heading = heading_of(vec3(ahead.x, 0.0, ahead.y)) + if for_cars { luck.between(-0.045, 0.045) } else { luck.between(-0.09, 0.09) };
                    Spot::Holds(self.put(make, place + Vec3::Y * 0.02, heading, paint))
                };
                bays.insert(bay, (place, spot));
            }
        }
        self.parked.bays = bays;
    }

    /// One of some makes, each as likely as it is in the streets. `share` says where in all of them it is, from 0 to 1.
    fn one_of(&self, makes: &[usize], share: f32) -> usize {
        let often = |it: usize| self.makes[it].kind.often;
        let mut left = share * makes.iter().map(|it| often(*it)).sum::<f32>();
        for &make in makes {
            left -= often(make);
            if left <= 0.0 {
                return make;
            }
        }
        makes[makes.len() - 1]
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use studio_core::{HeightField, Network, Swell};
    use studio_town::{Facts, Settled};

    use super::*;
    use crate::car::tests::all;
    use crate::{Land, Start};

    /// He stands at a shop with twelve bays for scooters and six for cars, on level ground.
    fn at_a_shop() -> Option<Play> {
        let makes = all(&[Class::Car, Class::Scooter]);
        if makes.is_empty() {
            return None;
        }
        let row = |count: usize, apart: f32, z: f32| (0..count).map(|it| (vec3(apart * it as f32, 0.0, z), Vec2::Y)).collect();
        let mut settled = Settled::default();
        settled.facts = vec![Facts { bays: row(12, 1.6, 0.0), car_bays: row(6, 3.0, 8.0), ..Facts::default() }];
        let land = Land {
            heights: Arc::new(HeightField::level(2048.0, 257)),
            roads: Arc::new(Network::default()),
            settled: Arc::new(settled),
            sea: None,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let mut play = Play::new(land, Start::Standing { feet: vec3(0.0, 0.0, -30.0), facing: 0.0 });
        play.bring(makes);
        looks(&mut play);
        Some(play)
    }

    fn looks(play: &mut Play) {
        play.parked.rest = 0.0;
        play.park_at_shops();
    }

    /// He walks somewhere or drives there, and somebody looks after the bays all the way.
    fn goes(play: &mut Play, to: Vec3) {
        loop {
            let left = (to - play.focus().0).with_y(0.0);
            let step = left.clamp_length_max(15.0);
            match play.driving {
                Some(index) => play.cars[index].now.0 += step,
                None => play.person.put(play.person.feet + step, 0.0),
            }
            looks(play);
            if left.length() < 1.0 {
                return;
            }
        }
    }

    fn spots(play: &Play) -> Vec<(Bay, Spot)> {
        let mut all: Vec<(Bay, Spot)> = play.parked.bays.iter().map(|it| (*it.0, it.1.1)).collect();
        all.sort_by_key(|it| it.0);
        all
    }

    #[test]
    fn what_he_takes_stands_there_again_only_once_he_has_been_far_away() {
        let Some(mut play) = at_a_shop() else { return };
        let first = spots(&play);
        let stood = first.iter().filter(|it| matches!(it.1, Spot::Holds(_))).count();
        assert!(first.len() == 18 && (5..18).contains(&stood) && play.cars.len() == stood, "{first:?}");

        // Whatever he does close by, nothing comes to an empty bay.
        goes(&mut play, vec3(110.0, 0.0, -60.0));
        goes(&mut play, vec3(-20.0, 0.0, 40.0));
        assert_eq!(spots(&play), first);

        // He takes a car, leaves it some streets further, and walks back.
        let (bay, key) = first.iter().find_map(|it| if let (bay @ (true, ..), Spot::Holds(key)) = *it { Some((bay, key)) } else { None }).unwrap();
        play.driving = play.cars.iter().position(|it| it.key == key);
        let place = play.parked.bays[&bay].0;
        let there = vec3(240.0, 0.0, 0.0);
        goes(&mut play, there);
        play.person.put(there, 0.0);
        play.driving = None;
        goes(&mut play, vec3(0.0, 0.0, -30.0));
        let stands = |play: &Play| play.cars.iter().filter(|it| it.now.0.distance(place) < STRAYS).count();
        assert!(play.parked.bays[&bay].1 == Spot::Taken && stands(&play) == 0, "{:?}", play.parked.bays[&bay]);
        assert!(play.cars.iter().any(|it| it.key == key), "it has not waited for him");

        // Far away it is forgotten, and when he comes back somebody else has parked there.
        goes(&mut play, vec3(-AGAIN - 20.0, 0.0, 0.0));
        assert!(play.cars.is_empty() && play.parked.bays.is_empty(), "{} are left", play.cars.len());
        goes(&mut play, vec3(0.0, 0.0, -30.0));
        assert_eq!(stands(&play), 1);
        assert_eq!(play.cars.len(), stood);
    }
}
