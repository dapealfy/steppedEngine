//! Codes for whoever wants it the short way: a vehicle, money, and a few things more. The app has a
//! field to type them into, and some of its own for the weather.

use crate::arms::Arm;
use crate::purse::COIN;
use crate::{Class, PI, Play, Vec3, service, way_of};

/// What a code does. It tells what has come of that, or nothing if one sees it anyway.
type Does = fn(&mut Play) -> Option<&'static str>;

/// All of them, as they are written. Large and small letters are the same.
pub const CODES: [(&str, Does); 11] = [
    ("spawnVehicle", Play::spawn_vehicle),
    ("gimmeMoney", |play| play.gives(50 * COIN)),
    ("gimmeMillion", |play| play.gives(1_000 * COIN)),
    ("gimmeRod", Play::give_rod),
    ("gimmeGuns", Play::give_guns),
    ("fixVehicle", Play::fix_vehicle),
    ("callPolice", Play::call_police),
    ("losePolice", Play::lose_police),
    ("raceDenpura", |play| play.goes_racing(0)),
    ("raceCanggala", |play| play.goes_racing(1)),
    ("raceNusaTiga", |play| play.goes_racing(2)),
];

/// From so close, in metres, what stands beside him is repaired.
const REACH: f32 = 6.0;

/// Whether somebody has typed that code.
pub fn is(typed: &str, code: &str) -> bool {
    typed.split_whitespace().collect::<String>().eq_ignore_ascii_case(code)
}

impl Play {
    /// Does what somebody has typed, and tells what there is to say about it.
    pub fn cheat(&mut self, typed: &str) -> Option<String> {
        match CODES.iter().find(|it| is(typed, it.0)) {
            Some((_, does)) => does(self).map(str::to_owned),
            None => Some(format!("There is no code “{}”.", typed.trim())),
        }
    }

    /// Puts the next car in front of him, or the next boat where there is water.
    fn spawn_vehicle(&mut self) -> Option<&'static str> {
        if self.driving.is_some() || self.boarding.is_some() || self.is_aboard() || self.is_down() {
            return Some("You have to be on your feet for that.");
        }
        let across = (self.person.facing + 0.5 * PI).rem_euclid(2.0 * PI);
        let place = self.person.feet + way_of(self.person.facing) * 4.5 + Vec3::Y * 2.5;
        let boats = self.makes.iter().any(|it| it.kind.class == Class::Boat);
        if let Some(level) = self.water_ahead().filter(|_| boats) {
            self.add_boat(level, across);
        } else if let Some(ground) = self.surface_below(place) {
            self.add_car(ground, across);
        }
        None
    }

    fn gives(&mut self, rusos: i64) -> Option<&'static str> {
        self.earns("Cheat code", rusos);
        None
    }

    fn give_rod(&mut self) -> Option<&'static str> {
        self.pocket.tackle.rod = true;
        Some("The rod is yours.")
    }

    /// Everything that the dealer has, with as many rounds as he can carry.
    fn give_guns(&mut self) -> Option<&'static str> {
        for arm in Arm::ALL {
            self.pocket.arsenal.takes(arm);
            self.pocket.arsenal.adds(arm, arm.facts().most);
        }
        Some("Hold [Tab] to take one of them in your hand.")
    }

    /// What he drives, or else what stands closest to him, is as good as new.
    fn fix_vehicle(&mut self) -> Option<&'static str> {
        let near = self.cars.iter().map(|it| it.now.0.distance(self.person.feet)).enumerate().filter(|it| it.1 < REACH);
        let closest = near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|it| it.0);
        let Some(index) = self.driving.or(closest) else { return Some("There is no vehicle close to you.") };
        let car = &mut self.cars[index];
        car.mend(&mut self.around);
        car.fuel = service::tank(car.kind).unwrap_or(car.fuel);
        Some("It is as good as new, and its tank is full.")
    }

    fn call_police(&mut self) -> Option<&'static str> {
        self.alert_police();
        None
    }

    fn lose_police(&mut self) -> Option<&'static str> {
        self.lose_the_police();
        Some("The police are not looking for you any more.")
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::vec3;
    use studio_core::{HeightField, Network, Swell};
    use studio_town::Settled;

    use super::*;
    use crate::{Controls, Land, STEP, Start};

    /// Somebody on foot on level ground.
    fn somebody() -> Play {
        let land = Land {
            heights: Arc::new(HeightField::level(1024.0, 129)),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: None,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let mut play = Play::new(land, Start::Looking { eye: vec3(0.0, 1.7, 0.0), forward: vec3(0.0, -0.4, -1.0).normalize() });
        while play.status().loading {
            play.update(STEP, &Controls::default());
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        play
    }

    #[test]
    fn a_vehicle_comes_down_in_front_of_whoever_is_on_his_feet() {
        let mut play = somebody();
        let before = play.cars.len();
        assert_eq!(play.cheat(" spawnvehicle "), None);
        assert_eq!(play.cars.len(), before + 1);
        let there = play.cars[before].now.0 - play.feet();
        assert!((3.5..5.5).contains(&there.length()) && there.dot(way_of(play.person.facing)) > 3.0, "{there}");
        play.driving = Some(before);
        assert!(play.cheat("spawnVehicle").is_some_and(|it| it.contains("on your feet")));
        assert_eq!(play.cars.len(), before + 1);
    }

    #[test]
    fn money_and_a_rod_come_out_of_nothing() {
        let mut play = somebody();
        let before = play.pocket.purse.rusos();
        assert_eq!(play.cheat("gimmeMoney"), None);
        assert_eq!(play.pocket.purse.rusos() - before, 50_000);
        assert_eq!(play.cheat("GIMMEMILLION"), None);
        assert_eq!(play.pocket.purse.rusos() - before, 1_050_000);
        assert!(!play.pocket.tackle.rod && play.cheat("gimmeRod").is_some() && play.pocket.tackle.rod);
        assert_eq!(play.cheat("gimmeMony").as_deref(), Some("There is no code “gimmeMony”."));
        assert_eq!(play.pocket.purse.rusos() - before, 1_050_000);
    }

    #[test]
    fn what_stands_beside_him_is_as_good_as_new() {
        let mut play = somebody();
        play.cars.clear();
        assert_eq!(play.cheat("fixVehicle").as_deref(), Some("There is no vehicle close to you."));
        play.cheat("spawnVehicle");
        (play.cars[0].damage.engine, play.cars[0].fuel) = (0.2, 0.0);
        play.cheat("fixVehicle");
        assert!(service::mending(&play.cars[0]).is_none() && play.cars[0].fuel > 1.0);
    }
}
