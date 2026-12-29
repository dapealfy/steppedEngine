//! Draws the mountains of the island on their own, to look at their rock and ravines without the
//! game: `cargo run --release -p studio-render --example mountains -- sheet.png`
//! shows them from a few places. Each `--from X,Z,UP,X,Z,UP` is a view instead of those: where the
//! camera is, east and south in metres and so far above the ground, and what it looks at in the
//! same way. A seventh number is how wide it looks, in degrees from its lower to its upper edge.
//! `--sun 240,35` says where the sun stands and `--weather 0.85,0.45` how overcast it is and how
//! hard it rains, in all views that come after it. `--bare` leaves out everything that grows,
//! `--plain` draws the ground without its pictures, and `--size 1280x720` is how large each view is.
//! `--houses` leaves the towns and all buildings standing, to look at a street as in Play. There
//! `--on "Jalan Raya Puputan:120,3.5,1.7,-20"` is a view as well: from 120 m after the beginning
//! of that road, 3.5 m to the right of its middle and 1.7 m above it, along the road and turned
//! by so many degrees to the right.
//! `--time` measures how long the GPU needs for each view as Play draws it, and makes no picture.
//! `--walk FOLDER:0.05,40` goes 5 cm ahead with every frame instead, for 40 of them, drawn and blended as in Play,
//! and keeps those of the first view in FOLDER/0, of the second in FOLDER/1 and so on, for scripts/flicker.py.
//! With `--day` the sun goes on meanwhile as it does in Play. At 2 mm a frame all that jumps is something that flickers.

use std::fs::File;
use std::io::BufWriter;
use std::sync::Arc;
use std::time::Instant;

use glam::{UVec2, Vec2, uvec2, vec3};
use studio_core::{Gpu, Lake, Network, Scene, Sun, Terrain, right_of};
use studio_render::{Camera, GpuTimer, Renderer, Settled, View, World};

/// Frames before the first one that counts, until those before it have been blended.
const WARM: usize = 12;

fn main() {
    let start = Instant::now();
    let mut arguments = std::env::args().skip(1);
    let file = arguments.next().unwrap_or_else(|| "mountains.png".into());
    let numbers = |text: Option<String>| -> Vec<f32> {
        text.unwrap_or_default().split([',', 'x']).map(|it| it.trim().parse().expect("a number")).collect()
    };
    let (mut views, mut bare, mut plain, mut timed, mut houses, mut day) = (Vec::new(), false, false, false, false, false);
    let mut stands = Vec::new();
    let mut walk: Option<(String, f32, usize)> = None;
    let (mut size, mut sun) = (uvec2(960, 600), Sun { azimuth: 235.0, elevation: 38.0 });
    let mut weather = [0.0, 0.0];
    while let Some(word) = arguments.next() {
        match word.as_str() {
            "--from" => views.push((numbers(arguments.next()), sun, weather)),
            "--sun" => {
                let it = numbers(arguments.next());
                sun = Sun { azimuth: it[0], elevation: it[1] };
            }
            "--weather" => {
                let it = numbers(arguments.next());
                weather = [it[0], it[1]];
            }
            "--size" => {
                let it = numbers(arguments.next());
                size = uvec2(it[0] as u32, it[1] as u32);
            }
            "--bare" => bare = true,
            "--plain" => plain = true,
            "--time" => timed = true,
            "--houses" => houses = true,
            "--day" => day = true,
            "--walk" => {
                let told = arguments.next().expect("a folder and how to walk");
                let (folder, how) = told.rsplit_once(':').expect("a folder and two numbers");
                let how = numbers(Some(how.into()));
                walk = Some((folder.into(), how[0], how[1] as usize));
            }
            "--on" => stands.push((arguments.next().expect("a road and a place on it"), sun, weather)),
            other => panic!("{other} says nothing to me"),
        }
    }
    if views.is_empty() && stands.is_empty() {
        views = vec![
            // The volcano from the edge of the capital and from the road below it, the western and
            // the middle peak from the hill station and from Umbara.
            vec![740.0, 420.0, 12.0, 1100.0, -900.0, 60.0],
            vec![560.0, -560.0, 6.0, 1000.0, -900.0, 0.0],
            vec![-2010.0, -330.0, 8.0, -1622.0, -900.0, -60.0],
            vec![-640.0, 120.0, 10.0, -836.0, -1208.0, 0.0],
        ]
        .into_iter()
        .map(|it| (it, sun, weather))
        .collect();
    }

    let gpu = Gpu::open().expect("a GPU");
    let mut scene = Scene::island();
    scene.sun = sun;
    if bare {
        scene.plantings.clear();
    }
    let roads = Arc::new(Network::of(&scene));
    for (it, sun, weather) in stands {
        let (name, numbers) = it.split_once(':').expect("a name and numbers");
        let numbers: Vec<f32> = numbers.split(',').map(|it| it.trim().parse().expect("a number")).collect();
        let [along, across, up, turn] = numbers[..] else { panic!("--on needs four numbers behind the name") };
        let road = scene.roads.iter().find(|it| it.name == name).unwrap_or_else(|| panic!("there is no road {name}"));
        let way = roads.ways.iter().find(|it| it.id == road.id).expect("every road is a way");
        let at = way.course.at(along);
        let eye = at.place + right_of(at.ahead) * across;
        let target = eye + Vec2::from_angle(turn.to_radians()).rotate(at.ahead) * 30.0;
        views.push((vec![eye.x, eye.y, up, target.x, target.y, up - 0.6], sun, weather));
    }
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&roads);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    terrain.heights_now(&gpu);
    let pools: Vec<_> = scene.lakes.iter().filter_map(|lake: &Lake| lake.fill(terrain.heights(), scene.sea)).collect();
    if !houses {
        // They would take a while, and nobody looks at them.
        scene.towns.iter_mut().for_each(|town| town.density = 0.0);
        scene.buildings.clear();
    }
    if let Some(levelled) = Settled::new(&scene, &roads, terrain.heights(), &pools).levelled() {
        terrain.level(&gpu, levelled);
    }
    let heights = terrain.heights();
    let world = World { scene: &scene, terrain: &terrain, heights, pools: &pools, roads: &roads, revision: 0 };
    println!("{:.1} s: the ground is there", start.elapsed().as_secs_f32());
    let mut renderer = Renderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
    let library = studio_assets::library_folder();
    let loaded = if houses { renderer.load(&gpu, &library, &[]) } else { renderer.load_land(&gpu, &library, &[]) };
    if !plain && let Err(problem) = loaded {
        println!("without pictures: {problem}");
    }
    println!("{:.1} s: so is the library", start.elapsed().as_secs_f32());

    let across = if views.len() > 1 { 2 } else { 1 };
    let (width, height) = (size.x as usize * across, size.y as usize * views.len().div_ceil(across));
    let mut sheet = vec![0_u8; width * height * 3];
    for (index, (it, sun, [overcast, rain])) in views.iter().enumerate() {
        renderer.set_sun(Some(*sun));
        renderer.set_weather(*overcast, *rain, *rain, *rain);
        let place = |x: f32, z: f32, up: f32| vec3(x, heights.height(x, z).max(scene.sea.unwrap_or(-1e3)) + up, z);
        let (eye, target) = (place(it[0], it[1], it[2]), place(it[3], it[4], it[5]));
        let mut camera = Camera::looking_at(eye, target);
        camera.fov = it.get(6).map_or(0.96, |it| it.to_radians());
        let view = View { camera, sky_engine: true, time: 20.0, ..Default::default() };
        if timed {
            println!("from {eye:.0} to {target:.0}: {}", took(&gpu, &mut renderer, world, &view));
            continue;
        }
        if let Some((folder, step, frames)) = &walk {
            let folder = std::path::Path::new(folder).join(index.to_string());
            std::fs::create_dir_all(&folder).expect("the folder can be made");
            // All that is around is built and loaded after this.
            renderer.photo(&gpu, world, &view, size, 2);
            for frame in 0..WARM + frames {
                let ahead = (target - eye).with_y(0.0).normalize() * *step * frame as f32;
                let over = |at: glam::Vec3, up: f32| place(at.x, at.z, up);
                let mut camera = Camera::looking_at(over(eye + ahead, it[2]), over(eye + ahead, it[2]) + (target - eye));
                camera.fov = view.camera.fov;
                let seconds = frame as f32 / 30.0;
                if day {
                    // An hour passes in two minutes, in which the sun goes on by 15 degrees.
                    renderer.set_sun(Some(Sun { azimuth: sun.azimuth + 0.125 * seconds, ..*sun }));
                }
                let view = View { camera, shown: size, time: 20.0 + seconds, blended: true, ..view };
                let mut encoder = gpu.device.create_command_encoder(&Default::default());
                renderer.draw(&gpu, &mut encoder, world, &view, size * 70 / 100, None);
                gpu.queue.submit([encoder.finish()]);
                gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the GPU finishes");
                if frame >= WARM {
                    let pixels = renderer.snapshot(&gpu, size);
                    let plain: Vec<u8> = pixels.chunks_exact(4).flat_map(|it| [it[0], it[1], it[2]]).collect();
                    write(&folder.join(format!("{:03}.png", frame - WARM)), size, &plain);
                }
            }
            println!("{:.1} s: walked from {eye:.0} towards {target:.0}", start.elapsed().as_secs_f32());
            continue;
        }
        let pixels = renderer.photo(&gpu, world, &view, size, 8);
        println!("{:.1} s: from {eye:.0} to {target:.0}", start.elapsed().as_secs_f32());
        let (column, row) = (index % across, index / across);
        for y in 0..size.y as usize {
            for x in 0..size.x as usize {
                let from = (y * size.x as usize + x) * 4;
                let to = ((row * size.y as usize + y) * width + column * size.x as usize + x) * 3;
                sheet[to..to + 3].copy_from_slice(&pixels[from..from + 3]);
            }
        }
    }
    if !timed && walk.is_none() {
        write(file.as_ref(), uvec2(width as u32, height as u32), &sheet);
    }
}

fn write(file: &std::path::Path, size: UVec2, pixels: &[u8]) {
    let file = File::create(file).expect("the file can be made");
    let mut encoder = png::Encoder::new(BufWriter::new(file), size.x, size.y);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header().expect("the file can be written");
    writer.write_image_data(pixels).expect("the file can be written");
}

/// How long the GPU needs for a view at 70% of 2560x1600, and for the parts that take longest.
fn took(gpu: &Gpu, renderer: &mut Renderer, world: World<'_>, view: &View) -> String {
    const COUNTED: usize = 48;
    let shown = uvec2(2560, 1600);
    let size: UVec2 = shown * 70 / 100;
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: shown.x, height: shown.y, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let (mut frames, mut parts) = (Vec::new(), Vec::<(&str, f32)>::new());
    for frame in 0..WARM + COUNTED {
        let view = View { shown, time: 20.0 + frame as f32 / 30.0, blended: true, ..*view };
        let mut timer = GpuTimer::detailed(gpu).expect("a GPU that can time itself");
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        renderer.draw(gpu, &mut encoder, world, &view, size, Some(&timer));
        renderer.show(&mut encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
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
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the GPU finishes");
        let Some((whole, each)) = timer.take_parts(gpu) else { continue };
        if frame < WARM {
            continue;
        }
        frames.push(whole);
        for (part, ms) in each {
            match parts.iter_mut().find(|it| it.0 == part) {
                Some(known) => known.1 += ms,
                None => parts.push((part, ms)),
            }
        }
    }
    frames.sort_by(f32::total_cmp);
    parts.sort_by(|a, b| b.1.total_cmp(&a.1));
    let longest = parts.iter().take(6).map(|(part, ms)| format!("{part} {:.1}", ms / frames.len() as f32));
    format!("{:.1} ms, of it {}", frames[frames.len() / 2], longest.collect::<Vec<_>>().join(", "))
}
