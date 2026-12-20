//! Measures how long terrain takes to build, to keep sliders responsive:
//! `cargo run --release -p studio-core --example build_timing`

use std::time::Instant;

use studio_core::{Gpu, Layer, LayerKind, Scene, Terrain};

/// Milliseconds until the GPU has finished, the middle one of several tries.
fn milliseconds(gpu: &Gpu, terrain: &mut Terrain, layers: &[Layer]) -> f64 {
    let mut times = [0.0; 7].map(|_: f64| {
        terrain.build(gpu, &[]);
        wait(gpu);
        let start = Instant::now();
        terrain.build(gpu, layers);
        wait(gpu);
        start.elapsed().as_secs_f64() * 1000.0
    });
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

fn wait(gpu: &Gpu) {
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU finishes");
}

fn main() {
    let gpu = Gpu::open().expect("a GPU");
    for resolution in [1025, 2049, 4097] {
        println!("{resolution} samples a side, in milliseconds");
        let mut terrain = Terrain::new(&gpu, 2048.0, resolution);
        for kind in LayerKind::examples() {
            let layer = Layer::new(kind);
            let name = layer.name.clone();
            println!(
                "{:>7.1}  {name}",
                milliseconds(&gpu, &mut terrain, &[layer])
            );
        }
        let example = Scene::example().layers;
        println!(
            "{:>7.1}  the example scene",
            milliseconds(&gpu, &mut terrain, &example)
        );
        let start = Instant::now();
        terrain.heights_now(&gpu);
        println!(
            "{:>7.1}  copy for the processor",
            start.elapsed().as_secs_f64() * 1000.0
        );
    }
}
