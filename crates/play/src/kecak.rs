//! The fire dance at the temple on the cliff, every evening from six to seven. Whoever buys a ticket for it at the counter by
//! the car park, at whatever hour, sees it as a film: the hours fly until it begins, he sits among the others, and in the end
//! he stands at the counter again. Who sings and dances is in `crowd/kecak.rs`, and the film in `kecak/film.rs`.

mod film;

use glam::{Mat4, Vec2, Vec3Swizzles, Vec4, vec2};
use studio_assets::story::StoryIndex;
use studio_core::cliff_temple as temple;
use studio_core::{Lamp, right_of};
use studio_town::mesh::{Kit, Mesh};

use crate::hearing::{Heard, Placing};
use crate::math::way_of;
use crate::purse::written;
use crate::story::{Screen, Tale, WIDE};
use crate::{Controls, Play, View};
use film::Film;

/// At the first of these hours the show begins, and at the second one it is over.
const BEGINS: f32 = 18.0;
const ENDS: f32 = 19.0;
/// What a ticket costs, in rusos.
pub(crate) const PRICE: i64 = 150_000;
/// So many seconds of ours an hour of the game takes.
const HOUR: f32 = crate::day::LASTS / 24.0;
/// The chant and the applause in the library of the story, how loud each of them is close by, in decibels, and at which second
/// of the show it begins. Nothing else has their keys.
const SOUNDS: [(&str, f32, f32); 2] = [("kecak", 10.0, 0.0), ("kecak_applause", 5.0, 111.5)];
const KEYS: u64 = 0x6b65_6361_6b00;
/// Who has recorded the chant: their licence asks for being named. It says so for that many seconds after the show has begun.
const CREDITS: &str = "The chant is \"Kecak - Monkey Chant\" by RTB45, cleaned by roninpawn, freesound.org, CC BY 4.0.";
const NAMES: [f32; 2] = [1.5, 9.0];
/// And here it says that he can leave before it is over.
const TELLS: [f32; 2] = [10.0, 16.0];
/// On his seat it sounds as from so many metres away, whatever the picture shows.
const SEATED: f32 = 8.0;
/// So many metres away it is half as loud, and further away than this nobody hears it.
const CARRIES: f32 = 13.0;
const REACH: f32 = 420.0;
/// So close to the counter it says how to buy a ticket, in metres.
const CLOSE: f32 = 9.0;

/// Where he is, as far as the show goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Counter,
    Stage,
}

/// What he has to do with the show.
#[derive(Default)]
pub(crate) struct Evening {
    /// What he sees of it, once he has bought a ticket.
    film: Option<Film>,
    /// The window is so many times as wide as it is high, if there is one.
    shape: Option<f32>,
    spot: Option<Spot>,
    /// What it tells him right now, and for how many seconds more.
    says: Option<(String, f32)>,
    /// Where the sounds of the show are in the library, and for how many seconds each of them lasts.
    sounds: [Option<(usize, f32)>; 2],
}

impl Evening {
    fn say(&mut self, words: String, seconds: f32) {
        self.says = Some((words, seconds));
    }
}

impl Play {
    /// The window through which the player sees all of this is so many times as wide as it is high.
    pub fn looks_through(&mut self, shape: f32) {
        self.evening.shape = Some(shape);
    }

    /// Whether he sees the show right now, and the player only watches.
    pub fn watches_show(&self) -> bool {
        self.evening.film.as_ref().is_some_and(Film::leads)
    }

    /// Whether he sits there already, and can go again.
    pub fn may_leave_show(&self) -> bool {
        self.evening.film.as_ref().is_some_and(Film::is_there)
    }

    /// Whether the player only watches, because of the show or because of the story.
    pub fn is_filmed(&self) -> bool {
        self.watches_show() || self.story.as_ref().is_some_and(|it| it.leads())
    }

    /// What is to be seen on the screen besides the island itself: of the show while he is there, or else of the story.
    pub fn scene(&self) -> Option<&Screen> {
        let show = self.evening.film.as_ref().map(|it| &it.screen);
        show.or_else(|| self.story.as_ref().map(|it| &it.screen))
    }

    /// So many metres away is what is sharp in it, and so unsharp is what is far behind that.
    pub(crate) fn sharp_at_show(&self) -> Option<(f32, f32)> {
        self.evening.film.as_ref()?.screen.sharp.map(|it| (it.metres, it.blur))
    }

    /// How he is drawn on his seat.
    pub(crate) fn sits_at_show(&self) -> Option<(Mat4, Vec<[Vec4; 2]>)> {
        self.evening.film.as_ref()?.acted()
    }

    /// How many times faster than usual the clock runs right now, and at which hour it stops doing that.
    pub fn hurries(&self) -> Option<(f32, f32)> {
        self.evening.film.as_ref()?.hurries(self.hour)
    }

    /// Whether nothing keeps him from letting the hours go by.
    fn has_time(&self) -> bool {
        self.runs && self.story.as_ref().is_none_or(|it| it.may_wait())
    }

    /// Seconds since the show of this day began, or until it does, below zero. None while it does not get any later: some parts
    /// of the story have a sun that stands still.
    pub(crate) fn since_the_show(&self) -> Option<f32> {
        let runs = self.story.as_ref().map_or(self.runs, |it| it.has_clock());
        runs.then_some((self.hour - BEGINS) * HOUR)
    }

    /// Finds the sounds of the show in the library of the story.
    pub(crate) fn learn_show(&mut self, library: &StoryIndex) {
        self.evening.sounds = SOUNDS.map(|(name, ..)| library.find(name).map(|it| (it, library.tracks[it].seconds())));
    }

    /// The chant, which goes on with the dance whoever hears it, and the applause.
    pub(crate) fn hear_show(&self, heard: &mut Heard, view: &View) {
        let on = self.streets.as_ref().is_some_and(|it| !it.stay_away) && !self.story.as_ref().is_some_and(|it| it.is_quiet());
        // Nobody can sing as fast as the hours fly.
        let flies = self.hurries().is_some();
        let Some(time) = self.since_the_show().filter(|_| on && !flies) else { return };
        let seated = self.may_leave_show();
        let way: Vec2 = temple::world(temple::STAGE) - view.eye.xz();
        let away = if seated { SEATED } else { way.length().hypot(view.eye.y - temple::ARENA) };
        if away > REACH {
            return;
        }
        let ahead = way_of(view.heading);
        // In the middle of the singers it comes from everywhere.
        let far = (away / 26.0).min(1.0);
        let side = if seated { 0.0 } else { 0.7 * far * way.normalize_or_zero().dot(right_of(vec2(ahead.x, ahead.z))) };
        let lost = 10.0 * (1.0 + (away / CARRIES).powi(2)).log10() + 14.0 * (away / REACH).powi(2);
        for (key, ((_, level, begins), found)) in SOUNDS.iter().zip(self.evening.sounds).enumerate() {
            let since = time - begins;
            if let Some((track, lasts)) = found
                && (0.0..lasts).contains(&since)
            {
                let placing = Placing { level: level - lost, side, width: 1.0 - 0.72 * far, clear: (700_000.0 / away.max(1.0)).min(20_000.0), pitch: 1.0 };
                heard.tales.push(Tale { key: KEYS + key as u64, track, since, placing });
            }
        }
    }

    /// The husks on the stage, and the floodlights above the seats.
    pub(crate) fn show_husks(&self, mesh: &mut Mesh) {
        if let Some(dance) = self.streets.as_ref().and_then(|it| it.dance.as_ref()) {
            dance.husks(&mut Kit::in_the_world(mesh));
        }
    }

    pub(crate) fn stage_lights(&self) -> impl Iterator<Item = Lamp> {
        self.streets.iter().filter_map(|it| it.dance.as_ref()).flat_map(|it| it.lamps())
    }

    /// Somebody at the counter sells him a ticket, at whatever hour, and with that the show begins for him. Tells whether it
    /// does.
    pub(crate) fn buys_ticket(&mut self) -> bool {
        let rusos = self.pocket.purse.rusos();
        let words = if self.police.is_after_him() {
            "Nobody sells you a ticket while the police are after you.".into()
        } else if !self.has_time() {
            "You have something else to do now. Come back another time.".into()
        } else if self.pocket.purse.pay("Fire dance", PRICE) {
            self.pocket.sound("bill_1", -4.0);
            let shape = self.evening.shape.unwrap_or(WIDE);
            let film = Film::new(self, shape);
            self.evening.film = Some(film);
            self.evening.say("The ticket is yours. The fire dance begins at 18:00.".into(), 4.0);
            return true;
        } else {
            format!("A ticket costs {}. You have {}.", written(PRICE), written(rusos))
        };
        self.evening.say(words, 4.0);
        false
    }

    /// Whether he can buy one right now. None while he sees the show.
    pub(crate) fn wants_ticket(&self) -> Option<bool> {
        let sold = self.has_time() && !self.police.is_after_him();
        self.evening.film.is_none().then(|| sold && self.pocket.purse.rusos() >= PRICE)
    }

    /// Goes on with what he sees of the show, and finds out where he is.
    pub(crate) fn tend_evening(&mut self, controls: &Controls, seconds: f32) {
        let mut it = std::mem::take(&mut self.evening);
        it.says = it.says.take().map(|(words, left)| (words, left - seconds)).filter(|it| it.1 > 0.0);
        if let Some(mut film) = it.film.take() {
            let goes_on = film.go_on(self, controls, it.shape.unwrap_or(WIDE), seconds);
            it.film = goes_on.then_some(film);
        }
        let watches = it.film.as_ref().is_some_and(Film::leads);
        let at = temple::plan(self.person.feet.xz());
        let (away, _) = temple::round_stage(at);
        it.spot = if watches || !self.has_free_hands() || self.pocket.phone.is_out() {
            None
        } else if at.distance(temple::TICKETS) < CLOSE {
            Some(Spot::Counter)
        } else {
            (away < temple::TOP_WALK).then_some(Spot::Stage)
        };
        self.evening = it;
        if let (Some((times, hour)), Some(story)) = (self.hurries(), &mut self.story) {
            story.hurry((times - 1.0) * seconds, hour);
        }
    }

    /// What there is to know about the show where he is, and how far he has got with leaving it.
    pub fn show_line(&self) -> Option<(String, f32)> {
        let it = &self.evening;
        let time = self.since_the_show();
        let during = |[from, until]: [f32; 2]| time.is_some_and(|it| (from..until).contains(&it));
        if let Some(film) = it.film.as_ref().filter(|it| it.is_there()) {
            let skips = film.screen.skips;
            let words = if skips > 0.0 || during(TELLS) {
                "Hold [Space] to leave the show."
            } else {
                Some(CREDITS).filter(|_| during(NAMES))?
            };
            return Some((words.into(), skips));
        }
        if let Some((words, _)) = &it.says {
            return Some((words.clone(), 0.0));
        }
        let words = match it.spot? {
            Spot::Stage if during(NAMES) => CREDITS,
            // Whoever has come to the seats without a ticket sees it as well, and nobody disturbs him.
            Spot::Stage if (BEGINS..ENDS).contains(&self.hour) => return None,
            _ if !self.has_time() => return None,
            Spot::Stage => "To see the fire dance, buy a ticket at the counter by the car park.",
            // Once he has turned to the seller it is on the list of what he can do.
            Spot::Counter if self.talk.whom().is_some() => return None,
            Spot::Counter => "Hold [Right mouse] on the ticket seller to buy a ticket for the fire dance.",
        };
        Some((words.into(), 0.0))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use studio_core::{HeightField, Swell};
    use studio_town::Settled;

    use super::*;
    use crate::day::Clock;
    use crate::{Land, STEP, Start};

    /// Somebody who stands at a place of the temple, on level ground and with some money.
    fn at(place: Vec2) -> Play {
        let heights = Arc::new(HeightField::new(8192.0, 513, vec![0.0; 513 * 513]));
        let land = Land { heights, roads: Arc::default(), settled: Arc::new(Settled::default()), sea: None, pools: Vec::new(), swell: Swell::default() };
        let place = temple::world(place);
        let mut play = Play::new(land, Start::Standing { feet: glam::vec3(place.x, 0.0, place.y), facing: 0.0 });
        play.pocket.purse.earn("Test", 2 * PRICE);
        play.runs = true;
        play
    }

    /// Lets the clock go on as the game does, with the key to leave held or not, and tells how late it is after so many seconds.
    fn wait(play: &mut Play, from: f32, seconds: f32, space: bool) -> f32 {
        let mut clock = Clock::at(from);
        let mut jumped = false;
        for step in 0..(seconds / STEP) as usize {
            play.hour = clock.hour();
            play.time += STEP;
            // Only whoever has let go of it once can leave with it.
            play.update(STEP, &Controls { space: space && step > 1, jump: space && step == 2, ..Controls::default() });
            // Here there is no temple below his seat.
            jumped |= !play.is_filmed() && play.person.feet.y > 0.05;
            match play.hurries() {
                Some((times, hour)) => clock.hurry(times * STEP, hour),
                None => clock.go_on(STEP, None),
            }
        }
        assert!(!jumped, "he jumps instead");
        play.hour = clock.hour();
        play.hour
    }

    fn says(play: &Play, words: &str) -> bool {
        play.show_line().is_some_and(|it| it.0.contains(words))
    }

    /// In the morning, right before the show, while it is on, and at night: the hours fly by themselves until it begins, and
    /// then he sits there.
    #[test]
    fn a_ticket_leads_to_the_show_at_any_hour() {
        for hour in [9.0, 16.5, 17.995, 18.02, 18.6, 23.5] {
            let mut play = at(temple::TICKETS);
            let before = play.pocket.purse.rusos();
            play.hour = hour;
            assert!(play.wants_ticket() == Some(true) && play.buys_ticket(), "not sold at {hour}");
            assert_eq!(play.pocket.purse.rusos(), before - PRICE);
            assert!(play.is_filmed() && play.wants_ticket().is_none());
            let late = wait(&mut play, hour, 7.0, false);
            assert!((18.0..18.04).contains(&late), "{late} for a ticket at {hour}");
            assert!(play.is_filmed() && play.hurries().is_none());
            assert!(play.person.feet.xz().distance(temple::world(temple::STAGE)) < 17.0);
        }
    }

    #[test]
    fn he_can_leave_before_it_is_over() {
        let mut play = at(temple::TICKETS);
        // Where the sun stands still it would never begin.
        (play.hour, play.runs) = (16.5, false);
        assert!(play.wants_ticket() == Some(false) && !play.buys_ticket() && !play.is_filmed());
        play.runs = true;
        let (feet, facing) = (play.person.feet, play.person.facing);
        assert!(play.buys_ticket());
        let late = wait(&mut play, 16.5, 7.0, false);
        // It names whose voices they are, tells how to leave, and then he has it to himself.
        wait(&mut play, late, 2.0, false);
        assert!(says(&play, "RTB45"));
        wait(&mut play, 18.0 + 11.0 / HOUR, 0.2, false);
        assert!(says(&play, "[Space]"));
        wait(&mut play, 18.0 + 30.0 / HOUR, 0.2, false);
        assert_eq!(play.show_line(), None);
        // He leaves with that key, stands where he was, and does not jump as he still holds it.
        let late = wait(&mut play, 18.99, 4.0, true);
        assert!((late - 18.99 - 4.0 / HOUR).abs() < 0.01, "{late}");
        assert!(!play.is_filmed() && play.scene().is_none() && play.watched.is_none());
        assert!(play.person.feet.distance(feet) < 0.1 && (play.person.facing - facing).abs() < 1e-3);
    }

    #[test]
    fn he_is_back_at_the_counter_once_everybody_has_left() {
        let mut play = at(temple::TICKETS);
        let feet = play.person.feet;
        play.hour = 17.9;
        assert!(play.buys_ticket());
        wait(&mut play, 17.9, 7.0, false);
        wait(&mut play, 18.0 + 140.0 / HOUR, 1.0, false);
        assert!(play.is_filmed() && play.person.feet.xz().distance(feet.xz()) > 40.0);
        wait(&mut play, 18.0 + 149.0 / HOUR, 5.0, false);
        assert!(!play.is_filmed() && play.scene().is_none() && play.person.feet.distance(feet) < 0.1);
        assert_eq!(play.wants_ticket(), Some(true), "he can see it again right away");
    }

    #[test]
    fn it_says_there_how_to_see_it() {
        let mut play = at(temple::TICKETS);
        wait(&mut play, 23.0, 0.5, false);
        assert!(says(&play, "[Right mouse]"));
        let seats = temple::STAGE + vec2(0.0, -20.0);
        let mut play = at(seats);
        wait(&mut play, 9.0, 0.5, false);
        assert!(says(&play, "buy a ticket"));
        // Whoever only stands there learns whose voices they are as well, and has the show to himself after that.
        wait(&mut play, 18.0, 3.0, false);
        assert!(says(&play, "RTB45"));
        wait(&mut play, 18.5, 0.5, false);
        assert_eq!(play.show_line(), None);
        // Elsewhere nothing of it is said, and nowhere where the sun stands still.
        let mut play = at(temple::STAGE + vec2(300.0, 0.0));
        wait(&mut play, 9.0, 0.5, false);
        assert!(play.show_line().is_none() && play.hurries().is_none());
        let mut play = at(seats);
        play.runs = false;
        wait(&mut play, 9.0, 0.5, false);
        assert!(play.show_line().is_none() && play.since_the_show().is_none());
    }
}
