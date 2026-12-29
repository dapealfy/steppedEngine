//! Settles the island and says what stands on its beaches, town by town, and how long that
//! takes. `cargo run --release -p studio-town --example beach_check [-- FILE]`
//! With a file it writes every camp into it, one on each line: what it is, east, south, its
//! height above the sea, how steep the sand is, how much goes on there from 0 to 1, and which
//! way the sea is, east and south.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use glam::vec2;
use studio_core::*;
use studio_town::{Settled, beach};

fn main() {
    let gpu = Gpu::open().expect("a GPU");
    let scene = Scene::island();
    let network = Arc::new(Network::of(&scene));
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&network);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    let heights = terrain.heights_now(&gpu).clone();
    let pools: Vec<Pool> = scene.lakes.iter().filter_map(|lake| lake.fill(&heights, scene.sea)).collect();
    let settled = Settled::new(&scene, &network, &heights, &pools);
    let before = Instant::now();
    let camps = beach::settle(&heights, scene.sea, &settled.roads, &scene.towns, &settled.lots, &settled.green);
    let seconds = before.elapsed().as_secs_f32();
    assert_eq!(camps, settled.camps, "the same beaches every time");

    // What stands within a town, or close to it, and on the coasts between them.
    let home = |at: glam::Vec2| {
        let towns = scene.towns.iter().filter(|town| town.density > 0.0);
        let close = towns.map(|town| (at.distance(town.centre) - town.radius, town)).min_by(|a, b| a.0.total_cmp(&b.0));
        close.filter(|it| it.0 < 250.0).map_or("elsewhere", |it| it.1.name.as_str())
    };
    let mut towns: BTreeMap<&str, BTreeMap<String, usize>> = BTreeMap::new();
    for camp in &camps {
        let counts = towns.entry(home(vec2(camp.foot.x, camp.foot.z))).or_default();
        *counts.entry(format!("{:?}", camp.kind)).or_default() += 1;
        *counts.entry("places for people".into()).or_default() += camp.rests().len();
    }
    for (town, counts) in &towns {
        let all: Vec<String> = counts.iter().map(|(what, count)| format!("{count} {what}")).collect();
        println!("{town}: {}", all.join(", "));
    }
    println!("{} camps, found in {:.0} ms", camps.len(), 1000.0 * seconds);

    if let Some(file) = std::env::args().nth(1) {
        let sea = scene.sea.unwrap_or(0.0);
        let line = |it: &beach::Camp| {
            let (at, to_sea) = (it.foot, -it.inland);
            format!("{:?},{:.2},{:.2},{:.2},{:.3},{:.2},{:.2},{:.2}", it.kind, at.x, at.z, at.y - sea, it.steep, it.life, to_sea.x, to_sea.y)
        };
        let lines = camps.iter().map(line);
        std::fs::write(file, lines.collect::<Vec<_>>().join("\n")).expect("it can be written");
    }
}
