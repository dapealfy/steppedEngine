//! Lets a car drive itself between places of the island without a window, as fast as that can be calculated, and films it on
//! the way. Tells how that went: how long it took, where it stood and why, how well it kept to its lane, what it touched, and
//! what the camera did.
//! `cargo run --release -p studio-play --example cinema -- 8 [first]` does that for 8 ways between places by chance.
//! `WITH=rimba,lebah` takes these vehicles by turns, `FROM=x,y,degrees` and `TO=x,y` one certain way, `LONGEST=60` is over
//! after that many seconds, and `LINES=1` tells it second by second.

use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::*;
use studio_play::{Controls, Land, Make, Play, STEP, Start};
use studio_town::Settled;

/// Numbers by chance, the same ones each time.
struct Chance(u64);

impl Chance {
    /// From 0 to 1 (SplitMix64).
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (self.0 ^ self.0 >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ mixed >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((mixed ^ mixed >> 31) >> 40) as f32 / (1_u64 << 24) as f32
    }
}

/// Whether one can drive on it at all.
fn is_open(way: &Way) -> bool {
    !way.river && !way.path && way.half >= 2.05
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let told = |name: &str| std::env::var(name).unwrap_or_default();
    let numbers = |text: String| -> Vec<f32> { text.split(',').filter_map(|it| it.trim().parse().ok()).collect() };
    let count: u64 = words.first().and_then(|it| it.parse().ok()).unwrap_or(4);
    let first: u64 = words.get(1).and_then(|it| it.parse().ok()).unwrap_or(0);
    let started = Instant::now();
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
    println!("ready after {:.1} s", started.elapsed().as_secs_f32());
    let (with, from, to) = (told("WITH"), numbers(told("FROM")), numbers(told("TO")));
    let rides = |seed: u64| -> String {
        let mut chance = Chance(seed << 32);
        let land = Land {
            heights: heights.clone(),
            roads: settled.roads.clone(),
            settled: settled.clone(),
            sea: scene.sea,
            pools: pools.clone(),
            swell: Swell::default(),
        };
        // Any place on any road that one can drive on.
        let roads: Vec<usize> = (0..land.roads.ways.len()).filter(|&it| is_open(&land.roads.ways[it])).collect();
        let long: f32 = roads.iter().map(|&it| land.roads.ways[it].course.length).sum();
        let mut anywhere = || {
            let mut left = long * chance.next();
            let way = roads.iter().find(|&&it| {
                left -= land.roads.ways[it].course.length;
                left <= 0.0
            });
            let road = &land.roads.ways[*way.unwrap_or(&roads[0])];
            (road.course.at(road.course.length * chance.next()).place, chance.next(), chance.next())
        };
        let (start, turned, wild) = anywhere();
        let (mut goal, _, far) = anywhere();
        let mut near = start.distance(goal);
        for _ in 0..40 {
            if (600.0..2600.0).contains(&near) {
                break;
            }
            goal = anywhere().0;
            near = start.distance(goal);
        }
        // Now and then the marker is somewhere beside the road.
        goal += Vec2::from_angle(far * 40.0) * if far > 0.6 { 30.0 * far } else { 0.0 };
        let start = if let [x, y, ..] = from[..] { vec2(x, y) } else { start };
        let turned = from.get(2).map_or(turned * TAU, |it| it.to_radians());
        let goal = if let [x, y] = to[..] { vec2(x, y) } else { goal };
        let eye = vec3(start.x, land.ground(start) + 2.0, start.y);
        let mut play = Play::new(land, Start::Riding { eye, forward: vec3(turned.sin(), -0.2, -turned.cos()).normalize() });
        play.bring(makes.clone());
        let names: Vec<&str> = with.split(',').collect();
        if !with.is_empty() {
            play.begin_with(names[seed as usize % names.len()]);
        }
        play.populate(looks.clone());
        play.shuffle_traffic(seed);
        while play.status().loading {
            play.update(STEP, &Controls::default());
            std::thread::sleep(Duration::from_millis(1));
        }
        if from.is_empty() {
            play.put_on_road(start);
        }
        drive(&mut play, seed, goal, if from.is_empty() { wild } else { 0.0 })
    };
    let rides = &rides;
    let seeds: Vec<u64> = (first..first + count).collect();
    for some in seeds.chunks(4) {
        std::thread::scope(|scope| {
            let runs: Vec<_> = some.iter().map(|&seed| scope.spawn(move || rides(seed))).collect();
            runs.into_iter().for_each(|it| print!("{}", it.join().unwrap_or_else(|_| "  it broke\n".to_owned())));
        });
    }
    println!("{:.1} s in all", started.elapsed().as_secs_f32());
}

/// One way to a marker. `wild` is how it begins: somebody drives about for a while, on and off the road.
fn drive(play: &mut Play, seed: u64, goal: Vec2, wild: f32) -> String {
    let lines = std::env::var_os("LINES").is_some();
    let longest: f32 = std::env::var("LONGEST").ok().and_then(|it| it.parse().ok()).unwrap_or(600.0);
    let step = |play: &mut Play, controls: &Controls| {
        let before = Instant::now();
        play.time += STEP;
        play.update(STEP, controls);
        before.elapsed().as_secs_f32() * 1000.0
    };
    (0..120).for_each(|_| _ = step(play, &Controls::default()));
    let kind = play.tell_of_streets().iter().filter_map(|it| it.strip_prefix("own,").and_then(|it| it.split(',').next_back()).map(str::to_owned)).next().unwrap_or_default();
    for count in 0..(wild * 420.0) as usize {
        let steer = if count % 160 < 80 { 1.4 * wild - 0.7 } else { 0.7 - 1.4 * wild };
        step(play, &Controls { go: vec2(steer, if count % 300 < 240 { 0.8 } else { -1.0 }), ..Controls::default() });
    }
    // Some of them let the car stand first.
    if wild > 0.35 {
        (0..90).for_each(|_| _ = step(play, &Controls { space: true, ..Controls::default() }));
    }
    let begins = play.status();
    let hits = play.fallen()[3];
    play.set_cinematic(true);
    play.set_marker(Some(goal));
    play.drive_to_marker();
    let mut report = format!("{seed} {kind}: from {:.0} at {:.0}° to {goal:.0}, ", begins.place, begins.heading.to_degrees());
    if !play.drives_itself() {
        return report + &format!("does not begin: {}\n", play.autodrive_line().unwrap_or_default().0);
    }
    report += &format!("{:.0} m by the map, ", play.directions(goal).map_or(0.0, |it| it.metres));
    let (mut time, mut far, mut last) = (0.0, 0.0, begins.place);
    let (mut slowest, mut filmed) = (0.0_f32, 0);
    // How many steps it was up to something, how far off its lane it was on average and at most, and where.
    let mut does: BTreeMap<String, usize> = BTreeMap::new();
    let (mut off, mut most) = ((0.0, 0), (0.0_f32, String::new()));
    let mut stood: Vec<(f32, String)> = Vec::new();
    let mut touched: BTreeMap<u128, (usize, String)> = BTreeMap::new();
    let mut shots: Vec<(String, f32)> = Vec::new();
    let mut walled = 0;
    let (mut hit, mut fallen) = (hits, Vec::new());
    while play.drives_itself() && time < longest {
        slowest = slowest.max(step(play, &Controls::default()));
        time += STEP;
        let status = play.status();
        far += status.place.distance(last);
        last = status.place;
        let told = play.tell_of_autodrive().unwrap_or_default();
        let words: Vec<&str> = told.split(',').collect();
        let [what, _, aside, ..] = words[..] else { break };
        let why = words.get(10).copied().unwrap_or_default();
        *does.entry(what.to_owned()).or_default() += 1;
        let here = format!("{:.0} after {time:.0} s", status.place);
        if what == "drives" {
            let aside = aside.parse::<f32>().unwrap_or(0.0);
            off = (off.0 + aside.abs(), off.1 + 1);
            if aside.abs() > most.0.abs() {
                most = (aside, here.clone());
            }
        }
        if status.speed < 1.0 {
            match stood.last_mut().filter(|it| it.1.starts_with(&format!("{what} {why}"))) {
                Some(it) => it.0 += STEP,
                None => stood.push((STEP, format!("{what} {why} at {here}"))),
            }
        } else if stood.last().is_some_and(|it| !it.1.is_empty()) {
            stood.push((0.0, String::new()));
        }
        if play.fallen()[3] > hit {
            hit = play.fallen()[3];
            // Whoever is hit far away from him has met somebody else.
            let at = play.last_hit();
            fallen.push(format!("{:.0} m away at {here}, {what} {why} with {:.0} km/h", vec2(at.x, at.z).distance(status.place), status.speed));
        }
        for (kind, _) in play.touched() {
            let it = touched.entry(kind).or_insert((0, here.clone()));
            it.0 += 1;
        }
        // What the camera does: which shots it takes, and whether it is in a wall.
        let view = play.view();
        match play.tell_of_shot() {
            Some((shot, since, _)) => {
                filmed += 1;
                let shot = shot.split([',', '(']).take(2).collect::<Vec<_>>().join(" ");
                match shots.last_mut().filter(|it| it.0 == shot && it.1 <= since) {
                    Some(it) => it.1 = since,
                    None => shots.push((shot, since)),
                }
            }
            None if shots.last().is_none_or(|it| it.0 != "-") => shots.push(("-".into(), 0.0)),
            None => shots.last_mut().expect("a shot").1 += STEP,
        }
        let nudge = view.eye + 0.05 * (vec3(status.place.x, view.eye.y, status.place.y) - view.eye).normalize_or(Vec3::X);
        walled += usize::from(play.is_walled(view.eye, nudge));
        if lines && (time / STEP) as usize % 30 == 0 {
            println!("{seed}: {time:6.1} {:6.1} km/h {told} | {:?} | {:?}", status.speed, play.tell_of_shot(), play.touched());
        }
    }
    let away = play.status().place.distance(goal);
    let steps = (time / STEP).max(1.0);
    report += &if play.drives_itself() { format!("STILL ON THE WAY after {time:.0} s, ") } else { format!("{time:.0} s, ") };
    report += &format!("{far:.0} m, {:.0} km/h on average, ends {away:.0} m away", far / time * 3.6);
    report += &play.autodrive_line().filter(|_| !play.drives_itself()).map_or(String::new(), |it| format!(": {}", it.0));
    let share: Vec<String> = does.iter().map(|it| format!("{} {:.0} s", it.0, *it.1 as f32 * STEP)).collect();
    report += &format!("\n  {}; off its lane {:.2} m on average, {:.2} at most ({})\n", share.join(", "), off.0 / off.1.max(1) as f32, most.0, most.1);
    let stood: Vec<String> = stood.iter().filter(|it| it.0 > 3.0).map(|it| format!("{:.0} s {}", it.0, it.1)).collect();
    report += &format!("  stood {}: {}\n", stood.len(), stood.join("; "));
    let touched: Vec<String> = touched.iter().filter(|it| *it.0 != 1).map(|it| format!("{} for {} steps, first at {}", it.0, it.1.0, it.1.1)).collect();
    report += &format!("  touched {}; {} people hit: {}\n", if touched.is_empty() { "nothing".to_owned() } else { touched.join("; ") }, fallen.len(), fallen.join("; "));
    let shots: Vec<String> = shots.iter().map(|it| format!("{} {:.0}", it.0, it.1)).collect();
    report += &format!("  filmed {:.0}% of it, {walled} steps in a wall: {}\n", 100.0 * filmed as f32 / steps, shots.join(", "));
    report + &format!("  {:.2} ms a step of the physics on average, a frame took {slowest:.1} ms at most\n", play.timing.average())
}
