//! Measures how long the GPU needs for a frame, without a window or a display
//! to hold it up. Good for comparing changes:
//! `cargo run --release -p studio-render --example frame_timing`
//! Behind `--`, `island` measures the large world, and parts of names after that
//! leave only those plantings: `island Grass`, or `island -` for none. `city`
//! goes through the streets of the island's city instead, and `shortcut` along
//! a street between rice fields, `renon` around the monument in its park, and
//! `gwk` up the street to Garuda Agung, looking at the statue.
//! `water` measures animated island water in Play at 70% of 2560×1600, or at
//! another share: `water 50`. `passes` behind it tells the passes apart, `ripples`
//! lets a car plough through the water, and the name of a view (`lake`, `sea`,
//! `river` or `falls`) leaves out the others.
//! `water pictures FILE FOLDER` draws what a player would see instead. Every line
//! of the file names a picture, where the camera stands, what it looks at, and
//! if wanted the time in seconds, with spaces between them. Behind the time a
//! car or a person can go through the water: `car` or `person`, where they are in
//! the picture, which way they go, east and south, at how many metres a second,
//! and how many seconds they have been going.
//! Add `skyEngine` to include the effects of Play in the street measurements.
//! `empty` behind them leaves out all houses, and
//! `no Rice` the plantings with that in their name.

use std::sync::Arc;

use glam::{UVec2, Vec2, uvec2, vec2, vec3};
use studio_core::{Gpu, Lake, Network, Scene, Terrain, right_of};
use studio_render::{By, Camera, Dip, GpuTimer, Renderer, Settled, Spray, Stir, View, World};

const FRAMES: usize = 240;

fn main() {
    let gpu = Gpu::open().expect("a GPU");
    // "island" as an argument measures the large world.
    let which = std::env::args().nth(1).unwrap_or_default();
    let street = match which.as_str() {
        "city" => Some("Jalan Raya Kemenangan"),
        "shortcut" => Some("Jalan Shortcut Canggala"),
        "renon" => Some("Lintasan Lari Selatan"),
        "gwk" => Some("Jalan Garuda Agung"),
        _ => None,
    };
    let mut scene = match which.as_str() {
        "island" | "water" | "city" | "shortcut" | "renon" | "gwk" => Scene::island(),
        _ => Scene::valley(),
    };
    // Further words change a town: "empty" takes its houses and lines away,
    // "plain" its pavements and what grows between the lanes, and "-Rice" every
    // planting with that in its name. Elsewhere they name the plantings to keep.
    let words: Vec<String> = std::env::args().skip(2).collect();
    for word in &words {
        match word.as_str() {
            _ if street.is_none() => {}
            "only" | "driving" | "roofs" | "high" | "memory" | "skyEngine" => {}
            "empty" => {
                scene.towns.clear();
                scene.roads.iter_mut().for_each(|road| road.lines = studio_core::Lines::None);
            }
            "plain" => {
                for road in &mut scene.roads {
                    road.pavement = Some(studio_core::Pavement::None);
                    (road.surface, road.median) = (studio_core::Surface::Asphalt, 0.0);
                }
            }
            other => {
                let name = other.trim_start_matches('-');
                scene.plantings.retain(|planting| !planting.name.contains(name));
            }
        }
    }
    if which != "water" && street.is_none() && !words.is_empty() {
        let named = |name: &str| words.iter().any(|part| name.contains(part.as_str()));
        scene.plantings.retain(|planting| named(&planting.name));
    }
    let memory = words.iter().any(|it| it == "memory");
    let watch = |when: &str| {
        if memory {
            footprint(when);
        }
    };
    let roads = Arc::new(if which == "water" {
        Network::of(&scene)
    } else {
        Network::new(&scene.roads, scene.size)
    });
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&roads);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    terrain.heights_now(&gpu);
    let fill = |lake: &Lake| lake.fill(terrain.heights(), scene.sea);
    let pools: Vec<_> = scene.lakes.iter().filter_map(fill).collect();
    if let Some(levelled) = Settled::new(&scene, &roads, terrain.heights(), &pools).levelled() {
        terrain.level(&gpu, levelled);
    }
    let heights = terrain.heights();
    watch("the ground");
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
    watch("the library");

    if which == "water" && words.first().is_some_and(|it| it == "pictures") {
        let views = std::fs::read_to_string(&words[1]).expect("a file with views");
        let width = words.get(3).and_then(|it| it.parse().ok()).unwrap_or(1152);
        let shown = uvec2(width, width * 5 / 8);
        for line in views.lines().filter(|it| !it.trim().is_empty() && !it.starts_with('#')) {
            let mut parts = line.split_whitespace();
            let name = parts.next().expect("a name");
            let mut goes = None;
            let mut it = Vec::new();
            for part in parts {
                match part {
                    "car" | "person" => goes = Some((part == "car", it.len())),
                    number => it.push(number.parse::<f32>().expect("a number")),
                }
            }
            let goes = goes.map(|(car, at)| Goes {
                car,
                to: vec2(it[at], it[at + 1]),
                way: vec2(it[at + 2], it[at + 3]).normalize(),
                speed: it[at + 4],
                seconds: it[at + 5],
            });
            let camera = Camera::looking_at(vec3(it[0], it[1], it[2]), vec3(it[3], it[4], it[5]));
            let time = it.get(6).copied().unwrap_or(20.0);
            picture(&gpu, &mut renderer, world, (camera, time, shown), goes, &format!("{}/{name}.png", words[2]));
        }
        return;
    }

    if which == "water" {
        let shown = uvec2(2560, 1600);
        let percent = words.first().and_then(|it| it.parse::<u32>().ok()).unwrap_or(70).clamp(25, 100);
        let size = shown * percent / 100;
        println!("Drawing {size} upscaled to {shown}, including CPU submission and GPU wait");
        /// Frames until everything is there, and frames that count.
        const WARM: usize = 12;
        const COUNTED: usize = 60;
        let passes = words.iter().any(|it| it == "passes");
        let ripples = words.iter().any(|it| it == "ripples");
        let views = [
            ("lake", vec3(130., 236., -1020.), vec3(300., 230., -1190.)),
            ("sea", vec3(922., 4., 2050.), vec3(980., 2., 1930.)),
            ("river", vec3(-541., 26., 525.), vec3(-541., 24., 475.)),
            ("falls", vec3(-406., 99., 106.), vec3(-415., 99., 95.)),
        ];
        let chosen = |name: &str| words.iter().any(|it| it == name);
        let all = !views.iter().any(|it| chosen(it.0));
        for (name, eye, target) in views.into_iter().filter(|it| all || chosen(it.0)) {
            let mut times = Vec::new();
            let mut parts: Vec<(&str, f32)> = Vec::new();
            for i in 0..WARM + COUNTED {
                let t = i as f32 / 30.0;
                let view = View {
                    camera: Camera::looking_at(eye + vec3(t.sin(), 0., 0.), target),
                    time: t,
                    sky_engine: true,
                    settled: true,
                    blended: true,
                    shown,
                    ..Default::default()
                };
                let start = std::time::Instant::now();
                if ripples {
                    let ahead = (target - eye).normalize();
                    let way = vec2(-ahead.z, ahead.x);
                    let near = eye + ahead * 9.0;
                    let car = Goes { car: true, to: vec2(near.x, near.z), way, speed: 4.0, seconds: 0.0 };
                    car.stir(&gpu, &mut renderer, (COUNTED / 2) as f32 / 30.0 - t);
                    let level = eye.y - 2.5;
                    let sprays: Vec<Spray> = (0..12)
                        .map(|n| {
                            let aside = (n as f32 * 0.618 + t * 7.0).fract() - 0.5;
                            let place = vec3(near.x + way.x * 3.0 * aside, level, near.z + way.y * 3.0 * aside);
                            let velocity = vec3(2.0 * aside, 4.5 + 2.0 * aside, 1.0);
                            Spray { place, velocity, size: 0.3, lasts: 1.1, level, fine: (n % 6 / 5) as f32, stuff: 0 }
                        })
                        .collect();
                    renderer.splash(&gpu, t, &sprays);
                }
                let (gpu_ms, took) = time_parts(&gpu, &mut renderer, world, &view, size, passes).expect("GPU timestamp");
                if i < WARM {
                    continue;
                }
                times.push((start.elapsed().as_secs_f32() * 1000.0, gpu_ms));
                // The four shadow maps count as one.
                for (part, ms) in took {
                    match parts.iter_mut().find(|it| it.0 == part) {
                        Some(known) => known.1 += ms,
                        None => parts.push((part, ms)),
                    }
                }
            }
            times.sort_by(|a, b| a.0.total_cmp(&b.0));
            let fps = 1000.0 * times.len() as f32 / times.iter().map(|t| t.0).sum::<f32>();
            let gpu_ms = times.iter().map(|t| t.1).sum::<f32>() / times.len() as f32;
            println!(
                "{name:<6} {fps:5.1} fps, GPU mean {gpu_ms:.2} ms, total p90 {:.2} ms, worst {:.2} ms",
                times[COUNTED * 9 / 10].0, times[COUNTED - 1].0
            );
            if passes {
                let each: Vec<String> =
                    parts.iter().map(|(part, ms)| format!("{part} {:.2}", ms / times.len() as f32)).collect();
                println!("       {}", each.join(", "));
            }
        }
        watch("water");
        return;
    }

    if let Some(street) = street {
        // Along the street at the height of a driver, and above the roofs.
        let street = scene.roads.iter().find(|road| road.name == street);
        let course = street.expect("the island has this street").course();
        for (name, height, look) in [("driving", 1.6, 0.0), ("roofs", 35.0, -0.25), ("high", 220.0, -0.6)] {
            // "only roofs" measures nothing else.
            if words.first().is_some_and(|it| it == "only") && words.get(1).is_some_and(|it| it != name) {
                continue;
            }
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
                        sky_engine: words.iter().any(|it| it == "skyEngine"),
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
        watch("the streets");
        let made = studio_core::structures::Structures::new(&roads, world.heights, scene.sea);
        println!("{} corners and {} indices of kerbs and bridges", made.corners.len(), made.indices.len());
        let settled = renderer.settled();
        println!("{} plants between the lanes and in the joints", settled.green.len());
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

/// Prints how much memory this program holds, and what most of it is.
fn footprint(when: &str) {
    let id = std::process::id().to_string();
    let output = std::process::Command::new("footprint").arg(&id).output().expect("a Mac");
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    println!("== {when}");
    for line in text.lines().filter(|it| it.contains("MB") || it.contains("GB")).take(12) {
        println!("{}", &line[..line.len().min(90)]);
    }
}

fn time(
    gpu: &Gpu,
    renderer: &mut Renderer,
    world: World<'_>,
    view: &View,
    size: UVec2,
) -> Option<f32> {
    time_parts(gpu, renderer, world, view, size, false).map(|it| it.0)
}

/// Milliseconds for the frame, and with `passes` for each of its passes.
fn time_parts(
    gpu: &Gpu,
    renderer: &mut Renderer,
    world: World<'_>,
    view: &View,
    size: UVec2,
    passes: bool,
) -> Option<(f32, Vec<(&'static str, f32)>)> {
    let output = if view.shown == UVec2::ZERO { size } else { view.shown };
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: output.x,
            height: output.y,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let timer = if passes { GpuTimer::detailed(gpu) } else { GpuTimer::new(gpu) };
    let mut timer = timer.expect("a GPU that can time itself");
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
    timer.take_parts(gpu)
}

/// A car or a person on the way through the water.
struct Goes {
    car: bool,
    /// Where they are in the picture, and how they got there.
    to: Vec2,
    way: Vec2,
    speed: f32,
    seconds: f32,
}

impl Goes {
    /// Moves the water on by a frame, `left` seconds before the picture.
    fn stir(&self, gpu: &Gpu, renderer: &mut Renderer, left: f32) {
        let middle = self.to - self.way * (self.speed * left);
        let part = |key, ahead: f32, aside: f32, half, depth| Dip {
            key,
            by: if self.car { By::Car } else { By::Somebody },
            middle: middle + self.way * ahead + right_of(self.way) * aside,
            way: self.way,
            half,
            depth,
            lean: Vec2::ZERO,
            most: 2.0 * depth,
            churns: 0.0,
            motor: None,
        };
        let step = (left * 5.5).sin() * 0.3;
        let bodies = if self.car {
            vec![part(1, 0.0, 0.0, vec2(1.84, 0.82), 0.36)]
        } else {
            vec![part(1, step, 0.1, Vec2::splat(0.07), 0.5), part(2, -step, -0.1, Vec2::splat(0.07), 0.5)]
        };
        let stir = Stir { around: middle, close: middle, bed: 3.0, bodies: &bodies, seconds: 1.0 / 30.0, ..Stir::default() };
        renderer.stir_water(gpu, &stir);
    }
}

/// What a player sees who has stood there for a moment, at 70% of the window.
fn picture(
    gpu: &Gpu,
    renderer: &mut Renderer,
    world: World<'_>,
    (camera, time, shown): (Camera, f32, glam::UVec2),
    goes: Option<Goes>,
    path: &str,
) {
    const FRAMES: u32 = 14;
    if let Some(goes) = &goes {
        let frames = (goes.seconds * 30.0) as u32;
        for left in (FRAMES..frames.max(FRAMES)).rev() {
            goes.stir(gpu, renderer, left as f32 / 30.0);
        }
    }
    let size = shown * 7 / 10;
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: shown.x, height: shown.y, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let row = (shown.x * 4).next_multiple_of(256);
    let read = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * shown.y),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    for frame in 0..FRAMES {
        let view = View {
            camera,
            time: time + frame as f32 / 30.0,
            sky_engine: true,
            settled: true,
            blended: true,
            shown,
            ..Default::default()
        };
        if let Some(goes) = &goes {
            goes.stir(gpu, renderer, (FRAMES - 1 - frame) as f32 / 30.0);
        }
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        renderer.draw(gpu, &mut encoder, world, &view, size, None);
        renderer.show(&mut encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.create_view(&Default::default()),
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations::default(),
            })],
            ..Default::default()
        }));
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &read,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
            },
            target.size(),
        );
        gpu.queue.submit([encoder.finish()]);
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the GPU finishes");
    }
    read.map_async(wgpu::MapMode::Read, .., |it| it.expect("the picture"));
    gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the GPU finishes");
    let bytes = read.get_mapped_range(..).expect("the picture");
    let pixels: Vec<u8> = (bytes.chunks(row as usize))
        .flat_map(|line| line[..shown.x as usize * 4].chunks(4).flat_map(|it| [it[2], it[1], it[0]]))
        .collect();
    let file = std::io::BufWriter::new(std::fs::File::create(path).expect("a new file"));
    let mut encoder = png::Encoder::new(file, shown.x, shown.y);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("a picture");
    writer.write_image_data(&pixels).expect("a picture");
}
