//! What the police do about the player, without a window, second by second.
//! `cargo run --release -p studio-play --example wanted -- "20,1040;1128,-2247" stands,leaves,steals 2`
//! `stands` waits for them on foot, `runs` runs in wide circles, `leaves` is outside of where they look
//! for him before they come, `sits` waits for them in a car that stands, `steals` takes a car and stays
//! in it, `boxes` hits whoever stands there with nothing but clicks, `drives` goes along with the
//! autopilot, `hides` goes to the closest place around where nobody finds him and stays there. The number at the end is how badly they want him, from 1 to 5. With `DARK=1` it is night.

use std::collections::HashMap;
use std::fmt::Write;
use std::sync::Arc;
use std::time::Duration;

use glam::{Vec2, Vec3Swizzles, vec2, vec3};
use studio_core::*;
use studio_play::crowd::Social;
use studio_play::{Controls, Land, Make, Out, Play, Route, STEP, Start};
use studio_town::Settled;

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let gpu = Gpu::open().expect("a GPU");
    let scene = Scene::island();
    let network = Arc::new(Network::of(&scene));
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&network);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    let heights = terrain.heights_now(&gpu).clone();
    let pools: Vec<Pool> = scene.lakes.iter().filter_map(|lake| lake.fill(&heights, scene.sea)).collect();
    let settled = Arc::new(Settled::new(&scene, &network, &heights, &pools));
    let heights = Arc::new(settled.ground(&heights));
    let library = studio_assets::library_folder();
    let cars = studio_assets::garage::Garage::open(&library.join(studio_assets::garage::FILE)).and_then(|mut it| it.cars());
    let makes = cars.map_or_else(|_| vec![Make::stand_in()], |it| Make::all(&it));
    let looks = studio_assets::crowd::wardrobe(&library.join(studio_assets::crowd::FILE)).map_or_else(|_| Vec::new(), |it| it.looks(1));
    let people = studio_assets::people::open(&library.join("people.pack")).expect("people");
    let rig = people[0].rig.clone();
    println!("{} makes, {} looks", makes.len(), looks.len());

    let begin = |place: Vec2, road: Option<&str>| -> Play {
        let roads = settled.roads.clone();
        let land = Land { heights: heights.clone(), roads: roads.clone(), settled: settled.clone(), sea: scene.sea, pools: pools.clone(), swell: Swell::default() };
        let start = match road {
            Some(name) => {
                let ids: Vec<_> = scene.roads.iter().filter(|it| it.name == name).map(|it| it.id).collect();
                let ways: Vec<usize> = roads.ways.iter().enumerate().filter(|(_, it)| ids.contains(&it.id)).map(|(index, _)| index).collect();
                Start::Drive { route: Route::through(&roads, &ways), name: name.into() }
            }
            None => Start::Riding { eye: vec3(place.x, land.ground(place) + 2.0, place.y), forward: vec3(0.7, -0.2, 0.7).normalize() },
        };
        let mut play = Play::new(land, start);
        play.bring(makes.clone());
        play.populate(looks.clone());
        assert!(play.embody(0, rig.clone()));
        while play.status().loading {
            play.update(STEP, &Controls::default());
            std::thread::sleep(Duration::from_millis(1));
        }
        if road.is_none() {
            play.put_on_road(place);
        }
        play.dark = std::env::var("DARK").is_ok();
        play
    };
    let places: Vec<&str> = words.first().map_or("20,1040", String::as_str).split(';').collect();
    let what: Vec<&str> = words.get(1).map_or("stands,leaves,steals", String::as_str).split(',').collect();
    let levels: Vec<usize> = words.get(2).map_or("1", String::as_str).split(',').filter_map(|it| it.parse().ok()).collect();
    let mut runs = Vec::new();
    for place in &places {
        for what in &what {
            runs.extend(levels.iter().map(|level| (*place, *what, *level)));
        }
    }
    let begin = &begin;
    for some in runs.chunks(3) {
        std::thread::scope(|scope| {
            let runs: Vec<_> = some.iter().map(|&(place, what, level)| {
                scope.spawn(move || {
                    let numbers: Vec<f32> = place.split(',').filter_map(|it| it.trim().parse().ok()).collect();
                    let road = (what == "drives").then_some(place);
                    let at = if let [x, z] = *numbers { vec2(x, z) } else { Vec2::ZERO };
                    format!("== {what} at {place}, wanted {level}\n{}", act(&mut begin(at, road), at, what, level))
                })
            }).collect();
            runs.into_iter().for_each(|it| print!("{}", it.join().expect("a report")));
        });
    }
}

fn wait(play: &mut Play, seconds: f32) {
    for _ in 0..(seconds / STEP) as usize {
        play.time += STEP;
        play.update(STEP, &Controls::default());
    }
}

fn act(play: &mut Play, at: Vec2, what: &str, level: usize) -> String {
    let mut told = String::new();
    wait(play, 4.0);
    let mut victim = None;
    match what {
        "stands" | "leaves" | "runs" | "hides" => {
            play.put_down(at, 0.0);
            wait(play, 1.0);
        }
        "steals" => {
            let _ = writeln!(told, "  takes a car: {}", play.steal(""));
        }
        "boxes" => victim = play.meet(1.6, true),
        _ => {}
    }
    let begun = play.status().place;
    if ["stands", "leaves", "runs", "sits", "drives", "hides"].contains(&what) {
        (0..level).for_each(|_| drop(play.cheat("callPolice")));
    }
    if what == "hides" {
        wait(play, 1.6);
        let mut around = (0..90).map(|it| at + Vec2::from_angle(it as f32 * 2.4) * (8.0 + 0.5 * it as f32));
        let found = around.find(|place| {
            play.put_down(*place, 0.0);
            wait(play, 0.2);
            play.wanted().is_some_and(|it| it.hides)
        });
        let _ = writeln!(told, "  hides at {found:.1?}");
    }
    let mut was = String::new();
    let (mut gone, mut slow, mut quiet) = (false, 0.0_f32, 0.0);
    for step in 0..(if what == "drives" { 90.0 } else { 75.0 } / STEP) as usize {
        play.time += STEP;
        let punch = what == "boxes" && step > 60 && step % 22 == 0 && step < 1200;
        let runs = what == "runs";
        let go = if runs { vec2(0.0, 1.0) } else { Vec2::ZERO };
        let look = if runs { vec2(0.004, 0.0) } else { Vec2::ZERO };
        let started = std::time::Instant::now();
        play.update(STEP, &Controls { social: Social { punch, ..Social::default() }, go, run: runs, look, ..Controls::default() });
        slow = slow.max(started.elapsed().as_secs_f32() * 1000.0);
        // Once they want nothing from him any more there is not much to see.
        quiet = if play.wanted().is_none() && play.ending().is_none() { quiet + STEP } else { 0.0 };
        if !was.is_empty() && !was.contains("wanted 0") && quiet > 0.0 {
            gone = true;
        }
        if gone && quiet > 3.0 {
            break;
        }
        let now = play.status();
        let wanted = play.wanted();
        let patrols = play.patrols();
        if what == "leaves" && step == 180 {
            // Somewhere else on the road, out of their sight.
            let there = now.place + Vec2::from_angle(1.0) * (wanted.map_or(0.0, |it| it.reach) + 60.0);
            play.put_down(there, 0.0);
            let _ = writeln!(told, "  {:5.1} s: he is somewhere else now", step as f32 * STEP);
        }
        // Everything that has changed, or once in two seconds.
        let mut out: HashMap<&str, usize> = HashMap::new();
        for it in &patrols {
            let name = match it.out {
                Out::Car => "cars",
                Out::Scooter => "scooters",
                Out::OnFoot => "on foot",
                Out::Helicopter => "helicopter",
            };
            *out.entry(name).or_default() += 1;
        }
        let mut out: Vec<String> = out.into_iter().map(|(name, count)| format!("{count} {name}")).collect();
        out.sort();
        let state = format!(
            "wanted {} {}{}{}{}{}{}, {}",
            wanted.map_or(0, |it| it.level),
            if wanted.is_some_and(|it| it.seen) { "seen " } else { "" },
            if wanted.is_some_and(|it| it.hides) { "hidden " } else { "" },
            if now.driving { "drives " } else { "" },
            if play.is_down() { "lies " } else { "" },
            if play.is_grabbed().is_some() { "is grabbed " } else { "" },
            play.ending().map_or(String::new(), |it| format!("{:?} {}", it.how, if it.cost.is_some() { "there" } else { "" })),
            out.join(", "),
        );
        if state != was || step % if what == "boxes" { 30 } else { 180 } == 0 {
            let closest = patrols.iter().map(|it| it.place.distance(now.place)).fold(999.0, f32::min);
            let _ = writeln!(
                told,
                "  {:5.1} s: {state}; closest {closest:.0} m, left {:.2}, held {:.2}, health {}, {:.0} km/h, {:.0} m from the beginning{}",
                step as f32 * STEP,
                wanted.map_or(0.0, |it| it.left),
                wanted.map_or(0.0, |it| it.held),
                play.health().map_or("-".into(), |it| format!("{it:.2}")),
                now.speed,
                now.place.distance(begun),
                play.street_hud().fight.map_or(String::new(), |it| format!(", fight {it:.2?}")),
            );
            was = state;
            if std::env::var_os("DEBUG").is_some() {
                play.tell_of_police().iter().for_each(|it| told.push_str(&format!("             {it}\n")));
                let numbers = |it: &str| it.split(',').filter_map(|it| it.trim().parse().ok()).collect::<Vec<f32>>();
                let near = |it: &&String| numbers(it).windows(3).any(|at| vec2(at[0], at[2]).distance(now.place) < 7.0);
                play.tell_of_streets().iter().filter(near).for_each(|it| told.push_str(&format!("             : {it}\n")));
            }
        }
    }
    if let Some(number) = victim {
        let _ = writeln!(told, "  he had met {number}; fallen, lying, rising, hit: {:?}", play.fallen());
    }
    let _ = writeln!(told, "  has {}; the slowest step took {slow:.1} ms, {:.2} on average", play.pocket.purse.rusos(), play.timing.average());
    let _ = play.last_hit().xz();
    told
}
