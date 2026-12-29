//! Draws how he holds a weapon, on level ground and from all sides:
//! `cargo run --release -p terrain-studio --example holds -- sheet.png --arm banteng --keys ". 1, W 1.5, Wr 1.5, & 1, &W 1"`
//! presses those keys one after the other, for so many seconds each, and has a row of pictures of how he looks at the end
//! of every one of them. W, A, S and D go somewhere, `r` runs, `&` aims, `+` shoots as it begins, `l` loads and `.` is
//! nothing. With `--every 0.1` there is a row that often. `--from X,Y,Z,X,Y,Z` is a place to look from, and one to look
//! at, in metres to his left, up and ahead of him, and there can be several. `--aim 0.2` looks so far up, in radians,
//! `--size 420x560`, `--fov 0.5` and `--sun 215,38` are as in the example `ride`, and `--who 1` shows the second one.

use std::fs::File;
use std::io::BufWriter;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::{Quat, UVec2, Vec3, uvec2, vec2, vec3};
use studio_core::{Gpu, Network, Scene, Sun, Swell, Terrain};
use studio_play::arms::{Arm, Trigger};
use studio_play::items::Thing;
use studio_play::{Controls, Land, Play, STEP, Start};
use studio_render::{Camera, Mover, Renderer, View, World};
use studio_town::Settled;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

fn numbers(text: Option<String>, count: usize) -> Vec<f32> {
    let text = text.unwrap_or_default();
    let numbers: Vec<f32> = text.split([',', 'x']).filter_map(|it| it.trim().parse().ok()).collect();
    assert_eq!(numbers.len(), count, "{text:?} is not {count} numbers");
    numbers
}

/// What is pressed, and for how many seconds.
fn parts(script: &str) -> Vec<(String, f32)> {
    let part = |it: &str| {
        let (keys, seconds) = it.trim().split_once(' ').expect("keys and seconds");
        assert!(keys.chars().all(|it| "WASDr&+l.".contains(it)), "what is {keys:?}?");
        (keys.to_owned(), seconds.trim().parse().expect("seconds"))
    };
    script.split(',').map(part).collect()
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
    /// What one sees of him from there.
    fn photo(&mut self, play: &mut Play, (eye, target): (Vec3, Vec3)) -> Vec<u8> {
        let level = Quat::from_rotation_y(std::f32::consts::PI - play.status().heading);
        let feet = play.feet();
        let [eye, target] = [eye, target].map(|it| feet + level * it);
        let mut shown = play.shown();
        shown.people.iter_mut().for_each(|it| it.before = it.now);
        let movers: Vec<Mover> = shown.movers.iter().map(|it| Mover { now: it.now, before: it.now, low: it.low, high: it.high }).collect();
        self.renderer.set_movers(&self.gpu, &shown.mesh, &movers);
        self.renderer.set_people(&shown.people);
        self.renderer.set_lamps(&play.lamps());
        let world =
            World { scene: &self.scene, terrain: &self.terrain, heights: self.terrain.heights(), pools: &[], roads: &self.roads, revision: 0 };
        let view = View { camera: Camera { fov: self.fov, ..Camera::looking_at(eye, target) }, ..Default::default() };
        self.renderer.photo(&self.gpu, world, &view, self.size, 6)
    }
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let file = arguments.next().unwrap_or_else(|| "holds.png".into());
    let (mut size, mut fov, mut views, mut every, mut aim, mut who) = (uvec2(400, 540), 0.50, Vec::new(), None, -0.04, 0);
    let (mut arm, mut script) = (Arm::Banteng, ". 1, W 1.5, Wr 1.5, & 1, &W 1".to_owned());
    let mut sun = Sun { azimuth: 215.0, elevation: 38.0 };
    while let Some(word) = arguments.next() {
        match word.as_str() {
            "--arm" => {
                let name = arguments.next().unwrap_or_default();
                arm = Arm::ALL.into_iter().find(|it| format!("{it:?}").eq_ignore_ascii_case(&name)).expect("a weapon");
            }
            "--keys" => script = arguments.next().unwrap_or_default(),
            "--every" => every = Some(numbers(arguments.next(), 1)[0]),
            "--aim" => aim = numbers(arguments.next(), 1)[0],
            "--who" => who = numbers(arguments.next(), 1)[0] as usize,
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
            other => panic!("what is {other:?}?"),
        }
    }
    if views.is_empty() {
        // From ahead, from both sides, and from behind.
        let middle = vec3(0.0, 0.95, 0.1);
        views = [vec3(0.9, 1.45, 3.6), vec3(3.7, 1.25, 0.3), vec3(-1.5, 1.7, -3.4), vec3(-3.6, 1.4, 0.8)].map(|it| (it, middle)).into();
    }

    let started = Instant::now();
    let gpu = Gpu::open().expect("a GPU");
    let mut scene = Scene::new(512.0);
    (scene.clouds, scene.sun) = (0.1, sun);
    let roads = Arc::new(Network::of(&scene));
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.build(&gpu, &scene.layers);
    let heights = Arc::new(terrain.heights_now(&gpu).clone());
    let mut renderer = Renderer::new(&gpu, FORMAT);
    let library = studio_assets::library_folder();
    renderer.load_people(&gpu, &library).and_then(|()| renderer.load_props(&gpu, &library)).expect("the library can be read");
    let land = Land { heights, roads: roads.clone(), settled: Arc::new(Settled::default()), sea: None, pools: Vec::new(), swell: Swell::default() };
    let feet = vec3(0.0, land.ground(vec2(0.0, 0.0)), 0.0);
    let mut play = Play::new(land, Start::Standing { feet, facing: 0.0 });
    assert!(play.embody(who, renderer.rigs()[who].clone()), "nobody is in the library");
    play.pocket.arsenal.takes(arm);
    play.pocket.arsenal.adds(arm, 60);
    while play.status().loading {
        play.update(STEP, &Controls::default());
        std::thread::sleep(Duration::from_millis(1));
    }
    play.choose(Thing::Arm(arm));
    let mut studio = Studio { gpu, scene, terrain, roads, renderer, size, fov };
    let level = play.view().pitch;
    for step in 0..60 {
        let look = if step == 0 { vec2(0.0, aim - level) } else { glam::Vec2::ZERO };
        play.time += STEP;
        play.update(STEP, &Controls { look, ..Controls::default() });
    }
    println!("ready after {:.1} s", started.elapsed().as_secs_f32());

    let mut pictures = Vec::new();
    for (keys, seconds) in parts(&script) {
        let held = |key: char| f32::from(keys.contains(key));
        let steps = (seconds / STEP).round() as usize;
        let shows = every.map_or(steps, |it: f32| ((it / STEP).round() as usize).max(1));
        for step in 1..=steps {
            let trigger = Trigger { aims: keys.contains('&'), holds: false, pulls: step == 1 && keys.contains('+'), reloads: step == 1 && keys.contains('l'), stick: false };
            let go = vec2(held('D') - held('A'), held('W') - held('S'));
            play.time += STEP;
            play.update(STEP, &Controls { go, run: keys.contains('r'), arms: trigger, ..Controls::default() });
            if step % shows == 0 {
                pictures.extend(views.iter().map(|&it| studio.photo(&mut play, it)));
            }
        }
        println!("{keys} {seconds}: {:.2} m from where he stood, {}", play.feet().distance(feet), play.tell_of_person());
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
