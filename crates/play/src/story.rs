//! The story: scenes that are filmed on the island itself, with everybody in them, and the
//! times between them when the player has Rafael. What happens is written down in assets/story,
//! one file for every chapter; this puts it into its order and keeps it going.

mod band;
mod belongings;
mod camera;
mod chat;
mod course;
mod errand;
mod garage;
mod motion;
mod part;
mod place;
mod script;
mod set;
mod subtitle;
mod things;
mod wash;
mod wheel;

pub(crate) use wheel::AtWheel;

use std::collections::HashMap;

use glam::{Mat4, Vec2, Vec3, Vec3Swizzles, Vec4};
use studio_assets::acts::Acts;
use studio_assets::crowd::Passers;
use studio_assets::story::{Line, StoryIndex};
use studio_assets::voices::MOUTH;
use studio_core::{Lamp, Sun};
use studio_town::Mesh;

pub use band::Tale;
pub use part::{CHAPTERS, Part};
pub use script::Title;

use crate::day::Clock;
use crate::follow::View;
use crate::hearing::Heard;
use crate::land::Land;
use crate::math::{approach, heading_of};
use crate::purse::signed;
use crate::{Controls, Dip, Gaze, Mover, Play, Ride, STEP, Speech, Stage};
pub(crate) use band::{Band, spoken};
use band::Voice;
pub(crate) use camera::{Operator, WIDE, lens_of};
use chat::Chat;
pub(crate) use course::opens;
use course::{Beat, Course};
use errand::Roaming;
use garage::Garage;
use motion::Motions;
pub(crate) use place::{Frame, Known, Place};
pub(crate) use script::{Cue, Shot};
use script::{Bill, Called, Deed, Drive, Errand, Extra, Film, Join, Music, Rings, Scene, Until};
use set::{Lead, Set, Told, Where};
pub(crate) use set::{ground_at, ground_of};
pub(crate) use things::{Model, glow_of, model};

/// Seconds that one has to hold the key to skip something.
const HOLDS: f32 = 0.9;
/// Seconds in which it gets dark before another part begins, and in which bars come and go.
const DARKENS: f32 = 0.45;
const BARS: f32 = 0.7;
/// So many seconds a shot waits for something at most, and somebody else's part of the island
/// until it is there. It has been there for a moment before one sees it.
const PATIENCE: f32 = 30.0;
const SETTLES: f32 = 0.5;
/// Houses are only built once somebody has looked at the place for some pictures.
const LOOKS: f32 = 0.25;
/// So many seconds after his first day of work begins, RydeGo's app for drivers is on his phone.
const INSTALLS: f32 = 7.0;
/// Seconds until the border snaps around the name of the game: then the gong has to be heard.
pub const SNAPS: f32 = 2.4;

/// What the story needs from the library, and what is written down of it.
pub struct Book {
    /// One text for every chapter, and what is said in it.
    pub film: Vec<String>,
    pub lines: Vec<String>,
    /// Places by their names, `{"harbour.bench": [x, y, z, heading]}`: heights above the sea,
    /// and headings in degrees clockwise from north.
    pub marks: String,
    pub sounds: StoryIndex,
    /// What everybody in it can do.
    pub acts: Acts,
}

/// Who calls or writes, and since when.
#[derive(Clone, Debug, PartialEq)]
pub struct Phone {
    pub from: String,
    pub text: String,
    pub call: bool,
    pub since: f32,
}

/// What the map shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    pub place: Vec2,
    pub what: What,
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// Where the player has to go.
    Goal,
    Scooters,
    RydeGo,
    /// Whoever sells guns out of his pickup.
    Dealer,
}

/// How far away is what the camera has sharp, and how wide a point of light gets infinitely
/// far behind it, as a part of the height of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sharp {
    pub metres: f32,
    pub blur: f32,
}

/// All that the story wants to be seen on the screen, besides the island itself.
#[derive(Clone, Debug, Default)]
pub struct Screen {
    /// How far the black bars are in, how dark it is, and how much of the last picture before
    /// a cut is still seen, all from 0 to 1.
    pub bars: f32,
    pub dark: f32,
    pub dissolve: f32,
    /// The bars are all the way in, so the camera only looks at what is between them.
    pub framed: bool,
    /// The camera has jumped. Whoever draws the picture takes this back.
    pub cut: bool,
    /// Who speaks, and what they say.
    pub subtitle: Option<(String, String)>,
    /// A title, and seconds since it began.
    pub title: Option<(Title, f32)>,
    pub phone: Option<Phone>,
    /// What to do, and how much of that is seen.
    pub goal: Option<(String, f32)>,
    /// The player can order a ride, or go to bed, or do something with what he stands at.
    pub rides: bool,
    pub sleeps: bool,
    pub acts: bool,
    pub pins: Vec<Pin>,
    /// How far something is skipped, from 0 to 1.
    pub skips: f32,
    /// Seconds since the name of the game appeared.
    pub logo: Option<f32>,
    pub sun: Option<Sun>,
    /// The hour, if it has a clock.
    pub hour: Option<f32>,
    pub sharp: Option<Sharp>,
    /// Where the car is that the camera goes along with, if it is one of the story's own.
    pub company: Option<Vec3>,
    /// By how many stops the picture is brighter than usual, and how much of what glass
    /// mirrors is taken away.
    pub stops: f32,
    pub clear: f32,
    /// Making the surroundings takes a while.
    pub loads: bool,
}

/// What is going on right now.
enum Now {
    /// It gets dark, and then this begins.
    Ends(Part),
    /// Everybody goes to their place, in the dark.
    Prepares(f32),
    Shows(Filming),
    /// The player has him.
    Plays(Roaming),
}

struct Filming {
    course: Course,
    shot: Option<usize>,
    operator: Operator,
    /// Seconds that this shot has waited for something.
    waited: f32,
}

impl Filming {
    /// Which second of a music is the first that one hears.
    fn enters(&self, music: &Music) -> f32 {
        music.meets.map_or(0.0, |(shot, second)| (second - self.course.until(shot)).max(0.0))
    }
}

/// Whoever takes him along, and what they were told last.
struct Fare {
    driver: String,
    told: Told,
}

/// Both of them have been put somewhere else on their way, so many metres before its end.
struct Jump {
    left: f32,
    waited: f32,
    /// Seconds since everything around them has been made.
    settled: Option<f32>,
}

pub struct Story {
    film: Film,
    lines: Vec<Line>,
    /// How the lips go with each of them.
    lips: Vec<Speech>,
    names: HashMap<String, usize>,
    marks: HashMap<String, Frame>,
    motions: Motions,
    set: Set,
    garage: Garage,
    fare: Option<Fare>,
    jump: Option<Jump>,
    band: Band,
    /// What he and one of the cast say to each other while the player has him.
    chat: Chat,
    pub part: Part,
    now: Now,
    pub screen: Screen,
    /// The sun of the part that is going on, and what time it is if a day goes by in it.
    sun: Vec2,
    clock: Option<Clock>,
    /// When he wakes up, after he has gone to bed.
    wakes: Option<Clock>,
    /// What he has paid for in a scene, and what he has got in one.
    owes: Vec<Bill>,
    gains: Vec<Bill>,
    /// Seconds since the key was pressed that skips something.
    held: f32,
    /// He has paid for a scooter.
    rented: bool,
    /// How the last picture was joined to the one before, and seconds since then.
    join: (Join, f32),
    /// How many times wider than high the window is.
    pub shape: f32,
    /// Parts of the island are still being made for the eye.
    pub builds: bool,
}

/// Knows where everything is right now.
struct World<'a> {
    marks: &'a HashMap<String, Frame>,
    set: &'a Set,
    garage: &'a Garage,
    fare: Option<&'a Fare>,
    play: &'a Play,
}

impl World<'_> {
    /// Where whatever takes him along is, on the ground or as if something were screwed to it,
    /// and the heads of both who sit there.
    fn riding(&self, who: &str, part: &str) -> Option<Frame> {
        if let Some(car) = self.play.driving.and_then(|it| self.play.vehicle(self.play.cars[it].key)) {
            return match (who, part) {
                ("car", "mount") => Some(car),
                ("rafael", "head") => self.play.head_at_wheel(),
                _ => None,
            };
        }
        let (fare, ride) = (self.fare?, self.play.ride()?);
        let body = Frame { place: ride.place, turn: ride.turn };
        match (who, part) {
            ("ride", "mount") => Some(body),
            ("ride", _) => Some(Frame { place: body.place - ride.turn * Vec3::Y * self.play.hired()?.kind.ride(), ..body }),
            ("rafael", "head") if ride.aboard => Some(Frame { place: ride.heads[1], ..body.level() }),
            (_, "head") if who == fare.driver => Some(Frame { place: ride.heads[0], ..body.level() }),
            _ => None,
        }
    }
}

impl Known for World<'_> {
    fn find(&self, name: &str) -> Option<Frame> {
        if let Some(it) = self.marks.get(name) {
            return Some(*it);
        }
        if let Some(it) = self.set.thing(name) {
            return Some(it);
        }
        let (who, part) = name.split_once('.').unwrap_or((name, ""));
        if let Some(it) = self.riding(who, part) {
            return Some(it);
        }
        if (who, part) == ("job", "stop") {
            // Whoever stands there looks at the road.
            let (place, road) = self.play.pocket.shift.fetches()?;
            let out = (road - place).normalize_or(Vec2::Y);
            let at = Vec3::new(place.x, self.ground(place), place.y);
            return Some(Frame::standing(at, heading_of(Vec3::new(out.x, 0.0, out.y))));
        }
        if who == "car" {
            return self.garage.car().and_then(|it| self.play.vehicle(it));
        }
        if who == "scooter" {
            return self.garage.scooter().and_then(|it| self.play.vehicle(it));
        }
        if who == "pickup" {
            // The ground below its middle: what lies on its bed is told from there.
            let car = self.play.cars.iter().find(|it| Some(it.key) == self.garage.pickup())?;
            let frame = self.play.vehicle(car.key)?;
            return Some(Frame { place: frame.place - frame.turn * Vec3::Y * (car.kind.ride() + 0.04), ..frame });
        }
        if who == "rafael"
            && let Some(key) = self.play.driving.map(|it| self.play.cars[it].key)
        {
            // At the wheel nobody asks for more than his head.
            return self.play.vehicle(key).map(|it| Frame { place: it.at(Vec3::Y * 0.6), ..it });
        }
        self.set.find(who, part, self.play)
    }

    fn ground(&self, at: Vec2) -> f32 {
        let land = &self.play.around.land;
        land.water(at).unwrap_or(f32::MIN).max(land.ground(at))
    }
}

impl Story {
    pub fn new(book: Book, part: Part) -> Result<Self, String> {
        let mut lines = Vec::new();
        for chapter in &book.lines {
            lines.extend(studio_assets::story::lines(chapter, &book.sounds)?);
        }
        lines.iter_mut().for_each(|it| it.shown = signed(&it.shown));
        let words = |it: &Line| it.track.map_or("", |track| &book.sounds.tracks[track].text);
        let lips = lines.iter().map(|it| Speech::of(words(it), &it.mouth, MOUTH)).collect();
        let names: HashMap<String, usize> = lines.iter().enumerate().map(|(index, it)| (it.id.clone(), index)).collect();
        let film = Film::read(&book.film, |it| names.contains_key(it))?;
        let marks: HashMap<String, [f32; 4]> = serde_json::from_str(&book.marks).map_err(|error| format!("the marks of the story: {error}"))?;
        let standing = |[x, y, z, heading]: [f32; 4]| Frame::standing(Vec3::new(x, y, z), heading.to_radians());
        if let Some(it) = Part::all().find(|it| film.scene(it.id()).is_none() && film.errand(it.id()).is_none()) {
            return Err(format!("the script of the film has no {}", it.id()));
        }
        let mut story = Self {
            film,
            lines,
            lips,
            names,
            marks: marks.into_iter().map(|(name, it)| (name, standing(it))).collect(),
            motions: Motions(book.acts),
            set: Set::new(),
            garage: Garage::default(),
            fare: None,
            jump: None,
            band: Band::new(book.sounds),
            chat: Chat::default(),
            part,
            now: Now::Prepares(0.0),
            screen: Screen { dark: 1.0, ..Screen::default() },
            sun: Vec2::new(262.0, 8.0),
            clock: None,
            wakes: None,
            owes: Vec::new(),
            gains: Vec::new(),
            held: 0.0,
            rented: part == Part::Rental,
            join: (Join::Cut, 0.0),
            shape: WIDE,
            builds: false,
        };
        story.mark_start();
        story.set_clock();
        Ok(story)
    }

    /// Where the player gets him back: beside what he has just paid for, or where he has waited.
    fn mark_start(&mut self) {
        let (mark, by) = if self.rented { ("airport.rented", Vec3::new(0.95, 0.0, -0.1)) } else { ("airport.bench", Vec3::new(0.0, 0.0, 0.7)) };
        if let Some(it) = self.marks.get(mark) {
            let start = Frame { place: it.at(by), ..*it };
            self.marks.insert("start".into(), start);
        }
    }

    /// The time and the sun with which this part begins, or with which he wakes up. If the player has
    /// had him until now, and it is later than that already, his day just goes on.
    fn set_clock(&mut self) {
        let begins = self.film.errand(self.part.id()).and_then(|it| it.day).map(|it| Clock::at(it.from));
        let now = begins.map(|it| self.clock.filter(|now| *now > it).unwrap_or(it));
        self.clock = self.wakes.or(now);
        let (_, _, sun) = self.about(self.part);
        self.sun = self.clock.map(Clock::sun_over).or(sun).unwrap_or(self.sun);
    }

    /// Where Rafael is as this part begins, before anything around him is there.
    pub fn begins_at(&self) -> Option<(Vec3, f32)> {
        let (cast, _, _) = self.about(self.part);
        let stand = cast.iter().find(|it| it.who == "rafael")?.stand.as_ref()?;
        let frame = stand.now(&Marks(&self.marks))?;
        Some((frame.place, frame.heading()))
    }

    /// Which shot of a scene one sees, and how many seconds after its beginning. Nothing
    /// while it is still prepared.
    pub fn moment(&self) -> Option<(usize, f32)> {
        match &self.now {
            Now::Shows(it) => Some((it.course.beat().0, it.course.time)),
            Now::Plays(it) => Some((it.next, it.since)),
            Now::Ends(_) | Now::Prepares(_) => None,
        }
    }

    /// Who is there as a part begins, and where the sun stands.
    fn about(&self, part: Part) -> (&[Deed], &[Extra], Option<Vec2>) {
        let scene = self.film.scene(part.id()).map(|it: &Scene| (&it.cast[..], &it.extras[..], Some(it.sun)));
        let errand = || self.film.errand(part.id()).map(|it: &Errand| (&it.cast[..], &it.extras[..], it.sun.or(it.day.map(|it| Clock::at(it.from).sun_over()))));
        scene.or_else(errand).unwrap_or_default()
    }

    /// Whether something with wheels belongs to the story.
    pub(crate) fn needs(&self, key: u32) -> bool {
        self.garage.needs(key)
    }

    /// Whether the story moves Rafael, and not the player.
    pub fn leads(&self) -> bool {
        !matches!(self.now, Now::Plays(_))
    }

    /// Whether everything has to wait until the surroundings are there.
    pub(crate) fn prepares(&self) -> bool {
        matches!(self.now, Now::Prepares(_))
    }

    /// How the day goes by in this part, if it does.
    fn day(&self) -> Option<script::Day> {
        self.film.errand(self.part.id()).filter(|_| self.clock.is_some())?.day
    }

    /// Whether it gets later by itself.
    pub(crate) fn has_clock(&self) -> bool {
        self.day().is_some()
    }

    /// Whether the player may let the hours fly: not where a night has to last.
    pub(crate) fn may_wait(&self) -> bool {
        self.day().is_some_and(|it| it.until.is_none())
    }

    /// So many seconds more go by, but it gets no later than that hour.
    pub(crate) fn hurry(&mut self, seconds: f32, hour: f32) {
        if let Some(clock) = &mut self.clock {
            clock.hurry(seconds, hour);
            self.sun = clock.sun_over();
        }
    }

    /// Whether nobody from the streets is seen.
    pub(crate) fn is_quiet(&self) -> bool {
        self.leads() && self.film.scene(self.part.id()).is_some_and(|it| it.quiet)
    }

    /// Whether there is nobody in the streets, and no car.
    pub(crate) fn is_empty(&self) -> bool {
        let shot = match &self.now {
            Now::Shows(it) => it.shot,
            _ => None,
        };
        let scene = self.film.scene(self.part.id()).filter(|_| self.leads());
        scene.is_some_and(|it| it.empty || shot.is_some_and(|at| it.shots[at].empty))
    }

    pub(crate) fn wish(&mut self, feet: Vec3) -> Option<Vec2> {
        self.leads().then(|| self.set.wish(feet))
    }

    /// Everything goes on for `seconds`, after the physics.
    pub(crate) fn go_on(&mut self, play: &mut Play, seconds: f32, controls: &Controls) {
        self.band.go_on(seconds);
        self.join.1 += seconds;
        self.garage.go_on(play, seconds);
        let skips = self.skips(controls, seconds);
        match std::mem::replace(&mut self.now, Now::Prepares(0.0)) {
            Now::Ends(part) => {
                self.screen.dark = approach(self.screen.dark, 1.0, seconds / DARKENS);
                self.move_set(play, seconds);
                if self.screen.dark < 1.0 {
                    self.now = Now::Ends(part);
                } else {
                    self.begin(part, play);
                }
            }
            Now::Prepares(waited) => self.prepare(waited, play, seconds),
            Now::Shows(filming) => self.film(filming, skips, play, seconds),
            Now::Plays(roaming) => self.roam(roaming, skips, play, seconds),
        }
        self.write(seconds);
    }

    /// Whether the key has been held for long enough. It has to be let go before it counts
    /// again.
    fn skips(&mut self, controls: &Controls, seconds: f32) -> bool {
        let before = self.held;
        self.held = if controls.space { before + seconds } else { 0.0 };
        self.screen.skips = if self.held < HOLDS { self.held / HOLDS } else { 0.0 };
        before < HOLDS && self.held >= HOLDS
    }

    /// It gets dark, and then another part begins.
    fn end(&mut self, part: Part) {
        self.band.stop();
        self.chat = Chat::default();
        self.now = Now::Ends(part);
    }

    /// In the dark: everybody leaves, and Rafael goes to where the next part begins.
    fn begin(&mut self, part: Part, play: &mut Play) {
        self.part = part;
        self.set = Set::new();
        (self.fare, self.jump) = (None, None);
        play.cancel_ride();
        play.autopilot = None;
        self.now = Now::Prepares(0.0);
        let pins = std::mem::take(&mut self.screen.pins);
        self.screen = Screen { dark: 1.0, bars: self.screen.bars, pins, ..Screen::default() };
        self.mark_start();
        self.set_clock();
        if let Some((place, facing)) = self.begins_at() {
            play.bring_to(place, facing);
        }
    }

    /// Waits until the ground is there, and lets everybody take their places on it.
    fn prepare(&mut self, waited: f32, play: &mut Play, seconds: f32) {
        self.screen.loads = waited > 1.5;
        self.now = Now::Prepares(waited + seconds);
        if !play.is_there() || waited < LOOKS || self.builds && waited < PATIENCE {
            return;
        }
        self.screen.loads = false;
        play.told_to_wear(self.part.wears(), false);
        self.garage.arrange(self.part, self.rented, &self.marks, play);
        play.pocket.hire(self.part >= Part::Earn, (self.part == Part::Earn).then_some(INSTALLS));
        for it in self.numbers() {
            play.pocket.meets(&it.name, &it.about);
        }
        match self.part {
            Part::Bike => play.pocket.rode_with(true),
            Part::Car => play.pocket.rode_with(false),
            _ => {}
        }
        let (cast, extras, _) = self.about(self.part);
        let (cast, extras) = (cast.to_vec(), extras.to_vec());
        for deed in &cast {
            self.hear(deed, play);
        }
        let places: Vec<[Option<Frame>; 3]> = {
            let world = self.world(play);
            let now = |it: &Place| it.now(&world);
            extras.iter().map(|it| [now(&it.at), it.face.as_ref().and_then(now), it.walk.as_ref().and_then(now)]).collect()
        };
        self.set.fill(&extras, &places, play);
        let called = self.film.scene(self.part.id()).and_then(|it| it.ride.clone());
        if called.is_some_and(|it| !self.call(&it, play)) {
            // Nobody finds a way there. The story goes on where it would have ended.
            return self.end(self.part.next());
        }
        let drive = self.film.scene(self.part.id()).and_then(|it| it.drive.clone());
        if drive.is_some_and(|it| !self.set_off(&it, play)) {
            return self.end(self.part.next());
        }
        self.now = if let Some(scene) = self.film.scene(self.part.id()) {
            let course = Course::of(scene.shots.iter().map(Beat::from), &self.lines, &self.names);
            Now::Shows(Filming { course, shot: None, operator: Operator::default(), waited: 0.0 })
        } else {
            if let Some(errand) = self.film.errand(self.part.id()) {
                errand.music.iter().for_each(|it| self.band.play(it, 0.0));
                self.band.hush(errand.hush);
            }
            play.watched = None;
            self.screen.cut = true;
            for it in std::mem::take(&mut self.owes) {
                // Whoever has less than that gives what he has.
                play.pocket.purse.pay(&it.what, it.rusos.min(play.pocket.purse.rusos()));
            }
            for it in std::mem::take(&mut self.gains) {
                play.pocket.purse.earn(&it.what, it.rusos);
            }
            Now::Plays(Roaming::begin(self.wakes.take()))
        };
    }

    /// Somebody comes along the road for him. Returns whether there is one.
    fn call(&mut self, called: &Called, play: &mut Play) -> bool {
        let world = self.world(play);
        let Some((at, to)) = called.at.now(&world).zip(called.to.now(&world)) else { return false };
        self.fare = Some(Fare { driver: called.driver.clone(), told: Told::default() });
        play.order(if called.bike { Ride::Bike } else { Ride::Car }, &called.driver, at.place, to.place)
    }

    /// He sits at the wheel of Bobby's car and drives. Returns whether there is a way.
    fn set_off(&mut self, drive: &Drive, play: &mut Play) -> bool {
        let world = self.world(play);
        let ends = drive.from.now(&world).zip(drive.to.now(&world));
        let Some(((from, to), car)) = ends.zip(self.garage.car()) else { return false };
        play.drive_along(car, from.place, to.place.xz())
    }

    fn world<'a>(&'a self, play: &'a Play) -> World<'a> {
        World { marks: &self.marks, set: &self.set, garage: &self.garage, fare: self.fare.as_ref(), play }
    }

    /// Whether that has happened by now.
    fn has(until: Until, play: &Play) -> bool {
        play.ride().is_none_or(|it| match until {
            Until::Waits => it.stage != Stage::Comes,
            Until::Rides => it.stage == Stage::Rides,
            Until::There => it.there,
            Until::Off => matches!(it.stage, Stage::Waits | Stage::Leaves),
        })
    }

    /// How far a scene goes on in this frame: not at all while they are brought somewhere else,
    /// and not beyond a shot that still waits for something.
    fn paces(&mut self, filming: &mut Filming, until: Option<Until>, play: &mut Play, seconds: f32) -> f32 {
        if let Some(jump) = &mut self.jump {
            jump.waited += seconds;
            let there = play.is_there() && !self.builds || jump.waited > PATIENCE;
            match &mut jump.settled {
                Some(settled) if *settled > SETTLES => self.jump = None,
                Some(settled) => *settled += seconds,
                None if there => {
                    // They have gone on meanwhile.
                    if !play.drive_on_from(jump.left, true) {
                        play.jump_ahead(jump.left);
                    }
                    jump.settled = Some(0.0);
                }
                None => {}
            }
            self.join.1 = 0.0;
            return 0.0;
        }
        if until.is_none_or(|it| filming.waited > PATIENCE || Self::has(it, play)) {
            return seconds;
        }
        let within = filming.course.within(seconds);
        filming.waited += seconds - within;
        within
    }

    /// Somebody or something does what the script says.
    fn hear(&mut self, deed: &Deed, play: &mut Play) {
        if deed.who == "ride" {
            match deed.act.as_deref() {
                Some("gets_on") => _ = play.get_on(),
                Some("gets_off") => _ = play.get_off(),
                Some("leaves") => play.send_away(),
                _ => {}
            }
            if let Some(left) = deed.left.filter(|it| play.jump_ahead(*it)) {
                self.jump = Some(Jump { left, waited: 0.0, settled: None });
            }
            return;
        }
        if let Some(fare) = self.fare.as_mut().filter(|it| it.driver == deed.who) {
            fare.told.hear(deed, &self.film.moods);
            return;
        }
        if deed.who == "car" {
            if let Some(left) = deed.left.filter(|it| play.drive_on_from(*it, false)) {
                self.jump = Some(Jump { left, waited: 0.0, settled: None });
            }
            deed.open.into_iter().for_each(|it| self.garage.open(it, deed.seconds));
            deed.lit.into_iter().for_each(|it| self.garage.light(it, deed.seconds));
            let (stand, glide) = {
                let world = self.world(play);
                let now = |it: &Option<Place>| it.as_ref().and_then(|it| it.now(&world));
                (now(&deed.stand), now(&deed.glide))
            };
            if let Some(at) = stand {
                self.garage.stand(at, play);
            }
            if let Some(to) = glide {
                self.garage.roll(to, deed.seconds, deed.ease, play);
            }
            return;
        }
        if let Some(wears) = deed.wears.as_ref().filter(|_| deed.who == "rafael") {
            play.told_to_wear(usize::from(wears == "shirt"), true);
        }
        let places = Where::of(deed, &self.world(play));
        if deed.who == "rafael" && deed.act.as_deref() == Some("board") {
            play.enter = true;
            return;
        }
        if deed.who == "rafael"
            && play.driving.is_some()
            && let Some(act) = &deed.act
        {
            // At a wheel he can do only this.
            play.wheel.bows = act == "bow";
            let rest = Deed { act: None, ..deed.clone() };
            return self.set.hear(&rest, places, &self.film.moods, play);
        }
        self.set.hear(deed, places, &self.film.moods, play);
    }

    /// Everybody goes on, and whoever speaks moves their lips.
    fn move_set(&mut self, play: &mut Play, seconds: f32) {
        let course = match &self.now {
            Now::Shows(it) => Some(&it.course),
            Now::Plays(it) => it.talk.as_ref(),
            _ => None,
        };
        let said = course.and_then(|it| it.says().map(|said| (said.line, it.time - said.begins))).or_else(|| self.chat.line());
        let world = self.world(play);
        let (mut gazes, carried) = (self.set.gazes(&world), self.set.carried(&world));
        // Whoever he speaks to looks at him.
        let (heeds, him) = (self.chat.heeds(), world.find("rafael.head").map(|it| it.place));
        if let Some(gaze) = heeds.and_then(|it| gazes.get_mut(1 + it.0)) {
            *gaze = him.or(*gaze);
        }
        let voice = said.map(|(line, since)| {
            let about = &self.lines[line];
            let place = (!about.phone).then(|| world.find(&format!("{}.head", about.who))).flatten();
            Voice { line, since, place: place.map(|it| it.place) }
        });
        // Where both of them look who ride along together.
        let looks = self.fare.as_ref().map(|fare| {
            let gaze = |told: &Told, other: &str| match &told.gaze {
                Some(it) if it.names().any(|it| it.split('.').next() == Some(other)) => Gaze::Other,
                Some(it) => it.now(&world).map_or(Gaze::Free, |it| Gaze::At(it.place)),
                None => Gaze::Free,
            };
            (gaze(&fare.told, "rafael"), gaze(&self.set.lead.told, &fare.driver))
        });
        self.band.speak(voice);
        let lines = &self.lines;
        let speaks = |who: &str| said.filter(|(line, _)| lines[*line].who == who && !lines[*line].phone);
        let forms = |who: &str| speaks(who).and_then(|(line, since)| self.lips[line].at(since));
        let mouth = |who: &str| {
            let open = speaks(who).map_or(0.0, |(line, since)| opens(&lines[line], since));
            // For an "m" the lips meet, however loud it is.
            open * forms(who).map_or(1.0, |it| 1.0 - it.y * it.y)
        };
        if let Some((fare, (driver, player))) = self.fare.as_ref().zip(looks) {
            play.look_along(driver, player);
            if let Some(mien) = play.driver_mien() {
                fare.told.face(mien, mouth(&fare.driver));
            }
        }
        if let Some(mien) = play.face_mut() {
            self.set.lead.told.face(mien, mouth("rafael"));
        }
        play.form_lips(forms("rafael"));
        // His eyes stay on what his head turns to.
        play.watch_with_eyes(gazes.first().copied().flatten());
        self.set.attend(heeds, him);
        self.set.go_on((&gazes, &carried), &self.motions, mouth, play, seconds);
        self.set.splash(&self.motions, play, seconds);
        if let Some(it) = self.set.lead.lands.take() {
            play.stands(it);
        }
    }

    /// What is due in a part of the script: deeds, sounds, and what the phone shows.
    fn run(&mut self, due: [Vec<(usize, usize)>; 3], beats: &[(Vec<Deed>, Vec<script::Cue>, Vec<Rings>)], play: &mut Play) {
        let [deeds, sounds, rings] = due;
        for (beat, index) in deeds {
            self.hear(&beats[beat].0[index].clone(), play);
        }
        for (beat, index) in sounds {
            let cue = &beats[beat].1[index];
            let place = cue.of.as_ref().and_then(|it| it.now(&self.world(play)));
            self.band.sound(cue, place.map(|it| it.place));
        }
        for (beat, index) in rings {
            let it = &beats[beat].2[index];
            let phone = Phone { from: it.from.clone(), text: it.text.clone(), call: it.call, since: 0.0 };
            self.screen.phone = (!it.from.is_empty()).then_some(phone);
        }
    }

    /// A scene goes on, shot after shot.
    fn film(&mut self, mut filming: Filming, skips: bool, play: &mut Play, seconds: f32) {
        let Some(scene) = self.film.scene(self.part.id()).cloned() else { return self.end(self.part.next()) };
        let until = filming.shot.and_then(|it| scene.shots[it].until);
        let goes = self.paces(&mut filming, until, play, seconds);
        let due = filming.course.go_on(if filming.shot.is_none() { 0.0 } else { goes });
        let (number, share) = filming.course.beat();
        let shot = &scene.shots[number];
        if filming.shot != Some(number) {
            (filming.shot, filming.waited) = (Some(number), 0.0);
            filming.operator.cut();
            self.screen.cut = true;
            self.join = (shot.join, 0.0);
            self.set.thin_out(number);
            shot.hush.into_iter().for_each(|it| self.band.hush(it));
            shot.music.iter().filter(|it| it.at <= 0.0).for_each(|it| self.band.play(it, filming.enters(it)));
        }
        let (since, left) = filming.course.around();
        let now = |it: &&Music| it.at > 0.0 && (it.at..it.at + seconds).contains(&since);
        shot.music.iter().filter(now).for_each(|it| self.band.play(it, filming.enters(it)));
        let beats: Vec<_> = scene.shots.iter().map(|it| (it.does.clone(), it.sounds.clone(), it.phone.clone())).collect();
        self.run(due, &beats, play);
        let over = filming.course.is_over();
        self.light(&scene, number, &filming.course);
        // Cuts in the script hide what the sun does between two shots.
        self.screen.title = shot.title.as_ref().and_then(|it| Some((it.clone(), it.since(since)?)));
        self.screen.logo = shot.logo.map(|it| since - it).filter(|it| *it >= 0.0);
        let comes = match self.join.0 {
            Join::Black(seconds) => 1.0 - self.join.1 / seconds.max(0.01),
            _ => 0.0,
        };
        self.screen.dissolve = match self.join.0 {
            Join::Dissolve(seconds) => (1.0 - self.join.1 / seconds.max(0.01)).clamp(0.0, 1.0),
            _ => 0.0,
        };
        let goes = if shot.out > 0.0 { 1.0 - left / shot.out } else { 0.0 };
        self.screen.dark = shot.dark.max(comes).max(goes).clamp(0.0, 1.0);
        if self.jump.is_some() {
            self.screen.dark = 1.0;
        }
        (self.screen.stops, self.screen.clear) = (shot.stops, shot.clear);
        // The name of the game has the whole window.
        self.screen.bars = approach(self.screen.bars, f32::from(self.screen.logo.is_none()), seconds / BARS);
        if self.screen.dark >= 0.99 && self.screen.logo.is_none() {
            self.screen.bars = 1.0;
        }
        self.now = Now::Shows(filming);
        self.move_set(play, seconds);
        let Now::Shows(filming) = std::mem::replace(&mut self.now, Now::Prepares(0.0)) else { unreachable!("it was just put there") };
        let mut filming = filming;
        self.screen.framed = self.screen.bars >= 1.0;
        let shape = if self.screen.framed { WIDE } else { self.shape };
        if let Some(it) = filming.operator.film(shot, share, shape, &self.world(play), seconds) {
            play.watched = Some(it.view);
            self.screen.sharp = (it.blur > 0.0).then_some(Sharp { metres: it.focus, blur: it.blur });
            let car = shot.along && shot.eye.names().any(|it| it.starts_with("car."));
            self.screen.company = car.then(|| self.world(play).find("car")).flatten().map(|it| it.place);
        }
        self.now = Now::Shows(filming);
        if over || skips {
            self.owes.extend(scene.pays.iter().cloned());
            self.gains.extend(scene.earns.iter().cloned());
            self.end(self.part.next());
        }
    }

    /// The sun goes its way through a scene, or jumps with a cut.
    fn light(&mut self, scene: &Scene, number: usize, course: &Course) {
        let set = scene.shots[..=number].iter().rev().find_map(|it| it.sun);
        let whole = (course.time / course.ends.max(0.01)).clamp(0.0, 1.0);
        self.sun = set.unwrap_or_else(|| scene.sun.lerp(scene.sun_to.unwrap_or(scene.sun), whole));
    }

    /// Adds all things of the story to what moves.
    pub(crate) fn build(&mut self, play: &Play, mesh: &mut Mesh, movers: &mut Vec<Mover>) {
        self.set.build(&self.motions, play, mesh, movers);
    }

    /// What it has in the water.
    pub(crate) fn dips(&self, land: &Land, time: f32) -> impl Iterator<Item = Dip> {
        self.set.wash.dips(land, time)
    }

    /// How far a part of some building is open or lit, from 0 to 1, if the scene says something
    /// about it: `tail`, the lights in the roof of Merak, `kitchen`, its back door,
    /// `shutter`, that of the ticket window in the harbour, and what `moving` has a name for.
    pub fn share(&self, name: &str) -> Option<f32> {
        self.set.share(name)
    }

    /// What shines in a scene, besides what the island has anyway.
    pub fn lamps(&self) -> Vec<Lamp> {
        self.set.lamps().collect()
    }

    /// Adds its cast to those who are drawn.
    pub(crate) fn show(&self, passers: &mut Passers) {
        self.set.show(passers);
    }

    /// Whether it has music of its own now, and whether somebody in it speaks.
    pub(crate) fn plays_music(&self) -> bool {
        self.band.plays_music()
    }

    pub(crate) fn speaks(&self) -> bool {
        self.band.speaks()
    }

    /// Mixes what is heard of it with everything else.
    pub(crate) fn mix(&mut self, heard: &mut Heard, view: &View) {
        self.band.mix(heard, view, &self.lines);
    }

    /// What the subtitle says, and where the sun stands.
    fn write(&mut self, seconds: f32) {
        let course = match &self.now {
            Now::Shows(it) => Some(&it.course),
            Now::Plays(it) => it.talk.as_ref(),
            _ => None,
        };
        self.screen.subtitle = course.and_then(|course| {
            let spoken = course.shows()?;
            let line = &self.lines[spoken.line];
            Some((line.name.clone(), subtitle::part(line, course.time - spoken.begins).into()))
        });
        self.screen.sun = Some(Sun { azimuth: self.sun.x, elevation: self.sun.y });
        self.screen.hour = self.clock.map(Clock::hour);
        if let Some(phone) = &mut self.screen.phone {
            phone.since += seconds;
        }
    }
}

/// Only knows the marks, as long as nothing else is there.
struct Marks<'a>(&'a HashMap<String, Frame>);

impl Known for Marks<'_> {
    fn find(&self, name: &str) -> Option<Frame> {
        self.0.get(name).copied()
    }

    fn ground(&self, _: Vec2) -> f32 {
        0.0
    }
}

impl Play {
    /// Tells the story from now on.
    pub fn tell(&mut self, story: Story) {
        self.story = Some(story);
    }

    pub fn story(&self) -> Option<&Story> {
        self.story.as_ref()
    }

    pub fn story_mut(&mut self) -> Option<&mut Story> {
        self.story.as_mut()
    }

    pub(crate) fn move_story(&mut self, seconds: f32, controls: &Controls) {
        let Some(mut story) = self.story.take() else { return };
        story.go_on(self, seconds, controls);
        self.ticket_window = story.share("shutter").unwrap_or(1.0);
        self.moving.hear(|name| story.share(name));
        self.story = Some(story);
    }

    /// Puts Rafael somewhere else, on his feet, far away from where he was.
    fn bring_to(&mut self, place: Vec3, facing: f32) {
        (self.driving, self.boarding) = (None, None);
        self.person.put(place, facing);
        self.around.ground_now(place);
        self.follow.aim = Vec2::new(facing, -0.12);
    }

    /// Puts him down somewhere close by, for looking at places without going there.
    pub fn put_down(&mut self, at: Vec2, facing: f32) {
        // Over the sea he stands on the quay and not below it.
        let land = &self.around.land;
        let height = land.ground(at).max(land.water(at).unwrap_or(f32::MIN));
        let place = Vec3::new(at.x, height, at.y);
        let ground = self.surface_below(place + Vec3::Y * 2.5).unwrap_or(place);
        self.bring_to(ground, facing);
    }

    /// Puts him on his feet where a motion has left him.
    fn stands(&mut self, frame: Frame) {
        self.person.put(set::ground_at(self, frame.place), frame.heading());
        if let Some(body) = &mut self.body {
            body.appear(&self.person);
        }
    }

    /// Whether everything around him has been made.
    pub(crate) fn is_there(&self) -> bool {
        self.started && self.around.is_ready(self.person.feet)
    }

    /// Where a car or a scooter is as it is drawn.
    fn vehicle(&self, key: u32) -> Option<Frame> {
        let (place, turn) = self.cars.iter().find(|it| it.key == key)?.shown((self.behind / STEP).clamp(0.0, 1.0));
        Some(Frame { place, turn })
    }

    /// How he is drawn in the story, who would stand like that without it. Nothing if he is
    /// not seen at all.
    pub(crate) fn acted(&self, now: Mat4, bones: &[[Vec4; 2]]) -> Option<(Mat4, Vec<[Vec4; 2]>)> {
        let lead = self.story.as_ref().map(|it| &it.set.lead);
        if lead.is_some_and(Lead::is_away) {
            return None;
        }
        let drawn = lead.and_then(|it| it.drawn.as_ref()).map(|it| (it.now, it.bones.clone()));
        Some(drawn.unwrap_or_else(|| (now, bones.to_vec())))
    }
}
