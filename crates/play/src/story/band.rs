//! What is heard of the story: voices, music and sounds that were made for it. Its music goes
//! on from scene to scene, and is quieter while somebody speaks.

use glam::{Vec2, Vec3, Vec3Swizzles, vec2};
use studio_assets::story::{Line, StoryIndex};

use super::script::{Cue, Music};
use crate::follow::View;
use crate::hearing::{Heard, Noise, Placing, sound_names};
use crate::math::{approach, smoothing, way_of};

/// How loud voices, music and sounds are in decibels, if the script says nothing else. The
/// recordings have 30 LUFS less than the most there is: that makes 21 for voices, 25 for music
/// that is heard alone, and 21 for the loudest moment of a sound.
const SPEECH: f32 = 9.0;
const MUSIC: f32 = 5.0;
const SOUNDS: f32 = 9.0;
/// How much quieter music and the island are while somebody speaks.
const DUCKS: f32 = 6.0;
/// Quieter than this, in decibels, nothing is heard.
const SILENCE: f32 = -60.0;
/// Seconds in which something ends that is not over yet.
const ENDS: f32 = 0.35;
/// How far something is heard at half of its power, in metres. A film lets one hear what it
/// shows, however far away: only so much of what gets lost on the way is lost.
const CARRIES: f32 = 6.0;
const SOUNDS_LOSE: f32 = 0.5;
const VOICES_LOSE: f32 = 0.35;
/// The keys of short sounds from the library of the game come after all of its own.
const FIRST: u64 = 1 << 40;

/// A recording of the story that is heard now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tale {
    /// The same for as long as it is heard.
    pub key: u64,
    /// Which recording it is, and how many seconds ago it began.
    pub track: usize,
    pub since: f32,
    pub placing: Placing,
}

struct Playing {
    key: u64,
    name: String,
    track: usize,
    since: f32,
    /// Seconds until it is over, and none for what goes round and round.
    lasts: Option<f32>,
    level: f32,
    /// How much of it is heard, from 0 to 1, where that goes, and in how many seconds.
    share: f32,
    goal: f32,
    fade: f32,
    place: Option<Vec3>,
}

impl Playing {
    fn go_on(&mut self, seconds: f32) -> bool {
        self.since += seconds;
        self.share = approach(self.share, self.goal, seconds / self.fade.max(0.01));
        self.lasts.is_none_or(|it| self.since < it) && (self.goal > 0.0 || self.share > 0.0)
    }
}

/// Somebody says a line.
#[derive(Clone, Copy, Debug)]
pub struct Voice {
    pub line: usize,
    pub since: f32,
    /// Where they are, unless one hears them on the phone.
    pub place: Option<Vec3>,
}

pub struct Band {
    library: StoryIndex,
    music: Vec<Playing>,
    sounds: Vec<Playing>,
    /// Sounds of the game that begin right now.
    short: Vec<(u64, &'static str, f32, Option<Vec3>)>,
    voice: Option<Voice>,
    keys: u64,
    /// How much quieter everything is while somebody speaks, from 0 to 1.
    ducks: f32,
    /// Decibels of the island, and where they go.
    hush: f32,
    wants: f32,
}

impl Band {
    pub fn new(library: StoryIndex) -> Self {
        Self { library, music: Vec::new(), sounds: Vec::new(), short: Vec::new(), voice: None, keys: 0, ducks: 0.0, hush: 0.0, wants: 0.0 }
    }

    /// One that plays at the same time as another one, so that nobody takes what the one plays
    /// for something of the other.
    pub fn apart(library: StoryIndex) -> Self {
        Self { keys: 1 << 32, ..Self::new(library) }
    }

    /// Another music begins, so many seconds after its own beginning.
    pub fn play(&mut self, music: &Music, since: f32) {
        // A piece that nobody has made yet leaves the one before it playing.
        let track = self.library.find(&music.play);
        if track.is_some() || music.play == "none" {
            self.music.iter_mut().for_each(|it| (it.goal, it.fade) = (0.0, music.fade));
        }
        let Some(track) = track else { return };
        // Only the first music of all begins at once.
        let share = if self.music.is_empty() && since <= 0.0 { 1.0 } else { 0.0 };
        let playing = self.begin(track, music.level + MUSIC, None);
        self.music.push(Playing { since, share, fade: music.fade, ..playing });
    }

    fn begin(&mut self, track: usize, level: f32, place: Option<Vec3>) -> Playing {
        self.keys += 1;
        let about = &self.library.tracks[track];
        Playing {
            key: self.keys,
            name: about.name.clone(),
            track,
            since: 0.0,
            lasts: (!about.circle).then(|| about.seconds()),
            level,
            share: 1.0,
            goal: 1.0,
            fade: ENDS,
            place,
        }
    }

    /// Something short, or something that goes on until it is told to end.
    pub fn sound(&mut self, cue: &Cue, place: Option<Vec3>) {
        if cue.ends {
            self.sounds.iter_mut().filter(|it| it.name == cue.play).for_each(|it| it.goal = 0.0);
        } else if let Some(track) = self.library.find(&cue.play) {
            let playing = self.begin(track, cue.level + SOUNDS, place);
            self.sounds.push(playing);
        } else if let Some(name) = sound_names().find(|it| *it == cue.play) {
            self.keys += 1;
            self.short.push((FIRST + self.keys, name, cue.level + SOUNDS, place));
        }
    }

    /// How loud the island is, in decibels.
    pub fn hush(&mut self, level: f32) {
        self.wants = level;
    }

    /// Whoever speaks now, if anybody does.
    pub fn speak(&mut self, voice: Option<Voice>) {
        self.voice = voice;
    }

    pub fn speaks(&self) -> bool {
        self.voice.is_some()
    }

    /// Whether there is music that goes on.
    pub fn plays_music(&self) -> bool {
        self.music.iter().any(|it| it.goal > 0.0)
    }

    /// Everything ends but the music.
    pub fn stop(&mut self) {
        self.sounds.iter_mut().for_each(|it| it.goal = 0.0);
        self.voice = None;
    }

    pub fn go_on(&mut self, seconds: f32) {
        self.music.retain_mut(|it| it.go_on(seconds));
        self.sounds.retain_mut(|it| it.go_on(seconds));
        self.ducks += (f32::from(self.voice.is_some()) - self.ducks) * smoothing(seconds, 0.25);
        self.hush += (self.wants - self.hush) * smoothing(seconds, 0.35);
    }

    /// Mixes all of it with what else is heard.
    pub fn mix(&mut self, heard: &mut Heard, view: &View, lines: &[Line]) {
        let quieter = self.hush - 0.6 * DUCKS * self.ducks;
        heard.noises.iter_mut().for_each(|it| it.placing.level += quieter);
        heard.voices.iter_mut().for_each(|it| it.placing.level += quieter);
        if let Some(car) = &mut heard.car {
            car.placing.level += quieter;
        }
        let nearer = |place, level, width| {
            let it = placing(view, place, 0.0, width);
            Placing { level: level + SOUNDS_LOSE * it.level, ..it }
        };
        for (key, sound, level, place) in self.short.drain(..) {
            heard.noises.push(Noise { key, sound, placing: nearer(place, level, 0.0) });
        }
        for (all, width, ducks) in [(&self.music, 1.0, DUCKS), (&self.sounds, 0.5, 0.0)] {
            for it in all {
                let level = it.level + 20.0 * it.share.max(1e-3).log10() - ducks * self.ducks;
                if level > SILENCE {
                    heard.tales.push(Tale { key: it.key, track: it.track, since: it.since, placing: nearer(it.place, level, width) });
                }
            }
        }
        if let Some(voice) = &self.voice
            && let Some(track) = lines[voice.line].track
        {
            heard.tales.push(Tale { key: FIRST - 1 - voice.line as u64, track, since: voice.since, placing: spoken(view, voice.place) });
        }
    }
}

/// How somebody sounds who speaks at a place in the picture, or on the phone. One understands
/// everybody.
pub(crate) fn spoken(view: &View, place: Option<Vec3>) -> Placing {
    let it = placing(view, place, 0.0, 0.0);
    Placing { level: SPEECH + VOICES_LOSE * it.level.max(-24.0), ..it }
}

/// How something sounds from a place in the picture, or all around.
fn placing(view: &View, place: Option<Vec3>, level: f32, width: f32) -> Placing {
    let everywhere = Placing { level, side: 0.0, width, clear: 20_000.0, pitch: 1.0 };
    let Some(place) = place else { return everywhere };
    let way: Vec2 = (place - view.eye).xz();
    let metres = place.distance(view.eye);
    let ahead = way_of(view.heading);
    let right = vec2(-ahead.z, ahead.x);
    let side = 0.75 * way.dot(right) / metres.max(0.6);
    let lost = -10.0 * (1.0 + (metres / CARRIES).powi(2)).log10();
    Placing { level: level + lost, side, clear: (900_000.0 / metres.max(1.0)).min(20_000.0), ..everywhere }
}

#[cfg(test)]
mod tests {
    use glam::vec3;
    use studio_assets::story::Track;

    use super::*;

    fn library() -> StoryIndex {
        let track = |name: &str, frames: usize, circle: bool| Track {
            name: name.into(), rate: 100, channels: 1, block: 0, frames, gain: 1.0, circle, text: String::new(), mouth: Vec::new(),
        };
        StoryIndex { tracks: vec![track("gold", 1000, false), track("road", 1000, true), track("buzz", 50, false)] }
    }

    const VIEW: View = View { eye: Vec3::ZERO, heading: 0.0, pitch: 0.0, fov: 0.7 };

    fn heard(band: &mut Band) -> Vec<Tale> {
        let mut heard = Heard::default();
        band.mix(&mut heard, &VIEW, &[]);
        heard.tales
    }

    #[test]
    fn one_music_fades_into_the_next() {
        let mut band = Band::new(library());
        let music = |play: &str| Music { play: play.into(), fade: 2.0, ..Music::default() };
        band.play(&music("gold"), 0.0);
        assert_eq!(heard(&mut band)[0].placing.level, MUSIC, "the first one does not have to wait");
        band.play(&music("road"), 3.0);
        assert_eq!(band.music[1].since, 3.0);
        band.go_on(1.0);
        let both = heard(&mut band);
        assert_eq!(both.len(), 2);
        assert!((both[0].placing.level - both[1].placing.level).abs() < 0.1);
        band.go_on(1.1);
        assert_eq!(heard(&mut band).iter().map(|it| it.track).collect::<Vec<_>>(), [1]);
        // It goes round and round.
        band.go_on(500.0);
        assert_eq!(heard(&mut band).len(), 1);
        band.play(&music("none"), 0.0);
        band.go_on(2.1);
        assert!(heard(&mut band).is_empty());
    }

    #[test]
    fn sounds_come_from_their_place_and_end() {
        let mut band = Band::new(library());
        let cue = |text: &str| serde_json::from_str::<Cue>(text).unwrap();
        band.sound(&cue(r#"{"play":"buzz"}"#), Some(vec3(4.0, 0.0, 0.0)));
        band.sound(&cue(r#"{"play":"door"}"#), Some(vec3(-4.0, 0.0, 0.0)));
        let mut all = Heard::default();
        band.mix(&mut all, &VIEW, &[]);
        // East is on the right of whoever looks north.
        assert!(all.tales[0].placing.side > 0.5 && all.noises[0].placing.side < -0.5);
        band.go_on(0.6);
        assert!(heard(&mut band).is_empty());
        band.sound(&cue(r#"{"play":"road"}"#), None);
        band.sound(&cue(r#"{"play":"road","ends":true}"#), None);
        band.go_on(0.4);
        assert!(heard(&mut band).is_empty());
    }
}
