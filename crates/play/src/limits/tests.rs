use std::sync::Arc;
use std::time::Duration;

use glam::{Vec2, vec2};
use studio_assets::cars::Class;
use studio_core::{HeightField, Network, Swell};
use studio_town::Settled;

use super::*;
use crate::car::tests::all;
use crate::crowd::{Bones, Stage};
use crate::{Controls, Land, Make, Obstacle, Play, STEP, Start, keys};

/// Somebody of the size of the player, with straight legs and arms that hang a little away from
/// them.
fn somebody() -> Limits {
    let mut at = vec![vec3(0.0, 0.97, 0.0), vec3(0.0, 1.10, 0.0), vec3(0.0, 1.20, 0.0), vec3(0.0, 1.32, 0.0), vec3(0.0, 1.48, 0.0), vec3(0.0, 1.55, 0.0)];
    for left in [1.0, -1.0] {
        at.extend([(0.07, 1.43, 0.0), (0.18, 1.38, 0.0), (0.25, 1.12, 0.0), (0.27, 0.88, 0.05), (0.27, 0.79, 0.07), (0.27, 0.75, 0.08)].map(|(x, y, z)| vec3(left * x, y, z)));
    }
    for left in [1.0, -1.0] {
        at.extend([(0.10, 0.92, 0.0), (0.11, 0.50, 0.02), (0.12, 0.08, 0.0), (0.13, 0.03, 0.14)].map(|(x, y, z)| vec3(left * x, y, z)));
    }
    Limits::crowd(&at)
}

#[test]
fn a_leg_that_swings_ahead_out_and_around_is_told_so() {
    let limits = somebody();
    for (side, left) in [1.0_f32, -1.0].into_iter().enumerate() {
        let hip = |turn: Quat| limits.angles(THIGH[side], turn).unwrap();
        let near = |angles: [f32; 3], wanted: [f32; 3]| angles.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 9.0);
        let ahead = hip(Quat::from_rotation_x(-1.0));
        assert!(near(ahead, [57.0, 0.0, 0.0]), "{ahead:?}");
        let aside = hip(Quat::from_rotation_z(0.6 * left));
        assert!(near([0.0, aside[1], 0.0], [0.0, 34.0, 0.0]), "{aside:?}");
        let turned = hip(Quat::from_rotation_y(0.5 * left));
        assert!(near([0.0, 0.0, turned[2]], [0.0, 0.0, 29.0]), "{turned:?}");
        let knee = limits.angles(THIGH[side] + SHIN, Quat::from_rotation_x(1.2)).unwrap();
        assert!(near(knee, [69.0, 0.0, 0.0]), "{knee:?}");
        assert!(limits.beyond(THIGH[side] + SHIN, Quat::from_rotation_x(-0.4)).unwrap()[0] > 10.0, "a knee does not bend ahead");
    }
}

#[test]
fn what_is_within_stays_and_nothing_goes_beyond_or_leaps() {
    let limits = somebody();
    for bone in 0..limits.own.len() {
        let Some(own) = limits.joint(bone) else { continue };
        for axis in [Vec3::X, Vec3::Y, Vec3::Z, vec3(0.6, 0.64, 0.48), vec3(-0.6, 0.48, 0.64), vec3(0.36, -0.48, 0.8)] {
            let mut before: Option<Quat> = None;
            for step in 0..=720 {
                let turn = Quat::from_axis_angle(axis, step as f32 * PI / 360.0);
                let held = limits.held(bone, turn);
                let beyond = limits.beyond(bone, held).unwrap();
                assert!(beyond.iter().all(|it| *it < GIVES + 0.2), "{:?} goes {beyond:?} beyond", own.kind);
                if limits.beyond(bone, turn).unwrap() == [0.0; 3] {
                    assert!(held.angle_between(turn) < 1e-3, "{:?} is held though it is free", own.kind);
                }
                if let Some(before) = before {
                    let leap = before.angle_between(held).to_degrees();
                    assert!(leap < 12.0, "{:?} leaps by {leap} degrees around {axis} at {step}", own.kind);
                }
                before = Some(held);
            }
        }
    }
}

/// What the joints of somebody do while time goes by.
struct Watch {
    limits: Limits,
    parents: Vec<Option<usize>>,
    rest: Vec<Joint>,
    /// The furthest that one has gone beyond what it can, and when.
    worst: (f32, String),
}

impl Watch {
    fn look(&mut self, bones: &[[glam::Vec4; 2]], when: impl Fn() -> String) {
        let moved: Vec<Joint> = bones.iter().map(|it| Joint::of(*it)).collect();
        for (bone, turn) in turns_of(&self.parents, &self.rest, &moved).into_iter().enumerate() {
            let Some(over) = self.limits.beyond(bone, turn).map(|it| it.into_iter().fold(0.0, f32::max)) else { continue };
            if over > self.worst.0 {
                self.worst = (over, format!("{:?} {:.0?} {}", self.limits.kind(bone), self.limits.angles(bone, turn), when()));
            }
        }
    }

    /// Lets the player press keys, and looks at him after every step.
    fn follow(&mut self, play: &mut Play, script: &str, name: &str) {
        for (step, controls) in keys(script).unwrap().iter().enumerate() {
            play.update(STEP, controls);
            let shown = play.shown();
            self.look(&shown.people[0].bones, || format!("{name} at {:.2}", step as f32 * STEP));
        }
    }
}

/// The player on ground that rises like this, if he is in the library.
fn player(rises: impl Fn(Vec2) -> f32, start: Start, makes: Vec<Make>) -> Option<(Play, Watch)> {
    let rig = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")).ok()?.first()?.rig.clone();
    let at = |index: usize| vec2((index % 257) as f32 - 128.0, (index / 257) as f32 - 128.0) * 2.0;
    let land = Land {
        heights: Arc::new(HeightField::new(512.0, 257, (0..257 * 257).map(|index| rises(at(index))).collect())),
        roads: Arc::new(Network::default()),
        settled: Arc::new(Settled::default()),
        sea: None,
        pools: Vec::new(),
        swell: Swell::default(),
    };
    let mut play = Play::new(land, start);
    if !makes.is_empty() {
        play.bring(makes);
    }
    assert!(play.embody(0, rig.clone()));
    while play.status().loading {
        play.update(STEP, &Controls::default());
        std::thread::sleep(Duration::from_millis(1));
    }
    let (parents, rest) = (rig.bones.iter().map(|it| it.parent).collect(), rig.at_rest());
    Some((play, Watch { limits: Limits::of(&rig), parents, rest, worst: (0.0, String::new()) }))
}

/// Nobody goes further than the last bit that a joint gives.
fn check(watch: &Watch) {
    println!("{:.1} degrees beyond at most: {}", watch.worst.0, watch.worst.1);
    assert!(watch.worst.0 < GIVES + 0.5, "{:.0} degrees beyond: {}", watch.worst.0, watch.worst.1);
}

#[test]
fn his_joints_go_no_further_on_steep_hills() {
    // Up, down and across, as steep as he can go.
    for (steep, aside) in [(0.0, 0.0), (0.35, 0.0), (0.65, 0.0), (0.95, 0.0), (0.0, 0.6)] {
        let rises = move |at: Vec2| aside * at.x - steep * at.y;
        let start = Start::Looking { eye: vec3(0.0, 1.7 - steep * 5.67, 5.67), forward: vec3(0.0, -0.3, -1.0) };
        let Some((mut play, mut watch)) = player(rises, start, Vec::new()) else { return };
        for script in ["W 3, S 3, D 1.5, A 1.5, . 0.6", "Wr 3, Sr 3, Dr 1.2, Ar 1.2, . 0.8", "W 0.6, . 0.3, S 0.6, WD 0.7, SA 0.7, Wj 0.1, W 0.9, Wrj 0.1, Wr 1.2, Sr 1, . 0.5"] {
            watch.follow(&mut play, script, &format!("{script} on {steep} and {aside}"));
        }
        check(&watch);
    }
}

#[test]
fn he_loses_pace_on_steep_ground_and_his_shoes_stay_on_it() {
    // How fast he goes there and how far a shoe that stands is above the ground or in it, at most.
    let goes = |steep: f32, keys_pressed: &str| -> Option<(f32, f32)> {
        let start = Start::Looking { eye: vec3(0.0, 1.7 - steep * 5.67, 5.67), forward: vec3(0.0, -0.3, -1.0) };
        let (mut play, watch) = player(move |at| -steep * at.y, start, Vec::new())?;
        let bones = |play: &mut Play| {
            let own = &play.shown().people[0];
            let own = (own.now, own.bones.clone());
            play.body.as_ref().unwrap().joints_of(&own)
        };
        let feet = ["LeftFoot", "RightFoot"].map(|it| play.body.as_ref().unwrap().bone(it).unwrap());
        let (mut off, mut from) = (0.0_f32, None);
        for (step, controls) in keys(&format!("{keys_pressed} 4")).unwrap().iter().enumerate() {
            play.update(STEP, controls);
            if step < 120 {
                continue;
            }
            from.get_or_insert(play.person.feet);
            let (joints, stands) = (bones(&mut play), play.tell_of_person());
            for side in 0..2 {
                // The heel comes down first, and the ball is the last to go.
                let (foot, rest) = (joints[feet[side]], watch.rest[feet[side]]);
                let above = [-0.055, 0.148].map(|along| {
                    let sole = foot.place + foot.turn * rest.turn.inverse() * vec3(0.0, -rest.place.y, along);
                    (sole.y + steep * sole.z) / (1.0 + steep * steep).sqrt()
                });
                let above = above[0].min(above[1]);
                if stands.as_bytes()[side] == b'|' && above.abs() > off.abs() {
                    off = above;
                }
            }
        }
        let gone = play.person.feet - from?;
        Some((vec2(gone.x, gone.z).length() / (119.0 * STEP), off))
    };
    for script in ["W", "Wr"] {
        let Some((street, _)) = goes(0.0, script) else { return };
        for (steep, least, most) in [(0.15, 0.97, 1.03), (-0.15, 0.97, 1.03), (0.6, 0.6, 0.74), (-0.6, 0.6, 0.74), (0.9, 0.35, 0.5)] {
            let (pace, off) = goes(steep, script).unwrap();
            println!("{script} on {steep}: {pace:.2} m/s of {street:.2}, shoes off by {off:.3} m");
            assert!((least..most).contains(&(pace / street)), "{script} on {steep}: {pace:.2} m/s of {street:.2}");
            assert!(off.abs() < 0.05, "{script} on {steep}: a shoe that stands is {off:.2} m above the ground");
        }
    }
}

#[test]
fn his_joints_go_no_further_in_a_crash_and_as_he_gets_up() {
    let Some(make) = all(&[Class::Scooter]).into_iter().next() else { return };
    for speed in [30.0, 45.0, 65.0] {
        let start = Start::Riding { eye: vec3(60.0, 1.7, 80.0), forward: Vec3::NEG_Z };
        let Some((mut play, mut watch)) = player(|_| 0.0, start, vec![make.clone()]) else { return };
        let undo = play.crash_test(speed / 3.6, 0.0, false);
        watch.follow(&mut play, ". 6", &format!("{speed} km/h"));
        assert!(play.throws() == 1 && !play.is_down(), "{speed} km/h: he is not on his feet again");
        undo(&mut play);
        check(&watch);
    }
}

#[test]
fn his_joints_go_no_further_in_a_blast() {
    let makes = || vec![Make::stand_in()];
    for (script, faces) in [("f 0.1, . 2.6", "beside it"), ("f 0.1, . 2.4, S 0.8", "as he walks away"), ("f 0.1, . 2.4, Wr 0.7", "as he runs")] {
        let start = Start::Riding { eye: vec3(20.0, 1.7, 30.0), forward: Vec3::NEG_Z };
        let Some((mut play, mut watch)) = player(|_| 0.0, start, makes()) else { return };
        watch.follow(&mut play, script, faces);
        play.burn(0.0, 0.05, None, None);
        watch.follow(&mut play, ". 9", faces);
        assert!(play.throws() == 1 && !play.is_down(), "{faces}: thrown {} times, down {}", play.throws(), play.is_down());
        check(&watch);
    }
}

#[test]
fn he_gets_over_steps_and_down_a_drop_with_his_own_joints() {
    let start = Start::Looking { eye: vec3(0.0, 1.7, 5.67), forward: vec3(0.0, -0.3, -1.0) };
    let Some((mut play, mut watch)) = player(|_| 0.0, start, Vec::new()) else { return };
    let steps: Vec<Obstacle> = (0..10)
        .map(|step| (3.0 + 0.3 * step as f32, 0.16 * (step + 1) as f32))
        .map(|(from, high)| Obstacle::Stone { middle: vec3(0.0, 0.5 * high, -0.5 * (from + 8.0)), half: vec3(4.0, 0.5 * high, 0.5 * (8.0 - from)), turn: Quat::IDENTITY })
        .collect();
    play.set_plants(Vec2::ZERO, &steps);
    for script in ["W 6, S 6", "Wr 3, Sr 3", "Wr 1, S 1, Wr 3"] {
        watch.follow(&mut play, script, script);
    }
    check(&watch);
}

#[test]
fn nobodys_joints_go_further_whom_a_car_hits() {
    let Ok(wardrobe) = studio_assets::crowd::wardrobe(&studio_assets::library_folder().join(studio_assets::crowd::FILE)) else { return };
    let looks = wardrobe.looks(1);
    for (round, speed) in [(0, 6.0), (1, 9.0), (2, 13.0), (3, 6.0), (4, 13.0), (5, 18.0), (6, 8.0), (7, 11.0)] {
        let look = 7 * round % looks.len();
        let bones = Bones::new(&looks[look]);
        let mut stage = Stage::new(looks.clone(), 40 + round as u64);
        stage.add(look, Vec2::ZERO, round as f32 * 0.7, if round % 3 == 0 { 1.3 } else { 0.0 }, 0.0);
        stage.settle_luck(round as u64, false);
        let way = Vec2::from_angle(round as f32 * 1.9);
        let aside = way.perp() * 0.35 * ((round % 5) as f32 - 2.0);
        stage.send(&Make::stand_in(), aside - way * (0.6 * speed + 3.0), aside, speed);
        let count = looks[look].bones.len();
        let parents = looks[look].bones.iter().map(|it| it.parent).collect();
        let mut watch = Watch { limits: bones.limits, parents, rest: vec![Joint::IDENTITY; count], worst: (0.0, String::new()) };
        while stage.time < 11.0 {
            stage.step();
            let drawn = stage.passers(vec3(0.0, 2.0, 4.0)).bones;
            watch.look(&drawn[..count], || format!("{speed} m/s, {round}, at {:.2}: {}", stage.time, stage.tell()));
        }
        assert!(stage.hit() == 1, "nobody is hit at {speed} m/s");
        check(&watch);
    }
}

#[test]
fn he_gets_in_and_out_and_picks_up_a_scooter_with_his_own_joints() {
    for class in [Class::Car, Class::Scooter] {
        for make in all(&[class]).into_iter().step_by(if class == Class::Car { 9 } else { 1 }) {
            let (name, start) = (make.kind.name, Start::Riding { eye: vec3(20.0, 1.7, 30.0), forward: Vec3::NEG_Z });
            let Some((mut play, mut watch)) = player(|_| 0.0, start, vec![make]) else { return };
            watch.follow(&mut play, "f 0.1, . 3, f 0.1, . 3.4, f 0.1, . 3, S 0.6, . 0.4", name);
            if class == Class::Scooter && play.tip_over(1.0) {
                watch.follow(&mut play, ". 2.4, f 0.1, . 6", &format!("{name} that lies"));
            }
            check(&watch);
        }
    }
}

#[test]
fn no_arm_and_no_leg_is_wrung_in_a_film() {
    let start = Start::Looking { eye: vec3(0.0, 1.7, 5.67), forward: vec3(0.0, -0.3, -1.0) };
    let Some((play, watch)) = player(|_| 0.0, start, Vec::new()) else { return };
    let Ok(acts) = studio_assets::acts::Acts::open(&studio_assets::library_folder().join(studio_assets::acts::FILE)) else { return };
    let body = play.body.as_ref().unwrap();
    // Wrists and ankles hold what a film gives them.
    let limbs = ["LeftArm", "LeftForeArm", "RightArm", "RightForeArm", "LeftUpLeg", "LeftLeg", "RightUpLeg", "RightLeg"];
    let limbs = limbs.map(|it| body.bone(it).unwrap());
    let mut faults = Vec::new();
    for act in acts.of("rafael") {
        let mut worst = (0.0_f32, String::new());
        for moment in 0..(act.seconds / STEP) as usize {
            let second = moment as f32 * STEP;
            let pose = act.at(second);
            for bone in limbs {
                let over = watch.limits.beyond(bone, pose.turns[bone]).unwrap().into_iter().fold(0.0, f32::max);
                if over > worst.0 {
                    worst = (over, format!("{} at {second:.2}", body.name_of(bone)));
                }
            }
        }
        if worst.0 > 14.0 {
            faults.push(format!("{}: {:.0} degrees too far, {}", act.name, worst.0, worst.1));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
