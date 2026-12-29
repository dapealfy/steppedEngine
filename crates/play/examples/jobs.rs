//! Whether RydeGo has work for him wherever he is: asks for it a few times at many places along
//! the roads of the island, on foot and in a car, and tells where there was none, how far he has
//! to go, and what he gets for it.
//! `cargo run --release -p studio-play --example jobs [-- 1087.9,-2364.7 -872,1717]`
//! With places it asks there instead, and tells every job.

use std::sync::Arc;
use std::time::Duration;

use glam::{Vec2, Vec3, vec2};
use studio_core::*;
use studio_play::pocket::Pocket;
use studio_play::{Controls, Land, Play, STEP, Start};
use studio_town::Settled;

/// So often it asks at each place, and so many places along the roads there are.
const TIMES: usize = 4;
const PLACES: usize = 160;

fn main() {
    let named: Vec<Vec2> = std::env::args()
        .skip(1)
        .filter_map(|it| it.split_once(',').and_then(|(x, z)| Some(vec2(x.parse().ok()?, z.parse().ok()?))))
        .collect();
    let gpu = Gpu::open().expect("a GPU");
    let scene = Scene::island();
    let network = Arc::new(Network::of(&scene));
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&network);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    let heights = terrain.heights_now(&gpu).clone();
    let settled = Arc::new(Settled::new(&scene, &network, &heights, &[]));
    let land = Land {
        heights: Arc::new(settled.ground(&heights)),
        roads: settled.roads.clone(),
        settled: settled.clone(),
        sea: scene.sea,
        pools: Vec::new(),
        swell: Swell::default(),
    };
    let mut play = Play::new(land, Start::Looking { eye: vec3_of(vec2(1157.0, -2231.0), 30.0), forward: Vec3::new(0.0, -0.3, -1.0).normalize() });
    play.populate(Vec::new());
    while play.status().loading {
        play.update(STEP, &Controls::default());
        std::thread::sleep(Duration::from_millis(1));
    }
    let mut pocket = Pocket::new();
    let everywhere = || {
        let ways: Vec<_> = settled.roads.ways.iter().filter(|it| it.course.length > 60.0).collect();
        let all: f32 = ways.iter().map(|it| it.course.length).sum();
        (0..PLACES).filter_map(move |it| {
            let mut along = all * (it as f32 + 0.5) / PLACES as f32;
            let way = ways.iter().find(|it| {
                let here = along < it.course.length;
                along -= if here { 0.0 } else { it.course.length };
                here
            })?;
            Some(way.course.at(along).place)
        })
    };
    let places: Vec<Vec2> = if named.is_empty() { everywhere().collect() } else { named.clone() };
    for (how, on_foot) in [("on foot", true), ("in a car", false)] {
        let (mut none, mut to_first, mut ways, mut rusos) = (0, Vec::new(), Vec::new(), Vec::new());
        for &place in &places {
            for _ in 0..TIMES {
                match pocket.would_offer(&play, place, on_foot) {
                    Some(job) => {
                        if !named.is_empty() {
                            println!("{how} at {place:.0}: {} from {} to {}, {:.0} m to there and then {:.0} m, {} rusos", job.what, job.from, job.to, job.away, job.metres, job.rusos);
                        }
                        to_first.push(job.away);
                        ways.push(job.metres);
                        rusos.push(job.rusos as f32);
                    }
                    None => {
                        none += 1;
                        println!("{how} at {place:.0}: nothing");
                    }
                }
            }
        }
        let tell = |list: &mut Vec<f32>| {
            list.sort_by(f32::total_cmp);
            let at = |share: f32| list.get((share * (list.len().max(1) - 1) as f32) as usize).copied().unwrap_or(0.0);
            format!("{:.0} / {:.0} / {:.0}", at(0.0), at(0.5), at(1.0))
        };
        println!("{how}: {none} of {} times nothing; least, middle, most: {} m to fetch it, {} m to bring it, {} rusos", places.len() * TIMES, tell(&mut to_first), tell(&mut ways), tell(&mut rusos));
    }
}

fn vec3_of(it: Vec2, up: f32) -> Vec3 {
    Vec3::new(it.x, up, it.y)
}
