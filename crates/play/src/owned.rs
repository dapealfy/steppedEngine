//! What is his own: up to three cars and one bike. He buys them used with the app of a
//! workshop, Bengkel, which also brings one to where he is, mends it there, fills its tank and
//! takes it back. They stand where he has left them, also when he comes back another day.

use glam::{Vec3, Vec3Swizzles, vec3};
use serde::{Deserialize, Serialize};
use studio_assets::cars::Class;

use crate::math::way_of;
use crate::phone::{Deal, Offer, Owned};
use crate::purse::{COIN, coins};
use crate::service::{self, COMES, LITRE};
use crate::{Play, STEP};

/// How many cars and how many bikes he can have.
pub const CARS: usize = 3;
pub const BIKES: usize = 1;
/// What a used one costs: so much, and so much more for every kilowatt of its engine. A scooter
/// costs the same whatever it is. He gets this share of that back for one that he sells.
const USED: [f32; 2] = [280_000.0, 13_000.0];
const BIKE: i64 = 450_000;
const BACK: f32 = 0.4;
/// What it costs to have one brought to him, and how far away it comes into the world again.
const TOW: i64 = 20_000;
const NEAR: f32 = 140.0;
/// So many makes are for sale at a time.
const OFFERS: usize = 6;
/// Seconds between two looks at where they all are.
const LOOKS: f32 = 1.0;

/// One of them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vehicle {
    pub make: String,
    pub paint: [u8; 3],
    pub fuel: f32,
    /// Where it stands, and which way it points.
    pub place: [f32; 3],
    pub heading: f32,
    /// What its engine has left, from 0 to 1: one that is not there cannot show its dents.
    #[serde(default = "whole")]
    pub engine: f32,
    /// Somebody in the story has given it to him, and the story puts it where it belongs.
    #[serde(default)]
    pub lent: bool,
    /// Which car of the world it is, while it is there.
    #[serde(skip)]
    pub key: Option<u32>,
}

fn whole() -> f32 {
    1.0
}

/// What something costs used, by the name of its make.
fn price(kind: &crate::kinds::Kind) -> i64 {
    match kind.class {
        Class::Scooter => BIKE,
        _ => coins(USED[0] + USED[1] * kind.power / 1000.0),
    }
}

impl Play {
    fn make_of(&self, name: &str) -> Option<usize> {
        self.makes.iter().position(|it| it.kind.name == name)
    }

    fn is_bike(&self, vehicle: &Vehicle) -> bool {
        self.make_of(&vehicle.make).is_some_and(|it| self.makes[it].kind.class == Class::Scooter)
    }

    /// How many cars and how many bikes he has.
    fn garage(&self) -> [usize; 2] {
        let bikes = self.pocket.fleet.iter().filter(|it| self.is_bike(it)).count();
        [self.pocket.fleet.len() - bikes, bikes]
    }

    /// What is for sale: a bike, and cars from the cheapest to the dearest.
    fn for_sale(&self) -> Vec<usize> {
        let class = |it: &usize| self.makes[*it].kind.class;
        let mut cars: Vec<usize> = (0..self.makes.len()).filter(|it| !matches!(class(it), Class::Boat | Class::Scooter)).collect();
        cars.sort_by_key(|it| price(self.makes[*it].kind));
        cars.dedup_by_key(|it| price(self.makes[*it].kind));
        let bike = (0..self.makes.len()).find(|it| class(it) == Class::Scooter);
        let count = (OFFERS - 1).min(cars.len());
        let spread = (0..count).map(|it| cars[if count > 1 { it * (cars.len() - 1) / (count - 1) } else { 0 }]);
        bike.into_iter().chain(spread).collect()
    }

    /// A place beside him where something can stand: to his right, or else ahead.
    fn beside_him(&self) -> (Vec3, f32) {
        let (place, facing) = match self.driving {
            Some(index) => (self.cars[index].now.0, self.cars[index].heading()),
            None => (self.person.feet, self.person.facing),
        };
        let aside = way_of(facing + std::f32::consts::FRAC_PI_2);
        let spots = [place + aside * 3.4, place - aside * 3.4, place + way_of(facing) * 6.0];
        let free = spots.into_iter().find_map(|it| self.surface_below(it + Vec3::Y * 2.5).filter(|ground| (ground.y - place.y).abs() < 1.5));
        (free.unwrap_or(place + aside * 3.4), facing)
    }

    /// Everything about them goes on: those that are far away leave the world, and come back to
    /// where they stood once he is close again. The phone gets to know all of it.
    pub(crate) fn tend_fleet(&mut self) {
        self.fleet_rest -= STEP;
        if self.fleet_rest > 0.0 {
            return;
        }
        self.fleet_rest = LOOKS;
        // The scooter that somebody in the story has given him is his bike.
        if let Some(car) = self.driving.map(|it| &self.cars[it])
            && self.story.as_ref().is_some_and(|it| it.owns(car.key))
            && self.pocket.fleet.iter().all(|it| it.key != Some(car.key))
        {
            let (key, place) = (car.key, car.now.0);
            if let Some(known) = self.pocket.fleet.iter_mut().find(|it| it.lent) {
                known.key = Some(key);
            } else if self.garage()[1] < BIKES {
                let own = Vehicle { make: car.kind.name.into(), paint: car.paint, fuel: car.fuel, place: place.to_array(), heading: car.heading(), engine: 1.0, lent: true, key: Some(key) };
                self.pocket.fleet.push(own);
            }
        }
        let here = self.focus().0;
        let mut fleet = std::mem::take(&mut self.pocket.fleet);
        for vehicle in &mut fleet {
            let live = vehicle.key.and_then(|key| self.cars.iter().position(|it| it.key == key));
            match live {
                Some(index) => {
                    let car = &self.cars[index];
                    let ground = car.now.0 - Vec3::Y * (car.kind.ride() + 0.04);
                    (vehicle.place, vehicle.heading, vehicle.fuel, vehicle.engine) = (ground.to_array(), car.heading(), car.fuel, car.damage.engine);
                }
                None => {
                    vehicle.key = None;
                    let place = Vec3::from(vehicle.place);
                    let near = !vehicle.lent && place.distance(here) < NEAR && self.around.is_ready(place);
                    if let Some(make) = self.make_of(&vehicle.make).filter(|_| near && self.started) {
                        let ground = self.surface_below(place + Vec3::Y * 2.0).unwrap_or(place);
                        let key = self.put(make, ground, vehicle.heading, vehicle.paint);
                        let car = self.cars.last_mut().expect("it was just put there");
                        (car.fuel, car.damage.engine) = (vehicle.fuel, vehicle.engine);
                        vehicle.key = Some(key);
                    }
                }
            }
        }
        self.pocket.fleet = fleet;
        self.tell_phone();
    }

    /// What Bengkel shows.
    fn tell_phone(&mut self) {
        let here = self.focus().0;
        let owned = self.pocket.fleet.iter().map(|it| {
            let kind = self.make_of(&it.make).map(|make| self.makes[make].kind);
            let car = it.key.and_then(|key| self.cars.iter().find(|car| car.key == key));
            let tank = kind.and_then(service::tank).unwrap_or(1.0);
            let lacks = (tank - it.fuel).max(0.0);
            let mends = car.and_then(service::mending).or((it.engine < 0.99).then_some(60_000));
            Owned {
                name: it.make.clone(),
                bike: self.is_bike(it),
                paint: it.paint,
                fuel: (it.fuel / tank).clamp(0.0, 1.0),
                metres: Vec3::from(it.place).distance(here),
                tow: TOW,
                mends: mends.map(|it| coins(COMES * it as f32)),
                fills: (lacks > 0.5).then(|| coins(COMES * lacks * LITRE as f32).max(COIN)),
                sells: kind.map_or(0, |kind| coins(BACK * price(kind) as f32)),
            }
        });
        self.pocket.set_garage(owned.collect(), self.for_sale().into_iter().map(|it| {
            let kind = self.makes[it].kind;
            Offer { name: kind.name.into(), bike: kind.class == Class::Scooter, rusos: price(kind), paint: kind.paints[0] }
        }).collect(), self.garage());
    }

    /// He wants something from the workshop. Returns what it says to that.
    pub(crate) fn deal(&mut self, deal: Deal) -> String {
        let answer = self.deal_with(deal);
        self.fleet_rest = 0.0;
        self.tend_fleet();
        answer
    }

    fn deal_with(&mut self, deal: Deal) -> String {
        let rusos = self.pocket.purse.rusos();
        let lacks = |costs: i64| (rusos < costs).then(|| format!("That costs {}. You have {}.", crate::purse::written(costs), crate::purse::written(rusos)));
        if let Deal::Buy(which) = deal {
            let Some(make) = self.for_sale().get(which).copied() else { return "That one is gone.".into() };
            let kind = self.makes[make].kind;
            let bike = kind.class == Class::Scooter;
            if self.garage()[usize::from(bike)] >= if bike { BIKES } else { CARS } {
                return if bike { "You have a bike already. Sell it first.".into() } else { format!("You have {CARS} cars already. Sell one first.") };
            }
            if let Some(no) = lacks(price(kind)) {
                return no;
            }
            self.pocket.purse.pay(&format!("{}, used", kind.name), price(kind));
            let (ground, heading) = self.beside_him();
            let key = self.put(make, ground, heading, kind.paints[0]);
            let fuel = self.cars.last().map_or(0.0, |it| it.fuel);
            self.pocket.fleet.push(Vehicle { make: kind.name.into(), paint: kind.paints[0], fuel, place: ground.to_array(), heading, engine: 1.0, lent: false, key: Some(key) });
            return format!("Your {} stands beside you.", kind.name);
        }
        let (Deal::Tow(which) | Deal::Mend(which) | Deal::Fill(which) | Deal::Sell(which) | Deal::Buy(which)) = deal;
        let Some(own) = self.pocket.fleet.get(which).cloned() else { return "That one is gone.".into() };
        let driven = self.driving.map(|it| self.cars[it].key);
        let index = own.key.and_then(|key| self.cars.iter().position(|it| it.key == key));
        let facts = self.pocket.facts().vehicles.get(which).cloned();
        match deal {
            Deal::Tow(_) => {
                if own.key.is_some() && own.key == driven {
                    return "You are sitting in it.".into();
                }
                if let Some(no) = lacks(TOW) {
                    return no;
                }
                self.pocket.purse.pay("Bengkel, towing", TOW);
                let (ground, heading) = self.beside_him();
                match own.key.filter(|_| index.is_some()) {
                    Some(key) => self.park_at(key, ground, heading),
                    None if own.lent => return "Bengkel can't find it. It is where you left it.".into(),
                    None => {
                        let vehicle = &mut self.pocket.fleet[which];
                        (vehicle.place, vehicle.heading) = (ground.to_array(), heading);
                    }
                }
                format!("Your {} stands beside you.", own.make)
            }
            Deal::Mend(_) => {
                let Some(costs) = facts.and_then(|it| it.mends) else { return "There is nothing to mend.".into() };
                if let Some(no) = lacks(costs) {
                    return no;
                }
                self.pocket.purse.pay("Bengkel, repair", costs);
                if let Some(index) = index {
                    self.cars[index].mend(&mut self.around);
                }
                self.pocket.fleet[which].engine = 1.0;
                format!("Your {} is as good as it gets.", own.make)
            }
            Deal::Fill(_) => {
                let Some(costs) = facts.and_then(|it| it.fills) else { return "The tank is full.".into() };
                if let Some(no) = lacks(costs) {
                    return no;
                }
                self.pocket.purse.pay("Bengkel, fuel", costs);
                let tank = self.make_of(&own.make).and_then(|it| service::tank(self.makes[it].kind)).unwrap_or(own.fuel);
                self.pocket.fleet[which].fuel = tank;
                if let Some(index) = index {
                    self.cars[index].fuel = tank;
                }
                "The tank is full.".into()
            }
            Deal::Sell(_) => {
                if own.key.is_some() && own.key == driven {
                    return "Get out first.".into();
                }
                if own.lent {
                    return "That one is not yours to sell.".into();
                }
                let gets = facts.map_or(0, |it| it.sells);
                self.pocket.purse.earn(&format!("{}, sold", own.make), gets);
                self.pocket.fleet.remove(which);
                if let Some(key) = own.key {
                    self.take_away(key);
                }
                format!("Sold. Bengkel has fetched your {}.", own.make)
            }
            Deal::Buy(_) => unreachable!("that was dealt with above"),
        }
    }

    /// Where his own vehicles stand, for the map.
    pub fn fleet_places(&self) -> impl Iterator<Item = (glam::Vec2, bool)> {
        self.pocket.fleet.iter().map(|it| (vec3(it.place[0], it.place[1], it.place[2]).xz(), self.is_bike(it)))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use studio_core::{HeightField, Network, Swell};
    use studio_town::Settled;

    use super::*;
    use crate::phone::Press;
    use crate::{Controls, Land, Start};

    fn on_foot() -> Play {
        let land = Land {
            heights: Arc::new(HeightField::level(1024.0, 129)),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: None,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let mut play = Play::new(land, Start::Standing { feet: vec3(10.0, 0.0, 10.0), facing: 0.0 });
        for _ in 0..600 {
            go_on(&mut play, 0.1);
            if play.started && play.time > 1.0 {
                play.pocket.purse = crate::purse::Purse::with(20_000_000);
                go_on(&mut play, 1.1);
                return play;
            }
        }
        panic!("the ground never came");
    }

    fn go_on(play: &mut Play, seconds: f32) {
        for _ in 0..(seconds / STEP).ceil() as usize {
            play.time += STEP;
            play.update(STEP, &Controls::default());
            std::thread::sleep(std::time::Duration::from_micros(100));
        }
    }

    #[test]
    fn he_buys_up_to_three_cars_and_they_stay_his() {
        let mut play = on_foot();
        let offers = play.pocket.facts().offers.clone();
        assert!(!offers.is_empty() && offers.iter().all(|it| it.rusos >= 300_000 && it.rusos % COIN == 0), "{offers:?}");
        let car = offers.iter().position(|it| !it.bike).unwrap();
        let before = play.pocket.purse.rusos();
        for count in 1..=CARS {
            assert!(play.deal(Deal::Buy(car)).starts_with("Your "));
            assert_eq!((play.pocket.fleet.len(), play.cars.len()), (count, count));
        }
        assert_eq!(before - play.pocket.purse.rusos(), 3 * offers[car].rusos);
        assert!(play.deal(Deal::Buy(car)).contains("Sell one first"));
        assert_eq!(play.pocket.facts().garage, [CARS, 0]);
        // One of them is lost to the world, and stands there again a moment later.
        let key = play.pocket.fleet[1].key.unwrap();
        play.take_away(key);
        go_on(&mut play, 2.5);
        assert!(play.pocket.fleet[1].key.is_some_and(|it| it != key) && play.cars.len() == CARS);
        // What is kept of it comes back another day.
        let kept = play.pocket.kept();
        assert_eq!(kept.vehicles.len(), CARS);
        let words = serde_json::to_string(&kept).unwrap();
        let again: crate::pocket::Kept = serde_json::from_str(&words).unwrap();
        assert!(again.vehicles.iter().all(|it| it.key.is_none()) && again.vehicles[0].make == kept.vehicles[0].make);
        // Sold for less than it cost.
        let gets = play.pocket.facts().vehicles[0].sells;
        let had = play.pocket.purse.rusos();
        assert!(play.deal(Deal::Sell(0)).starts_with("Sold"));
        assert_eq!((play.pocket.purse.rusos() - had, play.pocket.fleet.len(), play.cars.len()), (gets, 2, 2));
        assert!(gets > 0 && gets < offers[car].rusos);
    }

    #[test]
    fn the_workshop_brings_fills_and_mends_what_is_his() {
        let mut play = on_foot();
        let car = play.pocket.facts().offers.iter().position(|it| !it.bike).unwrap();
        play.deal(Deal::Buy(car));
        let key = play.pocket.fleet[0].key.unwrap();
        assert!(play.deal(Deal::Mend(0)).contains("nothing to mend"));
        let index = play.cars.iter().position(|it| it.key == key).unwrap();
        (play.cars[index].damage.engine, play.cars[index].fuel) = (0.3, 5.0);
        play.park_at(key, vec3(200.0, 0.0, 200.0), 1.0);
        go_on(&mut play, 2.0);
        let facts = play.pocket.facts().vehicles[0].clone();
        assert!(facts.metres > 200.0 && facts.fuel < 0.2 && facts.mends.is_some() && facts.fills.is_some(), "{facts:?}");
        let before = play.pocket.purse.rusos();
        assert!(play.deal(Deal::Tow(0)).starts_with("Your "));
        assert!(play.deal(Deal::Fill(0)).contains("full"));
        assert!(play.deal(Deal::Mend(0)).contains("as good"));
        assert_eq!(before - play.pocket.purse.rusos(), facts.tow + facts.fills.unwrap() + facts.mends.unwrap());
        go_on(&mut play, 1.5);
        let facts = &play.pocket.facts().vehicles[0];
        assert!(facts.metres < 8.0 && facts.fuel > 0.99 && facts.mends.is_none() && facts.fills.is_none(), "{facts:?}");
        // Whoever has no money gets nothing.
        play.pocket.purse = crate::purse::Purse::with(3_000);
        assert!(play.deal(Deal::Tow(0)).starts_with("That costs"));
    }

    #[test]
    fn the_phone_leads_to_his_cars_and_to_what_is_for_sale() {
        let mut play = on_foot();
        play.deal(Deal::Buy(play.pocket.facts().offers.iter().position(|it| !it.bike).unwrap()));
        play.pocket.phone.open(crate::phone::Page::Bengkel);
        assert_eq!(play.pocket.phone.things(play.pocket.facts()), 1 + play.pocket.facts().offers.len());
        // His own one comes first: there he sells it with the last of four buttons.
        play.press_phone(Press::Choose);
        assert_eq!(play.pocket.phone.page(), crate::phone::Page::Vehicle(0));
        (0..3).for_each(|_| _ = play.press_phone(Press::Down));
        play.press_phone(Press::Choose);
        assert!(play.pocket.fleet.is_empty() && play.pocket.phone.page() == crate::phone::Page::Bengkel);
        assert!(play.pocket.facts().answer.starts_with("Sold"));
        // And buys the first one that is for sale.
        play.press_phone(Press::Choose);
        assert_eq!(play.pocket.phone.page(), crate::phone::Page::Offer(0));
        play.press_phone(Press::Choose);
        assert_eq!(play.pocket.fleet.len(), 1);
    }
}
