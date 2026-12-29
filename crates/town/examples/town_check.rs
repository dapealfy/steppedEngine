//! Settles the island and says how many houses every town has, how many of them
//! stand behind others, whether a path leads to each of those, and what stands along
//! the streets of each town.
//! `cargo run --release -p studio-town --example town_check [-- FILE]`
//! With a file it writes every path into it, one on each line: its footing, half
//! its width, and its points as east, south and height.

use std::sync::Arc;
use std::time::Instant;

use studio_core::*;
use studio_town::{Facts, Settled};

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
    for town in scene.towns.iter().filter(|it| it.density > 0.0) {
        let mut kinds: Vec<(usize, BuildingKind)> = Vec::new();
        for lot in settled.lots.iter().filter(|it| it.owner == town.id && !it.inner) {
            match kinds.iter_mut().find(|it| it.1 == lot.kind) {
                Some(it) => it.0 += 1,
                None => kinds.push((1, lot.kind)),
            }
        }
        kinds.sort_by_key(|it| std::cmp::Reverse(it.0));
        let told: Vec<String> = kinds.iter().map(|(count, kind)| format!("{count} {}", kind.label())).collect();
        println!("along the streets of {}: {}", town.name, told.join(", "));
    }
    for town in scene.towns.iter().filter(|it| it.density > 0.0) {
        // Yards where cars stand, and those that are only for scooters.
        let own = settled.lots.iter().zip(&settled.facts).filter(|it| it.0.owner == town.id && !it.0.inner);
        let count = |some: &dyn Fn(&Facts) -> bool| own.clone().filter(|it| some(it.1)).count();
        let (cars, scooters) = (count(&|it| !it.car_bays.is_empty()), count(&|it| it.car_bays.is_empty() && !it.bays.is_empty()));
        let bays = own.clone().map(|it| it.1.car_bays.len()).sum::<usize>();
        println!("yards at the streets of {}: {cars} with {bays} places for cars, {scooters} for scooters only, of {} lots", town.name, own.count());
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
