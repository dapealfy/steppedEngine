//! The film of the story as it is written down in assets/story, one file for every chapter: scenes
//! made of shots, and for every shot where the camera is, who does what, and what is said and
//! heard. Between them are errands, when the player has Rafael and something to do.

use std::collections::{BTreeMap, HashSet};

use glam::Vec2;
use serde::de::{DeserializeOwned, Error};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use super::place::Place;
use crate::purse::signed;

/// Seconds between two lines, and before the first one of a shot, if the script says nothing else.
const PAUSE: f32 = 0.35;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Film {
    /// How to read it, for whoever does.
    #[expect(dead_code, reason = "the game itself does not need it")]
    about: String,
    /// What faces look like, by the names that the scenes use. A chapter knows those of the
    /// chapters before it.
    #[serde(default)]
    pub moods: BTreeMap<String, Mood>,
    pub scenes: Vec<Scene>,
    #[serde(default)]
    pub errands: Vec<Errand>,
}

/// What a face shows while nothing is said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mood {
    /// Raised at 1, knitted at -1.
    pub brows: f32,
    /// How far the eyes are shut.
    pub lids: f32,
    pub smile: f32,
    /// How far the mouth stands open.
    pub gape: f32,
    /// How wet with sweat they are, how bruised, and how muddy, each from 0 to 1. What a mood
    /// says nothing about stays as it was.
    pub wet: Option<f32>,
    pub hurt: Option<f32>,
    pub mud: Option<f32>,
    /// Does not blink.
    pub stare: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub id: String,
    #[serde(default)]
    #[expect(dead_code, reason = "for whoever reads the script")]
    about: String,
    /// Where the sun stands at first and in the end: degrees clockwise from north, and above
    /// the horizon.
    pub sun: Vec2,
    pub sun_to: Option<Vec2>,
    /// Nobody from the streets walks through it.
    #[serde(default)]
    pub quiet: bool,
    /// There is nobody at all in the streets, and no car.
    #[serde(default)]
    pub empty: bool,
    /// Somebody comes and takes Rafael along.
    pub ride: Option<Called>,
    /// He drives Bobby's car along the road himself.
    pub drive: Option<Drive>,
    /// Who is there from the beginning, and what they do.
    #[serde(default)]
    pub cast: Vec<Deed>,
    #[serde(default)]
    pub extras: Vec<Extra>,
    pub shots: Vec<Shot>,
    /// What he pays for in it. The player sees that once he has him again.
    #[serde(default)]
    pub pays: Vec<Bill>,
    /// What he gets in it. The player sees that at the same time.
    #[serde(default)]
    pub earns: Vec<Bill>,
}

/// Something that he pays for, in rusos.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bill {
    pub what: String,
    pub rusos: i64,
}

/// Somebody who comes on a scooter or in a car.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Called {
    pub bike: bool,
    pub driver: String,
    /// Where they stop for him, and where he wants to go.
    pub at: Place,
    pub to: Place,
}

/// The way that he drives, from one place to another.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drive {
    pub from: Place,
    pub to: Place,
}

/// What a shot waits for before it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Until {
    /// Whoever was called stands at the kerb.
    Waits,
    /// They are on their way.
    Rides,
    /// They have arrived.
    There,
    /// He is on his feet again.
    Off,
}

/// A time between two scenes, when the player has Rafael.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Errand {
    pub id: String,
    /// What the player has to do, one thing after the other. Once the last one is done, the next
    /// part of the story begins.
    pub steps: Vec<Step>,
    /// What it is called, as it is written across the picture when it begins.
    pub title: Option<Title>,
    /// Where the sun stands, and where it gets to in so many seconds. Or else a day goes by.
    pub sun: Option<Vec2>,
    pub sun_to: Option<Vec2>,
    #[serde(default)]
    pub lasts: f32,
    pub day: Option<Day>,
    /// The weather changes as it does when nobody tells a story.
    #[serde(default)]
    pub weather: bool,
    /// The bed that he can sleep in.
    pub bed: Option<Place>,
    #[serde(default)]
    pub cast: Vec<Deed>,
    #[serde(default)]
    pub extras: Vec<Extra>,
    pub music: Option<Music>,
    #[serde(default)]
    pub hush: f32,
    /// What is said on the way, one after the other.
    #[serde(default)]
    pub talks: Vec<Talk>,
    /// Whose numbers he has from now on.
    #[serde(default)]
    pub knows: Vec<Number>,
}

/// Something that the player has to do.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Step {
    /// What it is, in one line.
    pub goal: String,
    /// It is done where that is, as soon as he is so close to it, in metres. The map shows it by
    /// that name.
    pub to: Option<Place>,
    pub name: String,
    pub within: Option<f32>,
    /// It is done once he has earned so many rusos with RydeGo since it began.
    pub earns: Option<i64>,
    /// It is only done with so many rusos in his pocket. If he has less, this is the line for it:
    /// a `{}` in it stands for what he has.
    pub needs: Option<i64>,
    pub without: Option<String>,
    /// It is only done at the wheel of Bobby's car. Whoever comes without it reads the same line.
    pub drives: bool,
    /// It is only done on the scooter from Ibu Komang's yard. Whoever comes without it reads the
    /// same line.
    pub rides: bool,
    /// It is done once he has carried some things from one place to another.
    pub carries: Option<Load>,
    /// What he has with him breaks easily: every hard knock on the way costs him something.
    pub fragile: Option<Fragile>,
    /// It is done once he has put something up at every one of some places, in any order.
    pub posts: Option<Posts>,
    /// It is done once he has pulled at something often enough.
    pub pulls: Option<Pulls>,
    /// What comes up on his phone as it begins.
    pub writes: Vec<Letter>,
    /// What he has in his hands from then on, as in a `Deed`.
    pub holds: Option<Vec<String>>,
}

/// Things that he carries somewhere with both hands, one at a time. He takes one by walking up to
/// them and puts it down by walking up to where it belongs. What he runs or jumps with falls.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Load {
    /// What they are called among the things: `plasticcrate.3` is the third of them. The last one
    /// is taken first.
    pub thing: String,
    /// Where he takes them, and where he puts them down.
    pub from: Place,
    pub to: Place,
    /// Where each one stands in the end, in the order in which they come. There are as many of
    /// them as that.
    pub stacks: Vec<Place>,
    /// What he gets for all that have arrived, by which name, and what one costs him that fell.
    pub what: String,
    pub pays: i64,
    pub costs: i64,
    /// The lines for it: a `{}` stands for how many have arrived, and the other one is for a
    /// moment after one has fallen.
    pub counts: String,
    pub fallen: String,
    /// What one hears when one is put down, with `_1` behind it, and with `_2` when one falls.
    #[serde(default)]
    pub heard: String,
    /// Where he holds one, if not in front of his chest: what is tall would hide his face there.
    pub held: Option<Place>,
}

/// Something that he drives somewhere and that must not be shaken.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fragile {
    /// What a knock costs him, by which name, and the line for a moment after one.
    pub what: String,
    pub costs: i64,
    pub knocked: String,
    /// What one hears then.
    #[serde(default)]
    pub heard: String,
}

/// Things that he puts up on walls: he walks up to a place in front of one, and it hangs there.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Posts {
    /// What they are called among the things: `poster.3` is the one at the third place.
    pub thing: String,
    /// Where he stands for each of them, facing the wall. The map shows those that are left,
    /// by this name.
    pub walls: Vec<Place>,
    pub name: String,
    /// The line for it: a `{}` stands for how many hang. The other one comes after it as long as
    /// some are left: there the `{}` stands for the metres to the closest of them.
    pub counts: String,
    pub near: Option<String>,
    /// What one hears when one is put up.
    #[serde(default)]
    pub heard: String,
    /// The motion with which he does it, so far in front of the wall as that needs it.
    pub act: Option<String>,
}

/// Something that he has to pull at several times, such as the cord of a generator. He does it
/// with the key that gets him into a car, and has to wait a moment between two pulls.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pulls {
    /// Where he stands for it, how often he has to pull, and seconds from one pull to the next.
    pub at: Place,
    pub times: usize,
    pub apart: f32,
    /// The lines for it: what he reads as he stands there, how many pulls there were, with a `{}`
    /// for that, and the one for a pull that came too early.
    pub how: String,
    pub counts: String,
    pub early: String,
    /// What one hears at each pull, with `_1` behind it, and with `_2` at the last one.
    #[serde(default)]
    pub heard: String,
    /// What happens at the last one.
    #[serde(default)]
    pub then: Vec<Deed>,
    /// The motion of one pull, and what he faces for it: he does it right where `at` is.
    pub act: Option<String>,
    pub faces: Option<Place>,
}

/// How the day goes by, by the clock of the game.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Day {
    /// The hour at which it begins. If the player has had him until then, and it is later already, his
    /// day just goes on.
    pub from: f32,
    /// It gets no later than that, for what has to happen at night: hours after midnight count on from
    /// 24. Without it one day follows the other.
    pub until: Option<f32>,
}

/// What somebody writes to him.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Letter {
    pub from: String,
    pub text: String,
}

/// Somebody whom he can call, and who that is.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Number {
    pub name: String,
    pub about: String,
}

/// Somebody who is there before he is, and talks to him.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Meeting {
    pub who: String,
    /// Where they stand. `job.stop` is where he has to fetch something for RydeGo, and what is to
    /// the right of that is on the side that is further from where he comes from.
    pub at: Place,
    /// What they do all the while.
    #[serde(default)]
    pub act: Option<String>,
    /// Where the scooter stands that they have come with.
    pub scooter: Option<Place>,
}

/// Something that is said on the way.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Talk {
    /// It begins once the player has come so many metres, or has so many left to go, or has met
    /// somebody.
    pub driven: Option<f32>,
    pub left: Option<f32>,
    pub meets: Option<Meeting>,
    /// Whose numbers he has once it is over.
    pub knows: Vec<Number>,
    pub seconds: f32,
    pub say: Vec<Say>,
    pub does: Vec<Deed>,
    pub sounds: Vec<Cue>,
    pub phone: Vec<Rings>,
    pub music: Option<Music>,
}

/// Somebody whom nobody knows, who only stands around.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Extra {
    pub at: Place,
    /// What they look at, if not straight ahead.
    pub face: Option<Place>,
    /// Where they walk, there and back again.
    pub walk: Option<Place>,
    /// Acts that they do in turn, or nothing.
    #[serde(default)]
    pub does: Vec<String>,
    /// The name on the card that they hold up.
    pub card: Option<usize>,
    /// Somebody else for every number.
    #[serde(default)]
    pub luck: u64,
    /// They are gone by this shot.
    pub until: Option<usize>,
    /// They only come with this shot.
    #[serde(default)]
    pub from: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ease {
    /// The camera already moves as the shot begins, and still does as it ends.
    #[default]
    No,
    /// It begins to move, or comes to rest, or both.
    In,
    Out,
    Both,
}

impl Ease {
    /// How far it has come after a share of the time.
    pub fn at(self, share: f32) -> f32 {
        let share = share.clamp(0.0, 1.0);
        // Even the soft end of a move takes only a part of it.
        const SOFT: f32 = 0.35;
        let starts = |it: f32| if it < SOFT { it * it / (2.0 * SOFT) } else { it - 0.5 * SOFT };
        match self {
            Self::No => share,
            Self::In => starts(share) / (1.0 - 0.5 * SOFT),
            Self::Out => 1.0 - starts(1.0 - share) / (1.0 - 0.5 * SOFT),
            Self::Both => share * share * (3.0 - 2.0 * share),
        }
    }
}

/// How a shot follows the one before it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Join {
    #[default]
    Cut,
    /// The last picture fades out over the new one, in so many seconds.
    Dissolve(f32),
    /// It comes out of the dark.
    Black(f32),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shot {
    #[serde(default)]
    #[expect(dead_code, reason = "for whoever reads the script")]
    about: String,
    /// How long it lasts at least. What is said in it makes it longer.
    pub seconds: f32,
    /// Where the camera is at first, what it passes, and where it ends up.
    pub eye: Place,
    #[serde(default)]
    pub past: Vec<Place>,
    pub eye_to: Option<Place>,
    /// What it looks at. That is followed as it moves.
    pub look: Place,
    pub look_to: Option<Place>,
    /// Seconds that it lags behind that.
    #[serde(default = "lag")]
    pub lag: f32,
    /// In millimetres, as on a cinema camera: 24 is wide, 35 is what one sees, 85 is for faces.
    #[serde(default = "lens")]
    pub lens: f32,
    pub lens_to: Option<f32>,
    #[serde(default)]
    pub ease: Ease,
    /// The camera goes along with whatever its place hangs on.
    #[serde(default)]
    pub along: bool,
    /// How much it shakes in the hands of whoever holds it: 0 on rails, 1 on the run.
    #[serde(default)]
    pub hand: f32,
    /// What is sharp, if not what it looks at, and how unsharp the rest is.
    pub focus: Option<Place>,
    #[serde(default)]
    pub blur: f32,
    #[serde(default)]
    pub join: Join,
    /// Seconds in which it goes dark at the end.
    #[serde(default)]
    pub out: f32,
    /// How dark it is all the while, from 0 to 1, as before a film begins.
    #[serde(default)]
    pub dark: f32,
    /// By how many stops it is brighter than the eye would have it, or darker below 0.
    #[serde(default)]
    pub stops: f32,
    /// There is nobody at all in the streets while it lasts, and no car.
    #[serde(default)]
    pub empty: bool,
    /// How much of what glass mirrors is taken away, as by a filter on the lens, from 0 to 1.
    #[serde(default)]
    pub clear: f32,
    #[serde(default)]
    pub does: Vec<Deed>,
    #[serde(default)]
    pub say: Vec<Say>,
    /// What is said may go on in the next shot.
    #[serde(default)]
    pub over: bool,
    /// Seconds that it lasts after the last word.
    #[serde(default = "rest")]
    pub rest: f32,
    /// It lasts until this has happened.
    pub until: Option<Until>,
    #[serde(default)]
    pub sounds: Vec<Cue>,
    /// One piece, or a list of them.
    #[serde(default, deserialize_with = "one_or_more")]
    pub music: Vec<Music>,
    /// How loud the island is, in decibels: its sea, its wind and its streets.
    pub hush: Option<f32>,
    pub title: Option<Title>,
    /// The name of the game appears so many seconds after its beginning.
    pub logo: Option<f32>,
    #[serde(default)]
    pub phone: Vec<Rings>,
    /// The sun jumps there with the cut.
    pub sun: Option<Vec2>,
}

fn lens() -> f32 {
    35.0
}

fn lag() -> f32 {
    0.12
}

fn rest() -> f32 {
    0.45
}

/// What somebody or something does from a moment on.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Deed {
    pub who: String,
    /// Seconds since the shot began, or since somebody began to say that line.
    pub at: f32,
    pub on: Option<String>,
    /// Is there at once.
    pub stand: Option<Place>,
    /// The floor is as high as that place there, though nothing carries anybody: behind a door
    /// of a house that one can't go into.
    pub floor: bool,
    /// Turns towards that.
    pub face: Option<Place>,
    /// Goes there, from one place to the next.
    pub walk: Vec<Place>,
    pub pace: Option<f32>,
    /// A recorded motion, `none` for no more of them, and the one that follows it.
    pub act: Option<String>,
    pub then: Option<String>,
    /// Seconds into it where it begins, and how fast it goes.
    pub from: f32,
    pub tempo: Option<f32>,
    /// Looks at that all the while, or at nothing if there is no such thing.
    pub gaze: Option<Place>,
    pub mood: Option<String>,
    /// What they have in their hands.
    pub holds: Option<Vec<String>>,
    /// Rafael has that on from now on: `shirt` is the one that Pak Gede gives him.
    pub wears: Option<String>,
    /// Things go there in a straight line, in so many seconds. Bobby's car rolls there over the
    /// ground, with nobody in it, and floats where the water is deep; to a place below the water it
    /// sinks.
    pub glide: Option<Place>,
    /// How it gets going and comes to rest on that way.
    pub ease: Ease,
    /// Things stay there from now on, however that moves.
    pub with: Option<Place>,
    /// Whoever rides or drives along the road is so many metres before the end of the way.
    pub left: Option<f32>,
    /// Lights go to that, and lids and doors open so far, in so many seconds.
    pub lit: Option<f32>,
    pub open: Option<f32>,
    pub seconds: f32,
    /// What a phone shows: `call`, or else what somebody has written.
    pub page: Option<String>,
    /// Is gone.
    pub away: bool,
}

/// Something that is said.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(from = "Said")]
pub struct Say {
    pub line: String,
    /// Seconds after the line before it.
    pub after: f32,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Said {
    Plain(String),
    Later { line: String, after: f32 },
}

impl From<Said> for Say {
    fn from(it: Said) -> Self {
        match it {
            Said::Plain(line) => Self { line, after: PAUSE },
            Said::Later { line, after } => Self { line, after },
        }
    }
}

/// Something that is heard.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cue {
    pub play: String,
    #[serde(default)]
    pub at: f32,
    pub on: Option<String>,
    /// Where it comes from. Without a place it is all around.
    pub of: Option<Place>,
    /// In decibels.
    #[serde(default)]
    pub level: f32,
    /// It does not begin, but ends.
    #[serde(default)]
    pub ends: bool,
}

impl Cue {
    /// All around, and right now.
    pub fn simple(name: &str, level: f32) -> Self {
        Self { play: name.into(), at: 0.0, on: None, of: None, level, ends: false }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Music {
    /// `none` for silence.
    pub play: String,
    #[serde(default)]
    pub at: f32,
    #[serde(default)]
    pub level: f32,
    /// Seconds in which the one before it goes away.
    #[serde(default = "fade")]
    pub fade: f32,
    /// It does not begin with its beginning, but so far in that this second of it is heard when
    /// that shot begins, or when the scene is over if there is no such shot: `[17, 80]`.
    pub meets: Option<(usize, f32)>,
}

fn one_or_more<'de, D: Deserializer<'de>, T: DeserializeOwned>(from: D) -> Result<Vec<T>, D::Error> {
    let them = match Value::deserialize(from)? {
        Value::Array(them) => them,
        one => vec![one],
    };
    them.into_iter().map(|it| T::deserialize(it).map_err(D::Error::custom)).collect()
}

fn fade() -> f32 {
    1.5
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Title {
    pub small: String,
    pub large: String,
    pub at: f32,
    pub seconds: f32,
    /// Where its middle is, from 0 at the left edge of the picture to 1 at the right one, and
    /// from the upper edge to the lower one.
    #[serde(default = "half")]
    pub across: f32,
    #[serde(default = "half")]
    pub high: f32,
    /// How large it is, compared to the title of the film.
    #[serde(default = "one")]
    pub size: f32,
}

impl Title {
    /// Seconds since it began, if it is seen now.
    pub fn since(&self, time: f32) -> Option<f32> {
        (self.at..self.at + self.seconds).contains(&time).then_some(time - self.at)
    }
}

fn one() -> f32 {
    1.0
}

fn half() -> f32 {
    0.5
}

/// Something that the phone shows.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rings {
    pub at: f32,
    pub on: Option<String>,
    /// Who calls or writes. Nothing puts the phone away.
    #[serde(default)]
    pub from: String,
    /// What they write, or what is written below the name of whoever calls.
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub call: bool,
}

impl Film {
    /// Reads all of its chapters, and finds what makes no sense in them: `knows` tells whether there
    /// is such a line.
    pub fn read(texts: &[impl AsRef<str>], knows: impl Fn(&str) -> bool) -> Result<Self, String> {
        let mut film = Self::default();
        for text in texts {
            let chapter: Self = serde_json::from_str(text.as_ref()).map_err(|error| format!("the script of the film: {error}"))?;
            if let Some((name, _)) = chapter.moods.iter().find(|it| film.moods.contains_key(it.0)) {
                return Err(format!("the script of the film: two chapters say what {name:?} looks like"));
            }
            film.moods.extend(chapter.moods);
            film.scenes.extend(chapter.scenes);
            film.errands.extend(chapter.errands);
        }
        film.sign();
        let mut names = HashSet::new();
        for scene in &film.scenes {
            let odd = |what: String| Err(format!("the script of the film, scene {}: {what}", scene.id));
            if scene.shots.is_empty() || !names.insert(&scene.id) {
                return odd("it has no shots, or is there twice".into());
            }
            for (number, shot) in scene.shots.iter().enumerate() {
                if let Some(it) = shot.say.iter().find(|it| !knows(&it.line)) {
                    return odd(format!("shot {number} says {}, which nobody has recorded", it.line));
                }
                let said: HashSet<&str> = scene.shots[..=number].iter().flat_map(|it| &it.say).map(|it| it.line.as_str()).collect();
                let waits = shot.does.iter().filter_map(|it| it.on.as_deref());
                let waits = waits.chain(shot.sounds.iter().filter_map(|it| it.on.as_deref())).chain(shot.phone.iter().filter_map(|it| it.on.as_deref()));
                if let Some(it) = waits.into_iter().find(|it| !said.contains(it)) {
                    return odd(format!("shot {number} waits for {it}, which nobody has said by then"));
                }
                if shot.seconds <= 0.0 || !(8.0..400.0).contains(&shot.lens) {
                    return odd(format!("shot {number} has no length, or an odd lens"));
                }
            }
        }
        for errand in &film.errands {
            let odd = |what: String| Err(format!("the script of the film, errand {}: {what}", errand.id));
            if errand.steps.is_empty() || !names.insert(&errand.id) {
                return odd("there is nothing to do in it, or it is there twice".into());
            }
            if errand.sun.is_some() == errand.day.is_some() {
                return odd("it needs either a sun or a day".into());
            }
            if let Some(it) = errand.talks.iter().flat_map(|it| &it.say).find(|it| !knows(&it.line)) {
                return odd(format!("nobody has recorded {}", it.line));
            }
        }
        let of_scenes = film.scenes.iter().flat_map(|it| it.cast.iter().chain(it.shots.iter().flat_map(|it| &it.does)));
        let of_errands = film.errands.iter().flat_map(|it| it.cast.iter().chain(it.talks.iter().flat_map(|it| &it.does)));
        if let Some(mood) = of_scenes.chain(of_errands).filter_map(|it| it.mood.as_ref()).find(|it| !film.moods.contains_key(*it)) {
            return Err(format!("the script of the film: nobody knows what {mood:?} looks like"));
        }
        Ok(film)
    }

    /// Whoever writes one types amounts of money with a plain K.
    fn sign(&mut self) {
        let rings = self.scenes.iter_mut().flat_map(|it| &mut it.shots).flat_map(|it| &mut it.phone);
        let rings = rings.chain(self.errands.iter_mut().flat_map(|it| &mut it.talks).flat_map(|it| &mut it.phone));
        rings.for_each(|it| it.text = signed(&it.text));
        for step in self.errands.iter_mut().flat_map(|it| &mut it.steps) {
            let lines = [step.carries.as_mut().map(|it| &mut it.fallen), step.fragile.as_mut().map(|it| &mut it.knocked)];
            let words = [&mut step.goal].into_iter().chain(&mut step.without).chain(lines.into_iter().flatten());
            words.chain(step.writes.iter_mut().map(|it| &mut it.text)).for_each(|it| *it = signed(it));
        }
    }

    pub fn scene(&self, id: &str) -> Option<&Scene> {
        self.scenes.iter().find(|it| it.id == id)
    }

    pub fn errand(&self, id: &str) -> Option<&Errand> {
        self.errands.iter().find(|it| it.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cameras_arrive_however_they_move() {
        for ease in [Ease::No, Ease::In, Ease::Out, Ease::Both] {
            assert!(ease.at(0.0).abs() < 1e-6 && (ease.at(1.0) - 1.0).abs() < 1e-6, "{ease:?}");
            let steps: Vec<f32> = (0..=100).map(|it| ease.at(it as f32 / 100.0)).collect();
            assert!(steps.windows(2).all(|it| it[1] >= it[0] && it[1] - it[0] < 0.02), "{ease:?}: {steps:?}");
        }
    }

    #[test]
    fn mistakes_in_the_script_are_found() {
        let film = |shot: &str| {
            let text = format!(
                r#"{{"about":"","moods":{{"glad":{{"smile":1.0}}}},"scenes":[{{"id":"a","sun":[262,9],"shots":[{shot}]}}]}}"#
            );
            Film::read(&[text], |it| it == "hello")
        };
        let good = r#"{"seconds":2,"eye":"0 +2 0","look":"bob.head","say":["hello"],"does":[{"who":"bob","on":"hello","mood":"glad"}]}"#;
        let film_of_one = film(good).unwrap();
        assert_eq!(film_of_one.scenes[0].shots[0].say[0], Say { line: "hello".into(), after: PAUSE });
        assert!(film_of_one.scene("a").is_some() && film_of_one.scene("b").is_none());
        for odd in [
            good.replace("[\"hello\"]", "[\"goodbye\"]"),
            good.replace("glad", "sad"),
            good.replace("\"on\":\"hello\"", "\"on\":\"goodbye\""),
            good.replace("\"seconds\":2", "\"seconds\":0"),
            good.replace("\"eye\"", "\"eyes\""),
        ] {
            assert!(film(&odd).is_err(), "{odd}");
        }
    }

    #[test]
    fn a_step_can_be_a_careful_drive_or_posters_or_pulls_at_a_cord() {
        let errand = |step: &str| format!(r#"{{"about":"","scenes":[],"errands":[{{"id":"a","sun":[300,-30],"steps":[{step}]}}]}}"#);
        let step = |text: &str| Film::read(&[errand(text)], |_| true).map(|it| it.errands[0].steps[0].clone());
        let drive = step(r#"{"goal":"Gently.","to":"0 +0 0","rides":true,"fragile":{"what":"A knock","costs":50000,"knocked":"That costs you 50K."}}"#).unwrap();
        let fragile = drive.fragile.unwrap();
        assert!(drive.rides && fragile.costs == 50_000 && fragile.knocked.ends_with("\u{20ad}.") && fragile.heard.is_empty());
        let posts = step(r#"{"goal":"Six.","posts":{"thing":"poster","walls":["a","b 0 0 1"],"name":"A wall","counts":"{} of 2"}}"#).unwrap().posts.unwrap();
        assert_eq!((posts.walls.len(), posts.thing.as_str()), (2, "poster"));
        let pulls = r#"{"goal":"Start it.","holds":["torch left"],"pulls":{"at":"a","times":3,"apart":1.2,"how":"Pull.","counts":"{} of 3","early":"Wait.","then":[{"who":"lamps","lit":1}]}}"#;
        let pulls = step(pulls).unwrap();
        assert_eq!(pulls.holds.as_deref(), Some(&["torch left".to_string()][..]));
        assert!(pulls.pulls.is_some_and(|it| it.times == 3 && it.then.len() == 1));
        // A scene may pay him, and somebody may only come with a later shot.
        let scene = r#"{"about":"","scenes":[{"id":"a","sun":[86,5],"earns":[{"what":"His half","rusos":1175000}],"extras":[{"at":"0 +0 0","does":["dance"],"from":4}],
            "shots":[{"seconds":2,"eye":"0 +2 0","look":"0 +1 5"}]}]}"#;
        let film = Film::read(&[scene], |_| true).unwrap();
        assert_eq!((film.scenes[0].earns[0].rusos, film.scenes[0].extras[0].from), (1_175_000, 4));
        assert!(step(r#"{"goal":"Six.","posts":{"thing":"poster","walls":["a"],"name":"A wall"}}"#).is_err());
    }

    #[test]
    fn chapters_follow_each_other() {
        let chapter = |moods: &str, id: &str, errand: &str| {
            let shot = r#"{"seconds":2,"eye":"0 +2 0","look":"bob.head","does":[{"who":"bob","mood":"glad"}]}"#;
            format!(r#"{{"about":"","moods":{{{moods}}},"scenes":[{{"id":"{id}","sun":[262,9],"shots":[{shot}]}}],"errands":[{errand}]}}"#)
        };
        let errand = |id: &str| format!(r#"{{"id":"{id}","day":{{"from":8}},"steps":[{{"goal":"Earn 100K.","earns":100000}}]}}"#);
        let glad = r#""glad":{"smile":1.0}"#;
        let film = Film::read(&[chapter(glad, "a", ""), chapter("", "b", &errand("c"))], |_| true).unwrap();
        assert!(film.scene("a").is_some() && film.scene("b").is_some());
        assert_eq!(film.errand("c").unwrap().steps[0].goal, "Earn 100\u{20ad}.");
        for odd in [
            [chapter(glad, "a", ""), chapter(glad, "b", "")],
            [chapter(glad, "a", ""), chapter("", "a", "")],
            [chapter(glad, "a", ""), chapter("", "b", &errand("a"))],
            [chapter(glad, "a", ""), chapter("", "b", &errand("c").replace("\"day\"", "\"sun\":[90,4],\"day\""))],
        ] {
            assert!(Film::read(&odd, |_| true).is_err(), "{odd:?}");
        }
    }
}
