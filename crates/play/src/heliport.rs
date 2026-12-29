//! The helicopters of Langit Heli Tours. They stand on their pads at the airport, and whoever works
//! there never locks them.

use glam::{Vec3, vec3};
use studio_assets::cars::Class;
use studio_core::BuildingKind;
use studio_town::heliport::pads;

use crate::crowd::visible;
use crate::math::heading_of;
use crate::parked::Spot;
use crate::{Play, STEP};

/// What they are called.
const MAKE: &str = "Falkstad Elang Wisata";
/// They are there once the player is this close, and gone beyond the second distance.
const THERE: [f32; 2] = [620.0, 780.0];
/// Closer than this none appears where somebody could see it.
const SEEN: f32 = 420.0;
/// None appears where something else stands that is closer than this.
const ROOM: f32 = 8.0;
/// Seconds from one look around to the next.
const LOOK: f32 = 0.5;
/// For so many seconds in the air he is told how one flies.
const TOLD: f32 = 10.0;

#[derive(Default)]
pub struct Heliport {
    /// What there is on each of the pads.
    spots: [Spot; 3],
    rest: f32,
    begun: bool,
    /// For how many seconds he has flown.
    flown: f32,
}

impl Play {
    /// How one flies, until he has done that for a while.
    pub fn flight_line(&self) -> Option<(String, f32)> {
        let car = &self.cars[self.driving?];
        let told = car.kind.class != Class::Aircraft || self.heliport.flown > TOLD || car.damage.has_lost_rotor();
        (!told).then(|| ("Hold [Space|RT] to go up, [Shift|LT] to go down. Fly with [W|Left stick] [A|] [S|] [D|].".into(), 1.0))
    }

    /// Lets them come and go with the player.
    pub(crate) fn tend_heliport(&mut self) {
        if self.driving.is_some_and(|it| self.cars[it].is_airborne()) {
            self.heliport.flown += STEP;
        }
        self.heliport.rest -= STEP;
        if self.heliport.rest > 0.0 {
            return;
        }
        self.heliport.rest = LOOK;
        let Some(make) = self.makes.iter().position(|it| it.kind.name == MAKE) else { return };
        let Some(pads) = self.around.land.settled.lots.iter().find(|it| it.kind == BuildingKind::Airport).map(pads) else { return };
        let middle = self.focus().0;
        let begun = std::mem::replace(&mut self.heliport.begun, true);
        for (index, (place, nose)) in pads.into_iter().enumerate() {
            self.heliport.spots[index] = self.looks_after(self.heliport.spots[index], place, THERE[1]);
            if self.heliport.spots[index] != Spot::New {
                continue;
            }
            let far = place.distance(middle);
            let taken = self.cars.iter().any(|it| it.now.0.distance(place) < ROOM);
            if far > THERE[0] || taken || begun && far < SEEN && visible(&self.around, &self.view(), place + Vec3::Y) {
                continue;
            }
            // It hangs there until there is something below it: `hold_up`.
            let paint = self.makes[make].kind.paints[index % self.makes[make].kind.paints.len()];
            let key = self.put(make, place + Vec3::Y * 0.02, heading_of(vec3(nose.x, 0.0, nose.y)), paint);
            self.heliport.spots[index] = Spot::Holds(key);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Arc;

    use glam::{Vec2, vec2};
    use studio_core::{Building, HeightField, Network, Scene, Swell};
    use studio_town::Settled;

    use super::*;
    use crate::car::tests::{Faults, all};
    use crate::follow::View;
    use crate::{Controls, Land, Start};

    /// He stands at the airport, a few steps from the first helicopter, on level ground.
    pub(crate) fn at_the_airport() -> Option<Play> {
        let make = all(&[Class::Aircraft]).into_iter().find(|it| it.kind.name == MAKE)?;
        let people = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")).ok()?;
        let mut scene = Scene::new(2048.0);
        scene.buildings.push(Building::new(BuildingKind::Airport, Vec2::ZERO, 0.0, 1));
        let heights = Arc::new(HeightField::level(2048.0, 257));
        let roads = Arc::new(Network::default());
        let settled = Arc::new(Settled::new(&scene, &roads, &heights, &[]));
        let (place, nose) = pads(settled.lots.iter().find(|it| it.kind == BuildingKind::Airport)?)[0];
        let nose = vec3(nose.x, 0.0, nose.y);
        // Its right side is that of the pilot.
        let feet = place + nose.cross(Vec3::Y) * 5.0 + nose * 3.0;
        let land = Land { heights, roads, settled, sea: None, pools: Vec::new(), swell: Swell::default() };
        let mut play = Play::new(land, Start::Standing { feet, facing: heading_of(place - feet) });
        play.bring(vec![make]);
        assert!(play.embody(0, people.into_iter().next()?.rig));
        for _ in 0..8000 {
            play.update(STEP, &Controls::default());
            if !play.status().loading && play.person.grounded {
                break;
            }
            std::thread::sleep(std::time::Duration::from_micros(300));
        }
        Some(play)
    }

    fn goes(play: &mut Play, seconds: f32, controls: Controls) {
        // A key is pressed once, however long it is held.
        let held = Controls { enter: false, jump: false, ..controls };
        for step in 0..(seconds / STEP) as usize {
            play.update(STEP, if step == 0 { &controls } else { &held });
        }
    }

    fn own(play: &Play) -> &crate::car::Car {
        play.cars.iter().min_by(|a, b| a.now.0.distance(play.focus().0).total_cmp(&b.now.0.distance(play.focus().0))).unwrap()
    }

    #[test]
    fn he_steals_one_flies_away_and_gets_out_somewhere_else() {
        let Some(mut play) = at_the_airport() else { return };
        let mut faults = Faults::default();
        goes(&mut play, 2.0, Controls::default());
        println!("{} helicopters stand there, he is at {:.1}, the closest one at {:.1}", play.cars.len(), play.person.feet, own(&play).now.0);
        faults.unless(play.cars.len() == 3, || format!("{} helicopters stand there", play.cars.len()));
        for car in &play.cars {
            let up = (car.now.1 * Vec3::Y).y;
            faults.unless(car.flight.stands && up > 0.999 && car.damage.engine >= 1.0, || format!("one stands at {} like that: {:?}", car.now.0, car.flight));
        }

        // He gets in.
        let mut took = 0.0;
        goes(&mut play, STEP, Controls { enter: true, ..Controls::default() });
        while play.driving.is_none() && took < 12.0 {
            goes(&mut play, STEP, Controls::default());
            took += STEP;
        }
        println!("he sits in it after {took:.1} s, told {:?}", play.flight_line().map(|it| it.0));
        assert!(play.driving.is_some(), "he does not get in, and is at {}", play.person.feet);
        faults.unless(took < 8.0, || format!("he takes {took} s to get in"));
        faults.unless(play.flight_line().is_some(), || "nobody tells him how one flies".into());
        let from = own(&play).now.0;

        // Up and away, over whatever stands there.
        goes(&mut play, 7.5, Controls { space: true, ..Controls::default() });
        let high = own(&play).flight.high;
        goes(&mut play, 14.0, Controls { go: vec2(0.0, 1.0), ..Controls::default() });
        let (car, wanted) = (own(&play), play.wanted());
        let far = (car.now.0 - from).with_y(0.0).length();
        println!("after 7.5 s it is {high:.1} m high, 14 s later {far:.0} m away at {:.0} m/s, engine {:.2}, wanted {:?}", car.speed, car.damage.engine, wanted.map(|it| (it.level, it.seen)));
        faults.unless(high > 12.0 && far > 380.0 && car.damage.engine >= 1.0, || format!("it does not get away: {high} m high, {far} m away"));
        faults.unless(play.flight_line().is_none(), || "he is still told how one flies".into());
        let View { eye, .. } = play.view();
        println!("the camera is {:.1} m from it", eye.distance(own(&play).now.0));

        // Down again, and out of it.
        goes(&mut play, 11.0, Controls::default());
        let mut took = 0.0;
        while !own(&play).flight.stands && took < 40.0 {
            goes(&mut play, STEP, Controls { run: true, ..Controls::default() });
            took += STEP;
        }
        goes(&mut play, 1.0, Controls::default());
        println!("it stands after {took:.1} s, engine {:.2}, on what is {:.1} m high", own(&play).damage.engine, own(&play).now.0.y);
        let key = own(&play).key;
        goes(&mut play, STEP, Controls { enter: true, ..Controls::default() });
        let mut took = 0.0;
        while play.driving.is_some() && took < 8.0 {
            goes(&mut play, STEP, Controls::default());
            took += STEP;
        }
        let car = play.cars.iter().find(|it| it.key == key).unwrap();
        println!("he stands beside it after {took:.1} s, {:.1} m from its middle, health {:.2?}", play.person.feet.distance(car.now.0), play.health());
        faults.unless(play.driving.is_none() && (1.0..4.0).contains(&play.person.feet.distance(car.now.0)), || format!("he does not get out, and is at {}", play.person.feet));
        faults.unless(play.health().is_none_or(|it| it >= 1.0), || "it hurts him".into());
        goes(&mut play, 14.0, Controls::default());
        let car = play.cars.iter().find(|it| it.key == key).unwrap();
        faults.unless(car.flight.stands && car.flight.spins == 0.0, || format!("it does not stand still behind him: {:?}", car.flight));
        // The pad stays empty, and those on the other two have gone while he was away.
        faults.unless(play.heliport.spots[0] == Spot::Taken && play.cars.len() == 1, || format!("{} others are there: {:?}", play.cars.len() - 1, play.heliport.spots));
    }
}
