//! Measures how long terrain takes to build, to keep sliders responsive:
//! `cargo run --release -p studio-core --example build_timing`

use std::time::Instant;

use glam::vec2;
use studio_core::{Gpu, Layer, LayerKind, Raster, Scene, Sculpt, Stroke, Terrain, Touch};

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
    }
    for (name, scene) in [("valley", Scene::valley()), ("island", Scene::island())] {
        println!("the {name}, {} km wide", scene.size / 1024.0);
        let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
        let whole = milliseconds(&gpu, &mut terrain, &scene.layers);
        println!("{whole:>7.1}  everything");
        let mut draft = Terrain::new(&gpu, scene.size, 1025);
        let quick = milliseconds(&gpu, &mut draft, &scene.layers);
        println!("{quick:>7.1}  a draft");
        let start = Instant::now();
        terrain.heights_now(&gpu);
        let copy = start.elapsed().as_secs_f64() * 1000.0;
        println!("{copy:>7.1}  copy for the processor");
        for radius in [20.0, 100.0, 500.0] {
            let times = stroke(&gpu, &mut terrain, &scene, radius);
            println!("{times:>7.1}  a frame of sculpting with a brush of {radius} m");
        }
    }
}

/// Milliseconds for one frame of a moving brush: shaping the map, rebuilding
/// the ground below it, and waiting for the GPU.
fn stroke(gpu: &Gpu, terrain: &mut Terrain, scene: &Scene, radius: f32) -> f64 {
    let blank = Raster::new(scene.resolution() as usize);
    let mut stroke = Stroke::new(&blank, scene.size);
    let mut layers = scene.layers.clone();
    layers.push(Layer::new(LayerKind::Sculpt(Sculpt::default())));
    let last = layers.len() - 1;
    let mut times: Vec<f64> = (0..60)
        .map(|frame| {
            let at = |frame: i32| vec2(frame as f32 * 5.0 - 150.0, 300.0);
            let start = Instant::now();
            let touch = Touch {
                path: &[at(frame - 1), at(frame)],
                radius,
                softness: 0.8,
            };
            stroke.smooth(terrain.heights(), &touch, 0.1);
            stroke.lift(terrain.heights(), &touch, 0.2);
            let map = stroke.map().clone().into();
            layers[last].kind = LayerKind::Sculpt(Sculpt { map });
            terrain.build(gpu, &layers);
            wait(gpu);
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}
