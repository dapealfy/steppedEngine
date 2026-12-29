//! Draws somebody from the library on level ground, to look at them up close:
//! `cargo run --release -p studio-render --example people -- sheet.png`
//! shows them standing, from some sides. Takes behind that, such as `81_18:2.5`,
//! show those instead, each so many seconds after its beginning. With one or more
//! `--from X,Y,Z,X,Y,Z` one sees them from those places, looking at the places
//! behind them: metres to their left, up and ahead of them. `--size 480x640` is the
//! size of each picture, `--sun 145,42` where the sun stands, `--fov 0.3` how wide the
//! camera looks, in radians, `--play` lights them as Play does, and `--who 1` shows the
//! second of them. `--face 0,0.6,0.2,-1` is what their face does: how far the eyes are shut
//! and the mouth is open, the brows and the smile; the lips and where the eyes look can come
//! behind that. With several of those one sees each posture with each of them. `--poses FILE` shows the postures in a file instead of moves: how many
//! there are and how many bones, then for each the place of the hips and all turns.
//! `--lamp X,Y,Z,R,G,B,REACH` is a lamp there, how bright it is and how far it reaches.
//! `--across 12` puts so many pictures beside each other. `--shots FILE` shows what the
//! example `walk` of studio-play has written, seen by a camera that goes along with them.

use std::fs::File;
use std::io::BufWriter;
use std::sync::Arc;
use std::time::Instant;

use glam::{Mat4, UVec2, Vec3, uvec2, vec2, vec3};
use studio_assets::crowd::Face;
use studio_assets::people::moves::RATE;
use studio_assets::people::{Joint, PersonPose, Posture, Rig};
use studio_core::{Gpu, Lamp, Network, Scene, Sun, Terrain};
use studio_render::{Camera, Renderer, View, World};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

fn numbers(text: Option<String>, count: usize) -> Vec<f32> {
    let text = text.unwrap_or_default();
    let numbers: Vec<f32> = text.split([',', 'x']).filter_map(|it| it.trim().parse().ok()).collect();
    assert_eq!(numbers.len(), count, "{text:?} is not {count} numbers");
    numbers
}

/// The posture some seconds after the beginning of a take.
fn posture(rig: &Rig, name: &str, seconds: f32) -> Posture {
    let takes = &rig.moves.takes;
    let known: Vec<&str> = takes.iter().map(|it| it.name.as_str()).collect();
    let take = known.iter().rposition(|it| *it == name).unwrap_or_else(|| panic!("there is no {name}, only {}", known.join(", ")));
    rig.moves.at(take, seconds * RATE)
}

/// How every bone has moved in a posture.
fn posed(rig: &Rig, posture: &Posture) -> Vec<[glam::Vec4; 2]> {
    let back = rig.at_rest().into_iter().map(Joint::inverse);
    rig.standing(posture).into_iter().zip(back).map(|(now, back)| now.after(back).dual()).collect()
}

fn postures(file: &str) -> Vec<Posture> {
    let bytes = std::fs::read(file).expect("the postures can be read");
    let counts: Vec<u32> = bytemuck::pod_collect_to_vec(&bytes[..8]);
    let numbers: Vec<f32> = bytemuck::pod_collect_to_vec(&bytes[8..]);
    let size = 3 + 4 * counts[1] as usize;
    let one = |it: &[f32]| Posture {
        hips: Vec3::from_slice(it),
        turns: it[3..].chunks_exact(4).map(glam::Quat::from_slice).collect(),
    };
    numbers.chunks_exact(size).take(counts[0] as usize).map(one).collect()
}

/// Somebody at a moment, who is where the camera follows.
fn shots(file: &str) -> Vec<(Mat4, Vec<[glam::Vec4; 2]>)> {
    let bytes = std::fs::read(file).expect("the shots can be read");
    let bones = bytemuck::pod_read_unaligned::<u32>(&bytes[4..8]) as usize;
    let numbers: Vec<f32> = bytemuck::pod_collect_to_vec(&bytes[8..]);
    let one = |it: &[f32]| {
        let mut now = Mat4::from_cols_slice(&it[..16]);
        (now.w_axis.x, now.w_axis.z) = (0.0, 0.0);
        let halves: Vec<glam::Vec4> = it[16..].chunks_exact(4).map(glam::Vec4::from_slice).collect();
        (now, halves.chunks_exact(2).map(|it| [it[0], it[1]]).collect())
    };
    numbers.chunks_exact(16 + 8 * bones).map(one).collect()
}

/// A face from up to ten numbers, of which all that are missing are zero.
fn with_face(mut pose: PersonPose, face: &[f32]) -> PersonPose {
    let one = |index: usize| face.get(index).copied().unwrap_or(0.0);
    pose.face = Face { shut: one(0), open: one(1), brows: one(2), smile: one(3) };
    pose.lips = one(4);
    pose.gaze = vec2(one(5), one(6));
    pose.worn = vec3(one(7), one(8), one(9));
    pose
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let file = arguments.next().unwrap_or_else(|| "people.png".into());
    let (mut moves, mut views) = (Vec::new(), Vec::new());
    let (mut ready, mut taken, mut across) = (Vec::new(), Vec::new(), None);
    let (mut size, mut who, mut sun) = (uvec2(480, 640), 0, Sun { azimuth: 145.0, elevation: 42.0 });
    let (mut fov, mut play, mut faces, mut lamps) = (0.62, false, Vec::new(), Vec::new());
    while let Some(word) = arguments.next() {
        match word.as_str() {
            "--from" => {
                let it = numbers(arguments.next(), 6);
                views.push((Vec3::from_slice(&it), Vec3::from_slice(&it[3..])));
            }
            "--size" => {
                let it = numbers(arguments.next(), 2);
                size = UVec2::new(it[0] as u32, it[1] as u32);
            }
            "--sun" => {
                let it = numbers(arguments.next(), 2);
                sun = Sun { azimuth: it[0], elevation: it[1] };
            }
            "--poses" => ready.extend(postures(&arguments.next().expect("a file"))),
            "--shots" => taken.extend(shots(&arguments.next().expect("a file"))),
            "--across" => across = Some(numbers(arguments.next(), 1)[0] as usize),
            "--lamp" => {
                let it = numbers(arguments.next(), 7);
                lamps.push(Lamp { starts: Lamp::ALWAYS, ..Lamp::new(Vec3::from_slice(&it), Vec3::from_slice(&it[3..]), it[6]) });
            }
            "--who" => who = numbers(arguments.next(), 1)[0] as usize,
            "--fov" => fov = numbers(arguments.next(), 1)[0],
            "--play" => play = true,
            "--face" => {
                let text = arguments.next().expect("a face");
                faces.push(text.split(',').map(|it| it.trim().parse().expect("a number")).collect::<Vec<f32>>());
            }
            name => {
                let (take, seconds) = name.split_once(':').unwrap_or((name, "0"));
                moves.push((take.to_string(), seconds.parse::<f32>().expect("seconds")));
            }
        }
    }
    if moves.is_empty() && ready.is_empty() && taken.is_empty() {
        moves.push(("82_08".into(), 0.0));
    }
    if views.is_empty() {
        let middle = vec3(0.0, 0.92, 0.0);
        views = vec![
            (vec3(1.1, 1.35, 2.4), middle),
            (vec3(-1.0, 1.6, -2.5), middle),
            (vec3(0.22, 1.66, 0.75), vec3(0.0, 1.6, 0.0)),
            (vec3(-0.45, 1.85, -0.65), vec3(0.0, 1.6, 0.0)),
        ];
    }

    let gpu = Gpu::open().expect("a GPU");
    let mut scene = Scene::new(256.0);
    scene.clouds = 0.1;
    scene.sun = sun;
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.build(&gpu, &scene.layers);
    terrain.heights_now(&gpu);
    let roads = Arc::new(Network::of(&scene));
    let world = World { scene: &scene, terrain: &terrain, heights: terrain.heights(), pools: &[], roads: &roads, revision: 0 };
    let mut renderer = Renderer::new(&gpu, FORMAT);
    renderer.load_people(&gpu, &studio_assets::library_folder()).expect("the library can be read");
    let rigs = renderer.rigs();
    let rig = rigs.get(who).expect("nobody is in the library: run prepare-assets -- people");

    if faces.is_empty() {
        faces.push(Vec::new());
    }
    ready.extend(moves.iter().map(|(take, seconds)| posture(rig, take, *seconds)));
    let ready: Vec<_> = ready.iter().map(|it| (Mat4::IDENTITY, posed(rig, it))).chain(taken).collect();
    let pose = |(now, bones): &(Mat4, Vec<[glam::Vec4; 2]>), face: &[f32]| {
        let (gaze, worn, hat) = (vec2(0.0, 0.0), Vec3::ZERO, false);
        let still = PersonPose { model: who, now: *now, before: *now, bones: bones.clone(), face: Face::default(), gaze, lips: 0.0, worn, hat, dyed:false, unseen: false, cloth: Default::default(), clothes: Vec::new() };
        with_face(still, face)
    };
    let ready: Vec<PersonPose> = ready.iter().flat_map(|it| faces.iter().map(move |face| pose(it, face))).collect();
    let shots: Vec<_> = if across.is_some() {
        // One row of all postures for each view.
        views.iter().flat_map(|view| ready.iter().map(move |it| (it, view))).collect()
    } else {
        ready.iter().flat_map(|it| views.iter().map(move |view| (it, view))).collect()
    };
    let across = across.unwrap_or(if views.len() > 1 { views.len() } else { shots.len().min(8) });
    let rows = shots.len().div_ceil(across);
    let (width, height) = (size.x as usize * across, size.y as usize * rows);
    let mut sheet = vec![0_u8; width * height * 3];
    // They look along z, which is south.
    let place = Mat4::from_translation(vec3(0.0, terrain.heights().height(0.0, 0.0), 0.0));
    lamps.iter_mut().for_each(|it| it.place = place.transform_point3(it.place));
    renderer.set_lamps(&lamps);
    let started = Instant::now();
    for (index, (pose, &(eye, target))) in shots.into_iter().enumerate() {
        let now = place * pose.now;
        renderer.set_people(&[PersonPose { now, before: now, ..pose.clone() }]);
        let camera = Camera::looking_at(place.transform_point3(eye), place.transform_point3(target));
        let view = View { camera: Camera { fov, ..camera }, sky_engine: play, ..Default::default() };
        let pixels = renderer.photo(&gpu, world, &view, size, 8);
        let (column, row) = (index % across, index / across);
        for y in 0..size.y as usize {
            for x in 0..size.x as usize {
                let from = (y * size.x as usize + x) * 4;
                let to = ((row * size.y as usize + y) * width + column * size.x as usize + x) * 3;
                sheet[to..to + 3].copy_from_slice(&pixels[from..from + 3]);
            }
        }
    }
    println!("{width}x{height} pixels in {:.1} s", started.elapsed().as_secs_f32());
    let file = File::create(file).expect("the file can be made");
    let mut encoder = png::Encoder::new(BufWriter::new(file), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().expect("the file can be written");
    writer.write_image_data(&sheet).expect("the file can be written");
}
