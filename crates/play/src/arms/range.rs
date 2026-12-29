//! The shooting range: what his weapons do to people and cars in the streets around a block, on level ground.

use std::f32::consts::TAU;

use glam::{Quat, Vec3, vec2, vec3};

use super::shot::Struck;
use super::{Arm, Class};
use crate::crowd::Limb;
use crate::ride::tests::block;
use crate::{Controls, Play, STEP};

const PISTOLS: [Arm; 3] = [Arm::Kancil, Arm::Cakar, Arm::Badak];

/// Goes on for so many seconds, or until something is so.
fn until(play: &mut Play, seconds: f32, there: impl Fn(&Play) -> bool) -> Option<f32> {
    (0..(seconds / STEP) as usize).find_map(|step| {
        play.time += STEP;
        play.update(STEP, &Controls::default());
        there(play).then_some(step as f32 * STEP)
    })
}

/// A muzzle that is so far away from there and has nothing in between, and what it meets there.
fn clear(play: &Play, at: Vec3, far: f32, meets: impl Fn(Struck, Option<(u32, Limb)>) -> bool) -> Option<Vec3> {
    (0..64).find_map(|it| {
        let turn = it as f32 * TAU / 64.0;
        let from = (at + far * vec3(turn.sin(), 0.0, turn.cos())).with_y(1.45);
        let hit = play.strikes(from, (at - from).normalize(), 200.0)?;
        meets(hit.what, hit.behind).then_some(from)
    })
}

/// The heads of those who stand in the streets, or sit at the wheel of a car, by their numbers.
fn heads(play: &Play, seated: bool) -> Vec<(u32, Vec3)> {
    let all = play.streets.as_ref().map_or_else(Vec::new, |it| it.skulls(seated));
    let narrow: Vec<u32> = play.rolling().iter().filter(|it| it.half.x < 0.6).map(|it| it.key).collect();
    all.into_iter().filter(|it| !seated || !narrow.contains(&it.0)).collect()
}

/// Somebody who stands so far away from there, so many radians beside the way that he looks, and looks somewhere.
fn somebody(play: &mut Play, from: Vec3, far: f32, beside: f32) -> u32 {
    // Nobody is there for long whom he does not see.
    let place = from + Quat::from_rotation_y(beside) * crate::math::way_of(play.view().heading) * far;
    let number = play.streets.as_mut().and_then(|it| it.stands(&play.around, vec2(place.x, place.z), 9.0 * beside));
    until(play, 0.4, |_| false);
    number.expect("nobody wants to stand there")
}

#[test]
fn one_shot_in_the_head_kills_at_once_and_from_afar() {
    let Some(mut play) = block() else { return };
    let from = play.person.feet + Vec3::Y * 1.45;
    for (index, (arm, far)) in PISTOLS.into_iter().flat_map(|arm| [4.0, 14.0, 38.0].map(|far| (arm, far))).enumerate() {
        let number = somebody(&mut play, from, far, 0.09 * index as f32 - 0.36);
        let height = |play: &Play| heads(play, false).into_iter().find(|it| it.0 == number).map(|it| it.1);
        // A car may drive by between them.
        let free = |play: &Play| {
            let hit = height(play).and_then(|head| play.strikes(from, (head - from).normalize(), 200.0));
            matches!(hit.map(|it| it.what), Some(Struck::Somebody(who, Limb::Head)) if who == number)
        };
        assert!(until(&mut play, 20.0, free).is_some(), "something is in the way {far} m away");
        let head = height(&play).expect("they are gone");
        assert!(play.shoots(arm, from, head, 0.0), "{arm:?} misses them from {far} m away");
        assert!(play.streets.as_ref().is_some_and(|it| it.is_over(number)), "{arm:?} does not kill from {far} m away");
        // They fall at once, and lie there.
        let falls = until(&mut play, 2.5, |play| height(play).is_none_or(|it| it.y < 0.45));
        println!("{arm:?} from {far} m: down after {falls:.2?} s");
        assert!(falls.is_some_and(|it| it < 1.2), "they still stand there after {falls:?} s");
    }
}

/// Where somebody can be hit from there, but not in their head, whether they stand or lie.
fn below_the_head(play: &Play, from: Vec3, number: u32) -> Option<Vec3> {
    let head = heads(play, false).into_iter().find(|it| it.0 == number)?.1;
    let beside = (0..8).map(|it| head + 0.45 * crate::math::way_of(it as f32 * TAU / 8.0));
    [0.36, 0.50, 0.90].map(|down| head - Vec3::Y * down).into_iter().chain(beside).find(|at| {
        let hit = play.strikes(from, (*at - from).normalize(), 200.0);
        matches!(hit.map(|it| it.what), Some(Struck::Somebody(who, limb)) if who == number && limb != Limb::Head)
    })
}

/// Shoots at somebody from there, but not at their head, until it is over with them. Tells after how many shots.
fn shots_for(play: &mut Play, arm: Arm, from: Vec3, number: u32) -> usize {
    for count in 1..6 {
        assert!(until(play, 25.0, |play| below_the_head(play, from, number).is_some()).is_some(), "nobody can hit them with {arm:?} again");
        let at = below_the_head(play, from, number).expect("they are gone");
        assert!(play.shoots(arm, from, at, 0.0), "{arm:?} misses them");
        if play.streets.as_ref().is_some_and(|it| it.is_over(number)) {
            return count;
        }
    }
    6
}

#[test]
fn two_bullets_or_one_shell_are_the_end_of_anybody() {
    let Some(mut play) = block() else { return };
    let from = play.person.feet + Vec3::Y * 1.45;
    let all = [(Arm::Banteng, 5.0, 1), (Arm::Kancil, 7.0, 2), (Arm::Banteng, 16.0, 1), (Arm::Cakar, 16.0, 2), (Arm::Banteng, 28.0, 1)];
    for (index, (arm, far, shots)) in all.into_iter().enumerate() {
        let number = somebody(&mut play, from, far, 0.14 * index as f32 - 0.28);
        let count = shots_for(&mut play, arm, from, number);
        println!("{arm:?} from {far} m: {count}");
        assert_eq!(count, shots, "{arm:?} from {far} m away");
    }
}

#[test]
fn officers_do_not_stand_more_than_that_either() {
    for (arm, shots) in [(Arm::Banteng, 1), (Arm::Cakar, 2)] {
        let Some(mut play) = block() else { return };
        play.alert_police();
        let walks = |play: &Play| play.streets.as_ref().and_then(|it| it.on_patrol());
        let after = until(&mut play, 70.0, |play| walks(play).is_some());
        let number = walks(&play).expect("none of them gets out");
        let chest = heads(&play, false).into_iter().find(|it| it.0 == number).expect("they are gone").1 - Vec3::Y * 0.36;
        let from = clear(&play, chest, 7.0, |what, _| matches!(what, Struck::Somebody(who, _) if who == number)).expect("they are hidden");
        let count = shots_for(&mut play, arm, from, number);
        println!("an officer who got out after {after:.0?} s: {count} of {arm:?}");
        assert_eq!(count, shots, "{arm:?}");
    }
}

#[test]
fn whoever_is_only_hit_in_the_leg_gets_up_and_runs() {
    let Some(mut play) = block() else { return };
    let from = play.person.feet + Vec3::Y * 1.45;
    let number = somebody(&mut play, from, 9.0, 0.1);
    let head = heads(&play, false).into_iter().find(|it| it.0 == number).expect("they are gone").1;
    let aside = Vec3::Y.cross(head - from).normalize();
    let low = (0..80).map(|it| head - Vec3::Y * (0.95 + 0.05 * (it / 10) as f32) + aside * (0.03 * (it % 10) as f32 - 0.135)).find(|it| {
        matches!(play.strikes(from, (*it - from).normalize(), 60.0).map(|it| it.what), Some(Struck::Somebody(who, Limb::Leg)) if who == number)
    });
    assert!(play.shoots(Arm::Cakar, from, low.expect("they have no legs"), 0.0));
    assert!(!play.streets.as_ref().is_some_and(|it| it.is_over(number)));
    let there = |play: &Play| heads(play, false).into_iter().find(|it| it.0 == number).map(|it| it.1);
    let mut trace = Vec::new();
    for _ in 0..13 {
        trace.push(there(&play).map(|it| (it.y, it.distance(head))));
        until(&mut play, 1.0, |_| false);
    }
    println!("{trace:.1?}");
    let lay = trace.iter().flatten().any(|it| it.0 < 0.6);
    assert!(lay && trace.last().is_some_and(|it| it.is_none_or(|(up, far)| up > 1.0 && far > 3.0)), "they are still there: {trace:.1?}");
}

#[test]
fn whoever_sits_in_a_car_can_be_shot() {
    let Some(mut play) = block() else { return };
    until(&mut play, 3.0, |_| false);
    let mut cars = 0;
    for round in 0..40 {
        until(&mut play, 0.5, |_| false);
        let one = heads(&play, true).into_iter().find_map(|(key, head)| {
            let hits = |what: Struck, behind: Option<(u32, Limb)>| matches!(what, Struck::Vehicle(_)) && behind == Some((key, Limb::Head));
            (!play.is_slain(key)).then(|| clear(&play, head, 7.0, hits).map(|from| (key, head, from)))?
        });
        let Some((key, head, from)) = one else { continue };
        assert!(play.shoots(Arm::Cakar, from, head, 0.0), "the bullet does not reach whoever sits there");
        assert!(play.is_slain(key), "they live on, in round {round}");
        cars += 1;
        // The car rolls on and comes to a stand with them in it. Nobody gets out.
        let speed = |play: &Play| play.cars.iter().find(|it| it.key == key).map_or(0.0, |it| it.speed.abs());
        let was = speed(&play);
        let stands = until(&mut play, 25.0, |play| speed(play) < 0.3);
        until(&mut play, 4.0, |_| false);
        let sunk = heads(&play, true).into_iter().find(|it| it.0 == key).map(|it| it.1);
        let car = play.cars.iter().find(|it| it.key == key).expect("the car is gone");
        let up = sunk.map(|it| (car.now.1.inverse() * (it - car.now.0)).y);
        println!("{}: from {was:.1} m/s to a stand after {stands:?} s, head {up:?} up", car.kind.name);
        assert!(stands.is_some(), "it never stops");
        assert!(play.streets.as_ref().is_some_and(|it| it.is_seated(key)) && play.is_slain(key), "they have got out");
        if cars == 3 {
            break;
        }
    }
    assert!(cars >= 2, "only {cars} came by");
}

#[test]
fn whoever_survives_a_shot_through_the_door_stops_and_runs() {
    let Some(mut play) = block() else { return };
    until(&mut play, 3.0, |_| false);
    for _ in 0..60 {
        until(&mut play, 0.5, |_| false);
        let one = heads(&play, true).into_iter().find_map(|(key, head)| {
            // Through the door, into their hips or their legs.
            let at = head - Vec3::Y * 0.62;
            let hits = |what: Struck, behind: Option<(u32, Limb)>| matches!(what, Struck::Vehicle(_)) && behind.is_some_and(|it| it.0 == key && it.1 != Limb::Head);
            clear(&play, at, 6.0, hits).map(|from| (key, at, from))
        });
        let Some((key, at, from)) = one else { continue };
        assert!(play.shoots(Arm::Cakar, from, at, 0.0));
        assert!(!play.is_slain(key), "one bullet through a door is not the end of them");
        let out = until(&mut play, 14.0, |play| !play.streets.as_ref().is_some_and(|it| it.is_seated(key)));
        println!("they are out after {out:?} s");
        assert!(out.is_some(), "they stay in the car");
        return;
    }
    panic!("nobody came by");
}

#[test]
fn a_calm_shot_goes_where_he_aims() {
    for arm in Arm::ALL.into_iter().filter(|it| it.class() == Class::Pistol) {
        let calm = super::aim::strays_of(arm, 0.0, 1.0, 0.0);
        assert!(calm * 25.0 < 0.05, "{arm:?} misses a head by {} m from 25 m away", calm * 25.0);
        assert!(super::aim::strays_of(arm, 1.0, 1.0, 0.0) > 3.0 * calm && super::aim::strays_of(arm, 0.0, 0.0, 0.0) > 5.0 * calm);
    }
}

#[test]
fn a_grenade_blows_up_the_cars_around_it() {
    let Some(mut play) = block() else { return };
    let feet = play.person.feet;
    let make = play.makes.iter().position(|it| it.kind.class == studio_assets::cars::Class::Car).expect("there are no cars");
    // Beside it, a little further away, and at the other end of the street.
    let keys = [2.6, 7.2, 24.0].map(|far| play.put(make, feet.with_y(0.0) + vec3(30.0 + far, 0.0, 30.0), 0.0, [200; 3]));
    until(&mut play, 1.0, |_| false);
    play.blow_up(feet.with_y(0.2) + vec3(30.0, 0.0, 30.0), 0.55);
    let burnt = |play: &Play, key: u32| play.cars.iter().any(|it| it.key == key && it.fire.is_burnt());
    let first = until(&mut play, 1.0, |play| burnt(play, keys[0]));
    let next = until(&mut play, 8.0, |play| burnt(play, keys[1]));
    println!("the first one blows up after {first:.2?} s and the next one after {next:.2?} s more");
    assert!(first.is_some_and(|it| it < 0.3) && next.is_some_and(|it| it > 1.0), "{first:?} {next:?}");
    assert!(!burnt(&play, keys[2]));
}
