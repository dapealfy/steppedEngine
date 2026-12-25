//! Draws a ride with RydeGo on streets around a block, on level ground, to look at the driver
//! and the player up close:
//! `cargo run --release -p terrain-studio --example ride -- sheet.png --bike --at waits,on:0.3,go:9`
//! has a row for every moment and a picture in it from every place given with
//! `--from X,Y,Z,X,Y,Z` (to look from, and to look at: metres to the left, up from the road, and
//! ahead of the middle of the vehicle). Moments are, in this order: `comes:3` seconds after it
//! was ordered, `waits:0.5` seconds after it stands there, `on:0.4` is a share of getting on,
//! `go:9` seconds after setting off, `jump:60` metres before the end, `there:0.5` seconds after
//! arriving, `off:0.4` a share of getting off, and `leaves:3` seconds after it was sent away.
//! `--look 0.8,0,-0.6,0` turns the heads of both so far to the left and up.

use std::fs::File;
use std::io::BufWriter;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::{Quat, UVec2, Vec3, uvec2, vec2, vec3};
use studio_core::{Gpu, Id, Network, Road, RoadKind, RoadPoint, Scene, Sun, Swell, Terrain};
use studio_play::{Controls, Gaze, Land, Make, Play, Ride, Rides, STEP, Stage, Start};
use studio_render::{Camera, Mover, Renderer, View, World};
use studio_town::Settled;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Half the size of the block.
const BLOCK: f32 = 110.0;

fn numbers(text: Option<String>, count: usize) -> Vec<f32> {
    let text = text.unwrap_or_default();
    let numbers: Vec<f32> = text.split([',', 'x']).filter_map(|it| it.trim().parse().ok()).collect();
    assert_eq!(numbers.len(), count, "{text:?} is not {count} numbers");
    numbers
}

/// The sides of the vehicle, from afar and from close by.
fn usual(ride: Ride) -> Vec<(Vec3, Vec3)> {
    match ride {
        Ride::Bike => vec![
            (vec3(3.1, 1.25, 0.0), vec3(0.0, 0.95, -0.12)),
            (vec3(-3.1, 1.25, 0.0), vec3(0.0, 0.95, -0.12)),
            (vec3(1.5, 1.5, 2.6), vec3(0.0, 0.98, -0.1)),
            (vec3(-1.5, 1.6, -2.7), vec3(0.0, 1.0, -0.2)),
        ],
        Ride::Car => vec![
            (vec3(0.55, 1.45, 2.4), vec3(0.05, 1.02, -0.2)),
            (vec3(-1.75, 1.5, 0.7), vec3(0.25, 1.0, 0.1)),
            (vec3(1.9, 1.35, 0.7), vec3(-0.1, 1.0, -0.15)),
            (vec3(-0.75, 1.32, -0.75), vec3(0.45, 0.95, 0.5)),
        ],
    }
}

struct Studio {
    gpu: Gpu,
    scene: Scene,
    terrain: Terrain,
    roads: Arc<Network>,
    renderer: Renderer,
    size: UVec2,
    fov: f32,
}

impl Studio {
    /// What one sees from somewhere around the vehicle right now.
    fn photo(&mut self, play: &mut Play, ride: &Rides, (eye, target): (Vec3, Vec3)) -> Vec<u8> {
        let road = ride.place - Vec3::Y * (ride.place.y - play.land().ground(vec2(ride.place.x, ride.place.z)));
        let level = Quat::from_rotation_y(std::f32::consts::PI - ride.heading);
        let [eye, target] = [eye, target].map(|it| road + level * it);
        let mut passers = play.passers();
        passers.walkers.iter_mut().for_each(|it| it.before = it.now);
        self.renderer.set_crowd(passers);
        let mut shown = play.shown();
        shown.cars.iter_mut().for_each(|it| it.before = it.now);
        shown.people.iter_mut().for_each(|it| it.before = it.now);
        let movers: Vec<Mover> = shown.movers.iter().map(|it| Mover { now: it.now, before: it.now, low: it.low, high: it.high }).collect();
        self.renderer.set_movers(&self.gpu, &shown.mesh, &movers);
        self.renderer.set_cars(&self.gpu, &shown.cars);
        self.renderer.set_people(&shown.people);
        let world =
            World { scene: &self.scene, terrain: &self.terrain, heights: self.terrain.heights(), pools: &[], roads: &self.roads, revision: 0 };
        let view = View { camera: Camera { fov: self.fov, ..Camera::looking_at(eye, target) }, ..Default::default() };
        self.renderer.photo(&self.gpu, world, &view, self.size, 6)
    }
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let file = arguments.next().unwrap_or_else(|| "ride.png".into());
    let (mut ride, mut size, mut fov, mut views) = (Ride::Bike, uvec2(620, 520), 0.62, Vec::new());
    let mut sun = Sun { azimuth: 215.0, elevation: 38.0 };
    let (mut moments, mut looks, mut driver) = (Vec::new(), None, None);
    while let Some(word) = arguments.next() {
        match word.as_str() {
            "--bike" => ride = Ride::Bike,
            "--car" => ride = Ride::Car,
            "--at" => {
                let text = arguments.next().unwrap_or_default();
                moments = text.split(',').map(|it| it.split_once(':').unwrap_or((it, "0"))).map(|(what, when)| (what.to_owned(), when.parse::<f32>().expect("a number"))).collect();
            }
            "--from" => {
                let it = numbers(arguments.next(), 6);
                views.push((Vec3::from_slice(&it), Vec3::from_slice(&it[3..])));
            }
            "--size" => {
                let it = numbers(arguments.next(), 2);
                size = uvec2(it[0] as u32, it[1] as u32);
            }
            "--sun" => {
                let it = numbers(arguments.next(), 2);
                sun = Sun { azimuth: it[0], elevation: it[1] };
            }
            "--fov" => fov = numbers(arguments.next(), 1)[0],
            "--look" => looks = Some(numbers(arguments.next(), 4)),
            "--driver" => driver = arguments.next(),
            other => panic!("what is {other:?}?"),
        }
    }
    if views.is_empty() {
        views = usual(ride);
    }
    if moments.is_empty() {
        moments = vec![("waits".to_owned(), 0.5), ("go".to_owned(), 9.0)];
    }

    let started = Instant::now();
    let gpu = Gpu::open().expect("a GPU");
    let mut scene = Scene::new(1024.0);
    scene.clouds = 0.1;
    scene.sun = sun;
    let corners = [(-BLOCK, -BLOCK), (BLOCK, -BLOCK), (BLOCK, BLOCK), (-BLOCK, BLOCK)];
    scene.roads = (0..4)
        .map(|it| {
            let points = [corners[it], corners[(it + 1) % 4]].map(|it| RoadPoint { place: it.into(), height: 0.0, bridge: false, tunnel: false });
            Road { id: Id(it as u32 + 900), width: 8.0, ..Road::new(RoadKind::Street, points.to_vec()) }
        })
        .collect();
    let roads = Arc::new(Network::of(&scene));
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&roads);
    terrain.build(&gpu, &scene.layers);
    let heights = Arc::new(terrain.heights_now(&gpu).clone());
    let mut renderer = Renderer::new(&gpu, FORMAT);
    let library = std::env::var_os("LIBRARY").map_or_else(studio_assets::library_folder, std::path::PathBuf::from);
    renderer.load_people(&gpu, &library).expect("the library can be read");
    let makes = Make::all(&renderer.load_cars(&gpu, &library.join(studio_assets::garage::FILE)).expect("there are cars"));

    let land = Land { heights, roads: roads.clone(), settled: Arc::new(Settled::default()), sea: None, pools: Vec::new(), swell: Swell::default() };
    let level = land.ground(vec2(0.0, -BLOCK));
    // At the kerb of the road along the north, whose left side the south is for whoever goes west.
    let kerb = vec3(-10.0, level, -BLOCK + 4.9);
    let mut play = Play::new(land, Start::Looking { eye: kerb + Vec3::Y * 1.6, forward: vec3(0.3, -0.6, -0.7).normalize() });
    play.bring(makes);
    if let Some((model, rig)) = renderer.rigs().into_iter().enumerate().next() {
        play.embody(model, rig);
    }
    play.populate(renderer.looks());
    while play.status().loading {
        play.update(STEP, &Controls::default());
        std::thread::sleep(Duration::from_millis(1));
    }
    println!("ready after {:.1} s", started.elapsed().as_secs_f32());
    let mut studio = Studio { gpu, scene, terrain, roads, renderer, size, fov };

    // Three quarters around the block.
    let goal = vec3(-BLOCK + 4.9, level, 20.0);
    let name = driver.unwrap_or_else(|| if ride == Ride::Bike { "udin".into() } else { "tini".into() });
    assert!(play.order(ride, &name, play.feet(), goal), "nobody comes");
    if let Some(it) = &looks {
        play.look_along(Gaze::Turned(vec2(it[0], it[1])), Gaze::Turned(vec2(it[2], it[3])));
    }
    let mut pictures = Vec::new();
    let (mut stage, mut since, mut arrived) = (Stage::Comes, 0.0, 0.0);
    let mut left = moments.iter();
    let mut next = left.next();
    let mut time = 0.0;
    while let Some((what, when)) = next {
        let now = play.ride().expect("there is a ride");
        if now.stage != stage {
            println!("{time:6.1} s: {:?} after {since:.1} s of {stage:?}, {:.0} m left", now.stage, now.left);
            (stage, since) = (now.stage, 0.0);
        }
        arrived = if now.there { arrived + STEP } else { 0.0 };
        let aboard = now.aboard && matches!(now.stage, Stage::Boards | Stage::Alights);
        let reached = match what.as_str() {
            "comes" => stage == Stage::Comes && since >= *when,
            "waits" => stage == Stage::Waits && !now.there && since >= *when,
            "on" => stage == Stage::Boards && aboard && play.ride_phase() >= *when,
            "go" => stage == Stage::Rides && since >= *when,
            "jump" => stage == Stage::Rides,
            "there" => now.there && stage == Stage::Rides && arrived >= *when,
            "off" => stage == Stage::Alights && play.ride_phase() >= *when,
            "leaves" => stage == Stage::Leaves && since >= *when,
            other => panic!("when is {other:?}?"),
        };
        if reached {
            if what == "jump" {
                assert!(play.jump_ahead(*when), "no way there");
                play.time += STEP;
                play.update(STEP, &Controls::default());
            }
            let now = play.ride().expect("there is a ride");
            println!("{time:6.1} s: {what} {when}: {:.1} m left, {:.1} m/s, heads {:.2?}", now.left, now.speed, now.heads);
            for &view in &views {
                pictures.push(studio.photo(&mut play, &now, view));
            }
            next = left.next();
            continue;
        }
        // On to the next moment.
        match (what.as_str(), stage) {
            ("on" | "go" | "jump" | "there" | "off" | "leaves", Stage::Waits) if !now.there => _ = play.get_on(),
            ("off" | "leaves", Stage::Rides) => _ = play.get_off(),
            ("leaves", Stage::Waits) => play.send_away(),
            _ => {}
        }
        play.time += STEP;
        time += STEP;
        since += STEP;
        play.update(STEP, &Controls::default());
        assert!(time < 240.0, "{what} never comes: {stage:?} for {since:.0} s, {:?}", play.tell_of_ride());
    }
    write(&file, &pictures, size, views.len());
    println!("{:.1} s", started.elapsed().as_secs_f32());
}

/// All pictures in one, so many beside each other.
fn write(file: &str, pictures: &[Vec<u8>], size: UVec2, across: usize) {
    let rows = pictures.len().div_ceil(across);
    let (width, height) = (size.x as usize * across, size.y as usize * rows);
    let mut sheet = vec![0_u8; width * height * 3];
    for (index, pixels) in pictures.iter().enumerate() {
        let (column, row) = (index % across, index / across);
        for y in 0..size.y as usize {
            for x in 0..size.x as usize {
                let from = (y * size.x as usize + x) * 4;
                let to = ((row * size.y as usize + y) * width + column * size.x as usize + x) * 3;
                sheet[to..to + 3].copy_from_slice(&pixels[from..from + 3]);
            }
        }
    }
    println!("{width}x{height} pixels");
    let file = File::create(file).expect("the file can be made");
    let mut encoder = png::Encoder::new(BufWriter::new(file), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().expect("the file can be written");
    writer.write_image_data(&sheet).expect("the file can be written");
}
