//! Draws every kind of layer on its own, side by side, to check by eye:
//! `cargo run --release -p studio-render --example gallery -- FILE.png`

use std::fs::File;

use glam::{UVec2, uvec2, vec3};
use studio_core::{Gpu, Layer, LayerKind, Noise, NoiseStyle, Scene, Sun, Terrain};
use studio_render::{Camera, Renderer, View, World};

const COLUMNS: u32 = 3;
const TILE: UVec2 = uvec2(640, 400);

fn main() {
    let file = std::env::args().nth(1).expect("a file for the picture");
    let gpu = Gpu::open().expect("a GPU");
    let mut terrain = Terrain::new(&gpu, 2048.0, 2049);
    let mut renderer = Renderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
    let camera = Camera::looking_at(vec3(650.0, 750.0, 1250.0), vec3(0.0, 20.0, 60.0));
    let hills = Layer::new(LayerKind::Noise(Noise {
        height: 260.0,
        ..Noise::new(NoiseStyle::Hills)
    }));

    let kinds = LayerKind::examples();
    let sheet = uvec2(COLUMNS, kinds.len().div_ceil(COLUMNS as usize) as u32) * TILE;
    let mut pixels = vec![0; (sheet.x * sheet.y * 4) as usize];
    for (index, kind) in (0..).zip(kinds) {
        let layer = Layer::new(kind);
        let mut scene = Scene::default();
        scene.sun = Sun {
            azimuth: 100.0,
            elevation: 30.0,
        };
        // Filters need something to work on.
        if layer.kind.is_filter() {
            scene.layers.push(hills.clone());
        }
        scene.layers.push(layer);
        terrain.build(&gpu, &scene.layers);
        terrain.heights_now(&gpu);
        let heights = terrain.heights();
        println!(
            "{}: {:?}",
            scene.layers[scene.layers.len() - 1].name,
            heights.range()
        );

        let world = World {
            scene: &scene,
            terrain: &terrain,
            heights,
            pools: &[],
            roads: &Default::default(),
            revision: 0,
        };
        let view = View {
            camera,
            ..Default::default()
        };
        let tile = renderer.picture(&gpu, world, &view, TILE);
        let corner = uvec2(index % COLUMNS, index / COLUMNS) * TILE;
        for (y, row) in (0..).zip(tile.chunks((TILE.x * 4) as usize)) {
            let start = (((corner.y + y) * sheet.x + corner.x) * 4) as usize;
            pixels[start..start + row.len()].copy_from_slice(row);
        }
    }
    let mut encoder = png::Encoder::new(File::create(file).unwrap(), sheet.x, sheet.y);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&pixels).unwrap();
}
