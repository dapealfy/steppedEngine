//! What people in the streets do about the player, without a window: stands in front of
//! somebody, walks behind them, takes a car, runs somebody over, stands in the way of a car,
//! or in front of a guest of the night club (`club`, at -905,1455). `greet` turns to somebody
//! and speaks to them whenever there is something to say, `greet:glad` and `greet:hurry` do so
//! to somebody who likes to talk or has no time, and `greet:shoved`, `greet:seen` and `greet:hit`
//! to somebody who has that against him. `list` tells who is around.
//! Tells who does and says what, second by second.
//! `cargo run --release -p studio-play --example manners -- "20,1040;1128,-2247" stare,steal,hit`

use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::sync::Arc;
use std::time::Duration;

use glam::{Vec2, vec2, vec3};
use studio_core::*;
use studio_play::crowd::{Does, Social};
use studio_play::{Controls, Land, Make, Play, STEP, Start};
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
    let voices = studio_assets::voices::index(&library.join(studio_assets::voices::FILE)).unwrap_or_default();
    println!("{} looks, {} lines", looks.len(), voices.lines.len());

    let start = |place: &str| -> (Play, Vec2) {
        let numbers: Vec<f32> = place.split(',').filter_map(|it| it.trim().parse().ok()).collect();
        let place = vec2(numbers[0], numbers[1]);
        let land = Land {
            heights: heights.clone(),
            roads: settled.roads.clone(),
            settled: settled.clone(),
            sea: scene.sea,
            pools: pools.clone(),
            swell: Swell::default(),
        };
        let eye = vec3(place.x, land.ground(place) + 2.0, place.y);
        let mut play = Play::new(land, Start::Riding { eye, forward: vec3(0.7, -0.2, 0.7).normalize() });
        play.bring(makes.clone());
        play.populate(looks.clone());
        play.let_speak(voices.clone());
        while play.status().loading {
            play.update(STEP, &Controls::default());
            std::thread::sleep(Duration::from_millis(1));
        }
        play.put_on_road(place);
        (play, place)
    };
    let places: Vec<&str> = words.first().map_or("20,1040", String::as_str).split(';').collect();
    let what: Vec<&str> = words.get(1).map_or("stare,follow,steal,hit,block,chat", String::as_str).split(',').collect();
    let runs: Vec<(&str, &str)> = places.iter().flat_map(|&place| what.iter().map(move |&what| (place, what))).collect();
    let start = &start;
    for some in runs.chunks(4) {
        std::thread::scope(|scope| {
            let runs: Vec<_> = some.iter().map(|&(place, what)| {
                scope.spawn(move || {
                    let (mut play, _) = start(place);
                    format!("== {what} at {place}\n{}", act(&mut play, what))
                })
            }).collect();
            runs.into_iter().for_each(|it| print!("{}", it.join().expect("a report")));
        });
    }
}

/// What somebody is up to, as the game tells about them.
struct Seen {
    at: Vec2,
    speed: f32,
    plan: String,
}

fn seen(play: &Play) -> HashMap<String, Seen> {
    (play.tell_of_streets().iter()).filter(|it| !it.starts_with("car,") && !it.starts_with("own,")).filter_map(|it| {
        let words: Vec<&str> = it.split(',').collect();
        let number = |index: usize| words.get(index)?.parse::<f32>().ok();
        Some((words[0].to_owned(), Seen { at: vec2(number(1)?, number(3)?), speed: number(5)?, plan: (*words.get(6)?).to_owned() }))
    }).collect()
}

fn act(play: &mut Play, what: &str) -> String {
    let mut told = String::new();
    for _ in 0..(4.0 / STEP) as usize {
        play.time += STEP;
        play.update(STEP, &Controls::default());
    }
    if what == "list" {
        let mut all: Vec<_> = seen(play).into_iter().collect();
        all.sort_by(|a, b| (&a.1.plan, a.1.at.x as i32).cmp(&(&b.1.plan, b.1.at.x as i32)));
        return all.iter().map(|(number, it)| format!("  {number:>4} {:<9} at {:.0}, {:.1} m/s\n", it.plan, it.at, it.speed)).collect();
    }
    // Those of whom everything is told. Of the others, only what they say close by.
    let mut watched: HashSet<String> = HashSet::new();
    let (mut seconds, mut go) = (30.0, Vec2::ZERO);
    // He has turned to somebody, what he could say to them last, and what was read last.
    let (mut talks, mut could, mut read) = (false, None, String::new());
    match what {
        _ if what.starts_with("greet") => {
            let met = play.meet(2.4, true);
            if let (Some(number), Some((_, how))) = (met, what.split_once(':')) {
                play.dispose(number, how);
            }
            watched.extend(met.map(|it| it.to_string()));
            talks = met.is_some();
        }
        "stare" => watched.extend(play.meet(1.25, true).map(|it| it.to_string())),
        "follow" => {
            watched.extend(play.meet(2.2, false).map(|it| it.to_string()));
            seconds = 40.0;
        }
        "steal" => {
            let _ = writeln!(told, "  takes a car: {}", play.steal(""));
        }
        "hit" => {
            let _ = writeln!(told, "  drives at {:?}", play.run_over(9.0).map(|it| it.round()));
        }
        "club" => {
            let _ = writeln!(told, "  in front of a guest: {}", play.meet_guest(1.1, 90.0));
            watched.insert("guest".to_owned());
            seconds = 45.0;
        }
        "block" => watched.extend(play.stand_in_the_way(5.0).map(|it| format!("car {it}"))),
        _ => {
            play.meet(3.0, true);
            seconds = 45.0;
        }
    }
    let mut plans: HashMap<String, String> = HashMap::new();
    let mut lines: HashSet<u64> = HashSet::new();
    let mut said: HashMap<&str, usize> = HashMap::new();
    let mut upset: HashMap<String, usize> = HashMap::new();
    let mut begun = None;
    for step in 0..(seconds / STEP) as usize {
        let time = step as f32 * STEP;
        let place = play.status().place;
        let people = seen(play);
        if what == "follow" && let Some(it) = watched.iter().next().and_then(|it| people.get(it)) {
            // Behind them at their own speed. The camera looks along the way that they go.
            let to = it.at - place;
            go = if to.length() > 2.4 { vec2(0.0, 1.0) } else if to.length() > 1.8 { vec2(0.0, 0.55) } else { Vec2::ZERO };
            play.face((to.x).atan2(-to.y));
        }
        if what == "steal" {
            // Gets in, drives off for a while, stops, and gets out again.
            let since = play.status().driving.then(|| time - *begun.get_or_insert(time));
            go = vec2(0.0, since.map_or(0.0, |it| if it < 3.0 { 0.5 } else if it < 6.0 && play.status().speed > 2.0 { -1.0 } else { 0.0 }));
        }
        if what == "hit" && time > 1.0 {
            go = vec2(0.0, if play.status().speed > 4.0 && !play.status().reverse { -1.0 } else { 0.0 });
        }
        let out = match what {
            "steal" => begun.is_some_and(|it: f32| (time - it - 8.0).abs() < 0.5 * STEP),
            "hit" => step == (7.6 / STEP) as usize,
            _ => false,
        };
        if what == "block" && step % 120 == 0 {
            let own = watched.iter().next().map(|it| it.replace("car ", "car,") + ",");
            let line = play.tell_of_streets().into_iter().find(|it| own.as_ref().is_some_and(|own| it.starts_with(own)));
            let _ = writeln!(told, "  {time:4.1} s  {line:?}, player at {place:.1}");
        }
        if out {
            let _ = writeln!(told, "  {time:4.1} s  gets out");
        }
        if begun.is_some_and(|it| it == time) {
            let _ = writeln!(told, "  {time:4.1} s  drives off");
        }
        if ["steal", "hit"].contains(&what) && let Some((number, friends)) = play.struck() {
            watched.insert(number.to_string());
            watched.extend(friends.iter().map(u32::to_string));
        }
        // With the right mouse button on them he says whatever there is to say, half a second
        // after he could.
        let says = |it: studio_play::Offer| match it.does {
            Does::Says(prompt) if it.open => Some(prompt),
            _ => None,
        };
        let can = play.prompts().and_then(|it| it.offers.into_iter().find_map(says));
        if talks && can != could.map(|it: (_, f32)| it.0) {
            could = can.map(|it| (it, time));
            let _ = writeln!(told, "  {time:4.1} s  he can {can:?}");
        }
        let greet = could.is_some_and(|it| (time - it.1 - 0.5).abs() < 0.5 * STEP);
        play.time += STEP;
        let social = Social { focus: talks, greet, ..Social::default() };
        play.update(STEP, &Controls { social, go, enter: out, ..Controls::default() });
        let now = play.street_talk().map_or_else(String::new, |(name, words)| format!("{name}: {words}"));
        if talks && now != read && !now.is_empty() {
            let _ = writeln!(told, "  {time:4.1} s  {now}");
        }
        read = now;
        for (number, it) in &people {
            let before = plans.insert(number.clone(), it.plan.clone()).unwrap_or_default();
            if before != it.plan && ["freeze", "gape", "confront", "chase", "help", "call", "pant", "wonder", "flee"].contains(&it.plan.as_str()) {
                *upset.entry(it.plan.clone()).or_default() += 1;
            }
            if before != it.plan && watched.contains(number) {
                let _ = writeln!(told, "  {time:4.1} s  {number:>4} {:<9} {:4.1} m away, {:.1} m/s", it.plan, it.at.distance(place), it.speed);
            }
        }
        for (who, key, cue, words) in play.talk_of_streets() {
            if !lines.insert(key) {
                continue;
            }
            *said.entry(cue).or_default() += 1;
            let away = people.get(&who).map_or(0.0, |it| it.at.distance(place));
            if watched.contains(&who) || away < 16.0 {
                let _ = writeln!(told, "  {time:4.1} s  {who:>4} says {cue}, {away:.1} m away: {words}");
            }
        }
    }
    let _ = writeln!(told, "  all: {upset:?}\n  said: {said:?}");
    told
}
