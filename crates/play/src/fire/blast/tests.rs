use super::*;
use crate::Make;
use crate::fire::tests::{run, world};
use crate::traffic::trial::tests::riders;

/// Lets a car explode in a moment.
fn light(play: &mut Play, index: usize) {
    play.cars[index].fire = Fire { stage: Stage::Burns { since: 0.0, lasts: 0.1 }, ..Fire::default() };
}

#[test]
fn whatever_stands_right_beside_it_explodes_a_moment_later() {
    let make = Make::stand_in();
    let mut play = world(&make, false);
    play.driving = None;
    play.person.put(vec3(60.0, 0.05, 90.0), 0.0);
    let at = play.cars[0].now.0.with_y(0.0);
    // One car stands by itself, the others in a row, side by side.
    play.put(0, at - Vec3::X * 6.2, 0.0, [200; 3]);
    for index in 1..9 {
        play.put(0, at + Vec3::X * 2.7 * index as f32, 0.0, [200; 3]);
    }
    run(&mut play, 1.0, |_| ());
    light(&mut play, 0);
    let mut times = Vec::new();
    run(&mut play, 6.0, |play| {
        let burnt = play.cars.iter().filter(|it| it.fire.is_burnt()).count();
        if burnt > times.len() {
            times.push(play.time);
        }
    });
    let apart: Vec<f32> = times.windows(2).map(|it| it[1] - it[0]).collect();
    println!("{} explode, {apart:.2?} s after each other", times.len());
    assert_eq!(times.len(), 1 + LINKS as usize, "{apart:?}");
    assert!(apart.iter().all(|it| (0.0..0.36).contains(it)), "{apart:?}");
    let deep = |car: &Car| car.damage.dents.nodes.iter().map(|it| it.truncate().length()).fold(0.0, f32::max);
    assert!(deep(&play.cars[7]) > 0.03, "the next one is only {} m deep", deep(&play.cars[7]));
    assert!(matches!(play.cars[7].fire.stage, Stage::Smoulders { .. } | Stage::Burns { .. }), "{:?}", play.cars[7].fire.stage);
    // It explodes later on, after it has burnt. The one by itself never does.
    run(&mut play, 20.0, |_| ());
    assert!(play.cars[7].fire.is_burnt(), "{:?}", play.cars[7].fire.stage);
    assert!(play.cars[1].fire.stage == Stage::Cold && play.cars[1].damage.harm <= SPARED, "{:?}", play.cars[1].fire);
}

#[test]
fn riders_are_thrown_off_and_drivers_race_away() {
    let Some(mut play) = riders(true) else { return };
    let own = play.driving.expect("he rides something");
    assert!(play.cars[own].kind.class == Class::Scooter);
    let (key, name) = (play.passes("Lebah").expect("somebody rides a scooter"), "Lebah");
    let (place, turn, _) = play.find(key).expect("it is there");
    // A parked car beside the road where they are, and he on his scooter a little further on.
    let beside = |metres: Vec3| place.with_y(0.0) + turn * metres;
    let index = play.cars.len();
    play.put(1, beside(vec3(4.5, 0.0, 4.0)), 0.0, [200; 3]);
    let body = play.cars[own].body;
    play.around.world.bodies[body].set_position(pose(beside(vec3(9.5, 0.6, 5.0)), turn), true);
    run(&mut play, 0.2, |_| ());
    let seated = play.streets.as_ref().unwrap().whereabouts(key).map(|it| it.0);
    assert_eq!(seated, Some("sits"), "nobody rides the {name}");
    let away = |play: &Play, key: u32| play.find(key).map(|it| it.0.distance(place));
    let near: Vec<u32> = play.near_traffic(place, 26.0).into_iter().filter(|it| *it != key).collect();
    let near: Vec<(u32, f32)> = near.into_iter().filter_map(|it| Some((it, away(&play, it)?))).collect();
    light(&mut play, index);
    let (mut seen, mut highest) = (Vec::new(), 0.0_f32);
    run(&mut play, 3.0, |play| {
        let Some((what, bones)) = play.streets.as_ref().unwrap().whereabouts(key) else { return };
        if seen.last() != Some(&what) {
            seen.push(what);
        }
        highest = highest.max(bones[0].place.y);
    });
    let up = play.cars.iter().find(|it| it.key == key).map(|it| (it.now.1 * Vec3::Y).y);
    println!("they {seen:?}, {highest:.1} m high, the scooter's up {up:.2?}; he is down: {}; {} others are near", play.is_down(), near.len());
    assert!(seen.contains(&"falls") && (1.2..3.2).contains(&highest), "they {seen:?}, {highest} m high");
    assert!(up.is_some_and(|it| it < 0.6), "the scooter still stands: {up:?}");
    assert!(play.is_down() && play.driving.is_none(), "he still rides");
    // Nobody else stays there, in what they drive or without it.
    run(&mut play, 6.0, |_| ());
    for (key, was) in near {
        let what = play.streets.as_ref().unwrap().whereabouts(key).map(|it| it.0);
        let now = away(&play, key);
        println!("{key} was {was:.0} m away, is {now:.0?} m away after nine seconds, and whoever drove it {what:?}");
        assert!(what != Some("sits") || now.is_none_or(|it| it > was + 10.0), "from {was} to {now:?} m away, and they {what:?}");
    }
}
