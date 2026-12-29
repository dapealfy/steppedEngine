//! What one hears in Play, cut from recordings that are in the public domain.
//!
//! Sounds that go on are cut so that their end runs into their beginning. Short
//! ones, like steps, come in several takes, so that none has to be heard twice
//! in a row. How loud each of them is gets measured, so that a mixer can start
//! from equally loud sounds.

mod blast;

use std::fs::{self, File};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::reel::Reel;
use crate::{PackWriter, crashes};
use crate::signal::{between, loudest, loudness, resampled};

/// The file in the library that holds them.
pub const FILE: &str = "sounds.pack";
/// Samples a second, and for sounds that have nothing much above 9 kHz.
const RATE: u32 = 44_100;
const DULL: u32 = 22_050;
/// How loud every sound is once its samples are multiplied by its gain, in
/// LUFS: endless ones as a whole, short ones in their loudest tenth of a second.
pub const LOUDNESS: f32 = -30.0;
/// The largest sample that is written, so that the numbers are used well.
const PEAK: f32 = 0.98;
/// Seconds before a passage that the filters get to settle.
const LEAD: f32 = 0.5;

/// What the pack says about itself.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SoundIndex {
    pub sounds: Vec<Sound>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sound {
    pub name: String,
    /// Samples a second.
    pub rate: u32,
    /// One, or two for left and right in turn.
    pub channels: u32,
    /// Its end runs into its beginning.
    pub endless: bool,
    pub takes: Vec<Take>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Take {
    /// Where its samples lie in the pack: numbers of 16 bits, the low byte first.
    pub block: usize,
    pub frames: usize,
    /// Multiplied by this, it is as loud as [`LOUDNESS`].
    pub gain: f32,
    /// For an engine: the frame at which each cylinder fires.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<usize>,
}

/// How a sound is cut out of a recording. Times are in seconds.
enum Cut {
    /// Goes on for ever, on both sides as it was recorded.
    Endless { from: f32, to: f32, fade: f32 },
    /// The same for a recording that is alike on both sides: one passage for
    /// each ear makes it wide.
    Widened { left: f32, right: f32, length: f32, fade: f32 },
    /// Goes on for ever, from one spot, and has a rhythm that must not stumble.
    Spot { from: f32, to: f32, fade: f32 },
    /// Once from beginning to end, on both sides.
    Whole { from: f32, to: f32 },
    /// Short ones from one spot: about where each begins, how long all of them
    /// are at most, and how long they take to fade out.
    Takes { at: &'static [f32], length: f32, fade: f32 },
    /// The same for a soft sole on hard ground: the grit below it, to which the
    /// thud of the foot is added. Steps that were recorded on stone ring like metal.
    Soles { at: &'static [f32], length: f32, fade: f32 },
    /// An explosion, which needs a second recording: see blast.rs.
    Burst,
    /// A shot of a shotgun, and the blow as it is over with him, out of the same two.
    Boom,
    Toll,
    /// An engine that runs evenly, and how often it fires a second.
    Engine { from: f32, to: f32, fires: f32 },
}

struct Source {
    name: &'static str,
    /// The folder of the recording in the downloads.
    recording: &'static str,
    cut: Cut,
    /// What lies outside of these is left out, in hertz: rumble, hum and hiss.
    band: [f32; 2],
}

const fn source(name: &'static str, recording: &'static str, band: [f32; 2], cut: Cut) -> Source {
    Source { name, recording, cut, band }
}

const FULL: f32 = 20_000.0;

/// All of them. The passages were chosen from pictures of their frequencies:
/// without voices, knocks against the microphone or passing planes.
const SOURCES: [Source; 38] = [
    // The sea.
    source("surf", "martinique_surf", [50.0, FULL], Cut::Endless { from: 62.0, to: 126.0, fade: 3.0 }),
    source("rocks", "crete_rocks", [70.0, FULL], Cut::Endless { from: 57.0, to: 113.0, fade: 2.0 }),
    source("ocean", "quobba_ocean", [35.0, 9000.0], Cut::Endless { from: 6.0, to: 55.0, fade: 4.0 }),
    source("lagoon", "bora_bora_lagoon", [45.0, 9000.0], Cut::Endless { from: 100.0, to: 160.0, fade: 3.0 }),
    // The wind.
    source("wind", "prairie_wind", [95.0, 9000.0], Cut::Endless { from: 18.0, to: 82.0, fade: 4.0 }),
    source("trees", "sasino_trees", [150.0, FULL], Cut::Endless { from: 20.0, to: 90.0, fade: 5.0 }),
    source("palms", "sitra_palms", [900.0, FULL], Cut::Endless { from: 49.5, to: 90.0, fade: 3.0 }),
    // Rivers and waterfalls.
    source("stream", "jatiluwih_channel", [200.0, FULL], Cut::Endless { from: 4.0, to: 48.0, fade: 3.0 }),
    source("falls", "siklawica_falls", [60.0, FULL], Cut::Endless { from: 20.0, to: 64.0, fade: 3.0 }),
    // What lives on the island, by day and in the evening.
    source("jungle", "abaca_forest", [160.0, FULL], Cut::Endless { from: 92.0, to: 170.0, fade: 4.0 }),
    source("insects", "flores_forest", [300.0, FULL], Cut::Endless { from: 13.5, to: 54.0, fade: 4.0 }),
    source("cicadas", "bulon_cicadas", [1500.0, FULL], Cut::Endless { from: 15.0, to: 95.0, fade: 5.0 }),
    source("paddies", "ubud_paddies", [250.0, 14_000.0], Cut::Endless { from: 38.0, to: 79.0, fade: 3.0 }),
    source("rattle", "jatiluwih_rattle", [350.0, FULL], Cut::Spot { from: 0.5, to: 53.5, fade: 0.4 }),
    source(
        "crickets",
        "kemenuh_night",
        [260.0, FULL],
        Cut::Widened { left: 8.0, right: 80.0, length: 68.0, fade: 4.0 },
    ),
    source("treefrogs", "ubud_night", [400.0, FULL], Cut::Endless { from: 4.0, to: 56.0, fade: 4.0 }),
    source("frogs", "chom_thong_frogs", [800.0, FULL], Cut::Spot { from: 20.0, to: 46.0, fade: 0.3 }),
    source("tokay", "makassar_tokay", [250.0, FULL], Cut::Takes { at: &[3.62], length: 20.6, fade: 0.4 }),
    source(
        "rooster",
        "berlin_rooster",
        [380.0, FULL],
        Cut::Takes { at: &[6.62, 16.48, 39.95, 58.4], length: 2.0, fade: 0.25 },
    ),
    // Towns.
    source("street", "kaohsiung_street", [70.0, 9000.0], Cut::Endless { from: 28.0, to: 65.0, fade: 4.0 }),
    source("city", "karachi_street", [80.0, FULL], Cut::Endless { from: 22.5, to: 53.3, fade: 3.0 }),
    source("village", "shuilin_village", [350.0, FULL], Cut::Endless { from: 104.0, to: 178.0, fade: 3.0 }),
    source("gamelan", "bali_gamelan", [120.0, 9000.0], Cut::Whole { from: 1.0, to: 158.0 }),
    // Feet.
    source(
        "step_hard",
        "braunschweig_steps",
        [250.0, 2400.0],
        Cut::Soles { at: &[130.64, 131.25, 131.88, 150.74, 153.8, 156.96], length: 0.24, fade: 0.12 },
    ),
    source(
        "step_sand",
        "braunschweig_steps",
        [200.0, FULL],
        Cut::Takes {
            at: &[130.64, 131.25, 131.88, 132.5, 150.74, 153.8, 156.96, 157.64],
            length: 0.44,
            fade: 0.2,
        },
    ),
    source(
        "step_grass",
        "baltimore_steps",
        [1600.0, FULL],
        Cut::Takes {
            at: &[19.6, 26.1, 29.2, 45.8, 52.5, 59.3, 59.65],
            length: 0.4,
            fade: 0.18,
        },
    ),
    source(
        "step_leaves",
        "dorset_steps",
        [150.0, FULL],
        Cut::Takes {
            at: &[5.06, 6.08, 6.85, 8.17, 8.92, 11.43],
            length: 0.42,
            fade: 0.2,
        },
    ),
    // Water that is hit.
    source(
        "plop",
        "currumbin_splashes",
        [140.0, FULL],
        Cut::Takes {
            at: &[10.38, 14.52, 14.9, 18.96, 19.35, 20.0, 20.55, 20.97],
            length: 0.5,
            fade: 0.32,
        },
    ),
    source("splash", "royal_park_splash", [60.0, FULL], Cut::Takes { at: &[25.15], length: 0.72, fade: 0.3 }),
    source("wash", "crete_rocks", [90.0, FULL], Cut::Takes { at: &[70.0, 78.2, 87.9], length: 3.2, fade: 1.6 }),
    // The car. Without their lowest part, the loudspeakers of a laptop can play
    // the door and the last shake of the engine as well.
    source("door", "strasbourg_garage", [130.0, FULL], Cut::Takes { at: &[142.48, 148.77], length: 0.6, fade: 0.4 }),
    source("starter", "gorzow_astra", [120.0, FULL], Cut::Takes { at: &[8.6], length: 1.0, fade: 0.3 }),
    source("stopping", "gorzow_astra", [120.0, FULL], Cut::Takes { at: &[56.5], length: 0.75, fade: 0.35 }),
    source("engine", "gorzow_astra", [30.0, 9000.0], Cut::Engine { from: 32.3, to: 36.7, fires: 41.4 }),
    // Cars that burn and explode. Somebody says at first what the fire is, and at 42 s two pieces of it
    // are joined, so each ear gets a passage from one side of that.
    source("blaze", "red_fire", [60.0, FULL], Cut::Widened { left: 6.0, right: 44.5, length: 26.0, fade: 4.0 }),
    source("blast", "red_blast", [45.0, FULL], Cut::Burst),
    // The shotgun.
    source("boom", "red_blast", [45.0, FULL], Cut::Boom),
    // It is over with him.
    source("toll", "red_blast", [25.0, FULL], Cut::Toll),
];

/// The music of the night club, which scripts/club/music.py writes into the downloads. It
/// starts over at its end without a seam.
const MUSIC: (&str, &str) = ("party", "club/music.wav");

/// Sounds that were made for the game with ElevenLabs and lie in the repository, in `assets/sounds`: what each is
/// called, how many takes there are of it, and none for one that goes on, whose end runs into its beginning. They
/// take the place of what is cut out of recordings or worked out under the same name.
const OURS: [(&str, usize); 27] = [
    // Weapons.
    ("shot", 4),
    ("boom", 3),
    ("mag_out", 2),
    ("mag_in", 2),
    ("slide", 2),
    ("pump_back", 3),
    ("pump_forth", 3),
    ("shell_in", 3),
    ("dry", 1),
    ("brass", 4),
    ("punch", 4),
    // The police, and what flies.
    ("siren", 0),
    ("siren2", 0),
    ("rotor", 0),
    ("rotor2", 0),
    // Traffic.
    ("engine_car", 0),
    ("engine_car2", 0),
    ("engine_bike", 0),
    ("engine_bike2", 0),
    ("horn_car", 0),
    ("horn_bike", 0),
    // Crashes, and the toll gates.
    ("crunch", 4),
    ("shatter", 4),
    ("snap", 2),
    ("toll_open", 1),
    // Fishing.
    ("cast", 3),
    ("reel", 0),
];

/// The files of one of them.
fn files_of(name: &str, takes: usize) -> Vec<String> {
    match takes {
        // The same helicopter from somewhere else.
        0 if name == "rotor2" => vec!["rotor.flac".into()],
        0 => vec![format!("{name}.flac")],
        _ => (0..takes).map(|it| format!("{name}-{it}.flac")).collect(),
    }
}

fn is_ours(name: &str) -> bool {
    OURS.iter().any(|it| it.0 == name)
}

/// The names of all sounds in the library.
pub fn names() -> impl Iterator<Item = &'static str> {
    let others = SOURCES.iter().map(|it| it.name).chain(crashes::NAMES).filter(|it| !is_ours(it));
    others.chain(OURS.iter().map(|it| it.0)).chain([MUSIC.0])
}

/// Turns the downloaded recordings, and `ours`, into one file. `copies` is a folder for the
/// same sounds as WAV files, for listening to them.
pub fn prepare(
    downloads: &Path,
    ours: &Path,
    to: &Path,
    copies: Option<&Path>,
    mut tell: impl FnMut(&str),
) -> Result<(), String> {
    let mut pack = PackWriter::create(to)?;
    let mut sounds = Vec::new();
    let mut known: Option<(&str, Recording)> = None;
    for source in SOURCES.iter().filter(|it| !is_ours(it.name)) {
        if known.as_ref().is_none_or(|(name, _)| *name != source.recording) {
            let until = SOURCES.iter().filter(|it| it.recording == source.recording).map(|it| it.cut.end());
            let path = file_in(&downloads.join("sounds").join(source.recording))?;
            known = Some((source.recording, Recording::read(&path, until.fold(0.0, f32::max) + 1.0)?));
        }
        let (_, recording) = known.as_ref().expect("it was just read");
        let made = source.make(recording, downloads)?;
        let short = matches!(source.cut, Cut::Takes { .. } | Cut::Soles { .. } | Cut::Burst);
        let endless = matches!(source.cut, Cut::Endless { .. } | Cut::Widened { .. } | Cut::Spot { .. });
        sounds.push(made.write(source.name, short, endless, &mut pack, copies, &mut tell)?);
    }
    for name in crashes::NAMES.into_iter().filter(|it| !is_ours(it)) {
        let made = Made::crash(name);
        let goes_on = made.takes.len() == 1;
        sounds.push(made.write(name, !goes_on, goes_on, &mut pack, copies, &mut tell)?);
    }
    for (name, takes) in OURS {
        let made = Made::ours(ours, &files_of(name, takes))?;
        sounds.push(made.write(name, takes > 0, takes == 0, &mut pack, copies, &mut tell)?);
    }
    let (name, file) = MUSIC;
    let music = downloads.join(file);
    if music.exists() {
        let it = Recording::plain(&music)?;
        let made = Made { rate: it.rate, channels: 2, takes: vec![Piece { samples: it.frames, ..Piece::default() }] };
        sounds.push(made.write(name, false, true, &mut pack, copies, &mut tell)?);
    } else {
        tell("the night club stays silent: run python3 scripts/club/music.py first");
    }
    pack.finish(SoundIndex { sounds })
}

/// The one file in a folder.
fn file_in(folder: &Path) -> Result<PathBuf, String> {
    let problem = |error: std::io::Error| format!("{}: {error}", folder.display());
    let files = fs::read_dir(folder).map_err(problem)?;
    let mut files: Vec<PathBuf> = files.filter_map(|it| Some(it.ok()?.path())).collect();
    files.retain(|it| it.is_file() && !it.file_name().is_some_and(|name| name.as_encoded_bytes().starts_with(b".")));
    match files.as_slice() {
        [file] => Ok(file.clone()),
        _ => Err(format!("{} should hold one recording", folder.display())),
    }
}

/// A recording as far as it is needed, left and right.
struct Recording {
    rate: u32,
    frames: Vec<[f32; 2]>,
}

impl Recording {
    /// All of a WAV file with 16 bits for the left and the right in turn, as our own
    /// scripts write them.
    fn plain(path: &Path) -> Result<Self, String> {
        let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let odd = || format!("{} is not a plain WAV file on two channels", path.display());
        let number = |at: usize, count: usize| -> Option<usize> {
            Some(bytes.get(at..at + count)?.iter().rev().fold(0, |sum, &it| sum << 8 | usize::from(it)))
        };
        // Pieces with four letters and their length follow each other.
        let (mut at, mut rate) = (12, 0);
        while let (Some(name), Some(length)) = (bytes.get(at..at + 4), number(at + 4, 4)) {
            let from = at + 8;
            if name == b"fmt " {
                if [number(from, 2), number(from + 2, 2), number(from + 14, 2)] != [Some(1), Some(2), Some(16)] {
                    return Err(odd());
                }
                rate = number(from + 4, 4).unwrap_or(0) as u32;
            } else if name == b"data" && rate > 0 {
                let samples = bytes.get(from..from + length).ok_or_else(odd)?;
                let side = |it: &[u8]| f32::from(i16::from_le_bytes([it[0], it[1]])) / 32_768.0;
                let frames = samples.chunks_exact(4).map(|it| [side(&it[..2]), side(&it[2..])]).collect();
                return Ok(Self { rate, frames });
            }
            at = from + length + length % 2;
        }
        Err(odd())
    }

    fn read(path: &Path, until: f32) -> Result<Self, String> {
        let problem = |error: String| format!("{}: {error}", path.display());
        let file = File::open(path).map_err(|error| problem(error.to_string()))?;
        let mut reel = Reel::open(file, path.extension().and_then(|it| it.to_str()).unwrap_or_default()).map_err(problem)?;
        let mut recording = Self { rate: 0, frames: Vec::new() };
        while let Some((rate, frames)) = reel.unpack().map_err(problem)? {
            recording.rate = rate;
            recording.frames.extend_from_slice(frames);
            if recording.frames.len() as f32 > until * rate as f32 {
                break;
            }
        }
        if recording.frames.is_empty() {
            return Err(problem("no sound in it".into()));
        }
        Ok(recording)
    }

    /// One side of a passage, with only what lies in a band, at a rate.
    fn side(&self, side: usize, [from, to]: [f32; 2], band: [f32; 2], rate: u32) -> Result<Vec<f32>, String> {
        let at = |seconds: f32| (seconds.max(0.0) * self.rate as f32).round() as usize;
        let (first, last) = (at(from), at(to));
        if last > self.frames.len() || first >= last {
            return Err(format!("the recording ends before {to} s"));
        }
        // The filters start a little earlier, and that part is dropped again.
        let lead = first - at(from - LEAD);
        let passage = &self.frames[first - lead..last];
        let mut signal: Vec<f32> = passage.iter().map(|it| it[side]).collect();
        between(&mut signal, self.rate, band);
        Ok(resampled(&signal[lead..], self.rate, rate))
    }

    /// Both sides together.
    fn middle(&self, span: [f32; 2], band: [f32; 2], rate: u32) -> Result<Vec<f32>, String> {
        let [left, right] = [self.side(0, span, band, rate)?, self.side(1, span, band, rate)?];
        Ok(left.iter().zip(&right).map(|(a, b)| 0.5 * (a + b)).collect())
    }
}

struct Made {
    rate: u32,
    channels: u32,
    takes: Vec<Piece>,
}

#[derive(Default)]
struct Piece {
    samples: Vec<[f32; 2]>,
    marks: Vec<usize>,
}

impl Made {
    /// A sound of a crash, which no recording is needed for.
    fn crash(name: &str) -> Self {
        let (takes, goes_on) = crashes::make(name);
        let piece = |signal: Vec<f32>| {
            let samples: Vec<[f32; 2]> = signal.into_iter().map(|it| [it; 2]).collect();
            let samples = match goes_on {
                Some(fade) => endless(samples, (fade * crashes::RATE as f32) as usize),
                None => samples,
            };
            Piece { samples, ..Piece::default() }
        };
        Self { rate: crashes::RATE, channels: 1, takes: takes.into_iter().map(piece).collect() }
    }

    /// Files that need no more work, one for each take.
    fn ours(folder: &Path, files: &[String]) -> Result<Self, String> {
        let mut made = Self { rate: 0, channels: 1, takes: Vec::new() };
        for file in files {
            let recording = Recording::read(&folder.join(file), 600.0)?;
            if made.rate != 0 && made.rate != recording.rate {
                return Err(format!("{file} has another rate than the takes before it"));
            }
            made.rate = recording.rate;
            made.takes.push(Piece { samples: recording.frames, ..Piece::default() });
        }
        Ok(made)
    }

    /// Measures how loud it is, and writes it into the pack.
    fn write(
        &self,
        name: &str,
        short: bool,
        endless: bool,
        pack: &mut PackWriter,
        copies: Option<&Path>,
        tell: &mut impl FnMut(&str),
    ) -> Result<Sound, String> {
        let mut takes = Vec::new();
        for (index, piece) in self.takes.iter().enumerate() {
            let samples = &piece.samples;
            let peak = samples.iter().flatten().fold(1e-6_f32, |most, it| most.max(it.abs()));
            let level = if short { loudest(samples, self.rate) } else { loudness(samples, self.rate) };
            let full = PEAK / peak;
            let number = |it: f32| (it * full * 32_767.0).round() as i16;
            let numbers: Vec<i16> = if self.channels == 1 {
                samples.iter().map(|it| number(it[0])).collect()
            } else {
                samples.iter().flatten().map(|&it| number(it)).collect()
            };
            if let Some(folder) = copies {
                let name = if self.takes.len() > 1 { format!("{name}_{index}") } else { name.into() };
                write_wav(&folder.join(name).with_extension("wav"), self.rate, self.channels, &numbers)?;
            }
            takes.push(Take {
                block: pack.add(bytemuck::cast_slice(&numbers))?,
                frames: samples.len(),
                gain: 10_f32.powf((LOUDNESS - level) / 20.0) / full,
                marks: piece.marks.clone(),
            });
        }
        let seconds: usize = self.takes.iter().map(|it| it.samples.len()).sum();
        tell(&format!("{name}: {} × {:.1} s in all", takes.len(), seconds as f32 / self.rate as f32));
        Ok(Sound { name: name.into(), rate: self.rate, channels: self.channels, endless, takes })
    }
}

fn both(left: Vec<f32>, right: Vec<f32>) -> Vec<[f32; 2]> {
    left.into_iter().zip(right).map(<[f32; 2]>::from).collect()
}

impl Cut {
    /// Up to where the recording is needed.
    fn end(&self) -> f32 {
        match *self {
            Self::Endless { to, .. } | Self::Spot { to, .. } | Self::Whole { to, .. } | Self::Engine { to, .. } => to,
            Self::Widened { left, right, length, .. } => left.max(right) + length,
            // All of it.
            Self::Burst | Self::Boom | Self::Toll => 600.0,
            Self::Takes { at, length, .. } | Self::Soles { at, length, .. } => {
                at.iter().fold(0.0, |most: f32, it| most.max(*it)) + length + ATTACK
            }
        }
    }
}

/// A short sound begins within so many seconds of where the list says.
const ATTACK: f32 = 0.09;

impl Source {
    fn make(&self, recording: &Recording, downloads: &Path) -> Result<Made, String> {
        let rate = if self.band[1] <= 9000.0 { DULL } else { RATE };
        let problem = |error: String| format!("{}: {error}", self.name);
        let side = |side: usize, span: [f32; 2]| recording.side(side, span, self.band, rate).map_err(problem);
        let middle = |span: [f32; 2]| recording.middle(span, self.band, rate).map_err(problem);
        let frames = |seconds: f32| (seconds * rate as f32) as usize;
        let one = |samples: Vec<[f32; 2]>| vec![Piece { samples, ..Piece::default() }];
        let mono = |signal: Vec<f32>| signal.into_iter().map(|it| [it; 2]).collect::<Vec<_>>();
        let (channels, takes) = match self.cut {
            Cut::Endless { from, to, fade } => {
                let both = both(side(0, [from, to])?, side(1, [from, to])?);
                (2, one(endless(both, frames(fade))))
            }
            Cut::Widened { left, right, length, fade } => {
                let ears = [left, right].map(|from| middle([from, from + length]));
                let [left, right] = ears;
                // A little of each in the other ear, or it would sound split in two.
                let mix = |it: [f32; 2]| [0.93 * it[0] + 0.37 * it[1], 0.93 * it[1] + 0.37 * it[0]];
                let both: Vec<_> = both(left?, right?).into_iter().map(mix).collect();
                (2, one(endless(both, frames(fade))))
            }
            Cut::Spot { from, to, fade } => {
                let mut signal = middle([from, to])?;
                signal.truncate(in_step(&signal, rate, frames(fade)));
                (1, one(endless(mono(signal), frames(fade))))
            }
            Cut::Whole { from, to } => {
                let mut both = both(side(0, [from, to])?, side(1, [from, to])?);
                fade_ends(&mut both, frames(1.0), frames(3.0));
                (2, one(both))
            }
            Cut::Takes { at, length, fade } | Cut::Soles { at, length, fade } => {
                let mut takes = Vec::new();
                for (index, &about) in at.iter().enumerate() {
                    let signal = middle([about - ATTACK, about + ATTACK + length])?;
                    let mut signal = from_attack(&signal, rate, frames(2.0 * ATTACK), frames(length));
                    if matches!(self.cut, Cut::Soles { .. }) {
                        tread(&mut signal, rate, index as u32);
                    }
                    let mut samples = mono(signal);
                    fade_ends(&mut samples, frames(0.004), frames(fade));
                    takes.push(Piece { samples, ..Piece::default() });
                }
                (1, takes)
            }
            Cut::Burst | Cut::Boom | Cut::Toll => {
                let garage = Recording::read(&file_in(&downloads.join("sounds").join(blast::SLAM))?, 152.0)?;
                let make = match self.cut {
                    Cut::Boom => blast::booms,
                    Cut::Toll => blast::tolls,
                    _ => blast::takes,
                };
                let takes = make(recording, &garage).map_err(problem)?;
                (1, takes.into_iter().map(|samples| Piece { samples, ..Piece::default() }).collect())
            }
            Cut::Engine { from, to, fires } => {
                let signal = middle([from, to])?;
                let marks = firings(&signal, rate, fires);
                (1, vec![Piece { samples: mono(signal), marks }])
            }
        };
        Ok(Made { rate, channels, takes })
    }
}

/// Lays the end over the beginning, so that one runs into the other. The two do
/// not know of each other, so it is their squares that have to add up.
fn endless(mut signal: Vec<[f32; 2]>, fade: usize) -> Vec<[f32; 2]> {
    let length = signal.len() - fade;
    let end = signal.split_off(length);
    for (index, (sample, end)) in signal.iter_mut().zip(&end).enumerate() {
        let share = (index as f32 + 0.5) / fade as f32 * std::f32::consts::FRAC_PI_2;
        let (comes, goes) = share.sin_cos();
        for side in 0..2 {
            sample[side] = sample[side] * comes + end[side] * goes;
        }
    }
    signal
}

/// Where to end a sound with a rhythm, so that its last `fade` samples go up and
/// down in step with its first. At most 1.2 s of it are given up for that.
fn in_step(signal: &[f32], rate: u32, fade: usize) -> usize {
    let step = (rate / 250) as usize;
    // How strong it is every 4 ms, above or below the usual.
    let strengths: Vec<f32> = signal.chunks_exact(step).map(|it| it.iter().map(|it| it.abs()).sum()).collect();
    let mean = strengths.iter().sum::<f32>() / strengths.len() as f32;
    let beat: Vec<f32> = strengths.iter().map(|it| it / mean - 1.0).collect();
    // A second of it says more about the rhythm than the short part that is laid over it.
    let length = (fade / step).max(250).min(beat.len() / 4);
    let alike = |given_up: usize| {
        let end = &beat[beat.len() - given_up - length..beat.len() - given_up];
        let both: f32 = end.iter().zip(&beat).map(|(a, b)| a * b).sum();
        both / end.iter().map(|it| it * it).sum::<f32>().sqrt().max(1e-6)
    };
    let most = 300.min(beat.len() / 4);
    let best = (0..most).max_by(|&a, &b| alike(a).total_cmp(&alike(b))).unwrap_or(0);
    // The second that was compared begins where the overlap has to begin.
    (beat.len() - best - length) * step + fade
}

/// Lets a sound come up out of silence and go back into it.
fn fade_ends(signal: &mut [[f32; 2]], up: usize, down: usize) {
    let count = signal.len();
    for (index, sample) in signal.iter_mut().enumerate() {
        let share = (index as f32 / up.max(1) as f32).min((count - 1 - index) as f32 / down.max(1) as f32).min(1.0);
        let smooth = share * share * (3.0 - 2.0 * share);
        *sample = sample.map(|it| it * smooth);
    }
}

/// So many samples of a signal, from a little before it gets loud. It does so
/// among the first `within` samples.
fn from_attack(signal: &[f32], rate: u32, within: usize, length: usize) -> Vec<f32> {
    let step = (rate / 1000) as usize;
    // How strong each millisecond is.
    let strengths: Vec<f32> = signal
        .chunks(step)
        .map(|it| (it.iter().map(|it| it * it).sum::<f32>() / it.len() as f32).sqrt())
        .collect();
    let within = (within / step).min(strengths.len());
    let most = strengths[..within].iter().fold(0.0_f32, |most, it| most.max(*it));
    let loud = strengths.iter().position(|it| *it > 0.3 * most).unwrap_or(0);
    // Up to 12 ms earlier, where a softer first touch may be.
    let first = loud.saturating_sub(12) * step;
    signal[first..(first + length).min(signal.len())].to_vec()
}

/// Adds the foot to the grit below it: a dull thud of its heel, and a weaker one
/// of its ball.
fn tread(grit: &mut [f32], rate: u32, take: u32) {
    let mut seed = 977 * (take + 1);
    let mut next = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / 8_388_608.0 - 1.0
    };
    // The filter settles in the part that is dropped.
    let lead = (rate / 10) as usize;
    let mut thud: Vec<f32> = (0..lead + grit.len()).map(|_| next()).collect();
    between(&mut thud, rate, [85.0, 380.0]);
    let thud = &thud[lead..];
    let strength = |signal: &[f32]| {
        let first = &signal[..lead.min(signal.len())];
        (first.iter().map(|it| it * it).sum::<f32>() / first.len() as f32).sqrt().max(1e-6)
    };
    let (loud, dull) = (strength(grit), strength(thud));
    for (index, (sample, thud)) in grit.iter_mut().zip(thud).enumerate() {
        let time = index as f32 / rate as f32;
        let push = |begins: f32, lasts: f32| {
            let since = time - begins;
            if since < 0.0 { 0.0 } else { (since / 0.006).min(1.0) * (-since / lasts).exp() }
        };
        let foot = push(0.008, 0.032) + 0.45 * push(0.095, 0.022);
        *sample = 0.20 * *sample / loud * (-time / 0.07).exp() + thud / dull * foot;
    }
}

/// When the cylinders of an engine fire that runs evenly: the crests of its
/// deepest tone.
fn firings(signal: &[f32], rate: u32, fires: f32) -> Vec<usize> {
    let mut deep = signal.to_vec();
    // There and back, so that the filter does not shift it.
    for _ in 0..2 {
        between(&mut deep, rate, [0.72 * fires, 1.35 * fires]);
        deep.reverse();
    }
    let period = rate as f32 / fires;
    let mut marks = Vec::new();
    // The filters need a while at both ends.
    let mut next = 2.0 * period;
    while next + 2.0 * period < deep.len() as f32 {
        let around = (next - 0.35 * period) as usize..(next + 0.35 * period) as usize;
        let crest = around.max_by(|&a, &b| deep[a].total_cmp(&deep[b])).expect("a period is not empty");
        marks.push(crest);
        next = crest as f32 + period;
    }
    marks
}

/// Writes a sound as a file that every player opens.
pub fn write_wav(path: &Path, rate: u32, channels: u32, samples: &[i16]) -> Result<(), String> {
    let size = 2 * samples.len() as u32;
    let mut bytes = Vec::with_capacity(44 + size as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + size).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&(channels as u16).to_le_bytes());
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(2 * channels * rate).to_le_bytes());
    bytes.extend_from_slice(&(2 * channels as u16).to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&size.to_le_bytes());
    bytes.extend(samples.iter().flat_map(|it| it.to_le_bytes()));
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    }
    fs::write(path, bytes).map_err(|error| format!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Noise that is the same every time.
    fn noise(count: usize) -> Vec<f32> {
        let mut seed = 1_u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / 8_388_608.0 - 1.0
        };
        (0..count).map(|_| next()).collect()
    }

    #[test]
    fn a_plain_file_is_read_as_it_was_written() {
        let file = std::env::temp_dir().join(format!("studio-plain-{}.wav", std::process::id()));
        write_wav(&file, 44_100, 2, &[1024, -2048, 32_767, -32_768]).unwrap();
        let read = Recording::plain(&file).unwrap();
        assert_eq!((read.rate, read.frames.len()), (44_100, 2));
        assert_eq!(read.frames[0], [1024.0 / 32_768.0, -2048.0 / 32_768.0]);
        // Only one side is not what it is made for.
        write_wav(&file, 44_100, 1, &[1, 2, 3, 4]).unwrap();
        assert!(Recording::plain(&file).is_err());
        fs::remove_file(file).unwrap();
    }

    #[test]
    fn an_endless_sound_has_no_seam() {
        let rate = 1000;
        // A slow swell, so that its beginning and its end differ in loudness.
        let signal: Vec<[f32; 2]> = noise(20 * rate)
            .iter()
            .enumerate()
            .map(|(index, it)| [it * (0.6 + 0.4 * (index as f32 / 9000.0).sin()); 2])
            .collect();
        let fade = 2 * rate;
        let looped = endless(signal.clone(), fade);
        assert_eq!(looped.len(), signal.len() - fade);
        // Where it starts over, it goes on just as the recording did.
        assert!((looped[0][0] - signal[looped.len()][0]).abs() < 0.01);
        assert_eq!(looped[fade + 5], signal[fade + 5]);
        let strength = |from: usize| {
            let part: f32 = (0..rate).map(|it| looped[(from + it) % looped.len()][0].powi(2)).sum();
            (part / rate as f32).sqrt()
        };
        for from in (0..looped.len()).step_by(500) {
            let (now, then) = (strength(from), strength(from + 500));
            assert!((now / then).ln().abs() < 0.22, "it jumps from {now} to {then} at {from}");
        }
    }

    #[test]
    fn a_rhythm_goes_on_over_the_seam() {
        let rate = 22_050;
        // Knocks every 0.37 s, which the length of the passage knows nothing of.
        let beat = (0.37 * rate as f32) as usize;
        let mut signal = noise(9 * rate);
        for (index, sample) in signal.iter_mut().enumerate() {
            *sample *= (-((index % beat) as f32) / 900.0).exp();
        }
        let fade = rate / 4;
        let end = in_step(&signal, rate as u32, fade);
        let off = (end - fade) % beat;
        assert!(off.min(beat - off) < rate / 100, "the beat is off by {off} of {beat} samples");
        assert!(end > signal.len() - 2 * rate - rate / 2, "{end} of {}", signal.len());
    }

    #[test]
    fn short_sounds_start_at_their_attack() {
        let rate = 44_100;
        let mut signal: Vec<f32> = noise(rate).iter().map(|it| it * 0.01).collect();
        for (index, sample) in signal[5000..9000].iter_mut().enumerate() {
            *sample *= 60.0 * (-(index as f32) / 900.0).exp();
        }
        let cut = from_attack(&signal, rate as u32, 8000, 6000);
        let loud = cut.iter().position(|it| it.abs() > 0.2).unwrap();
        assert!((400..700).contains(&loud), "the attack comes after {loud} samples");
        assert_eq!(cut.len(), 6000);
    }

    #[test]
    fn an_engine_is_marked_once_for_every_firing() {
        let rate = 22_050;
        let signal: Vec<f32> = (0..3 * rate)
            .map(|index| {
                let turn = index as f32 / rate as f32 * 41.0 * std::f32::consts::TAU;
                turn.cos() + 0.4 * (2.0 * turn + 1.0).sin() + 0.2 * (0.25 * turn).sin()
            })
            .collect();
        let marks = firings(&signal, rate as u32, 41.4);
        assert!((115..=120).contains(&marks.len()), "{} marks", marks.len());
        for pair in marks.windows(2) {
            assert!((pair[1] - pair[0]).abs_diff(538) < 25, "{pair:?}");
        }
    }

    #[test]
    fn all_of_our_own_sounds_are_there_and_begin_at_once() {
        let folder = crate::effects();
        let mut files = 0;
        for (name, takes) in OURS {
            let made = Made::ours(&folder, &files_of(name, takes)).unwrap();
            files += takes.max(usize::from(name != "rotor2"));
            for take in &made.takes {
                let samples = &take.samples;
                let most = samples.iter().fold(0.0_f32, |most, it| most.max(it[0].abs()));
                assert!((0.8..=1.0).contains(&most), "{name}: {most}");
                let seconds = samples.len() as f32 / made.rate as f32;
                if takes > 0 {
                    let first = samples.iter().position(|it| it[0].abs() > 0.3 * most).unwrap() as f32 / made.rate as f32;
                    assert!(first < 0.21 && seconds < 2.5, "{name} begins after {first} s and lasts {seconds} s");
                } else {
                    // Its end runs into its beginning without a jump.
                    let steps = samples.windows(2).map(|it| (it[1][0] - it[0][0]).abs()).fold(0.0_f32, f32::max);
                    let jump = (samples[0][0] - samples[samples.len() - 1][0]).abs();
                    assert!(jump <= steps && seconds > 1.0, "{name}: {jump} of {steps}, {seconds} s");
                }
            }
        }
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), files, "nothing uses one of the files");
    }

    #[test]
    fn every_recording_is_on_the_list_of_sources() {
        let list = std::fs::read_to_string(crate::repository().join("sounds.json")).unwrap();
        let list: Vec<serde_json::Value> = serde_json::from_str(&list).unwrap();
        for source in &SOURCES {
            let known = list.iter().any(|it| it["id"] == source.recording);
            assert!(known, "{} is not in assets/sounds.json", source.recording);
        }
        for it in &list {
            let used = SOURCES.iter().any(|source| it["id"] == source.recording);
            assert!(used, "nothing uses {}", it["id"]);
            for field in ["what", "by", "licence", "page", "url"] {
                assert!(it[field].as_str().is_some_and(|it| !it.is_empty()), "{} has no {field}", it["id"]);
            }
        }
    }
}
