//! Drives at people in the streets of the island as somebody with a keyboard would,
//! without a window, and counts how many of them are hit and why the others are not.
//! Also reports whoever gets through a wall, on their feet or as they fall.
//! `cargo run --release -p studio-play --example chase -- "20,1040;1128,-2247" 120 45`
//! The last number is how fast it drives at most, in kilometres an hour. There may be
//! several. With `DREAM=1` nobody notices the car, which shows how well it is driven.

use std::collections::{HashMap, VecDeque};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::*;
use studio_play::{Controls, Land, Make, Play, STEP, Start};
use studio_town::Settled;

/// Steps until the hands do what the eyes have seen.
const REACTS: usize = 11;

/// Somebody in the street, as the game tells about them.
#[derive(Clone)]
struct Seen {
    number: u32,
    at: Vec3,
    velocity: Vec2,
    plan: String,
}

impl Seen {
    fn is_down(&self) -> bool {
        ["fall", "lie", "rise"].contains(&self.plan.as_str())
    }
}

/// Somebody at whom the car drives.
struct Chase {
    number: u32,
    since: f32,
    closest: f32,
    dodged: bool,
    /// What it was like when they were closest.
    then: String,
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let numbers = |word: &str| word.split(',').filter_map(|it| it.trim().parse::<f32>().ok()).collect::<Vec<_>>();
    let seconds: f32 = words.get(1).and_then(|it| it.parse().ok()).unwrap_or(120.0);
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
    println!("ready after {:.1} s, {} looks", started.elapsed().as_secs_f32(), looks.len());
    let drive = |place: &str, fast: f32| -> String {
        let place = numbers(place);
        let place = vec2(place[0], place[1]);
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
        while play.status().loading {
            play.update(STEP, &Controls::default());
            std::thread::sleep(Duration::from_millis(1));
        }
        play.put_on_road(place);
        chase(&mut play, seconds, fast, place)
    };
    let places: Vec<&str> = words.first().map_or("20,1040", String::as_str).split(';').collect();
    let fast: Vec<f32> = words.get(2).map_or(vec![45.0], |it| numbers(it));
    let runs: Vec<(&str, f32)> = places.iter().flat_map(|&place| fast.iter().map(move |&fast| (place, fast))).collect();
    let drive = &drive;
    for some in runs.chunks(4) {
        std::thread::scope(|scope| {
            let runs: Vec<_> = some.iter().map(|&(place, fast)| scope.spawn(move || drive(place, fast))).collect();
            runs.into_iter().for_each(|it| print!("{}", it.join().expect("a report")));
        });
    }
}

fn turn(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

fn chase(play: &mut Play, seconds: f32, fast: f32, home: Vec2) -> String {
    let started = Instant::now();
    let mut chased: Option<Chase> = None;
    let mut done: HashMap<u32, f32> = HashMap::new();
    let mut told: HashMap<String, usize> = HashMap::new();
    let mut missed: Vec<f32> = Vec::new();
    let mut eyes: VecDeque<f32> = VecDeque::from(vec![0.0; REACTS]);
    let (mut stands, mut backs, mut jams) = (0.0_f32, 0.0_f32, 0);
    let mut walks: HashMap<u32, (Vec3, String)> = HashMap::new();
    let mut limbs: HashMap<u32, Vec<Vec3>> = HashMap::new();
    let mut through: HashMap<String, (usize, String)> = HashMap::new();
    let (mut lying, mut again) = (0, 0);
    let (mut slowest, mut slow) = (0.0_f32, 0);
    let mut was: HashMap<u32, String> = HashMap::new();
    for step in 0..(seconds / STEP) as usize {
        let time = step as f32 * STEP;
        let people: Vec<Seen> = (play.tell_of_streets().iter())
            .filter(|it| !it.starts_with("car,"))
            .filter_map(|it| {
                let mut words = it.split(',');
                let number = words.next()?.parse().ok()?;
                let [x, y, z, heading, speed] = [(); 5].map(|_| words.next().and_then(|it| it.parse::<f32>().ok()).unwrap_or(0.0));
                let velocity = vec2(heading.sin(), -heading.cos()) * speed;
                Some(Seen { number, at: vec3(x, y, z), velocity, plan: words.next()?.to_owned() })
            })
            .collect();
        for it in &people {
            let before = was.insert(it.number, it.plan.clone()).unwrap_or_default();
            lying += usize::from(it.plan == "lie" && before != "lie");
            again += usize::from(it.plan == "fall" && ["lie", "rise"].contains(&before.as_str()));
        }
        // Whether anybody went through a wall in the last tenth of a second.
        if step % 6 == 0 {
            let mut now = HashMap::new();
            for it in &people {
                let middle = it.at + Vec3::Y * if it.is_down() { 0.35 } else { 1.0 };
                if let Some((before, plan)) = walks.get(&it.number)
                    && plan == &it.plan
                    && it.plan != "fall"
                    && before.distance(middle) < 3.0
                    && play.is_walled(*before, middle)
                {
                    let note = through.entry(format!("{} through a wall", it.plan)).or_insert((0, format!("{} at {:.1} after {time:.1} s", it.number, it.at)));
                    note.0 += 1;
                    if std::env::var_os("WALLS").is_some() {
                        println!("{home} {fast}: {} {} from {before:.2} to {middle:.2} after {time:.1} s", it.number, it.plan);
                    }
                }
                now.insert(it.number, (middle, it.plan.clone()));
            }
            walks = now;
        }
        let falls: HashMap<u32, Vec<Vec3>> = play.limbs().into_iter().collect();
        for (number, pieces) in &falls {
            let Some(before) = limbs.get(number) else { continue };
            for (piece, (a, b)) in before.iter().zip(pieces).enumerate() {
                if play.is_walled(*a, *b) {
                    let what = if piece < 3 { "body" } else { "limb" };
                    let speed = a.distance(*b) / STEP;
                    let note = through.entry(format!("falling {what} through a wall")).or_insert((0, format!("{number} at {b:.1} with {speed:.1} m/s after {time:.1} s")));
                    note.0 += 1;
                    if std::env::var_os("WALLS").is_some() && note.0 < 12 {
                        println!("{home} {fast}: {number} piece {piece} from {a:.2} to {b:.2}, chest {:.2}, after {time:.1} s, car at {:.1} with {:.1} km/h", pieces[1], play.status().place, play.status().speed);
                    }
                }
            }
        }
        limbs = falls;

        let status = play.status();
        let (place, speed) = (status.place, status.speed);
        let flat = |it: Vec3| vec2(it.x, it.z);
        let level = people.iter().map(|it| it.at).min_by(|a, b| flat(*a).distance(place).total_cmp(&flat(*b).distance(place)));
        let eye = vec3(place.x, level.map_or(0.0, |it| it.y) + 1.05, place.y);
        let angle = |to: Vec2| turn(status.heading, (to.x - place.x).atan2(place.y - to.y));
        if let Some(it) = &mut chased {
            it.since += STEP;
            let target = people.iter().find(|one| one.number == it.number);
            let away = target.map_or(f32::MAX, |one| flat(one.at).distance(place));
            if let Some(one) = target.filter(|_| away < it.closest) {
                let (sin, cos) = status.heading.sin_cos();
                let apart = flat(one.at) - place;
                let (ahead, right) = (apart.dot(vec2(sin, -cos)), apart.dot(vec2(cos, sin)));
                it.then = format!("{ahead:.1} m ahead, {right:.1} m to the right, car {speed:.0} km/h, they {} at {:.1} m/s, {time:.1} s, {:.0}, {:.0}", one.plan, one.velocity.length(), one.at.x, one.at.z);
            }
            it.closest = it.closest.min(away);
            let mut end = None;
            match target {
                Some(one) if one.is_down() => end = Some("hit".to_owned()),
                None => end = Some("gone".to_owned()),
                Some(one) => {
                    it.dodged |= one.plan == "dodge";
                    let behind = angle(flat(one.at)).abs() > 0.5 * PI && away < 12.0;
                    if behind {
                        missed.push(it.closest);
                        if std::env::var_os("MISSES").is_some() {
                            println!("{home} {fast}: missed, {}", it.then);
                        }
                        end = Some(if it.dodged { "missed, stepped aside" } else { "missed" }.to_owned());
                    } else if it.since > 9.0 {
                        end = Some("not reached".to_owned());
                    }
                }
            }
            if let Some(end) = end {
                *told.entry(end).or_default() += 1;
                done.insert(it.number, time);
                chased = None;
            }
        }
        if chased.is_none() && backs <= 0.0 {
            let fits = |it: &&Seen| {
                let away = flat(it.at).distance(place);
                !it.is_down()
                    && (7.0..55.0).contains(&away)
                    && angle(flat(it.at)).abs() < 0.9
                    && done.get(&it.number).is_none_or(|last| time - last > 12.0)
                    && play.is_open(eye, it.at + Vec3::Y * 1.05)
            };
            let worth = |it: &Seen| flat(it.at).distance(place) + 25.0 * angle(flat(it.at)).abs();
            let best = people.iter().filter(fits).min_by(|a, b| worth(a).total_cmp(&worth(b)));
            chased = best.map(|it| Chase { number: it.number, since: 0.0, closest: f32::MAX, dodged: false, then: String::new() });
        }
        // To where they will be, or back home.
        let goal = chased.as_ref().and_then(|it| people.iter().find(|one| one.number == it.number)).map(|it| {
            let left = flat(it.at).distance(place) / (speed / 3.6).max(4.0);
            flat(it.at) + it.velocity * (0.7 * left).min(1.5)
        });
        let wants = goal.map_or_else(|| if place.distance(home) > 60.0 { angle(home) } else { 0.0 }, angle);
        eyes.push_back(wants);
        let sees = eyes.pop_front().unwrap_or(0.0);
        let steer = if sees.abs() > 0.045 { sees.signum() } else { 0.0 };
        let most = if goal.is_none() { 25.0 } else if sees.abs() > 0.5 { 22.0 } else { fast };
        let gas = if speed < most { 1.0 } else if speed > most + 12.0 { -1.0 } else { 0.0 };
        let mut go = vec2(steer, gas);
        // Out of dead ends, backwards.
        stands = if speed < 3.0 && backs <= 0.0 { stands + STEP } else { 0.0 };
        if stands > 1.2 {
            (stands, backs) = (0.0, 1.7);
            jams += 1;
            if std::env::var_os("JAMS").is_some() {
                let what = play.touched();
                println!("jam at {:.1}, {:.1} after {time:.1} s, heading {:.2}, touches {what:?}, chases {:?}; {}", place.x, place.y, status.heading, goal.map(|it| it - place), play.stance());
            }
            if jams % 3 == 0 {
                play.put_on_road(if place.distance(home) < 90.0 { place } else { home });
                backs = 0.0;
            }
        }
        if backs > 0.0 {
            backs -= STEP;
            go = vec2(-steer, -1.0);
        }
        if std::env::var_os("DREAM").is_some() {
            play.let_dream();
        }
        play.time += STEP;
        let before = play.timing.total;
        play.update(STEP, &Controls { go, ..Controls::default() });
        let took = play.timing.total - before;
        slowest = slowest.max(took);
        slow += usize::from(took > 4.0);
        if took > 6.0 && std::env::var_os("SLOW").is_some() {
            println!("{home} {fast}: {took:.1} ms after {time:.2} s, falling {:?}, car at {:.1} with {:.1} km/h, {}", play.fallen(), play.status().place, play.status().speed, play.colliders());
        }
    }
    let count = |what: &str| told.get(what).copied().unwrap_or(0);
    let (hit, away) = (count("hit"), count("missed") + count("missed, stepped aside"));
    missed.sort_by(f32::total_cmp);
    let mut report = format!(
        "{home} at {fast} km/h: {hit} of {} hit ({:.0} %), {} stepped aside, {} missed anyhow, {} not reached; {:?} hit in all, {lying} came to lie, {again} hit again; stuck {jams} times; {:.2} ms a step, {slowest:.1} at most, {slow} above 4, {:.0} s\n",
        hit + away,
        100.0 * hit as f32 / (hit + away).max(1) as f32,
        count("missed, stepped aside"),
        count("missed"),
        count("not reached") + count("gone"),
        play.fallen()[3],
        play.timing.average(),
        started.elapsed().as_secs_f32(),
    );
    let near: Vec<String> = missed.iter().map(|it| format!("{it:.1}")).collect();
    report += &format!("  missed by (middle to middle): {}\n", near.join(" "));
    let mut through: Vec<_> = through.into_iter().collect();
    through.sort_by_key(|it| std::cmp::Reverse(it.1.0));
    for (what, (times, first)) in through {
        report += &format!("  {what}: {times} times, first {first}\n");
    }
    report
}
