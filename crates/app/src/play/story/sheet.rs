//! For looking at the film without playing it: small pictures of a scene side by side, each
//! as one would see it on the screen, and what one hears meanwhile. Several scenes one after
//! the other become one such picture each.
//!
//! With `STORY_PACE=1.5` it makes no pictures, but plays for so many seconds at each of these
//! places as the window does, and tells how long the frames took. For the usual window that is
//! `--size 2560x1600`. With `STORY_PARTS=1` it also tells what took the GPU so long.
//!
//! With `STORY_LIVE=4` it plays in real time, frame after frame, as the window does, and the
//! pictures are what one sees then, each side four times smaller. It also tells which frames
//! one had to wait for. With `PLAY_RATE=20` there are so many of them in a second, however long
//! they take.
//!
//! While the player has him, `STORY_KEYS="W 2, f 3"` presses these keys, and with
//! `STORY_AT=-880,1717,0` he stands there first and looks that way. Between two scenes that
//! lasts five seconds, or `STORY_ROAMS`. `STORY_HANDS` presses them in the window: see hands.rs.
//!
//! On a computer without a graphics card the surroundings take much longer than a minute:
//! `STORY_PATIENCE=1800` waits for them for so many seconds.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui::{Pos2, Rect, ViewportId, vec2};
use glam::{UVec2, uvec2};
use studio_core::{Gpu, read_texture};
use studio_play::story::Part;
use studio_play::{Controls, STEP, keys};
use studio_render::GpuTimer;

use super::super::hands::{self, Hands};
use super::super::sound::Recorder;
use crate::studio::Studio;

/// Which scene to look at, how often, and where to write what one hears.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub part: String,
    /// The last one, if it is more than one.
    pub to: Option<String>,
    /// Seconds between two pictures, from when to when.
    pub every: f32,
    pub from: f32,
    pub until: f32,
    pub listen: Option<PathBuf>,
}

/// So many pictures are beside each other.
const ACROSS: u32 = 4;
/// Frames until one of them has settled.
const FRAMES: u32 = 5;
/// So many seconds before one of them, the renderer gets to know where everything is.
const BEFORE: f32 = 0.15;
/// So many seconds the surroundings of a scene may take until they are there, if nobody says
/// otherwise.
const PATIENCE: f32 = 60.0;
/// Nothing in the prologue takes longer, in seconds.
const LONGEST: f32 = 900.0;
/// So many seconds of a time when the player has him are shown between two scenes.
const ROAMS: f32 = 5.0;

pub fn make(gpu: &Gpu, studio: &mut Studio, sheet: &Sheet, file: &Path, size: UVec2) -> Result<(), String> {
    let named = |it: &str| Part::named(it).ok_or_else(|| format!("the story has no part called {it}"));
    let mut part = named(&sheet.part)?;
    let last = sheet.to.as_deref().map(named).transpose()?;
    let way = std::env::var("STORY_WAY").ok().map_or(Ok(Part::Bike), |it| named(&it))?;
    let paced: Option<f32> = std::env::var("STORY_PACE").ok().and_then(|it| it.parse().ok());
    let live: Option<u32> = std::env::var("STORY_LIVE").ok().and_then(|it| it.parse().ok()).filter(|it| *it > 0);
    let small = size / live.unwrap_or(1);
    let roams = std::env::var("STORY_ROAMS").ok().and_then(|it| it.parse().ok()).unwrap_or(ROAMS);
    let patience: f32 = std::env::var("STORY_PATIENCE").ok().and_then(|it| it.parse().ok()).unwrap_or(PATIENCE);
    let mut pressed = match std::env::var("STORY_KEYS") {
        Ok(it) => keys(&it).ok_or("STORY_KEYS are keys and seconds, such as \"W 2, . 1\"")?,
        Err(_) => Vec::new(),
    }
    .into_iter();
    let mut at: Option<Vec<f32>> = std::env::var("STORY_AT").ok().map(|it| it.split(',').filter_map(|it| it.trim().parse().ok()).collect());
    let mut hands = match std::env::var("STORY_HANDS") {
        Ok(it) => Some(Hands::read(&it).ok_or("STORY_HANDS are keys and seconds, such as \"^ 0.1, . 1\"")?),
        Err(_) => None,
    };
    let mut last_frame = Instant::now();
    let mut sent = VecDeque::new();
    if std::env::var_os("STORY_PARTS").is_some() {
        studio.timer = GpuTimer::detailed(gpu);
    }
    studio.start_story(gpu, part)?;
    hands::begin(&mut studio.playing.as_mut().ok_or("nobody plays")?.play);
    let rate = hands::rate().map(|it| 1.0 / it);
    let mut recorder = sheet.listen.as_ref().map(|_| Recorder::open()).transpose()?;
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("sheet"),
        size: wgpu::Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let mut cells = Vec::new();
    let (mut next, mut clock) = (sheet.from, 0.0);
    // Since when the next part is made ready.
    let mut asked = Some(Instant::now());
    for step in 0..(LONGEST / STEP) as usize {
        let playing = studio.playing.as_mut().ok_or("nobody plays")?;
        let story = playing.play.story_mut().ok_or("nobody tells the story")?;
        if story.part != part {
            if last.is_none_or(|it| it == part) {
                break;
            }
            if paced.is_none() {
                beside(&of(file, part), small, &cells)?;
                cells.clear();
            }
            (part, next, asked) = (story.part, 0.0, Some(Instant::now()));
        }
        let Some((shot, time)) = story.moment() else {
            // The surroundings are made in other threads, and the finest of them only once
            // somebody looks at them. In the game that happens in the dark.
            if asked.get_or_insert_with(Instant::now).elapsed().as_secs_f32() > patience {
                return Err(format!("the surroundings were not made in {patience} s"));
            }
            std::thread::sleep(Duration::from_millis(5));
            go_on(gpu, studio, &mut None, true, &Controls::default())?;
            clock += 1.0 / 60.0;
            studio.frame(gpu, input(size, clock), &view, size, Some(0.0));
            continue;
        };
        if let Some(asked) = asked.take() {
            println!("{}, made ready in {:.1} s", part.title(), asked.elapsed().as_secs_f32());
            last_frame = Instant::now();
        }
        let dark = story.screen.dark > 0.99;
        let has_him = story.goal().is_some();
        if has_him && let Some(it) = at.take().filter(|it| it.len() == 3) {
            playing.play.put_down(glam::vec2(it[0], it[1]), it[2].to_radians());
        }
        let story = playing.play.story_mut().ok_or("nobody tells the story")?;
        if last.is_some() && time > roams && story.goal().is_some() {
            if last == Some(part) {
                break;
            }
            story.arrives(way);
        }
        if time > sheet.until {
            break;
        }
        if let Some(seconds) = paced.filter(|_| time >= next) {
            next = time + seconds + WARM + sheet.every;
            let [each, slowest, on_gpu, on_cpu] = pace(gpu, studio, &view, size, &mut clock, seconds)?;
            let large = 100 * studio.view.drawn.y / studio.view.shown.y.max(1);
            println!("{time:7.2} s, shot {shot}: {each:.1} ms a frame, the slowest {slowest:.0}, {on_gpu:.1} on the GPU, {on_cpu:.1} on the CPU, {large} % large");
            if let Some(timer) = studio.timer.as_ref().filter(|it| !it.latest.is_empty()) {
                let mut parts: Vec<(&str, f32)> = Vec::new();
                for &(name, took) in &timer.latest {
                    match parts.iter_mut().find(|it| it.0 == name) {
                        Some(it) => it.1 += took,
                        None => parts.push((name, took)),
                    }
                }
                parts.sort_by(|a, b| b.1.total_cmp(&a.1));
                let words: Vec<_> = parts.iter().filter(|it| it.1 >= 0.2).map(|(name, took)| format!("{name} {took:.1}")).collect();
                println!("          {}", words.join(", "));
            }
            continue;
        }
        if let Some(times) = live {
            if time >= next {
                next += sheet.every;
                cells.push(shrunk(&read_texture(gpu, &target), size, times));
                let play = studio.playing.as_ref().map(|it| hands::tell(&it.play)).unwrap_or_default();
                println!("{:3}: {time:6.2} s, shot {shot}, {play}", cells.len() - 1);
                last_frame = Instant::now();
            }
            let interval = rate.unwrap_or(last_frame.elapsed().as_secs_f32());
            last_frame = Instant::now();
            clock += f64::from(interval);
            if interval > SLOW && rate.is_none() {
                println!("     {time:6.2} s, shot {shot}: a frame took {:.0} ms", 1000.0 * interval);
            }
            let events = hands.as_mut().filter(|_| has_him).and_then(|it| it.go_on(interval)).unwrap_or_default();
            hands::jump(&events, &mut studio.playing.as_mut().ok_or("nobody plays")?.play);
            studio.frame(gpu, egui::RawInput { events, ..input(size, clock) }, &view, size, Some(interval));
            keep_up(gpu, &mut sent)?;
            continue;
        }
        if time >= next {
            next += sheet.every;
            let began = Instant::now();
            for _ in 0..FRAMES {
                clock += 1.0 / 60.0;
                studio.frame(gpu, input(size, clock), &view, size, Some(0.0));
            }
            let cell = read_texture(gpu, &target);
            let each = 1000.0 * began.elapsed().as_secs_f32() / FRAMES as f32;
            let feet = studio.playing.as_ref().map(|it| it.play.feet()).unwrap_or_default();
            println!("{:3}: {time:6.2} s, shot {shot}, {each:.0} ms a frame, he is at {feet:.2}", cells.len());
            cells.push(cell);
        }
        let controls = if has_him { pressed.next() } else { None };
        go_on(gpu, studio, &mut recorder, dark || time > next - BEFORE, &controls.unwrap_or_default())?;
        // On a ride, too, they are brought to another place in the dark.
        if dark && step % 10 == 0 {
            clock += 1.0 / 60.0;
            studio.frame(gpu, input(size, clock), &view, size, Some(0.0));
        }
    }
    if let (Some(recorder), Some(file)) = (&recorder, &sheet.listen) {
        recorder.write(file)?;
    }
    if paced.is_some() {
        return Ok(());
    }
    beside(&last.map_or_else(|| file.into(), |_| of(file, part)), small, &cells)
}

/// Waits until no more frames are on their way to the GPU than a window lets wait there.
fn keep_up(gpu: &Gpu, sent: &mut VecDeque<wgpu::SubmissionIndex>) -> Result<(), String> {
    const AHEAD: usize = 2;
    sent.push_back(gpu.queue.submit([]));
    if sent.len() > AHEAD {
        let first = sent.pop_front();
        gpu.device.poll(wgpu::PollType::Wait { submission_index: first, timeout: None }).map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// A picture with each side so many times smaller.
pub fn shrunk(pixels: &[u8], size: UVec2, times: u32) -> Vec<u8> {
    let small = size / times;
    let mut out = Vec::with_capacity((small.x * small.y * 4) as usize);
    for y in 0..small.y {
        for x in 0..small.x {
            let mut sum = [0_u32; 4];
            for (down, right) in (0..times).flat_map(|down| (0..times).map(move |right| (down, right))) {
                let at = 4 * ((y * times + down) * size.x + x * times + right) as usize;
                sum.iter_mut().zip(&pixels[at..at + 4]).for_each(|(sum, it)| *sum += u32::from(*it));
            }
            out.extend(sum.map(|it| (it / (times * times)) as u8));
        }
    }
    out
}

/// Whoever watches sees that a frame took longer than this, in seconds.
const SLOW: f32 = 0.09;

/// Seconds until the GPU runs as fast as it does when it always has to work.
const WARM: f32 = 0.7;

/// Plays for so many seconds as the window does, and returns the milliseconds of a frame: on
/// average, of the slowest one, on the GPU alone, and on the CPU alone.
fn pace(gpu: &Gpu, studio: &mut Studio, view: &wgpu::TextureView, size: UVec2, clock: &mut f64, seconds: f32) -> Result<[f32; 4], String> {
    let (mut sent, mut frames) = (VecDeque::new(), Vec::new());
    let began = Instant::now();
    let mut last = began;
    while began.elapsed().as_secs_f32() < WARM + seconds {
        let interval = last.elapsed().as_secs_f32();
        last = Instant::now();
        *clock += f64::from(interval);
        let output = studio.frame(gpu, input(size, *clock), view, size, Some(interval));
        keep_up(gpu, &mut sent)?;
        if began.elapsed().as_secs_f32() > WARM {
            frames.push([1000.0 * interval, output.cost.gpu_ms.unwrap_or(f32::NAN), output.cost.cpu_ms]);
        }
    }
    let mean = |part: usize| {
        let them: Vec<f32> = frames.iter().map(|it| it[part]).filter(|it| it.is_finite()).collect();
        them.iter().sum::<f32>() / them.len().max(1) as f32
    };
    let slowest = frames.iter().map(|it| it[0]).fold(0.0, f32::max);
    Ok([mean(0), slowest, mean(1), mean(2)])
}

/// The picture of one scene among several.
fn of(file: &Path, part: Part) -> PathBuf {
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    file.with_file_name(format!("{stem}-{}.png", part.id()))
}

pub fn beside(file: &Path, size: UVec2, cells: &[Vec<u8>]) -> Result<(), String> {
    if cells.is_empty() {
        return Err("there was nothing to see".into());
    }
    let whole = size * uvec2(ACROSS.min(cells.len() as u32), (cells.len() as u32).div_ceil(ACROSS));
    let mut all = vec![0_u8; (whole.x * whole.y * 4) as usize];
    let (row, line) = (size.x as usize * 4, whole.x as usize * 4);
    for (index, cell) in cells.iter().enumerate() {
        let corner = (index / ACROSS as usize) * size.y as usize * line + (index % ACROSS as usize) * row;
        for (y, pixels) in cell.chunks_exact(row).enumerate() {
            all[corner + y * line..][..row].copy_from_slice(pixels);
        }
    }
    crate::headless::write_png(file, whole, &all).map_err(|error| error.to_string())
}

/// One step of the physics, and with `shows` also what the renderer has to know of it.
fn go_on(gpu: &Gpu, studio: &mut Studio, recorder: &mut Option<Recorder>, shows: bool, controls: &Controls) -> Result<(), String> {
    let Studio { playing, renderer, document, wind, .. } = studio;
    let playing = playing.as_mut().ok_or("nobody plays")?;
    *wind += STEP;
    playing.play.time = *wind;
    playing.play.update(STEP, controls);
    if let Some(recorder) = recorder {
        let sun = playing.sun(document.scene().sun);
        recorder.add(playing.play.hear(STEP, sun), STEP, Duration::ZERO)?;
    }
    playing.follow_plants(gpu, renderer, document.scene());
    if shows {
        playing.show(gpu, renderer, STEP);
    }
    Ok(())
}

pub fn input(size: UVec2, clock: f64) -> egui::RawInput {
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(size.x as f32, size.y as f32));
    let mut input = egui::RawInput { screen_rect: Some(screen), time: Some(clock), ..Default::default() };
    input.viewports.entry(ViewportId::ROOT).or_default().native_pixels_per_point = Some(1.0);
    input
}
