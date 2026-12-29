//! Whole ways that a car drives by itself, on streets around a block on level ground, and what the camera does meanwhile.

use std::collections::BTreeSet;
use std::f32::consts::FRAC_PI_2;

use glam::{Vec2, Vec3, Vec3Swizzles, vec2, vec3};

use crate::car::Car;
use crate::ride::tests::block;
use crate::{Controls, Play, STEP};

/// The middle of each street is so far away from that of the block, in metres: see ride/tests.rs.
const BLOCK: f32 = 110.0;
/// Where the marker is: on the street in the west.
const MARKER: Vec2 = vec2(-BLOCK, 20.0);
/// The left lane of the street in the north, for whoever drives west.
const LANE: f32 = -BLOCK + 2.0;

/// Puts a car there that faces west.
fn park(play: &mut Play, key: u32, place: Vec3) {
    let make = play.makes.iter().find(|it| it.kind.name == "Suryaka Rimba").cloned().expect("it is in the library");
    let mut car = Car::new(&mut play.around, &make, place, -FRAC_PI_2, [200; 3]);
    car.key = key;
    play.cars.push(car);
}

/// He sits in a car on that street.
fn at_the_wheel() -> Option<Play> {
    let mut play = block()?;
    park(&mut play, 9000, vec3(-10.0, 0.0, LANE));
    play.driving = Some(play.cars.len() - 1);
    go(&mut play, &Controls::default(), 1.0, |_| true);
    Some(play)
}

/// Goes on for so many seconds, or as long as that holds. Returns how many it has been.
fn go(play: &mut Play, controls: &Controls, seconds: f32, mut holds: impl FnMut(&Play) -> bool) -> f32 {
    let steps = (seconds / STEP) as usize;
    let done = (0..steps).take_while(|_| {
        play.time += STEP;
        play.update(STEP, controls);
        holds(play)
    });
    done.count() as f32 * STEP
}

fn says(play: &Play, words: &str) -> bool {
    play.autodrive_line().is_some_and(|it| it.0.contains(words))
}

#[test]
fn it_drives_to_the_marker_and_stops_at_the_kerb() {
    let Some(mut play) = at_the_wheel() else { return };
    play.drive_to_marker();
    assert!(!play.drives_itself() && says(&play, "no marker"));
    play.set_marker(Some(MARKER));
    play.drive_to_marker();
    assert!(play.drives_itself());
    let mut far = 0.0_f32;
    let needs = go(&mut play, &Controls::default(), 90.0, |play| {
        let near = play.around.land.roads.at(play.status().place).expect("there is a street");
        far = far.max(near.edge);
        play.drives_itself()
    });
    let status = play.status();
    println!("{needs:.0} s, ends at {:.1}, {far:.2} m beside the asphalt at most", status.place);
    assert!(needs < 60.0 && far < 0.3, "it takes {needs:.0} s, and gets {far:.2} m off the road");
    assert!(status.place.distance(MARKER) < 9.0 && status.speed < 1.0, "it ends at {} with {} km/h", status.place, status.speed);
    // He drives south there, and the left kerb is in the east.
    assert!((1.8..3.3).contains(&(status.place.x + BLOCK)), "it stands at {}", status.place);
}

#[test]
fn he_takes_the_wheel_again_once_he_has_let_go_of_it() {
    let Some(mut play) = at_the_wheel() else { return };
    play.set_marker(Some(MARKER));
    let gas = Controls { throttle: 1.0, ..Controls::default() };
    go(&mut play, &gas, 0.5, |_| true);
    play.drive_to_marker();
    // His foot is still on the gas from before.
    go(&mut play, &gas, 1.0, |_| true);
    assert!(play.drives_itself());
    go(&mut play, &Controls::default(), 2.0, |_| true);
    assert!(play.drives_itself() && play.status().speed > 5.0, "{} km/h", play.status().speed);
    for controls in [gas, Controls { brake: 1.0, ..Controls::default() }, Controls { space: true, ..Controls::default() }, Controls { go: vec2(-1.0, 0.0), ..Controls::default() }] {
        go(&mut play, &controls, 0.1, |_| true);
        assert!(!play.drives_itself() && says(&play, "You drive again"));
        go(&mut play, &Controls::default(), 0.1, |_| true);
        play.drive_to_marker();
        go(&mut play, &Controls::default(), 0.1, |_| true);
        assert!(play.drives_itself());
    }
    // The same button takes it back as well.
    play.drive_to_marker();
    assert!(!play.drives_itself() && says(&play, "You drive again"));
}

#[test]
fn without_the_marker_it_stops_and_with_another_one_it_goes_there() {
    let Some(mut play) = at_the_wheel() else { return };
    play.set_marker(Some(MARKER));
    play.drive_to_marker();
    go(&mut play, &Controls::default(), 6.0, |_| true);
    let other = vec2(BLOCK - 40.0, BLOCK);
    play.set_marker(Some(other));
    go(&mut play, &Controls::default(), 120.0, Play::drives_itself);
    assert!(play.status().place.distance(other) < 9.0, "it ends at {}", play.status().place);
    play.set_marker(Some(MARKER));
    play.drive_to_marker();
    go(&mut play, &Controls::default(), 6.0, |_| true);
    assert!(play.drives_itself());
    play.set_marker(None);
    let needs = go(&mut play, &Controls::default(), 20.0, Play::drives_itself);
    assert!(needs < 10.0 && play.status().speed < 1.5 && play.status().place.distance(MARKER) > 30.0, "after {needs:.0} s at {}", play.status().place);
}

#[test]
fn it_gets_around_whatever_stands_in_its_lane() {
    let Some(mut play) = at_the_wheel() else { return };
    park(&mut play, 9001, vec3(-60.0, 0.0, LANE));
    go(&mut play, &Controls::default(), 1.0, |_| true);
    let stands = |play: &Play| play.cars.iter().find(|it| it.key == 9001).expect("nobody takes it").now.0.xz();
    let before = stands(&play);
    play.set_marker(Some(MARKER));
    play.drive_to_marker();
    let needs = go(&mut play, &Controls::default(), 120.0, Play::drives_itself);
    assert!(play.status().place.distance(MARKER) < 9.0, "after {needs:.0} s it is at {}", play.status().place);
    assert!(stands(&play).distance(before) < 0.05, "it has pushed the other one from {before} to {}", stands(&play));
}

#[test]
fn he_is_filmed_from_all_sides_until_he_gets_out() {
    let Some(mut play) = at_the_wheel() else { return };
    play.set_marker(Some(MARKER));
    play.set_cinematic(true);
    assert!(play.is_cinematic() && says(&play, "normal camera"));
    play.drive_to_marker();
    let (mut shots, mut filmed, mut frames) = (BTreeSet::new(), 0, 0);
    go(&mut play, &Controls::default(), 60.0, |play| {
        let (view, status) = (play.view(), play.status());
        frames += 1;
        assert!(view.eye.is_finite() && view.eye.y > 0.2, "the camera is at {}", view.eye);
        let away = view.eye.xz() - status.place;
        assert!(away.length() < 75.0, "it is {:.0} m away", away.length());
        if let Some((shot, ..)) = play.tell_of_shot() {
            filmed += 1;
            shots.insert(shot);
            // Whoever is filmed is in the picture.
            let ahead = vec2(view.heading.sin(), -view.heading.cos());
            assert!(away.length() < 3.0 || (-away).normalize().dot(ahead) > 0.5, "it looks past him, from {} at {}", view.eye, status.place);
        }
        play.drives_itself()
    });
    println!("{} looks, he is filmed in {filmed} of {frames} frames: {shots:?}", shots.len());
    assert!(shots.len() > 3 && filmed * 10 > frames * 9, "{} looks, filmed in {filmed} of {frames} frames", shots.len());
    assert!(play.is_cinematic(), "it goes on when the car is there");
    go(&mut play, &Controls { enter: true, ..Controls::default() }, STEP * 1.5, |_| true);
    go(&mut play, &Controls::default(), 4.0, |_| true);
    assert!(play.driving.is_none() && !play.is_cinematic() && !play.can_be_cinematic());
    play.set_cinematic(true);
    assert!(!play.is_cinematic(), "there is nothing to film on his feet");
}
