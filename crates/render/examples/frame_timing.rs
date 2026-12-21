//! Measures how long the GPU needs for a frame, without a window or a display
//! to hold it up. Good for comparing changes:
//! `cargo run --release -p studio-render --example frame_timing`
//! Behind `--`, `island` measures the large world, and parts of names after that
//! leave only those plantings: `island Grass`, or `island -` for none. `city`
//! goes through the streets of the island's city instead, and `shortcut` along
//! a street between rice fields. `empty` behind them leaves out all houses, and
//! `no Rice` the plantings with that in their name.

use std::sync::Arc;

use glam::{UVec2, uvec2, vec3};
use studio_core::{Gpu, Lake, Network, Scene, Terrain};
use studio_render::{Camera, GpuTimer, Renderer, View, World};

const FRAMES: usize = 240;

fn main() {
    let gpu = Gpu::open().expect("a GPU");
    // "island" as an argument measures the large world.
    let which = std::env::args().nth(1).unwrap_or_default();
    let street = match which.as_str() {
        "city" => Some("Jalan Sudirman"),
        "shortcut" => Some("Jalan Shortcut Canggu"),
        _ => None,
    };
    let mut scene = match which.as_str() {
        "island" | "city" | "shortcut" => Scene::island(),
        _ => Scene::valley(),
    };
    // Further arguments leave only the plantings whose names contain one of them.
    let only: Vec<String> = std::env::args().skip(2).collect();
    if street.is_some() {
        if only.first().is_some_and(|it| it == "empty") {
            scene.towns.clear();
            scene.roads.iter_mut().for_each(|road| road.lines = studio_core::Lines::None);
        } else if only.len() > 1 {
            scene.plantings.retain(|planting| !planting.name.contains(&only[1]));
        }
    } else if !only.is_empty() {
        let named = |name: &str| only.iter().any(|part| name.contains(part.as_str()));
        scene.plantings.retain(|planting| named(&planting.name));
    }
    let roads = Arc::new(Network::new(&scene.roads, scene.size));
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&roads);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    terrain.heights_now(&gpu);
    let heights = terrain.heights();
    let fill = |lake: &Lake| lake.fill(heights, scene.sea);
    let pools: Vec<_> = scene.lakes.iter().filter_map(fill).collect();
    let world = World {
        scene: &scene,
        terrain: &terrain,
        heights,
        pools: &pools,
        roads: &roads,
        revision: 0,
    };
    let mut renderer = Renderer::new(&gpu, wgpu::TextureFormat::Bgra8Unorm);
    if let Err(problem) = renderer.load(&gpu, &studio_assets::library_folder(), &[]) {
        println!("without textures: {problem}");
    }

    if let Some(street) = street {
        // Along the street at the height of a driver, and above the roofs.
        let street = scene.roads.iter().find(|road| road.name == street);
        let course = street.expect("the island has this street").course();
        for (name, height, look) in [("driving", 1.6, 0.0), ("roofs", 35.0, -0.25), ("high", 220.0, -0.6)] {
            let mut slowest = (0.0_f32, 0.0);
            const STOPS: usize = 80;
            let mut times: Vec<f32> = (0..STOPS)
                .filter_map(|frame| {
                    let along = course.length * (0.04 + 0.9 * frame as f32 / STOPS as f32);
                    let at = course.at(along);
                    let eye = vec3(at.place.x, at.height + height, at.place.y);
                    let ahead = vec3(at.ahead.x, look, at.ahead.y);
                    let view = View {
                        camera: Camera::looking_at(eye, eye + ahead * 100.0),
                        settled: true,
                        ..Default::default()
                    };
                    let taken = time(&gpu, &mut renderer, world, &view, uvec2(1120, 818))?;
                    if taken > slowest.0 {
                        slowest = (taken, along);
                    }
                    Some(taken)
                })
                .collect();
            times.sort_by(f32::total_cmp);
            let at = |share: f32| times[((times.len() - 1) as f32 * share) as usize];
            println!(
                "{name:<8} {:>5.2} ms in the middle, {:>5.2} ms for the slowest tenth, {:>5.2} at worst, {:.0} m along",
                at(0.5), at(0.9), slowest.0, slowest.1
            );
        }
        let settled = renderer.settled();
        println!("{} lots, {} poles, {} cables", settled.lots.len(), settled.poles.len(), settled.cables.len());
        for service in [studio_render::Service::Telecom, studio_render::Service::Power] {
            let served: std::collections::HashSet<u32> = (settled.cables.iter())
                .filter_map(|it| it.serves.filter(|it| it.1 == service).map(|it| it.0))
                .collect();
            println!("{} lots have {service:?}", served.len());
            let without = settled.lots.iter().zip(0..).filter(|(_, index)| !served.contains(index));
            for (lot, _) in without.take(6) {
                println!("  but not a {:?} at {:.0}", lot.kind, lot.front);
            }
        }
        let mut plants = std::collections::BTreeMap::new();
        for plant in settled.facts.iter().flat_map(|it| &it.plants) {
            *plants.entry(plant.asset).or_insert(0) += 1;
        }
        println!("in gardens: {plants:?}");
        return;
    }

    // Once around the world: close to the ground, and from high above it.
    for (name, height, radius, pitch) in [
        ("low", 30.0, 0.28 * scene.size, -0.12),
        ("high", 0.45 * scene.size, 0.73 * scene.size, -0.6),
    ] {
        for size in [uvec2(1600, 1248), uvec2(800, 624)] {
            let mut times: Vec<f32> = (0..FRAMES)
                .filter_map(|frame| {
                    let angle = frame as f32 / FRAMES as f32 * std::f32::consts::TAU;
                    let (x, z) = (angle.cos() * radius, angle.sin() * radius);
                    let eye = vec3(x, heights.height(x, z) + height, z);
                    let ahead = vec3(-angle.sin() - angle.cos(), pitch, angle.cos() - angle.sin());
                    let view = View {
                        camera: Camera::looking_at(eye, eye + ahead * 300.0),
                        ..Default::default()
                    };
                    time(&gpu, &mut renderer, world, &view, size)
                })
                .collect();
            times.sort_by(f32::total_cmp);
            let at = |share: f32| times[((times.len() - 1) as f32 * share) as usize];
            println!(
                "{name:<5} {:>4}x{:<4}  {:>5.2} ms in the middle, {:>5.2} ms for the slowest tenth",
                size.x,
                size.y,
                at(0.5),
                at(0.9)
            );
        }
    }
}

fn time(
    gpu: &Gpu,
    renderer: &mut Renderer,
    world: World<'_>,
    view: &View,
    size: UVec2,
) -> Option<f32> {
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let mut timer = GpuTimer::new(gpu).expect("a GPU that can time itself");
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    renderer.draw(gpu, &mut encoder, world, view, size, Some(&timer));
    renderer.show(&mut encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &target.create_view(&Default::default()),
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations::default(),
        })],
        timestamp_writes: Some(timer.last_pass()),
        ..Default::default()
    }));
    timer.finish(&mut encoder);
    gpu.queue.submit([encoder.finish()]);
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU finishes");
    timer.take(gpu)
}
