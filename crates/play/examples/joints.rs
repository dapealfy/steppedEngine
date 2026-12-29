//! How far the joints of people go, in degrees, against what `limits.rs` allows them. The three
//! numbers of a joint are how far it swings ahead and aside and how far it is twisted.
//!
//! `cargo run --release -p studio-play --example joints -- takes` tells it of everything that was
//! recorded, `-- walk "W 3, . 1" --over 40` of the player who walks up a hill that rises 40 cm a
//! metre (`steps`, `kerb`, `drop` and `aside:40` for one that rises to his right), `-- crash 45` of
//! him thrown off a scooter at 45 km/h, `-- lift` of him who picks up one that lies there and gets
//! on it, and `-- hit 14` of people whom a car hits at 14 m/s, or with
//! `--round 7` of the eighth of them alone. `-- island "1150,-2230,90" "Wr 4"` puts him down there on
//! the island, facing so many degrees to the right of north, `-- streets 1128,-2247 40` watches
//! everybody around a place for 40 seconds, on foot, on scooters and in cars, and
//! `-- steep 1150,-2230` lists steep places around there. `--frames 0.1` prints every joint that often, and `--shots FILE` writes how he looked for
//! `people --shots` to draw.

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::Arc;

use glam::{Mat4, Quat, Vec2, Vec3, Vec4, vec2, vec3};
use studio_assets::cars::Class;
use studio_assets::people::{Joint, Rig};
use studio_core::{Gpu, HeightField, Network, Pool, Scene, Swell, Terrain};
use studio_play::crowd::{Bones, Stage};
use studio_play::limits::{Kind, Limits, turns_of};
use studio_play::{Controls, Land, Make, Obstacle, Play, RATE, STEP, Start, keys};
use studio_town::Settled;

/// What the joints of one kind have done.
#[derive(Default)]
struct Seen {
    all: [Vec<f32>; 3],
    /// The furthest beyond its limits, where and when, and for how many frames.
    worst: [(f32, String); 3],
    beyond: [usize; 3],
    /// The fastest change from one frame to the next, in degrees.
    leap: (f32, String),
}

/// All kinds of joints of all people that were looked at.
#[derive(Default)]
struct Book {
    seen: BTreeMap<String, Seen>,
    frames: usize,
}

impl Book {
    /// How somebody on their feet leans, whose hips have turned like that since they stood at rest.
    fn leans(&mut self, hips: Quat, when: impl Fn() -> String) {
        let (up, ahead) = (hips * Vec3::Y, hips * Vec3::Z);
        let angles = [up.z.atan2(up.y), up.x.atan2(up.y), ahead.x.atan2(ahead.z)].map(f32::to_degrees);
        let seen = self.seen.entry("Stance".into()).or_default();
        for part in 0..3 {
            if seen.all[part].iter().all(|it| angles[part].abs() > it.abs()) {
                seen.worst[part] = (0.0, format!("{:.0} {:.0} {:.0} {}", angles[0], angles[1], angles[2], when()));
            }
            seen.all[part].push(angles[part]);
        }
    }

    fn look(&mut self, limits: &Limits, turns: &[Quat], before: Option<&[Quat]>, when: impl Fn() -> String) {
        self.frames += 1;
        for (bone, &turn) in turns.iter().enumerate() {
            let (Some((kind, side)), Some(angles), Some(beyond)) = (limits.kind(bone), limits.angles(bone, turn), limits.beyond(bone, turn)) else { continue };
            let name = match kind {
                Kind::Back => format!("{kind:?} {bone}"),
                _ => format!("{kind:?}"),
            };
            let seen = self.seen.entry(name).or_default();
            let left = if side < 0.0 { "right" } else { "left" };
            for part in 0..3 {
                seen.all[part].push(angles[part]);
                seen.beyond[part] += usize::from(beyond[part] > 0.5);
                if beyond[part] > seen.worst[part].0 {
                    seen.worst[part] = (beyond[part], format!("{left} {:.0} {:.0} {:.0} {}", angles[0], angles[1], angles[2], when()));
                }
            }
            if let Some(before) = before {
                let leap = before[bone].angle_between(turn).to_degrees();
                if leap > seen.leap.0 {
                    seen.leap = (leap, format!("{left} {}", when()));
                }
            }
        }
    }

    fn tell(&mut self) {
        println!("{} postures", self.frames);
        println!("{:<10} {:>8} {:>30} {:>8} {:>6}  worst", "joint", "", "least   1 %   half  99 %  most", "beyond", "by");
        for (name, seen) in &mut self.seen {
            for (part, what) in ["ahead", "aside", "twist"].into_iter().enumerate() {
                let all = &mut seen.all[part];
                all.sort_by(f32::total_cmp);
                let at = |share: f32| all[((all.len() - 1) as f32 * share) as usize];
                let (worst, when) = &seen.worst[part];
                let numbers = [0.0, 0.01, 0.5, 0.99, 1.0].map(|it| format!("{:6.0}", at(it))).concat();
                println!("{:<10} {what:>8} {numbers:>30} {:>8} {worst:>6.0}  {when}", if part == 0 { name } else { "" }, seen.beyond[part]);
            }
            println!("{:<10} {:>8} {:>30} {:>8} {:>6.0}  {}", "", "leap", "", "", seen.leap.0, seen.leap.1);
        }
    }
}

/// How the bones of the player are turned who is drawn like that.
fn turns(rig: &Rig, rest: &[Joint], bones: &[[Vec4; 2]]) -> Vec<Quat> {
    let parents: Vec<Option<usize>> = rig.bones.iter().map(|it| it.parent).collect();
    let moved: Vec<Joint> = bones.iter().map(|it| Joint::of(*it)).collect();
    turns_of(&parents, rest, &moved)
}

fn land(rises: impl Fn(Vec2) -> f32) -> Land {
    let at = |index: usize| vec2((index % 513) as f32 - 256.0, (index / 513) as f32 - 256.0) * 2.0;
    Land {
        heights: Arc::new(HeightField::new(1024.0, 513, (0..513 * 513).map(|index| rises(at(index))).collect())),
        roads: Arc::new(Network::default()),
        settled: Arc::new(Settled::default()),
        sea: None,
        pools: Vec::new(),
        swell: Swell::default(),
    }
}

/// What he goes over to the north from 3 m on, and how high the ground is.
fn over(what: &str) -> (Land, Vec<Obstacle>) {
    let stone = |(from, to, high): (f32, f32, f32)| Obstacle::Stone {
        middle: vec3(0.0, 0.5 * high, -0.5 * (from + to)),
        half: vec3(4.0, 0.5 * high, 0.5 * (to - from)),
        turn: Quat::IDENTITY,
    };
    let steps = |count: usize, down: bool| {
        let up = (0..count).map(|step| (3.0 + 0.3 * step as f32, 7.4, 0.16 * (step + 1) as f32));
        let falls = (0..count).map(move |step| (7.4, 7.4 + 0.3 * step as f32, 0.16 * (count - step) as f32));
        up.chain(falls.filter(move |_| down)).map(stone).collect()
    };
    match what.split_once(':') {
        Some(("aside", steep)) => {
            let steep = 0.01 * steep.parse::<f32>().expect("how steep");
            (land(move |at| steep * at.x), Vec::new())
        }
        _ => match what {
            "" => (land(|_| 0.0), Vec::new()),
            "kerb" => (land(|_| 0.0), vec![stone((3.0, 5.5, 0.15))]),
            "steps" => (land(|_| 0.0), steps(11, true)),
            "drop" => (land(|_| 0.0), steps(11, false)),
            _ => {
                let steep = 0.01 * what.parse::<f32>().expect("kerb, steps, drop, aside:40 or how steep");
                (land(move |at| -steep * at.y), Vec::new())
            }
        },
    }
}

/// The island as the game has it.
fn island() -> Land {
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
    Land { heights: Arc::new(settled.ground(&heights)), roads: settled.roads.clone(), settled, sea: scene.sea, pools, swell: Swell::default() }
}

/// Lets time go by until the ground is there.
fn wait(play: &mut Play) {
    for _ in 0..5000 {
        play.update(if play.status().loading { STEP } else { 0.0 }, &Controls::default());
        if !play.status().loading {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

struct Player {
    rig: Arc<Rig>,
    rest: Vec<Joint>,
    limits: Limits,
}

type Shots = Vec<(Mat4, Vec<[Vec4; 2]>)>;

impl Player {
    /// Goes on while keys are pressed, and writes down what his joints do.
    fn follow(&self, play: &mut Play, all: &[Controls], book: &mut Book, shots: &mut Shots, frames: Option<f32>, name: &str) {
        let mut before: Option<Vec<Quat>> = None;
        let mut was = Vec3::ZERO;
        for (index, controls) in all.iter().enumerate() {
            play.update(STEP, controls);
            let shown = play.shown();
            let Some(person) = shown.people.first() else { continue };
            let now = turns(&self.rig, &self.rest, &person.bones);
            let time = (index + 1) as f32 * STEP;
            let at = person.now.w_axis.truncate().with_y(0.0);
            let down = if play.is_down() { " down" } else { "" };
            if !play.is_down() {
                book.leans(Joint::of(person.bones[0]).turn, || format!("{name} at {time:.2} {}", play.tell_of_person()));
            }
            book.look(&self.limits, &now, before.as_deref(), || format!("{name} at {time:.2}{down} {}", play.tell_of_person()));
            if frames.is_some_and(|it| index.is_multiple_of(((it * RATE) as usize).max(1))) {
                print(&self.limits, &now, time, &format!("{} goes {:.2} m/s", play.tell_of_person(), at.distance(was) * RATE));
            }
            (before, was) = (Some(now), at);
            shots.push((person.now, person.bones.clone()));
        }
    }

}

/// Every joint in one moment.
fn print(limits: &Limits, turns: &[Quat], time: f32, tells: &str) {
    println!("{time:.3} {tells}");
    for (bone, &turn) in turns.iter().enumerate() {
        let (Some((kind, side)), Some([a, b, c]), Some(beyond)) = (limits.kind(bone), limits.angles(bone, turn), limits.beyond(bone, turn)) else { continue };
        let over = if beyond.iter().any(|it| *it > 0.5) { format!("  beyond by {beyond:.0?}") } else { String::new() };
        println!("     {:<5} {:<9} {a:6.0} {b:6.0} {c:6.0}{over}", if side < 0.0 { "right" } else { "left" }, format!("{kind:?}"));
    }
}

fn main() {
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    let mut option = |name: &str| {
        let at = words.iter().position(|it| it == name)?;
        words.remove(at);
        Some(words.remove(at))
    };
    let (ground, file, frames) = (option("--over").unwrap_or_default(), option("--shots"), option("--frames"));
    let only = option("--round").and_then(|it| it.parse::<usize>().ok());
    let frames = frames.and_then(|it| it.parse::<f32>().ok());
    let library = studio_assets::library_folder();
    let people = studio_assets::people::open(&library.join("people.pack")).expect("people");
    let rig = people[0].rig.clone();
    let player = Player { rest: rig.at_rest(), limits: Limits::of(&rig), rig };
    let (mut book, mut shots) = (Book::default(), Shots::new());
    match words.first().map_or("takes", String::as_str) {
        "takes" => {
            let moves = &player.rig.moves;
            let only = words.get(1);
            for take in moves.takes.iter().filter(|it| only.is_none_or(|only| it.name.contains(only.as_str()))) {
                let index = moves.takes.iter().position(|it| it == take).unwrap_or_default();
                let mut before: Option<Vec<Quat>> = None;
                for moment in take.moments.clone() {
                    let now = moves.posture(index, moment).turns;
                    book.look(&player.limits, &now, before.as_deref(), || format!("{} at {:.2}", take.name, (moment - take.moments.start) as f32 / RATE));
                    before = Some(now);
                }
            }
        }
        "acts" => {
            let acts = studio_assets::acts::Acts::open(&library.join(studio_assets::acts::FILE)).expect("acts");
            for act in acts.of("rafael") {
                let mut before: Option<Vec<Quat>> = None;
                for moment in 0..(act.seconds * RATE) as usize {
                    let now = act.at(moment as f32 / RATE).turns;
                    book.look(&player.limits, &now, before.as_deref(), || format!("{} at {:.2}", act.name, moment as f32 / RATE));
                    before = Some(now);
                }
            }
        }
        "walk" => {
            for script in &words[1..] {
                let (land, stones) = over(&ground);
                let eye = vec3(0.0, land.ground(vec2(0.0, 5.67)) + 1.7, 5.67);
                let mut play = Play::new(land, Start::Looking { eye, forward: vec3(0.0, -0.3, -1.0) });
                play.set_plants(Vec2::ZERO, &stones);
                assert!(play.embody(0, player.rig.clone()));
                wait(&mut play);
                player.follow(&mut play, &keys(script).expect("keys and seconds"), &mut book, &mut shots, frames, script);
            }
        }
        "island" => {
            let place: Vec<f32> = words[1].split(',').filter_map(|it| it.trim().parse().ok()).collect();
            let at = vec2(place[0], place[1]);
            for script in &words[2..] {
                let land = island();
                let eye = vec3(at.x, land.ground(at) + 2.0, at.y);
                let mut play = Play::new(land, Start::Looking { eye, forward: vec3(0.0, -0.3, -1.0) });
                assert!(play.embody(0, player.rig.clone()));
                wait(&mut play);
                play.put_down(at, place[2].to_radians());
                (0..20).for_each(|_| play.update(STEP, &Controls::default()));
                player.follow(&mut play, &keys(script).expect("keys and seconds"), &mut book, &mut shots, frames, script);
            }
        }
        "streets" => {
            let place: Vec<f32> = words[1].split(',').filter_map(|it| it.trim().parse().ok()).collect();
            let (at, seconds) = (vec2(place[0], place[1]), words.get(2).and_then(|it| it.parse::<f32>().ok()).unwrap_or(30.0));
            let looks = studio_assets::crowd::wardrobe(&library.join(studio_assets::crowd::FILE)).expect("people").looks(1);
            let land = island();
            let eye = vec3(at.x, land.ground(at) + 2.0, at.y);
            let mut play = Play::new(land, Start::Riding { eye, forward: vec3(0.7, -0.2, 0.7).normalize() });
            play.bring(garage());
            // They move like him.
            assert!(play.embody(0, player.rig.clone()));
            play.populate(looks.clone());
            wait(&mut play);
            play.put_on_road(at);
            let mut known: BTreeMap<usize, Limits> = BTreeMap::new();
            for step in 0..(seconds * RATE) as usize {
                play.time += STEP;
                play.update(STEP, &Controls::default());
                let passers = play.passers();
                for walker in &passers.walkers {
                    let look = &looks[walker.look];
                    let limits = known.entry(walker.look).or_insert_with(|| Bones::new(look).limits);
                    let parents: Vec<Option<usize>> = look.bones.iter().map(|it| it.parent).collect();
                    let moved: Vec<Joint> = passers.bones[walker.first..][..parents.len()].iter().map(|it| Joint::of(*it)).collect();
                    let now = turns_of(&parents, &vec![Joint::IDENTITY; parents.len()], &moved);
                    let what = if walker.rides { "rides" } else if walker.lies { "lies" } else { "on foot" };
                    book.look(limits, &now, None, || format!("{} {what} at {:.1} after {:.1} s", walker.look, walker.now.w_axis.truncate(), step as f32 * STEP));
                }
            }
        }
        "steep" => {
            let place: Vec<f32> = words[1].split(',').filter_map(|it| it.trim().parse().ok()).collect();
            let land = island();
            let mut found = Vec::new();
            for (x, z) in (-60..=60).flat_map(|x| (-60..=60).map(move |z| (x, z))) {
                let at = vec2(place[0] + 10.0 * x as f32, place[1] + 10.0 * z as f32);
                // As steep for some metres up and down.
                let rises = |step: f32| vec2(land.ground(at + vec2(step, 0.0)) - land.ground(at - vec2(step, 0.0)), land.ground(at + vec2(0.0, step)) - land.ground(at - vec2(0.0, step))) / (2.0 * step);
                let (near, far) = (rises(1.0), rises(8.0));
                if (0.5..0.9).contains(&far.length()) && near.distance(far) < 0.12 && land.ground(at) > 3.0 {
                    found.push((far.length(), at, far));
                }
            }
            found.sort_by(|a, b| a.1.distance(vec2(place[0], place[1])).total_cmp(&b.1.distance(vec2(place[0], place[1]))));
            for (steep, at, up) in found.iter().take(40) {
                println!("{:.0},{:.0} rises {:.0} cm a metre towards {:.0} degrees, {:.0} m up", at.x, at.y, 100.0 * steep, up.x.atan2(-up.y).to_degrees(), land.ground(*at));
            }
            return;
        }
        "crash" => {
            let makes = garage();
            for speed in words[1..].iter().map(|it| it.parse::<f32>().expect("km/h")) {
                let start = Start::Riding { eye: vec3(60.0, 1.7, 80.0), forward: Vec3::NEG_Z };
                let mut play = Play::new(land(|_| 0.0), start);
                play.bring(makes.iter().filter(|it| it.kind.class == Class::Scooter).cloned().collect());
                assert!(play.embody(0, player.rig.clone()));
                wait(&mut play);
                (0..30).for_each(|_| play.update(STEP, &Controls::default()));
                let undo = play.crash_test(speed / 3.6, 0.0, false);
                let all = keys(". 12").expect("keys");
                player.follow(&mut play, &all, &mut book, &mut shots, frames, &format!("{speed} km/h"));
                undo(&mut play);
            }
        }
        "lift" => {
            for side in [1.0, -1.0] {
                let start = Start::Riding { eye: vec3(60.0, 1.7, 80.0), forward: Vec3::NEG_Z };
                let mut play = Play::new(land(|_| 0.0), start);
                play.bring(garage().into_iter().filter(|it| it.kind.class == Class::Scooter).collect());
                assert!(play.embody(0, player.rig.clone()));
                wait(&mut play);
                let name = if side > 0.0 { "to its left" } else { "to its right" };
                player.follow(&mut play, &keys("f 0.1, . 3").expect("keys"), &mut book, &mut shots, frames, name);
                assert!(play.tip_over(side), "no scooter is there");
                player.follow(&mut play, &keys(". 2.4, f 0.1, . 6").expect("keys"), &mut book, &mut shots, frames, name);
            }
        }
        "hit" => {
            let looks = studio_assets::crowd::wardrobe(&library.join(studio_assets::crowd::FILE)).expect("people").looks(1);
            let makes = garage();
            let make = makes.iter().find(|it| it.kind.class == Class::Car).expect("a car");
            for speed in words[1..].iter().map(|it| it.parse::<f32>().expect("m/s")) {
                for round in (0..24_usize).filter(|it| only.is_none_or(|only| only == *it)) {
                    let look = round * 7 % looks.len();
                    let limits = Bones::new(&looks[look]).limits;
                    let count = looks[look].bones.len();
                    let mut stage = Stage::new(looks.clone(), 40 + round as u64);
                    stage.add(look, Vec2::ZERO, round as f32 * 0.7, if round % 3 == 0 { 1.3 } else { 0.0 }, 0.0);
                    stage.settle_luck(round as u64, false);
                    let way = Vec2::from_angle(round as f32 * 1.9);
                    let aside = way.perp() * 0.35 * ((round % 5) as f32 - 2.0);
                    stage.send(make, aside - way * (0.6 * speed + 3.0), aside, speed);
                    let mut before: Option<Vec<Quat>> = None;
                    while stage.time < 12.0 {
                        stage.step();
                        let bones = &stage.passers(vec3(0.0, 2.0, 4.0)).bones;
                        let parents: Vec<Option<usize>> = looks[look].bones.iter().map(|it| it.parent).collect();
                        let moved: Vec<Joint> = bones[..count].iter().map(|it| Joint::of(*it)).collect();
                        let now = turns_of(&parents, &vec![Joint::IDENTITY; count], &moved);
                        let time = stage.time;
                        if frames.is_some_and(|it| ((time * RATE).round() as usize).is_multiple_of(((it * RATE) as usize).max(1))) {
                            print(&limits, &now, time, &stage.tell());
                        }
                        book.look(&limits, &now, before.as_deref(), || format!("{speed} m/s, {round}, at {time:.2}: {}", stage.tell()));
                        before = Some(now);
                    }
                }
            }
        }
        it => panic!("takes, acts, walk, crash or hit, not {it}"),
    }
    book.tell();
    if let Some(file) = file {
        let mut out = std::io::BufWriter::new(std::fs::File::create(file).expect("a file"));
        let mut put = |bytes: &[u8]| out.write_all(bytes).expect("the shots can be written");
        put(&(shots.len() as u32).to_le_bytes());
        put(&(player.rest.len() as u32).to_le_bytes());
        for (now, bones) in &shots {
            now.to_cols_array().iter().for_each(|it| put(&it.to_le_bytes()));
            bones.iter().flatten().flat_map(|it| it.to_array()).for_each(|it| put(&it.to_le_bytes()));
        }
    }
}

fn garage() -> Vec<Make> {
    let library = studio_assets::library_folder();
    let cars = studio_assets::garage::Garage::open(&library.join(studio_assets::garage::FILE)).and_then(|mut it| it.cars());
    cars.map_or_else(|_| vec![Make::stand_in()], |it| Make::all(&it))
}
