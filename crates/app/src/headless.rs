//! `--screenshot`: draws a picture without opening a window.
//!
//! For judging light, `PLAY_SUNS="262,2; 262,-4"` makes the pictures of `--also` once for
//! each of these places of the sun, and puts it behind their names: a_262_-4.png.
//! `PLAY_LENS="2.2,0.03"` makes all pictures through a lens: focus and blur.

use std::error::Error;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use egui::{Pos2, Rect, ViewportId};
use glam::{UVec2, Vec3, vec3};
use studio_core::{Command, Gpu, read_texture};
use studio_render::{Camera, Lens};

use crate::cli::{Shot, Spot};
use crate::navigate;
use crate::studio::Studio;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Retina, like the screen this app is made for.
const PIXELS_PER_POINT: f32 = 2.0;

pub fn screenshot(shot: &Shot) -> Result<(), Box<dyn Error>> {
    let gpu = Gpu::open()?;
    let mut studio = Studio::new(&gpu, FORMAT, shot.world.scene()?);
    studio.load_library(&gpu);
    if let Some(sun) = shot.sun {
        studio.apply(Command::SetSun(sun))?;
    }
    if let Some((focus, blur)) = std::env::var("PLAY_LENS").unwrap_or_default().split_once(',') {
        studio.renderer.set_lens(Some(Lens { focus: focus.trim().parse()?, blur: blur.trim().parse()? }));
    }
    if let Some(sheet) = &shot.story {
        crate::play::story::sheet::make(&gpu, &mut studio, sheet, &shot.file, shot.size)?;
        println!("{}", shot.file.display());
        return Ok(());
    }
    if shot.play.on {
        studio.view.camera = camera(shot, &studio, shot.size);
        crate::play::rehearse(&gpu, &mut studio, &shot.play)?;
    }
    let pixels = if shot.ui {
        interface(&gpu, &mut studio, shot)
    } else if shot.play.on {
        studio.picture(&gpu, shot.size, shot.frames)
    } else {
        studio.view.camera = camera(shot, &studio, shot.size);
        if let Some(folder) = &shot.unity_ground {
            studio.export_unity_ground(&gpu, folder)?;
        }
        if let Some(folder) = &shot.unity {
            let written = studio.export_unity(&gpu, folder)?;
            println!("{}", written.note);
        }
        studio.picture(&gpu, shot.size, shot.frames)
    };
    write_png(&shot.file, shot.size, &pixels)
        .map_err(|error| format!("can't write {}: {error}", shot.file.display()))?;
    println!("{} ({}x{})", shot.file.display(), shot.size.x, shot.size.y);
    // Every further look at a car becomes a picture of its own.
    let looks = studio.playing.as_ref().map(crate::play::looks).transpose()?.unwrap_or_default();
    for (number, camera) in (1..).zip(looks).skip(1) {
        studio.view.camera = camera;
        let pixels = studio.picture(&gpu, shot.size, shot.frames);
        let name = shot.file.file_stem().unwrap_or_default().to_string_lossy();
        write_png(&shot.file.with_file_name(format!("{name}-{number}.png")), shot.size, &pixels)?;
    }
    let suns = std::env::var("PLAY_SUNS").unwrap_or_default();
    let suns = suns.split(';').filter(|it| !it.trim().is_empty()).map(|it| crate::cli::sun_position(it.trim()).map(Some));
    let suns = suns.collect::<Result<Vec<_>, _>>()?;
    for sun in if suns.is_empty() { vec![None] } else { suns } {
        studio.renderer.set_sun(sun);
        for (file, eye, target) in &shot.also {
            studio.view.camera = camera(&Shot { eye: Some(*eye), target: Some(*target), ..shot.clone() }, &studio, shot.size);
            let name = file.file_stem().unwrap_or_default().to_string_lossy();
            let file = sun.map_or(file.clone(), |it| file.with_file_name(format!("{name}_{}_{}.png", it.azimuth, it.elevation)));
            write_png(&file, shot.size, &studio.picture(&gpu, shot.size, shot.frames))?;
            println!("{}", file.display());
        }
    }
    Ok(())
}

/// The camera that was asked for, or one that has the whole world in a picture of `size`.
fn camera(shot: &Shot, studio: &Studio, size: UVec2) -> Camera {
    let (heights, sea) = (studio.heights(), studio.scene().sea);
    let aspect = size.x as f32 / size.y as f32;
    let fov = Camera::default().fov;
    let overview = navigate::overview(heights, sea, navigate::SOUTH_EAST, fov, aspect);
    if shot.eye.is_none() && shot.target.is_none() {
        return overview;
    }
    let place = |spot: Spot| {
        let ground = if spot.above_ground {
            heights.height(spot.x, spot.z)
        } else {
            0.0
        };
        vec3(spot.x, spot.y + ground, spot.z)
    };
    let mut eye = shot.eye.map_or(overview.eye, place);
    let lowest = navigate::lowest_eye_among(eye, heights, studio.ground.network());
    if eye.y < lowest {
        eprintln!(
            "raised the camera from {} to {lowest:.1}, above the ground",
            eye.y
        );
        eye.y = lowest;
    }
    Camera::looking_at(eye, shot.target.map_or(Vec3::ZERO, place))
}

fn interface(gpu: &Gpu, studio: &mut Studio, shot: &Shot) -> Vec<u8> {
    let size = shot.size;
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("screenshot"),
        size: wgpu::Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let target = texture.create_view(&Default::default());

    if let Some(name) = &shot.select
        && !studio.select(name)
    {
        eprintln!("there is nothing called {name} to select");
    }
    // Panels, and so the viewport, only have their final size after the first
    // layouts. Towns appear as in the window: when they have been built.
    const LONGEST: u32 = 3000;
    let mut last = shot.frames.max(4);
    for frame in 0..LONGEST {
        if frame >= last {
            break;
        }
        if frame > 2 && studio.renderer.is_building() {
            std::thread::sleep(std::time::Duration::from_millis(8));
            last = frame + 3;
        }
        if frame == 2 && !shot.play.on {
            studio.view.camera = camera(shot, studio, studio.view.drawn);
        }
        let extent = size.as_vec2() / PIXELS_PER_POINT;
        let mut input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                egui::vec2(extent.x, extent.y),
            )),
            time: Some(f64::from(frame) / 60.0),
            ..Default::default()
        };
        input
            .viewports
            .entry(ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(PIXELS_PER_POINT);
        studio.frame(gpu, input, &target, size, shot.play.on.then_some(0.0));
    }
    read_texture(gpu, &texture)
}

pub fn write_png(file: &Path, size: UVec2, rgba: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(file)?), size.x, size.y);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let rgb: Vec<u8> = rgba
        .chunks_exact(4)
        .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&rgb)?;
    writer.finish()?;
    Ok(())
}
