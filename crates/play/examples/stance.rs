//! Lets the traffic around places of the island run without a window and tells how far the
//! tyres of every car and scooter are from the road below them: on level roads, on slopes,
//! over crests, on bridges and in tunnels, for those of the traffic and for those that the
//! physics moves, which are the player's own car and, with `TOWN=1`, the parked ones.
//! `cargo run --release -p studio-play --example stance -- "20,1040;1128,-2247" 40 [gaps.csv]`

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use glam::{Vec3, vec2};
use studio_assets::cars::Role;
use studio_core::*;
use studio_play::{Controls, Land, Make, Play, STEP, Start};
use studio_town::Settled;

/// A road is a slope from this rise per metre on, and a crest or a dip where its rise changes by
/// this much within twelve metres.
const SLOPE: f32 = 0.04;
const CREST: f32 = 0.02;
/// A tyre touches the road if it is no further from it than this, in metres.
const TOUCHES: f32 = 0.02;

/// What has been seen of some tyres.
#[derive(Default)]
struct Seen {
    gaps: Vec<f32>,
    worst: Option<(f32, String)>,
}

impl Seen {
    fn add(&mut self, gap: f32, tell: impl Fn() -> String) {
        self.gaps.push(gap);
        if self.worst.as_ref().is_none_or(|it| gap.abs() > it.0.abs()) {
            self.worst = Some((gap, tell()));
        }
    }

    fn line(&mut self) -> String {
        self.gaps.sort_by(f32::total_cmp);
        let count = self.gaps.len();
        let at = |share: f32| 100.0 * self.gaps[((count - 1) as f32 * share) as usize];
        let touch = self.gaps.iter().filter(|it| it.abs() <= TOUCHES).count();
        let worst = self.worst.as_ref().map_or(String::new(), |it| format!("{:+.1} cm {}", 100.0 * it.0, it.1));
        format!(
            "{count:6} tyres, {:5.1} % touch, cm: lowest {:+5.1}, 5 % {:+5.1}, middle {:+5.1}, 95 % {:+5.1}, highest {:+5.1}; worst {worst}",
            100.0 * touch as f32 / count as f32,
            at(0.0),
            at(0.05),
            at(0.5),
            at(0.95),
            at(1.0),
        )
    }
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let numbers = |word: &str| word.split(',').filter_map(|it| it.trim().parse::<f32>().ok()).collect::<Vec<_>>();
    let seconds: f32 = words.get(1).and_then(|it| it.parse().ok()).unwrap_or(40.0);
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
    let makes = cars.map_or_else(|_| vec![Make::stand_in()], |it| Make::all(&it));
    // Cars are only parked where houses are, which takes a while longer.
    let town = std::env::var_os("TOWN").is_some();
    let settled = if town { Settled::new(&scene, &network, &heights, &[]) } else { Settled::default() };
    let network = if town { settled.roads.clone() } else { network };
    let heights = Arc::new(settled.ground(&heights));
    let settled = Arc::new(settled);

    // How each model stands on the plane that its kind takes for the road.
    println!("the wheels of each model: how far their lowest corner is above the road at rest, and their radius in the model and for the physics, in cm");
    for make in &makes {
        let kind = make.kind;
        let wheels = make.parts.iter().filter_map(|it| match it.role {
            Role::Wheel(which) => Some(format!("{which}: {:+.1} ({:.1} and {:.1})", 100.0 * (it.low.y + kind.ride()), 50.0 * (it.high.y - it.low.y), 100.0 * kind.radius(usize::from(which).min(3)))),
            _ => None,
        });
        println!("  {:24} rides {:.3} m, {}", kind.name, kind.ride(), wheels.collect::<Vec<_>>().join(", "));
    }

    let mut lines = String::from("place,key,name,led,where,x,y,z,speed,grade,way,half,across,crown,front left,front right,back left,back right\n");
    let mut all: BTreeMap<(bool, &str), Seen> = BTreeMap::new();
    let mut names: BTreeMap<(bool, &str), Seen> = BTreeMap::new();
    for place in words.first().map_or("20,1040", String::as_str).split(';') {
        let at = numbers(place);
        let at = vec2(at[0], at[1]);
        let land = Land {
            heights: heights.clone(),
            roads: network.clone(),
            settled: settled.clone(),
            sea: scene.sea,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let eye = Vec3::new(at.x, land.ground(at) + 2.0, at.y);
        let mut play = Play::new(land, Start::Riding { eye, forward: Vec3::new(0.7, -0.6, 0.7).normalize() });
        play.bring(makes.clone());
        play.populate(Vec::new());
        while play.status().loading {
            play.update(STEP, &Controls::default());
            std::thread::sleep(Duration::from_millis(1));
        }
        let mut here: BTreeMap<(bool, &str), Seen> = BTreeMap::new();
        for step in 0..(seconds / STEP) as usize {
            play.time += STEP;
            play.update(STEP, &Controls::default());
            if step % 12 != 0 || step < 120 {
                continue;
            }
            for it in play.stances() {
                let level = it.place.y - 0.5;
                let flat = vec2(it.place.x, it.place.z);
                let Some(near) = network.at_level(flat, level, usize::MAX).filter(|near| near.edge < 0.5) else { continue };
                let way = &network.ways[near.way];
                let grade = |along: f32| way.course.at(along.clamp(0.0, way.course.length)).grade;
                let bends = (grade(near.along + 6.0) - grade(near.along - 6.0)).abs();
                let on = if network.tunnel_at(it.place).is_some() {
                    "tunnel"
                } else if way.bridges.iter().any(|bridge| (bridge.start - 3.0..bridge.end + 3.0).contains(&near.along)) {
                    "bridge"
                } else if bends > CREST {
                    "crest"
                } else if near.station.grade.abs() > SLOPE {
                    "slope"
                } else {
                    "level"
                };
                let told: Vec<String> = it.gaps.iter().map(|gap| gap.map_or(String::new(), |gap| format!("{gap:.3}"))).collect();
                lines += &format!(
                    "{},{},{},{},{on},{:.1},{:.2},{:.1},{:.1},{:.3},{},{:.1},{:.2},{:.3},{}\n",
                    place.replace(',', " "), it.key, it.name, it.led, it.place.x, it.place.y, it.place.z, it.speed, near.station.grade, near.way, way.half_at(near.along), near.across, near.station.height, told.join(",")
                );
                for gap in it.gaps.into_iter().flatten() {
                    let tell = || format!("of {} at {:.1}, {:.1}, {:.1} near {place}", it.name, it.place.x, it.place.y, it.place.z);
                    for seen in [&mut all, &mut here] {
                        seen.entry((it.led, on)).or_default().add(gap, tell);
                    }
                    names.entry((it.led, it.name)).or_default().add(gap, tell);
                }
            }
        }
        println!("around {place}:");
        for ((led, on), seen) in &mut here {
            println!("  {:8} {on:7} {}", if *led { "traffic" } else { "physics" }, seen.line());
        }
    }
    println!("everywhere:");
    for ((led, on), seen) in &mut all {
        println!("  {:8} {on:7} {}", if *led { "traffic" } else { "physics" }, seen.line());
    }
    println!("each make:");
    for ((led, name), seen) in &mut names {
        println!("  {:8} {name:24} {}", if *led { "traffic" } else { "physics" }, seen.line());
    }
    if let Some(file) = words.get(2) {
        std::fs::write(file, lines).expect("a place for the lines");
    }
}
