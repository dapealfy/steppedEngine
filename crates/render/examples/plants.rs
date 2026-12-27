//! Takes pictures of plants as Play shows them, to judge them beside each other:
//! `cargo run --release -p studio-render --example plants -- FOLDER VIEWS`
//! Every line of the file VIEWS is a picture: a name, where the camera stands
//! and what it looks at, six numbers with spaces between them. Behind that,
//! plants stand on a meadow: `round_tree:0,-8` or `shrub:3,-2,1.2,5`, which is
//! the place east and south, the size, the form, and how far it is turned. `island` in front of all
//! that shows the island instead, and its heights are counted from the ground.
//! `--size 960x600`, `--sun AZIMUTH,ELEVATION`, `--frames 4`.

use std::fs::File;
use std::io::BufWriter;
use std::sync::Arc;

use glam::{UVec2, Vec3, uvec2, vec2, vec3};
use studio_core::{Gpu, Id, Lake, Network, Object, Planting, Scene, Share, Sun, Terrain};
use studio_render::{Camera, Renderer, View, World};

struct Shot {
    name: String,
    eye: Vec3,
    target: Vec3,
    plants: Vec<(String, Vec<f32>)>,
}

fn main() {
    let mut words = std::env::args().skip(1);
    let (mut island, mut size, mut sun, mut frames) = (false, uvec2(960, 600), None, 4);
    let mut names = Vec::new();
    while let Some(word) = words.next() {
        let mut pair = |by: char| -> (f32, f32) {
            let text = words.next().unwrap_or_default();
            let (a, b) = text.split_once(by).expect("two numbers");
            (a.parse().expect("a number"), b.parse().expect("a number"))
        };
        match word.as_str() {
            "island" => island = true,
            "--size" => size = { let (x, y) = pair('x'); uvec2(x as u32, y as u32) },
            "--sun" => sun = Some(pair(',')),
            "--frames" => frames = words.next().and_then(|it| it.parse().ok()).expect("a number"),
            _ => names.push(word),
        }
    }
    let [folder, views] = &names[..] else { panic!("a folder for the pictures and a file with views") };
    let shots: Vec<Shot> = std::fs::read_to_string(views)
        .expect("a file with views")
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(shot)
        .collect();

    let gpu = Gpu::open().expect("a GPU");
    let mut scene = if island { Scene::island() } else { meadow() };
    if let Some((azimuth, elevation)) = sun {
        scene.sun = Sun { azimuth, elevation };
    }
    let roads = Arc::new(if island { Network::of(&scene) } else { Network::default() });
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&roads);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    terrain.heights_now(&gpu);
    let heights = terrain.heights();
    let fill = |lake: &Lake| lake.fill(heights, scene.sea);
    let pools: Vec<_> = scene.lakes.iter().filter_map(fill).collect();
    let mut renderer = Renderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
    renderer.load(&gpu, &studio_assets::library_folder(), &[]).expect("the library");
    let wild = scene.objects.len();
    for (index, shot) in shots.iter().enumerate() {
        let start = std::time::Instant::now();
        scene.objects.truncate(wild);
        for (at, (asset, numbers)) in shot.plants.iter().enumerate() {
            let get = |index: usize, usual: f32| numbers.get(index).copied().unwrap_or(usual);
            scene.objects.push(Object {
                id: Id(900_000 + at as u32),
                name: asset.clone(),
                asset: asset.clone(),
                form: get(3, 0.0) as u32,
                place: vec2(get(0, 0.0), get(1, 0.0)),
                above: 0.0,
                turn: vec3(0.0, get(4, 0.0), 0.0),
                scale: get(2, 1.0),
            });
        }
        let raised = |p: Vec3| if island { p + Vec3::Y * heights.height(p.x, p.z).max(0.0) } else { p };
        let world = World {
            scene: &scene,
            terrain: &terrain,
            heights,
            pools: &pools,
            roads: &roads,
            revision: index as u64,
        };
        let view = View {
            camera: Camera::looking_at(raised(shot.eye), raised(shot.target)),
            sky_engine: true,
            time: 20.0,
            ..Default::default()
        };
        let pixels = renderer.photo(&gpu, world, &view, size, frames);
        write(&format!("{folder}/{}.png", shot.name), size, &pixels);
        println!("{}: {:.1} s", shot.name, start.elapsed().as_secs_f32());
    }
}

fn shot(line: &str) -> Shot {
    let mut parts = line.split_whitespace();
    let name = parts.next().expect("a name").to_string();
    let numbers: Vec<f32> = parts.by_ref().take(6).map(|it| it.parse().expect("a number")).collect();
    let plants = parts.map(|part| {
        let (asset, rest) = part.split_once(':').expect("a plant and its place");
        (asset.to_string(), rest.split(',').map(|it| it.parse().expect("a number")).collect())
    });
    Shot {
        name,
        eye: Vec3::from_slice(&numbers),
        target: Vec3::from_slice(&numbers[3..]),
        plants: plants.collect(),
    }
}

/// Level ground with the grass of the island on it.
fn meadow() -> Scene {
    let mut scene = Scene::new(512.0);
    scene.clouds = 0.25;
    scene.sun = Sun { azimuth: 125.0, elevation: 46.0 };
    let share = |asset: &str, share| Share { asset: asset.into(), share };
    let mut grass = Planting::new("grass", "Grass");
    (grass.id, grass.seed, grass.density) = (Id(800_000), 9, 90_000.0);
    grass.mix = vec![share("grass", 0.86), share("tall_grass", 0.14)];
    (grass.smallest, grass.largest) = (0.7, 1.4);
    scene.plantings.push(grass);
    scene
}

fn write(path: &str, size: UVec2, pixels: &[u8]) {
    let file = File::create(path).expect("the file can be made");
    let mut encoder = png::Encoder::new(BufWriter::new(file), size.x, size.y);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().expect("the file can be written");
    writer.write_image_data(pixels).expect("the file can be written");
}
