//! Play mode: the island as a game, inside the editor. ▶ Play hides the
//! interface and hands the camera to a person on the ground where the camera
//! looks; Esc goes back to editing, with the camera where it was. Playing
//! changes nothing in the scene, so there is nothing to undo.

pub mod banner;
pub mod cheat;
mod display;
mod ending;
mod film;
mod dining;
mod fitting;
mod hands;
mod hint;
mod minimap;
pub mod pace;
pub mod pad;
pub mod phone;
mod plates;
mod pocket;
mod police;
mod pamer;
mod prompts;
mod purse;
mod race;
mod radio;
mod shop;
mod sights;
mod sound;
pub mod story;
mod surf;
mod weather;
mod wheel;

use std::sync::Arc;
use std::time::{Instant, SystemTime};

use egui::{Color32, FontId, Key, Rect, Ui};
use glam::{UVec2, Vec2, vec2};
use studio_assets::{library_folder, voices};
use studio_core::{Gpu, Network, Scene, Sun};
use glam::{Quat, Vec3};
use studio_core::{Group, find_built_in};
use studio_play::arms::Trigger;
use studio_play::crowd::Social;
use studio_play::day::Clock;
use studio_play::items::Thing;
use studio_play::phone::{Page, Press, Wish};
use studio_play::story::Part;
use studio_play::{BUSHES_REACH, Bush, Controls, Land, Obstacle, PLANTS_REACH, Play, RATE, Route, STEP, Start, Status};
use studio_render::{Blast, By, Camera, Dip, Felled, Flame, Form, Gathering, Instance, Lens, Mover, Renderer, Rib, Scorch, Settled, Spark, Spray, Stir};

use crate::cli::Rehearsal;
use crate::ground::Ground;
use crate::studio::Studio;
use wheel::Choice;

/// Radians the view turns for each unit that the mouse moves.
const MOUSE: f32 = 0.0022;

pub struct Playing {
    pub play: Play,
    map: minimap::Minimap,
    weather: weather::Weather,
    /// What time it is without the story, which has a clock of its own. Without one the sun stays where
    /// the scene has it, as for pictures and tests.
    pub clock: Option<Clock>,
    /// The camera of the editor, to go back to.
    pub camera: Camera,
    /// The controller, if there is one.
    pad: pad::Pad,
    /// How far the mouse has moved since the last frame.
    mouse: Vec2,
    /// What he has with him, while he looks for something there.
    wheel: wheel::Wheel,
    /// The stations of the radio where he sits.
    radio: radio::Radio,
    shop: shop::Shop,
    kilat: Option<egui::TextureHandle>,
    ending: ending::Words,
    /// What the GPU grows around the player, and where: trees and rocks, or else the bushes that he can
    /// hide in.
    gathering: Option<(Vec2, Gathering, bool)>,
    /// Without them Play is silent, as for pictures and tests.
    pub sound: Option<sound::Loudspeakers>,
    /// What has come of something that he did, and for how many seconds that is still shown.
    note: (String, f32),
    /// Seconds since the window has come to the front.
    front: f32,
    /// The cheat code that he types, while the field for it is open.
    cheat: Option<String>,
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
            clock: None,
            camera,
            pad: pad::Pad::new(),
            mouse: Vec2::ZERO,
            wheel: wheel::Wheel::default(),
            radio: radio::Radio::default(),
            shop: shop::Shop::default(),
            kilat: None,
            ending: ending::Words::default(),
            gathering: None,
            sound: None,
            note: (String::new(), 0.0),
            front: 0.0,
            cheat: None,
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
        // Without the story he has the app for drivers, and in it from the day after he began to
        // work for them: on that day it comes onto his phone before his eyes.
        self.play.pocket.hire(part.is_none_or(|it| it > Part::Earn), None);
        self.album = Some(pocket::Album::open(ctx, &mut self.display.handset, keeps));
        self.display.handset.pamer = pamer::Pamer::open(&mut self.play.pocket, keeps);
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

    /// Where the sun stands: the story has its own, and without it that is up to the clock.
    pub fn sun(&self, scene: Sun) -> Sun {
        let story = self.play.story().and_then(|it| it.screen.sun);
        story.or(self.clock.map(Clock::sun)).unwrap_or(scene)
    }

    /// The hour of the day. Where no clock runs one can tell it by the sun.
    fn hour(&self, scene: Sun) -> f32 {
        let story = self.play.story().and_then(|it| it.screen.hour);
        story.or(self.clock.map(Clock::hour)).unwrap_or_else(|| Clock::by(self.sun(scene)).hour())
    }

    /// Keys that only the story needs, unless he types, and the shape of the window.
    fn follow_story(&mut self, ctx: &egui::Context, types: bool) {
        for (key, bike) in [(Key::Num1, true), (Key::Num2, false)] {
            if keys(ctx, types, |input| input.key_pressed(key)) {
                self.play.rides(bike);
            }
        }
        let screen = ctx.content_rect();
        let shape = screen.width() / screen.height().max(1.0);
        self.play.looks_through(shape);
        let Some(story) = self.play.story_mut() else { return };
        story.shape = shape;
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
        if let Some((place, gathering, bushes)) = &self.gathering {
            if let Some(found) = renderer.gathered_plants(gpu, gathering) {
                if *bushes {
                    let bushes: Vec<Bush> = found.iter().filter_map(|(it, form)| bush(it, form)).collect();
                    self.play.set_bushes(*place, &bushes);
                } else {
                    let obstacles: Vec<Obstacle> = found.iter().filter_map(|(it, form)| obstacle(it, form)).collect();
                    self.play.set_plants(*place, &obstacles);
                }
                self.gathering = None;
            }
            return;
        }
        let trees = self.play.plants_wanted();
        let bushes = trees.is_none();
        let Some(place) = trees.or_else(|| self.play.bushes_wanted()) else { return };
        let (reach, groups) = if bushes { (BUSHES_REACH, [Group::Trees, Group::Plants]) } else { (PLANTS_REACH, [Group::Trees, Group::Rocks]) };
        match renderer.gather_plants(gpu, scene, place, reach, &groups) {
            Some(it) => self.gathering = Some((place, it, bushes)),
            // Nothing grows there that one could hide in, or bump into.
            None if bushes => self.play.set_bushes(place, &[]),
            None => self.play.set_plants(place, &[]),
        }
    }

    pub fn mouse_moved(&mut self, delta: Vec2) {
        if self.wheel.is_open() {
            self.wheel.mouse_moved(delta);
        } else if self.radio.is_open() {
            self.radio.mouse_moved(delta);
        } else if !self.shows_pointer() {
            // With a controller there is no pointer on the large map either, until he takes the mouse again.
            self.mouse += delta;
        }
    }

    /// Moves Play on by `seconds`, until a time at which the renderer draws the
    /// sea. Returns true when the player wants to go back to editing.
    pub fn update(&mut self, ctx: &egui::Context, seconds: f32, time: f32, sun: Sun) -> bool {
        if let Some(news) = ctx.input(|input| self.pad.follow(input, self.mouse)) {
            self.note = (news, 5.0);
        }
        let opens = ctx.input(cheat::opens);
        if opens {
            self.cheat = self.cheat.is_none().then(String::new);
        }
        // All that he presses is for that field then, and the world goes on as if he had let go of everything.
        let types = opens || self.is_typing();
        if types {
            self.mouse = Vec2::ZERO;
            self.pad.let_go();
        }
        let comes = ctx.input(|input| input.events.contains(&egui::Event::WindowFocused(true)));
        self.front = if comes { 0.0 } else { self.front + seconds };
        let out = self.play.pocket.phone.is_out();
        // RydeGo has opened the large map, for him to put his mark on it.
        let picks = out && self.play.pocket.phone.page() == Page::Mark;
        // While he chooses clothes, a meal or a weapon nothing else hears the keys.
        let buys = self.play.buys_arms();
        let orders = self.play.menu().is_some();
        let dresses = self.play.changes_clothes() || buys || orders;
        // With a weapon in his hand the right button aims, the left one shoots, and R loads it again.
        // To the one who sells them he can still turn with it.
        let armed = self.play.arm_in_hand().is_some() && !self.play.is_with_dealer();
        let (mut controls, mut leave, mut presses, mut pulls, mut steers) = keys(ctx, types, |input| {
            let looks = !dresses && begins(input, Key::M);
            if looks && !picks {
                self.map.toggle();
                self.mouse = Vec2::ZERO;
            }
            let axis = |plus, minus| f32::from(input.key_down(plus)) - f32::from(input.key_down(minus));
            // The left mouse button hits, and Q guards him. The right one turns him to whoever he looks
            // at. While it is held, R speaks to them, F taunts them, and in a fight Space dodges.
            let free = !out && !self.map.expanded && !self.play.status().driving;
            let focus = free && input.pointer.secondary_down();
            // The click that brings the window back to the front hits nobody.
            let clicks = free && self.front > 0.2 && input.pointer.primary_pressed();
            let arms = Trigger {
                aims: armed && focus,
                holds: armed && free && input.pointer.primary_down(),
                pulls: armed && clicks,
                reloads: armed && free && begins(input, Key::R),
                stick: false,
            };
            let focus = focus && !armed;
            let controls = Controls {
                arms,
                social: Social {
                    focus,
                    greet: focus && begins(input, Key::R),
                    taunt: focus && begins(input, Key::F),
                    punch: clicks && !armed,
                    block: free && input.key_down(Key::Q),
                    dodge: focus && begins(input, Key::Space),
                    accept: focus && begins(input, Key::E),
                },
                go: vec2(axis(Key::D, Key::A), axis(Key::W, Key::S)),
                run: input.modifiers.shift,
                space: input.key_down(Key::Space),
                jump: !focus && input.key_pressed(Key::Space),
                enter: !focus && begins(input, Key::F),
                fish: !focus && !self.map.expanded && begins(input, Key::E),
                ..Controls::default()
            };
            // He walks on and drives on while the phone is out: it has keys of its own.
            let mut presses = if out { on_phone(input) } else { Vec::new() };
            presses.extend((looks && picks).then_some(Press::Back));
            let pulls = begins(input, Key::ArrowDown) || input.key_down(Key::ArrowDown);
            let steers = vec2(axis(Key::ArrowRight, Key::ArrowLeft), axis(Key::ArrowDown, Key::ArrowUp));
            (controls, !out && input.key_pressed(Key::Escape), presses, pulls, steers)
        });
        let horn = !out && !dresses && !self.map.expanded && keys(ctx, types, |input| input.key_down(Key::H));
        let mut takes = !out && keys(ctx, types, |input| begins(input, Key::ArrowUp));
        // Without his phone in his hand he looks into his purse with it.
        let mut counts = !out && keys(ctx, types, |input| begins(input, Key::ArrowDown));
        // What has come up by itself can be answered without the phone.
        let mut answers = keys(ctx, types, |input| {
            let said = |key, yes| (!out && !self.map.expanded && begins(input, key)).then_some(yes);
            said(Key::Enter, true).or(said(Key::Backspace, false))
        });
        // Moving the mouse up looks up.
        controls.look = vec2(self.mouse.x, -self.mouse.y) * MOUSE;
        self.mouse = Vec2::ZERO;
        // There is no wheel over the large map, nor in a scene that he only watches, such as how it ends for him.
        let ends = self.play.ending().is_some();
        let (open, may) = (self.wheel.is_open(), !dresses && !ends && !self.map.expanded && !self.play.is_filmed());
        // Only one of the two is there at a time: the wheel, or the stations of a radio within his reach. If somebody
        // else drives, the right button turns him to people, and then the same key speaks to them.
        let (tunes, drives) = (self.radio.is_open(), self.play.status().driving);
        let hears = may && !open && self.play.radio().is_some();
        let may = may && !tunes;
        let mut moves = keys(ctx, types, |input| wheel::Moves::of(input, may));
        let mut dials = keys(ctx, types, |input| radio::moves(input, hears && (drives || !input.pointer.secondary_down())));
        let mut dressing = if dresses { keys(ctx, types, fitting::presses) } else { Vec::new() };
        if buys && keys(ctx, types, |input| begins(input, Key::Q) || begins(input, Key::Tab)) {
            // To the other tab of the shop.
            dressing.push(Press::Up);
        }
        let hand = self.play.in_hand();
        let pressed = self.pad.asks(
            &pad::Moment {
                film: self.play.is_filmed(),
                ends,
                dresses,
                chart: self.map.expanded,
                marks: picks,
                wheel: open,
                radio: hears,
                tunes,
                phone: out,
                asked: !out && self.play.pocket.notices().iter().any(|it| it.asks),
                hails: self.play.story().is_some_and(|it| it.screen.rides),
                drives: self.play.status().driving,
                flies: self.play.status().flying,
                films: self.play.can_be_cinematic(),
                filmed: self.play.is_cinematic(),
                itself: self.play.drives_itself(),
                rides: self.play.is_aboard(),
                armed,
                angles: hand == Some(Thing::Rod),
                carries: hand.is_some(),
            },
            seconds,
        );
        self.play.horn(horn || (!out && !dresses && !self.map.expanded && pressed.horn));
        pressed.join(&mut controls);
        if dresses {
            dressing.extend(&pressed.presses);
        } else {
            presses.extend(&pressed.presses);
        }
        moves.join(&pressed.wheel, may);
        dials.join(&pressed.radio, hears);
        (leave, pulls, steers) = (leave || pressed.leaves, pulls || pressed.pulls, steers + pressed.steers);
        (takes, counts, answers) = (takes || pressed.takes, counts || pressed.counts, pressed.answers.or(answers));
        if let Some(bike) = pressed.hails {
            self.play.rides(bike);
        }
        if pressed.map {
            self.map.toggle();
            self.mouse = Vec2::ZERO;
        }
        self.map.steer(pressed.chart, self.pad.leaving());
        self.play.set_marker(self.map.target());
        // Without the controller he would not know how to end it.
        let gone = self.play.is_cinematic() && !self.pad.is_there();
        if let Some(on) = pressed.films.or(gone.then_some(false)) {
            self.play.set_cinematic(on);
        }
        if pressed.lets_go {
            self.play.drive_to_marker();
        }
        if pressed.any {
            self.display.stirs();
        }
        if pressed.frees {
            self.play.swap_hands();
        }
        if controls.social.punch && self.play.in_hand().is_some() {
            controls.social.punch = false;
            self.note = ("Tap [Tab] to have both hands free.".into(), 2.0);
        }
        // Both of them are as fast as ever while the world is slow.
        let real = ctx.input(|input| input.stable_dt).min(0.1);
        let chosen = self.wheel.go_on(&self.play, moves, real);
        self.radio.go_on(&mut self.play, dials, real);
        if open || tunes || self.wheel.is_open() || self.radio.is_open() {
            // Meanwhile he only walks or drives on.
            controls = Controls { social: Social::default(), arms: Trigger::default(), look: Vec2::ZERO, jump: false, enter: false, fish: false, ..controls };
            presses.clear();
            (leave, takes, counts, answers) = (false, false, false, None);
        }
        if dresses {
            // He stands still, and the mouse turns the camera around him.
            controls = Controls { look: controls.look, ..Controls::default() };
            presses.clear();
            (leave, takes, counts, answers) = (false, false, false, None);
            dressing.into_iter().for_each(|it| if orders { self.play.press_menu(it) } else if buys { self.play.press_sale(it) } else { self.play.press_closet(it) });
        }
        if ends {
            // All that he can do is to cut it short.
            self.wheel.close();
            presses.clear();
            (takes, counts, answers) = (false, false, None);
        }
        match chosen.filter(|_| !ends) {
            Some(Choice::Takes(thing)) => self.changes(thing),
            Some(Choice::Tap) if !self.play.swap_hands() => self.note = ("Hold [Tab] to choose something.".into(), 2.5),
            _ => {}
        }
        // On his feet and by himself he can change how he looks, which is what the police go by.
        let free = !out && !takes && !dresses && !ends && !self.map.expanded && !self.play.status().driving && !self.play.is_aboard() && !self.play.is_down();
        if free && !self.play.is_filmed() {
            for (key, thing) in [(Key::V, Thing::Mask), (Key::H, Thing::Hair), (Key::C, Thing::Clothes)] {
                if keys(ctx, types, |input| begins(input, key)) {
                    self.changes(thing);
                }
            }
            if pressed.slings || keys(ctx, types, |input| begins(input, Key::G)) {
                self.note = (self.play.sling().into(), 1.6);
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
                if self.play.press_phone(press) == Some(Wish::Photo) {
                    self.shoots = true;
                }
            }
        }
        let phone = &self.play.pocket.phone;
        self.map.pick(phone.is_out() && phone.page() == Page::Mark);
        if self.map.expanded {
            controls.look = Vec2::ZERO;
        }
        self.advance_day(seconds);
        self.play.time = time;
        self.follow_story(ctx, types);
        if self.play.story().is_some_and(|it| it.part >= studio_play::story::Part::Yosep) {
            self.display.handset.pamer.after_the_night(&mut self.play.pocket);
        }
        self.display.handset.pamer.tick(&mut self.play.pocket, seconds);
        // What people in the streets do and say goes by the hour and the weather.
        self.play.street_weather(self.hour(sun), self.weather.rain);
        (self.play.hour, self.play.runs) = (self.hour(sun), self.clock.is_some() || self.play.story().is_some());
        self.play.dark = self.sun(sun).elevation < -1.0;
        self.play.update(seconds, &controls);
        self.pad.shakes(if self.map.expanded { Vec2::ZERO } else { self.play.shakes() });
        if let Some(savings) = &mut self.savings {
            savings.go_on(&self.play.pocket, seconds);
        }
        self.note.1 -= seconds;
        let (sun, pace) = (self.sun(sun), self.pace());
        self.play.move_radio(real);
        if let Some(sound) = &mut self.sound {
            let heard = sound::at_pace(self.play.hear(seconds, sun), pace);
            sound.play(&heard, self.weather.audible());
            self.play.hear_music(sound.music());
            self.play.hear_radio(sound.aired());
        }
        leave
    }

    /// He takes something, or changes how he looks, and it says so if one hardly sees that.
    fn changes(&mut self, thing: Thing) {
        if let Some(text) = self.play.choose(thing) {
            self.note = (text.into(), 1.6);
        }
    }

    /// It gets later, and the weather changes.
    fn advance_day(&mut self, seconds: f32) {
        if let Some(clock) = &mut self.clock {
            match self.play.hurries() {
                Some((times, hour)) => clock.hurry(times * seconds, hour),
                None => clock.go_on(seconds, None),
            }
        }
        // The sun of the story shines.
        if self.play.story().is_some_and(|it| !it.has_weather()) {
            self.weather.clear_up();
        }
        self.weather.advance(seconds, self.weather.rain > 0.0 && self.play.sheltered());
        self.play.set_wetness(self.weather.wet);
        self.play.rain = self.weather.rain;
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
        let company = self.play.company();
        renderer.set_company(company, false);
        if std::mem::take(&mut self.play.cuts) {
            // Through the camera of his phone, or no longer, or as it ends.
            renderer.cut(gpu, false);
        }
        renderer.set_drained(self.play.drained());
        let portrait = self.play.portrait();
        let lens = |it: Option<(f32, f32)>| it.map(|(focus, blur)| Lens { focus, blur });
        let Some(story) = self.play.story_mut() else {
            if let Some(clock) = self.clock {
                renderer.set_sun(Some(clock.sun()));
            }
            renderer.set_lens(lens(portrait));
            return;
        };
        renderer.set_merak(story.share("tail"));
        renderer.set_merak_kitchen(story.share("kitchen").unwrap_or(0.0));
        let screen = &mut story.screen;
        renderer.set_company(screen.company.or(company), screen.bars > 0.0);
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
            self.play.wardrobe = renderer.garments().to_vec();
        }
        if !self.play.is_populated() {
            self.play.populate(renderer.looks());
            // Without their voices only their lips move.
            self.play.let_speak(voices::index(&library_folder().join(voices::FILE)).unwrap_or_default());
            // Whoever comes back another day hears something else first.
            let begins = SystemTime::UNIX_EPOCH.elapsed().map_or(0.0, |it| it.subsec_micros() as f32 * 1e-6);
            let songs = library_folder().join(studio_assets::radio::FILE);
            self.play.go_on_air(studio_assets::radio::index(&songs).unwrap_or_default(), begins);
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
        let felled: Vec<Felled> = self.play.felled().iter().map(|it| Felled { place: it.place, tip: it.tip }).collect();
        renderer.set_felled(&felled);
        let wet = shown.wet;
        let bodies: Vec<Dip> = (wet.dips.iter())
            .map(|it| Dip {
                key: it.key,
                by: match it.by {
                    studio_play::By::Somebody => By::Somebody,
                    studio_play::By::Car => By::Car,
                    studio_play::By::Boat => By::Boat,
                },
                middle: it.middle,
                way: it.way,
                half: it.half,
                depth: it.depth,
                lean: it.lean,
                most: it.most,
                churns: it.churns,
                motor: it.motor,
            })
            .collect();
        let stir = Stir { around: wet.around, close: wet.close, bed: wet.bed, current: wet.current, bodies: &bodies, sails: wet.sails, seconds };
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
        let ribs: Vec<Rib> = (wet.ribs.iter())
            .map(|it| Rib { key: it.key, time: it.time, place: it.place, low: it.low, high: it.high, thick: it.thick, level: it.level })
            .collect();
        renderer.fan_out(gpu, self.play.time, &ribs);
        let blaze = shown.blaze;
        let flames: Vec<Flame> = (blaze.flames.iter())
            .map(|it| Flame {
                key: it.key,
                place: it.place,
                along: it.along,
                across: it.across,
                velocity: it.velocity,
                high: it.high,
                smoke: it.smoke,
                dark: it.dark,
                tall: it.tall,
            })
            .collect();
        let blasts: Vec<Blast> = (blaze.blasts.iter())
            .map(|it| Blast { key: it.key, place: it.place, ground: it.ground, up: it.up, ball: it.ball, strong: it.strong, since: it.since, link: it.link })
            .collect();
        let scorches: Vec<Scorch> = blaze.scorches.iter().map(|it| Scorch { place: it.place, reach: it.reach, luck: it.luck }).collect();
        renderer.set_blaze(gpu, self.play.time, &flames, &blasts, &scorches);
        let sparks: Vec<Spark> =
            blaze.sparks.iter().map(|it| Spark { place: it.place, velocity: it.velocity, wide: it.wide, hot: it.hot, there: it.there }).collect();
        renderer.sparkle(&sparks);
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

    /// Lets somebody hold a controller on which these buttons are down.
    #[cfg(test)]
    pub fn hold(&mut self, buttons: &[pad::Button]) {
        self.pad.make(pad::tests::held(buttons));
    }

    /// Whether he needs the pointer: only on the large map, and not with a controller in his hands.
    pub fn shows_pointer(&self) -> bool {
        self.map.expanded && !self.pad.is_used()
    }

    /// Whether he types a cheat code.
    pub fn is_typing(&self) -> bool {
        self.cheat.is_some()
    }

    /// How fast the world goes on.
    pub fn pace(&self) -> f32 {
        self.wheel.slows() * self.radio.slows() * self.play.tempo()
    }

    /// Whether there is dark glass on the screen, and so a picture to blur.
    pub fn has_glass(&self) -> bool {
        self.wheel.shows() || self.radio.is_far() || self.play.buys_arms() || self.display.has_glass()
    }

    /// Lets him type a cheat code if the field for it is open, and does what it stands for. There is none in
    /// a scene that he only watches, and one that begins meanwhile closes it.
    fn type_cheat(&mut self, ui: &mut Ui) {
        let watches = self.play.is_filmed();
        let Some(mut typed) = self.cheat.take().filter(|_| !watches) else { return };
        cheat::draw(ui, &mut typed);
        let pressed = |key| ui.input(|input| input.key_pressed(key));
        if pressed(Key::Enter) {
            let entered = Some(typed).filter(|it| !it.trim().is_empty());
            if let Some(line) = entered.and_then(|it| self.weather.cheat(&it).or_else(|| self.play.cheat(&it))) {
                self.note = (line, 3.0);
            }
        } else if !pressed(Key::Escape) {
            self.cheat = Some(typed);
        }
    }

    pub fn status(&self) -> (Status, Option<String>) {
        let road = self.play.autopilot.as_ref().map(|it| it.trip.road.clone());
        (self.play.status(), road)
    }
}

/// What the keys and the mouse do to him: nothing at all while he `types`.
fn keys<T>(ctx: &egui::Context, types: bool, read: impl FnOnce(&egui::InputState) -> T) -> T {
    if types { read(&egui::InputState::default()) } else { ctx.input(read) }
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
    playing.type_cheat(ui);
    let (status, test) = playing.status();
    let seconds = ui.input(|input| input.stable_dt).min(0.1);
    let moment = pocket::moment(scene, status.place, playing.sun(scene.sun), playing.hour(scene.sun), &playing.weather);
    let shows_map = phone::Handset::needs_map(&playing.play.pocket.phone);
    let atlas = shows_map.then(|| playing.map.atlas(ui.ctx(), scene, &playing.play));
    // In a film one only reads that it takes a while once it does.
    let (leads, loads) = (playing.play.is_filmed(), playing.play.scene().is_some_and(|it| it.loads));
    let note = if playing.note.1 > 0.0 {
        Some(playing.note.0.clone())
    } else if loads || status.loading && !leads {
        Some("Making the surroundings…".into())
    } else {
        test.map(|road| format!("Test drive on {road}, {:.0} km/h. [Esc] stops it.", status.speed))
    };
    let rack = playing.play.rack();
    let over = playing.play.ending();
    playing.display.quiet = playing.wheel.is_open() || playing.radio.is_open() || rack.is_some() || playing.play.menu().is_some() || playing.play.buys_arms() || over.is_some();
    playing.display.tip = playing.radio.tip();
    playing.display.held = playing.pad.holds();
    if rack.as_ref().is_some_and(|it| it.shop.is_some()) {
        playing.display.balance.ask();
    }
    playing.display.draw(ui, &playing.play, atlas, &moment, note, seconds);
    if let Some(screen) = playing.play.scene().filter(|_| leads) {
        // The large map does not wait behind it for its end.
        playing.map.expanded = false;
        playing.display.tell(ui, &playing.play, false, seconds);
        return story::picture(whole, screen.framed);
    }
    // All of this comes together with the picture, and is gone while one sees how it ends.
    let ends = over.map_or(0.0, |it| if it.cost.is_none() { (4.0 * it.since).min(1.0) } else { it.dark });
    let dark = playing.play.scene().map_or(0.0, |it| it.dark).max(playing.play.pocket.dark).max(ends);
    if let Some(over) = &over {
        playing.map.expanded = false;
        playing.ending.draw(ui.painter(), whole, over);
    }
    ui.set_opacity(1.0 - dark);
    let expanded = playing.map_expanded();
    // The camera of the phone fills the screen, and the clothes from which he chooses are where the small map is.
    if !playing.play.pocket.phone.films() && rack.is_none() && playing.play.menu().is_none() {
        // The camera that films him faces anywhere.
        let heading = if playing.play.is_cinematic() { status.heading } else { playing.play.view().heading };
        let asked = playing.display.balance.asked();
        playing.map.draw(ui, scene, &playing.play, status, heading, asked);
    }
    playing.display.tell(ui, &playing.play, expanded, seconds);
    if let Some(sight) = playing.play.sights().filter(|_| !expanded) {
        sights::draw(ui.painter(), whole, &sight, playing.play.view().fov, playing.display.corner);
    }
    if let Some(goal) = task(&playing.play).filter(|_| expanded) {
        let painter = ui.painter();
        let galley = painter.layout_job(hint::keyed(goal, &FontId::proportional(15.0), Color32::WHITE));
        let at = whole.center_top() + egui::vec2(-0.5 * galley.size().x, 22.0);
        painter.rect_filled(Rect::from_min_size(at, galley.size()).expand2(egui::vec2(14.0, 7.0)), 8.0, Color32::from_black_alpha(190));
        painter.galley(at, galley, Color32::WHITE);
    }
    if let Some(menu) = playing.play.menu() {
        dining::draw(ui, menu, playing.play.pocket.purse.rusos(), &mut playing.kilat);
    }
    if let Some(rack) = rack {
        fitting::draw(ui, &rack);
    }
    playing.wheel.draw(ui, &playing.play, playing.display.blurred);
    if !expanded && !playing.play.pocket.phone.films() {
        playing.radio.draw(ui, playing.play.radio(), playing.display.blurred);
    }
    if let Some(shelf) = playing.play.shelf() {
        playing.shop.draw(ui, &shelf, playing.display.blurred);
    }
    playing.pad.draw(ui);
    story::picture(whole, playing.play.is_cinematic())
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

/// The time at which Play begins without the story: when the sun stands where the scene has it. Pictures
/// and tests keep that light, unless `PLAY_CLOCK=17.5` begins at half past five.
pub fn begins_at(scene: Sun, somebody_plays: bool) -> Option<Clock> {
    let asked = std::env::var("PLAY_CLOCK").ok().and_then(|it| it.trim().parse().ok());
    asked.map(Clock::at).or(somebody_plays.then(|| Clock::by(scene)))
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
    playing.play.sirens = std::env::var_os("PLAY_SIREN").is_some();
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
        playing.advance_day(STEP);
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
            playing.advance_day(STEP);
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
        hands::film(gpu, studio, &words, &mut recorder)?;
    }
    if let (Some(recorder), Some(file), Some(playing)) = (&recorder, &rehearsal.listen, &studio.playing) {
        recorder.write(file)?;
        let place = playing.play.view().eye;
        println!("at {:.0}, {:.0}, {:.0} {}", place.x, place.y, place.z, recorder.report());
    }
    Ok(())
}

/// The leaves of a plant that he can hide in, if it has any near the ground.
fn bush(instance: &Instance, form: &Form) -> Option<Bush> {
    let has = form.asset == "banana" || find_built_in(&form.asset)?.group == Group::Plants;
    let size = (Vec3::from(form.high) - Vec3::from(form.low)) * instance.scale;
    has.then_some(Bush { foot: instance.position, wide: 0.25 * (size.x + size.z), tall: size.y })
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
                "banyan" => 0.8,
                "round_tree" | "flame_tree" => 0.2,
                "coconut_palm" => 0.15,
                "column_tree" => 0.13,
                "frangipani" => 0.12,
                _ => 0.1,
            };
            let height = (0.6 * (high.y - low.y)).clamp(1.5, 9.0);
            let foot = instance.position - Vec3::Y * 0.3;
            let palm = form.asset == "coconut_palm";
            let small = studio_play::small(&form.asset, scale);
            Some(Obstacle::Trunk { foot, up: turn * Vec3::Y, radius: radius * scale.sqrt(), height, palm, small })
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
