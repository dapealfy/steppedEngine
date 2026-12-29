//! What is his own: up to three cars and one bike. He buys them used with the app of a
//! workshop, Bengkel, which also brings one to where he is, mends it there, fills its tank and
//! takes it back. They stand where he has left them, also when he comes back another day.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Quat, Vec2, Vec3, Vec3Swizzles, vec3};
use rapier3d::prelude::*;
use serde::{Deserialize, Serialize};
use studio_assets::cars::Class;

use crate::land::kind;
use crate::math::{pose, to_physics, way_of};
use crate::phone::{Deal, Offer, Owned};
use crate::purse::{COIN, coins, written};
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
/// How far from him one is put that he has bought or sent for: beside him, further beside him,
/// and ahead of him or behind him, from where the two would touch, in metres.
const BESIDE: [f32; 2] = [1.7, 4.4];
const AHEAD: f32 = 2.6;
/// So much room is left between two of them, in metres.
const GAP: f32 = 0.3;
/// What the workshop says where nothing can stand.
const NO_ROOM: &str = "There is no room for it here. Try it in the street.";

/// Whether two boxes on the ground are closer to each other than they should be: for each its
/// middle, half its width and length, and which way it points.
fn too_close(one: (Vec2, Vec2, f32), other: (Vec2, Vec2, f32)) -> bool {
    let sides = |heading: f32| [way_of(heading + FRAC_PI_2).xz(), way_of(heading).xz()];
    let reach = |(_, half, heading): (Vec2, Vec2, f32), along: Vec2| sides(heading).iter().zip(half.to_array()).map(|(side, half)| half * side.dot(along).abs()).sum::<f32>();
    let apart = other.0 - one.0;
    // They are apart if one can look between them along a side of either.
    !sides(one.2).into_iter().chain(sides(other.2)).any(|along| apart.dot(along).abs() > reach(one, along) + reach(other, along) + GAP)
}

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
        let all = || (0..self.makes.len()).filter(|it| !self.makes[*it].kind.police);
        let mut cars: Vec<usize> = all().filter(|it| self.makes[*it].kind.class == Class::Car).collect();
        cars.sort_by_key(|it| price(self.makes[*it].kind));
        cars.dedup_by_key(|it| price(self.makes[*it].kind));
        let bike = all().find(|it| self.makes[*it].kind.class == Class::Scooter);
        let count = (OFFERS - 1).min(cars.len());
        let spread = (0..count).map(|it| cars[if count > 1 { it * (cars.len() - 1) / (count - 1) } else { 0 }]);
        bike.into_iter().chain(spread).collect()
    }

    /// A place beside him where something with a body of half that size can stand, on the ground
    /// that he stands on and clear of walls, posts and other cars, and which way it points there:
    /// to his right or to his left, or else ahead of him or behind him. Nothing where there is
    /// no room.
    fn beside_him(&self, half: Vec3) -> Option<(Vec3, f32)> {
        let (place, facing, own) = match self.driving {
            Some(index) => (self.cars[index].now.0, self.cars[index].heading(), self.cars[index].kind.body),
            None => (self.person.feet, self.person.facing, vec3(0.3, 0.9, 0.3)),
        };
        let (aside, ahead) = (way_of(facing + FRAC_PI_2), way_of(facing));
        let sides = BESIDE.map(|it| own.x + half.x + it);
        let along = own.z + half.z + AHEAD;
        let spots = [aside * sides[0], -aside * sides[0], ahead * along, -ahead * along, aside * sides[1], -aside * sides[1]];
        let room = Cuboid::new(to_physics(half));
        let turn = Quat::from_rotation_y(PI - facing);
        // The ground and its kerbs are below it on any slope: only what stands on them is in the way.
        let stands = |_: ColliderHandle, it: &Collider| it.user_data != kind::GROUND && it.user_data != kind::KERBS;
        let filter = QueryFilter::default().exclude_sensors().predicate(&stands);
        let queries = self.around.world.query_pipeline_with_filter(filter);
        let free = |by: Vec3| {
            let ground = self.surface_below(place + by + Vec3::Y * 2.5).filter(|it| (it.y - place.y).abs() < 1.5)?;
            let middle = pose(ground + Vec3::Y * (half.y + 0.35), turn);
            // What has only just been put there is not known to the physics yet.
            let taken = self.cars.iter().any(|it| too_close((ground.xz(), half.xz(), facing), (it.now.0.xz(), it.kind.body.xz(), it.heading())));
            (!taken && queries.intersect_shape(middle, &room).next().is_none()).then_some(ground)
        };
        spots.into_iter().find_map(free).map(|it| (it, facing))
    }

    /// The scooter that somebody in the story has given him is his bike from then on, wherever
    /// it stands.
    fn own_scooter(&mut self) {
        let Some(key) = self.story.as_ref().and_then(|it| it.own_scooter()) else { return };
        let Some(car) = self.cars.iter().find(|it| it.key == key) else { return };
        if let Some(known) = self.pocket.fleet.iter_mut().find(|it| it.lent) {
            known.key = Some(key);
        } else if self.garage()[1] < BIKES {
            let ground = car.now.0 - Vec3::Y * (car.kind.ride() + 0.04);
            let own = Vehicle { make: car.kind.name.into(), paint: car.paint, fuel: car.fuel, place: ground.to_array(), heading: car.heading(), engine: 1.0, lent: true, key: Some(key) };
            self.pocket.fleet.push(own);
        }
    }

    /// Everything about them goes on: those that are far away leave the world, and come back to
    /// where they stood once he is close again. The phone gets to know all of it.
    pub(crate) fn tend_fleet(&mut self) {
        self.fleet_rest -= STEP;
        if self.fleet_rest > 0.0 {
            return;
        }
        self.fleet_rest = LOOKS;
        self.own_scooter();
        // While a story goes on, it says where the scooter stands that somebody in it gave him.
        let told = self.story.is_some();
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
                    let near = !(vehicle.lent && told) && place.distance(here) < NEAR && self.around.is_ready(place);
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
                sells: (!it.lent).then(|| kind.map_or(0, |kind| coins(BACK * price(kind) as f32))),
            }
        });
        self.pocket.set_garage(owned.collect(), self.for_sale().into_iter().map(|it| {
            let kind = self.makes[it].kind;
            Offer { name: kind.name.into(), bike: kind.class == Class::Scooter, rusos: price(kind), paint: kind.paints[0] }
        }).collect(), self.garage());
    }

    /// He wants something from the workshop. Returns what it says to that: yes and what it has
    /// done, or no and why.
    pub(crate) fn deal(&mut self, deal: Deal) -> Result<String, String> {
        let answer = self.deal_with(deal);
        self.fleet_rest = 0.0;
        self.tend_fleet();
        answer
    }

    fn deal_with(&mut self, deal: Deal) -> Result<String, String> {
        let rusos = self.pocket.purse.rusos();
        let afford = |costs: i64| if rusos < costs { Err(format!("That costs {}. You have {}.", written(costs), written(rusos))) } else { Ok(()) };
        if let Deal::Buy(which) = deal {
            let make = self.for_sale().get(which).copied().ok_or("That one is gone.")?;
            let kind = self.makes[make].kind;
            let bike = kind.class == Class::Scooter;
            if self.garage()[usize::from(bike)] >= if bike { BIKES } else { CARS } {
                return Err(if bike { "You have a bike already.".into() } else { format!("You have {CARS} cars already. Sell one first.") });
            }
            afford(price(kind))?;
            let (ground, heading) = self.beside_him(kind.body).ok_or(NO_ROOM)?;
            self.pocket.purse.pay(&format!("{}, used", kind.name), price(kind));
            let key = self.put(make, ground, heading, kind.paints[0]);
            let fuel = self.cars.last().map_or(0.0, |it| it.fuel);
            self.pocket.fleet.push(Vehicle { make: kind.name.into(), paint: kind.paints[0], fuel, place: ground.to_array(), heading, engine: 1.0, lent: false, key: Some(key) });
            return Ok(format!("Your {} stands beside you.", kind.name));
        }
        let (Deal::Tow(which) | Deal::Mend(which) | Deal::Fill(which) | Deal::Sell(which) | Deal::Buy(which)) = deal;
        let own = self.pocket.fleet.get(which).cloned().ok_or("That one is gone.")?;
        let driven = self.driving.map(|it| self.cars[it].key);
        let index = own.key.and_then(|key| self.cars.iter().position(|it| it.key == key));
        let facts = self.pocket.facts().vehicles.get(which).cloned();
        match deal {
            Deal::Tow(_) => {
                if own.key.is_some() && own.key == driven {
                    return Err("You are sitting on it.".into());
                }
                afford(TOW)?;
                let half = self.make_of(&own.make).map_or(vec3(0.9, 0.7, 2.2), |it| self.makes[it].kind.body);
                let (ground, heading) = self.beside_him(half).ok_or(NO_ROOM)?;
                match own.key.filter(|_| index.is_some()) {
                    Some(key) => self.park_at(key, ground, heading),
                    None if own.lent && self.story.is_some() => return Err("Bengkel can't find it yet.".into()),
                    None => {
                        let vehicle = &mut self.pocket.fleet[which];
                        (vehicle.place, vehicle.heading) = (ground.to_array(), heading);
                    }
                }
                self.pocket.purse.pay("Bengkel, towing", TOW);
                Ok(format!("Your {} stands beside you.", own.make))
            }
            Deal::Mend(_) => {
                let costs = facts.and_then(|it| it.mends).ok_or("There is nothing to mend.")?;
                afford(costs)?;
                self.pocket.purse.pay("Bengkel, repair", costs);
                if let Some(index) = index {
                    self.cars[index].mend(&mut self.around);
                }
                self.pocket.fleet[which].engine = 1.0;
                Ok(format!("Your {} is as good as it gets.", own.make))
            }
            Deal::Fill(_) => {
                let costs = facts.and_then(|it| it.fills).ok_or("The tank is full.")?;
                afford(costs)?;
                self.pocket.purse.pay("Bengkel, fuel", costs);
                let tank = self.make_of(&own.make).and_then(|it| service::tank(self.makes[it].kind)).unwrap_or(own.fuel);
                self.pocket.fleet[which].fuel = tank;
                if let Some(index) = index {
                    self.cars[index].fuel = tank;
                }
                Ok("The tank is full.".into())
            }
            Deal::Sell(_) => {
                if own.key.is_some() && own.key == driven {
                    return Err("Get out first.".into());
                }
                let gets = facts.and_then(|it| it.sells).ok_or("That one is not yours to sell.")?;
                self.pocket.purse.earn(&format!("{}, sold", own.make), gets);
                self.pocket.fleet.remove(which);
                if let Some(key) = own.key {
                    self.take_away(key);
                }
                Ok(format!("Sold. Bengkel has fetched your {}.", own.make))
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
            assert!(play.deal(Deal::Buy(car)).is_ok_and(|it| it.starts_with("Your ")));
            assert_eq!((play.pocket.fleet.len(), play.cars.len()), (count, count));
        }
        assert_eq!(before - play.pocket.purse.rusos(), 3 * offers[car].rusos);
        assert!(play.deal(Deal::Buy(car)).is_err_and(|it| it.contains("Sell one first")));
        // None of them stands in another one, or in him.
        let places: Vec<Vec3> = play.cars.iter().map(|it| it.now.0).collect();
        let apart = |a: &Vec3, b: &Vec3| a.xz().distance(b.xz());
        assert!(places.iter().enumerate().all(|(at, it)| places[..at].iter().all(|other| apart(it, other) > 1.8) && apart(it, &play.person.feet) > 1.2), "{places:?}");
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
        let gets = play.pocket.facts().vehicles[0].sells.unwrap();
        let had = play.pocket.purse.rusos();
        assert!(play.deal(Deal::Sell(0)).is_ok_and(|it| it.starts_with("Sold")));
        assert_eq!((play.pocket.purse.rusos() - had, play.pocket.fleet.len(), play.cars.len()), (gets, 2, 2));
        assert!(gets > 0 && gets < offers[car].rusos);
    }

    #[test]
    fn the_workshop_brings_fills_and_mends_what_is_his() {
        let mut play = on_foot();
        let car = play.pocket.facts().offers.iter().position(|it| !it.bike).unwrap();
        play.deal(Deal::Buy(car)).unwrap();
        let key = play.pocket.fleet[0].key.unwrap();
        assert!(play.deal(Deal::Mend(0)).is_err_and(|it| it.contains("nothing to mend")));
        let index = play.cars.iter().position(|it| it.key == key).unwrap();
        (play.cars[index].damage.engine, play.cars[index].fuel) = (0.3, 5.0);
        play.park_at(key, vec3(200.0, 0.0, 200.0), 1.0);
        go_on(&mut play, 2.0);
        let facts = play.pocket.facts().vehicles[0].clone();
        assert!(facts.metres > 200.0 && facts.fuel < 0.2 && facts.mends.is_some() && facts.fills.is_some(), "{facts:?}");
        let before = play.pocket.purse.rusos();
        assert!(play.deal(Deal::Tow(0)).is_ok_and(|it| it.starts_with("Your ")));
        assert!(play.deal(Deal::Fill(0)).is_ok_and(|it| it.contains("full")));
        assert!(play.deal(Deal::Mend(0)).is_ok_and(|it| it.contains("as good")));
        assert_eq!(before - play.pocket.purse.rusos(), facts.tow + facts.fills.unwrap() + facts.mends.unwrap());
        go_on(&mut play, 1.5);
        let facts = &play.pocket.facts().vehicles[0];
        assert!(facts.metres < 8.0 && facts.fuel > 0.99 && facts.mends.is_none() && facts.fills.is_none(), "{facts:?}");
        // Whoever has no money gets nothing.
        play.pocket.purse = crate::purse::Purse::with(3_000);
        assert!(play.deal(Deal::Tow(0)).is_err_and(|it| it.starts_with("That costs")));
    }

    #[test]
    fn what_the_workshop_refuses_stays_on_the_page_with_its_reason() {
        let mut play = on_foot();
        play.pocket.purse = crate::purse::Purse::with(268_000);
        go_on(&mut play, 1.1);
        let car = play.pocket.facts().offers.iter().position(|it| !it.bike).unwrap();
        play.pocket.phone.open(crate::phone::Page::Bengkel);
        (0..car).for_each(|_| _ = play.press_phone(Press::Down));
        play.press_phone(Press::Choose);
        assert_eq!(play.pocket.phone.page(), crate::phone::Page::Offer(car));
        play.press_phone(Press::Choose);
        // He still sees the car that he cannot pay for, and why not.
        assert_eq!(play.pocket.phone.page(), crate::phone::Page::Offer(car));
        let facts = play.pocket.facts();
        assert!(facts.refused && facts.answer.starts_with("That costs") && facts.answer.contains("268"), "{}", facts.answer);
        assert!(play.pocket.fleet.is_empty() && play.pocket.purse.rusos() == 268_000);
        // What it said is gone once he looks at something else.
        play.press_phone(Press::Back);
        assert!(play.pocket.facts().answer.is_empty() && !play.pocket.facts().refused);
    }

    #[test]
    fn a_scooter_that_was_given_to_him_can_be_sent_for_but_not_sold() {
        let mut play = on_foot();
        let bike = play.makes.iter().position(|it| it.kind.class == Class::Scooter);
        let Some(bike) = bike else { return };
        // As the story leaves it: his, with the place where it stood, and not in the world yet.
        let (name, paint) = (play.makes[bike].kind.name, [126, 148, 138]);
        play.pocket.fleet.push(Vehicle { make: name.into(), paint, fuel: 2.0, place: [300.0, 0.0, 300.0], heading: 0.0, engine: 1.0, lent: true, key: None });
        go_on(&mut play, 1.2);
        let facts = play.pocket.facts().vehicles[0].clone();
        assert!(facts.bike && facts.sells.is_none() && facts.metres > 300.0, "{facts:?}");
        assert_eq!(play.pocket.facts().garage, [0, 1]);
        assert!(play.deal(Deal::Buy(play.pocket.facts().offers.iter().position(|it| it.bike).unwrap())).is_err_and(|it| it.contains("a bike already")));
        // The page of it has no button to sell it, and the first one brings it.
        play.pocket.phone.open(crate::phone::Page::Bengkel);
        play.press_phone(Press::Choose);
        assert_eq!(play.pocket.phone.things(play.pocket.facts()), crate::phone::DEALS - 1);
        assert!(play.deal(Deal::Sell(0)).is_err());
        play.press_phone(Press::Choose);
        go_on(&mut play, 1.5);
        let facts = play.pocket.facts();
        assert!(!facts.refused && facts.vehicles[0].metres < 8.0, "{} {:?}", facts.answer, facts.vehicles[0]);
        assert_eq!(play.cars.len(), 1);
    }

    #[test]
    fn the_phone_leads_to_his_cars_and_to_what_is_for_sale() {
        let mut play = on_foot();
        play.deal(Deal::Buy(play.pocket.facts().offers.iter().position(|it| !it.bike).unwrap())).unwrap();
        play.pocket.phone.open(crate::phone::Page::Bengkel);
        assert_eq!(play.pocket.phone.things(play.pocket.facts()), 1 + play.pocket.facts().offers.len());
        // His own one comes first: there he sells it with the last of four buttons.
        play.press_phone(Press::Choose);
        assert_eq!(play.pocket.phone.page(), crate::phone::Page::Vehicle(0));
        (0..3).for_each(|_| _ = play.press_phone(Press::Down));
        play.press_phone(Press::Choose);
        assert!(play.pocket.fleet.is_empty() && play.pocket.phone.page() == crate::phone::Page::Bengkel);
        assert!(play.pocket.facts().answer.starts_with("Sold"));
        // And buys the first one that is for sale. The list shows it then, with what was said.
        play.press_phone(Press::Choose);
        assert_eq!(play.pocket.phone.page(), crate::phone::Page::Offer(0));
        play.press_phone(Press::Choose);
        assert_eq!(play.pocket.fleet.len(), 1);
        assert_eq!((play.pocket.phone.page(), play.pocket.phone.cursor), (crate::phone::Page::Bengkel, 0));
        assert!(play.pocket.facts().answer.starts_with("Your ") && !play.pocket.facts().refused);
    }
}
