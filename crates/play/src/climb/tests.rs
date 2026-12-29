use std::sync::{Arc, Mutex};

use studio_core::{HeightField, Network, Swell};
use studio_town::Settled;

use super::*;
use crate::car::tests::{Faults, all};
use crate::{Controls, Land, Make, Start};

/// Somebody of the library on foot on a wide plain, who looks north. With `sea` it is that deep below
/// the water.
fn stands(make: Option<Make>, sea: Option<f32>) -> Option<Play> {
    let people = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")).ok()?;
    let land = Land {
        heights: Arc::new(HeightField::level(1024.0, 513)),
        roads: Arc::new(Network::default()),
        settled: Arc::new(Settled::default()),
        sea,
        pools: Vec::new(),
        swell: Swell::default(),
    };
    let start = if make.is_some() {
        Start::Riding { eye: vec3(60.0, sea.unwrap_or(0.0) + 1.7, 300.0), forward: Vec3::NEG_Z }
    } else {
        Start::Looking { eye: vec3(60.0, 1.7, 300.0), forward: Vec3::NEG_Z }
    };
    let mut play = Play::new(land, start);
    play.bring(make.into_iter().collect());
    assert!(play.embody(0, people.into_iter().next()?.rig));
    for _ in 0..5000 {
        play.update(STEP, &Controls::default());
        if !play.status().loading {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    (0..90).for_each(|_| play.update(STEP, &Controls::default()));
    play.driving = None;
    Some(play)
}

/// What the numbers say about one climb.
#[derive(Default)]
pub(super) struct Seen {
    pub climbed: bool,
    seconds: f32,
    /// How far his hips go in a frame at most, and how much faster than in the one before.
    pub fastest: f32,
    pub jolt: f32,
    /// How deep his ankles, his knees, his hips, his elbows and his head are in what he climbs, and
    /// how far his hands are from the edge while he rests on them.
    pub inside: [f32; 5],
    slips: f32,
    /// How far the camera goes in a frame at most, and after how many seconds.
    pub camera: f32,
    turns: f32,
}

const PARTS: [&str; 5] = ["ankles", "knees", "hips", "elbows", "head"];

/// Whether a test shall look at this one: `CLIMB=Ricciola SPOT=left` picks one of them and prints where
/// his joints are.
fn asked(what: &str, name: &str) -> bool {
    std::env::var(what).map_or(true, |it| name.contains(&it))
}

/// For a drawing of it.
fn print_joints(time: f32, at: &dyn Fn(&str) -> Vec3) {
    let names = ["Hips", "Spine2", "Neck", "Head", "LeftArm", "LeftForeArm", "LeftHand", "RightArm", "RightForeArm", "RightHand", "LeftUpLeg", "LeftLeg", "LeftFoot", "LeftToeBase", "RightUpLeg", "RightLeg", "RightFoot", "RightToeBase"];
    let all: Vec<String> = names.iter().map(|it| at(it)).map(|it| format!("{:.3},{:.3},{:.3}", it.x, it.y, it.z)).collect();
    println!("J {time:.3} {}", all.join(" "));
}

/// He presses Space, with the way ahead held as well if he `goes`, and climbs whatever is there.
pub(super) fn climbs(play: &mut Play, goes: bool) -> Seen {
    let mut seen = Seen::default();
    let mut last: Option<(Vec3, Vec3)> = None;
    let mut free = 0;
    let mut eye = play.view().eye;
    for step in 0..240 {
        let go = if goes && step < 20 { vec2(0.0, 1.0) } else { Vec2::ZERO };
        play.update(STEP, &Controls { go, jump: step == 0, space: step < 8, ..Controls::default() });
        let gone = play.view().eye.distance(eye);
        if gone > seen.camera {
            (seen.camera, seen.turns) = (gone, step as f32 * STEP);
        }
        eye = play.view().eye;
        let shown = play.shown();
        assert_eq!(shown.people.len(), 1);
        let one = &shown.people[0];
        assert!(one.bones.iter().flatten().all(|it| it.is_finite()), "after {step} steps");
        let body = play.body.as_ref().unwrap();
        let placed = body.joints_of(&(one.now, one.bones.clone()));
        let at = |name: &str| placed[body.bone(name).unwrap()].place;
        let hips = at("Hips");
        if let Some((before, speed)) = last {
            let now = (hips - before) / STEP;
            seen.fastest = seen.fastest.max(now.length() * STEP);
            seen.jolt = seen.jolt.max((now - speed).length() / STEP);
            last = Some((hips, now));
        } else {
            last = Some((hips, Vec3::ZERO));
        }
        let Some(climb) = &play.climb else {
            if seen.climbed {
                free += 1;
                if free > 30 {
                    break;
                }
            }
            continue;
        };
        if !seen.climbed && std::env::var("CLIMB").is_ok() {
            println!("E {:.3} {:.3} {:.3}", -climb.ledge.from.y, climb.ledge.to.y, climb.ledge.to.z);
        }
        seen.climbed = true;
        if climb.done {
            if std::env::var("CLIMB").is_ok() {
                let edge = (play.body.as_ref().unwrap().frame(play.person.feet, play.person.facing) * Mat4::from_translation(-climb.ledge.to)).inverse();
                print_joints(climb.elapsed, &|name| edge.transform_point3(at(name)));
            }
            continue;
        }
        seen.seconds += STEP;
        let car = climb.on.and_then(|key| play.cars.iter().find(|it| it.key == key));
        let edge = climb.frame(car.map_or(world(), |it| it.now)).inverse();
        let both = |name: &str| ["Left", "Right"].map(|side| edge.transform_point3(at(&format!("{side}{name}"))));
        // Behind an edge it may be lower.
        let to = climb.ledge.to;
        let high = |it: Vec3| if it.z > 0.4 * to.z { to.y.min(0.0) } else { 0.0 };
        let deep = |it: Vec3, thick: f32| (high(it) + thick - it.y).min(it.z + thick).max(0.0);
        let most = |all: &[Vec3], thick: f32| all.iter().map(|it| deep(*it, thick)).fold(0.0, f32::max);
        // Who begins right below a beam or the deck of a pier has nothing but air around him there.
        let below = climb.ledge.from.z > -0.2 && climb.elapsed < climb.ledge.holds().0;
        let parts = [most(&both("Foot"), 0.0), most(&both("Leg"), 0.04), most(&[edge.transform_point3(hips)], 0.08), most(&both("ForeArm"), 0.0), most(&[edge.transform_point3(at("Head"))], 0.05)];
        for (all, now) in seen.inside.iter_mut().zip(parts).filter(|_| !below) {
            *all = all.max(now);
        }
        let hands = both("Hand");
        if std::env::var("CLIMB").is_ok() {
            print_joints(climb.elapsed, &|name| edge.transform_point3(at(name)));
        }
        let (from, until) = climb.ledge.holds();
        if climb.ledge.from.y < -0.7 && (from..until).contains(&climb.elapsed) {
            seen.slips = seen.slips.max(hands.iter().map(|it| vec2(it.y, it.z).length()).fold(0.0, f32::max));
        }
    }
    seen
}

impl Seen {
    pub fn tell(&self) -> String {
        let inside: Vec<String> = PARTS.iter().zip(self.inside).filter(|it| it.1 > 0.02).map(|(name, deep)| format!("{name} {:.0}", 100.0 * deep)).collect();
        let camera = format!("camera {:.1} cm a frame at {:.2} s", 100.0 * self.camera, self.turns);
        format!("{:.2} s, {:.1} cm a frame, {:.0} m/s², {camera}, hands {:.0} cm off, inside: {}", self.seconds, 100.0 * self.fastest, self.jolt, 100.0 * self.slips, inside.join(", "))
    }

    /// He gets there without a jolt, without going through what he climbs, and with his hands on it.
    fn check(&self, faults: &mut Faults, what: &str) {
        faults.unless(self.jolt < 125.0, || format!("{what}: a jolt of {:.0} m/s²", self.jolt));
        faults.unless(self.fastest < 0.08, || format!("{what}: his hips go {:.2} m in a frame", self.fastest));
        faults.unless(self.inside.iter().all(|it| *it < 0.05), || format!("{what}: {:.2?} m of his {PARTS:?} are in it", self.inside));
        faults.unless(self.slips < 0.10, || format!("{what}: his hands are {:.2} m off the edge", self.slips));
        faults.unless(self.camera < 0.16, || format!("{what}: the camera goes {:.2} m in a frame", self.camera));
    }
}

fn wall(play: &mut Play, high: f32, near: f32, thick: f32) {
    let feet = play.person.feet;
    let block = ColliderBuilder::cuboid(3.0, 0.5 * high, 0.5 * thick).translation(Vector::new(feet.x, feet.y + 0.5 * high, feet.z - near - 0.5 * thick));
    play.around.world.insert_collider(block, None);
    // Queries see it after one step.
    (0..2).for_each(|_| play.update(STEP, &Controls::default()));
}

#[test]
fn he_climbs_walls_that_he_can_reach() {
    let faults = Mutex::new(Faults::default());
    std::thread::scope(|scope| {
        let only = std::env::var("CLIMB").ok().and_then(|it| it.parse::<f32>().ok());
        for (high, near, thick) in [
            (0.3, 0.6, 2.0), (0.5, 0.6, 2.0), (0.7, 0.45, 2.0), (0.9, 0.5, 2.0), (1.1, 0.9, 0.2), (1.4, 0.5, 2.0),
            (1.2, 0.7, 0.1), (1.9, 0.7, 0.12), (1.7, 0.5, 2.0), (2.0, 0.8, 0.2), (2.4, 0.5, 2.0), (2.8, 0.5, 2.0), (3.5, 0.5, 2.0),
        ] {
            if only.is_some_and(|it| it != high) {
                continue;
            }
            let faults = &faults;
            scope.spawn(move || {
                let Some(mut play) = stands(None, None) else { return };
                wall(&mut play, high, near, thick);
                let from = play.person.feet;
                let clock = std::time::Instant::now();
                let found = play.finds_a_ledge(Vec2::ZERO).is_some();
                let needs = clock.elapsed().as_secs_f32() * 1000.0;
                let seen = climbs(&mut play, false);
                assert_eq!(found, seen.climbed);
                // He stays up there.
                (0..60).for_each(|_| play.update(STEP, &Controls::default()));
                let up = play.person.feet.y - from.y;
                println!("{high} m, {near} m away, {thick} m thick: ends {up:.2} m up, {:.2} m on, climbed {}, found in {needs:.2} ms: {}", from.z - play.person.feet.z, seen.climbed, seen.tell());
                let mut faults = faults.lock().unwrap();
                let can = (0.46..2.45).contains(&high);
                faults.unless(seen.climbed == can, || format!("{high} m: climbed {}", seen.climbed));
                if can {
                    faults.unless((up - high).abs() < 0.03, || format!("{high} m: he ends {up} m up"));
                    seen.check(&mut faults, &format!("{high} m"));
                }
            });
        }
    });
}

#[test]
fn he_climbs_cars_from_all_sides() {
    let faults = Mutex::new(Faults::default());
    let makes = all(&[Class::Car]);
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                while let Some(make) = makes.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let name = make.kind.name;
                    let half = make.kind.body;
                    if !asked("CLIMB", name) {
                        continue;
                    }
                    // From its left at the bonnet and at the doors, from ahead of it and from behind.
                    let spots = [("bonnet", vec3(half.x + 0.42, 0.0, 0.66 * half.z), -1.0, 0.0), ("door", vec3(half.x + 0.42, 0.0, -0.2), -1.0, 0.0), ("front", vec3(0.2, 0.0, half.z + 0.45), 0.0, -1.0), ("back", vec3(0.2, 0.0, -half.z - 0.45), 0.0, 1.0)];
                    let Some(mut play) = stands(Some(make.clone()), None) else { return };
                    let mut line = String::new();
                    for (spot, at, x, z) in spots {
                        if !asked("SPOT", spot) {
                            continue;
                        }
                        let (place, turn) = play.cars[0].now;
                        let heading = heading_of(turn * vec3(x, 0.0, z));
                        let feet = (place + turn * at).with_y(play.around.land.ground(vec2(60.0, 300.0)) + 0.02);
                        play.deck = None;
                        play.climb = None;
                        play.person.dry = false;
                        play.person.put(feet, heading);
                        play.follow.aim.x = heading;
                        (0..30).for_each(|_| play.update(STEP, &Controls::default()));
                        let seen = climbs(&mut play, false);
                        let car = &play.cars[0];
                        let high = play.person.feet.y - feet.y;
                        let on = play.stands_on().is_some();
                        line += &format!("\n    {spot}: {} {:.2} m up, on it: {on}, {:.2?} above it: {}", if seen.climbed { "climbs" } else { "jumps" }, high, above(car, play.person.feet), seen.tell());
                        let mut faults = faults.lock().unwrap();
                        faults.unless(!seen.climbed || on, || format!("{name}, {spot}: he is {high} m up and not on it"));
                        faults.unless(seen.climbed || name.ends_with("Kerbau"), || format!("{name}, {spot}: he only jumps"));
                        if seen.climbed {
                            seen.check(&mut faults, &format!("{name}, {spot}"));
                        }
                    }
                    println!("{name}{line}");
                    if std::env::var("CLIMB").is_ok() {
                        continue;
                    }
                    // From up there he gets in as well: he goes down to the door first.
                    let up = play.stands_on().is_some();
                    let mut took = 0;
                    while took < 900 && !play.status().driving {
                        play.update(STEP, &Controls { enter: took == 0, ..Controls::default() });
                        took += 1;
                    }
                    println!("{name}: sits at the wheel {:.1} s after he was on top of it ({up})", took as f32 * STEP);
                    faults.lock().unwrap().unless(!up || took < 480, || format!("{name}: he needs {:.1} s to get in from up there", took as f32 * STEP));
                    faults.lock().unwrap().unless(!up || play.status().driving, || format!("{name}: he does not get in from up there, but is at {:.1?}", play.feet()));
                }
            });
        }
    });
}

#[test]
fn he_gets_onto_every_boat_out_of_the_water() {
    let faults = Mutex::new(Faults::default());
    std::thread::scope(|scope| {
        for make in all(&[Class::Boat]) {
            let faults = &faults;
            scope.spawn(move || {
                let (name, half) = (make.kind.name, make.kind.body);
                if !asked("CLIMB", name) {
                    return;
                }
                let Some(mut play) = stands(Some(make), Some(6.0)) else { return };
                let sides = [("left", 1.0), ("right", -1.0)].into_iter().flat_map(|(spot, side)| {
                    [-0.6, -0.3, 0.0, 0.2, 0.45].map(|z| (format!("{spot}, {z}"), vec3(side * (half.x + 0.5), 0.0, z * half.z), -side, 0.0))
                });
                let askew = [("askew".to_string(), vec3(half.x + 0.5, 0.0, 0.0), -0.7, 0.7)];
                for (spot, at, x, z) in sides.chain(askew) {
                    if !asked("SPOT", &spot) {
                        continue;
                    }
                    let (place, turn) = play.cars[0].now;
                    let heading = heading_of(turn * vec3(x, 0.0, z));
                    let feet = (place + turn * at).with_y(6.0 - crate::person::FLOATS);
                    play.deck = None;
                    play.climb = None;
                    play.person.dry = false;
                    play.person.put(feet, heading);
                    play.follow.aim.x = heading;
                    (0..60).for_each(|_| play.update(STEP, &Controls::default()));
                    let floats = play.floats();
                    let seen = climbs(&mut play, false);
                    let own = play.cars[0].now.1.inverse() * (play.person.feet - play.cars[0].now.0);
                    println!("{name} from the {spot}: floats {floats}, climbed {}, stands at {own:.2}, {:.2?} above it: {}", seen.climbed, above(&play.cars[0], play.person.feet), seen.tell());
                    let mut faults = faults.lock().unwrap();
                    faults.unless(floats, || format!("{name}: he does not swim"));
                    seen.check(&mut faults, &format!("{name} from the {spot}"));
                    faults.unless(seen.climbed && play.stands_on().is_some() && !play.person.swims, || format!("{name} from the {spot}: he is at {own}"));
                }
            });
        }
    });
}

/// A pier, a rock or the edge of a pool: up to 1.3 m above the water he gets out of it by himself.
#[test]
fn he_gets_out_of_the_water_where_it_is_low_enough() {
    let faults = Mutex::new(Faults::default());
    std::thread::scope(|scope| {
        for high in [-0.2_f32, 0.15, 0.5, 0.9, 1.25, 1.6] {
            let faults = &faults;
            scope.spawn(move || {
                let Some(mut play) = stands(None, Some(4.0)) else { return };
                play.person.put(vec3(60.0, 4.0 - crate::person::FLOATS, 300.0), 0.0);
                (0..60).for_each(|_| play.update(STEP, &Controls::default()));
                let feet = play.person.feet;
                let block = ColliderBuilder::cuboid(3.0, 0.5 * (4.0 + high), 1.0).translation(Vector::new(feet.x, 0.5 * (4.0 + high), feet.z - 1.55));
                play.around.world.insert_collider(block, None);
                (0..2).for_each(|_| play.update(STEP, &Controls::default()));
                let floats = play.floats();
                let seen = climbs(&mut play, false);
                let up = play.person.feet.y - 4.0;
                println!("{high} m above the water: floats {floats}, climbed {}, ends {up:.2} m above it, swims {}: {}", seen.climbed, play.person.swims, seen.tell());
                let mut faults = faults.lock().unwrap();
                faults.unless(floats, || format!("{high} m: he does not swim"));
                faults.unless(seen.climbed == (high < 1.3), || format!("{high} m: climbed {}", seen.climbed));
                if seen.climbed {
                    faults.unless((up - high).abs() < 0.04, || format!("{high} m: he ends at {up} m"));
                    seen.check(&mut faults, &format!("{high} m above the water"));
                }
            });
        }
    });
}
