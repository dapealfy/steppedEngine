//! Hands what one hears in Play to the loudspeakers, or to a file.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use studio_assets::{library_folder, sounds, story, voices};
use studio_play::{Heard, Placing};
use studio_sound::{Motor, Noise, RATE, Said, Sounds, Tape, Told};

/// What the club plays, by its name in the library.
const MUSIC: &str = "party";

/// How loud the player wants it. It stays that way until somebody changes it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Volume {
    share: f32,
    muted: bool,
}

impl Volume {
    const FULL: Self = Self { share: 1.0, muted: false };

    /// From a line like "0.8" or "0.8 muted".
    fn read(line: &str) -> Option<Self> {
        let mut words = line.split_whitespace();
        let share: f32 = words.next()?.parse().ok()?;
        (0.0..=1.0).contains(&share).then(|| Self { share, muted: words.next() == Some("muted") })
    }

    fn line(self) -> String {
        format!("{:.1}{}", self.share, if self.muted { " muted" } else { "" })
    }

    fn heard(self) -> f32 {
        if self.muted { 0.0 } else { self.share }
    }
}

/// Where it is kept.
fn volume_file() -> Option<PathBuf> {
    Some(studio_mcp::support_folder()?.join("volume"))
}

pub struct Loudspeakers {
    /// Only gone while they are closed.
    sounds: Option<Sounds>,
    volume: Volume,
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
        let line = volume_file().and_then(|it| std::fs::read_to_string(it).ok());
        let volume = line.and_then(|it| Volume::read(&it)).unwrap_or(Volume::FULL);
        sounds.set_volume(volume.heard());
        Ok(Self { sounds: Some(sounds), volume })
    }

    /// Changes the volume by a share of all of it, and says what it is then.
    pub fn louder(&mut self, by: f32) -> String {
        // Whoever turns it up or down wants to hear it.
        self.set(Volume { share: (self.volume.share + by).clamp(0.0, 1.0), muted: false })
    }

    /// Turns all sound off, or on again, and says which.
    pub fn mute(&mut self) -> String {
        self.set(Volume { muted: !self.volume.muted, ..self.volume })
    }

    fn set(&mut self, volume: Volume) -> String {
        self.volume = volume;
        if let Some(sounds) = &mut self.sounds {
            sounds.set_volume(volume.heard());
        }
        if let Some(file) = volume_file() {
            // If that fails, it is only as loud as before next time.
            let _ = std::fs::write(file, volume.line());
        }
        if volume.muted {
            return "Sound off · N turns it on".into();
        }
        format!("Volume {:.0}%", 100.0 * volume.share)
    }

    /// How far the music of the club has got, in seconds, while one hears it.
    pub fn music(&self) -> Option<f32> {
        self.sounds.as_ref()?.played(MUSIC)
    }

    pub fn play(&mut self, heard: &Heard, rain: f32) {
        if let Some(sounds) = &mut self.sounds {
            sounds.set_rain(rain);
            sounds.speak(&said(heard));
            sounds.tell(&told(heard));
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

    pub fn set_rain(&self, rain: f32) {
        self.sounds.set_rain(rain);
    }

    pub fn open() -> Result<Self, String> {
        let mut sounds = Sounds::tape(&library_folder().join(sounds::FILE), 7)?;
        // Without them nobody speaks.
        let _ = sounds.open_voices(&library_folder().join(voices::FILE));
        let _ = sounds.open_story(&library_folder().join(story::FILE));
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

    #[test]
    fn the_volume_survives_being_written_down() {
        for volume in [Volume::FULL, Volume { share: 0.3, muted: true }, Volume { share: 0.0, muted: false }] {
            assert_eq!(Volume::read(&volume.line()), Some(volume));
        }
        for line in ["", "loud", "2.0", "-1", "nan"] {
            assert_eq!(Volume::read(line), None, "{line}");
        }
        assert_eq!(Volume { share: 0.7, muted: true }.heard(), 0.0);
    }
}
