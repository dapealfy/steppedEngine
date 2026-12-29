//! Plays what one hears in Play. It knows nothing about the island: whoever plays
//! says in every frame what is to be heard, how loud, and from where. Sounds that
//! go on are read from the disk while they play, so they take hardly any memory.

mod ears;
mod made;
mod master;
mod motor;
mod radio;
mod tape;
mod voices;

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

use kira::backend::{Backend, DefaultBackend};
use kira::track::MainTrackBuilder;
use kira::{AudioManager, AudioManagerSettings};
use studio_assets::Pack;
use studio_assets::sounds::{Sound, SoundIndex};
use studio_assets::story::StoryIndex;
use studio_assets::voices::VoiceIndex;

pub use ears::Placing;
pub use motor::Motor;
pub use radio::Aired;
pub use tape::{RATE, Tape};

use ears::Wishes;
use made::Made;
use master::{Keep, Master};
use motor::{Chance, Driving, Recorded};
use radio::{Radio, Unpacker};
use voices::{Format, Once, Played, Reader, Ready, Tale, load};

/// Longer than this, a sound is read from the disk while it plays.
const LONG: f32 = 25.0;
/// The recording that the engine of a car is made from.
const ENGINE: &str = "engine";

/// Something that is to be heard now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Noise<'a> {
    /// The same for as long as it is the same noise. A short sound begins when its
    /// key appears for the first time.
    pub key: u64,
    /// The name of the sound in the library.
    pub sound: &'a str,
    pub placing: Placing,
}

/// Somebody says something now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Said {
    /// The same for as long as they say it.
    pub key: u64,
    /// The number of the line in the library of voices.
    pub line: usize,
    pub placing: Placing,
}

/// A recording of the story that is heard now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Told {
    /// The same for as long as it is heard.
    pub key: u64,
    /// The number of the recording in the library of the story.
    pub track: usize,
    /// Seconds since it began. That keeps it together with the picture.
    pub since: f32,
    /// Its pitch is how fast the picture goes on.
    pub placing: Placing,
}

/// The takes of a short sound, and which one was played last.
struct Takes {
    takes: Vec<(Arc<[i16]>, Format)>,
    last: usize,
}

/// An endless sound: how it is to be heard, how far it has got, and how many of those
/// frames are a second.
struct Long {
    wishes: Arc<Wishes<5>>,
    played: Arc<Played>,
    rate: f32,
}

/// Fills the stores of endless sounds, until it is dropped.
struct Filling(Arc<AtomicBool>);

impl Drop for Filling {
    fn drop(&mut self) {
        self.0.store(true, Relaxed);
    }
}

pub struct Sounds<B: Backend = DefaultBackend> {
    /// Only gone while everything is dropped.
    manager: Option<AudioManager<B>>,
    master: Arc<Master>,
    endless: HashMap<String, Long>,
    takes: HashMap<String, Takes>,
    /// Short sounds that have begun, by their keys.
    begun: HashMap<u64, Arc<Wishes<5>>>,
    engine: Option<Recorded>,
    driving: Option<Arc<Wishes<12>>>,
    chance: Chance,
    /// What people say. A line is only read from the disk once somebody says it.
    voices: Option<Pack<VoiceIndex>>,
    said: HashMap<u64, Arc<Wishes<5>>>,
    /// What is said and played in the story, which is read when it begins, too.
    story: Option<Pack<StoryIndex>>,
    told: HashMap<u64, Arc<Wishes<6>>>,
    radio: Option<Radio>,
    /// Reads from the disk: a thread, or nobody else. Songs are unpacked by another one.
    filling: Option<Filling>,
    reader: Option<Reader>,
    unpacker: Option<Unpacker>,
}

impl Sounds {
    /// Opens the loudspeakers and the sounds in the library. `seed` decides where
    /// endless sounds begin.
    pub fn open(library: &Path, seed: u32) -> Result<Self, String> {
        let mut sounds = Self::with(library, seed)?;
        let mut reader = sounds.reader.take().expect("it was just made");
        reader.fill()?;
        let stop = Arc::new(AtomicBool::new(false));
        sounds.filling = Some(Filling(stop.clone()));
        std::thread::spawn(move || {
            while !stop.load(Relaxed) {
                if let Err(problem) = reader.fill() {
                    // What is missing stays silent, and the game goes on.
                    eprintln!("no more sound from the library: {problem}");
                    return;
                }
                std::thread::sleep(Duration::from_millis(120));
            }
        });
        Ok(sounds)
    }

    /// Opens the songs of the radio as well.
    pub fn open_radio(&mut self, library: &Path) -> Result<(), String> {
        let (radio, unpacker) = Radio::open(library)?;
        self.radio = Some(radio);
        std::thread::spawn(move || unpacker.work());
        Ok(())
    }
}

impl Sounds<Tape> {
    /// The same without loudspeakers, for [`Sounds::record`].
    pub fn tape(library: &Path, seed: u32) -> Result<Self, String> {
        Self::with(library, seed)
    }

    pub fn open_radio(&mut self, library: &Path) -> Result<(), String> {
        let (radio, unpacker) = Radio::open(library)?;
        (self.radio, self.unpacker) = (Some(radio), Some(unpacker));
        Ok(())
    }

    /// What is heard next, left and right in turn, [`RATE`] times a second.
    pub fn record(&mut self, sound: &mut [f32]) -> Result<(), String> {
        for part in sound.chunks_mut(2 * 512) {
            if let Some(reader) = &mut self.reader {
                reader.fill()?;
            }
            if let Some(unpacker) = &mut self.unpacker {
                unpacker.fill();
            }
            if let Some(manager) = &mut self.manager {
                manager.backend_mut().record(part);
            }
        }
        Ok(())
    }
}

impl<B: Backend> Sounds<B> {
    fn with(library: &Path, seed: u32) -> Result<Self, String>
    where
        B::Settings: Default,
        B::Error: std::fmt::Display,
    {
        let mut pack = Pack::<SoundIndex>::open(library)?;
        let mut chance = Chance(seed | 1);
        let master = Arc::new(Master::default());
        master.set_volume(1.0);
        let settings = AudioManagerSettings {
            main_track_builder: MainTrackBuilder::new().sound_capacity(256).with_effect(Keep(master.clone())),
            ..Default::default()
        };
        let mut manager = AudioManager::<B>::new(settings).map_err(|error| format!("no loudspeakers: {error}"))?;

        let mut takes = HashMap::new();
        let mut engine = None;
        let mut long: Vec<Sound> = Vec::new();
        for sound in std::mem::take(&mut pack.about.sounds) {
            let Some(first) = sound.takes.first() else { continue };
            if sound.endless || first.frames as f32 > LONG * sound.rate as f32 {
                long.push(sound);
                continue;
            }
            let format = |gain: f32| Format::new(sound.rate, sound.channels, gain);
            if sound.name == ENGINE {
                let (samples, marks) = (load(pack.read(first.block))?, first.marks.clone().into());
                engine = Some(Recorded { samples, rate: sound.rate as f32, gain: first.gain, marks });
                continue;
            }
            let loaded: Result<Vec<_>, String> =
                sound.takes.iter().map(|it| Ok((load(pack.read(it.block))?, format(it.gain)))).collect();
            takes.insert(sound.name.clone(), Takes { takes: loaded?, last: usize::MAX });
        }
        let mut reader = Reader::new(pack);
        let mut endless = HashMap::new();
        for sound in long {
            let take = &sound.takes[0];
            let wishes = Arc::new(Wishes::new(Placing::SILENT.numbers()));
            let format = Format::new(sound.rate, sound.channels, take.gain);
            // What has a beginning is heard from there.
            let begin = if sound.endless { chance.next().abs() } else { 0.0 };
            let (voice, played) = reader.track(take.block, take.frames, format, begin, wishes.clone());
            manager.play(Ready(Box::new(voice))).map_err(|error| error.to_string())?;
            endless.insert(sound.name, Long { wishes, played, rate: sound.rate as f32 });
        }
        // What is recorded takes the place of what is made here under the same name.
        for (name, voice) in made::all().filter(|it| !endless.contains_key(it.0)).collect::<Vec<_>>() {
            let wishes = Arc::new(Wishes::new(Placing::SILENT.numbers()));
            manager.play(Ready(Box::new(Made::new(voice, wishes.clone())))).map_err(|error| error.to_string())?;
            endless.insert(name.to_owned(), Long { wishes, played: Arc::default(), rate: 1.0 });
        }
        Ok(Self {
            manager: Some(manager),
            master,
            endless,
            takes,
            begun: HashMap::new(),
            engine,
            driving: None,
            chance,
            voices: None,
            said: HashMap::new(),
            story: None,
            told: HashMap::new(),
            radio: None,
            filling: None,
            reader: Some(reader),
            unpacker: None,
        })
    }

    /// Opens the library of voices as well. Without it nobody says a word.
    pub fn open_voices(&mut self, library: &Path) -> Result<(), String> {
        self.voices = Some(Pack::open(library)?);
        Ok(())
    }

    /// Everything that is being said from now on. Whoever is not on the list any more falls
    /// silent in the middle of a word.
    pub fn speak(&mut self, said: &[Said]) {
        self.said.retain(|key, wishes| {
            let goes_on = said.iter().any(|it| it.key == *key);
            if !goes_on {
                wishes.set(Placing::SILENT.numbers());
            }
            goes_on
        });
        for it in said {
            if let Some(wishes) = self.said.get(&it.key) {
                wishes.set(it.placing.numbers());
                continue;
            }
            let wishes = Arc::new(Wishes::new(it.placing.numbers()));
            // Even if something is wrong with it, it is not tried again.
            self.said.insert(it.key, wishes.clone());
            let Some(voices) = &mut self.voices else { continue };
            let Some(line) = voices.about.lines.get(it.line) else { continue };
            let (block, format) = (line.block, Format::new(voices.about.rate, 1, line.gain));
            let (Ok(samples), Some(manager)) = (load(voices.read(block)), &mut self.manager) else { continue };
            let _ = manager.play(Ready(Box::new(Once::new(samples, format, wishes))));
        }
    }

    /// Opens the voices and the music of the story as well.
    pub fn open_story(&mut self, library: &Path) -> Result<(), String> {
        self.story = Some(Pack::open(library)?);
        Ok(())
    }

    /// Everything of the story that is heard from now on. Whatever is not on the list any more
    /// ends at once, without a click.
    pub fn tell(&mut self, told: &[Told]) {
        self.told.retain(|key, wishes| {
            let goes_on = told.iter().any(|it| it.key == *key);
            if !goes_on {
                let mut numbers = wishes.get();
                numbers[0] = Placing::SILENT.level;
                wishes.set(numbers);
            }
            goes_on
        });
        for it in told {
            let [level, side, width, clear, pitch] = it.placing.numbers();
            let numbers = [level, side, width, clear, pitch, it.since];
            if let Some(wishes) = self.told.get(&it.key) {
                wishes.set(numbers);
                continue;
            }
            let wishes = Arc::new(Wishes::new(numbers));
            // Even if something is wrong with it, it is not tried again.
            self.told.insert(it.key, wishes.clone());
            let Some(story) = &mut self.story else { continue };
            let Some(track) = story.about.tracks.get(it.track).cloned() else { continue };
            let format = Format::new(track.rate, track.channels, track.gain);
            let (Ok(samples), Some(manager)) = (load(story.read(track.block)), &mut self.manager) else { continue };
            let _ = manager.play(Ready(Box::new(Tale::new(samples, format, track.circle, wishes))));
        }
    }

    /// The song that is on the radio from now on, if any is. Without its songs the radio is silent.
    pub fn air(&mut self, aired: Option<Aired>) {
        let voice = self.radio.as_mut().and_then(|it| it.air(aired));
        if let (Some(voice), Some(manager)) = (voice, &mut self.manager) {
            let _ = manager.play(Ready(Box::new(voice)));
        }
    }

    /// The key of the song that one hears on the radio, and how many seconds after its beginning it is.
    pub fn aired(&self) -> Option<(u64, f32)> {
        self.radio.as_ref()?.heard()
    }

    pub fn set_rain(&self, rain: f32) {
        self.master.set_rain(rain);
    }

    /// From 0 for silence to 1.
    pub fn set_volume(&mut self, share: f32) {
        self.master.set_volume(share);
    }

    /// The names of all sounds that it can play.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.endless.keys().chain(self.takes.keys()).map(String::as_str)
    }

    /// How many seconds after its beginning an endless sound is, while one hears it.
    pub fn played(&self, name: &str) -> Option<f32> {
        let long = self.endless.get(name)?;
        long.played.frames().map(|it| it as f32 / long.rate)
    }

    /// Everything that is to be heard from now on. Without news for a while, all
    /// of it fades away.
    pub fn hear(&mut self, noises: &[Noise<'_>], motor: Option<Motor>) {
        self.master.go_on();
        for (name, long) in &self.endless {
            let wanted = noises.iter().find(|it| it.sound == name).map_or(Placing::SILENT, |it| it.placing);
            long.wishes.set(wanted.numbers());
        }
        for noise in noises {
            match self.begun.get(&noise.key) {
                Some(wishes) => wishes.set(noise.placing.numbers()),
                None if self.takes.contains_key(noise.sound) => self.begin(noise),
                None => {}
            }
        }
        self.begun.retain(|key, _| noises.iter().any(|it| it.key == *key));
        self.drive(motor);
    }

    fn begin(&mut self, noise: &Noise<'_>) {
        let wishes = Arc::new(Wishes::new(noise.placing.numbers()));
        // Even if there is no room for it, it is not tried again.
        self.begun.insert(noise.key, wishes.clone());
        let Some(takes) = self.takes.get_mut(noise.sound) else { return };
        // Any but the one before.
        let count = takes.takes.len();
        let pick = (self.chance.next().abs() * count as f32) as usize % count;
        takes.last = if pick == takes.last { (pick + 1) % count } else { pick };
        let (samples, format) = takes.takes[takes.last].clone();
        if let Some(manager) = &mut self.manager {
            let _ = manager.play(Ready(Box::new(Once::new(samples, format, wishes))));
        }
    }

    fn drive(&mut self, motor: Option<Motor>) {
        let Some(engine) = &self.engine else { return };
        if self.driving.is_none() && motor.is_some() {
            let wishes = Arc::new(Wishes::new(Motor::SILENT.numbers()));
            let voice = Driving::new(engine.clone(), wishes.clone());
            if let Some(manager) = &mut self.manager {
                let _ = manager.play(Ready(Box::new(voice)));
            }
            self.driving = Some(wishes);
        }
        if let Some(wishes) = &self.driving {
            match motor {
                Some(motor) => wishes.set(motor.numbers()),
                None => {
                    // It fades where it is.
                    let [_, rest @ ..] = wishes.get();
                    let mut numbers = [Placing::SILENT.level; 12];
                    numbers[1..].copy_from_slice(&rest);
                    wishes.set(numbers);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;
    use std::path::PathBuf;

    use studio_assets::PackWriter;
    use studio_assets::sounds::Take;

    use super::*;

    const HERE: Placing = Placing { level: 0.0, side: 0.0, width: 0.0, clear: 20_000.0, pitch: 1.0 };
    /// Frames of the loudspeakers for one of the game, and those of a second.
    const FRAME: usize = 800;
    const SECOND: usize = 60;

    fn tone(hertz: f32, height: f32, seconds: f32) -> Vec<i16> {
        let count = (seconds * RATE as f32) as usize;
        (0..count).map(|it| ((TAU * hertz * it as f32 / RATE as f32).sin() * height * 32_767.0) as i16).collect()
    }

    /// A library with a hum that goes on, a tick, and an engine.
    fn library(name: &str) -> PathBuf {
        let file = std::env::temp_dir().join(format!("studio-sound-{}-{name}.pack", std::process::id()));
        let mut pack = PackWriter::create(&file).unwrap();
        // Forty firings, each of which rings for a moment.
        let marks: Vec<usize> = (0..40).map(|it| 600 + it * 1160).collect();
        let mut engine = vec![0_i16; 48_000];
        for mark in &marks {
            for (index, sample) in tone(200.0, 0.5, 0.02).into_iter().enumerate() {
                engine[mark + index] = (f32::from(sample) * (-(index as f32) / 200.0).exp()) as i16;
            }
        }
        let mut sounds = Vec::new();
        for (name, samples, endless, marks) in [
            ("hum", tone(500.0, 0.25, 1.5), true, Vec::new()),
            ("tick", tone(1000.0, 0.5, 0.05), false, Vec::new()),
            ("engine", engine, false, marks),
        ] {
            let bytes: Vec<u8> = samples.iter().flat_map(|it| it.to_le_bytes()).collect();
            let take = Take { block: pack.add(&bytes).unwrap(), frames: samples.len(), gain: 1.0, marks };
            sounds.push(Sound { name: name.into(), rate: RATE, channels: 1, endless, takes: vec![take] });
        }
        pack.finish(SoundIndex { sounds }).unwrap();
        file
    }

    fn open(name: &str) -> Sounds<Tape> {
        let file = library(name);
        let sounds = Sounds::tape(&file, 5).unwrap();
        // It stays open for as long as it is needed.
        std::fs::remove_file(file).unwrap();
        sounds
    }

    /// What the left ear hears in so many frames of the game.
    fn play(sounds: &mut Sounds<Tape>, frames: usize, wanted: impl Fn(usize) -> Vec<Noise<'static>>) -> Vec<f32> {
        let mut heard = Vec::new();
        for frame in 0..frames {
            sounds.hear(&wanted(frame), None);
            heard.extend(record(sounds, FRAME));
        }
        heard
    }

    fn record(sounds: &mut Sounds<Tape>, frames: usize) -> Vec<f32> {
        let mut part = vec![0.0; 2 * frames];
        sounds.record(&mut part).unwrap();
        part.chunks_exact(2).map(|it| it[0]).collect()
    }

    fn strength(samples: &[f32]) -> f32 {
        (samples.iter().map(|it| it * it).sum::<f32>() / samples.len() as f32).sqrt()
    }

    fn largest_step(samples: &[f32]) -> f32 {
        samples.windows(2).fold(0.0, |most, it| most.max((it[1] - it[0]).abs()))
    }

    #[test]
    fn a_sound_goes_on_without_a_click_until_it_is_no_longer_wanted() {
        let mut sounds = open("endless");
        let hum = Noise { key: 1, sound: "hum", placing: HERE };
        let mut heard = play(&mut sounds, 4 * SECOND, |_| vec![hum]);
        let loud = strength(&heard[2 * 48_000..]);
        assert!((loud - 0.177).abs() < 0.01, "as loud as it was recorded: {loud}");
        // It tells how far it is, and starts over at its end.
        let before = sounds.played("hum").unwrap();
        heard.extend(play(&mut sounds, SECOND / 2, |_| vec![hum]));
        let went = (sounds.played("hum").unwrap() - before).rem_euclid(1.5);
        assert!((went - 0.5).abs() < 0.02, "{went} s in half a second");
        heard.extend(play(&mut sounds, SECOND, |_| Vec::new()));
        assert_eq!(sounds.played("hum"), None);
        assert!(strength(&heard[heard.len() - 9_600..]) < 1e-4);
        // Never steeper than the hum itself, not even where its recording starts over.
        let step = largest_step(&heard);
        assert!(step < 0.25 * TAU * 500.0 / RATE as f32 * 1.1, "it jumps by {step}");
    }

    #[test]
    fn a_short_sound_is_heard_once_for_each_key() {
        let mut sounds = open("short");
        let tick = |key| Noise { key, sound: "tick", placing: HERE };
        // Its key stays on the list for a while, and later there is another.
        let heard = play(&mut sounds, 2 * SECOND, |frame| match frame {
            30..=50 => vec![tick(1)],
            80 => vec![tick(2)],
            _ => Vec::new(),
        });
        let loud: Vec<bool> = heard.chunks(2400).map(|it| strength(it) > 0.05).collect();
        let begins = loud.windows(2).filter(|it| !it[0] && it[1]).count();
        assert_eq!(begins, 2, "{loud:?}");
        // What it does not know stays silent.
        let unknown = Noise { key: 3, sound: "trumpet", placing: HERE };
        assert!(strength(&play(&mut sounds, 20, |_| vec![unknown])) < 1e-3);
    }

    #[test]
    fn a_line_is_heard_once_and_stops_when_somebody_falls_silent() {
        use studio_assets::voices::{Line, Voice};
        let file = std::env::temp_dir().join(format!("studio-sound-{}-voices.pack", std::process::id()));
        let mut pack = PackWriter::create(&file).unwrap();
        let samples = tone(300.0, 0.5, 1.0);
        let bytes: Vec<u8> = samples.iter().flat_map(|it| it.to_le_bytes()).collect();
        let line = |block| Line { voice: 0, cue: "hello".into(), words: "Hi!".into(), block, frames: samples.len(), gain: 1.0, mouth: Vec::new() };
        let lines = vec![line(pack.add(&bytes).unwrap())];
        pack.finish(VoiceIndex { rate: RATE, voices: vec![Voice { name: "ann".into(), woman: true, suits: Vec::new(), pitch: 1.0 }], lines }).unwrap();
        let mut sounds = open("said");
        sounds.open_voices(&file).unwrap();
        std::fs::remove_file(file).unwrap();
        let mut heard = Vec::new();
        let said = |key| Said { key, line: 0, placing: HERE };
        for frame in 0..4 * SECOND {
            // To its end, although it stays on the list, and another that is cut short.
            let now = match frame {
                0..90 => vec![said(1)],
                120..135 => vec![said(2)],
                _ => Vec::new(),
            };
            sounds.speak(&now);
            sounds.hear(&[], None);
            heard.extend(record(&mut sounds, FRAME));
        }
        let loud = heard.chunks(2400).filter(|it| strength(it) > 0.05).count();
        assert!((23..30).contains(&loud), "{loud} twentieths of a second, and not 20 and 6");
        assert!(largest_step(&heard) < 0.5 * TAU * 300.0 / RATE as f32 * 1.3);
        // Nobody knows that line.
        sounds.speak(&[Said { key: 9, line: 7, placing: HERE }]);
        assert!(strength(&record(&mut sounds, FRAME)) < 1e-4);
    }

    #[test]
    fn the_story_is_heard_where_the_picture_is() {
        use studio_assets::story::Track;
        let file = std::env::temp_dir().join(format!("studio-sound-{}-story.pack", std::process::id()));
        let mut pack = PackWriter::create(&file).unwrap();
        // Half a second of nothing, and then half a second of something.
        let mut samples = vec![0_i16; RATE as usize / 2];
        samples.extend(tone(300.0, 0.5, 0.5));
        let bytes: Vec<u8> = samples.iter().flat_map(|it| it.to_le_bytes()).collect();
        let block = pack.add(&bytes).unwrap();
        let track = |name: &str, circle| Track {
            name: name.into(), rate: RATE, channels: 1, block, frames: samples.len(), gain: 1.0, circle, text: String::new(), mouth: Vec::new(),
        };
        pack.finish(StoryIndex { tracks: vec![track("once", false), track("round", true)] }).unwrap();
        let mut sounds = open("told");
        sounds.open_story(&file).unwrap();
        std::fs::remove_file(file).unwrap();
        // In twentieths of a second, whether it is heard.
        let mut heard_at = |pitch: f32, track: usize, since: &dyn Fn(f32) -> Option<f32>| -> Vec<bool> {
            let mut all = Vec::new();
            for frame in 0..2 * SECOND + SECOND / 2 {
                let placing = Placing { pitch, ..HERE };
                let told = since(frame as f32 / SECOND as f32).map(|since| Told { key: 1 + track as u64, track, since, placing });
                sounds.tell(told.as_slice());
                sounds.hear(&[], None);
                all.extend(record(&mut sounds, FRAME));
            }
            all.chunks(2400).map(|it| strength(it) > 0.05).collect()
        };
        let mut heard = |track: usize, since: &dyn Fn(f32) -> Option<f32>| heard_at(1.0, track, since);
        let once = heard(0, &|time| Some(time));
        assert!((10..=11).contains(&once.iter().filter(|it| **it).count()), "{once:?}");
        assert!(once[10] && !once[9] && !once[21], "{once:?}");
        let round = heard(1, &|time| Some(time));
        assert!(round[12] && !round[25] && round[32], "{round:?}");
        // The picture jumps ahead, and later the scene is over.
        let jumps = heard(0, &|time| (time < 0.4).then_some(time + if time < 0.1 { 0.0 } else { 0.5 }));
        assert!(jumps[4] && jumps[6] && !jumps[10], "{jumps:?}");
        // At a quarter of the pace the first half is over after two seconds.
        let slow = heard_at(0.25, 0, &|time| Some(0.25 * time));
        assert!(!slow[38] && slow[42] && slow[47], "{slow:?}");
    }

    #[test]
    fn a_song_on_the_radio_is_unpacked_while_one_hears_it() {
        let file = studio_assets::library_folder().join(studio_assets::radio::FILE);
        let Ok(about) = studio_assets::radio::index(&file) else { return };
        let mut sounds = open("radio");
        sounds.open_radio(&file).unwrap();
        let on = |key: u64, song: usize, since: f32| Some(Aired { key, song, since, placing: Placing { width: 1.0, ..HERE } });
        let hear = |sounds: &mut Sounds<Tape>, aired: Option<Aired>, seconds: f32| -> Vec<f32> {
            let frames = (seconds * SECOND as f32) as usize;
            (0..frames).flat_map(|_| {
                sounds.air(aired);
                sounds.hear(&[], None);
                record(sounds, FRAME)
            }).collect()
        };
        assert_eq!(sounds.aired(), None);
        for (song, own) in about.songs.iter().enumerate() {
            // It begins in the middle, is as loud as the library, and tells how far it is.
            let key = 1 + song as u64;
            let heard = hear(&mut sounds, on(key, song, 60.0), 8.0);
            let decibels = 20.0 * strength(&heard[48_000..]).log10();
            assert!((-38.0..-22.0).contains(&decibels), "{}: {decibels:.1} dB", own.title);
            assert!(heard.chunks(4800).skip(4).all(|it| strength(it) > 1e-4), "{} has a gap", own.title);
            let (last, since) = sounds.aired().unwrap();
            assert!(last == key && (67.4..68.1).contains(&since), "{}: {since} s", own.title);
        }
        // After its end nothing goes on, and it says the same again and again.
        let (own, mut before) = (&about.songs[0], None);
        let close = on(9, 0, own.seconds() - 1.0);
        let ended = (0..60).find_map(|_| {
            hear(&mut sounds, close, 0.5);
            let now = sounds.aired();
            now.filter(|_| std::mem::replace(&mut before, now) == now)
        });
        let (key, since) = ended.expect("it ends");
        assert!(key == 9 && since > own.seconds() - 0.5, "{since} of {} s", own.seconds());
        assert!(strength(&hear(&mut sounds, close, 0.5)) < 1e-4);
        // Whoever turns it off hears nothing soon.
        hear(&mut sounds, on(10, 0, 30.0), 1.0);
        let fades = hear(&mut sounds, None, 1.0);
        assert!(strength(&fades[24_000..]) < 1e-4 && sounds.aired().is_none());
    }

    #[test]
    fn everything_fades_when_the_game_says_nothing_any_more() {
        let mut sounds = open("news");
        let hum = Noise { key: 1, sound: "hum", placing: HERE };
        play(&mut sounds, SECOND, |_| vec![hum]);
        let heard = record(&mut sounds, 48_000);
        assert!(strength(&heard[..9_600]) > 0.15, "a short pause changes nothing");
        assert_eq!(strength(&heard[40_000..]), 0.0);
        assert!(largest_step(&heard) < 0.02);
        // And it comes back.
        assert!(strength(&play(&mut sounds, SECOND, |_| vec![hum])[24_000..]) > 0.17);
    }

    #[test]
    fn rain_is_audible_and_obeys_mute() {
        let mut sounds = open("rain");
        sounds.set_rain(1.0);
        let wet = play(&mut sounds, SECOND, |_| vec![]);
        assert!((0.01..0.09).contains(&strength(&wet[24_000..])));
        sounds.set_volume(0.0);
        let muted = play(&mut sounds, SECOND, |_| vec![]);
        assert!(strength(&muted[24_000..]) < 1e-4);
    }

    #[test]
    fn it_follows_the_volume_and_never_gets_too_loud() {
        let mut sounds = open("volume");
        let hum = |level| Noise { key: 1, sound: "hum", placing: Placing { level, ..HERE } };
        sounds.set_volume(0.5);
        let half = strength(&play(&mut sounds, SECOND, |_| vec![hum(0.0)])[24_000..]);
        assert!((half - 0.25 * 0.177).abs() < 0.004, "{half}");
        sounds.set_volume(0.0);
        assert!(strength(&play(&mut sounds, SECOND, |_| vec![hum(0.0)])[24_000..]) < 1e-4);
        sounds.set_volume(1.0);
        // Thirty times as loud as there is room for.
        let loud = play(&mut sounds, SECOND, |_| vec![hum(30.0)]);
        let most = loud.iter().fold(0.0_f32, |most, it| most.max(it.abs()));
        assert!((0.8..=0.97).contains(&most), "{most}");
    }

    #[test]
    fn an_engine_fires_as_often_as_it_turns() {
        let mut sounds = open("engine");
        let motor = Motor { placing: HERE, runs: 1.0, load: 1.0, ..Motor::SILENT };
        for revs in [900.0, 3000.0, 6000.0] {
            let mut heard = Vec::new();
            for _ in 0..SECOND {
                sounds.hear(&[], Some(Motor { revs, ..motor }));
                heard.extend(record(&mut sounds, FRAME));
            }
            let heard = &heard[24_000..];
            // Two firings a turn. A sound that repeats itself is like itself that much later.
            let period = (RATE as f32 * 60.0 / (2.0 * revs)).round() as usize;
            let alike = |late: usize| -> f32 { heard.iter().zip(&heard[late..]).map(|(a, b)| a * b).sum() };
            let (whole, half) = (alike(period) / alike(0), alike(period / 2) / alike(0));
            assert!(whole > 0.5 && half < 0.8 * whole, "at {revs}: {whole} after a firing, {half} after half of one");
        }
        // Without a car, it falls silent.
        sounds.hear(&[], None);
        let mut last = Vec::new();
        for _ in 0..SECOND {
            sounds.hear(&[], None);
            last = record(&mut sounds, FRAME);
        }
        assert!(strength(&last) < 1e-4);
    }
}
