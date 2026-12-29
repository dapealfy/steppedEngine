//! For finding faults: what only lasts a moment, picture by picture, and what every part
//! of a frame costs while people and traffic are about. Nobody needs this to play.
//!
//! `PLAY_FILM=fall.png` writes pictures side by side, made so many seconds after the
//! beginning as `PLAY_AT="0.2,0.6,1.5"` says. `PLAY_HIT=14` first sends the car at
//! somebody at 14 m/s, and `PLAY_RAM="14,90"` into another car, from so many degrees to
//! the left of ahead of it. `PLAY_STEAL=Vind` takes such a car from its driver, or any with
//! `PLAY_STEAL=1`, `PLAY_BURN="3,8"` lets the car that he sits in, or else the closest one, smoke
//! blacker and blacker for 3 s, burn for 8 s and then explode, or with `PLAY_WHICH=Vind` the closest
//! Vind of the traffic. `PLAY_PLANT="Lebah: 3,6; 3,11,Vind"` parks two more cars beside the closest Lebah
//! of the traffic first, 3 m to its left and 6 and 11 m ahead of it, or beside him with nothing before the
//! `:`. The first of them is the one that burns then, and six numbers of `PLAY_FROM` count from there.
//! `PLAY_ROOF=1` lays that car on its roof, which ends the same way after some seconds. `PLAY_MEET=1.3` stands so many metres in front of somebody, in the club in front of a guest. With `PLAY_MOOD=glad` they like to talk to him, with `hurry` they have no time,
//! and with `shoved`, `seen` or `hit` they have that against him. The camera stays with them,
//! `PLAY_FAR` metres away. With `PLAY_FROM` it looks
//! at the car that is taken or hit instead, from so many metres to its left, above it and ahead of
//! it, and later at whoever was thrown off it. `PLAY_WHICH=Lebah` says which one to hit, or which
//! one of the traffic it goes along with: then six numbers of `PLAY_FROM` are from where it looks
//! and at what, both counted from the middle of that one, and a seventh is the lens.
//! `PLAY_KEYS="A 1.5, D 2"` presses keys meanwhile, and shows what the player sees, or
//! with `PLAY_FROM="0,1.2,3.5"` the player from so many metres to the east, up and south,
//! or their car from where the last look of `PLAY_LOOK` is. While he drives, these three are metres
//! to the left of his car or boat, above it and ahead of it. Six numbers are a camera that
//! stands still: so many metres to the left of the car or scooter that he is about as the film
//! begins, above its middle and ahead of it, and the place that it looks at, given in the same
//! way; a seventh is how wide its lens is, in radians. A single number is what the player sees.
//! With `;` between them there are several views of each moment. `PLAY_TIPS=1` lets the scooter next to him fall over to its left
//! first, `-1` to its right, and `PLAY_ALONE` empties the streets as it does for `PLAY_COST`.
//! `PLAY_FACE="0.2,0,0.9; 0.9,0,0.1"` shows the player's face instead, from so many metres to the left
//! of his eyes, above and ahead of them, and `PLAY_MIEN="0,0,0,0; 0.5,0,0,0"` what it does until each
//! of the moments: how loud he speaks, his brows, the corners of his mouth, how far his eyes are shut,
//! and then, if he has been through something, how wet, how bruised and how muddy he is.
//! The lens is focused on him then, unless `PLAY_LENS` is there. `PLAY_COST` times the first of
//! these views, with what his face does first, and otherwise the first of those of `PLAY_FROM` that
//! stand still, also at a car that `PLAY_BURN` lets burn: with `"0,0.4"` it explodes just before that,
//! and with `"0,60,6"` it has burnt for 6 s.
//! `PLAY_COST=60` times so many frames instead, as somebody who plays sees them, and with
//! `PLAY_ALONE=people` without them, with `cars` without those, and with `all` without
//! both. `PLAY_SEEN=last.png` keeps the last of them as it is on the screen, with all that
//! motion does to a picture. `PLAY_SUN_TO="262,-12"` lets the sun go there meanwhile.
//! `PLAY_TOUR="bar.png|x,y,z|x,y,z|2.5; …"` looks around at other places meanwhile: from
//! the first one towards the second one for so many seconds before the picture is made.
//! `PLAY_COST` and `PLAY_FILM` then go on from the last one.
//! `PLAY_PUT="1010,-2365,10"` puts him down there first, so many metres east and south, facing so
//! many degrees to the right of north: on a beach, where no road leads, or in the sea, where he swims.
//! `PLAY_SIZE=1120x840` makes the pictures of a film as large as that.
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

/// Of one picture among many, unless `PLAY_SIZE` says something else.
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

/// How large the pictures of a film are.
fn size() -> UVec2 {
    let words = std::env::var("PLAY_SIZE").unwrap_or_default();
    let size = words.split_once('x').and_then(|(x, y)| Some(uvec2(x.trim().parse().ok()?, y.trim().parse().ok()?)));
    size.unwrap_or(SIZE)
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

/// From where `PLAY_FROM` looks at the player: from beside his feet, wherever he goes, from a
/// place that stays where it is, or as whoever plays sees him.
enum Seen {
    Beside(Vec3),
    Still(Camera),
    Played,
}

/// All views of `PLAY_FROM`. Those that stand still are counted from the car that he is about now, or from
/// the one with that number.
fn seen(playing: &Playing, planted: Option<u32>) -> Vec<Seen> {
    let words = std::env::var("PLAY_FROM").unwrap_or_default();
    let car = planted.and_then(|it| playing.play.find(it)).map(|it| (it.0, it.1)).or_else(|| playing.play.beside());
    let view = |it: Vec<f32>| match *it.as_slice() {
        [_] => Some(Seen::Played),
        [x, y, z] => Some(Seen::Beside(Vec3::new(x, y, z))),
        [x, y, z, to_x, to_y, to_z, ref lens @ ..] => {
            let (place, turn) = car?;
            let at = |x: f32, y: f32, z: f32| place + turn * Vec3::new(x, y, z);
            let fov = lens.first().copied().unwrap_or(0.7);
            Some(Seen::Still(Camera { fov, ..Camera::looking_at(at(x, y, z), at(to_x, to_y, to_z)) }))
        }
        _ => None,
    };
    words.split(';').map(numbers_of).filter_map(view).collect()
}

/// Parks the cars of `PLAY_PLANT`. The number of the first of them.
fn plant(playing: &mut Playing) -> Option<u32> {
    let words = std::env::var("PLAY_PLANT").ok()?;
    let (by, places) = words.split_once(':')?;
    let mut parked = Vec::new();
    for it in places.split(';') {
        let mut parts = it.split(',').map(str::trim);
        let [left, ahead] = [parts.next()?, parts.next()?].map(|it| it.parse::<f32>().ok());
        parked.push(playing.play.plant(by.trim(), [left?, ahead?], parts.next().unwrap_or_default())?);
    }
    println!("parks {parked:?} beside {by}");
    parked.first().copied()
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
    if let Ok(words) = std::env::var("PLAY_PLATES") {
        super::plates::make(gpu, studio, &words)?;
    }
    if std::env::var_os("PLAY_ROOF").is_some() {
        println!("a car lies on its roof: {:?}", studio.playing.as_mut().ok_or("nobody plays")?.play.turn_over());
    }
    let planted = plant(studio.playing.as_mut().ok_or("nobody plays")?);
    let mut burns_down = None;
    if let [smokes, burns, ref after @ ..] = *numbers("PLAY_BURN").as_slice() {
        let play = &mut studio.playing.as_mut().ok_or("nobody plays")?.play;
        burns_down = play.burn(smokes, burns, planted, std::env::var("PLAY_WHICH").ok().as_deref());
        println!("a car burns: {burns_down:?}, at {:?}", burns_down.and_then(|it| play.find(it)));
        let steps = after.first().map_or(0, |it| (it / STEP) as usize);
        (0..steps).try_for_each(|_| step(gpu, studio, &Controls::default(), recorder))?;
    }
    if let [frames] = *numbers("PLAY_COST").as_slice() {
        let without = std::env::var("PLAY_ALONE").unwrap_or_default();
        let [people, cars] = ["people", "cars"].map(|it| without == it || without == "all");
        studio.playing.as_mut().ok_or("nobody plays")?.play.empty_streets(people, cars);
        cost(gpu, studio, frames as usize, planted)?;
    }
    let Ok(file) = std::env::var("PLAY_FILM") else { return Ok(()) };
    let play = &mut studio.playing.as_mut().ok_or("nobody plays")?.play;
    if let [east, south, heading] = *numbers("PLAY_PUT").as_slice() {
        play.put_down(glam::vec2(east, south), heading.to_radians());
    }
    if let Ok(without) = std::env::var("PLAY_ALONE") {
        let [people, cars] = ["people", "cars"].map(|it| without == it || without == "all");
        play.empty_streets(people, cars);
    }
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
        follows = burns_down.or_else(|| play.passes(name));
        println!("goes along with {follows:?}");
    }
    if let [away] = *numbers("PLAY_MEET").as_slice() {
        let guest = play.meet_guest(away, 14.0);
        let met = if guest { None } else { play.meet(away, true) };
        println!("meets {}", if guest { "a guest".into() } else { format!("{met:?}") });
        if let (Some(number), Ok(how)) = (met, std::env::var("PLAY_MOOD")) {
            println!("who is {how}: {}", play.dispose(number, &how));
        }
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
    let seen = seen(studio.playing.as_ref().ok_or("nobody plays")?, planted);
    if let [side] = *numbers("PLAY_TIPS").as_slice() {
        let play = &mut studio.playing.as_mut().ok_or("nobody plays")?.play;
        println!("a scooter falls over: {}", play.tip_over(side));
    }
    let stays = seen.iter().any(|it| matches!(it, Seen::Still(_)));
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
        if let Some((place, turn, speed)) = follows.and_then(|it| playing.play.find(it))
            && let [x, y, z, ref to @ ..] = *numbers("PLAY_FROM").as_slice()
        {
            println!("{moment:5.2} s: {speed:.1} m/s at {place:.1}");
            let at = |x: f32, y: f32, z: f32| place + turn * Vec3::new(x, y, z);
            let (target, fov) = match *to {
                [x, y, z, ref lens @ ..] => (at(x, y, z), lens.first().copied().unwrap_or(0.7)),
                _ => (place + Vec3::Y * 0.35, 0.7),
            };
            studio.view.camera = Camera { fov, ..Camera::looking_at(at(x, y, z), target) };
            pictures.push(studio.picture(gpu, size(), 6));
            continue;
        }
        if keys.is_some() || stays {
            let feet = playing.play.feet();
            let driven = playing.play.beside().filter(|_| playing.play.status().driving);
            let beside = |from: &Vec3| match driven {
                Some((place, turn)) => {
                    let ahead = (turn * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
                    let eye = place + Vec3::Y.cross(ahead) * from.x + Vec3::Y * from.y + ahead * from.z;
                    Camera { fov: 0.9, ..Camera::looking_at(eye, place) }
                }
                None => Camera { fov: 0.7, ..Camera::looking_at(feet + *from, feet + Vec3::Y * 0.9) },
            };
            let mut cameras: Vec<Camera> = seen.iter().map(|it| match it {
                Seen::Beside(from) => beside(from),
                Seen::Still(camera) => *camera,
                Seen::Played => playing.camera(),
            }).collect();
            if cameras.is_empty() {
                cameras.push(super::looks(playing)?.pop().unwrap_or_else(|| playing.camera()));
            }
            let drives = playing.play.status();
            let speed = if drives.driving { format!("{:.0} km/h, ", drives.speed) } else { String::new() };
            println!("{moment:5.2} s: {speed}{}", playing.play.tell_of_person());
            playing.play.tell_of_fires().iter().for_each(|it| println!("         {it}"));
            for camera in cameras {
                studio.view.camera = camera;
                pictures.push(studio.picture(gpu, size(), 6));
            }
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
            pictures.push(studio.picture(gpu, size(), 6));
            continue;
        }
        let at = playing.play.last_hit() + Vec3::Y * 0.7;
        let way = playing.play.clear_way(at, far, from);
        from = Some(way);
        studio.view.camera = Camera { fov: 0.9, ..Camera::looking_at(at + way * far, at) };
        let said: Vec<String> = playing.play.talk_of_streets().iter().map(|(who, _, cue, _)| format!("{who} {cue}")).collect();
        if !said.is_empty() {
            println!("         {}", said.join(", "));
        }
        let [falls, lies, rises, hits] = playing.play.fallen();
        println!("{moment:5.2} s: {falls} fall, {lies} lie there, {rises} get up, {hits} were hit so far, at {at:.1}");
        playing.play.crashed().iter().for_each(|it| println!("         {it}"));
        pictures.push(studio.picture(gpu, size(), 6));
    }
    if pictures.is_empty() {
        return Ok(());
    }
    // All views of a moment stand in one row.
    let views = seen.len().max(1);
    let across = pictures.len().min(if faces.is_empty() { views * (ACROSS / views).max(1) } else { faces.len() });
    let size = if faces.is_empty() { size() } else { FACE };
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
pub(super) fn step(gpu: &Gpu, studio: &mut Studio, controls: &Controls, recorder: &mut Option<Recorder>) -> Result<(), String> {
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
fn cost(gpu: &Gpu, studio: &mut Studio, frames: usize, planted: Option<u32>) -> Result<(), String> {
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
    let still = seen(studio.playing.as_ref().ok_or("nobody plays")?, planted).into_iter().find_map(|it| if let Seen::Still(it) = it { Some(it) } else { None });
    studio.playing.iter_mut().for_each(|it| show_mien(it, 0));
    let from = studio.renderer.sun(studio.scene());
    let to = std::env::var("PLAY_SUN_TO").ok().map(|it| crate::cli::sun_position(&it)).transpose()?;
    let mut whole = Vec::new();
    let mut parts: Vec<(&str, f32)> = Vec::new();
    let mut times: [Vec<f32>; 5] = Default::default();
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
        view.camera = still.unwrap_or_else(|| playing.camera());
        if let Some((camera, lens)) = face.and_then(|from| at_his_face(playing, from)) {
            view.camera = camera;
            if std::env::var_os("PLAY_LENS").is_none() {
                renderer.set_lens(Some(lens));
            }
        }
        let shown = started.elapsed();
        // The GPU works out the waves around boats, cars and people before the frame.
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|error| error.to_string())?;
        let waves = started.elapsed();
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
        let cpu = [played, shown - played, drawn - waves, drawn + shown - waves, waves - shown];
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
    let names = ["play", "handing over", "drawing", "all", "waiting for waves"];
    let cpu: Vec<String> = names.iter().zip(&mut times).map(|(name, it)| format!("{name} {:.2} ({:.2})", middle(it, 0.5), middle(it, 0.9))).collect();
    println!("CPU ms, and those of the slowest tenth: {}", cpu.join(", "));
    if let Some(file) = std::env::var_os("PLAY_SEEN") {
        let pixels = studio_core::read_texture(gpu, screen);
        crate::headless::write_png(Path::new(&file), SHOWN, &pixels).map_err(|error| error.to_string())?;
    }
    Ok(())
}
