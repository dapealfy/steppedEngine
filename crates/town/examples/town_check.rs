//! Settles the island and says how many houses every town has, how many of them
//! stand behind others, and whether a path leads to each of those.
//! `cargo run --release -p studio-town --example town_check [-- FILE]`
//! With a file it writes every path into it, one on each line: its footing, half
//! its width, and its points as east, south and height.

use std::sync::Arc;
use std::time::Instant;

use studio_core::*;
use studio_town::Settled;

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
    let before = Instant::now();
    let settled = Settled::new(&scene, &network, &heights, &pools);
    let seconds = before.elapsed().as_secs_f32();
    let lost = settled.unreached(&network);

    println!("{:24} {:>7} {:>7} {:>10}", "", "houses", "behind", "no path to");
    for town in scene.towns.iter().filter(|it| it.density > 0.0) {
        let own = |index: &&usize| settled.lots[**index].owner == town.id;
        let all = settled.lots.iter().filter(|it| it.owner == town.id);
        let behind = all.clone().filter(|it| it.inner).count();
        println!("{:24} {:7} {behind:7} {:10}", town.name, all.count(), lost.iter().filter(own).count());
    }
    for &index in lost.iter().take(12) {
        let lot = &settled.lots[index];
        println!("no path to the {:?} at {:.0}, {:.0}", lot.kind, lot.front.x, lot.front.y);
    }
    if let Some(file) = std::env::args().nth(1) {
        let line = |it: &Pathway| {
            let points = it.points.iter().map(|(at, height)| format!(" {:.2},{:.2},{height:.2}", at.x, at.y));
            format!("{:?} {:.2}{}", it.footing, it.half, points.collect::<String>())
        };
        std::fs::write(file, settled.paths.iter().map(line).collect::<Vec<_>>().join("\n")).expect("it can be written");
    }
    let long: f32 = settled.paths.iter().flat_map(|it| it.points.windows(2)).map(|it| it[0].0.distance(it[1].0)).sum();
    println!(
        "{} buildings, {} paths with {:.1} km in all, settled in {seconds:.1} s, {} pieces for the GPU instead of {}",
        settled.lots.len(),
        settled.paths.len(),
        long / 1000.0,
        settled.roads.pieces.len(),
        network.pieces.len(),
    );
}
