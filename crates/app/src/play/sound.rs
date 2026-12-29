//! Hands what one hears in Play to the loudspeakers, or to a file.

use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use studio_assets::{library_folder, radio, sounds, story, voices};
use studio_play::{Heard, Placing};
use studio_sound::{Aired, Motor, Noise, RATE, Said, Sounds, Tape, Told};

/// What the club plays, by its name in the library.
const MUSIC: &str = "party";

pub struct Loudspeakers {
    /// Only gone while they are closed.
    sounds: Option<Sounds>,
}

impl Loudspeakers {
    pub fn open() -> Result<Self, String> {
        let mut sounds = Sounds::open(&library_folder().join(sounds::FILE), seed())?;
        if let Err(problem) = sounds.open_voices(&library_folder().join(voices::FILE)) {
            eprintln!("nobody speaks: {problem}");
        }
        if let Err(problem) = sounds.open_story(&library_folder().join(story::FILE)) {
            eprintln!("the story is silent: {problem}");
        }
        if let Err(problem) = sounds.open_radio(&library_folder().join(radio::FILE)) {
            eprintln!("the radio is silent: {problem}");
        }
        Ok(Self { sounds: Some(sounds) })
    }

    /// How far the music of the club has got, in seconds, while one hears it.
    pub fn music(&self) -> Option<f32> {
        self.sounds.as_ref()?.played(MUSIC)
    }

    /// The song that one hears on the radio, by its key, and how many seconds of it are over.
    pub fn aired(&self) -> Option<(u64, f32)> {
        self.sounds.as_ref()?.aired()
    }

    pub fn play(&mut self, heard: &Heard, rain: f32) {
        if let Some(sounds) = &mut self.sounds {
            sounds.set_rain(rain);
            sounds.speak(&said(heard));
            sounds.tell(&told(heard));
            sounds.air(aired(heard));
            sounds.hear(&noises(heard), motor(heard));
        }
    }
}

impl Drop for Loudspeakers {
    /// Without news the sounds fade away by themselves. Closed at once, they
    /// would end with a click.
    fn drop(&mut self) {
        if let Some(sounds) = self.sounds.take() {
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(800));
                drop(sounds);
            });
        }
    }
}

/// Writes what one would hear to a file, to check it without loudspeakers.
pub struct Recorder {
    sounds: Sounds<Tape>,
    samples: Vec<i16>,
    last: Heard,
    /// What it took to find out what is heard, all in all and at most.
    took: Duration,
    longest: Duration,
    times: u32,
    /// What it took to turn that into sound.
    mixed: Duration,
}

impl Recorder {
    pub fn music(&self) -> Option<f32> {
        self.sounds.played(MUSIC)
    }

    pub fn aired(&self) -> Option<(u64, f32)> {
        self.sounds.aired()
    }

    pub fn set_rain(&self, rain: f32) {
        self.sounds.set_rain(rain);
    }

    pub fn open() -> Result<Self, String> {
        let mut sounds = Sounds::tape(&library_folder().join(sounds::FILE), 7)?;
        // Without them nobody speaks.
        let _ = sounds.open_voices(&library_folder().join(voices::FILE));
        let _ = sounds.open_story(&library_folder().join(story::FILE));
        let _ = sounds.open_radio(&library_folder().join(radio::FILE));
        let none = Duration::ZERO;
        Ok(Self {
            sounds,
            samples: Vec::new(),
            last: Heard::default(),
            took: none,
            longest: none,
            times: 0,
            mixed: none,
        })
    }

    /// Goes on for `seconds` with what is heard now, which it took so long to
    /// find out.
    pub fn add(&mut self, heard: Heard, seconds: f32, took: Duration) -> Result<(), String> {
        let mut part = vec![0.0; 2 * (seconds * RATE as f32).round() as usize];
        let started = Instant::now();
        self.sounds.speak(&said(&heard));
        self.sounds.tell(&told(&heard));
        self.sounds.air(aired(&heard));
        self.sounds.hear(&noises(&heard), motor(&heard));
        self.sounds.record(&mut part)?;
        self.mixed += started.elapsed();
        self.samples.extend(part.iter().map(|it| (it * 32_767.0) as i16));
        self.last = heard;
        self.took += took;
        self.longest = self.longest.max(took);
        self.times += 1;
        Ok(())
    }

    pub fn write(&self, file: &Path) -> Result<(), String> {
        sounds::write_wav(file, RATE, 2, &self.samples)
    }

    /// What was to be heard at the end, the loudest first.
    pub fn report(&self) -> String {
        let mut noises = self.last.noises.clone();
        noises.sort_by(|a, b| b.placing.level.total_cmp(&a.placing.level));
        let names: Vec<_> = noises.iter().map(|it| format!("{} {:.0}", it.sound, it.placing.level)).collect();
        let average = self.took.as_secs_f32() * 1000.0 / self.times.max(1) as f32;
        let longest = self.longest.as_secs_f32() * 1000.0;
        let car = self.last.car.map(|it| format!("; car at {:.0} m/s, {:.0} turns", it.speed, it.revs));
        let car = car.unwrap_or_default();
        let length = self.samples.len() as f32 / (2 * RATE) as f32;
        let mixed = 100.0 * self.mixed.as_secs_f32() / length.max(0.1);
        format!(
            "heard, in dB: {}{car}\nlistening took {average:.3} ms a frame, {longest:.2} ms at most, \
             and mixing {mixed:.1} % of one core",
            names.join(", ")
        )
    }
}

/// What one hears while the world goes on that fast. The slower it is, the further away and the duller is
/// everything, and what belongs to the story gets as slow as the picture. The radio stays as it is, for whoever
/// looks for a station.
pub fn at_pace(mut heard: Heard, pace: f32) -> Heard {
    let slow = 1.0 - pace;
    heard.tales.iter_mut().for_each(|it| it.placing.pitch = pace);
    let noises = heard.noises.iter_mut().map(|it| &mut it.placing).chain(heard.car.as_mut().map(|it| &mut it.placing));
    let spoken = heard.voices.iter_mut().map(|it| &mut it.placing).chain(heard.tales.iter_mut().map(|it| &mut it.placing));
    for placing in noises.chain(spoken) {
        placing.level -= 6.0 * slow;
        placing.clear = placing.clear.min(20_000.0 * 0.08_f32.powf(slow));
    }
    heard
}

/// Decides where endless sounds begin.
fn seed() -> u32 {
    SystemTime::UNIX_EPOCH.elapsed().map_or(1, |it| it.subsec_nanos())
}

fn noises(heard: &Heard) -> Vec<Noise<'static>> {
    heard.noises.iter().map(|it| Noise { key: it.key, sound: it.sound, placing: placing(it.placing) }).collect()
}

fn said(heard: &Heard) -> Vec<Said> {
    heard.voices.iter().map(|it| Said { key: it.key, line: it.line, placing: placing(it.placing) }).collect()
}

fn told(heard: &Heard) -> Vec<Told> {
    heard.tales.iter().map(|it| Told { key: it.key, track: it.track, since: it.since, placing: placing(it.placing) }).collect()
}

fn aired(heard: &Heard) -> Option<Aired> {
    heard.radio.map(|it| Aired { key: it.key, song: it.song, since: it.since, placing: placing(it.placing) })
}

fn motor(heard: &Heard) -> Option<Motor> {
    heard.car.map(|it| Motor {
        placing: placing(it.placing),
        runs: it.runs,
        revs: it.revs,
        load: it.load,
        speed: it.speed,
        rolls: it.rolls,
        rough: it.rough,
        slides: it.slides,
    })
}

fn placing(it: Placing) -> studio_sound::Placing {
    studio_sound::Placing { level: it.level, side: it.side, width: it.width, clear: it.clear, pitch: it.pitch }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn play_asks_for_every_sound_in_the_library_and_no_other() {
        let mut library: Vec<_> = sounds::names().collect();
        // The car makes its voice out of this one.
        let mut wanted: Vec<_> = studio_play::sound_names().chain(["engine"]).collect();
        library.sort_unstable();
        wanted.sort_unstable();
        assert_eq!(library, wanted);
    }
}
