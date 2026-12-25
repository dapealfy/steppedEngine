//! Play mode: the island as a game, inside the editor. ▶ Play hides the
//! interface and hands the camera to a person on the ground where the camera
//! looks; Esc goes back to editing, with the camera where it was. Playing
//! changes nothing in the scene, so there is nothing to undo.

pub mod banner;
mod display;
mod film;
mod hands;
mod minimap;
pub mod pace;
pub mod phone;
mod pocket;
mod pamer;
mod purse;
mod sound;
pub mod story;
mod weather;

use std::sync::Arc;
use std::time::Instant;

use egui::{Color32, FontId, Key, Rect, Ui};
use gilrs::{Axis, Button, EventType, Gilrs};
use glam::{UVec2, Vec2, vec2};
use studio_assets::{library_folder, voices};
use studio_core::{Gpu, Network, Scene, Sun};
use glam::{Quat, Vec3};
use studio_core::{Group, find_built_in};
use studio_play::phone::{Page, Press, Wish};
use studio_play::story::Part;
use studio_play::{Controls, Land, Obstacle, PLANTS_REACH, Play, RATE, Route, STEP, Start, Status};
use studio_render::{Camera, Dip, Form, Gathering, Instance, Lens, Mover, Renderer, Settled, Spray, Stir};

use crate::cli::Rehearsal;
use crate::ground::Ground;
use crate::studio::Studio;

/// Radians the view turns for each unit that the mouse moves.
const MOUSE: f32 = 0.0022;
/// Radians a second that the right stick turns the view at full tilt.
const STICK_TURN: f32 = 2.8;
/// Closer to the middle than this, a stick counts as let go.
const DEAD: f32 = 0.15;

pub struct Playing {
    pub play: Play,
    map: minimap::Minimap,
    weather: weather::Weather,
    /// The camera of the editor, to go back to.
    pub camera: Camera,
    gamepads: Option<Gilrs>,
    /// How far the mouse has moved since the last frame.
    mouse: Vec2,
    /// Trees and rocks that the GPU grows around the player, and where.
    gathering: Option<(Vec2, Gathering)>,
    /// Without them Play is silent, as for pictures and tests.
    pub sound: Option<sound::Loudspeakers>,
    /// What was done to the volume, and for how many seconds that is still shown.
    note: (String, f32),
    /// What the story shows on the screen, and which part of it was reached last.
    pub display: story::Display,
    reached: Option<Part>,
    /// What he still has when he comes back another day. Nothing of it is kept for pictures and
    /// tests.
    savings: Option<pocket::Savings>,
    /// The pictures that he has taken with his phone, and whether he takes one right now.
    album: Option<pocket::Album>,
    shoots: bool,
}

impl Playing {
    pub fn new(land: Land, camera: Camera, start: Start) -> Self {
        Self {
            play: Play::new(land, start),
            map: minimap::Minimap::default(),
            weather: weather::Weather::new(),
            camera,
            // Without gamepads, keys and the mouse still work.
            gamepads: Gilrs::new().ok(),
            mouse: Vec2::ZERO,
            gathering: None,
            sound: None,
            note: (String::new(), 0.0),
            display: story::Display::default(),
            reached: None,
            savings: None,
            album: None,
            shoots: false,
        }
    }

    /// Fills his pockets: with what he had when he was here last, or has at that part of the
    /// story. Unless somebody really plays, nothing of it is kept.
    pub fn pack(&mut self, ctx: &egui::Context, scene: &Scene, part: Option<Part>, keeps: bool) {
        let keeps = keeps || std::env::var_os("PLAY_KEEPS").is_some();
        pocket::prepare(&mut self.play, scene);
        self.album = Some(pocket::Album::open(ctx, &mut self.display.handset, keeps));
        self.display.handset.pamer = pamer::Pamer::open(ctx, &mut self.play.pocket, keeps);
        let owes = self.play.story().map_or(0, |it| it.owes());
        self.savings = keeps.then(|| pocket::Savings::open(&mut self.play.pocket, part, story::reached(), owes));
        self.play.pocket.set_photos(self.display.handset.photos.len());
    }

    /// Keeps the picture that is on the screen if he has just pressed the shutter.
    pub fn shoot(&mut self, ctx: &egui::Context, gpu: &Gpu, renderer: &Renderer, shown: UVec2) {
        let shoots = std::mem::take(&mut self.shoots);
        if let Some(album) = self.album.as_mut().filter(|_| shoots) {
            album.take(ctx, gpu, renderer, shown, &mut self.display.handset);
            self.play.pocket.set_photos(self.display.handset.photos.len());
        }
    }

    /// Where the sun stands: the story has its own.
    pub fn sun(&self, scene: Sun) -> Sun {
        self.play.story().and_then(|it| it.screen.sun).unwrap_or(scene)
    }

    /// Keys that only the story needs, and the shape of the window. `seconds` have passed.
    fn follow_story(&mut self, ctx: &egui::Context) {
        for (key, bike) in [(Key::Num1, true), (Key::Num2, false)] {
            if ctx.input(|input| input.key_pressed(key)) {
                self.play.rides(bike);
            }
        }
        let Some(story) = self.play.story_mut() else { return };
        let screen = ctx.content_rect();
        story.shape = screen.width() / screen.height().max(1.0);
        let part = story.part;
        if self.sound.is_some() && self.reached != Some(part) {
            self.reached = Some(part);
            story::reach(part);
        }
    }

    /// Lets it be heard as well.
    pub fn open_sound(&mut self) -> Result<(), String> {
        self.sound = Some(sound::Loudspeakers::open()?);
        Ok(())
    }

    /// Hands the trees and rocks around the player to the physics, once the GPU
    /// has grown them, and asks for them anew as the player moves on.
    pub fn follow_plants(&mut self, gpu: &Gpu, renderer: &Renderer, scene: &Scene) {
        let rice = renderer.rice();
        self.map.set_rice(rice.clone());
        self.play.set_rice(rice);
        if let Some(story) = self.play.story_mut() {
            story.builds = renderer.is_building();
        }
        if let Some((place, gathering)) = &self.gathering {
            if let Some(found) = renderer.gathered_plants(gpu, gathering) {
                let obstacles: Vec<Obstacle> = found.iter().filter_map(|(it, form)| obstacle(it, form)).collect();
                self.play.set_plants(*place, &obstacles);
                self.gathering = None;
            }
            return;
        }
        if let Some(place) = self.play.plants_wanted() {
            self.gathering = renderer
                .gather_plants(gpu, scene, place, PLANTS_REACH)
                .map(|it| (place, it));
            if self.gathering.is_none() {
                // Nothing grows there that one could bump into.
                self.play.set_plants(place, &[]);
            }
        }
    }

    pub fn mouse_moved(&mut self, delta: Vec2) {
        if !self.map.expanded {
            self.mouse += delta;
        }
    }

    /// Moves Play on by `seconds`, until a time at which the renderer draws the
    /// sea. Returns true when the player wants to go back to editing.
    pub fn update(&mut self, ctx: &egui::Context, seconds: f32, time: f32, sun: Sun) -> bool {
        let out = self.play.pocket.phone.is_out();
        let writing = out && matches!(self.play.pocket.phone.page(), Page::Write(_));
        if writing {
            ctx.input(|input| {
                let draft = &mut self.play.pocket.phone.draft;
                for event in &input.events {
                    match event {
                        egui::Event::Text(words) | egui::Event::Paste(words) => {
                            let room = 48usize.saturating_sub(draft.chars().count());
                            draft.extend(words.chars().filter(|c| !c.is_control()).take(room));
                        }
                        egui::Event::Key { key: Key::Backspace, pressed: true, .. } => { draft.pop(); }
                        _ => {}
                    }
                }
            });
        }
        // RydeGo has opened the large map, for him to put his mark on it.
        let picks = out && self.play.pocket.phone.page() == Page::Mark;
        let (mut controls, mut leave, mut presses, mut pulls, mut steers) = ctx.input(|input| {
            let looks = !writing && begins(input, Key::M);
            if looks && !picks {
                self.map.toggle();
                self.mouse = Vec2::ZERO;
            }
            let axis = |plus, minus| f32::from(input.key_down(plus)) - f32::from(input.key_down(minus));
            let controls = Controls {
                go: vec2(axis(Key::D, Key::A), axis(Key::W, Key::S)),
                run: input.modifiers.shift,
                space: input.key_down(Key::Space),
                jump: input.key_pressed(Key::Space),
                enter: input.key_pressed(Key::F),
                new_car: input.key_pressed(Key::T),
                ..Controls::default()
            };
            // He walks on and drives on while the phone is out: it has keys of its own.
            let mut presses = if out { on_phone(input) } else { Vec::new() };
            if writing {
                presses.retain(|it| *it == Press::Choose || *it == Press::Back && begins(input, Key::Escape));
            }
            presses.extend((looks && picks).then_some(Press::Back));
            let pulls = begins(input, Key::ArrowDown) || input.key_down(Key::ArrowDown);
            let steers = vec2(axis(Key::ArrowRight, Key::ArrowLeft), axis(Key::ArrowDown, Key::ArrowUp));
            (if writing { Controls::default() } else { controls }, !out && input.key_pressed(Key::Escape), presses, pulls, steers)
        });
        let mut takes = !out && ctx.input(|input| begins(input, Key::ArrowUp));
        // Without his phone in his hand he looks into his purse with it.
        let mut counts = !out && ctx.input(|input| begins(input, Key::ArrowDown));
        // What has come up by itself can be answered without the phone.
        let mut answers = ctx.input(|input| {
            let said = |key, yes| (!out && !self.map.expanded && begins(input, key)).then_some(yes);
            said(Key::Enter, true).or(said(Key::Backspace, false))
        });
        // Moving the mouse up looks up.
        controls.look = vec2(self.mouse.x, -self.mouse.y) * MOUSE;
        self.mouse = Vec2::ZERO;
        if let Some(gamepads) = &mut self.gamepads {
            let pressed = gamepad(gamepads, &mut controls, seconds, out);
            leave |= pressed.leave;
            pulls |= pressed.pulls;
            steers += pressed.steers;
            let asked = !out && self.play.pocket.notices().iter().any(|it| it.asks);
            match pressed.pad {
                Some(press) if out => presses.push(press),
                Some(press @ (Press::Left | Press::Right)) if asked => answers = Some(press == Press::Right),
                Some(Press::Up) => takes = true,
                Some(Press::Down) => counts = true,
                Some(Press::Left) => self.play.rides(true),
                Some(Press::Right) => self.play.rides(false),
                _ => {}
            }
        }
        if counts && !self.map.expanded {
            self.display.balance.ask();
        }
        presses.extend(self.play.pocket.phone.pull(pulls, seconds));
        if let Some(yes) = answers {
            self.play.answer(yes);
        }
        if picks {
            let (place, press) = self.map.picked();
            place.into_iter().for_each(|it| self.play.pocket.put_mark(it));
            presses.extend(press);
            let metres = self.map.span(self.play.land().heights.size());
            self.play.pocket.steer(steers, metres, seconds);
        }
        if controls.enter || self.map.expanded && !picks {
            self.play.pocket.phone.put_away();
        } else if takes {
            self.play.toggle_phone();
        } else {
            for press in presses {
                self.display.handset.tap(press);
                match self.play.press_phone(press) {
                    Some(Wish::Photo) => self.shoots = true,
                    Some(wish @ (Wish::Like(_) | Wish::Send(..))) => {
                        if let Some(album) = &self.album {
                            self.display.handset.pamer.act(ctx, &mut self.play.pocket, album, wish);
                        }
                    }
                    _ => {}
                }
            }
        }
        let phone = &self.play.pocket.phone;
        self.map.pick(phone.is_out() && phone.page() == Page::Mark);
        if self.map.expanded {
            controls.look = Vec2::ZERO;
        }
        if !writing && ctx.input(|i| i.key_pressed(Key::B)) {
            self.note = (self.weather.cycle(), 2.5);
        }
        self.advance_weather(seconds);
        self.play.time = time;
        if !writing { self.follow_story(ctx); }
        self.display.handset.pamer.tick(&mut self.play.pocket, seconds);
        self.play.update(seconds, &controls);
        if let Some(savings) = &mut self.savings {
            savings.go_on(&self.play.pocket, seconds);
        }
        self.note.1 -= seconds;
        if let Some(sound) = &mut self.sound {
            let pressed = |key| !writing && ctx.input(|input| input.key_pressed(key));
            let louder = f32::from(pressed(Key::Equals) || pressed(Key::Plus)) - f32::from(pressed(Key::Minus));
            if !self.map.expanded && louder != 0.0 {
                self.note = (sound.louder(0.1 * louder), 2.0);
            }
            if pressed(Key::N) {
                self.note = (sound.mute(), 2.0);
            }
            let sun = self.play.story().and_then(|it| it.screen.sun).unwrap_or(sun);
            sound.play(&self.play.hear(seconds, sun), self.weather.audible());
            self.play.hear_music(sound.music());
        }
        leave
    }

    fn advance_weather(&mut self, seconds: f32) {
        // The sun of the story shines.
        if self.play.story().is_some_and(|it| !it.has_weather()) {
            self.weather.clear_up();
        }
        let pace = self.play.story().and_then(|it| it.pace()).unwrap_or(weather::PACE);
        self.weather.advance(seconds, self.weather.rain > 0.0 && self.play.sheltered(), pace);
        self.play.set_wetness(self.weather.wet);
    }

    /// The camera that Play looks through.
    pub fn camera(&self) -> Camera {
        let view = self.play.view();
        Camera {
            eye: view.eye,
            heading: view.heading,
            pitch: view.pitch,
            distance: Camera::MIN_DISTANCE,
            fov: view.fov,
        }
    }

    /// The light of the story, and what its camera does: before anything else is drawn, so
    /// that a cut can keep the picture before it.
    fn show_story(&mut self, gpu: &Gpu, renderer: &mut Renderer) {
        renderer.set_lamps(&self.play.lamps());
        if std::mem::take(&mut self.play.cuts) {
            // Through the camera of his phone, or no longer.
            renderer.cut(gpu, false);
        }
        let portrait = self.play.portrait();
        let lens = |it: Option<(f32, f32)>| it.map(|(focus, blur)| Lens { focus, blur });
        let Some(story) = self.play.story_mut() else {
            renderer.set_lens(lens(portrait));
            return;
        };
        renderer.set_merak(story.share("tail"));
        renderer.set_merak_kitchen(story.share("kitchen").unwrap_or(0.0));
        let screen = &mut story.screen;
        renderer.set_sun(screen.sun);
        renderer.set_lens(lens(portrait.or(screen.sharp.map(|it| (it.metres, it.blur)))));
        renderer.set_exposure(screen.stops);
        renderer.set_filter(screen.clear);
        if std::mem::take(&mut screen.cut) {
            renderer.cut(gpu, screen.dissolve > 0.0);
        }
        renderer.set_fade(screen.dissolve);
    }

    /// Hands the person and the cars to the renderer, built for this frame, and
    /// what they do to the water, `seconds` after the frame before.
    pub fn show(&mut self, gpu: &Gpu, renderer: &mut Renderer, seconds: f32) {
        renderer.set_weather(self.weather.cover, self.weather.rain, self.weather.wet, self.weather.exposed());
        self.show_story(gpu, renderer);
        if !self.play.has_body()
            && let Some((model, rig)) = renderer.rigs().into_iter().enumerate().next()
        {
            self.play.embody(model, rig);
            self.play.outfits = renderer.rigs().len();
        }
        if !self.play.is_populated() {
            self.play.populate(renderer.looks());
            // Without their voices only their lips move.
            self.play.let_speak(voices::index(&library_folder().join(voices::FILE)).unwrap_or_default());
        }
        renderer.set_crowd(self.play.passers());
        renderer.set_beat(self.play.beat());
        let mut shown = self.play.shown();
        display::put(&mut shown.mesh, &self.play, seconds);
        let movers: Vec<Mover> = (shown.movers.iter())
            .map(|it| Mover { now: it.now, before: it.before, low: it.low, high: it.high })
            .collect();
        renderer.set_movers(gpu, &shown.mesh, &movers);
        renderer.set_cars(gpu, &shown.cars);
        renderer.set_people(&shown.people);
        let wet = shown.wet;
        let bodies: Vec<Dip> = (wet.dips.iter())
            .map(|it| Dip {
                key: it.key,
                middle: it.middle,
                way: it.way,
                half: it.half,
                depth: it.depth,
                lean: it.lean,
                most: it.most,
                churns: it.churns,
            })
            .collect();
        let stir = Stir { around: wet.around, bed: wet.bed, current: wet.current, bodies: &bodies, seconds };
        renderer.stir_water(gpu, &stir);
        let sprays: Vec<Spray> = (wet.sprays.iter())
            .map(|it| Spray {
                place: it.place,
                velocity: it.velocity,
                size: it.size,
                lasts: it.lasts,
                level: it.level,
                fine: it.fine,
                stuff: it.stuff as u8,
            })
            .collect();
        renderer.splash(gpu, self.play.time, &sprays);
    }

    /// Once a test drive is over: what happened on it, and what physics cost.
    pub fn arrived(&self) -> Option<String> {
        let pilot = self.play.autopilot.as_ref().filter(|it| it.trip.finished)?;
        let timing = self.play.timing;
        Some(format!(
            "{}\nphysics {:.2} ms a step on average, {:.2} ms at most, over {} steps; {} colliders at the end",
            pilot.trip.report(),
            timing.average(),
            timing.most,
            timing.steps,
            self.play.colliders(),
        ))
    }

    pub fn map_expanded(&self) -> bool {
        self.map.expanded
    }

    pub fn status(&self) -> (Status, Option<String>) {
        let road = self.play.autopilot.as_ref().map(|it| it.trip.road.clone());
        (self.play.status(), road)
    }
}

/// Buttons that are not for walking or driving.
#[derive(Default)]
struct Pressed {
    /// Back to editing.
    leave: bool,
    /// What it would do on the phone: takes it out, orders a scooter or a car, or chooses on it.
    pad: Option<Press>,
    /// What the down arrow does on the keyboard, for as long as it is held.
    pulls: bool,
    /// Where it moves a map, east and south.
    steers: Vec2,
}

/// A key goes down, and is not just still held.
fn begins(input: &egui::InputState, own: Key) -> bool {
    input.events.iter().any(|it| matches!(it, egui::Event::Key { key, pressed: true, repeat: false, .. } if *key == own))
}

/// What the keys do on the phone while it is out: only those that nobody walks or drives with. The
/// down arrow is not among them, as it does something else when it is held.
fn on_phone(input: &egui::InputState) -> Vec<Press> {
    let press = |event: &egui::Event| match *event {
        // One step each time, however long it is held.
        egui::Event::Key { key, pressed: true, repeat: false, .. } => match key {
            Key::ArrowUp => Some(Press::Up),
            Key::ArrowLeft => Some(Press::Left),
            Key::ArrowRight => Some(Press::Right),
            Key::Enter => Some(Press::Choose),
            Key::Backspace | Key::Escape => Some(Press::Back),
            _ => None,
        },
        _ => None,
    };
    input.events.iter().filter_map(press).collect()
}

/// What the player has to do now, in one line: his work, or else what the story wants.
fn task(play: &Play) -> Option<&str> {
    play.pocket.task().map(|it| it.0).or_else(|| play.story()?.goal())
}

/// Sticks for walking, steering and looking, triggers for the pedals. Two of its buttons are for the
/// phone while that is `out`.
fn gamepad(gamepads: &mut Gilrs, controls: &mut Controls, seconds: f32, out: bool) -> Pressed {
    let mut pressed = Pressed::default();
    while let Some(event) = gamepads.next_event() {
        if let EventType::ButtonPressed(button, _) = event.event {
            match button {
                Button::South => {
                    controls.jump |= !out;
                    pressed.pad = Some(Press::Choose);
                }
                Button::East => pressed.pad = Some(Press::Back),
                Button::North => controls.enter = true,
                Button::West => controls.new_car = true,
                Button::Start | Button::Select => pressed.leave = true,
                Button::DPadUp => pressed.pad = Some(Press::Up),
                Button::DPadDown => (pressed.pulls, pressed.pad) = (true, (!out).then_some(Press::Down)),
                Button::DPadLeft => pressed.pad = Some(Press::Left),
                Button::DPadRight => pressed.pad = Some(Press::Right),
                _ => {}
            }
        }
    }
    let Some((_, pad)) = gamepads.gamepads().next() else { return pressed };
    let stick = |axis| {
        let value = pad.value(axis);
        if value.abs() < DEAD { 0.0 } else { value }
    };
    let left = vec2(stick(Axis::LeftStickX), stick(Axis::LeftStickY));
    if left != Vec2::ZERO {
        controls.go = left;
        controls.stick = true;
    }
    let right = vec2(stick(Axis::RightStickX), stick(Axis::RightStickY));
    controls.look += right * STICK_TURN * seconds;
    let trigger = |button| pad.button_data(button).map_or(0.0, |it| it.value());
    controls.throttle = controls.throttle.max(trigger(Button::RightTrigger2));
    controls.brake = controls.brake.max(trigger(Button::LeftTrigger2));
    controls.run |= pad.is_pressed(Button::LeftThumb) || !out && pad.is_pressed(Button::East);
    controls.space |= pad.is_pressed(Button::RightTrigger) || !out && pad.is_pressed(Button::South);
    pressed.pulls |= pad.is_pressed(Button::DPadDown);
    let way = |plus, minus| f32::from(pad.is_pressed(plus)) - f32::from(pad.is_pressed(minus));
    pressed.steers = vec2(way(Button::DPadRight, Button::DPadLeft), way(Button::DPadDown, Button::DPadUp));
    pressed
}

/// What Play needs to know of the world, as the editor has it now.
pub fn land(scene: &Scene, ground: &Ground, settled: Arc<Settled>) -> Land {
    // With the paths between houses, as they are drawn, once the towns are there.
    let roads = if settled.roads.ways.is_empty() {
        ground.network().clone()
    } else {
        settled.roads.clone()
    };
    Land {
        heights: Arc::new(ground.heights().clone()),
        roads,
        settled,
        sea: scene.sea,
        pools: ground.pools().to_vec(),
        swell: studio_render::swell(),
    }
}

/// The roads of these names, one after the other: a route for the autopilot.
/// Each name may stand for several roads, which are taken in their order.
pub fn route(scene: &Scene, roads: &Network, names: &[String]) -> Result<Route, String> {
    let mut ways = Vec::new();
    for name in names.iter().flat_map(|it| it.split(',')).map(str::trim) {
        let ids: Vec<_> = scene.roads.iter().filter(|it| it.name == name).map(|it| it.id).collect();
        if ids.is_empty() {
            return Err(format!("there is no road called {name}"));
        }
        let found = roads.ways.iter().enumerate().filter(|(_, it)| ids.contains(&it.id));
        ways.extend(found.map(|(index, _)| index));
    }
    if ways.is_empty() {
        return Err("no road to drive".into());
    }
    Ok(Route::through(roads, &ways))
}

/// The full screen stays available for the scene underneath the HUD.
pub fn overlay(ui: &mut Ui, playing: &mut Playing, scene: &Scene) -> Rect {
    let whole = ui.max_rect();
    let (status, test) = playing.status();
    let seconds = ui.input(|input| input.stable_dt).min(0.1);
    let hours = playing.play.story().and_then(|it| it.screen.hour);
    let moment = pocket::moment(scene, status.place, playing.sun(scene.sun), hours, &playing.weather);
    let shows_map = phone::Handset::needs_map(&playing.play.pocket.phone);
    let atlas = shows_map.then(|| playing.map.atlas(ui.ctx(), scene, &playing.play));
    playing.display.draw(ui, &playing.play, atlas, &moment, seconds);
    if let Some(story) = playing.play.story().filter(|it| it.leads()) {
        playing.display.tell(ui, &playing.play, whole.bottom(), seconds);
        return story::picture(whole, &story.screen);
    }
    // All of this comes together with the picture.
    let dark = playing.play.story().map_or(0.0, |it| it.screen.dark).max(playing.play.pocket.dark);
    ui.set_opacity(1.0 - dark);
    let phone = &playing.play.pocket.phone;
    // Until it is nearly gone nothing else has room in its corner.
    let (out, films) = (phone.is_out() || phone.up() > 0.35, phone.films());
    let expanded = playing.map_expanded();
    let heading = playing.play.view().heading;
    // The camera of the phone fills the screen.
    let asked = playing.display.balance.asked();
    let right = if films { whole.left() } else { playing.map.draw(ui, scene, &playing.play, status, heading, asked) };
    if !expanded {
        playing.display.map = right;
    }
    if expanded {
        // Its own buttons are in that corner.
        playing.display.tell(ui, &playing.play, whole.bottom() - 56.0, seconds);
        if let Some(goal) = task(&playing.play) {
            let painter = ui.painter();
            let galley = painter.layout_no_wrap(goal.into(), FontId::proportional(15.0), Color32::WHITE);
            let at = whole.center_top() + egui::vec2(-0.5 * galley.size().x, 22.0);
            painter.rect_filled(Rect::from_min_size(at, galley.size()).expand2(egui::vec2(14.0, 7.0)), 8.0, Color32::from_black_alpha(190));
            painter.galley(at, galley, Color32::WHITE);
        }
        return whole;
    }
    // Which keys there are says the button that begins Play, and nothing here.
    let mut lines: Vec<String> = if status.loading {
        vec!["Making the surroundings…".into()]
    } else if let Some(road) = test {
        vec![format!("Test drive on {road}   {:.0} km/h", status.speed), "Esc stops it".into()]
    } else {
        Vec::new()
    };
    if playing.note.1 > 0.0 {
        lines = vec![playing.note.0.clone()];
    }
    let painter = ui.painter();
    let mut bottom = whole.bottom() - 18.0;
    // Whoever writes to him does that in the lower right corner, above what one reads there.
    let (corner, mut foot) = (playing.display.corner(whole), whole.bottom());
    // The car fills the middle down to the lower edge, so the lines stand to its right, unless he
    // has his phone out there.
    let aside = status.driving && !out;
    let edge = if aside { whole.center().x + 0.32 * whole.height() } else { right };
    for (index, line) in lines.iter().enumerate().rev() {
        let size = if index == 0 && lines.len() > 1 { 22.0 } else { 14.0 };
        let space = (if aside { whole.right() } else { corner } - edge - 52.0).max(50.0);
        let galley = painter.layout(line.clone(), FontId::proportional(size), Color32::WHITE, space);
        let middle = whole.center().x - 0.5 * galley.size().x;
        let left = if aside { whole.right() - 26.0 - galley.size().x } else { middle.min(corner - 26.0 - galley.size().x).max(edge + 26.0) };
        let at = egui::pos2(left, bottom - galley.size().y);
        let back = Rect::from_min_size(at, galley.size()).expand2(egui::vec2(12.0, 5.0));
        painter.rect_filled(back, 8.0, Color32::from_black_alpha(130));
        painter.galley(at, galley, Color32::WHITE);
        bottom = back.top() - 6.0;
        if aside {
            foot = back.top();
        }
    }
    playing.display.tell(ui, &playing.play, foot, seconds);
    whole
}

/// For looking at a car up close: PLAY_LOOK="30,5,1.4" is 30° to the left of its nose,
/// five metres away and 1.4 m above the ground. Two more numbers say how high and how far
/// ahead of its middle it looks. With semicolons between them there can be more looks.
pub fn looks(playing: &Playing) -> Result<Vec<Camera>, String> {
    let status = playing.play.status();
    let land = playing.play.land();
    let ground = land.water(status.place).unwrap_or_else(|| land.ground(status.place));
    let ahead = |heading: f32| Vec3::new(heading.sin(), 0.0, -heading.cos());
    let look = |words: &str| {
        let words: Vec<f32> = words.split(',').filter_map(|it| it.trim().parse().ok()).collect();
        let [aside, away, up, ref more @ ..] = *words.as_slice() else { return Err("PLAY_LOOK needs three numbers") };
        let (high, along) = (more.first().unwrap_or(&0.65), more.get(1).unwrap_or(&0.0));
        let middle = Vec3::new(status.place.x, ground, status.place.y) + ahead(status.heading) * *along;
        let eye = middle + ahead(status.heading - aside.to_radians()) * away + Vec3::Y * up;
        Ok(Camera::looking_at(eye, middle + Vec3::Y * *high))
    };
    let all = std::env::var("PLAY_LOOK").unwrap_or_default();
    Ok(all.split(';').filter(|it| !it.trim().is_empty()).map(look).collect::<Result<_, _>>()?)
}

/// For pictures: plays for a while without hands, as fast as it can, and
/// leaves the camera and what moves as they are then. Somebody on foot walks
/// ahead for the last moments, so that one sees how.
pub fn rehearse(gpu: &Gpu, studio: &mut Studio, rehearsal: &Rehearsal) -> Result<(), String> {
    studio.start_play(gpu, &rehearsal.drive, rehearsal.ride)?;
    if rehearsal.listen.is_some() {
        // Where rice grows is only known some pictures later.
        for _ in 0..20 {
            if studio.renderer.rice().is_some() {
                break;
            }
            studio.picture(gpu, UVec2::splat(64), 1);
        }
    }
    let Studio { playing, renderer, document, view, wind, .. } = studio;
    let playing = playing.as_mut().expect("it was just started");
    if let Ok(name) = std::env::var("PLAY_CAR") {
        playing.play.begin_with(&name);
    }
    let mut waited = 0;
    while playing.play.status().loading {
        playing.play.update(STEP, &Controls::default());
        std::thread::sleep(std::time::Duration::from_millis(2));
        waited += 1;
        if waited > 10_000 {
            return Err("the surroundings were not made in 20 s".into());
        }
    }
    // For looking at the people of the story: "bobby,1157,-2231,90" stands there and looks east.
    let cast = std::env::var("PLAY_CAST").unwrap_or_default();
    if !cast.is_empty() {
        // Everybody comes with the first picture.
        playing.show(gpu, renderer, 0.0);
    }
    for words in cast.split(';').filter(|it| !it.is_empty()) {
        let it: Vec<&str> = words.split(',').map(str::trim).collect();
        let [name, ref rest @ ..] = *it.as_slice() else { continue };
        let numbers: Vec<f32> = rest.iter().filter_map(|it| it.parse().ok()).collect();
        let [x, z, heading] = *numbers.as_slice() else { return Err("PLAY_CAST needs a name and three numbers".into()) };
        if !playing.play.poses(name, vec2(x, z), heading.to_radians()) {
            return Err(format!("nobody of the story is called {name}"));
        }
    }
    let steps = (rehearsal.seconds * RATE).round() as u32;
    let walking = rehearsal.drive.is_empty() && !rehearsal.ride;
    // For looking at somebody on foot: "run" or "stand" instead of a walk, and with a
    // number behind it, "run,0.3", they jump so many seconds before the picture.
    let moves = std::env::var("PLAY_MOVE").unwrap_or_default();
    let jump = moves.split(',').nth(1).and_then(|it| it.trim().parse::<f32>().ok());
    let jump = jump.map(|it| (it * RATE).round() as u32);
    // For finding faults: where everybody goes, twice a second.
    let mut tracks = std::env::var_os("PLAY_TRACKS").map(|it| (it, String::new()));
    let mut recorder = rehearsal.listen.as_ref().map(|_| sound::Recorder::open()).transpose()?;
    for step in 0..steps {
        let mut controls = Controls::default();
        if (rehearsal.ride && moves != "stand") || (walking && steps - step < 90 && !moves.starts_with("stand")) {
            controls.go = vec2(0.0, 1.0);
        }
        controls.run = moves.starts_with("run");
        controls.jump = jump == Some(steps - step);
        *wind += STEP;
        playing.advance_weather(STEP);
        playing.play.time = *wind;
        playing.play.update(STEP, &controls);
        playing.follow_plants(gpu, renderer, document.scene());
        if let Some(recorder) = &mut recorder {
            let started = Instant::now();
            let heard = playing.play.hear(STEP, renderer.sun(document.scene()));
            recorder.set_rain(playing.weather.audible());
            recorder.add(heard, STEP, started.elapsed())?;
            playing.play.hear_music(recorder.music());
        }
        // The water moves on with every frame, and there are half as many of those.
        if (steps - step) % 2 == 1 {
            playing.show(gpu, renderer, 2.0 * STEP);
        }
        if let Some((_, tracks)) = tracks.as_mut().filter(|_| step % 30 == 0) {
            for line in playing.play.tell_of_streets() {
                tracks.push_str(&format!("{:.1},{line}\n", step as f32 * STEP));
            }
        }
    }
    if let Some((file, mut tracks)) = tracks {
        let roads = &playing.play.land().roads;
        let place = playing.play.status().place;
        for (index, way) in roads.ways.iter().enumerate() {
            let steps = 0..=(way.course.length / 2.0) as usize;
            for at in steps.map(|it| way.course.at(2.0 * it as f32)).filter(|it| it.place.distance(place) < 180.0) {
                let kind = if way.river { "river" } else if way.path { "path" } else { "road" };
                tracks.push_str(&format!("{kind},{index},{:.2},{:.2},{:.2},{:.2}\n", at.place.x, at.place.y, way.half, at.height));
            }
        }
        let land = playing.play.land();
        for at in (-32..=32).flat_map(|x| (-32..=32).map(move |y| place + 5.0 * vec2(x as f32, y as f32))) {
            tracks.push_str(&format!("ground,{:.1},{:.1},{:.2}\n", at.x, at.y, land.ground(at) - land.sea.unwrap_or(0.0)));
        }
        std::fs::write(file, tracks).map_err(|error| error.to_string())?;
    }
    // For looking at dents: "60" is a wall at 60 km/h, "50,pole,90" a pole on the left.
    for crash in std::env::var("PLAY_CRASH").iter().flat_map(|it| it.split(';')) {
        let mut words = crash.split(',');
        let mut number = || words.find_map(|it| it.trim().parse::<f32>().ok()).unwrap_or(0.0);
        let (speed, aside) = (number() / 3.6, number().to_radians());
        let remove = playing.play.crash_test(speed, aside, crash.contains("pole"));
        // Seconds from there to the picture.
        let after = std::env::var("PLAY_AFTER").ok().and_then(|it| it.parse().ok()).unwrap_or(1.2);
        for _ in 0..(after / STEP) as usize {
            *wind += STEP;
            playing.advance_weather(STEP);
            playing.play.time = *wind;
            playing.play.update(STEP, &Controls::default());
            if let Some(recorder) = &mut recorder {
                recorder.set_rain(playing.weather.audible());
                recorder.add(playing.play.hear(STEP, renderer.sun(document.scene())), STEP, std::time::Duration::ZERO)?;
            }
            playing.show(gpu, renderer, STEP);
        }
        remove(&mut playing.play);
    }
    view.camera = playing.camera();
    if let Some(spot) = rehearsal.from {
        let place = playing.play.status().place;
        let land = playing.play.land();
        let ground = |at: Vec2| land.water(at).unwrap_or(f32::MIN).max(land.ground(at));
        let height = if spot.above_ground { ground(vec2(spot.x, spot.z)) } else { 0.0 };
        let eye = Vec3::new(spot.x, spot.y + height, spot.z);
        view.camera = Camera::looking_at(eye, Vec3::new(place.x, ground(place) + 0.6, place.y));
    }
    if let Some(first) = looks(playing)?.first() {
        view.camera = *first;
    }
    if let Ok(words) = std::env::var("PLAY_GPS") {
        let (x,z) = words.split_once(',').ok_or("PLAY_GPS needs x,z")?;
        let number = |s: &str| s.trim().parse::<f32>().map_err(|_| "PLAY_GPS needs two numbers");
        playing.map.navigate_to(vec2(number(x)?, number(z)?));
    }
    // For a picture of the full map, as M opens it, or "all" of the island.
    if let Ok(words) = std::env::var("PLAY_MAP") {
        if words == "all" {
            playing.map.open_whole();
        } else {
            playing.map.toggle();
        }
    }
    let [people, cars] = playing.play.crowded();
    println!("{people} people and {cars} cars are out in the streets");
    // For looking at a street: from a place to another one, both above the ground.
    if let Ok(words) = std::env::var("PLAY_VIEW") {
        let it: Vec<f32> = words.split(',').filter_map(|it| it.trim().parse().ok()).collect();
        // A seventh is how wide the lens is.
        let [x, y, z, to_x, to_y, to_z, ref lens @ ..] = *it.as_slice() else { return Err("PLAY_VIEW needs six numbers".into()) };
        let above = |x: f32, y: f32, z: f32| Vec3::new(x, y + playing.play.land().ground(vec2(x, z)), z);
        view.camera = Camera { fov: lens.first().copied().unwrap_or(0.9), ..Camera::looking_at(above(x, y, z), above(to_x, to_y, to_z)) };
    }
    if let Some(report) = playing.arrived() {
        println!("{report}");
    }
    if std::env::var("PLAY_DEBUG").is_ok() {
        println!("{} colliders around the player", playing.play.colliders());
        println!("{}", playing.play.debug());
    }
    film::make(gpu, studio, &mut recorder)?;
    if let Ok(words) = std::env::var("PLAY_HANDS") {
        hands::film(gpu, studio, &words)?;
    }
    if let (Some(recorder), Some(file), Some(playing)) = (&recorder, &rehearsal.listen, &studio.playing) {
        recorder.write(file)?;
        let place = playing.play.view().eye;
        println!("at {:.0}, {:.0}, {:.0} {}", place.x, place.y, place.z, recorder.report());
    }
    Ok(())
}

/// What one bumps into of a plant: the trunk of a tree, a rock, a log, or nothing.
fn obstacle(instance: &Instance, form: &Form) -> Option<Obstacle> {
    let group = find_built_in(&form.asset)?.group;
    let [x, y, z, w] = instance.turn;
    let turn = Quat::from_xyzw(x, y, z, w).normalize();
    let scale = instance.scale;
    let (low, high) = (Vec3::from(form.low) * scale, Vec3::from(form.high) * scale);
    match group {
        Group::Trees => {
            let radius = match form.asset.as_str() {
                "canopy_tree" => 0.55,
                "round_tree" => 0.2,
                "coconut_palm" => 0.15,
                "column_tree" => 0.13,
                "frangipani" => 0.12,
                _ => 0.1,
            };
            let height = (0.6 * (high.y - low.y)).clamp(1.5, 9.0);
            let foot = instance.position - Vec3::Y * 0.3;
            let palm = form.asset == "coconut_palm";
            Some(Obstacle::Trunk { foot, up: turn * Vec3::Y, radius: radius * scale.sqrt(), height, palm })
        }
        Group::Rocks => {
            let half = 0.4 * (high - low);
            if half.max_element() < 0.15 {
                return None;
            }
            let middle = instance.position + turn * (0.5 * (low + high));
            Some(Obstacle::Stone { middle, half, turn })
        }
        _ => None,
    }
}
