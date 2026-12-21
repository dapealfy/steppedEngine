//! How long it takes to work out the roads of the island and what stands on them.
use std::time::Instant;

use studio_core::structures::Structures;
use studio_core::{Gpu, Network, Scene, Terrain};

fn main() {
    let gpu = Gpu::open().expect("a GPU");
    let scene = Scene::island();
    let started = Instant::now();
    let network = Network::new(&scene.roads, scene.size);
    let roads = started.elapsed();
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    let ground = terrain.heights_now(&gpu);
    let started = Instant::now();
    let made = Structures::new(&network, ground, scene.sea);
    println!(
        "network {:.1} ms, structures {:.1} ms: {} triangles in {} parts",
        roads.as_secs_f64() * 1000.0,
        started.elapsed().as_secs_f64() * 1000.0,
        made.indices.len() / 3,
        made.parts.len()
    );
}
