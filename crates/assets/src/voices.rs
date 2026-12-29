//! What people in the streets say: short lines in several voices, each of which has words of its
//! own, and how far the mouth stands open while one hears them. `scripts/voices/street.py` has
//! them spoken.

use std::f32::consts::TAU;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::pack::{Pack, PackWriter};
use crate::sounds::LOUDNESS;

/// The name of their file in the library.
pub const FILE: &str = "voices.pack";
/// How many times a second it is known how far the mouth stands open.
pub const MOUTH: f32 = 30.0;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct VoiceIndex {
    /// Samples a second.
    pub rate: u32,
    pub voices: Vec<Voice>,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Voice {
    pub name: String,
    pub woman: bool,
    /// Whom it suits best: how the names of their heads begin, and the names of those who always
    /// look the same, like the officers of the police.
    #[serde(default)]
    pub suits: Vec<String>,
    /// How much higher or lower it is played than it was recorded.
    #[serde(default = "as_recorded")]
    pub pitch: f32,
}

fn as_recorded() -> f32 {
    1.0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Line {
    pub voice: usize,
    /// What it is for, and the words, for whoever reads along.
    pub cue: String,
    pub words: String,
    /// Where its samples lie in the pack: numbers of 16 bits, the low byte first.
    pub block: usize,
    pub frames: usize,
    /// Multiplied by this, it is as loud as every other sound in the library.
    pub gain: f32,
    /// [`MOUTH`] times a second, up to 255.
    pub mouth: Vec<u8>,
}

/// What there is to say, without the sound itself.
pub fn index(file: &Path) -> Result<VoiceIndex, String> {
    Ok(Pack::<VoiceIndex>::open(file)?.about)
}

/// What the script writes beside the recordings.
#[derive(Deserialize)]
struct Script {
    voices: Vec<Voice>,
    lines: Vec<Spoken>,
}

#[derive(Deserialize)]
struct Spoken {
    voice: usize,
    cue: String,
    words: String,
    file: String,
}

/// Turns the recordings in a folder into one file.
pub fn prepare(from: &Path, to: &Path, mut tell: impl FnMut(&str)) -> Result<(), String> {
    let list = from.join("index.json");
    let text = fs::read_to_string(&list).map_err(|error| format!("{}: {error}", list.display()))?;
    let script: Script = serde_json::from_str(&text).map_err(|error| format!("{}: {error}", list.display()))?;
    let mut pack = PackWriter::create(to)?;
    let mut about = VoiceIndex { voices: script.voices, ..VoiceIndex::default() };
    let mut seconds = 0.0;
    for spoken in script.lines {
        if spoken.voice >= about.voices.len() || spoken.file.split('/').any(|it| it == "..") {
            return Err(format!("{}: {} belongs to nobody", list.display(), spoken.file));
        }
        let path = from.join(&spoken.file);
        let (rate, channels, samples) = read(&path)?;
        if channels != 1 {
            return Err(format!("{} has more than one channel", path.display()));
        }
        if about.rate != 0 && about.rate != rate {
            return Err(format!("{} has {rate} samples a second and the others {}", path.display(), about.rate));
        }
        about.rate = rate;
        let samples = trimmed(samples, rate);
        if samples.len() < rate as usize / 20 {
            return Err(format!("{} says nothing", path.display()));
        }
        let mouth = mouth(&samples, rate);
        let level = 20.0 * loudness(&samples, rate).max(1e-5).log10();
        let full = 0.97 / samples.iter().fold(1e-4_f32, |most, it| most.max(it.abs()));
        let numbers: Vec<i16> = samples.iter().map(|it| (it * full * 32_767.0) as i16).collect();
        seconds += samples.len() as f32 / rate as f32;
        about.lines.push(Line {
            voice: spoken.voice,
            cue: spoken.cue,
            words: spoken.words,
            block: pack.add(bytemuck::cast_slice(&numbers))?,
            frames: samples.len(),
            gain: 10_f32.powf((LOUDNESS - level) / 20.0) / full,
            mouth,
        });
    }
    tell(&format!("{} voices, {} lines, {seconds:.0} s in all", about.voices.len(), about.lines.len()));
    pack.finish(about)
}

/// All of a WAV file of 16 bits: its samples a second, how many channels it has, and the
/// samples of all of them in turn.
pub(crate) fn read(path: &Path) -> Result<(u32, u32, Vec<f32>), String> {
    let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let odd = || format!("{} is not a plain WAV file of 16 bits", path.display());
    let number = |at: usize, count: usize| -> Option<usize> {
        Some(bytes.get(at..at + count)?.iter().rev().fold(0, |sum, &it| sum << 8 | usize::from(it)))
    };
    let (mut at, mut rate, mut channels) = (12, 0, 0);
    while let (Some(name), Some(length)) = (bytes.get(at..at + 4), number(at + 4, 4)) {
        let from = at + 8;
        if name == b"fmt " {
            // Plain numbers, or the longer way of saying that.
            let plain = matches!(number(from, 2), Some(1 | 0xfffe));
            channels = number(from + 2, 2).unwrap_or(0) as u32;
            if !plain || !(1..=2).contains(&channels) || number(from + 14, 2) != Some(16) {
                return Err(odd());
            }
            rate = number(from + 4, 4).unwrap_or(0) as u32;
        } else if name == b"data" && rate > 0 {
            let samples = bytes.get(from..from + length).ok_or_else(odd)?;
            let samples = samples.chunks_exact(2).map(|it| f32::from(i16::from_le_bytes([it[0], it[1]])) / 32_768.0);
            return Ok((rate, channels, samples.collect()));
        }
        at = from + length + length % 2;
    }
    Err(odd())
}

/// What lies below so many hertz, or above if `high`.
fn passed(samples: &[f32], rate: u32, hertz: f32, high: bool) -> Vec<f32> {
    let share = 1.0 - (-TAU * hertz / rate as f32).exp();
    let mut low = 0.0;
    samples.iter().map(|it| {
        low += (it - low) * share;
        if high { it - low } else { low }
    }).collect()
}

/// How strong it is in every hundredth of a second.
fn strengths(samples: &[f32], window: usize) -> Vec<f32> {
    samples.chunks(window.max(1)).map(|it| (it.iter().map(|it| it * it).sum::<f32>() / it.len() as f32).sqrt()).collect()
}

/// Without the silence around it, and without rumble.
pub(crate) fn trimmed(samples: Vec<f32>, rate: u32) -> Vec<f32> {
    let clean = passed(&samples, rate, 70.0, true);
    let window = rate as usize / 100;
    let strengths = strengths(&clean, window);
    let most = strengths.iter().fold(0.0_f32, |most, it| most.max(*it));
    let heard = |it: &f32| *it > 0.012 * most;
    let (Some(first), Some(last)) = (strengths.iter().position(heard), strengths.iter().rposition(heard)) else { return Vec::new() };
    let (from, to) = (first.saturating_sub(2) * window, ((last + 7) * window).min(clean.len()));
    let mut kept = clean[from..to].to_vec();
    let (begins, ends) = (window / 2, 5 * window);
    let count = kept.len();
    for (index, it) in kept.iter_mut().enumerate() {
        *it *= (index as f32 / begins as f32).min((count - index) as f32 / ends as f32).min(1.0);
    }
    kept
}

/// How loud the voice is while somebody speaks.
pub(crate) fn loudness(samples: &[f32], rate: u32) -> f32 {
    let strengths = strengths(samples, rate as usize / 100);
    let most = strengths.iter().fold(0.0_f32, |most, it| most.max(*it));
    let voiced: Vec<f32> = strengths.into_iter().filter(|it| *it > 0.12 * most).collect();
    (voiced.iter().map(|it| it * it).sum::<f32>() / voiced.len().max(1) as f32).sqrt()
}

/// How far the mouth stands open. Hisses go through teeth that are almost shut.
pub(crate) fn mouth(samples: &[f32], rate: u32) -> Vec<u8> {
    let vowels = passed(&passed(samples, rate, 1300.0, false), rate, 1300.0, false);
    let strengths = strengths(&vowels, (rate as f32 / MOUTH) as usize);
    let mut sorted = strengths.clone();
    sorted.sort_by(f32::total_cmp);
    let full = sorted.get(sorted.len() * 9 / 10).copied().unwrap_or(1.0).max(1e-5);
    strengths.into_iter().map(|it| ((it / full - 0.07).max(0.0).powf(0.75).min(1.0) * 255.0) as u8).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sounds::write_wav;

    #[test]
    fn a_line_is_trimmed_and_moves_the_mouth_while_it_is_loud() {
        let folder = std::env::temp_dir().join(format!("studio-voices-{}", std::process::id()));
        fs::create_dir_all(folder.join("ann")).unwrap();
        let rate = 22_050;
        // Half a second of nothing, two sounds with a pause between them, and nothing again.
        let loud = |time: f32| (0.5..0.8).contains(&time) || (1.1..1.4).contains(&time);
        let samples: Vec<i16> = (0..2 * rate)
            .map(|it| it as f32 / rate as f32)
            .map(|time| if loud(time) { ((TAU * 220.0 * time).sin() * 12_000.0) as i16 } else { 0 })
            .collect();
        write_wav(&folder.join("ann/hello-0.wav"), rate, 1, &samples).unwrap();
        fs::write(
            folder.join("index.json"),
            r#"{"voices":[{"name":"ann","woman":true}],"lines":[{"voice":0,"cue":"hello","words":"Hi!","file":"ann/hello-0.wav"}]}"#,
        ).unwrap();
        let file = folder.join(FILE);
        prepare(&folder, &file, |_| {}).unwrap();
        let about = index(&file).unwrap();
        fs::remove_dir_all(&folder).unwrap();

        let line = &about.lines[0];
        assert_eq!((about.rate, line.cue.as_str(), line.words.as_str()), (rate, "hello", "Hi!"));
        let seconds = line.frames as f32 / rate as f32;
        assert!((0.9..1.05).contains(&seconds), "{seconds} s are left of 0.9");
        let open = |time: f32| line.mouth[(time * MOUTH) as usize];
        assert!(open(0.2) > 200 && open(0.47) < 20 && open(0.8) > 200, "{:?}", line.mouth);
    }
}
