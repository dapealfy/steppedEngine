//! What somebody with a ticket sees of the fire dance: a film. The camera leaves him at the counter while the hours fly until
//! it begins. Then he sits among the others, and one sees the dance from one place after the other, and him in between. Once
//! those who have danced are gone he stands at the counter again.
//!
//! The show waits for nobody, so what one sees of it follows from its seconds alone. From where, and for how long, is written
//! down in assets/town/kecak/film.json. For trying something out, a file that is named in KECAK_FILM takes the place of that.

use std::sync::LazyLock;

use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles, Vec4, vec2, vec3};
use serde::Deserialize;
use studio_assets::acts::Act;
use studio_core::cliff_temple::{ARENA, SEATS, TIER};

use super::{BEGINS, HOUR};
use crate::crowd::kecak_ways::{self as ways, DEEP, OWN, TO_GATE, TO_SEATS};
use crate::crowd::{AT_ONCE, Looks, Streets};
use crate::math::approach;
use crate::story::{Frame, Known, Operator, Screen, Sharp, Shot, WIDE, lens_of};
use crate::{Controls, Play};

/// The hours fly for so many seconds, which begins softly, and in the last of them it gets dark.
const FLIES: f32 = 5.4;
const SOFT: f32 = 1.2;
/// The later it is, the slower they fly, so that one sees the sun go down. For each hour that is left it is a little more, or
/// one would see nothing of that after a whole day.
const SLOWS: [f32; 2] = [1.5, 0.1];
/// Seconds in which the black bars come in, and in which it gets dark and light again.
const BARS: f32 = 0.7;
const DARKENS: f32 = 0.45;
const LIGHTENS: f32 = 0.6;
/// It stays dark for so many seconds at least and at most, until everything is there around him.
const DARK: [f32; 2] = [0.35, 6.0];
/// He leaves early after so many seconds of holding the key for it.
const HOLDS: f32 = 0.9;
/// At which second of the show he sits down, and when he gets up again, or a little before that.
const SITS: f32 = 0.9;
const RISES: f32 = 147.0;
/// The place that he moves around as he sits down is so far before the edge of his seat, and his feet are so far before it,
/// in metres.
const BEFORE: f32 = 0.12;
const FEET: f32 = 0.28;
/// Between his eyes while he sits, in his own frame.
const EYES: Vec3 = vec3(0.0, 1.12, -0.05);
/// Everybody claps while these seconds go by, and he does so as well.
const APPLAUSE: [[f32; 2]; 3] = [[61.9, 66.6], [106.2, 110.8], [112.6, 125.0]];
/// And here he is amazed: the fire, and the kicks.
const MARVELS: [f32; 2] = [77.2, 106.0];

#[derive(Deserialize)]
struct Script {
    #[expect(dead_code, reason = "for whoever reads it")]
    about: String,
    flies: Shot,
    /// One after the other. All their seconds together are those of the show.
    shows: Vec<Shot>,
}

static SCRIPT: LazyLock<Script> = LazyLock::new(|| {
    let other = std::env::var_os("KECAK_FILM").and_then(|it| std::fs::read_to_string(it).ok());
    let own = include_str!("../../../../assets/town/kecak/film.json");
    serde_json::from_str(other.as_deref().unwrap_or(own)).expect("the film of the dance can be read")
});

impl Script {
    /// Which shot one sees at a second of the show, and how much of it is over. None after the last one.
    fn at(&self, time: f32) -> Option<(usize, f32)> {
        let mut since = time.max(0.0);
        self.shows.iter().enumerate().find_map(|(index, shot)| {
            let share = since / shot.seconds;
            since -= shot.seconds;
            (share < 1.0).then_some((index, share))
        })
    }
}

/// How much of something there is that goes on from one second to another one.
fn during(time: f32, [from, until]: [f32; 2]) -> f32 {
    let share = ((time - from) / 0.5).min((until - time) / 0.5).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// How many hours it is until the next show begins.
fn hours_left(hour: f32) -> f32 {
    (BEGINS - hour).rem_euclid(24.0)
}

/// The middle of the stage. Ahead is the gate.
fn stage() -> Frame {
    Frame::standing(ways::middle().extend(ARENA).xzy(), TO_GATE)
}

/// The floor so far before the edge of his seat.
fn seat(before: f32) -> Frame {
    let (row, turn) = OWN;
    let at = ways::spot(SEATS[0] + DEEP * row as f32 - before, turn);
    let place = ways::middle() + at;
    Frame::standing(vec3(place.x, ARENA + TIER * row as f32, place.y), ways::facing(at, Vec2::ZERO))
}

/// Knows where everything is that the shots are about.
struct Places<'a> {
    /// The camera of the game when the film began.
    here: Frame,
    streets: Option<&'a Streets>,
    /// Between his eyes right now.
    face: Option<Vec3>,
}

impl Known for Places<'_> {
    fn find(&self, name: &str) -> Option<Frame> {
        let head = Frame { place: seat(BEFORE).at(EYES), ..seat(BEFORE) };
        match name {
            "here" => Some(self.here.level()),
            "here.way" => Some(self.here),
            "stage" => Some(stage()),
            "rafael.head" => Some(head),
            "rafael.face" => Some(Frame { place: self.face?, ..head }),
            _ => {
                let dance = self.streets?.dance.as_ref()?;
                Some(Frame::standing(dance.face_of(name.strip_suffix(".head")?)?, TO_SEATS))
            }
        }
    }

    fn ground(&self, at: Vec2) -> f32 {
        ways::ground(at - ways::middle())
    }
}

/// How far it is. All of them count the seconds since then.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Now {
    Flies(f32),
    /// He sits there.
    Shows(f32),
    /// He is back where he was.
    Returns(f32),
}

pub(crate) struct Film {
    now: Now,
    /// How many hours were left until the show a moment ago. None as soon as it has begun.
    left: Option<f32>,
    /// Where he stood at the counter, and which way he faced.
    from: (Vec3, f32),
    here: Frame,
    /// The first shot, whose lens sees as much at first as the camera of the game.
    flight: Shot,
    pub screen: Screen,
    operator: Operator,
    shot: Option<usize>,
    /// For how many seconds he has held the key to leave early. None until he has let go of it once.
    held: Option<f32>,
    leaves: bool,
    /// Sits down, sits, and gets up, and how far he has turned his head by then.
    acts: Option<[Act; 3]>,
    looks: Looks,
    fresh: bool,
    /// How he is drawn on his seat, and where his eyes are there.
    acted: Option<(Mat4, Vec<[Vec4; 2]>)>,
    face: Option<Vec3>,
}

impl Film {
    /// It begins where the player looks at him right now, through a window that is `shape` times as wide as it is high.
    pub fn new(play: &mut Play, shape: f32) -> Self {
        play.carry(None);
        play.cancel_ride();
        let view = play.view();
        let level = Frame::standing(view.eye, view.heading);
        let mut flight = SCRIPT.flies.clone();
        flight.lens = lens_of(view.fov, shape);
        Self {
            now: Now::Flies(0.0),
            left: Some(hours_left(play.hour)),
            from: (play.person.feet, play.person.facing),
            here: Frame { turn: level.turn * Quat::from_rotation_x(-view.pitch), ..level },
            flight,
            screen: Screen::default(),
            operator: Operator::default(),
            shot: None,
            held: None,
            leaves: false,
            acts: play.pocket.sits(),
            looks: Looks::default(),
            fresh: true,
            acted: None,
            face: None,
        }
    }

    /// One only watches. As soon as it gets light around him at the counter the player has him again.
    pub fn leads(&self) -> bool {
        !matches!(self.now, Now::Returns(_)) || self.screen.dark >= 1.0
    }

    /// Whether he sits there, so that one hears it as from his seat.
    pub fn is_there(&self) -> bool {
        matches!(self.now, Now::Shows(_))
    }

    /// How he is drawn on his seat.
    pub fn acted(&self) -> Option<(Mat4, Vec<[Vec4; 2]>)> {
        self.acted.clone()
    }

    /// How many times faster than usual the clock runs at that hour, so that the show begins when the camera is there, and at
    /// which hour it stops doing that.
    pub fn hurries(&self, hour: f32) -> Option<(f32, f32)> {
        let (Now::Flies(since), Some(_)) = (self.now, self.left) else { return None };
        let left = hours_left(hour);
        let begins = (since / SOFT).min(1.0);
        let hours = begins * begins * (3.0 - 2.0 * begins) * (SLOWS[0] + SLOWS[1] * left) * left / (FLIES - since).max(0.04);
        // A clock that has just gone past an hour does not run around to it once more. So whoever comes as soon as a show has
        // begun gets to the next one by way of the morning.
        Some((hours * HOUR, if left > 12.0 { BEGINS - 12.0 } else { BEGINS }))
    }

    /// Goes on, and tells whether there is any more of it.
    pub fn go_on(&mut self, play: &mut Play, controls: &Controls, shape: f32, seconds: f32) -> bool {
        if play.story.as_ref().is_some_and(|it| it.leads()) {
            // The story has pictures of its own, and takes him from where he was.
            if !matches!(self.now, Now::Returns(_)) {
                self.goes_back(play);
            }
            return false;
        }
        match self.now {
            Now::Flies(since) => self.flies(play, since + seconds, shape, seconds),
            Now::Shows(since) => self.shows(play, controls, since + seconds, seconds),
            Now::Returns(since) => {
                self.now = Now::Returns(since + seconds);
                if since > DARK[0] && play.is_there() || since > DARK[1] {
                    self.screen.dark = approach(self.screen.dark, 0.0, seconds / LIGHTENS);
                }
                return self.screen.dark > 0.0;
            }
        }
        true
    }

    fn flies(&mut self, play: &mut Play, since: f32, shape: f32, seconds: f32) {
        self.now = Now::Flies(since);
        // At six o'clock nothing is left, and a moment later almost a whole day until the next time.
        let left = hours_left(play.hour);
        self.left = self.left.filter(|before| left > 1e-5 && left < before + 0.01).map(|_| left);
        self.screen.bars = approach(self.screen.bars, 1.0, seconds / BARS);
        self.screen.framed = self.screen.bars >= 1.0;
        self.screen.dark = ((since - FLIES + DARKENS) / DARKENS).clamp(0.0, 1.0);
        let shot = self.flight.clone();
        self.looks_at(play, &shot, since / FLIES, shape, seconds);
        if self.screen.dark < 1.0 {
            return;
        }
        if self.left.is_none() {
            // It is dark by now, and the first singers run.
            self.now = Now::Shows(0.0);
            (self.screen.bars, self.screen.framed) = (1.0, true);
            self.stays_there(play);
        } else if since > FLIES + DARK[1] {
            // The clock stands still after all. Nobody waits in the dark for an evening that never comes.
            self.goes_back(play);
        }
    }

    fn shows(&mut self, play: &mut Play, controls: &Controls, since: f32, seconds: f32) {
        self.now = Now::Shows(since);
        // Nobody else can let it end before its time.
        let time = play.since_the_show().unwrap_or(f32::MAX);
        let beat = SCRIPT.at(time);
        self.leaves |= beat.is_none() || self.held.is_some_and(|it| it >= HOLDS);
        self.held = if controls.space { self.held.map(|it| it + seconds) } else { Some(0.0) };
        self.screen.skips = self.held.map_or(0.0, |it| (it / HOLDS).min(1.0));
        if play.person.feet.xz().distance(seat(FEET).place.xz()) > 0.3 {
            self.stays_there(play);
        }
        self.sits(play, time.min(RISES + 9.0), seconds);
        let mut goes = 0.0;
        if let Some((number, share)) = beat {
            let shot = &SCRIPT.shows[number];
            if self.shot.replace(number) != Some(number) {
                self.operator.cut();
                play.cuts = true;
            }
            self.looks_at(play, shot, share, WIDE, seconds);
            if shot.out > 0.0 {
                goes = 1.0 - (1.0 - share) * shot.seconds / shot.out;
            }
        }
        let comes = if play.is_there() || since > DARK[1] { 0.0 } else { self.screen.dark };
        self.screen.dark = if self.leaves { approach(self.screen.dark, 1.0, seconds / DARKENS) } else { approach(self.screen.dark, comes, seconds / LIGHTENS).max(goes) };
        if self.leaves && self.screen.dark >= 1.0 {
            self.goes_back(play);
        }
    }

    /// Whoever moves him on his feet, he stands before his seat.
    fn stays_there(&self, play: &mut Play) {
        let there = seat(FEET);
        put(play, there.place, there.heading());
    }

    /// He stands at the counter again, as if he had just bought the ticket.
    fn goes_back(&mut self, play: &mut Play) {
        let (feet, facing) = self.from;
        put(play, feet, facing);
        play.watched = None;
        play.watch_with_eyes(None);
        (play.expression.mien.smile, play.expression.mien.brows) = (0.0, 0.0);
        play.cuts = true;
        self.acted = None;
        self.screen = Screen { dark: 1.0, ..Screen::default() };
        self.now = Now::Returns(0.0);
    }

    /// Looks at everything as a shot has it.
    fn looks_at(&mut self, play: &mut Play, shot: &Shot, share: f32, shape: f32, seconds: f32) {
        let known = Places { here: self.here, streets: play.streets.as_ref(), face: self.face };
        let shape = if self.screen.framed { WIDE } else { shape };
        // Whoever has gone already is not looked for: the camera stays as it is.
        if let Some(it) = self.operator.film(shot, share, shape, &known, seconds) {
            play.watched = Some(it.view);
            self.screen.sharp = (it.blur > 0.0).then_some(Sharp { metres: it.focus, blur: it.blur });
        }
    }

    /// What he does on his seat at a second of the show: he sits down, looks at whoever dances, claps, and gets up.
    fn sits(&mut self, play: &mut Play, time: f32, seconds: f32) {
        let star = play.streets.as_ref().and_then(|it| it.dance.as_ref()).map_or(stage().at(1.2 * Vec3::Y), |it| it.star());
        let claps = APPLAUSE.into_iter().map(|it| during(time, it)).fold(0.0, f32::max);
        let marvels = during(time, MARVELS);
        play.watch_with_eyes(Some(star));
        let mien = &mut play.expression.mien;
        (mien.smile, mien.brows) = (0.22 + 0.4 * claps - 0.1 * marvels, 0.45 * marvels);
        let (Some(body), Some([down, rests, up])) = (&play.body, &self.acts) else { return };
        // He gets up as soon as he has come around once more: then he sits as he did at first.
        let seated = SITS + down.seconds;
        let rises = seated + rests.seconds * ((RISES - seated) / rests.seconds).floor();
        let mut pose = if time < seated {
            down.at(time - SITS)
        } else if time < rises {
            rests.at(time - seated)
        } else {
            up.at(time - rises)
        };
        let frame = seat(BEFORE);
        let now = Mat4::from_rotation_translation(frame.turn, frame.place);
        let within = if std::mem::take(&mut self.fresh) { AT_ONCE } else { seconds };
        body.gazes(&mut pose, now, Some(star), &mut self.looks, within);
        body.claps(&mut pose, time, claps);
        self.face = body.eyes(&body.placed(&pose, now));
        let acted = body.acts(pose, now, body.frame(play.person.feet, play.person.facing), 1.0);
        self.acted = Some((acted.now, acted.bones));
    }
}

/// He is there from now on, on his feet.
fn put(play: &mut Play, feet: Vec3, facing: f32) {
    play.stand_up();
    play.person.put(feet, facing);
    play.around.ground_now(feet);
    play.follow.aim = vec2(facing, -0.12);
    if let Some(body) = &mut play.body {
        body.appear(&play.person);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_shots_last_until_all_who_danced_are_gone() {
        let script = &*SCRIPT;
        assert_eq!(script.at(-3.0), Some((0, 0.0)));
        let (last, share) = script.at(149.5).expect("it is still going on");
        assert!(last + 1 == script.shows.len() && share > 0.9);
        assert_eq!(script.at(150.1), None);
        // Each of them tells at which second of the show it begins.
        let mut begins = 0.0;
        for (index, shot) in script.shows.iter().enumerate() {
            assert!((1.5..12.0).contains(&shot.seconds), "shot {index} lasts {} s", shot.seconds);
            assert_eq!(script.at(begins + 0.01).map(|it| it.0), Some(index));
            begins += shot.seconds;
        }
    }

    /// No camera stands in the ground, in the flames, or among those who watch in front of it.
    #[test]
    fn the_camera_has_room() {
        let known = Places { here: Frame::standing(vec3(-1138.0, 57.6, 2982.0), 3.0), streets: None, face: Some(seat(BEFORE).at(EYES)) };
        for (index, shot) in SCRIPT.shows.iter().enumerate() {
            for place in std::iter::once(&shot.eye).chain(&shot.past).chain(&shot.eye_to) {
                let eye = place.now(&known).unwrap_or_else(|| panic!("nobody knows where shot {index} is seen from")).place;
                let (at, high) = (eye.xz() - ways::middle(), eye.y - known.ground(eye.xz()));
                let among = (SEATS[0]..24.8).contains(&at.length()) && at.x > 0.0;
                assert!(high > if among { 0.3 } else { 0.25 }, "shot {index} is seen from {high} m above the ground");
                assert!((at.length() - 3.2).abs() > 0.35 || eye.y - ARENA > 1.1, "shot {index} is seen out of the fire");
            }
        }
    }
}
