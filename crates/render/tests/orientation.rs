//! Looks at real pixels to prove that the picture is the right way round.
//! A mirrored world would go unnoticed until the Unity export, where it costs most.

use glam::{UVec2, Vec2, Vec3, uvec2, vec2, vec3};
use studio_core::{Command, Document, Scene, Sun};
use studio_render::{Camera, Gpu, Renderer, View};

const SIZE: UVec2 = uvec2(200, 200);

fn picture(scene: &Scene, camera: Camera) -> Vec<[u8; 4]> {
    let gpu = Gpu::open().expect("these tests need a GPU");
    let mut renderer = Renderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
    let view = View { camera, grid: true };
    let pixels = renderer.picture(&gpu, scene, &view, SIZE);
    bytemuck::cast_slice(&pixels).to_vec()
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

#[test]
fn from_above_east_is_right_and_south_is_down() {
    let camera = Camera::looking_at(vec3(0.0, 300.0, 0.0), Vec3::ZERO);
    let pixels = picture(&Scene::default(), camera);

    let east = find(&pixels, |[r, g, b]| r > g + 60 && r > b + 60);
    assert!(east.len() > 80, "{} pixels of the east axis", east.len());
    assert!(east.iter().all(|p| p.x > -0.05 && p.y.abs() < 0.05));

    let south = find(&pixels, |[r, g, b]| b > r + 60 && b > g + 40);
    assert!(south.len() > 80, "{} pixels of the south axis", south.len());
    assert!(south.iter().all(|p| p.y > -0.05 && p.x.abs() < 0.05));
}

#[test]
fn the_sun_stands_where_the_scene_puts_it() {
    let mut document = Document::default();
    let sun = Sun {
        azimuth: 100.0,
        elevation: 8.0,
    };
    document.apply(Command::SetSun(sun)).unwrap();
    // Facing due east, so a sun at 100 degrees is to the right and above the horizon.
    let camera = Camera::looking_at(Vec3::Y * 20.0, vec3(500.0, 20.0, 0.0));
    let pixels = picture(document.scene(), camera);

    let disc = find(&pixels, |rgb| rgb.iter().all(|&channel| channel >= 250));
    assert!(!disc.is_empty(), "the sun is not in the picture");
    let centre = disc.iter().sum::<Vec2>() / disc.len() as f32;
    let half_height = 22.5_f32.to_radians().tan();
    let expected = vec2(
        10_f32.to_radians().tan(),
        -8_f32.to_radians().tan() / 10_f32.to_radians().cos(),
    ) / half_height;
    assert!(
        centre.abs_diff_eq(expected, 0.03),
        "found it at {centre}, expected {expected}"
    );
}

#[test]
fn sky_is_above_and_ground_is_below() {
    let camera = Camera::looking_at(vec3(0.0, 20.0, 200.0), vec3(0.0, 20.0, 0.0));
    let pixels = picture(&Scene::default(), camera);
    let average = |rows: std::ops::Range<usize>| {
        let rows = &pixels[rows.start * SIZE.x as usize..rows.end * SIZE.x as usize];
        let sum = rows.iter().fold(Vec3::ZERO, |sum, [r, g, b, _]| {
            sum + vec3(f32::from(*r), f32::from(*g), f32::from(*b))
        });
        sum / rows.len() as f32
    };
    let (sky, ground) = (average(0..60), average(140..200));
    assert!(sky.z > sky.x + 30.0, "the sky is blue: {sky}");
    assert!(
        (ground.z - ground.x).abs() < 30.0,
        "the ground is grey: {ground}"
    );
}
