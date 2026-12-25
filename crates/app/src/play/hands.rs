//! For trying out what the keys do in the window without sitting in front of it.
//!
//! `PLAY_HANDS="phone.png|0.5|^ 0.1, . 0.9, ) 0.1, ! 0.1, . 1"` presses these keys once Play has
//! gone on for as long as it should, makes a picture of the window every half a second, and tells
//! how long a frame has taken since the last one, one after the other and never two at once. The
//! film takes them as well: `STORY_HANDS="^ 0.1, . 1"`, from when the player has him, together
//! with `STORY_LIVE`. With `PLAY_FROM="0.4,1.4,1.6"` one sees him instead, from so many metres to the
//! east, up and south of his feet, and with six numbers and the width of the lens in radians behind them
//! from so many to his left, up and ahead of him, at a place that is given the same way. `PLAY_RATE=20` draws only so many frames a second, so that long
//! waits are over sooner, in the film as well, `PLAY_RUSOS=5000` is what he has as it begins, and
//! `PLAY_TIMES=1` keeps the pictures as large as the window,
//! `@` puts him in front of whoever waits for him at his work, or where the story wants him to go,
//! and `%` on the road before that. With `PLAY_KEEPS=1` his money, his
//! wallpaper and his pictures are kept as if somebody really played: with another HOME, please.

use std::collections::VecDeque;
use std::f32::consts::PI;
use std::path::Path;
use std::time::{Duration, Instant};

use egui::{Event, Key, Modifiers, PointerButton, pos2};
use glam::{Quat, UVec2, Vec3, uvec2};
use studio_core::{Gpu, read_texture};
use studio_play::Play;
use studio_play::phone::Page;
use studio_play::purse::Purse;
use studio_render::Camera;

use super::story::sheet::{beside, input, shrunk};
use crate::studio::Studio;

/// The window that is drawn, how much smaller each side of it is in the picture, and how many
/// frames there are in a second.
const WINDOW: UVec2 = uvec2(1600, 1000);
const TIMES: u32 = 2;
const RATE: f32 = 60.0;
/// Nobody presses these in the game: they stand for `@`, for `%`, for Shift, and for a click.
const TO_WORK: Key = Key::F20;
const NEAR_WORK: Key = Key::F17;
/// `%` puts him so many metres before it.
const BEFORE: f32 = 60.0;
const SHIFT: Key = Key::F19;
const CLICK: Key = Key::F18;

/// Keys that somebody presses one after the other.
#[derive(Default)]
pub struct Hands {
    next: VecDeque<(Vec<Key>, f32)>,
    held: Vec<Key>,
    left: f32,
    /// Where the mouse clicks, in shares of the window, one after the other.
    clicks: VecDeque<[f32; 2]>,
}

impl Hands {
    /// Letters and digits as on the keyboard, `^`, `v`, `(` and `)` for the arrows, `!` for Enter, `~` for
    /// Backspace, `_` for Space, `#` for Shift, `<` for Escape and `.` for nothing at all, each time
    /// with the seconds that they are held. `*0.6x0.3` clicks there, in shares of the window.
    pub fn read(script: &str) -> Option<Self> {
        let key = |it: char| match it {
            '^' => Some(Key::ArrowUp),
            'v' => Some(Key::ArrowDown),
            '(' => Some(Key::ArrowLeft),
            ')' => Some(Key::ArrowRight),
            '!' => Some(Key::Enter),
            '~' => Some(Key::Backspace),
            '_' => Some(Key::Space),
            '<' => Some(Key::Escape),
            '@' => Some(TO_WORK),
            '%' => Some(NEAR_WORK),
            '#' => Some(SHIFT),
            it => Key::from_name(it.encode_utf8(&mut [0; 4])),
        };
        let mut clicks = VecDeque::new();
        let mut part = |part: &str| {
            let (keys, seconds) = part.trim().split_once(' ')?;
            if let Some((x, y)) = keys.strip_prefix('*').and_then(|it| it.split_once('x')) {
                clicks.push_back([x.parse().ok()?, y.parse().ok()?]);
                return Some((vec![CLICK], seconds.trim().parse().ok()?));
            }
            let keys = keys.chars().filter(|it| *it != '.').map(key).collect::<Option<Vec<Key>>>()?;
            Some((keys, seconds.trim().parse().ok()?))
        };
        let next = script.split(',').map(&mut part).collect::<Option<_>>()?;
        Some(Self { next, clicks, ..Self::default() })
    }

    /// What changes on the keyboard in the next so many seconds. Nothing at all once it is over.
    pub fn go_on(&mut self, seconds: f32) -> Option<Vec<Event>> {
        self.left -= seconds;
        if self.left > 0.0 {
            return Some(Vec::new());
        }
        let at = self.clicks.front().map_or(pos2(0.0, 0.0), |it| pos2(it[0] * WINDOW.x as f32, it[1] * WINDOW.y as f32));
        let event = |key, pressed| match key {
            CLICK => Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE },
            key => Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE },
        };
        let shifted = self.held.contains(&SHIFT);
        let clicked = self.held.contains(&CLICK);
        let mut events: Vec<Event> = self.held.drain(..).map(|it| event(it, false)).collect();
        if clicked {
            self.clicks.pop_front();
        }
        let Some((keys, lasts)) = self.next.pop_front() else { return (!events.is_empty()).then_some(events) };
        if let Some([x, y]) = self.clicks.front().filter(|_| keys.contains(&CLICK)) {
            let at = pos2(x * WINDOW.x as f32, y * WINDOW.y as f32);
            events.extend([Event::PointerMoved(at), Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
        }
        events.extend(keys.iter().filter(|it| **it != CLICK).map(|it| event(*it, true)));
        if keys.contains(&SHIFT) != shifted {
            events.push(Event::ModifiersChanged(Modifiers { shift: !shifted, ..Modifiers::NONE }));
        }
        (self.held, self.left) = (keys, lasts);
        Some(events)
    }
}

/// Presses the keys in the window, and writes the pictures of that beside each other.
pub fn film(gpu: &Gpu, studio: &mut Studio, words: &str) -> Result<(), String> {
    let [file, every, script] = *words.splitn(3, '|').collect::<Vec<_>>().as_slice() else {
        return Err("PLAY_HANDS needs a file, seconds and keys".into());
    };
    let every: f32 = every.trim().parse().map_err(|_| "PLAY_HANDS needs the seconds between two pictures")?;
    let mut hands = Hands::read(script).ok_or("PLAY_HANDS needs keys with seconds, such as \"^ 0.1, . 1\"")?;
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("window"),
        size: wgpu::Extent3d { width: WINDOW.x, height: WINDOW.y, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let from = super::film::numbers_of(&std::env::var("PLAY_FROM").unwrap_or_default());
    let rate = rate().unwrap_or(RATE);
    let times = std::env::var("PLAY_TIMES").ok().and_then(|it| it.parse().ok()).unwrap_or(TIMES).max(1);
    begin(&mut studio.playing.as_mut().ok_or("nobody plays")?.play);
    let (mut clock, mut next, mut cells) = (0.0_f64, every, Vec::new());
    let (mut took, mut most, mut frames) = (Duration::ZERO, Duration::ZERO, 0);
    while let Some(events) = hands.go_on(1.0 / rate) {
        clock += 1.0 / f64::from(rate);
        jump(&events, &mut studio.playing.as_mut().ok_or("nobody plays any more")?.play);
        let input = egui::RawInput { events, focused: true, ..input(WINDOW, clock) };
        let began = Instant::now();
        studio.frame(gpu, input, &view, WINDOW, Some(1.0 / rate));
        // Frames would pile up otherwise.
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        (took, most, frames) = (took + began.elapsed(), most.max(began.elapsed()), frames + 1);
        if clock as f32 >= next {
            next += every;
            let feet = studio.playing.as_ref().ok_or("nobody plays any more")?.play.feet();
            cells.push(match *from.as_slice() {
                [x, y, z] => {
                    studio.view.camera = Camera { fov: 0.7, ..Camera::looking_at(feet + Vec3::new(x, y, z), feet + Vec3::Y * 1.15) };
                    studio.picture(gpu, WINDOW / times, 6)
                }
                [x, y, z, to_x, to_y, to_z, fov] => {
                    let turn = Quat::from_rotation_y(PI - studio.playing.as_ref().ok_or("nobody plays any more")?.play.status().heading);
                    let own = |x: f32, y: f32, z: f32| feet + turn * Vec3::new(x, y, z);
                    studio.view.camera = Camera { fov, ..Camera::looking_at(own(x, y, z), own(to_x, to_y, to_z)) };
                    studio.picture(gpu, WINDOW / times, 12)
                }
                _ => shrunk(&read_texture(gpu, &target), WINDOW, times),
            });
            let each = 1000.0 * took.as_secs_f32() / frames as f32;
            let slowest = 1000.0 * std::mem::take(&mut most).as_secs_f32();
            println!("{:3}: {clock:5.2} s, {each:.0} ms a frame and {slowest:.0} at most, {}", cells.len() - 1, tell(&studio.playing.as_ref().ok_or("nobody plays any more")?.play));
            (took, frames) = (Duration::ZERO, 0);
        }
    }
    beside(Path::new(file), WINDOW / times, &cells)
}

/// Puts him where he has to go, if these keys say so.
pub fn jump(events: &[Event], play: &mut Play) {
    let pressed = |wanted: Key| events.iter().any(|it| matches!(it, Event::Key { key, pressed: true, .. } if *key == wanted));
    for (key, before) in [(TO_WORK, 0.0), (NEAR_WORK, BEFORE)] {
        if pressed(key) {
            println!("     {}", if play.jump_to_work(before) { "he is where he has to go" } else { "he has nothing to do" });
        }
    }
}

/// How many frames there are in a second, if that does not depend on how long they take.
pub fn rate() -> Option<f32> {
    std::env::var("PLAY_RATE").ok()?.parse().ok().filter(|it| *it > 0.0)
}

/// What he has as it begins.
pub fn begin(play: &mut Play) {
    if let Some(rusos) = std::env::var("PLAY_RUSOS").ok().and_then(|it| it.parse().ok()) {
        play.pocket.purse = Purse::with(rusos);
    }
}

/// One line about him, his phone and his ride.
pub fn tell(play: &Play) -> String {
    let (phone, purse) = (&play.pocket.phone, &play.pocket.purse);
    let ride = play.ride().map(|it| format!(", his ride {:?} at {:.0}, {:.0} m to go, {:.1} m/s", it.stage, it.place, it.left, it.speed));
    let why = play.tell_of_ride().and_then(|it| it.rsplit(',').nth(2).map(|it| format!(" ({it})")));
    let told: String = play.pocket.notices().iter().map(|it| format!(", {}: {} {}", it.from, it.title, it.text)).collect();
    let task = play.pocket.task().map(|(words, _)| format!(", {words}"));
    let way = match phone.page() {
        Page::With(goal) if phone.is_out() => play.pocket.facts().goals.get(goal).map(|it| format!(" for {:.0} m", it.metres)),
        Page::Mark if phone.is_out() => {
            Some(format!(" at {:.0}, {:?}", play.pocket.mark(), play.pocket.facts().mark))
        }
        _ => None,
    };
    let goal = play.story().and_then(|it| it.screen.goal.as_ref()).map(|(words, _)| format!(", {words}"));
    format!(
        "he is at {:.1}, {:?} {}{}{}, he has {}{}{}{}{}{}",
        play.status().place,
        phone.page(),
        phone.cursor,
        way.unwrap_or_default(),
        if phone.is_out() { "" } else { " (away)" },
        purse.rusos(),
        ride.unwrap_or_default(),
        why.unwrap_or_default(),
        told,
        task.unwrap_or_default(),
        goal.unwrap_or_default()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_pressed_and_let_go() {
        let mut hands = Hands::read("^ 0.1, . 0.2, W1 0.1").unwrap();
        let mut seen = Vec::new();
        for frame in 0.. {
            let Some(events) = hands.go_on(0.05) else { break };
            seen.extend(events.into_iter().map(|it| match it {
                Event::Key { key, pressed, .. } => (frame, key, pressed),
                _ => unreachable!(),
            }));
        }
        let down: Vec<_> = seen.iter().filter(|it| it.2).map(|it| it.1).collect();
        assert_eq!(down, [Key::ArrowUp, Key::W, Key::Num1]);
        assert_eq!(seen.iter().filter(|it| !it.2).count(), 3, "all of them are let go again: {seen:?}");
        assert!(Hands::read("^").is_none() && Hands::read("ü 1").is_none());
    }
}
