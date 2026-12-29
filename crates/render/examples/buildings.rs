//! Draws buildings on level ground, to look at them one by one:
//! `cargo run --release -p studio-render --example buildings -- sheet.png`
//! shows one of each kind. A kind behind that, such as `compound`, shows several
//! of it, `--seed 5` begins with another number, `--street` stands closer, at the
//! height of someone walking by, and `--above` looks down on them. With one or
//! more `--from X,Y,Z,X,Y,Z` only the first is shown, from those places, looking
//! at the places behind them: metres from its middle to the east, up and south.
//! `--size 60x40` gives them so much land, and `--play` the light that they have in Play.
//! `--rooms` shows the first one from inside: from the middle of every room with a lamp to all four sides.
//! `--sun 262,-12` puts the sun there: its azimuth and how high it stands, both in degrees.

use std::fs::File;
use std::io::BufWriter;
use std::sync::Arc;

use glam::{Vec3, uvec2, vec2, vec3};
use studio_core::{Building, BuildingKind, Gpu, Id, Network, Scene, Sun, Terrain};
use studio_render::{Camera, Renderer, View, World};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

fn main() {
    let mut arguments = std::env::args().skip(1);
    let file = arguments.next().unwrap_or_else(|| "buildings.png".into());
    let (mut kind, mut seed, mut street, mut above, mut count, mut play) = (None, 1, false, false, 6, false);
    let mut views: Vec<(Vec3, Vec3)> = Vec::new();
    let (mut land, mut rooms): (Option<(f32, f32)>, bool) = (None, false);
    let mut sun = Sun { azimuth: 145.0, elevation: 42.0 };
    while let Some(word) = arguments.next() {
        match word.as_str() {
            "--seed" => seed = arguments.next().and_then(|it| it.parse().ok()).expect("a number"),
            "--count" => count = arguments.next().and_then(|it| it.parse().ok()).expect("a number"),
            "--from" => {
                let text = arguments.next().unwrap_or_default();
                let numbers: Vec<f32> = text.split(',').filter_map(|it| it.trim().parse().ok()).collect();
                assert_eq!(numbers.len(), 6, "--from needs six numbers");
                views.push((Vec3::from_slice(&numbers), Vec3::from_slice(&numbers[3..])));
                count = 1;
            }
            "--size" => {
                let text = arguments.next().unwrap_or_default();
                let (width, depth) = text.split_once('x').expect("--size needs WIDTHxDEPTH");
                land = Some((width.parse().expect("a number"), depth.parse().expect("a number")));
            }
            "--sun" => {
                let text = arguments.next().unwrap_or_default();
                let (azimuth, elevation) = text.split_once(',').expect("--sun needs AZIMUTH,ELEVATION");
                sun = Sun { azimuth: azimuth.parse().expect("a number"), elevation: elevation.parse().expect("a number") };
            }
            "--street" => street = true,
            "--above" => above = true,
            "--play" => play = true,
            "--rooms" => (rooms, count) = (true, 1),
            name => {
                let found = serde_name(name);
                kind = Some(found.unwrap_or_else(|| panic!("there is no kind {name}")));
            }
        }
    }
    let kinds: Vec<BuildingKind> = match kind {
        Some(kind) => vec![kind; count],
        None => BuildingKind::ALL.to_vec(),
    };

    let gpu = Gpu::open().expect("a GPU");
    let mut scene = Scene::new(1024.0);
    scene.clouds = 0.1;
    scene.sun = sun;
    let mut shots = Vec::new();
    for (index, kind) in kinds.into_iter().enumerate() {
        let place = vec2(-380.0 + 190.0 * (index % 5) as f32, -300.0 + 190.0 * (index / 5) as f32);
        let mut building = Building::new(kind, place, 180.0, seed + index as u32 * 7919);
        building.id = Id(1000 + index as u32);
        (building.width, building.depth) = land.unwrap_or((building.width, building.depth));
        shots.push((place, building.width, building.depth));
        scene.buildings.push(building);
    }
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.build(&gpu, &scene.layers);
    terrain.heights_now(&gpu);
    let roads = Arc::new(Network::of(&scene));
    let world = World {
        scene: &scene,
        terrain: &terrain,
        heights: terrain.heights(),
        pools: &[],
        roads: &roads,
        revision: 0,
    };
    let mut renderer = Renderer::new(&gpu, FORMAT);
    if let Err(problem) = renderer.load(&gpu, &studio_assets::library_folder(), &[]) {
        println!("without textures: {problem}");
    }
    let size = uvec2(960, 640);
    if !views.is_empty() {
        shots = vec![shots[0]; views.len()];
    }
    if rooms {
        renderer.photo(&gpu, world, &View { camera: Camera::looking_at(vec3(0.0, 9.0, 9.0), Vec3::ZERO), ..Default::default() }, size, 1);
        let middle = vec3(shots[0].0.x, 0.0, shots[0].0.y);
        for lamp in renderer.settled().lamps.iter().filter(|it| it.haze == 0.0) {
            println!("a room around {:?}", lamp.place - middle);
            for way in [Vec3::NEG_Z, Vec3::X, Vec3::Z, Vec3::NEG_X] {
                let eye = lamp.place - middle - 1.25 * way - 0.85 * Vec3::Y;
                views.push((eye, eye + 3.0 * way - 0.75 * Vec3::Y));
            }
        }
        shots = vec![shots[0]; views.len()];
    }
    let across = if rooms { 4 } else if shots.len() > 4 { 3 } else { 2 };
    let rows = shots.len().div_ceil(across);
    let (width, height) = (size.x as usize * across, size.y as usize * rows);
    let mut sheet = vec![0_u8; width * height * 3];
    for (index, (place, wide, deep)) in shots.into_iter().enumerate() {
        // Their fronts face south.
        let front = place.y + 0.5 * deep;
        let (eye, target) = if street {
            (vec3(place.x - 0.32 * wide, 1.75, front + 0.42 * wide + 3.0), vec3(place.x + 0.1 * wide, 2.4, front - 2.0))
        } else if above {
            (vec3(place.x + 0.3 * wide, 1.1 * deep, front + 0.75 * deep), vec3(place.x, 1.0, place.y))
        } else {
            (vec3(place.x - 0.85 * wide, 0.42 * deep + 2.0, front + 0.75 * wide + 4.0), vec3(place.x, 2.2, place.y + 0.18 * deep))
        };
        let (eye, target) = views.get(index).map_or((eye, target), |it| {
            let middle = vec3(place.x, 0.0, place.y);
            (middle + it.0, middle + it.1)
        });
        let mut camera = Camera::looking_at(eye, target);
        if rooms {
            camera.fov = 72_f32.to_radians();
        }
        // So much later that the eye is used to what it sees there.
        let view = View { camera, sky_engine: play, time: 20.0 + 3.0 * index as f32, ..Default::default() };
        let pixels = renderer.photo(&gpu, world, &view, size, 6);
        let (column, row) = (index % across, index / across);
        for y in 0..size.y as usize {
            for x in 0..size.x as usize {
                let from = (y * size.x as usize + x) * 4;
                let to = ((row * size.y as usize + y) * width + column * size.x as usize + x) * 3;
                sheet[to..to + 3].copy_from_slice(&pixels[from..from + 3]);
            }
        }
    }
    let settled = renderer.settled();
    println!("{} buildings on {}x{} pixels", settled.lots.len(), width, height);
    for detail in studio_render::Detail::ALL {
        let mut triangles: Vec<usize> = settled
            .squares(detail)
            .keys()
            .map(|&square| settled.mesh(detail, square).triangles())
            .collect();
        triangles.sort_unstable();
        println!("{detail:?}: {} triangles in all, {:?} at most", triangles.iter().sum::<usize>(), triangles.last());
    }
    let file = File::create(file).expect("the file can be made");
    let mut encoder = png::Encoder::new(BufWriter::new(file), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().expect("the file can be written");
    writer.write_image_data(&sheet).expect("the file can be written");
}

/// The kind whose label is close to this name.
fn serde_name(name: &str) -> Option<BuildingKind> {
    let plain = |text: &str| -> String { text.chars().filter(|it| it.is_alphanumeric()).collect::<String>().to_lowercase() };
    BuildingKind::ALL
        .into_iter()
        .find(|kind| plain(&format!("{kind:?}")) == plain(name))
}
