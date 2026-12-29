//! Draws moments of the fire dance at the temple on the cliff, to look at them without the game:
//! `cargo run --release -p terrain-studio --example kecak -- sheet.png --at 32,58,89.2 --from 14,0,3.4,-2,0,1.2,40`
//! has a row for every second of the show, and a picture in it from every place given with `--from X,Y,UP,X,Y,UP,FOV`: to
//! look from and to look at, in metres to the east and to the south of the middle of the stage and above its paving, and
//! how wide it looks, in degrees from the lower to the upper edge. `--size 800x500` is how large each of them is, and
//! `--pace` tells how long a frame takes as large as the game draws it.

use std::fs::File;
use std::io::BufWriter;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::{Vec3, uvec2, vec3};
use studio_core::cliff_temple::{ARENA, STAGE, world};
use studio_core::{BuildingKind, Gpu, Network, Scene, Swell, Terrain};
use studio_play::day::Clock;
use studio_play::{Controls, Land, Play, STEP, Start};
use studio_render::{Camera, Flame, Mover, Renderer, Spark, View, World};
use studio_town::Settled;

/// The show begins at this hour, and an hour of the game takes so many seconds.
const BEGINS: f32 = 18.0;
const HOUR: f32 = 120.0;
/// Seconds before each moment from which on they move, so that nobody is still on the way into what they do then.
const BEFORE: f32 = 1.2;

fn main() {
    let mut arguments = std::env::args().skip(1);
    let file = arguments.next().unwrap_or_else(|| "kecak.png".into());
    let numbers = |text: Option<String>| -> Vec<f32> {
        text.unwrap_or_default().split([',', 'x']).map(|it| it.trim().parse().expect("a number")).collect()
    };
    let (mut moments, mut views, mut size, mut pace) = (vec![32.0, 58.0, 89.2, 115.0], Vec::new(), uvec2(800, 500), false);
    while let Some(word) = arguments.next() {
        match word.as_str() {
            "--at" => moments = numbers(arguments.next()),
            "--from" => views.push(numbers(arguments.next())),
            "--pace" => pace = true,
            "--size" => {
                let it = numbers(arguments.next());
                size = uvec2(it[0] as u32, it[1] as u32);
            }
            other => panic!("{other} says nothing to me"),
        }
    }
    if views.is_empty() {
        views = vec![vec![20.0, 3.0, 5.2, -2.0, 0.0, 1.0, 44.0], vec![5.6, -4.4, 1.6, 0.0, 0.0, 1.0, 50.0]];
    }

    let started = Instant::now();
    let gpu = Gpu::open().expect("a GPU");
    let mut scene = Scene::island();
    // Only the temple stands there.
    scene.towns.iter_mut().for_each(|town| town.density = 0.0);
    scene.buildings.retain(|it| it.kind == BuildingKind::CliffTemple);
    let roads = Arc::new(Network::of(&scene));
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&roads);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    terrain.heights_now(&gpu);
    let settled = Arc::new(Settled::new(&scene, &roads, terrain.heights(), &[]));
    if let Some(levelled) = settled.levelled() {
        terrain.level(&gpu, levelled);
    }
    let heights = Arc::new(terrain.heights().clone());
    let mut renderer = Renderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
    renderer.load(&gpu, &studio_assets::library_folder(), &[]).expect("the library can be read");
    println!("{:.1} s: the temple is there", started.elapsed().as_secs_f32());

    let middle = world(STAGE);
    let place = |x: f32, y: f32, up: f32| vec3(middle.x + x, ARENA + up, middle.y + y);
    let land = Land { heights: heights.clone(), roads: roads.clone(), settled, sea: scene.sea, pools: Vec::new(), swell: Swell::default() };
    let mut play = Play::new(land, Start::Looking { eye: place(20.0, 0.0, 6.0), forward: vec3(-1.0, -0.2, 0.0).normalize() });
    play.populate(renderer.looks());
    play.runs = true;
    while play.status().loading {
        play.update(STEP, &Controls::default());
        std::thread::sleep(Duration::from_millis(1));
    }

    let (across, down) = (views.len(), moments.len());
    let (width, height) = (size.x as usize * across, size.y as usize * down);
    let mut sheet = vec![0_u8; width * height * 3];
    for (row, moment) in moments.iter().enumerate() {
        let mut time = moment - BEFORE;
        while time < *moment {
            time += STEP;
            play.time += STEP;
            play.hour = BEGINS + time / HOUR;
            play.update(STEP, &Controls::default());
        }
        let mut passers = play.passers();
        passers.walkers.iter_mut().for_each(|it| it.before = it.now);
        println!("{:.1} s: {} people at {moment} s", started.elapsed().as_secs_f32(), passers.walkers.len());
        renderer.set_crowd(passers);
        renderer.set_lamps(&play.lamps());
        let shown = play.shown();
        let movers: Vec<Mover> = shown.movers.iter().map(|it| Mover { now: it.now, before: it.now, low: it.low, high: it.high }).collect();
        renderer.set_movers(&gpu, &shown.mesh, &movers);
        let flames = shown.blaze.flames.iter().map(|it| Flame {
            key: it.key,
            place: it.place,
            along: it.along,
            across: it.across,
            velocity: it.velocity,
            high: it.high,
            smoke: it.smoke,
            dark: it.dark,
            tall: it.tall,
        });
        renderer.set_blaze(&gpu, play.time, &flames.collect::<Vec<_>>(), &[], &[]);
        let sparks = shown.blaze.sparks.iter().map(|it| Spark { place: it.place, velocity: it.velocity, wide: it.wide, hot: it.hot, there: it.there });
        renderer.sparkle(&sparks.collect::<Vec<_>>());
        renderer.set_sun(Some(Clock::at(play.hour).sun()));
        for (column, it) in views.iter().enumerate() {
            let (eye, target): (Vec3, Vec3) = (place(it[0], it[1], it[2]), place(it[3], it[4], it[5]));
            let camera = Camera { fov: it.get(6).map_or(0.9, |it| it.to_radians()), ..Camera::looking_at(eye, target) };
            let view = View { camera, sky_engine: true, time: play.time, ..Default::default() };
            let world = World { scene: &scene, terrain: &terrain, heights: terrain.heights(), pools: &[], roads: &roads, revision: 0 };
            if pace {
                let mut takes = |frames| {
                    let started = Instant::now();
                    renderer.photo(&gpu, world, &view, uvec2(1120, 818), frames);
                    started.elapsed().as_secs_f32()
                };
                let [few, many] = [takes(10), takes(50)];
                println!("{:.1} ms a frame at {moment} s from there: {it:?}", (many - few) / 40.0 * 1000.0);
            }
            let pixels = renderer.photo(&gpu, world, &view, size, 8);
            for y in 0..size.y as usize {
                for x in 0..size.x as usize {
                    let from = (y * size.x as usize + x) * 4;
                    let to = ((row * size.y as usize + y) * width + column * size.x as usize + x) * 3;
                    sheet[to..to + 3].copy_from_slice(&pixels[from..from + 3]);
                }
            }
        }
    }
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(&file).expect("the file can be made")), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_compression(png::Compression::Fast);
    encoder.write_header().and_then(|mut it| it.write_image_data(&sheet)).expect("the file can be written");
    println!("{:.1} s: {file} is there", started.elapsed().as_secs_f32());
}
