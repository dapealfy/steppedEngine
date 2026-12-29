//! Whole rides on streets around a block, on level ground.

use std::sync::Arc;
use std::time::Duration;

use glam::{Vec3, vec2, vec3};
use studio_core::{HeightField, Id, Network, Road, RoadKind, RoadPoint, Swell};
use studio_town::Settled;

use super::*;
use crate::{Controls, Land, Start};

const BLOCK: f32 = 110.0;

fn road(id: u32, kind: RoadKind, width: f32, ends: [(f32, f32); 2]) -> Road {
    let points = ends.map(|it| RoadPoint { place: it.into(), height: 0.0, bridge: false, tunnel: false });
    Road { id: Id(id), width, ..Road::new(kind, points.to_vec()) }
}

/// Streets around a block that is so large to each side.
fn around(half: f32) -> Vec<Road> {
    let corners = [(-half, -half), (half, -half), (half, half), (-half, half)];
    (0..4).map(|it| road(it as u32 + 1, RoadKind::Street, 8.0, [corners[it], corners[(it + 1) % 4]])).collect()
}

/// Somebody on foot beside some roads, with everything from the library.
fn beside_roads(roads: &[Road], feet: Vec3) -> Option<Play> {
    let library = studio_assets::library_folder();
    let cars = studio_assets::garage::Garage::open(&library.join(studio_assets::garage::FILE)).and_then(|mut it| it.cars()).ok()?;
    let looks = studio_assets::crowd::wardrobe(&library.join(studio_assets::crowd::FILE)).ok()?.looks(1);
    let people = studio_assets::people::open(&library.join("people.pack")).ok()?;
    let land = Land {
        heights: Arc::new(HeightField::level(1024.0, 513)),
        roads: Arc::new(Network::new(roads, 1024.0)),
        settled: Arc::new(Settled::default()),
        sea: None,
        pools: Vec::new(),
        swell: Swell::default(),
    };
    let mut play = Play::new(land, Start::Looking { eye: feet + Vec3::Y * 1.7, forward: vec3(0.3, -0.6, -0.7).normalize() });
    play.bring(Make::all(&cars));
    play.embody(0, people.first()?.rig.clone());
    play.populate(looks);
    while play.status().loading {
        play.update(STEP, &Controls::default());
        std::thread::sleep(Duration::from_millis(1));
    }
    play.person.put(feet, 0.0);
    Some(play)
}

/// At the kerb of one of the streets around a block.
pub(crate) fn block() -> Option<Play> {
    beside_roads(&around(BLOCK), KERB)
}

const KERB: Vec3 = vec3(-10.0, 0.0, -BLOCK + 5.0);
const GOAL: Vec3 = vec3(-BLOCK + 4.9, 0.0, 20.0);

/// Goes on until that is so, and looks at every step.
fn until(play: &mut Play, seconds: f32, mut there: impl FnMut(&Play, Option<Rides>) -> bool) {
    for _ in 0..(seconds / STEP) as usize {
        play.time += STEP;
        play.update(STEP, &Controls::default());
        let ride = play.ride();
        if there(play, ride) {
            return;
        }
    }
    panic!("not after {seconds} s: {:?}", play.tell_of_ride());
}

/// So many steps without a jerk and without slamming on the brakes.
fn goes_smoothly(play: &mut Play, steps: usize) {
    let (mut speed, mut done) = (None, 0);
    until(play, (steps + 2) as f32 * STEP, |_, it| {
        let it = it.unwrap();
        let before = speed.replace(it.speed).unwrap_or(it.speed);
        assert!((it.speed - before).abs() < 4.0 * STEP, "from {before} to {} m/s in one step, {} m before the end", it.speed, it.left);
        done += 1;
        done >= steps
    });
}

fn flat(it: Vec3) -> glam::Vec2 {
    vec2(it.x, it.z)
}

#[test]
fn both_rides_bring_him_there() {
    let Some(mut play) = block() else { return };
    for ride in [Ride::Bike, Ride::Car] {
        assert!(play.order(ride, "udin", play.feet(), GOAL));
        assert!(play.get_on(), "one may ask for that before it is there");
        until(&mut play, 60.0, |_, it| it.is_some_and(|it| it.stage == Stage::Boards && it.aboard));
        let beside = play.ride().unwrap();
        assert!(flat(beside.place).distance(flat(play.feet())) < 2.0, "{:?} stands at {}, and he at {}", ride, beside.place, play.feet());
        let (mut before, mut left): (Option<Rides>, f32) = (None, f32::MAX);
        until(&mut play, 120.0, |play, it| {
            let it = it.unwrap();
            if let Some(before) = before.filter(|before| before.stage == it.stage) {
                assert!(before.place.distance(it.place) < 0.35, "{ride:?} jumps from {} to {}", before.place, it.place);
                assert!(it.stage != Stage::Rides || it.left <= left + 0.01, "{ride:?} goes away from there: {left} m, then {} m", it.left);
                left = if it.stage == Stage::Rides { it.left } else { f32::MAX };
            }
            // Both sit there, side by side or behind each other with room for their helmets, and
            // do not float beside it.
            if it.stage == Stage::Rides {
                assert!((0.36..0.95).contains(&it.heads[0].distance(it.heads[1])), "{ride:?}: heads at {:?}", it.heads);
                assert!(it.heads.iter().all(|head| flat(*head).distance(flat(it.place)) < 0.9), "{ride:?} at {}: heads at {:?}", it.place, it.heads);
                assert!(flat(play.feet()).distance(flat(it.place)) < 0.3 && !play.status().driving);
            }
            before = Some(it);
            it.there
        });
        let there = play.ride().unwrap();
        assert!(flat(there.place).distance(flat(GOAL)) < 4.5, "{ride:?} ends at {}", there.place);
        assert!(play.get_off());
        until(&mut play, 10.0, |_, it| it.is_some_and(|it| it.stage == Stage::Waits && !it.aboard));
        assert!(flat(play.feet()).distance(flat(there.place)) < 2.2 && (play.feet().y).abs() < 0.3, "he stands at {}", play.feet());
        play.send_away();
        until(&mut play, 90.0, |_, it| it.is_none());
        assert!(!play.get_on() && !play.get_off(), "nobody is there any more");
        // Back to where he was, for the next one.
        play.person.put(KERB, 0.0);
    }
}

/// A film that follows them finds both heads where they are drawn, however long a frame takes.
#[test]
fn both_heads_go_along_in_every_frame() {
    let Some(mut play) = block() else { return };
    for ride in [Ride::Bike, Ride::Car] {
        assert!(play.order(ride, "udin", play.feet(), GOAL) && play.get_on());
        let own = |it: &Rides| it.heads.map(|head| it.turn.inverse() * (head - it.place));
        until(&mut play, 90.0, |_, it| it.is_some_and(|it| it.stage == Stage::Rides && it.speed > 7.0));
        let (first, mut most) = (own(&play.ride().unwrap()), 0.0_f32);
        for frame in 0..40 {
            // Now and then a frame takes longer.
            play.update(if frame % 3 == 0 { 0.075 } else { 0.034 }, &Controls::default());
            let now = own(&play.ride().unwrap());
            most = first.iter().zip(now).map(|(a, b)| a.distance(b)).fold(most, f32::max);
        }
        assert!(most < 0.16, "{ride:?}: a head is {most:.2} m away from where it sits");
        play.cancel_ride();
        play.person.put(KERB, 0.0);
    }
}

#[test]
fn others_make_room_where_they_begin() {
    let Some(mut play) = block() else { return };
    assert!(play.order(Ride::Bike, "udin", KERB, GOAL));
    let begins = play.ride().unwrap().place;
    // That one is somebody else from now on, right where the next one wants to begin.
    let other = play.fare.take().unwrap().key;
    assert!(play.order(Ride::Bike, "udin", KERB, GOAL));
    let again = play.ride().unwrap().place;
    assert!(again.distance(begins) < 1.0, "it begins at {again}, and not at {begins}");
    assert!(play.traffic.as_ref().unwrap().hired(other).is_none(), "both are in the same place");
    until(&mut play, 20.0, |_, it| it.is_some_and(|it| it.stage == Stage::Waits));
}

#[test]
fn nobody_jumps_off_on_the_way() {
    let Some(mut play) = block() else { return };
    assert!(play.order(Ride::Car, "tini", play.feet(), GOAL) && play.jump_ahead(120.0));
    let enter = Controls { enter: true, ..Controls::default() };
    let cars = play.cars.len();
    for _ in 0..180 {
        play.time += STEP;
        play.cheat("spawnVehicle");
        play.update(STEP, &enter);
        let it = play.ride().expect("they are on their way");
        assert!(it.aboard && it.stage == Stage::Rides && play.driving.is_none() && play.cars.len() == cars, "{it:?}");
    }
}

#[test]
fn nobody_waits_for_him_forever() {
    let Some(mut play) = block() else { return };
    assert!(play.order(Ride::Car, "tini", play.feet(), GOAL));
    until(&mut play, 60.0, |_, it| it.is_some_and(|it| it.stage == Stage::Waits));
    let mut seconds = 0.0;
    until(&mut play, 40.0, |_, it| {
        assert!(it.is_some_and(|it| it.stage == Stage::Waits), "he stands beside it, and after {seconds} s: {it:?}");
        seconds += STEP;
        seconds > 30.0
    });
    // He has walked away along the street.
    play.person.put(vec3(60.0, 0.0, -BLOCK + 5.0), 0.0);
    until(&mut play, 2.0, |_, it| it.is_none_or(|it| it.stage == Stage::Leaves));
    until(&mut play, 90.0, |_, it| it.is_none());
    assert!(!play.get_on(), "nobody is there any more");
    assert!(play.order(Ride::Bike, "udin", play.feet(), GOAL), "but he may call somebody again");
}

#[test]
fn they_stop_behind_whatever_stands_where_he_wants_to_go() {
    let Some(mut play) = block() else { return };
    let make = play.makes.iter().position(|it| it.kind.name.ends_with("Kogane")).expect("there is one");
    let parked = GOAL - Vec3::X * 2.0;
    play.put(make, parked, 0.0, [200, 0, 0]);
    assert!(play.order(Ride::Car, "tini", play.feet(), GOAL) && play.jump_ahead(80.0));
    until(&mut play, 45.0, |_, it| it.is_some_and(|it| it.there));
    let there = play.ride().unwrap();
    let away = flat(there.place).distance(flat(parked));
    assert!((5.0..19.0).contains(&away) && (there.place.x - parked.x).abs() < 1.5, "it stands at {}, {away} m from the other one", there.place);
    assert!(play.get_off());
    until(&mut play, 10.0, |_, it| it.is_some_and(|it| it.stage == Stage::Waits && !it.aboard));
    assert!(flat(play.feet()).distance(flat(parked)) > 3.0, "he stands at {}", play.feet());
}

#[test]
fn whoever_stands_in_a_wall_after_a_ride_gets_out_beside_it() {
    let Some(mut play) = block() else { return };
    (0..60).for_each(|_| play.update(STEP, &Controls::default()));
    // Far from where he has been free before.
    let there = KERB + Vec3::X * 30.0;
    let stone = crate::Obstacle::Stone { middle: there + vec3(0.3, 0.5, 0.0), half: vec3(0.4, 0.8, 0.4), turn: glam::Quat::IDENTITY };
    play.set_plants(flat(there), &[stone]);
    play.person.put(there, 0.0);
    (0..150).for_each(|_| play.update(STEP, &Controls::default()));
    let away = flat(play.feet()).distance(flat(there));
    assert!((0.15..2.0).contains(&away) && (-0.05..0.2).contains(&play.feet().y), "he is {away} m from there, at {}", play.feet());
}

#[test]
fn no_cut_ends_in_front_of_a_red_light() {
    // Two big roads cross in the middle of a large block.
    let mut roads = around(200.0);
    roads.push(road(5, RoadKind::Main, 10.0, [(-200.0, 0.0), (200.0, 0.0)]));
    roads.push(road(6, RoadKind::Main, 10.0, [(0.0, -200.0), (0.0, 200.0)]));
    let Some(mut play) = beside_roads(&roads, vec3(-100.0, 0.0, -6.0)) else { return };
    assert!(play.around.land.roads.signals.iter().any(|it| it.place.length() < 5.0), "there are lights where they cross");
    assert!(play.order(Ride::Bike, "udin", play.feet(), vec3(100.0, 0.0, -6.0)));
    for left in [190.0, 160.0, 145.0, 130.0, 115.0, 100.0] {
        assert!(play.jump_ahead(left));
        play.update(STEP, &Controls::default());
        let it = play.ride().unwrap();
        assert!(it.left < left + 4.0 && it.left > left - 100.0, "{} m left, not {left}", it.left);
        assert!(it.speed > 5.0 && !(-60.0..6.0).contains(&it.place.x), "at {} with {} m/s, {left} m before the end", it.place, it.speed);
        goes_smoothly(&mut play, 150);
    }
}

#[test]
fn films_may_cut_to_any_place_on_the_way() {
    let Some(mut play) = block() else { return };
    assert!(!play.jump_ahead(50.0), "nothing was ordered");
    assert!(play.order(Ride::Bike, "udin", play.feet(), GOAL));
    for left in [150.0, 60.0, 20.0] {
        assert!(play.jump_ahead(left));
        play.update(STEP, &Controls::default());
        let it = play.ride().unwrap();
        assert!((it.left - left).abs() < 4.0, "{} m left, not {left}", it.left);
        assert!(it.speed > 3.0 && it.aboard && it.stage == Stage::Rides, "{it:?}");
        goes_smoothly(&mut play, 40);
    }
    assert!(play.jump_ahead(0.0));
    until(&mut play, 1.0, |_, it| it.is_some_and(|it| it.there));
    let there = play.ride().unwrap();
    assert!(flat(there.place).distance(flat(GOAL)) < 4.5, "it stands at {}", there.place);
}

#[test]
fn his_head_fits_into_the_helmet() {
    let Ok(people) = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")) else { return };
    let Some(person) = people.first() else { return };
    let head = person.rig.bone("Head").expect("he has a head");
    let middle = person.rig.at_rest()[head].place;
    // His hair lies flat in it, but his skull can't.
    let on_it = |it: &&studio_assets::people::Corner| {
        it.look[0] == studio_assets::people::stuff::SKIN && it.bones.iter().zip(it.weights).any(|(bone, weight)| usize::from(*bone) == head && weight > 230)
    };
    let own = person.model.corners.iter().filter(on_it).map(|it| Vec3::from(it.position) - middle);
    let mut sizes: Vec<f32> = own.filter(|it| it.y > 0.13).map(helmet::fills).collect();
    sizes.sort_by(f32::total_cmp);
    assert!(sizes.len() > 100, "only {} of his corners are in it", sizes.len());
    let at = |share: f32| sizes[(share * (sizes.len() - 1) as f32) as usize];
    println!("{} corners: half {:.3}, 95 % {:.3}, 99 % {:.3}, all {:.3}", sizes.len(), at(0.5), at(0.95), at(0.99), at(1.0));
    assert!(at(1.0) < 1.0, "his head needs one that is {:.3} times as large", at(1.0));
}

#[test]
fn helmets_fit_whoever_wears_them() {
    let Ok(crowd) = studio_assets::crowd::open(&studio_assets::library_folder().join(studio_assets::crowd::FILE)) else { return };
    for head in &crowd.wardrobe.heads {
        let body = crowd.wardrobe.bodies.iter().find(|it| it.sex == head.sex).expect("a body for every head");
        let bone = body.bones.iter().position(|it| it.name == "Head").expect("it has a head");
        let middle = body.bones[bone].at;
        let [from, to] = head.piece.levels[0];
        let corners = crowd.indices[from as usize..to as usize].iter().map(|it| &crowd.corners[(head.piece.corners + u32::from(*it)) as usize]);
        let mut sizes: Vec<f32> = corners.filter_map(|it| helmet::covers(Vec3::from(it.position) - middle)).collect();
        sizes.sort_by(f32::total_cmp);
        let needs = sizes.last().copied().unwrap_or(0.0);
        println!("{}: {needs:.3} for {} corners, {:?}", head.name, sizes.len(), helmet::fits(&head.name));
        if let Some(size) = helmet::fits(&head.name) {
            assert!(sizes.len() > 100 && needs < size - 0.004, "the hair of {} needs one of {:.3}, not {size}", head.name, needs + 0.005);
        }
    }
}

/// On a trip that he has ordered himself they talk: how he is, what they have to tell, and goodbye.
#[test]
fn whoever_drives_him_talks_with_him() {
    let Some(mut play) = block() else { return };
    let library = std::env::var_os("LIBRARY").map_or_else(studio_assets::library_folder, std::path::PathBuf::from);
    let Ok(voices) = studio_assets::voices::index(&library.join(studio_assets::voices::FILE)) else { return };
    let words = |cue: Cue| -> Vec<String> { voices.lines.iter().filter(|it| it.cue == cue.name()).map(|it| it.words.clone()).collect() };
    let [asks, fine, bye] = [Cue::HowAreYou, Cue::Fine, Cue::Bye].map(words);
    play.let_speak(voices);
    play.pocket.has_ordered(GOAL);
    assert!(play.order(Ride::Car, "joko", play.feet(), GOAL) && play.get_on());
    let mut said: Vec<(String, String)> = Vec::new();
    let mut heard = false;
    until(&mut play, 200.0, |play, it| {
        if let Some((who, words)) = play.street_talk().filter(|it| said.last().is_none_or(|last| last.1 != it.1)) {
            said.push((who.into(), words.into()));
        }
        heard |= play.chauffeur_says().is_some_and(|it| it.drives_him && play.ride().is_some_and(|ride| it.place.distance(ride.heads[0]) < 0.3));
        it.is_none_or(|it| it.stage == Stage::Leaves)
    });
    let who: Vec<&str> = said.iter().map(|it| it.0.as_str()).collect();
    assert!(heard && who.starts_with(&["Driver", "Rafael", "Driver"]) && who.len() > 3, "{said:?}");
    assert!(asks.contains(&said[0].1) && fine.contains(&said[2].1), "{said:?}");
    assert!(bye.contains(&said.last().unwrap().1), "{said:?}");
}

#[test]
fn he_grumbles_about_a_job_in_a_car_as_well() {
    let Some(mut play) = block() else { return };
    assert!(play.order(Ride::Car, "joko", play.feet(), GOAL) && play.get_on());
    until(&mut play, 60.0, |_, it| it.is_some_and(|it| it.stage == Stage::Rides));
    assert_eq!(play.street_talk(), None);
    play.streets.as_mut().unwrap().has_job(0.5);
    until(&mut play, 1.0, |play, _| play.street_talk().is_some_and(|it| it.0 == "Rafael"));
}
