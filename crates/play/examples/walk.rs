//! Presses keys for somebody from the library on level ground, and says how well they
//! move: `cargo run --release -p studio-play --example walk -- "D 1.5, A 2, . 2"`
//! walks to the right, then to the left, and then stands. `r` with a key runs and `j`
//! jumps as it begins. Several of them come one after the other, each with a
//! line of numbers. `--tell 0.1` says what they do that often, `--faults` when a foot slides
//! or something jolts, and `--shots FILE 0.1` writes how they looked, for `people --shots`
//! to draw. With `--over kerb`, `steps`, `drop` or a number such as 30, how steep it is in
//! centimetres a metre, W leads over those.

use std::io::Write;
use std::sync::Arc;
use std::time::Instant;

use glam::{Mat4, Quat, Vec2, Vec3, Vec4, vec2, vec3};
use studio_assets::people::{Joint, Rig};
use studio_core::{HeightField, Network, Swell};
use studio_play::{Controls, Land, Obstacle, Play, RATE, STEP, Start, keys};
use studio_town::Settled;

/// Where the sole touches the ground, ahead of the ankle: the heel and the ball.
const SOLE: [f32; 2] = [-0.055, 0.148];
/// Metres that a foot may slide in a step, and how suddenly something may move, in metres
/// per second squared, before it counts as a fault.
const FAULTS: (f32, f32) = (0.003, 400.0);

/// What he goes over to the north, from 3 m away: nothing, a kerb, steps up and down,
/// steps up and then a drop as high as him, or a hill that rises so much a metre.
#[derive(Clone, Copy, PartialEq)]
enum Over {
    Nothing,
    Kerb,
    Steps,
    Hill(f32),
    Drop,
}

impl Over {
    fn of(word: &str) -> Self {
        match word {
            "kerb" => Self::Kerb,
            "steps" => Self::Steps,
            "drop" => Self::Drop,
            _ => Self::Hill(0.01 * word.parse::<f32>().expect("kerb, steps, drop, or how steep")),
        }
    }

    /// Boxes to stand on: from where to where on the way north, and how high.
    fn boxes(self) -> Vec<(f32, f32, f32)> {
        match self {
            Self::Kerb => vec![(3.0, 5.5, 0.15)],
            Self::Steps | Self::Drop => {
                let up = (0..11).map(|step| (3.0 + 0.3 * step as f32, 7.4, 0.16 * (step + 1) as f32));
                let down = (0..11).map(|step| (7.4, 7.4 + 0.3 * step as f32, 0.16 * (11 - step) as f32));
                up.chain(down.filter(|_| self == Self::Steps)).collect()
            }
            _ => Vec::new(),
        }
    }

    /// How high the ground is so far north.
    fn height(self, north: f32) -> f32 {
        let hill = if let Self::Hill(steep) = self { steep * north } else { 0.0 };
        self.boxes().iter().filter(|it| (it.0..it.1).contains(&north)).map(|it| it.2).fold(hill, f32::max)
    }
}

fn level(over: Over) -> Land {
    let field = if let Over::Hill(steep) = over {
        let line = |row: usize| (256 - row as i32) as f32 * 2.0 * steep;
        HeightField::new(1024.0, 513, (0..513 * 513).map(|index| line(index / 513)).collect())
    } else {
        HeightField::level(1024.0, 513)
    };
    Land {
        heights: Arc::new(field),
        roads: Arc::new(Network::default()),
        settled: Arc::new(Settled::default()),
        sea: None,
        pools: Vec::new(),
        swell: Swell::default(),
    }
}

/// The time from each change of keys until he goes that way with three quarters of the
/// pace, or has stopped.
fn answers(keys: &[Controls], moments: &[Moment]) -> String {
    let mut out = String::new();
    let mut since = None;
    for index in 3..moments.len() {
        let (now, before) = (&keys[index], &keys[index - 1]);
        if now.go != before.go || now.run != before.run {
            since = Some(index);
        }
        let Some(start) = since else { continue };
        let went = (moments[index].now.w_axis - moments[index - 3].now.w_axis) / (3.0 * STEP);
        let went = vec2(went.x, -went.z);
        let pace = if now.run { 4.8 } else { 1.45 };
        // Slowing down from a run to a walk is done when it is no longer a run.
        let there = if now.go == Vec2::ZERO { went.length() < 0.25 } else { went.dot(now.go.normalize()) > 0.75 * pace && went.length() < 1.35 * pace };
        if there {
            out += &format!(" {:.2}", (index - start) as f32 * STEP);
            since = None;
        }
    }
    out
}

/// Where a point of the body at rest is now.
fn moved(dual: &[Vec4; 2], at: Vec3) -> Vec3 {
    let turn = Quat::from_vec4(dual[0]);
    let half = Quat::from_vec4(dual[1]);
    turn * at + 2.0 * (half * turn.conjugate()).xyz()
}

struct Moment {
    now: Mat4,
    bones: Vec<[Vec4; 2]>,
    tells: String,
}

fn main() {
    let (mut scripts, mut tell, mut shots, mut over, mut faults) = (Vec::new(), None, None, Over::Nothing, false);
    let mut arguments = std::env::args().skip(1);
    while let Some(word) = arguments.next() {
        let mut number = || arguments.next().and_then(|it| it.parse::<f32>().ok()).expect("seconds");
        match word.as_str() {
            "--tell" => tell = Some(number()),
            "--over" => over = Over::of(&arguments.next().expect("what to go over")),
            "--faults" => faults = true,
            "--shots" => {
                let file = arguments.next().expect("a file");
                shots = Some((file, arguments.next().and_then(|it| it.parse::<f32>().ok()).expect("seconds")));
            }
            _ => scripts.push(word),
        }
    }
    let people = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")).expect("people");
    let rig = people[0].rig.clone();
    let feet = ["Left", "Right"].map(|side| rig.bone(&format!("{side}Foot")).expect("feet"));
    let rest = rig.at_rest();
    let mut pictures = Vec::new();
    println!(" slides mean  most  per step, steps   high cm      low cm         jolt          where        changes  top   ms (most)");
    for script in &scripts {
        let keys = keys(script).expect("keys and seconds");
        let start = Start::Looking { eye: vec3(0.0, 1.7, 5.67), forward: vec3(0.0, -0.3, -1.0) };
        let mut play = Play::new(level(over), start);
        let stones: Vec<Obstacle> = (over.boxes().iter())
            .map(|&(from, to, high)| Obstacle::Stone {
                middle: vec3(0.0, 0.5 * high, -0.5 * (from + to)),
                half: vec3(4.0, 0.5 * high, 0.5 * (to - from)),
                turn: Quat::IDENTITY,
            })
            .collect();
        play.set_plants(Vec2::ZERO, &stones);
        assert!(play.embody(0, rig.clone()));
        let (mut spent, mut most) = (0.0_f32, 0.0_f32);
        // The ground next to his is made meanwhile. Here time goes by faster than it is.
        for _ in 0..150 {
            play.update(if play.status().loading { STEP } else { 0.0 }, &Controls::default());
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(!play.status().loading);
        let mut moments: Vec<Moment> = Vec::new();
        for controls in &keys {
            let started = Instant::now();
            play.update(STEP, controls);
            let took = started.elapsed().as_secs_f32() * 1000.0;
            (spent, most) = (spent + took, most.max(took));
            let person = play.shown().people.remove(0);
            moments.push(Moment { now: person.now, bones: person.bones, tells: play.tell_of_person() });
        }
        if let Some(every) = tell {
            for (index, it) in moments.iter().enumerate().step_by((every * RATE) as usize) {
                let place = it.now.w_axis;
                let before = moments[index.saturating_sub(3)].now.w_axis;
                let speed = vec2(place.x - before.x, place.z - before.z) / (3.0 * STEP);
                let facing = it.now.z_axis;
                println!(
                    "{:5.2}  at {:6.2} {:6.2} {:5.2}  goes {:5.2} {:5.2}  faces {:4.0}  {}",
                    index as f32 * STEP,
                    place.x,
                    -place.z,
                    place.y,
                    speed.x,
                    -speed.y,
                    facing.x.atan2(-facing.z).to_degrees(),
                    it.tells
                );
            }
        }
        report((script, over, faults), &rig, &rest, &feet, &moments, (spent / keys.len() as f32, most));
        println!("{:>50} answers after{}", "", answers(&keys, &moments));
        if let Some((_, every)) = &shots {
            pictures.extend(moments.into_iter().step_by((every * RATE) as usize));
        }
    }
    if let Some((file, _)) = shots {
        let mut out = std::io::BufWriter::new(std::fs::File::create(file).expect("a file"));
        let mut put = |bytes: &[u8]| out.write_all(bytes).expect("the shots can be written");
        put(&(pictures.len() as u32).to_le_bytes());
        put(&(rest.len() as u32).to_le_bytes());
        for it in &pictures {
            it.now.to_cols_array().iter().for_each(|it| put(&it.to_le_bytes()));
            it.bones.iter().flatten().flat_map(|it| it.to_array()).for_each(|it| put(&it.to_le_bytes()));
        }
    }
}

/// How far feet slide that stand, how high they are then and how low otherwise, and how
/// suddenly anything moves.
fn report(
    (script, over, faults): (&str, Over, bool),
    rig: &Rig,
    rest: &[Joint],
    feet: &[usize; 2],
    moments: &[Moment],
    (spent, most): (f32, f32),
) {
    let (mut slid, mut count, mut fastest) = (0.0_f32, 0, (0.0_f32, 0));
    let (mut farthest, mut let_go, mut high, mut low) = (0.0_f32, 0, (0.0_f32, 0), (0.0_f32, 0));
    for (side, &foot) in feet.iter().enumerate() {
        let mut since = 0.0;
        for index in 1..moments.len() {
            let sole = |moment: &Moment| {
                SOLE.map(|along| {
                    let ankle = rest[foot].place;
                    moment.now.transform_point3(moved(&moment.bones[foot], vec3(ankle.x, 0.0, ankle.z + along)))
                })
            };
            let (before, mut now) = (sole(&moments[index - 1]), sole(&moments[index]));
            now.iter_mut().for_each(|it| it.y -= over.height(-it.z));
            // What is shown is a step behind what is told.
            let state = |index: usize| moments[index.saturating_sub(1)].tells.as_bytes()[side];
            let lowest = now[0].y.min(now[1].y);
            if lowest < low.0 {
                low = (lowest, index);
            }
            let_go += usize::from(state(index) == b'~' && state(index - 1) != b'~');
            if state(index) != b'|' || state(index - 1) != b'|' {
                since = 0.0;
                continue;
            }
            if lowest > high.0 {
                high = (lowest, index);
            }
            // It may turn on its heel or its ball, but one of them stays where it is.
            let way = [0, 1].map(|end| vec2(now[end].x - before[end].x, now[end].z - before[end].z).length());
            let way = way[0].min(way[1]);
            if faults && way > FAULTS.0 {
                let (side, heel, ball) = (["left", "right"][side], now[0].y * 100.0, now[1].y * 100.0);
                let (time, tells) = (index as f32 * STEP, &moments[index - 1].tells);
                println!("   {time:5.2} {side} foot slides {:3.0} cm/s  heel {heel:4.1} ball {ball:4.1}  {tells}", way / STEP * 100.0);
            }
            (slid, count, since) = (slid + way, count + 1, since + way);
            farthest = farthest.max(since);
            if way > fastest.0 {
                fastest = (way, index);
            }
        }
    }
    // Where every bone is in the world, and how much its speed changes in a step.
    let mut jolt = (0.0_f32, 0, 0);
    let place = |moment: &Moment, bone: usize| moment.now.transform_point3(moved(&moment.bones[bone], rest[bone].place));
    for index in 2..moments.len() {
        for bone in 0..rest.len() {
            let [a, b, c] = [2, 1, 0].map(|ago| place(&moments[index - ago], bone));
            let change = (c - 2.0 * b + a).length() / (STEP * STEP);
            if faults && change > FAULTS.1 {
                println!("   {:5.2} {} jolts {change:.0}  {}", index as f32 * STEP, rig.bones[bone].name, moments[index - 1].tells);
            }
            if change > jolt.0 {
                jolt = (change, bone, index);
            }
        }
    }
    let changes: u32 = moments.last().and_then(|it| it.tells.rsplit(' ').next()?.parse().ok()).unwrap_or(0);
    let seconds = moments.len() as f32 * STEP;
    let top = (moments.windows(7)).map(|it| (it[6].now.w_axis - it[0].now.w_axis).truncate().length() / (6.0 * STEP)).fold(0.0, f32::max);
    println!(
        "{:6.1} cm/s {:4.0} at {:4.1}  {:3.0} cm {let_go:2}  {:4.1} at {:4.1} {:5.1} at {:4.1}  {:5.0} {:>14} {:4.1}  {:4.1}/s {:4.1} {:5.2} ({:.1})  {script}",
        slid / (count.max(1) as f32 * STEP) * 100.0,
        fastest.0 / STEP * 100.0,
        fastest.1 as f32 * STEP,
        farthest * 100.0,
        high.0 * 100.0,
        high.1 as f32 * STEP,
        low.0 * 100.0,
        low.1 as f32 * STEP,
        jolt.0,
        rig.bones[jolt.1].name,
        jolt.2 as f32 * STEP,
        changes as f32 / seconds,
        top,
        spent,
        most
    );
}
