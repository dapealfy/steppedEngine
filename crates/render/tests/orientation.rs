//! Looks at real pixels to prove that the picture is the right way round.
//! A mirrored world would go unnoticed until the Unity export, where it costs most.

use std::sync::Arc;

use glam::{UVec2, Vec2, Vec3, uvec2, vec2, vec3};
use studio_core::{
    Gpu, Layer, LayerKind, Mountain, Network, Road, RoadKind, RoadPoint, Scene, Sun, Terrain,
};
use studio_render::{Camera, Renderer, View, World};

const SIZE: UVec2 = uvec2(200, 200);

fn picture(scene: &Scene, camera: Camera) -> Vec<[u8; 4]> {
    with_renderer(scene, |gpu, renderer, world| {
        let view = View {
            camera,
            grid: true,
            ..Default::default()
        };
        bytemuck::cast_slice(&renderer.picture(gpu, world, &view, SIZE)).to_vec()
    })
}

fn with_renderer<T>(scene: &Scene, draw: impl FnOnce(&Gpu, &mut Renderer, World<'_>) -> T) -> T {
    let gpu = Gpu::open().expect("these tests need a GPU");
    let mut terrain = Terrain::new(&gpu, scene.size, 1025);
    let roads = Arc::new(Network::new(&scene.roads, scene.size));
    terrain.lay(&roads);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    terrain.heights_now(&gpu);
    let mut renderer = Renderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
    let world = World {
        scene,
        terrain: &terrain,
        heights: terrain.heights(),
        pools: &[],
        roads: &roads,
        revision: 0,
    };
    draw(&gpu, &mut renderer, world)
}

#[test]
fn play_changes_daylight_and_leaves_the_editor_sky_intact() {
    let mut island = scene(180.0, 42.0);
    island.clouds = 0.55;
    with_renderer(&island, |gpu, renderer, world| {
        let mut view = View {
            camera: Camera::looking_at(Vec3::Y * 20.0, vec3(-500.0, 200.0, 0.0)),
            ..Default::default()
        };
        // Exercise the half-resolution pass with both dimensions odd.
        let size = uvec2(201, 151);
        let before = renderer.picture(gpu, world, &view, size);
        view.sky_engine = true;
        let play = renderer.picture(gpu, world, &view, size);
        view.sky_engine = false;
        let after = renderer.picture(gpu, world, &view, size);
        let changed = before
            .iter()
            .zip(&play)
            .filter(|(a, b)| a.abs_diff(**b) > 3)
            .count();
        assert!(
            changed > before.len() / 10,
            "only {changed} channels changed in Play"
        );
        assert!(before.iter().zip(after).all(|(a, b)| a.abs_diff(b) <= 1));
    });
}

#[test]
fn play_has_a_warm_low_sun_and_a_blue_sky_away_from_it() {
    let morning = scene(90.0, 8.0);
    with_renderer(&morning, |gpu, renderer, world| {
        let view = View {
            camera: Camera::looking_at(Vec3::Y * 20.0, vec3(500.0, 20.0, 0.0)),
            sky_engine: true,
            ..Default::default()
        };
        let sky = renderer.picture(gpu, world, &view, SIZE);
        let pixels = bytemuck::cast_slice(&sky);
        // Level camera, 45 degree lens. Sample five degrees beside the
        // disc, well outside its edge, and again at the edge of the glow.
        let y = -8_f32.to_radians().tan() / (view.camera.fov * 0.5).tan();
        let glow = around(pixels, vec2(0.21, y));
        let outer = around(pixels, vec2(0.85, y));
        assert!(glow.min_element() > 230.0, "low sun glow {glow}");
        assert!(
            outer.x > outer.z + 8.0 && outer.z < glow.z - 12.0,
            "glow {glow}, outer {outer}"
        );

        renderer.set_sun(Some(Sun {
            azimuth: 270.0,
            elevation: 48.0,
        }));
        let sky = renderer.picture(gpu, world, &view, SIZE);
        let pixels = bytemuck::cast_slice(&sky);
        let high = around(pixels, vec2(0.0, -0.86));
        let low = around(pixels, vec2(0.0, -0.14));
        // The open blue at the top of the mountain reference is about
        // sRGB (56, 86, 140). Allow variation from exposure and sampling.
        let blue = vec3(56.0, 86.0, 140.0);
        assert!(high.abs_diff_eq(blue, 15.0), "high sky {high}");
        assert!(low.x > high.x + 30.0, "horizon {low}, high sky {high}");
    });
}

#[test]
fn play_keeps_the_road_markings_distinct_in_direct_sun() {
    let mut street = scene(120.0, 55.0);
    let end = |z| RoadPoint {
        place: vec2(0.0, z),
        height: 0.0,
        bridge: false,
        tunnel: false,
    };
    street
        .roads
        .push(Road::new(RoadKind::Main, vec![end(-80.0), end(80.0)]));
    with_renderer(&street, |gpu, renderer, world| {
        let view = View {
            camera: Camera::looking_at(Vec3::Y * 10.0, Vec3::ZERO),
            sky_engine: true,
            ..Default::default()
        };
        // Average along the street to allow for chips and repairs. The main
        // road is 7 m wide with its white edge lines 28 cm from the verge.
        let photo = renderer.photo(gpu, world, &view, SIZE, 4);
        let pixels: &[[u8; 4]] = bytemuck::cast_slice(&photo);
        let half_width = 10.0 * (view.camera.fov * 0.5).tan();
        let brightness = |x: f32| {
            let col = ((x / half_width + 1.0) * 0.5 * SIZE.x as f32) as usize;
            pixels
                .chunks_exact(SIZE.x as usize)
                .map(|row| row[col][1] as f32)
                .sum::<f32>()
                / SIZE.y as f32
        };
        for side in [-1.0, 1.0] {
            let paint = brightness(side * 3.22);
            let asphalt = brightness(side * 2.0);
            assert!(
                asphalt > 25.0 && paint > asphalt + 20.0,
                "paint {paint}, asphalt {asphalt}"
            );
        }
    });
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

/// Whoever stands in the shade of a mountain sees all of it dark, as far as it goes. No gap may
/// show where one shadow map gives way to the next, and none of them may darken what is in the sun.
#[test]
fn in_play_the_shade_has_no_gaps_at_any_distance() {
    let mut scene = scene(90.0, 22.0);
    scene.layers.push(Layer::new(LayerKind::Mountain(Mountain {
        radius: 260.0,
        height: 260.0,
        steepness: 0.8,
        ruggedness: 0.0,
        ..Default::default()
    })));
    with_renderer(&scene, |gpu, renderer, world| {
        // The brightness of the ground straight ahead, from below the horizon down to the feet.
        let mut ahead = |north: f32, height: f32| -> Vec<(f32, f32)> {
            let eye = vec3(-290.0, height, north);
            let view = View {
                camera: Camera::looking_at(eye, eye + Vec3::NEG_X * 100.0),
                sky_engine: true,
                ..Default::default()
            };
            let pixels = renderer.picture(gpu, world, &view, SIZE);
            let pixels = bytemuck::cast_slice(&pixels);
            let down = |step: usize| 0.03 + 0.94 * step as f32 / 40.0;
            (0..=40).map(|step| (height / (down(step) * 22.5_f32.to_radians().tan()), around(pixels, vec2(0.0, down(step))).element_sum())).collect()
        };
        for height in [1.7, 9.0] {
            let (shade, sun) = (ahead(0.0, height), ahead(1200.0, height));
            for ((away, shade), (_, sun)) in shade.into_iter().zip(sun).filter(|it| it.0.0 < 250.0) {
                assert!(shade < 0.8 * sun, "{away} m away: {shade} in the shade, {sun} in the sun");
            }
        }
    });
}

/// The night is dark, and still one sees where one goes.
#[test]
fn the_night_of_play_is_dark_and_still_shows_the_way() {
    let mut street = scene(300.0, -50.0);
    let end = |z| RoadPoint { place: vec2(0.0, z), height: 0.0, bridge: false, tunnel: false };
    street.roads.push(Road::new(RoadKind::Main, vec![end(-80.0), end(80.0)]));
    with_renderer(&street, |gpu, renderer, world| {
        let eye = vec3(1.7, 1.7, 20.0);
        let mut look = |at: Vec3| {
            let view = View { camera: Camera::looking_at(eye, eye + at), sky_engine: true, ..Default::default() };
            let pixels = renderer.picture(gpu, world, &view, SIZE);
            around(bytemuck::cast_slice(&pixels), Vec2::ZERO)
        };
        let (road, sky) = (look(vec3(0.0, -1.7, -8.0)), look(vec3(0.3, 1.0, -0.6)));
        println!("moonlit asphalt {road}, sky {sky}");
        let brightness = |it: Vec3| it.dot(vec3(0.21, 0.72, 0.07));
        assert!((10.0..32.0).contains(&brightness(road)), "the road is {road}");
        assert!((8.0..30.0).contains(&brightness(sky)), "the sky is {sky}");
        assert!(sky.z > sky.x + 4.0, "it is blue, not grey: {sky}");
    });
}
