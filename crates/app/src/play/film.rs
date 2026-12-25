//! For finding faults: what only lasts a moment, picture by picture, and what every part
//! of a frame costs while people and traffic are about. Nobody needs this to play.
//!
//! `PLAY_FILM=fall.png` writes pictures side by side, made so many seconds after the
//! beginning as `PLAY_AT="0.2,0.6,1.5"` says. `PLAY_HIT=14` first sends the car at
//! somebody at 14 m/s, and `PLAY_RAM="14,90"` into another car, from so many degrees to
//! the left of ahead of it. `PLAY_STEAL=Vind` takes such a car from its driver, or any with
//! `PLAY_STEAL=1`, and `PLAY_MEET=1.3` stands so many metres in front of somebody, in the club in
//! front of a guest. The camera stays with them, `PLAY_FAR` metres away. With `PLAY_FROM` it looks
//! at the car that is taken or hit instead, from so many metres to its left, above it and ahead of
//! it, and later at whoever was thrown off it. `PLAY_WHICH=Lebah` says which one to hit, or which
//! one of the traffic it goes along with.
//! `PLAY_KEYS="A 1.5, D 2"` presses keys meanwhile, and shows what the player sees, or
//! with `PLAY_FROM="0,1.2,3.5"` the player from so many metres to the east, up and south,
//! or their car from where the last look of `PLAY_LOOK` is.
//! `PLAY_FACE="0.2,0,0.9; 0.9,0,0.1"` shows the player's face instead, from so many metres to the left
//! of his eyes, above and ahead of them, and `PLAY_MIEN="0,0,0,0; 0.5,0,0,0"` what it does until each
//! of the moments: how loud he speaks, his brows, the corners of his mouth, how far his eyes are shut,
//! and then, if he has been through something, how wet, how bruised and how muddy he is.
//! The lens is focused on him then, unless `PLAY_LENS` is there. `PLAY_COST` times the first of
//! these views, with what his face does first.
//! `PLAY_COST=60` times so many frames instead, as somebody who plays sees them, and with
//! `PLAY_ALONE=people` without them, with `cars` without those, and with `all` without
//! both. `PLAY_SEEN=last.png` keeps the last of them as it is on the screen, with all that
//! motion does to a picture. `PLAY_SUN_TO="262,-12"` lets the sun go there meanwhile.
//! `PLAY_TOUR="bar.png|x,y,z|x,y,z|2.5; …"` looks around at other places meanwhile: from
//! the first one towards the second one for so many seconds before the picture is made.
//! `PLAY_COST` and `PLAY_FILM` then go on from the last one.
//! `PLAY_FLEET=folder` puts all makes of cars in the place of the first one, one after the
//! other, and makes the pictures of each that `PLAY_LOOK` asks for, then one more after it
//! has hit a wall at 60 km/h. `PLAY_FLEET="folder|Vind,Knapp"` only shows those two.

use std::path::Path;
use std::time::{Duration, Instant};

use glam::{UVec2, Vec3, uvec2};
use studio_core::{Gpu, Sun};
use studio_play::{Controls, STEP};
use studio_render::{Camera, GpuTimer, Lens, View, World};

use super::Playing;
use super::sound::Recorder;
use crate::studio::Studio;

/// Of one picture among many.
const SIZE: UVec2 = uvec2(560, 420);
/// Of the player's face.
const FACE: UVec2 = uvec2(800, 800);
/// Of those of a tour.
const STOP: UVec2 = uvec2(1200, 750);
/// So many of them are beside each other.
const ACROSS: usize = 4;
/// A window as large as the screen, and what of it is drawn before it is scaled up.
const SHOWN: UVec2 = uvec2(1600, 1168);
const DRAWN: UVec2 = uvec2(1120, 818);

pub(super) fn numbers_of(words: &str) -> Vec<f32> {
    words.split(',').filter_map(|it| it.trim().parse().ok()).collect()
}

/// Where `PLAY_FACE` looks at the player from.
fn faces() -> Vec<Vec3> {
    let words = std::env::var("PLAY_FACE").unwrap_or_default();
    words.split(';').map(numbers_of).filter(|it| it.len() == 3).map(|it| Vec3::from_slice(&it)).collect()
}

/// The camera there, and its lens.
fn at_his_face(playing: &Playing, from: Vec3) -> Option<(Camera, Lens)> {
    let (eyes, head) = playing.play.head()?;
    let camera = Camera { fov: 0.36, ..Camera::looking_at(eyes + head * from, eyes - 0.03 * Vec3::Y) };
    Some((camera, Lens { focus: from.length(), blur: 0.01 }))
}

/// Gives him the face that `PLAY_MIEN` has for one of the moments.
fn show_mien(playing: &mut Playing, index: usize) {
    let words = std::env::var("PLAY_MIEN").unwrap_or_default();
    if let Some(&[voice, brows, smile, lids, ref worn @ ..]) = words.split(';').map(numbers_of).nth(index).as_deref()
        && let Some(mien) = playing.play.face_mut()
    {
        (mien.voice, mien.brows, mien.smile, mien.lids) = (voice, brows, smile, lids);
        mien.worn = if worn.len() == 3 { Vec3::from_slice(worn) } else { Vec3::ZERO };
    }
}

pub fn make(gpu: &Gpu, studio: &mut Studio, recorder: &mut Option<Recorder>) -> Result<(), String> {
    let numbers = |name: &str| -> Vec<f32> { numbers_of(&std::env::var(name).unwrap_or_default()) };
    if let Ok(tour) = std::env::var("PLAY_TOUR") {
        for stop in tour.split(';').map(str::trim).filter(|it| !it.is_empty()) {
            let [file, eye, target, seconds] = *stop.split('|').collect::<Vec<_>>().as_slice() else {
                return Err(format!("PLAY_TOUR needs a file, two places and seconds, not {stop}"));
            };
            let place = |words: &str| match *words.split(',').filter_map(|it| it.trim().parse().ok()).collect::<Vec<f32>>().as_slice() {
                [x, y, z] => Ok(Vec3::new(x, y, z)),
                _ => Err(format!("{words} is no place")),
            };
            let (eye, target) = (place(eye)?, place(target)?);
            studio.playing.as_mut().ok_or("nobody plays")?.play.watch(eye, target);
            let steps = seconds.trim().parse::<f32>().unwrap_or(1.0) / STEP;
            (0..steps as usize).try_for_each(|_| step(gpu, studio, &Controls::default(), recorder))?;
            let playing = studio.playing.as_ref().ok_or("nobody plays")?;
            studio.view.camera = playing.camera();
            println!("{file} at {:.3} s, beat {:.2}", playing.play.time, playing.play.beat());
            let pixels = studio.picture(gpu, STOP, 8);
            crate::headless::write_png(Path::new(file), STOP, &pixels).map_err(|error| error.to_string())?;
        }
    }
    if let Ok(words) = std::env::var("PLAY_FLEET") {
        fleet(gpu, studio, &words, recorder)?;
    }
    if let [frames] = *numbers("PLAY_COST").as_slice() {
        let without = std::env::var("PLAY_ALONE").unwrap_or_default();
        let [people, cars] = ["people", "cars"].map(|it| without == it || without == "all");
        studio.playing.as_mut().ok_or("nobody plays")?.play.empty_streets(people, cars);
        cost(gpu, studio, frames as usize)?;
    }
    let Ok(file) = std::env::var("PLAY_FILM") else { return Ok(()) };
    let play = &mut studio.playing.as_mut().ok_or("nobody plays")?.play;
    if let [speed] = *numbers("PLAY_HIT").as_slice() {
        println!("hits somebody at {:?}", play.run_over(speed));
    }
    let which = std::env::var("PLAY_WHICH");
    let (mut stolen, mut follows, mut rammed) = (None, None, None);
    if let [speed, aside] = *numbers("PLAY_RAM").as_slice() {
        rammed = play.ram(speed, aside.to_radians(), which.as_deref().unwrap_or_default());
        println!("rams another car: {rammed:?}");
        // About where they meet.
        stolen = rammed.and_then(|it| play.find(it)).map(|(place, turn, speed)| (place + turn * Vec3::Z * 0.45 * speed, turn));
    } else if let Ok(name) = &which {
        follows = play.passes(name);
        println!("goes along with {follows:?}");
    }
    if let [away] = *numbers("PLAY_MEET").as_slice() {
        let guest = play.meet_guest(away, 14.0);
        println!("meets {}", if guest { "a guest".into() } else { format!("{:?}", play.meet(away, true)) });
    }
    if let Ok(name) = std::env::var("PLAY_STEAL") {
        println!("takes a car: {}", play.steal(name.trim_matches('1')));
        stolen = play.boarded();
    }
    let keys = match std::env::var("PLAY_KEYS") {
        Ok(script) => Some(studio_play::keys(&script).ok_or("PLAY_KEYS needs keys and seconds")?),
        Err(_) => None,
    };
    let mut pressed = keys.iter().flatten().copied();
    let far = numbers("PLAY_FAR").first().copied().unwrap_or(5.0);
    let faces = faces();
    let (mut time, mut from) = (0.0, None);
    let mut pictures = Vec::new();
    for (index, moment) in numbers("PLAY_AT").into_iter().enumerate() {
        studio.playing.iter_mut().for_each(|it| show_mien(it, index));
        while time < moment - 1e-3 {
            step(gpu, studio, &pressed.next().unwrap_or_default(), recorder)?;
            time += STEP;
        }
        let playing = studio.playing.as_ref().ok_or("nobody plays")?;
        let shots: Vec<_> = faces.iter().filter_map(|from| at_his_face(playing, *from)).collect();
        if !shots.is_empty() {
            println!("{moment:5.2} s: {}", playing.play.tell_of_person());
            for (camera, lens) in shots {
                if std::env::var_os("PLAY_LENS").is_none() {
                    studio.renderer.set_lens(Some(lens));
                }
                studio.view.camera = camera;
                pictures.push(studio.picture(gpu, FACE, 8));
            }
            continue;
        }
        if keys.is_some() {
            studio.view.camera = playing.camera();
            if let [x, y, z] = *numbers("PLAY_FROM").as_slice() {
                let feet = playing.play.feet();
                studio.view.camera = Camera { fov: 0.7, ..Camera::looking_at(feet + Vec3::new(x, y, z), feet + Vec3::Y * 0.9) };
            } else if let Some(look) = super::looks(playing)?.pop() {
                studio.view.camera = look;
            }
            println!("{moment:5.2} s: {}", playing.play.tell_of_person());
            pictures.push(studio.picture(gpu, SIZE, 6));
            continue;
        }
        if let Some((place, turn, speed)) = follows.and_then(|it| playing.play.find(it))
            && let [x, y, z] = *numbers("PLAY_FROM").as_slice()
        {
            println!("{moment:5.2} s: {speed:.1} m/s at {place:.1}");
            let eye = place + turn * Vec3::new(x, y, z);
            studio.view.camera = Camera { fov: 0.7, ..Camera::looking_at(eye, place + Vec3::Y * 0.35) };
            pictures.push(studio.picture(gpu, SIZE, 6));
            continue;
        }
        if let Some((place, turn)) = stolen
            && let [x, y, z] = *numbers("PLAY_FROM").as_slice()
        {
            let [falls, lies, rises, _] = playing.play.fallen();
            let looks = match rammed.and_then(|it| playing.play.find(it)) {
                Some(_) if falls + lies + rises > 0 => playing.play.last_hit(),
                Some((place, ..)) => place,
                None => place + turn * Vec3::new(-1.1, 0.1, 0.0),
            };
            studio.view.camera = Camera { fov: 0.8, ..Camera::looking_at(place + turn * Vec3::new(x, y, z), looks) };
            pictures.push(studio.picture(gpu, SIZE, 6));
            continue;
        }
        let at = playing.play.last_hit() + Vec3::Y * 0.7;
        let way = playing.play.clear_way(at, far, from);
        from = Some(way);
        studio.view.camera = Camera { fov: 0.9, ..Camera::looking_at(at + way * far, at) };
        let said: Vec<String> = playing.play.talk_of_streets().iter().map(|(who, _, cue)| format!("{who} {cue}")).collect();
        if !said.is_empty() {
            println!("         {}", said.join(", "));
        }
        let [falls, lies, rises, hits] = playing.play.fallen();
        println!("{moment:5.2} s: {falls} fall, {lies} lie there, {rises} get up, {hits} were hit so far, at {at:.1}");
        playing.play.crashed().iter().for_each(|it| println!("         {it}"));
        pictures.push(studio.picture(gpu, SIZE, 6));
    }
    if pictures.is_empty() {
        return Ok(());
    }
    let across = pictures.len().min(if faces.is_empty() { ACROSS } else { faces.len() });
    let size = if faces.is_empty() { SIZE } else { FACE };
    let whole = size * uvec2(across as u32, pictures.len().div_ceil(across) as u32);
    let mut sheet = vec![0_u8; (whole.x * whole.y * 4) as usize];
    let (row, line) = (size.x as usize * 4, whole.x as usize * 4);
    for (index, picture) in pictures.iter().enumerate() {
        let corner = (index / across) * size.y as usize * line + (index % across) * row;
        for (y, pixels) in picture.chunks_exact(row).enumerate() {
            sheet[corner + y * line..][..row].copy_from_slice(pixels);
        }
    }
    crate::headless::write_png(Path::new(&file), whole, &sheet).map_err(|error| error.to_string())
}

/// Pictures of every make, in a folder: see above.
fn fleet(gpu: &Gpu, studio: &mut Studio, words: &str, recorder: &mut Option<Recorder>) -> Result<(), String> {
    let (folder, only) = words.split_once('|').unwrap_or((words, ""));
    std::fs::create_dir_all(folder).map_err(|error| format!("{folder}: {error}"))?;
    let play = &mut studio.playing.as_mut().ok_or("nobody plays")?.play;
    play.empty_streets(true, true);
    for number in play.fleet() {
        let play = &mut studio.playing.as_mut().ok_or("nobody plays")?.play;
        let Some(name) = play.swap_car(number) else { break };
        if !only.is_empty() && !only.split(',').any(|it| name.ends_with(it.trim())) {
            continue;
        }
        let mut after = |studio: &mut Studio, seconds: f32, end: &str| -> Result<(), String> {
            (0..(seconds / STEP) as usize).try_for_each(|_| step(gpu, studio, &Controls::default(), recorder))?;
            let looks = super::looks(studio.playing.as_ref().ok_or("nobody plays")?)?;
            for (index, look) in looks.into_iter().enumerate().take(if end.is_empty() { usize::MAX } else { 1 }) {
                studio.view.camera = look;
                let file = Path::new(folder).join(format!("{name} {}{end}.png", index + 1));
                let pixels = studio.picture(gpu, STOP, 6);
                crate::headless::write_png(&file, STOP, &pixels).map_err(|error| error.to_string())?;
            }
            Ok(())
        };
        after(studio, 1.2, "")?;
        let play = &mut studio.playing.as_mut().ok_or("nobody plays")?.play;
        let remove = play.crash_test(60.0 / 3.6, 0.0, false);
        after(studio, 1.0, " crashed")?;
        remove(&mut studio.playing.as_mut().ok_or("nobody plays")?.play);
        println!("{name}");
    }
    Ok(())
}

/// One step of Play, with everything that the renderer has to know after it, and what one
/// hears meanwhile.
fn step(gpu: &Gpu, studio: &mut Studio, controls: &Controls, recorder: &mut Option<Recorder>) -> Result<(), String> {
    let Studio { playing, renderer, document, wind, .. } = studio;
    let Some(playing) = playing else { return Ok(()) };
    *wind += STEP;
    playing.play.time = *wind;
    playing.play.update(STEP, controls);
    if let Some(recorder) = recorder {
        recorder.set_rain(playing.weather.audible());
        recorder.add(playing.play.hear(STEP, renderer.sun(document.scene())), STEP, Duration::ZERO)?;
        playing.play.hear_music(recorder.music());
    }
    playing.show(gpu, renderer, STEP);
    Ok(())
}

/// Prints what the passes of a frame take on the GPU, and Play and the renderer on the
/// CPU, over so many frames of a thirtieth of a second.
fn cost(gpu: &Gpu, studio: &mut Studio, frames: usize) -> Result<(), String> {
    const EACH: f32 = 1.0 / 30.0;
    /// Frames until everything that is made anew is there.
    const WARM: usize = 20;
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("cost"),
        size: wgpu::Extent3d { width: SHOWN.x, height: SHOWN.y, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let screen = &target;
    let target = target.create_view(&Default::default());
    let face = faces().first().copied();
    studio.playing.iter_mut().for_each(|it| show_mien(it, 0));
    let from = studio.renderer.sun(studio.scene());
    let to = std::env::var("PLAY_SUN_TO").ok().map(|it| crate::cli::sun_position(&it)).transpose()?;
    let mut whole = Vec::new();
    let mut parts: Vec<(&str, f32)> = Vec::new();
    let mut times: [Vec<f32>; 4] = Default::default();
    for frame in 0..WARM + frames {
        let started = Instant::now();
        let Studio { playing, renderer, document, ground, view, wind, .. } = &mut *studio;
        if let Some(to) = to {
            let share = frame as f32 / (WARM + frames) as f32;
            let between = |from: f32, to: f32| from + (to - from) * share;
            let sun = Sun { azimuth: between(from.azimuth, to.azimuth), elevation: between(from.elevation, to.elevation) };
            renderer.set_sun(Some(sun));
        }
        let playing = playing.as_mut().ok_or("nobody plays")?;
        *wind += EACH;
        playing.play.time = *wind;
        playing.play.update(EACH, &Controls::default());
        let played = started.elapsed();
        playing.show(gpu, renderer, EACH);
        view.camera = playing.camera();
        if let Some((camera, lens)) = face.and_then(|from| at_his_face(playing, from)) {
            view.camera = camera;
            if std::env::var_os("PLAY_LENS").is_none() {
                renderer.set_lens(Some(lens));
            }
        }
        let shown = started.elapsed();
        let look = View { camera: view.camera, sky_engine: true, time: *wind, shown: SHOWN, blended: true, ..View::default() };
        let world = World {
            scene: document.scene(),
            terrain: ground.shown(),
            heights: ground.heights(),
            pools: ground.pools(),
            roads: ground.network(),
            revision: ground.revision(),
        };
        let mut timer = GpuTimer::detailed(gpu).ok_or("the GPU can't time itself")?;
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        renderer.draw(gpu, &mut encoder, world, &look, DRAWN, Some(&timer));
        renderer.show(&mut encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("cost"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations::default(),
            })],
            timestamp_writes: Some(timer.last_pass()),
            ..Default::default()
        }));
        timer.finish(&mut encoder);
        gpu.queue.submit([encoder.finish()]);
        let drawn = started.elapsed();
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|error| error.to_string())?;
        let Some((gpu_ms, took)) = timer.take_parts(gpu) else { continue };
        if frame < WARM {
            continue;
        }
        whole.push(gpu_ms);
        let cpu = [played, shown - played, drawn - shown, drawn];
        times.iter_mut().zip(cpu).for_each(|(it, took)| it.push(took.as_secs_f32() * 1000.0));
        for (part, ms) in took {
            match parts.iter_mut().find(|it| it.0 == part) {
                Some(known) => known.1 += ms,
                None => parts.push((part, ms)),
            }
        }
    }
    let middle = |it: &mut Vec<f32>, share: f32| {
        it.sort_by(f32::total_cmp);
        it.get((share * it.len() as f32) as usize).copied().unwrap_or(0.0)
    };
    let count = whole.len().max(1) as f32;
    let each: Vec<String> = parts.iter().map(|(part, ms)| format!("{part} {:.2}", ms / count)).collect();
    println!("GPU {:.2} ms, slowest tenth {:.2} ms: {}", middle(&mut whole, 0.5), middle(&mut whole, 0.9), each.join(", "));
    let names = ["play", "handing over", "drawing", "all"];
    let cpu: Vec<String> = names.iter().zip(&mut times).map(|(name, it)| format!("{name} {:.2} ({:.2})", middle(it, 0.5), middle(it, 0.9))).collect();
    println!("CPU ms, and those of the slowest tenth: {}", cpu.join(", "));
    if let Some(file) = std::env::var_os("PLAY_SEEN") {
        let pixels = studio_core::read_texture(gpu, screen);
        crate::headless::write_png(Path::new(&file), SHOWN, &pixels).map_err(|error| error.to_string())?;
    }
    Ok(())
}
