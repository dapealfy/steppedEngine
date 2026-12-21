//! Looks at real pixels to prove that the picture is the right way round.
//! A mirrored world would go unnoticed until the Unity export, where it costs most.

use glam::{UVec2, Vec2, Vec3, uvec2, vec2, vec3};
use studio_core::{Gpu, Layer, LayerKind, Mountain, Scene, Sun, Terrain};
use studio_render::{Camera, Renderer, View, World};

const SIZE: UVec2 = uvec2(200, 200);

fn picture(scene: &Scene, camera: Camera) -> Vec<[u8; 4]> {
    let gpu = Gpu::open().expect("these tests need a GPU");
    let mut terrain = Terrain::new(&gpu, scene.size, 1025);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    terrain.heights_now(&gpu);
    let mut renderer = Renderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
    let world = World {
        scene,
        terrain: &terrain,
        heights: terrain.heights(),
        pools: &[],
        roads: &Default::default(),
        revision: 0,
    };
    let view = View {
        camera,
        grid: true,
        ..Default::default()
    };
    let pixels = renderer.picture(&gpu, world, &view, SIZE);
    bytemuck::cast_slice(&pixels).to_vec()
}

fn scene(azimuth: f32, elevation: f32) -> Scene {
    let mut scene = Scene::default();
    scene.sun = Sun { azimuth, elevation };
    // These tests look at the sky itself, which a cloud would hide.
    scene.clouds = 0.0;
    scene
}

/// Positions of the pixels that `keep` picks, from (-1, -1) top left to (1, 1) bottom right.
fn find(pixels: &[[u8; 4]], keep: impl Fn([i32; 3]) -> bool) -> Vec<Vec2> {
    pixels
        .iter()
        .enumerate()
        .filter(|(_, [r, g, b, _])| keep([*r, *g, *b].map(i32::from)))
        .map(|(index, _)| {
            let at = uvec2(index as u32 % SIZE.x, index as u32 / SIZE.x);
            (at.as_vec2() + 0.5) / SIZE.as_vec2() * 2.0 - 1.0
        })
        .collect()
}

/// Mean colour around a position, measured as in [`find`].
fn around(pixels: &[[u8; 4]], at: Vec2) -> Vec3 {
    let centre = ((at + 1.0) * 0.5 * SIZE.as_vec2()).as_ivec2();
    let mut sum = Vec3::ZERO;
    for y in -2..=2 {
        for x in -2..=2 {
            let index = (centre.y + y) * SIZE.x as i32 + centre.x + x;
            let [r, g, b, _] = pixels[index as usize];
            sum += vec3(f32::from(r), f32::from(g), f32::from(b));
        }
    }
    sum / 25.0
}

#[test]
fn from_above_east_is_right_and_south_is_down() {
    let camera = Camera::looking_at(vec3(0.0, 300.0, 0.0), Vec3::ZERO);
    let pixels = picture(&scene(135.0, 40.0), camera);

    let east = find(&pixels, |[r, g, b]| r > g + 60 && r > b + 60);
    assert!(east.len() > 80, "{} pixels of the east axis", east.len());
    assert!(east.iter().all(|p| p.x > -0.05 && p.y.abs() < 0.05));

    let south = find(&pixels, |[r, g, b]| b > r + 60 && b > g + 40);
    assert!(south.len() > 80, "{} pixels of the south axis", south.len());
    assert!(south.iter().all(|p| p.y > -0.05 && p.x.abs() < 0.05));
}

#[test]
fn the_sun_stands_where_the_scene_puts_it() {
    // Facing due east, so a sun at 100 degrees is to the right and above the horizon.
    let camera = Camera {
        fov: 30_f32.to_radians(),
        ..Camera::looking_at(Vec3::Y * 20.0, vec3(500.0, 20.0, 0.0))
    };
    let pixels = picture(&scene(100.0, 8.0), camera);

    let brightest = pixels
        .iter()
        .map(|[r, g, b, _]| i32::from(*r) + i32::from(*g) + i32::from(*b));
    let limit = brightest.max().unwrap() - 6;
    let disc = find(&pixels, |rgb| rgb.iter().sum::<i32>() >= limit);
    let centre = disc.iter().sum::<Vec2>() / disc.len() as f32;
    let half_height = 15_f32.to_radians().tan();
    let expected = vec2(
        10_f32.to_radians().tan(),
        -8_f32.to_radians().tan() / 10_f32.to_radians().cos(),
    ) / half_height;
    assert!(
        centre.abs_diff_eq(expected, 0.04),
        "found it at {centre}, expected {expected}"
    );
}

#[test]
fn the_sky_is_blue_by_day_and_red_where_the_sun_sets() {
    let facing_west = Camera::looking_at(Vec3::Y * 20.0, vec3(-500.0, 120.0, 0.0));
    let noon = around(&picture(&scene(180.0, 60.0), facing_west), vec2(0.0, -0.8));
    assert!(noon.z > noon.x + 30.0, "at noon the sky is {noon}");

    let level = Camera::looking_at(Vec3::Y * 20.0, vec3(-500.0, 30.0, 0.0));
    let dusk = picture(&scene(270.0, 1.0), level);
    let beside_the_sun = around(&dusk, vec2(0.3, -0.02));
    assert!(
        beside_the_sun.x > beside_the_sun.z + 30.0,
        "at dusk the sky is {beside_the_sun}"
    );
}

#[test]
fn shadows_fall_away_from_the_sun() {
    let mut scene = scene(90.0, 22.0);
    scene.layers.push(Layer::new(LayerKind::Mountain(Mountain {
        radius: 260.0,
        height: 260.0,
        steepness: 0.8,
        ruggedness: 0.0,
        ..Default::default()
    })));
    let camera = Camera::looking_at(vec3(0.0, 2200.0, 0.0), Vec3::ZERO);
    let pixels = picture(&scene, camera);
    // The sun is in the east, so level ground to the west lies in shadow.
    let half_view = 2200.0 * 22.5_f32.to_radians().tan();
    let at = |x: f32, z: f32| around(&pixels, vec2(x, z) / half_view).element_sum();
    let (east, west) = (at(330.0, 60.0), at(-330.0, 60.0));
    assert!(west < 0.75 * east, "{west} in the west, {east} in the east");
    let beyond = at(-850.0, 60.0);
    assert!(beyond > 0.9 * east, "{beyond} past the end of the shadow");
}
