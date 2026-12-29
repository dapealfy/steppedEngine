//! Draws the people of the streets on level ground, to look at them up close:
//! `cargo run --release -p terrain-studio --example crowd -- sheet.png` shows all of
//! them in rows, or with `--every 7` each seventh. With `--who 12,african-m-long` it shows
//! only those, by their numbers or by how their names begin (`--list` prints all), each in
//! a picture of its own, from the places given with `--from X,Y,Z,X,Y,Z` (to look from, and
//! to look at: metres to their left, up and ahead of them). `--face 0.5,1,-1,1` shuts their
//! eyes, opens their mouth and moves their brows and the corners of their mouth that far, and
//! `--fov 0.3` looks closer; both hold for all `--from` that follow. `--level` takes the heights
//! of those for somebody as tall as the shared body, and looks from lower at smaller people.
//! `--play` draws the light of Play. `--walk 1.3` lets them walk at that speed, and
//! `--phases 8` shows so many moments of one round of it. `--doing phone` shows something else
//! that they do (several with commas between them, `all` for each), `--moment 0.4` so many seconds
//! after they began with it, and what the police then have in their hand. `--seed 3` gives them other
//! colours, and `--grey 0.6` makes their hair that grey. `--hit 14,90` lets a car come at the
//! first of them at 14 m/s from 90 degrees to their left, and shows the moments given with
//! `--at 0.1,0.5,2`, in seconds after it reaches them. `--wary 1.2` lets them notice it that
//! many seconds before.
//! `--over 8,3.5,0.4` sends another car at 8 m/s over whoever lies there by then, 3.5
//! seconds after the first, with its middle 0.4 m beside them.
//! `--steer 0.3` shows somebody at the wheel of every car instead, turned that far.

use std::fs::File;
use std::io::BufWriter;
use std::sync::Arc;
use std::time::Instant;

use glam::{UVec2, Vec2, Vec3, uvec2, vec2, vec3};
use studio_assets::crowd::Passers;
use studio_core::{Gpu, Network, Scene, Sun, Terrain};
use studio_play::Make;
use studio_play::crowd::{Bones, Doing, Figure, Luck, Manner, Stage, Steering, Strides, dress};
use studio_render::{Camera, Renderer, View, World};
use studio_town::{mesh::Mesh, police};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const STEP: f32 = 1.0 / 60.0;

/// A picture of somebody: from where, towards what, how wide, and what their face does.
struct Shot {
    eye: Vec3,
    target: Vec3,
    fov: f32,
    face: Vec<f32>,
}

impl Shot {
    fn all(places: &[(Vec3, Vec3)], fov: f32, face: &[f32]) -> Vec<Self> {
        places.iter().map(|&(eye, target)| Self { eye, target, fov, face: face.to_vec() }).collect()
    }
}

fn numbers(text: Option<String>, count: usize) -> Vec<f32> {
    let text = text.unwrap_or_default();
    let numbers: Vec<f32> = text.split([',', 'x']).filter_map(|it| it.trim().parse().ok()).collect();
    assert_eq!(numbers.len(), count, "{text:?} is not {count} numbers");
    numbers
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let file = arguments.next().unwrap_or_else(|| "crowd.png".into());
    let (mut who, mut views, mut size) = (Vec::<String>::new(), Vec::<Shot>::new(), uvec2(1800, 900));
    let (mut walk, mut phases, mut doings, mut seed, mut turning) = (0.0, 1, vec![Doing::Nothing], 1_u64, 0.0);
    let mut sun = Sun { azimuth: 145.0, elevation: 42.0 };
    let mut fov = 0.62;
    let (mut steer, mut moment) = (f32::NAN, f32::NAN);
    let (mut hit, mut moments, mut wary, mut car, mut aside) = (Vec::<f32>::new(), vec![0.0, 0.1, 0.25, 0.5, 1.0, 2.0], 0.0, 0, 0.0);
    let mut over = Vec::new();
    let (mut every, mut list, mut face, mut grey, mut sky_engine, mut level_with) = (1, false, Vec::new(), None, false, false);
    while let Some(word) = arguments.next() {
        match word.as_str() {
            "--who" => who = arguments.next().unwrap_or_default().split(',').map(str::to_string).collect(),
            "--from" => {
                let it = numbers(arguments.next(), 6);
                views.extend(Shot::all(&[(Vec3::from_slice(&it), Vec3::from_slice(&it[3..]))], fov, &face));
            }
            "--size" => {
                let it = numbers(arguments.next(), 2);
                size = UVec2::new(it[0] as u32, it[1] as u32);
            }
            "--sun" => {
                let it = numbers(arguments.next(), 2);
                sun = Sun { azimuth: it[0], elevation: it[1] };
            }
            "--walk" => walk = numbers(arguments.next(), 1)[0],
            "--turning" => turning = numbers(arguments.next(), 1)[0],
            "--fov" => fov = numbers(arguments.next(), 1)[0],
            "--hit" => hit = numbers(arguments.next(), 2),
            "--over" => over = numbers(arguments.next(), 3),
            "--moment" => moment = numbers(arguments.next(), 1)[0],
            "--steer" => steer = numbers(arguments.next(), 1)[0],
            "--wary" => wary = numbers(arguments.next(), 1)[0],
            "--car" => car = numbers(arguments.next(), 1)[0] as usize,
            "--aside" => aside = numbers(arguments.next(), 1)[0],
            "--at" => {
                let text = arguments.next().unwrap_or_default();
                moments = text.split(',').filter_map(|it| it.trim().parse().ok()).collect();
            }
            "--every" => every = (numbers(arguments.next(), 1)[0] as usize).max(1),
            "--list" => list = true,
            "--play" => sky_engine = true,
            "--level" => level_with = true,
            "--face" => face = numbers(arguments.next(), 4),
            "--phases" => phases = numbers(arguments.next(), 1)[0] as usize,
            "--grey" => grey = Some(numbers(arguments.next(), 1)[0]),
            "--seed" => seed = numbers(arguments.next(), 1)[0] as u64,
            "--doing" => {
                let known = [
                    ("around", Doing::Around),
                    ("phone", Doing::Phone),
                    ("talk", Doing::Talk),
                    ("listen", Doing::Listen),
                    ("hip", Doing::Hip),
                    ("hair", Doing::Hair),
                    ("watch", Doing::Watch),
                    ("fold", Doing::Fold),
                    ("call", Doing::Call),
                    ("film", Doing::Film),
                    ("wave", Doing::Wave),
                    ("shrug", Doing::Shrug),
                    ("scold", Doing::Scold),
                    ("fist", Doing::Fist),
                    ("shock", Doing::Shock),
                    ("tend", Doing::Tend),
                    ("pant", Doing::Pant),
                    ("aims", Doing::Aims),
                    ("halts", Doing::Halts),
                    ("cuffs", Doing::Cuffs),
                    ("swings", Doing::Swings),
                ];
                let wanted = arguments.next().unwrap_or_default();
                doings = known.iter().filter(|it| wanted == "all" || wanted.split(',').any(|name| name == it.0)).map(|it| it.1).collect();
                assert!(!doings.is_empty(), "nobody knows how to do {wanted:?}");
            }
            other => panic!("what is {other:?}?"),
        }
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
    let library = std::env::var_os("LIBRARY").map_or_else(studio_assets::library_folder, std::path::PathBuf::from);
    if let Some(from) = std::env::var_os("PACK") {
        // Tries out what make.py has just written, without touching the real library.
        let to = library.join(studio_assets::crowd::FILE);
        studio_assets::crowd::prepare(from.as_ref(), &to, None, |what| println!("{what}")).expect("it can be packed");
    }
    renderer.load_people(&gpu, &library).expect("the library can be read");
    let looks = renderer.looks();
    assert!(!looks.is_empty(), "nobody is in the library: run prepare-assets -- crowd");
    // They have learned from the player how to walk.
    let player = studio_assets::people::open(&library.join("people.pack")).ok().and_then(|it| Strides::of(&it.first()?.rig));
    let strides = Arc::new(player.unwrap_or_default());
    let level = terrain.heights().height(0.0, 0.0);
    let ground = |_: Vec2| level;

    // Who is shown, where they begin, and how they are steered. They look south.
    if list {
        looks.iter().enumerate().for_each(|(index, it)| println!("{index:4} {}, {:.2} m, build {:.2}, {:?}", it.name, it.tall, it.build, it.feet));
        return;
    }
    let all = who.is_empty();
    let chosen: Vec<usize> = if all {
        (0..looks.len()).step_by(every).collect()
    } else {
        let named = |name: &String| looks.iter().position(|it| it.name.starts_with(name.as_str()));
        let find = |name: &String| name.parse().ok().or_else(|| named(name)).unwrap_or_else(|| panic!("who is {name}?"));
        who.iter().map(find).collect()
    };
    if steer.is_finite() {
        let garage = library.join(studio_assets::garage::FILE);
        let makes = Make::all(&renderer.load_cars(&gpu, &garage).expect("there are cars"));
        let mut pictures = Vec::new();
        for make in &makes {
            let mut stage = Stage::new(looks.clone(), seed);
            stage.send(make, Vec2::ZERO, Vec2::Y, 1.5);
            stage.pedals.steer = steer;
            (0..40).for_each(|_| stage.step());
            let car = stage.car(0);
            // The same car has the same driver, so its number stands for who that is.
            stage.sit(car.w_axis.truncate(), 1.0 / 60.0);
            if views.is_empty() {
                let places = [(vec3(-2.0, 0.75, 1.5), vec3(-0.35, 0.40, 0.4)), (vec3(-0.5, 0.85, 3.3), vec3(-0.25, 0.42, 0.4)), (vec3(1.7, 0.65, 0.9), vec3(-0.4, 0.38, 0.5))];
                views = Shot::all(&places, fov, &face);
            }
            for shot in &views {
                let [eye, target] = [shot.eye, shot.target].map(|it| car.transform_point3(it));
                renderer.set_crowd(stage.passers(eye));
                renderer.set_cars(&gpu, &stage.cars());
                let view = View { camera: Camera { fov, ..Camera::looking_at(eye, target) }, sky_engine, ..Default::default() };
                pictures.push(renderer.photo(&gpu, world, &view, size, 6));
            }
        }
        write(&file, &pictures, size, views.len());
        return;
    }
    if let [speed, from] = *hit.as_slice() {
        let garage = library.join(studio_assets::garage::FILE);
        let makes = Make::all(&renderer.load_cars(&gpu, &garage).expect("there are cars"));
        let mut stage = Stage::new(looks.clone(), seed);
        stage.add(chosen[0], Vec2::ZERO, std::f32::consts::PI, walk, wary);
        stage.settle_luck(seed, false);
        // It reaches them after this long, wherever they are then.
        let before = 1.6;
        let (sin, cos) = from.to_radians().sin_cos();
        let there = vec2(0.0, walk * before);
        let way = -vec2(sin, cos);
        let nose = way * (makes[car].kind_length() + 0.25);
        stage.send(&makes[car], there - way * speed * before - nose + vec2(-way.y, way.x) * aside, there - nose + vec2(-way.y, way.x) * aside, speed);
        let mut pictures = Vec::new();
        for &moment in &moments {
            while stage.time < before + moment - 1e-3 {
                if let [speed, late, aside] = *over.as_slice()
                    && stage.time > before + late - 1.0
                {
                    let there = stage.place(0);
                    let there = vec2(there.x, there.z) + vec2(-way.y, way.x) * aside;
                    let nose = way * (makes[car].kind_length() + 0.25);
                    stage.send(&makes[car], there - way * speed - nose, there - nose, speed);
                    over.clear();
                }
                stage.step();
            }
            println!("{moment:5.2} s: {}", stage.tell());
            let place = stage.place(0);
            let (eye, target) = views.first().map_or((vec3(4.2, 1.7, 3.4), vec3(0.0, 0.6, 0.0)), |it| (it.eye, it.target));
            let ahead = vec3(place.x, level, place.z);
            stage.sit(ahead, 1.0 / 60.0);
            let camera = Camera::looking_at(ahead + eye, ahead + target + Vec3::Y * (place.y - 0.95).max(0.0));
            let mut passers = stage.passers(ahead + eye);
            passers.walkers.iter_mut().for_each(|it| it.before = it.now);
            renderer.set_crowd(passers);
            renderer.set_cars(&gpu, &stage.cars());
            let view = View { camera: Camera { fov, ..camera }, sky_engine, ..Default::default() };
            pictures.push(renderer.photo(&gpu, world, &view, size, 6));
        }
        write(&file, &pictures, size, pictures.len().min(phases.max(6)));
        return;
    }
    let mut people: Vec<(Figure, Steering, f32)> = chosen.iter().enumerate().map(|(index, &look)| {
        let mut luck = Luck::new(seed * 100 + index as u64);
        let place = if all {
            let row = index / 12;
            vec2((index % 12) as f32 * 0.95 - 5.2 + 0.47 * row as f32, -1.7 * row as f32)
        } else {
            Vec2::ZERO
        };
        let steering = Steering { place, speed: walk, heading: std::f32::consts::PI, turning, ..Default::default() };
        let manner = Manner { seed: luck.share(), pace: walk, ..Manner::default() };
        let bones = Arc::new(Bones::new(&looks[look]).taught(strides.clone()));
        let mut clothes = dress(&looks[look], &mut luck);
        clothes.grey = grey.unwrap_or(clothes.grey);
        (Figure::new((look, &looks[look]), bones, clothes, manner, &steering, ground), steering, luck.share())
    }).collect();

    let grimace = |it: &mut Passers, face: &[f32]| {
        if let [shut, open, brows, smile] = *face {
            it.walkers.iter_mut().for_each(|it| it.face = studio_assets::crowd::Face { shut, open, brows, smile });
        }
    };
    let advance = |people: &mut [(Figure, Steering, f32)], doing: Doing, seconds: f32| {
        for (figure, steering, luck) in people {
            for _ in 0..(seconds / STEP).round() as usize {
                let way = vec2(steering.heading.sin(), -steering.heading.cos());
                steering.place += way * steering.speed * STEP;
                steering.heading += turning * STEP;
                let moment = if moment.is_finite() { moment } else { (0.45 * doing.lasts(*luck)).min(2.6) };
                let gesture = doing.at(moment, *luck);
                figure.follow(steering, &gesture, ground, STEP);
            }
        }
    };
    let started = Instant::now();
    advance(&mut people, doings[0], 3.0);
    if std::env::var_os("JOINTS").is_some() {
        let (figure, look) = (&people[0].0, &looks[chosen[0]]);
        for (bone, joint) in look.bones.iter().zip(figure.joints()) {
            let place = joint.place - Vec3::Y * level;
            println!("{:>14} rests {:6.3}  is {:6.3}  {:6.1?}", bone.name, bone.at, place, joint.turn.to_euler(glam::EulerRot::YXZ));
        }
    }
    println!("{:.1} µs for one of them in a frame", started.elapsed().as_secs_f32() * 1e6 / (180.0 * people.len() as f32));

    let mut pictures: Vec<Vec<u8>> = Vec::new();
    if all {
        let (eye, target) = views.first().map_or((vec3(0.0, 1.75, 10.6), vec3(0.0, 0.86, 0.0)), |it| (it.eye, it.target));
        let mut passers = Passers::default();
        people.iter().for_each(|it| it.0.show(&mut passers));
        grimace(&mut passers, &face);
        renderer.set_crowd(passers);
        let up = Vec3::Y * level;
        let view = View { camera: Camera { fov, ..Camera::looking_at(eye + up, target + up) }, sky_engine, ..Default::default() };
        pictures.push(renderer.photo(&gpu, world, &view, size, 8));
    } else {
        if views.is_empty() {
            let middle = vec3(0.0, 0.92, 0.0);
            let places = [(vec3(1.1, 1.35, 2.6), middle), (vec3(-1.0, 1.6, -2.7), middle), (vec3(0.22, 1.62, 0.95), vec3(0.0, 1.52, 0.0))];
            views = Shot::all(&places, fov, &face);
        }
        for (index, phase, &doing) in (0..people.len()).flat_map(|index| {
            doings.iter().flat_map(move |doing| (0..phases).map(move |phase| (index, phase, doing)))
        }) {
            {
                if phase == 0 && doings.len() > 1 {
                    advance(&mut people[index..=index], doing, 1.0);
                }
                let mut passers = Passers::default();
                people[index].0.show(&mut passers);
                let mut held = Mesh::default();
                if let Some(fist) = people[index].0.fist(1) {
                    match doing {
                        Doing::Aims => police::pistol(&mut held, fist),
                        Doing::Swings => police::baton(&mut held, fist),
                        _ => {}
                    }
                }
                renderer.set_movers(&gpu, &held, &[]);
                let place = passers.walkers[0].now;
                let high = if level_with { looks[chosen[index]].size } else { 1.0 };
                let from = |it: Vec3| place.transform_point3(it * vec3(1.0, high, 1.0));
                // Nobody moves while a picture gathers its frames.
                passers.walkers.iter_mut().for_each(|it| it.before = it.now);
                for shot in &views {
                    grimace(&mut passers, &shot.face);
                    renderer.set_crowd(passers.clone());
                    let camera = Camera::looking_at(from(shot.eye), from(shot.target));
                    let view = View { camera: Camera { fov: shot.fov, ..camera }, sky_engine, ..Default::default() };
                    pictures.push(renderer.photo(&gpu, world, &view, size, 8));
                }
                if phase + 1 < phases {
                    let step = (0.39 * walk).sqrt() * 2.0;
                    advance(&mut people[index..=index], doing, step / walk.max(0.1) / phases as f32);
                }
            }
        }
    }
    // As many as fit, or a row for each person.
    let each = views.len() * doings.len();
    let row = if each * people.len() > 8 { each.min(8) } else { each * people.len() };
    let across = if all { 1 } else if phases > 1 { phases.min(8) } else { row };
    write(&file, &pictures, size, across);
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
