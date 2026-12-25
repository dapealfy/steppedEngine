//! Temporary: writes how high the ground of the island is, every two metres.
use std::sync::Arc;
use glam::vec2;
use studio_core::{Gpu, Network, Scene, Terrain};

fn main() {
    let gpu = Gpu::open().expect("a GPU");
    let scene = Scene::island();
    let roads = Arc::new(Network::of(&scene));
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&roads);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    terrain.heights_now(&gpu);
    let heights = terrain.heights();
    let side = (scene.size / 2.0) as i32;
    let mut all = Vec::with_capacity((side * side) as usize);
    for j in 0..side {
        for i in 0..side {
            let p = vec2(i as f32, j as f32) * 2.0 - scene.size / 2.0 + 1.0;
            all.push(heights.height(p.x, p.y));
        }
    }
    std::fs::write(std::env::args().nth(1).unwrap(), bytemuck::cast_slice::<f32, u8>(&all)).unwrap();
    println!("{side} a side, size {}, sea {:?}", scene.size, scene.sea);
}
