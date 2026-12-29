//! What is said and heard in the story. Its lines are written down in assets/story, in a file
//! ending with `-lines.json` for every chapter, which is where the subtitles come from as well.
//! `scripts/voices/eleven.py` speaks them, `scripts/story/score.py` makes the music and the
//! sounds, and `prepare` puts all of that into one file.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::pack::{Pack, PackWriter};
use crate::sounds::LOUDNESS;
use crate::voices::{loudness, mouth, read, trimmed};
use crate::signal;

/// The name of their file in the library.
pub const FILE: &str = "story.pack";
/// Those that begin again when they are over.
const CIRCLES: [&str; 9] = ["waiting", "wall", "road", "rice", "bigroom_tape", "dial", "ringtone", "dawn", "frogs"];
/// Decibels that a whisper is quieter, and a loud word louder.
const WHISPERS: f32 = -4.0;
const SHOUTS: f32 = 2.5;

/// A line as somebody says it.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub id: String,
    pub who: String,
    /// What the subtitle calls them, and what it says.
    pub name: String,
    pub shown: String,
    /// One hears them through a phone.
    pub phone: bool,
    pub seconds: f32,
    /// How far the mouth stands open, [`crate::voices::MOUTH`] times a second, up to 255.
    pub mouth: Vec<u8>,
    /// Its recording, if there is one.
    pub track: Option<usize>,
}

/// A recording in the pack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub name: String,
    /// Samples a second, and one channel or two.
    pub rate: u32,
    pub channels: u32,
    pub block: usize,
    pub frames: usize,
    /// Multiplied by this, it is as loud as every other sound in the library.
    pub gain: f32,
    /// It begins again when it is over.
    pub circle: bool,
    /// What is said in it, if anything is, and how the mouth moves.
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub mouth: Vec<u8>,
}

impl Track {
    pub fn seconds(&self) -> f32 {
        self.frames as f32 / self.rate.max(1) as f32
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StoryIndex {
    pub tracks: Vec<Track>,
}

/// What there is to hear, without the sound itself.
pub fn index(file: &Path) -> Result<StoryIndex, String> {
    Ok(Pack::<StoryIndex>::open(file)?.about)
}

impl StoryIndex {
    pub fn find(&self, name: &str) -> Option<usize> {
        self.tracks.iter().position(|it| it.name == name)
    }
}

/// The file with all lines as they were written.
#[derive(Deserialize)]
struct Script {
    who: BTreeMap<String, String>,
    lines: Vec<Written>,
}

#[derive(Deserialize)]
struct Written {
    id: String,
    who: String,
    #[serde(default)]
    how: String,
    #[serde(default)]
    line: String,
    text: String,
    sub: Option<String>,
}

/// Every line, with its recording if there is one that says the same. Without one it takes
/// as long as somebody would need to say it.
pub fn lines(script: &str, index: &StoryIndex) -> Result<Vec<Line>, String> {
    let script: Script = serde_json::from_str(script).map_err(|error| format!("the lines of the story: {error}"))?;
    let lines = script.lines.into_iter().map(|it| {
        let track = index.tracks.iter().position(|track| track.name == it.id && track.text == it.text);
        let found = track.map(|it| &index.tracks[it]);
        Line {
            name: script.who.get(&it.who).cloned().unwrap_or_else(|| it.who.clone()),
            seconds: found.map_or(0.7 + 0.062 * it.text.len() as f32, Track::seconds),
            mouth: found.map_or_else(Vec::new, |it| it.mouth.clone()),
            track,
            shown: it.sub.unwrap_or(it.text),
            phone: it.line == "phone",
            who: it.who,
            id: it.id,
        }
    });
    Ok(lines.collect())
}

/// The lines of every chapter, as they are written down.
fn chapters() -> Result<Vec<String>, String> {
    let mut files: Vec<_> = fs::read_dir(crate::stories()).map_err(|error| error.to_string())?.flatten().map(|it| it.path()).collect();
    files.retain(|it| it.to_string_lossy().ends_with("-lines.json"));
    files.sort();
    files.iter().map(|it| fs::read_to_string(it).map_err(|error| format!("{}: {error}", it.display()))).collect()
}

/// Turns the recordings in a folder into one file.
pub fn prepare(from: &Path, to: &Path, mut tell: impl FnMut(&str)) -> Result<(), String> {
    let mut written_down = Vec::new();
    for text in chapters()? {
        let script: Script = serde_json::from_str(&text).map_err(|error| error.to_string())?;
        written_down.extend(script.lines);
    }
    let mut pack = PackWriter::create(to)?;
    let mut about = StoryIndex::default();
    let (mut silent, mut seconds) = (Vec::new(), 0.0);
    for line in written_down {
        let path = from.join("voice").join(format!("{}.wav", line.id));
        if !path.is_file() {
            silent.push(line.id);
            continue;
        }
        let (rate, channels, samples) = read(&path)?;
        if channels != 1 {
            return Err(format!("{} has more than one channel", path.display()));
        }
        let samples = trimmed(samples, rate);
        if samples.len() < rate as usize / 20 {
            return Err(format!("{} says nothing", path.display()));
        }
        let louder = match line.how.as_str() {
            "whisper" => WHISPERS,
            "upset" | "shout" => SHOUTS,
            _ => 0.0,
        };
        let gain = 10_f32.powf((LOUDNESS + louder - 20.0 * loudness(&samples, rate).max(1e-5).log10()) / 20.0);
        seconds += samples.len() as f32 / rate as f32;
        let track = Track { name: line.id, rate, channels, block: 0, frames: 0, gain, circle: false, text: line.text, mouth: mouth(&samples, rate) };
        about.tracks.push(written(&mut pack, track, &samples)?);
    }
    tell(&format!("{} lines, {seconds:.0} s in all", about.tracks.len()));
    if !silent.is_empty() {
        tell(&format!("nobody has spoken {}", silent.join(", ")));
    }
    let mut files: Vec<_> = fs::read_dir(from.join("sound"))
        .map(|it| it.flatten().map(|it| it.path()).filter(|it| it.extension().is_some_and(|it| it == "wav")).collect())
        .unwrap_or_default();
    files.sort();
    for path in &files {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let (rate, channels, samples) = read(path)?;
        let both: Vec<[f32; 2]> = samples.chunks_exact(channels as usize).map(|it| [it[0], it[it.len() - 1]]).collect();
        // Music as a whole, and short sounds where they are loudest.
        let long = both.len() as f32 > 20.0 * rate as f32;
        let loud = if long { signal::loudness(&both, rate) } else { signal::loudest(&both, rate) };
        let gain = 10_f32.powf((LOUDNESS - loud) / 20.0);
        let circle = CIRCLES.contains(&name.as_str());
        let track = Track { name, rate, channels, block: 0, frames: 0, gain, circle, text: String::new(), mouth: Vec::new() };
        about.tracks.push(written(&mut pack, track, &samples)?);
    }
    tell(&format!("{} sounds", files.len()));
    pack.finish(about)
}

/// Adds the samples of a recording, as large as numbers of 16 bits can be.
fn written(pack: &mut PackWriter, track: Track, samples: &[f32]) -> Result<Track, String> {
    let full = 0.97 / samples.iter().fold(1e-4_f32, |most, it| most.max(it.abs()));
    let numbers: Vec<i16> = samples.iter().map(|it| (it * full * 32_767.0) as i16).collect();
    let block = pack.add(bytemuck::cast_slice(&numbers))?;
    Ok(Track { block, frames: samples.len() / track.channels as usize, gain: track.gain / full, ..track })
}

/// Lines by their names.
pub fn by_name(lines: &[Line]) -> HashMap<&str, usize> {
    lines.iter().enumerate().map(|(index, it)| (it.id.as_str(), index)).collect()
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;
    use crate::sounds::write_wav;

    const SCRIPT: &str = r#"{"who":{"ann":"Ann"},"lines":[
        {"id":"one","who":"ann","how":"calm","text":"Hello there."},
        {"id":"two","who":"bob","how":"whisper","line":"phone","lang":"id","text":"Halo.","sub":"Hello."}]}"#;

    #[test]
    fn lines_without_a_recording_still_have_their_time_and_their_subtitle() {
        let track = |name: &str, text: &str| Track {
            name: name.into(), rate: 100, channels: 1, block: 0, frames: 250, gain: 1.0, circle: false, text: text.into(), mouth: vec![9],
        };
        let index = StoryIndex { tracks: vec![track("two", "Something else."), track("one", "Hello there.")] };
        let lines = lines(SCRIPT, &index).unwrap();
        assert_eq!((lines[0].name.as_str(), lines[0].track, lines[0].seconds), ("Ann", Some(1), 2.5));
        // What was recorded says something else by now.
        assert_eq!((lines[1].shown.as_str(), lines[1].track, lines[1].phone), ("Hello.", None, true));
        assert!((0.7..1.5).contains(&lines[1].seconds));
        assert_eq!(by_name(&lines)["two"], 1);
    }

    #[test]
    fn the_lines_of_every_chapter_can_be_read() {
        let all: Vec<Vec<Line>> = chapters().unwrap().iter().map(|it| lines(it, &StoryIndex::default()).unwrap()).collect();
        // Two chapters, and what is said in the streets.
        assert!(all.len() > 2 && all.iter().filter(|it| it.len() > 60).count() > 1 && all.iter().all(|it| it.len() > 5));
        let lines = all.concat();
        assert_eq!(by_name(&lines).len(), lines.len(), "two lines have the same name");
        assert!(lines.iter().all(|it| !it.shown.is_empty() && !it.name.is_empty()));
    }

    #[test]
    fn recordings_get_as_loud_as_each_other() {
        let folder = std::env::temp_dir().join(format!("studio-story-{}", std::process::id()));
        let rate = 24_000;
        let tone = |loud: f32, channels: usize| -> Vec<i16> {
            (0..rate as usize).flat_map(|it| vec![((TAU * 330.0 * it as f32 / rate as f32).sin() * loud * 32_767.0) as i16; channels]).collect()
        };
        write_wav(&folder.join("voice/gold_1.wav"), rate, 1, &tone(0.1, 1)).unwrap();
        write_wav(&folder.join("voice/gold_2.wav"), rate, 1, &tone(0.4, 1)).unwrap();
        write_wav(&folder.join("sound/dial.wav"), rate, 2, &tone(0.2, 2)).unwrap();
        let file = folder.join(FILE);
        prepare(&folder, &file, |_| {}).unwrap();
        let mut pack = Pack::<StoryIndex>::open(&file).unwrap();
        let tracks = pack.about.tracks.clone();
        let mut loud = |track: &Track| {
            let bytes = pack.read(track.block).unwrap();
            let most = bytes.chunks_exact(2).map(|it| i16::from_le_bytes([it[0], it[1]]).unsigned_abs()).max().unwrap();
            f32::from(most) * track.gain
        };
        let (first, second) = (loud(&tracks[0]), loud(&tracks[1]));
        fs::remove_dir_all(&folder).unwrap();
        assert!((first / second - 1.0).abs() < 0.02, "{first} and {second}");
        assert_eq!((tracks[2].name.as_str(), tracks[2].channels, tracks[2].circle), ("dial", 2, true));
        assert!((tracks[2].seconds() - 1.0).abs() < 1e-3 && !tracks[0].mouth.is_empty());
    }
}
