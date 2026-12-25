//! Lets the traffic around a place of the island run without a window, as fast as it
//! can, and reports how well it goes: who stands for how long, whether anybody drives
//! into anybody, leaves the road or brakes too hard.
//! `cargo run --release -p studio-play --example traffic -- 20,1040 60 [lines.csv]`
//! With `PEOPLE=1` there are people as well, and it reports whom the cars run over.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::{Vec2, Vec3, vec2};
use studio_core::*;
use studio_play::{Controls, Land, Make, Play, STEP, Start};
use studio_town::Settled;

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let numbers = |word: &str| word.split(',').filter_map(|it| it.trim().parse::<f32>().ok()).collect::<Vec<_>>();
    let seconds: f32 = words.get(1).and_then(|it| it.parse().ok()).unwrap_or(60.0);
    let started = Instant::now();
    let gpu = Gpu::open().expect("a GPU");
    let scene = Scene::island();
    let network = Arc::new(Network::of(&scene));
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&network);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    let heights = terrain.heights_now(&gpu).clone();
    let garage = studio_assets::library_folder().join(studio_assets::garage::FILE);
    let cars = studio_assets::garage::Garage::open(&garage).and_then(|mut it| it.cars());
    println!("ready after {:.1} s", started.elapsed().as_secs_f32());
    let makes = cars.map_or_else(|_| vec![Make::stand_in()], |it| Make::all(&it));
    let crowd = studio_assets::library_folder().join(studio_assets::crowd::FILE);
    let crowd = std::env::var_os("PEOPLE").and_then(|_| studio_assets::crowd::wardrobe(&crowd).ok());
    let looks = crowd.map_or_else(Vec::new, |it| it.looks(1));
    // People only are where houses are, which takes a while longer.
    let settled = if looks.is_empty() { Settled::default() } else { Settled::new(&scene, &network, &heights, &[]) };
    let network = if looks.is_empty() { network } else { settled.roads.clone() };
    let (settled, heights) = (Arc::new(settled), Arc::new(heights));

    // Every metre of every road, to look up who is on one. Unlike the network's own
    // lookup it knows of tunnels.
    let mut streets: Streets = HashMap::new();
    for way in network.ways.iter().filter(|it| !it.river && !it.path) {
        for along in (0..=way.course.length as usize).map(|it| it as f32) {
            let at = way.course.at(along);
            streets.entry(tile(at.place)).or_default().push((at.place, at.height, way.half_at(along)));
        }
    }
    let (words, numbers, network, heights, makes, scene) = (&words, &numbers, &network, &heights, &makes, &scene);
    let (looks, settled) = (&looks, &settled);
    let streets = &streets;
    let watch = &|place: &str| -> String {
        let place = numbers(place);
        let place = vec2(place[0], place[1]);
        let mut report = String::new();
        let land = Land {
            heights: heights.clone(),
            roads: network.clone(),
            settled: settled.clone(),
            sea: scene.sea,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let high = land.ground(place);
        let eye = Vec3::new(place.x, high + 2.0, place.y);
        // With `RAM=20,0;15,90` the player drives into somebody every ten seconds, that
        // fast in metres a second and from that many degrees to the left of ahead.
        let rams: Vec<Vec<f32>> = std::env::var("RAM").iter().flat_map(|it| it.split(';')).map(numbers).collect();
        let forward = Vec3::new(0.7, -0.6, 0.7).normalize();
        let start = if rams.is_empty() { Start::Looking { eye, forward } } else { Start::Riding { eye, forward } };
        let mut play = Play::new(land, start);
        play.bring(makes.clone());
        play.populate(looks.clone());
        while play.status().loading {
            play.update(STEP, &Controls::default());
            std::thread::sleep(Duration::from_millis(1));
        }
        let started = Instant::now();
        let mut lines = String::new();
        let mut trouble: HashMap<String, (usize, String)> = HashMap::new();
        let (mut speeds, mut count, mut held) = (0.0, 0, 0);
        let mut longest: HashMap<u32, (f32, String)> = HashMap::new();
        let mut note = |what: &str, how: String| {
            let it = trouble.entry(what.to_owned()).or_insert((0, how));
            it.0 += 1;
        };
        let steps = (seconds / STEP) as usize;
        let mut run_over = 0;
        for step in 0..steps {
            play.time += STEP;
            play.update(STEP, &Controls::default());
            if !rams.is_empty() && step % 600 == 299 {
                let ram = &rams[step / 600 % rams.len()];
                let hit = play.ram(ram[0], ram.get(1).map_or(0.0, |it| it.to_radians()), "");
                report += &format!("  {:.0} s: rams at {:.0} km/h from {:?} degrees: {hit:?}\n", step as f32 * STEP, 3.6 * ram[0], ram.get(1));
            }
            if !rams.is_empty() && step % 60 == 0 {
                play.crashed().iter().for_each(|it| report += &format!("  {:.0} s: {it}\n", step as f32 * STEP));
            }
            if step % 15 != 0 {
                continue;
            }
            let time = step as f32 * STEP;
            let told: Vec<String> = play.tell_of_streets();
            if play.fallen()[3] > run_over {
                run_over = play.fallen()[3];
                let fallen = told.iter().filter(|it| it.contains(",fall,"));
                note("ran somebody over", format!("{} after {time:.1} s", fallen.cloned().collect::<Vec<_>>().join(" | ")));
            }
            let of_cars: Vec<&String> = told.iter().filter(|it| it.starts_with("car,")).collect();
            let cars: Vec<Vec<f32>> = of_cars.iter().map(|it| numbers(it)).collect();
            for line in &told {
                lines.push_str(&format!("{time:.2},{line}\n"));
            }
            for (index, it) in cars.iter().enumerate() {
                // key, x, y, z, heading, speed, waits, push
                let [key, x, y, z, heading, speed, waits, push] = it[..] else { continue };
                let at = vec2(x, z);
                speeds += speed;
                count += 1;
                held += usize::from(speed < 0.3);
                let longest = longest.entry(key as u32).or_default();
                if waits > longest.0 {
                    let why = of_cars[index].split(',').nth(7).unwrap_or_default();
                    *longest = (waits, format!("{key} {waits:.0} s, {why} at {x:.0}, {z:.0}"));
                }
                if push < -5.0 {
                    note("brakes hard", format!("{key} at {x:.0}, {z:.0} after {time:.1} s"));
                }
                // The middle of a car is on a road, and half of its width as well.
                if on_road(streets, at, y - 0.5) > -0.7 {
                    let [near_x, near_z] = [x, z].map(|it| 12.0 * (it / 12.0).round());
                    let out = on_road(streets, at, y - 0.5) + 0.85;
                    note(&format!("off the road near {near_x}, {near_z}"), format!("{key} at {x:.1}, {z:.1} by {out:.2} m after {time:.1} s"));
                }
                for other in &cars[index + 1..] {
                    if (other[2] - y).abs() < 1.5 && overlap((at, heading), (vec2(other[1], other[3]), other[4])) {
                        note("in each other", format!("{key} and {} at {x:.0}, {z:.0} after {time:.1} s", other[0]));
                    }
                }
            }
        }
        report += &format!(
            "{place}: {} cars and {} people, {:.1} m/s on average, {:.0} % of the time standing, {:.2} ms a step, {:.1} s in all\n",
            play.crowded()[1],
            play.crowded()[0],
            speeds / count.max(1) as f32,
            100.0 * held as f32 / count.max(1) as f32,
            play.timing.average(),
            started.elapsed().as_secs_f32(),
        );
        let mut longest: Vec<(f32, String)> = longest.into_values().filter(|it| it.0 > 12.0).collect();
        longest.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, how) in longest.iter().take(8) {
            report += &format!("  waited long without a red light: {how}\n");
        }
        if !longest.is_empty() {
            let cars: Vec<String> = play.own_cars().iter().map(|it| format!("{:.0}, {:.0}", it.x, it.z)).collect();
            report += &format!("  cars that nobody drives are at {}\n", cars.join("; "));
        }
        for (what, (times, first)) in &trouble {
            report += &format!("  {what}: {times} times, first {first}\n");
        }
        if let Some(file) = words.get(2) {
            for (index, line) in play.lay_out_traffic(90.0).iter().enumerate() {
                for (at, most) in line {
                    lines.push_str(&format!("lane,{index},{:.2},{:.2},{most:.1}\n", at.x, at.y));
                }
            }
            for way in network.ways.iter().filter(|it| !it.river && !it.path) {
                for step in 0..=(way.course.length / 1.5) as usize {
                    let at = way.course.at(1.5 * step as f32);
                    if at.place.distance(place) < 300.0 {
                        lines.push_str(&format!("road,{:.2},{:.2},{:.2},{:.2}\n", at.place.x, at.place.y, way.half_at(1.5 * step as f32), way.median));
                    }
                }
            }
            std::fs::write(file, lines).expect("a place for the lines");
        }
        report
    };
    let places: Vec<&str> = words.first().map_or("20,1040", String::as_str).split(';').collect();
    for some in places.chunks(4) {
        std::thread::scope(|scope| {
            let runs: Vec<_> = some.iter().map(|&place| scope.spawn(move || watch(place))).collect();
            runs.into_iter().for_each(|it| print!("{}", it.join().expect("a report")));
        });
    }
}

type Streets = HashMap<[i32; 2], Vec<(Vec2, f32, f32)>>;

fn tile(at: Vec2) -> [i32; 2] {
    [(at.x / 16.0).floor() as i32, (at.y / 16.0).floor() as i32]
}

/// How far a place at a height is outside of all roads, in metres, negative on one.
fn on_road(streets: &Streets, at: Vec2, height: f32) -> f32 {
    let [x, y] = tile(at);
    (-1..=1)
        .flat_map(|dx| (-1..=1).map(move |dy| [x + dx, y + dy]))
        .filter_map(|it| streets.get(&it))
        .flatten()
        .filter(|it| (it.1 - height).abs() < 1.5)
        .fold(f32::MAX, |edge, it| edge.min(it.0.distance(at) - it.2))
}

/// Whether two cars of the usual size are in each other.
fn overlap(a: (Vec2, f32), b: (Vec2, f32)) -> bool {
    let half = vec2(0.80, 1.95);
    let axes = |heading: f32| {
        let ahead = vec2(heading.sin(), -heading.cos());
        [right_of(ahead), ahead]
    };
    let (one, two) = (axes(a.1), axes(b.1));
    let apart = b.0 - a.0;
    one.iter().chain(&two).all(|&axis| {
        let reach = |own: [Vec2; 2]| half.x * own[0].dot(axis).abs() + half.y * own[1].dot(axis).abs();
        apart.dot(axis).abs() < reach(one) + reach(two)
    })
}
