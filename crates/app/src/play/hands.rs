//! For trying out what the keys do in the window without sitting in front of it.
//!
//! `PLAY_HANDS="phone.png|0.5|^ 0.1, . 0.9, ) 0.1, ! 0.1, . 1"` presses these keys once Play has
//! gone on for as long as it should, makes a picture of the window every half a second, and tells
//! how long a frame has taken since the last one, one after the other and never two at once. The
//! film takes them as well: `STORY_HANDS="^ 0.1, . 1"`, from when the player has him, together
//! with `STORY_LIVE`. With `PLAY_FROM="0.4,1.4,1.6"` one sees him instead, from so many metres to the
//! east, up and south of his feet, and with six numbers and the width of the lens in radians behind them
//! from so many to his left, up and ahead of him, at a place that is given the same way. Six numbers are a
//! place that stays where it is, east, above the ground and south, and one that it looks at. With `;`
//! between them there are several views of each moment beside each other, and a single number among
//! them is the window as whoever plays sees it. `PLAY_STILL=1` leaves the views that are counted from
//! him where he stood as it began. With `--listen` what one hears meanwhile is written down as
//! well. `PLAY_RATE=20` draws only so many frames a second, so that long
//! waits are over sooner, in the film as well, `PLAY_RUSOS=5000` is what he has as it begins,
//! `PLAY_FISH=3` gives him a fishing rod and so many fish, `PLAY_ARMS=1` all weapons with the second one in his hand, `PLAY_SALE=1` the screen on which he buys them and `PLAY_SALE=ammo` its other tab, `PLAY_PUT="1113,-2369,0"` puts him down
//! there first, as for a film, and `PLAY_TIMES=1` keeps the pictures as large as the window,
//! and with a folder in the place of the file, `PLAY_HANDS="frames/|1.5|W 3"`, every frame that the
//! window draws from that second on is kept there by itself, as large as it is: for finding what
//! flickers, with `scripts/flicker.py`.
//! `PLAY_MEET=1.6` puts him so many metres in front of the closest person who stands somewhere,
//! `PLAY_MEET=-2` so far behind the closest one who walks, and `PLAY_MEET=7,0.9` so far ahead of them
//! and to their right, so that they come past him. With `PLAY_MOOD=glad` they like to talk to him,
//! with `hurry` they have no time, and with `shoved`, `seen` or `hit` they have that against him.
//! With `PLAY_ENDS=1` the pictures only begin once he dies or is arrested, and with `PLAY_ENDS=dies` he dies at once.
//! `&` holds the right mouse button, and `+` clicks the left one. `$ 0.1, =gimmeMoney 0.5, ! 0.1`
//! opens the field for cheat codes, types that into it and enters it.
//! `>` holds Tab, and with it `>:80x-20 0.2` moves the mouse by so much to the right and down.
//! `@` puts him in front of whoever waits for him at his work, or where the story wants him to go,
//! and `%` on the road before that. With `PLAY_KEEPS=1` his money, his
//! wallpaper and his pictures are kept as if somebody really played: with another HOME, please.

use std::collections::VecDeque;
use std::f32::consts::PI;
use std::path::Path;
use std::time::{Duration, Instant};

use egui::{Event, Key, Modifiers, PointerButton, pos2};
use glam::{Quat, UVec2, Vec3, uvec2, vec2};
use studio_core::{Gpu, read_texture};
use studio_play::Play;
use studio_play::arms::Arm;
use studio_play::fishing::Caught;
use studio_play::items::Thing;
use studio_play::phone::{Page, Press};
use studio_play::purse::Purse;
use studio_render::Camera;

use super::cheat::OPENS;
use super::sound::{Recorder, at_pace};
use super::story::sheet::{beside, input, shrunk};
use crate::studio::Studio;

/// The window that is drawn, how much smaller each side of it is in the picture, and how many
/// frames there are in a second.
const WINDOW: UVec2 = uvec2(1600, 1000);
const TIMES: u32 = 2;
const RATE: f32 = 60.0;
/// Nobody presses these in the game: they stand for `@`, for `%`, for Shift, for a click, for the
/// right and the left mouse button in the middle of the window, for the keys that open the field
/// for cheat codes, and for words that are typed.
const TO_WORK: Key = Key::F20;
const NEAR_WORK: Key = Key::F17;
/// `%` puts him so many metres before it.
const BEFORE: f32 = 60.0;
const SHIFT: Key = Key::F19;
const CLICK: Key = Key::F18;
const FOCUS: Key = Key::F16;
const STRIKE: Key = Key::F15;
const CHEAT: Key = Key::F14;
const WORDS: Key = Key::F13;
const MOUSE: Key = Key::F12;

/// Keys that somebody presses one after the other.
#[derive(Default)]
pub struct Hands {
    next: VecDeque<(Vec<Key>, f32)>,
    held: Vec<Key>,
    left: f32,
    /// Where the mouse clicks, in shares of the window, one after the other.
    clicks: VecDeque<[f32; 2]>,
    /// What is typed, one after the other.
    words: VecDeque<String>,
    /// How far the mouse moves, one after the other.
    moves: VecDeque<egui::Vec2>,
}

impl Hands {
    /// Letters and digits as on the keyboard, `^`, `v`, `(` and `)` for the arrows, `!` for Enter, `~` for
    /// Backspace, `_` for Space, `#` for Shift, `<` for Escape, `>` for Tab, `&` for the right mouse button,
    /// `+` for the left one and `.` for nothing at all, each time with the seconds that they are held.
    /// `*0.6x0.3` clicks there, in shares of the window, `:80x-20` after any keys moves the mouse, `$` opens the field for cheat codes, and
    /// `=gimmeMoney` types that.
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
            '>' => Some(Key::Tab),
            '&' => Some(FOCUS),
            '+' => Some(STRIKE),
            '@' => Some(TO_WORK),
            '%' => Some(NEAR_WORK),
            '#' => Some(SHIFT),
            '$' => Some(CHEAT),
            it => Key::from_name(it.encode_utf8(&mut [0; 4])),
        };
        let (mut clicks, mut words, mut moves) = (VecDeque::new(), VecDeque::new(), VecDeque::new());
        let mut part = |part: &str| {
            let (keys, seconds) = part.trim().split_once(' ')?;
            if let Some((x, y)) = keys.strip_prefix('*').and_then(|it| it.split_once('x')) {
                clicks.push_back([x.parse().ok()?, y.parse().ok()?]);
                return Some((vec![CLICK], seconds.trim().parse().ok()?));
            }
            if let Some(word) = keys.strip_prefix('=') {
                words.push_back(word.into());
                return Some((vec![WORDS], seconds.trim().parse().ok()?));
            }
            let (keys, by) = keys.split_once(':').map_or((keys, None), |(keys, by)| (keys, Some(by)));
            let mut keys = keys.chars().filter(|it| *it != '.').map(key).collect::<Option<Vec<Key>>>()?;
            if let Some(by) = by {
                let (x, y) = by.split_once('x')?;
                moves.push_back(egui::vec2(x.parse().ok()?, y.parse().ok()?));
                keys.push(MOUSE);
            }
            Some((keys, seconds.trim().parse().ok()?))
        };
        let next = script.split(',').map(&mut part).collect::<Option<_>>()?;
        Some(Self { next, clicks, words, moves, ..Self::default() })
    }

    /// What changes on the keyboard in the next so many seconds. Nothing at all once it is over.
    pub fn go_on(&mut self, seconds: f32) -> Option<Vec<Event>> {
        self.left -= seconds;
        if self.left > 0.0 {
            return Some(Vec::new());
        }
        let at = self.clicks.front().map_or(pos2(0.0, 0.0), |it| pos2(it[0] * WINDOW.x as f32, it[1] * WINDOW.y as f32));
        let event = |key, pressed| match key {
            FOCUS | STRIKE => {
                let button = if key == FOCUS { PointerButton::Secondary } else { PointerButton::Primary };
                Event::PointerButton { pos: pos2(0.5 * WINDOW.x as f32, 0.5 * WINDOW.y as f32), button, pressed, modifiers: Modifiers::NONE }
            }
            CLICK => Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE },
            CHEAT => Event::Key { key: OPENS.logical_key, physical_key: None, pressed, repeat: false, modifiers: OPENS.modifiers },
            key => Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE },
        };
        let shifted = self.held.contains(&SHIFT);
        let clicked = self.held.contains(&CLICK);
        // The wheel stays open from one part to the next one.
        let stays = self.held.contains(&Key::Tab) && self.next.front().is_some_and(|it| it.0.contains(&Key::Tab));
        let changes = |it: &Key| *it != MOUSE && !(stays && *it == Key::Tab);
        let mut events: Vec<Event> = self.held.drain(..).filter(changes).map(|it| event(it, false)).collect();
        if clicked {
            self.clicks.pop_front();
        }
        let Some((keys, lasts)) = self.next.pop_front() else { return (!events.is_empty()).then_some(events) };
        events.extend(keys.iter().filter(|it| **it == MOUSE).filter_map(|_| self.moves.pop_front()).map(Event::MouseMoved));
        if let Some([x, y]) = self.clicks.front().filter(|_| keys.contains(&CLICK)) {
            let at = pos2(x * WINDOW.x as f32, y * WINDOW.y as f32);
            events.extend([Event::PointerMoved(at), Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
        }
        events.extend(keys.iter().filter(|it| ![CLICK, WORDS].contains(*it) && changes(it)).map(|it| event(*it, true)));
        events.extend(keys.iter().filter(|it| **it == WORDS).filter_map(|_| self.words.pop_front()).map(Event::Text));
        if keys.contains(&SHIFT) != shifted {
            events.push(Event::ModifiersChanged(Modifiers { shift: !shifted, ..Modifiers::NONE }));
        }
        (self.held, self.left) = (keys, lasts);
        Some(events)
    }
}

/// Presses the keys in the window, and writes the pictures of that beside each other.
pub fn film(gpu: &Gpu, studio: &mut Studio, words: &str, recorder: &mut Option<Recorder>) -> Result<(), String> {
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
    let views: Vec<Vec<f32>> = std::env::var("PLAY_FROM").unwrap_or_default().split(';').map(super::film::numbers_of).collect();
    let rate = rate().unwrap_or(RATE);
    // A folder keeps every frame from the first picture on, as the first of the views shows it.
    let run = file.ends_with('/');
    let views = if run { &views[..1] } else { &views[..] };
    let times = if run { 1 } else { std::env::var("PLAY_TIMES").ok().and_then(|it| it.parse().ok()).unwrap_or(TIMES).max(1) };
    if run {
        std::fs::create_dir_all(file).map_err(|error| format!("{file}: {error}"))?;
    }
    let play=&mut studio.playing.as_mut().ok_or("nobody plays")?.play;
    begin(play);
    // Face to face with somebody who stands there, or beside the way of somebody who walks.
    let met = match *super::film::numbers_of(&std::env::var("PLAY_MEET").unwrap_or_default()).as_slice() {
        _ if std::env::var_os("PLAY_FILM").is_some() => None,
        [away] if away > 0.0 => Some(play.meet(away, true).ok_or("nobody stands close by")?),
        [away] => Some(play.meet(-away, false).ok_or("nobody walks close by")?),
        [ahead, aside] => Some(play.await_walker(ahead, aside).ok_or("nobody walks close by")?),
        _ => None,
    };
    if let (Some(number), Ok(how)) = (met, std::env::var("PLAY_MOOD")) {
        println!("meets {number}, who is {how}: {}", play.dispose(number, &how));
    }
    // Where he stands and which way he looks as it begins, for views that stay there.
    let stood = std::env::var_os("PLAY_STILL").map(|_| (play.feet(), play.status().heading));
    let (mut clock, mut next, mut cells, mut kept) = (0.0_f64, every, Vec::new(), 0);
    let (mut took, mut most, mut frames) = (Duration::ZERO, Duration::ZERO, 0);
    let ends = std::env::var("PLAY_ENDS").ok();
    if ends.as_deref() == Some("dies") {
        play.dies();
    }
    let mut waits = ends.is_some();
    while let Some(events) = hands.go_on(1.0 / rate) {
        clock += 1.0 / f64::from(rate);
        let playing = studio.playing.as_mut().ok_or("nobody plays any more")?;
        if waits {
            waits = playing.play.ending().is_none();
            next = clock as f32;
        }
        jump(&events, &mut playing.play);
        for event in &events {
            if let Event::MouseMoved(by) = event {
                playing.mouse_moved(vec2(by.x, by.y));
            }
        }
        let input = egui::RawInput { events, focused: true, ..input(WINDOW, clock) };
        let began = Instant::now();
        studio.frame(gpu, input, &view, WINDOW, Some(1.0 / rate));
        // Frames would pile up otherwise.
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        (took, most, frames) = (took + began.elapsed(), most.max(began.elapsed()), frames + 1);
        if let Some(recorder) = recorder {
            let sun = studio.renderer.sun(studio.document.scene());
            let playing = studio.playing.as_mut().ok_or("nobody plays any more")?;
            recorder.set_rain(playing.weather.audible());
            let pace = playing.pace();
            recorder.add(at_pace(playing.play.hear(pace / rate, sun), pace), 1.0 / rate, Duration::ZERO)?;
            playing.play.hear_music(recorder.music());
            playing.play.hear_radio(recorder.aired());
        }
        if clock as f32 >= next {
            next += if run { 0.0 } else { every };
            let each = 1000.0 * took.as_secs_f32() / frames as f32;
            let slowest = 1000.0 * std::mem::take(&mut most).as_secs_f32();
            let play = &studio.playing.as_ref().ok_or("nobody plays any more")?.play;
            println!("{kept:3}: {clock:5.2} s, {each:.0} ms a frame and {slowest:.0} at most, {}", tell(play));
            // What is said between him and somebody in the street, what the keys do to them, and
            // of whoever he was put in front of their number, where they are, which way they
            // face, how fast they go and what they are up to.
            if let Some((who, words)) = play.street_talk() {
                println!("     {who}: {words}");
            }
            if let Some(prompts) = play.prompts() {
                let offers: Vec<String> = prompts.offers.iter().map(|it| format!("{:?}{}", it.does, if it.open { "" } else { " (not now)" })).collect();
                println!("     {}: {}", prompts.kind, offers.join(", "));
            }
            let theirs = met.and_then(|number| play.tell_of_streets().into_iter().find(|it| it.starts_with(&format!("{number},"))));
            theirs.iter().for_each(|it| println!("     {it}"));
            let said: Vec<String> = play.talk_of_streets().iter().map(|(who, _, cue, _)| format!("{who} {cue}")).collect();
            if !said.is_empty() {
                println!("     aloud: {}", said.join(", "));
            }
            if play.wanted().is_some() {
                play.tell_of_police().iter().for_each(|it| println!("     {it}"));
            }
            (took, frames, kept) = (Duration::ZERO, 0, kept + 1);
            for from in views {
                let play = &studio.playing.as_ref().ok_or("nobody plays any more")?.play;
                let (feet, heading) = stood.unwrap_or((play.feet(), play.status().heading));
                let cell = match *from.as_slice() {
                    [x, y, z] => {
                        studio.view.camera = Camera { fov: 0.7, ..Camera::looking_at(feet + Vec3::new(x, y, z), feet + Vec3::Y * 1.15) };
                        studio.picture(gpu, WINDOW / times, 6)
                    }
                    [x, y, z, to_x, to_y, to_z] => {
                        let land = studio.playing.as_ref().ok_or("nobody plays any more")?.play.land();
                        let above = |x: f32, y: f32, z: f32| Vec3::new(x, y + land.ground(vec2(x, z)), z);
                        studio.view.camera = Camera { fov: 0.7, ..Camera::looking_at(above(x, y, z), above(to_x, to_y, to_z)) };
                        studio.picture(gpu, WINDOW / times, 6)
                    }
                    [x, y, z, to_x, to_y, to_z, fov] => {
                        let turn = Quat::from_rotation_y(PI - heading);
                        let own = |x: f32, y: f32, z: f32| feet + turn * Vec3::new(x, y, z);
                        studio.view.camera = Camera { fov, ..Camera::looking_at(own(x, y, z), own(to_x, to_y, to_z)) };
                        studio.picture(gpu, WINDOW / times, 12)
                    }
                    _ => shrunk(&read_texture(gpu, &target), WINDOW, times),
                };
                if run {
                    let name = Path::new(file).join(format!("{:04}.png", kept - 1));
                    crate::headless::write_png(&name, WINDOW, &cell).map_err(|error| error.to_string())?;
                } else {
                    cells.push(cell);
                }
            }
        }
    }
    if run {
        return Ok(());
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
    if let Some(fish) = std::env::var("PLAY_FISH").ok().and_then(|it| it.parse().ok()) {
        play.pocket.tackle.rod = true;
        play.pocket.tackle.catch = (0..fish).map(|kind| Caught { kind, kilos: 1.5 }).collect();
    }
    if let Some(index) = std::env::var("PLAY_ARMS").ok().and_then(|it| it.parse::<usize>().ok()) {
        play.cheat("gimmeGuns");
        play.choose(Thing::Arm(Arm::ALL[index % Arm::ALL.len()]));
    }
    if let Ok(tab) = std::env::var("PLAY_SALE") {
        play.open_sale();
        if tab == "ammo" {
            play.press_sale(Press::Up);
        }
    }
    if let [x, z, heading] = *super::film::numbers_of(&std::env::var("PLAY_PUT").unwrap_or_default()).as_slice() {
        play.put_down(vec2(x, z), heading.to_radians());
    }
}

/// One line about him, his phone and his ride.
pub fn tell(play: &Play) -> String {
    let (phone, purse) = (&play.pocket.phone, &play.pocket.purse);
    let ride = play.ride().map(|it| format!(", his ride {:?} at {:.0}, {:.0} m to go, {:.1} m/s", it.stage, it.place, it.left, it.speed));
    let why = play.tell_of_ride().and_then(|it| it.rsplit(',').nth(2).map(|it| format!(" ({it})")));
    let told: String = play.pocket.notices().iter().map(|it| format!(", {}: {} {}", it.from, it.title, it.text)).collect();
    let task = play.pocket.task().map(|it| it.0.to_owned()).or(play.surf_line().map(|it| it.0)).or(play.fishing_line().map(|it| it.0)).map(|words| format!(", {words}"));
    let way = match phone.page() {
        Page::With(goal) if phone.is_out() => play.pocket.facts().goals.get(goal).map(|it| format!(" for {:.0} m", it.metres)),
        Page::Mark if phone.is_out() => {
            Some(format!(" at {:.0}, {:?}", play.pocket.mark(), play.pocket.facts().mark))
        }
        _ => None,
    };
    let goal = play.story().and_then(|it| it.screen.goal.as_ref()).map(|(words, _)| format!(", {words}"));
    let drives = Some(play.status()).filter(|it| it.driving).map(|it| format!(" at {:.1} km/h", it.speed));
    let wanted = play.wanted().map(|it| {
        let how = if it.hides { "hidden" } else if it.seen { "seen" } else { "looked for" };
        format!(", {how} at level {} with {:.2} left", it.level, it.left)
    });
    format!(
        "he is at {:.1}{}{} in {:.1} m/s of air, {:?} in his hand, {:?} {}{}{}, he has {}{}{}{}{}{}",
        play.status().place,
        drives.unwrap_or_default(),
        wanted.unwrap_or_default(),
        play.air().length(),
        play.in_hand(),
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

    #[test]
    fn the_right_mouse_button_stays_down_from_one_part_to_the_next() {
        let mut hands = Hands::read("& 0.1, &R 0.1, . 0.1").unwrap();
        let mut down = Vec::new();
        let mut held = false;
        while let Some(events) = hands.go_on(0.05) {
            for event in events {
                if let Event::PointerButton { button: PointerButton::Secondary, pressed, .. } = event {
                    held = pressed;
                }
            }
            down.push(held);
        }
        assert_eq!(down, [true, true, true, true, false, false]);
    }
}
