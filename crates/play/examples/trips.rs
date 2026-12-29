//! Lets the player take RydeGo from one place of the island to another without a window, as fast
//! as that can be calculated, and tells how the rides went: how long somebody took to come, how
//! long they were on their way, where and why they stood, how hard they braked, and whether they
//! came too close to anybody.
//! `cargo run --release -p studio-play --example trips -- -914.2,1720.4 -1381.3,897.3 5 [lines.csv]`
//! does that five times by scooter and five times by car, each time with other traffic.
//! `ONLY=bike` or `ONLY=car` leaves the other one out, `FIRST=5` begins with another traffic,
//! `AT=-915,1722.9` orders them to another place than where he stands, and `CUTS=930:60,42:0`
//! jumps like a film: to so many metres before the end, for so many seconds. `PARK="1154,-2239;
//! 1155,-2245"` first leaves a car of his at each of these places, wherever that is in the way.

use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::{Vec2, Vec3, vec2};
use studio_core::*;
use studio_play::{Controls, Land, Make, Play, Ride, Rides, STEP, Stage, Start};
use studio_town::Settled;

/// A car or a scooter as it is in a step: where, which way it heads, and half its size.
type Outline = (Vec2, f32, Vec2);
/// Over so many steps one feels how hard they brake, and how suddenly.
const FELT: usize = 6;
/// They set off for so many seconds before the first cut.
const SETS_OFF: f32 = 7.0;

/// The most of something so far, and what was going on then.
#[derive(Default)]
struct Most(f32, String);

impl Most {
    fn note(&mut self, much: f32, what: &str) {
        if much > self.0 {
            *self = Self(much, what.to_owned());
        }
    }
}

/// All that is worth telling about one ride.
#[derive(Default)]
struct Diary {
    /// The last speeds and places, the latest one last.
    speeds: Vec<f32>,
    pushes: Vec<f32>,
    last: Option<Vec2>,
    far: f32,
    top: f32,
    brakes: Most,
    jerks: Most,
    leans: Most,
    /// For how many seconds it stood, and why.
    stood: Vec<(f32, String)>,
    stands: bool,
    close: Vec<String>,
    jumps: Vec<String>,
    lines: String,
}

impl Diary {
    /// One more step, `why` the driver does what they do, and `what` is going on.
    fn note(&mut self, now: &Rides, play: &Play, why: &str, what: &str) {
        let spot = vec2(now.place.x, now.place.z);
        let ahead = now.turn * Vec3::Z;
        if let Some(last) = self.last {
            let moved = last.distance(spot);
            self.far += moved * f32::from(now.stage == Stage::Rides);
            if moved > 0.6 {
                self.jumps.push(format!("{moved:.1} m, {what}"));
            }
        }
        self.last = Some(spot);
        self.top = self.top.max(now.speed);
        let steady = |list: &[f32]| list.len() > FELT;
        self.speeds.push(now.speed);
        if steady(&self.speeds) {
            let push = (now.speed - self.speeds[self.speeds.len() - 1 - FELT]) / (FELT as f32 * STEP);
            self.pushes.push(push);
            self.brakes.note(-push, what);
            if steady(&self.pushes) {
                self.jerks.note((push - self.pushes[self.pushes.len() - 1 - FELT]).abs() / (FELT as f32 * STEP), what);
            }
        }
        self.leans.note((now.turn * Vec3::Y).y.clamp(-1.0, 1.0).acos().to_degrees(), what);
        if now.speed < 0.3 {
            match self.stood.last_mut().filter(|it| self.stands && it.1.starts_with(why)) {
                Some(it) => it.0 += STEP,
                _ => self.stood.push((STEP, what.to_owned())),
            }
        }
        self.stands = now.speed < 0.3;
        let own: Outline = (spot, ahead.x.atan2(-ahead.z), vec2(now.half.x, now.half.z));
        for (other, high) in others(play) {
            if (high - now.place.y).abs() < 1.6 && overlap(own, other, 0.05) && self.close.last().is_none_or(|it| !it.starts_with(why)) {
                self.close.push(what.to_owned());
            }
        }
        if self.speeds.len().is_multiple_of(6) {
            let push = self.pushes.last().copied().unwrap_or(0.0);
            self.lines += &format!("{:.1},{:.1},{:.1},{:.2},{push:.2},{why}\n", spot.x, now.place.y, spot.y, now.speed);
        }
    }

    /// Another picture begins: what comes now has nothing to do with what was before.
    fn cut(&mut self) {
        (self.last, self.stands) = (None, false);
        self.speeds.clear();
        self.pushes.clear();
    }

    fn tell(&self, hits: usize) -> String {
        let stood: Vec<String> = self.stood.iter().filter(|it| it.0 > 0.5).map(|it| format!("{:.0} s {}", it.0, it.1)).collect();
        let mut report = format!("  stood {} times: {}\n", stood.len(), stood.join("; "));
        report += &format!("  brakes at most {:.1} m/s² ({}), jerk {:.0} m/s³ ({}), ", self.brakes.0, self.brakes.1, self.jerks.0, self.jerks.1);
        report += &format!("leans {:.0}° ({})\n", self.leans.0, self.leans.1);
        if hits > 0 || !self.close.is_empty() || !self.jumps.is_empty() {
            report += &format!("  {hits} people were hit; in each other: {}; jumps: {}\n", self.close.join("; "), self.jumps.join("; "));
        }
        report
    }
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let told = |name: &str| std::env::var(name).unwrap_or_default();
    let place = |text: &str| -> Option<Vec2> {
        let mut it = text.split(',').filter_map(|it| it.trim().parse::<f32>().ok());
        Some(vec2(it.next()?, it.next()?))
    };
    let from = words.first().and_then(|it| place(it)).unwrap_or(vec2(-914.2, 1720.4));
    let to = words.get(1).and_then(|it| place(it)).unwrap_or(vec2(-1381.3, 897.3));
    let at = place(&told("AT")).unwrap_or(from);
    let times: u64 = words.get(2).and_then(|it| it.parse().ok()).unwrap_or(5);
    let first: u64 = told("FIRST").parse().unwrap_or(0);
    let (cuts, only) = (told("CUTS"), told("ONLY"));
    let cuts: Vec<(f32, f32)> = cuts.split(',').filter_map(|it| it.split_once(':')).filter_map(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))).collect();

    let started = Instant::now();
    let gpu = Gpu::open().expect("a GPU");
    let scene = Scene::island();
    let network = Arc::new(Network::of(&scene));
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&network);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    let heights = terrain.heights_now(&gpu).clone();
    let library = studio_assets::library_folder();
    let cars = studio_assets::garage::Garage::open(&library.join(studio_assets::garage::FILE)).and_then(|mut it| it.cars());
    let makes = cars.map_or_else(|_| vec![Make::stand_in()], |it| Make::all(&it));
    let looks = studio_assets::crowd::wardrobe(&library.join(studio_assets::crowd::FILE)).map_or_else(|_| Vec::new(), |it| it.looks(1));
    let rig = studio_assets::people::open(&library.join("people.pack")).ok().and_then(|it| Some(it.first()?.rig.clone()));
    let settled = Arc::new(Settled::new(&scene, &network, &heights, &[]));
    let (roads, heights) = (settled.roads.clone(), Arc::new(settled.ground(&heights)));
    println!("ready after {:.1} s", started.elapsed().as_secs_f32());

    let trip = |ride: Ride, seed: u64| -> (String, String) {
        let land = Land {
            heights: heights.clone(),
            roads: roads.clone(),
            settled: settled.clone(),
            sea: scene.sea,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let [from, at, to] = [from, at, to].map(|it| Vec3::new(it.x, land.ground(it), it.y));
        let mut play = Play::new(land, Start::Looking { eye: from + Vec3::Y * 1.7, forward: Vec3::new(0.3, -0.5, -0.8).normalize() });
        play.bring(makes.clone());
        if let Some(it) = &rig {
            play.embody(0, it.clone());
        }
        play.populate(looks.clone());
        play.shuffle_traffic(seed);
        while play.status().loading {
            play.update(STEP, &Controls::default());
            std::thread::sleep(Duration::from_millis(1));
        }
        play.time = seed as f32 * 23.0;
        let step = |play: &mut Play| {
            play.time += STEP;
            play.update(STEP, &Controls::default());
        };
        for spot in told("PARK").split(';').filter_map(&place) {
            // A new one comes some metres ahead of him, and he looks north.
            play.put_down(spot + vec2(0.0, 4.5), 0.0);
            play.cheat("spawnVehicle");
            play.update(STEP, &Controls::default());
            play.put_down(vec2(from.x, from.z), 0.0);
        }
        // The streets fill first.
        (0..180).for_each(|_| step(&mut play));
        let mut report = format!("{ride:?} {seed}: ");
        if !play.order(ride, if ride == Ride::Bike { "udin" } else { "tini" }, at, to) {
            return (report + "nobody comes\n", String::new());
        }
        play.get_on();
        let (mut stage, mut since, mut time, mut diary) = (Stage::Comes, 0.0, 0.0, Diary::default());
        let hits = play.fallen()[3];
        let mut left = cuts.iter();
        let mut next = SETS_OFF;
        loop {
            step(&mut play);
            time += STEP;
            since += STEP;
            let Some(now) = play.ride() else { break };
            let told = play.tell_of_ride().unwrap_or_default();
            let why = told.split(',').rev().nth(2).unwrap_or_default().to_owned();
            let spot = vec2(now.place.x, now.place.z);
            if now.stage != stage {
                report += &format!("{stage:?} {since:.0} s, ");
                if stage == Stage::Comes {
                    let feet = play.feet();
                    report += &format!("stands {:.1} m away, ", vec2(feet.x, feet.z).distance(spot));
                }
                (stage, since) = (now.stage, 0.0);
            }
            let what = format!("{why} at {:.0}, {:.0} after {time:.0} s", spot.x, spot.y);
            if stage == Stage::Rides && !now.there && since >= next
                && let Some(&(before, seconds)) = left.next()
            {
                report += &format!("cut to {before} m before it after {:.0} m, ", diary.far);
                if !play.jump_ahead(before) {
                    report += "which does not work, ";
                }
                diary.cut();
                next = if seconds > 0.0 { since + seconds } else { f32::MAX };
                continue;
            }
            if stage == Stage::Rides && now.there {
                let (far, away) = (diary.far, spot.distance(vec2(to.x, to.z)));
                report += &format!("{far:.0} m in {since:.0} s, {:.0} km/h on average, ", 3.6 * far / since);
                report += &format!("{:.0} at most, ends {away:.0} m from there\n", 3.6 * diary.top);
                break;
            }
            if matches!(stage, Stage::Rides | Stage::Comes) {
                diary.note(&now, &play, &why, &what);
            }
            if since > 150.0 && stage != Stage::Rides || since > 900.0 {
                report += &format!("gives up: {stage:?} for {since:.0} s, {told}\n");
                // Whatever is around them then.
                for line in play.tell_of_streets() {
                    let there: Vec<f32> = line.split(',').skip(1).take(4).filter_map(|it| it.trim().parse().ok()).collect();
                    if matches!(there[..], [_, x, _, z] if vec2(x, z).distance(spot) < 40.0) {
                        report += &format!("    {line}\n");
                    }
                }
                break;
            }
        }
        report += &diary.tell(play.fallen()[3] - hits);
        report += &format!("  {:.2} ms a step on average, {:.1} at most\n", play.timing.average(), play.timing.most);
        let lines = diary.lines.lines().map(|it| format!("{ride:?},{seed},{it}\n")).collect();
        (report, lines)
    };
    let trip = &trip;
    let kinds = [(Ride::Bike, "bike"), (Ride::Car, "car")];
    let kinds = kinds.iter().filter(|it| only.is_empty() || only == it.1);
    let trips: Vec<(Ride, u64)> = kinds.flat_map(|it| (first..first + times).map(move |seed| (it.0, seed))).collect();
    let mut all = String::new();
    for some in trips.chunks(4) {
        std::thread::scope(|scope| {
            let runs: Vec<_> = some.iter().map(|&(what, seed)| scope.spawn(move || trip(what, seed))).collect();
            for (report, lines) in runs.into_iter().map(|it| it.join().expect("a report")) {
                print!("{report}");
                all += &lines;
            }
        });
    }
    if let Some(file) = words.get(3) {
        std::fs::write(file, all).expect("a place for the lines");
    }
    println!("{:.1} s in all", started.elapsed().as_secs_f32());
}

/// The outline of every other car, and how high it is.
fn others(play: &Play) -> Vec<(Outline, f32)> {
    let ours = play.tell_of_ride().and_then(|it| it.split(", ").nth(1)?.split(',').next()?.parse::<u32>().ok());
    let numbers = |it: &str| -> Vec<f32> { it.split(',').filter_map(|it| it.trim().parse().ok()).collect() };
    let told = play.tell_of_streets();
    let cars = told.iter().filter(|it| it.starts_with("car,")).filter_map(|it| {
        let [key, x, y, z, heading, ..] = numbers(it)[..] else { return None };
        (Some(key as u32) != ours).then_some(((vec2(x, z), heading, vec2(0.78, 1.8)), y))
    });
    cars.collect()
}

/// Whether two outlines are in each other by more than `more` metres.
fn overlap(a: Outline, b: Outline, more: f32) -> bool {
    let axes = |heading: f32| {
        let ahead = vec2(heading.sin(), -heading.cos());
        [right_of(ahead), ahead]
    };
    let (one, two) = (axes(a.1), axes(b.1));
    let apart = b.0 - a.0;
    one.iter().chain(&two).all(|&axis| {
        let reach = |own: [Vec2; 2], half: Vec2| half.x * own[0].dot(axis).abs() + half.y * own[1].dot(axis).abs();
        apart.dot(axis).abs() + more < reach(one, a.2) + reach(two, b.2)
    })
}
