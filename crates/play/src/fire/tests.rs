use std::sync::Arc;
use std::time::Duration;

use studio_core::{HeightField, Id, Network, Road, RoadKind, RoadPoint, Swell};
use studio_town::Settled;

use super::*;
use crate::car::tests::{Faults, all};
use crate::{Controls, Land, Make, Start};

/// The player in a car of this make beside a street on level ground, and as he looks in the game if
/// the library is there, together with everybody in the streets.
pub(crate) fn world(make: &Make, people: bool) -> Play {
    let points = [(-200.0, -8.0), (200.0, -8.0)].map(|place| RoadPoint { place: place.into(), height: 0.0, bridge: false, tunnel: false });
    let road = Road { id: Id(1), width: 8.0, ..Road::new(RoadKind::Street, points.to_vec()) };
    let land = Land {
        heights: Arc::new(HeightField::level(1024.0, 257)),
        roads: Arc::new(Network::new(&[road], 1024.0)),
        settled: Arc::new(Settled::default()),
        sea: None,
        pools: Vec::new(),
        swell: Swell::default(),
    };
    let mut play = Play::new(land, Start::Riding { eye: vec3(20.0, 1.7, 30.0), forward: Vec3::NEG_Z });
    play.bring(vec![make.clone()]);
    let library = studio_assets::library_folder();
    if let Ok(rigs) = studio_assets::people::open(&library.join("people.pack")) {
        assert!(play.embody(0, rigs[0].rig.clone()));
    }
    if people && let Ok(wardrobe) = studio_assets::crowd::wardrobe(&library.join(studio_assets::crowd::FILE)) {
        play.populate(wardrobe.looks(1));
        play.empty_streets(false, true);
    }
    while play.status().loading {
        play.update(STEP, &Controls::default());
        std::thread::sleep(Duration::from_millis(1));
    }
    run(&mut play, 1.0, |_| ());
    play
}

pub(crate) fn run(play: &mut Play, seconds: f32, mut each: impl FnMut(&Play)) {
    for _ in 0..(seconds / STEP) as usize {
        play.time += STEP;
        play.update(STEP, &Controls::default());
        each(play);
    }
}

/// Lets the car hit a wall at a speed in kilometres an hour, and come to rest.
fn crashes(play: &mut Play, speed: f32) {
    let remove = play.crash_test(speed / 3.6, 0.0, false);
    run(play, 1.5, |_| ());
    remove(play);
}

/// Some makes of all kinds: a car, a truck, one with its engine at the back, and a scooter.
fn some() -> Vec<Make> {
    let named = |it: &Make| ["Stand-in", "Rimba", "Kerbau", "Strega", "Lebah"].iter().any(|name| it.kind.name.ends_with(name));
    all(&[Class::Car, Class::Scooter]).into_iter().filter(named).collect()
}

#[test]
fn neither_bumps_nor_a_single_crash_set_a_car_on_fire() {
    let mut faults = Faults::default();
    for make in some() {
        let name = make.kind.name;
        let mut play = world(&make, false);
        for _ in 0..6 {
            crashes(&mut play, 14.0);
        }
        let Some(car) = play.driving.map(|it| &play.cars[it]) else { continue };
        faults.unless(car.damage.harm < 0.02 && car.damage.hits == 0, || format!("{name}: six bumps did {} harm", car.damage.harm));
        faults.unless(car.smokes().0 == 0.0, || format!("{name} smokes after six bumps"));
        crashes(&mut play, 110.0);
        run(&mut play, 14.0, |play| faults.unless(play.cars[0].fire.stage == Stage::Cold, || format!("{name} burns after one crash")));
        println!("{name}: {:.2} harm after a crash at 110 km/h, smokes {:?}", play.cars[0].damage.harm, play.cars[0].smokes());
    }
}

#[test]
fn a_wrecked_car_smokes_burns_at_its_bonnet_and_a_back_wheel_and_explodes() {
    let mut faults = Faults::default();
    for make in some() {
        let name = make.kind.name;
        let mut play = world(&make, false);
        // Nobody sits in it, so that nothing holds it upright or throws somebody off it.
        play.driving = None;
        play.person.put(vec3(60.0, 0.05, 60.0), 0.0);
        let mut smoked = Vec::new();
        let mut count = 0;
        while play.cars[0].fire.stage == Stage::Cold && count < 12 {
            play.driving = Some(0);
            crashes(&mut play, 70.0);
            play.driving = None;
            count += 1;
            smoked.push(play.cars[0].smokes());
        }
        println!("{name}: burns after {count} crashes at 70 km/h, {smoked:.2?}");
        faults.unless((2..=5).contains(&count), || format!("{name} burns after {count} crashes at 70 km/h"));
        faults.unless(smoked.windows(2).all(|it| it[0].0 <= it[1].0 + 1e-3 && it[0].1 <= it[1].1 + 1e-3), || format!("{name}: its smoke does not get worse: {smoked:?}"));

        // What it does one after the other, and when each place of it begins to burn.
        let (mut stages, mut begun, mut time, mut most) = (Vec::new(), [None; 2], 0.0, [0.0_f32; 2]);
        let kind = make.kind;
        run(&mut play, 24.0, |play| {
            time += STEP;
            let car = &play.cars[0];
            let stage = match car.fire.stage {
                Stage::Cold => "cold",
                Stage::Smoulders { .. } => "smoulders",
                Stage::Burns { .. } => "burns",
                Stage::Burnt { .. } => "burnt",
            };
            if stages.last().is_none_or(|it: &(&str, f32)| it.0 != stage) {
                stages.push((stage, time));
            }
            for it in play.blazes(1.0).flames.iter().filter(|it| it.high > 0.0 && car.fire.burns()) {
                let place = (it.key % 4) as usize;
                begun[place] = begun[place].or(Some(time));
                most[place] = most[place].max(it.high);
                let own = car.now.1.inverse() * (it.place - car.now.0);
                let right = if kind.class == Class::Scooter { own.length() < kind.body.length() } else if place == 0 { own.z > 0.3 * kind.body.z } else { own.x > 0.4 * kind.body.x && own.z < 0.0 };
                faults.unless(right, || format!("{name} burns at {own}"));
            }
        });
        println!("{name}: {stages:.1?}, its bonnet and its wheel from {begun:.1?} on, {most:.2?}");
        let order: Vec<&str> = stages.iter().map(|it| it.0).collect();
        faults.unless(order == ["smoulders", "burns", "burnt"], || format!("{name}: {order:?}"));
        if let ([_, burns, burnt], [Some(bonnet), Some(wheel)]) = (&stages[..], begun) {
            faults.unless((6.0..12.0).contains(&(burnt.1 - burns.1)), || format!("{name} burns for {} s", burnt.1 - burns.1));
            faults.unless(wheel > bonnet + 0.5, || format!("{name}: its wheel burns at {wheel} s, and its bonnet at {bonnet}"));
        }
        let car = &play.cars[0];
        faults.unless(most[0] > 0.9 && most[1] > 0.6, || format!("{name}: its flames only grow to {most:?}"));
        // The wreck: black, without glass, on flat tyres, dead, and nobody gets into it.
        let glass = car.damage.parts.iter().zip(&car.damage.states).filter(|it| it.0.role == Role::Pane);
        faults.unless(glass.clone().all(|it| it.1.broken >= 1.0), || format!("{name} still has glass"));
        faults.unless(car.fire.burnt()[0] == 1.0 && car.damage.engine == 0.0 && car.locked, || format!("{name}: {:?}, engine {}", car.fire, car.damage.engine));
        // Where a wheel has flown off it lies on what held that.
        let low = car.now.0.y - kind.ride();
        let least = if car.damage.lost.contains(&true) { -0.35 } else { -FLAT - 0.06 };
        faults.unless((car.now.1 * Vec3::Y).y < 0.8 || (least..-0.5 * FLAT).contains(&low), || format!("{name} stands {low} m above the road"));
        faults.unless(play.fires.scorches.len() == 1 && play.fires.scorches[0].place.y.abs() < 0.1, || format!("{name}: {:?}", play.fires.scorches));
        run(&mut play, SMOKES, |_| ());
        faults.unless(play.blazes(1.0).flames.is_empty(), || format!("{name} smokes for ever"));
    }
}

#[test]
fn a_car_catches_fire_if_it_stays_on_its_roof() {
    let makes = some();
    let make = makes.iter().find(|it| it.kind.name.ends_with("Rimba")).unwrap_or(&makes[0]);
    let mut play = world(make, false);
    play.turn_over();
    run(&mut play, 5.0, |_| ());
    let up = (play.cars[0].now.1 * Vec3::Y).y;
    assert!(up < -0.5 && play.cars[0].fire.stage == Stage::Cold, "{up} and {:?} after five seconds", play.cars[0].fire.stage);
    run(&mut play, 10.0, |_| ());
    assert!(play.cars[0].fire.burns(), "{:?} after fifteen seconds", play.cars[0].fire.stage);
}

#[test]
fn an_explosion_throws_whoever_sits_in_the_car_or_stands_beside_it() {
    let Some(make) = some().into_iter().find(|it| it.kind.name.ends_with("Rimba")) else { return };
    let mut play = world(&make, true);
    if !play.has_body() || !play.is_populated() {
        return;
    }
    // He does not get out in time.
    play.cars[0].fire = Fire { stage: Stage::Burns { since: 0.0, lasts: 0.3 }, ..Fire::default() };
    run(&mut play, 1.0, |_| ());
    assert!(play.driving.is_none() && play.is_down(), "he still sits there");
    let mut highest = 0.0_f32;
    run(&mut play, 9.0, |play| highest = highest.max(play.falls_at(1.0).map_or(0.0, |it| it.y)));
    assert!(!play.is_down(), "he does not get up again");
    let far = play.person.feet.distance(play.cars[0].now.0);
    println!("he flew {highest:.1} m high, and stands {far:.1} m from it");
    assert!((2.0..16.0).contains(&far), "he stands {far} m from it");

    // He stands beside the next one, two others are close to it, and one is far away.
    let at = vec3(60.0, 0.0, 60.0);
    play.person.put(at + vec3(2.8, 0.05, 0.4), 0.0);
    let index = play.cars.len();
    play.put(0, at, 0.0, [200; 3]);
    let folk = [("bobby", vec2(-2.6, 0.5)), ("tini", vec2(0.4, 5.0)), ("gede", vec2(-16.0, 3.0))];
    for (name, by) in folk {
        assert!(play.poses(name, at.xz() + by, 0.0), "{name} is not there");
    }
    run(&mut play, 0.5, |_| ());
    let before = play.fallen()[3];
    play.cars[index].fire = Fire { stage: Stage::Burns { since: 0.0, lasts: 0.1 }, ..Fire::default() };
    run(&mut play, 0.5, |_| ());
    let [falls, .., hits] = play.fallen();
    println!("{} were hit, {falls} fall, he is down: {}", hits - before, play.is_down());
    assert!(hits - before == 2 && falls == 2, "{} were hit and {falls} fall", hits - before);
    assert!(play.is_down(), "he stands there as if nothing had happened");
}

#[test]
fn people_run_from_a_fire() {
    let make = Make::stand_in();
    let mut play = world(&make, true);
    if !play.is_populated() {
        return;
    }
    let near = |play: &Play, at: Vec3, reach: f32| {
        let all = play.streets.as_ref().map_or_else(Vec::new, |it| it.walking());
        all.iter().filter(|it| !it.lies && it.place.distance(at.xz()) < reach).count()
    };
    let place = play.cars[0].now.0;
    play.driving = None;
    play.person.put(place + vec3(20.0, 0.05, 10.0), 0.0);
    for (name, by) in [("bobby", vec2(-2.8, 0.5)), ("tini", vec2(0.4, 4.5)), ("gede", vec2(4.0, -5.0)), ("komang", vec2(-5.0, -4.0))] {
        assert!(play.poses(name, place.xz() + by, 0.0), "{name} is not there");
    }
    run(&mut play, 0.5, |_| ());
    let before = near(&play, place, 8.0);
    play.cars[0].fire = Fire { stage: Stage::Burns { since: 0.0, lasts: 60.0 }, ..Fire::default() };
    run(&mut play, 6.0, |_| ());
    let mut closest = 0;
    run(&mut play, 14.0, |play| closest = closest.max(near(play, place, 6.5)));
    println!("{before} were within 8 m, and at most {closest} within 6.5 m from 6 s on");
    assert!(before > 0 && closest == 0, "{before} before, {closest} later");
}
