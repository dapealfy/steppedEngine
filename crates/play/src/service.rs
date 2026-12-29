//! What a car needs besides a driver: fuel in its tank, a gas station to fill it, and somebody
//! who mends it. Only what the player drives burns fuel. At a pump of a gas station it is filled
//! as long as it stands there and he can pay, and whoever holds the handbrake there has it mended.

use glam::{Vec2, Vec3Swizzles};
use studio_assets::cars::Class;
use studio_core::BuildingKind;

use crate::car::Car;
use crate::damage::Damage;
use crate::kinds::Kind;
use crate::purse::{COIN, written};
use crate::{Play, STEP};

/// Litres in the tank of a car and of a scooter, and how many kilometres each gets with that.
const TANKS: [f32; 2] = [40.0, 4.0];
const RANGES: [f32; 2] = [28.0, 22.0];
/// What a litre costs, in rusos, and how many of them a pump gives in a second.
pub const LITRE: i64 = 1_500;
const FLOWS: [f32; 2] = [5.0, 1.0];
/// A car that somebody finds has so much of its tank left, and with less than this share the
/// screen says so.
const FOUND: f32 = 0.7;
const LOW: f32 = 0.12;
/// The lanes beside the pumps of a gas station: how far into its lot they begin and end, in
/// metres. Slower than this, in metres a second, a car stands.
const LANES: [f32; 2] = [1.6, 10.4];
const STANDS: f32 = 0.6;
/// What mending costs at least, and for a car that is a wreck, at a gas station. Somebody who
/// comes to where the car is takes so many times that. Seconds to hold the handbrake for it.
const MENDS: [i64; 2] = [15_000, 180_000];
pub const COMES: f32 = 1.5;
const HOLDS: f32 = 1.2;

/// How many litres the tank of something holds. Boats never run dry.
pub fn tank(kind: &Kind) -> Option<f32> {
    match kind.class {
        Class::Boat | Class::Aircraft => None,
        Class::Scooter => Some(TANKS[1]),
        _ => Some(TANKS[0]),
    }
}

/// What a new or a found one has in its tank.
pub fn found(kind: &Kind) -> f32 {
    tank(kind).map_or(0.0, |it| FOUND * it)
}

/// What it costs to mend something at a gas station, in whole coins, or nothing if nothing is
/// wrong with it. A scooter costs a third of a car.
pub fn mending(car: &Car) -> Option<i64> {
    let dents = car.damage.dents.nodes.iter().filter(|it| it.truncate().length() > 0.02).count() as f32 / car.damage.dents.nodes.len().max(1) as f32;
    let lost = car.damage.states.iter().filter(|it| it.broken > 0.5).count() as f32 / car.damage.states.len().max(1) as f32;
    let worn = (0.5 * (1.0 - car.damage.engine) + 1.6 * dents + lost + car.damage.crushed.iter().sum::<f32>()).clamp(0.0, 1.0);
    if worn < 0.004 {
        return None;
    }
    let whole = MENDS[0] as f32 + (MENDS[1] - MENDS[0]) as f32 * worn;
    let share = if car.kind.class == Class::Scooter { 1.0 / 3.0 } else { 1.0 };
    Some(((whole * share) as i64 / COIN).max(1) * COIN)
}

impl Car {
    /// It is as it was when it was new.
    pub fn mend(&mut self, around: &mut crate::land::Surroundings) {
        self.damage = Damage::none(self.kind, self.damage.parts.clone());
        // Nobody may get into one that burns, and into this one they may again.
        if self.fire.is_lost() {
            (self.fire, self.locked) = (Default::default(), false);
        }
        self.fit_shape(around);
    }
}

/// What goes on at a pump right now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Service {
    /// Rusos for fuel that are not paid yet, and how many he has paid since he stopped here.
    owes: f32,
    pub paid: i64,
    /// Seconds for which he has held the handbrake to have it mended, and since it was.
    held: f32,
    mended: f32,
    /// He stands at a pump.
    pub at_pump: bool,
}

impl Play {
    /// Whether a place is in one of the lanes beside the pumps of a gas station.
    fn pump_at(&self, place: Vec2) -> bool {
        self.around.land.settled.lots.iter().filter(|it| it.kind == BuildingKind::GasStation).any(|lot| {
            let from = place - lot.front;
            let (across, inward) = (from.dot(studio_core::right_of(lot.into)), from.dot(lot.into));
            across.abs() < 0.5 * lot.width && (LANES[0]..LANES[1]).contains(&inward)
        })
    }

    /// What he drives burns fuel, gets some at a pump, and is mended there if he wants that.
    pub(crate) fn tend_tank(&mut self, handbrake: bool) {
        let Some(index) = self.driving else {
            self.service = Service::default();
            return;
        };
        let rusos = self.pocket.purse.rusos();
        let car = &mut self.cars[index];
        let Some(tank) = tank(car.kind) else { return };
        let scooter = usize::from(car.kind.class == Class::Scooter);
        car.fuel = (car.fuel - tank / (1000.0 * RANGES[scooter]) * car.speed.abs() * STEP).max(0.0);
        let stands = car.speed.abs() < STANDS;
        let place = car.now.0.xz();
        let at_pump = stands && self.pump_at(place);
        let service = &mut self.service;
        if !at_pump {
            *service = Service::default();
            return;
        }
        service.at_pump = true;
        service.mended += STEP;
        let car = &mut self.cars[index];
        let litres = (FLOWS[scooter] * STEP).min(tank - car.fuel);
        let costs = litres * LITRE as f32;
        if litres > 0.0 && rusos as f32 >= service.owes + costs + COIN as f32 {
            car.fuel += litres;
            service.owes += costs;
        }
        let full = car.fuel >= tank - 0.01 || litres <= 0.0;
        if service.owes >= COIN as f32 || full && service.owes > 0.0 {
            // Nobody has smaller coins than a thousand: what is left of one is on the house.
            let whole = if full { (service.owes / COIN as f32).ceil() } else { (service.owes / COIN as f32).floor() } as i64 * COIN;
            let whole = whole.min(rusos / COIN * COIN);
            self.pocket.purse.pay("Fuel", whole);
            service.owes = (service.owes - whole as f32).max(0.0);
            service.paid += whole;
            if full {
                service.owes = 0.0;
            }
        }
        // The handbrake, held for a moment, has everything put right.
        let costs = mending(&self.cars[index]);
        service.held = if handbrake && costs.is_some() { service.held + STEP } else { 0.0 };
        if let Some(costs) = costs.filter(|it| service.held >= HOLDS && self.pocket.purse.has(*it)) {
            self.pocket.purse.pay("Repair, gas station", costs);
            self.cars[index].mend(&mut self.around);
            self.service.held = 0.0;
            self.service.mended = 0.0;
        }
    }

    /// A hint about the tank and the pump, if there is something to say, and how much of it is seen.
    /// The keys in it stand in brackets.
    pub fn service_line(&self) -> Option<(String, f32)> {
        let car = &self.cars[self.driving?];
        let tank = tank(car.kind)?;
        let litres = |it: f32| format!("{it:.0} of {tank:.0} litres");
        if self.service.at_pump {
            let rusos = self.pocket.purse.rusos();
            let mut words = if car.fuel >= tank - 0.01 {
                format!("The tank is full: {}.", litres(car.fuel))
            } else if rusos < 2 * COIN {
                format!("{}. You have no money for more.", litres(car.fuel))
            } else {
                format!("Filling up: {}, {} so far.", litres(car.fuel), written(self.service.paid))
            };
            if self.service.mended < 4.0 && mending(car).is_none() {
                words += " It is mended.";
            } else if let Some(costs) = mending(car) {
                let lacks = if self.pocket.purse.has(costs) { "" } else { " You don't have that." };
                words += &format!(" Hold [Space] to have it mended for {}.{lacks}", written(costs));
            }
            return Some((words, 1.0));
        }
        (car.fuel <= 0.0).then(|| ("The tank is empty. Bengkel on your phone brings fuel.".into(), 1.0))
    }

    /// The same for a tank that is nearly empty, which is less urgent than whatever else is said there.
    pub fn low_fuel_line(&self) -> Option<(String, f32)> {
        let car = &self.cars[self.driving?];
        let tank = tank(car.kind)?;
        (car.fuel > 0.0 && car.fuel < LOW * tank).then(|| (format!("Fuel is low: {:.0} of {tank:.0} litres.", car.fuel), 1.0))
    }

    /// How full the tank of what he drives is, from 0 to 1.
    pub fn fuel(&self) -> Option<f32> {
        let car = &self.cars[self.driving?];
        Some(car.fuel / tank(car.kind)?)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::{Vec3, vec2, vec3};
    use studio_core::{Building, HeightField, Network, Scene, Swell};
    use studio_town::Settled;

    use super::*;
    use crate::{Controls, Land, Start};

    /// Somebody in a car in a lane of a gas station, or so far beside its lot.
    fn at_station(aside: f32) -> Play {
        let mut scene = Scene::new(1024.0);
        scene.buildings.push(Building::new(BuildingKind::GasStation, vec2(40.0, -30.0), 0.0, 1));
        let heights = Arc::new(HeightField::level(1024.0, 129));
        let roads = Arc::new(Network::default());
        let settled = Arc::new(Settled::new(&scene, &roads, &heights, &[]));
        let lot = *settled.lots.iter().find(|it| it.kind == BuildingKind::GasStation).expect("it stands there");
        let land = Land { heights, roads, settled, sea: None, pools: Vec::new(), swell: Swell::default() };
        // Between the kerb of the street and the first island.
        let place = lot.front + lot.into * 6.0 + studio_core::right_of(lot.into) * (0.5 * lot.width - 1.6 + aside);
        let ahead = vec3(lot.into.x, 0.0, lot.into.y);
        let mut play = Play::new(land, Start::Riding { eye: vec3(place.x, 1.7, place.y), forward: ahead });
        // The ground is made beside all of this.
        for _ in 0..400 {
            go_on(&mut play, 0.1, Controls::default());
            if play.driving.is_some() && play.cars[0].speed.abs() < 0.1 && play.time > 3.0 {
                return play;
            }
        }
        panic!("he never sat in a car");
    }

    fn go_on(play: &mut Play, seconds: f32, controls: Controls) {
        for _ in 0..(seconds / STEP) as usize {
            play.time += STEP;
            play.update(STEP, &controls);
            std::thread::sleep(std::time::Duration::from_micros(200));
        }
    }

    #[test]
    fn a_pump_fills_the_tank_of_whoever_stands_there_and_can_pay() {
        let mut play = at_station(0.0);
        let (before, tank) = (play.pocket.purse.rusos(), tank(play.cars[0].kind).unwrap());
        play.cars[0].fuel = 10.0;
        go_on(&mut play, 1.0, Controls::default());
        assert!(play.service.at_pump && play.cars[0].fuel > 13.0, "{} litres", play.cars[0].fuel);
        assert!(play.service_line().is_some_and(|it| it.0.starts_with("Filling up")));
        go_on(&mut play, 8.0, Controls::default());
        assert!((play.cars[0].fuel - tank).abs() < 0.02);
        // Thirty litres, in whole coins.
        let paid = before - play.pocket.purse.rusos();
        assert!((30 * LITRE..=30 * LITRE + 2 * COIN).contains(&paid) && paid % COIN == 0, "{paid}");
        assert!(play.service_line().is_some_and(|it| it.0.starts_with("The tank is full")));
        go_on(&mut play, 2.0, Controls::default());
        assert_eq!(before - play.pocket.purse.rusos(), paid, "a full tank costs nothing more");

        // Whoever has nothing gets nothing, and beside the station there is no pump.
        let mut play = at_station(0.0);
        play.pocket.purse = crate::purse::Purse::with(1_000);
        play.cars[0].fuel = 10.0;
        go_on(&mut play, 2.0, Controls::default());
        assert!(play.cars[0].fuel < 10.5 && play.pocket.purse.rusos() == 1_000);
        let mut play = at_station(30.0);
        play.cars[0].fuel = 10.0;
        go_on(&mut play, 2.0, Controls::default());
        assert!(!play.service.at_pump && play.cars[0].fuel <= 10.0 && play.service_line().is_none());
    }

    #[test]
    fn driving_burns_fuel_and_an_empty_tank_goes_nowhere() {
        let mut play = at_station(30.0);
        let full = play.cars[0].fuel;
        go_on(&mut play, 6.0, Controls { go: vec2(0.0, 1.0), ..Controls::default() });
        let (burnt, speed) = (full - play.cars[0].fuel, play.cars[0].speed);
        assert!(speed > 5.0 && burnt > 0.01 && burnt < 0.3, "{burnt} litres at {speed} m/s");
        play.cars[0].fuel = 0.3;
        go_on(&mut play, 1.0, Controls { go: vec2(0.0, 1.0), ..Controls::default() });
        assert!(play.low_fuel_line().is_some());
        play.cars[0].fuel = 0.0;
        go_on(&mut play, 25.0, Controls { go: vec2(0.0, 1.0), ..Controls::default() });
        assert!(play.cars[0].speed.abs() < 1.0, "it rolls out: {} m/s", play.cars[0].speed);
        assert!(play.service_line().is_some_and(|it| it.0.starts_with("The tank is empty")));
    }

    #[test]
    fn the_handbrake_at_a_pump_has_a_car_mended() {
        let mut play = at_station(0.0);
        assert_eq!(mending(&play.cars[0]), None);
        play.cars[0].damage.engine = 0.2;
        let costs = mending(&play.cars[0]).unwrap();
        assert!(costs > MENDS[0] && costs < MENDS[1] && costs % COIN == 0, "{costs}");
        let before = play.pocket.purse.rusos();
        go_on(&mut play, 0.5, Controls { space: true, ..Controls::default() });
        assert_eq!(play.cars[0].damage.engine, 0.2, "not at once");
        assert!(play.service_line().is_some_and(|it| it.0.contains("Hold [Space]")));
        go_on(&mut play, 1.5, Controls { space: true, ..Controls::default() });
        assert_eq!(play.cars[0].damage.engine, 1.0);
        // The pump went on filling meanwhile, a coin at a time.
        let fuel = before - play.pocket.purse.rusos() - costs;
        assert!((0..=10 * COIN).contains(&fuel) && fuel % COIN == 0, "{fuel}");
        assert!(play.service_line().is_some_and(|it| it.0.contains("It is mended")));
        let _ = Vec3::ZERO;
    }
}
