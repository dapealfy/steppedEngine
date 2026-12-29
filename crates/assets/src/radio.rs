//! What the radios in the cars play: the stations, and the songs of each. A song stays as packed as the file
//! in which it came, and is only unpacked while somebody listens to it. `assets/radio/radio.json` says which
//! stations there are and which songs they play. To add one, put its file into `assets/downloads/radio`, or into the
//! folder of that list if it was made for the game, write it into the list, and run `prepare-assets -- radio`.

use std::fs::{self, File};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::pack::{Pack, PackWriter};
use crate::reel::Reel;
use crate::signal::{Biquad, loudness};
use crate::sounds::LOUDNESS;

/// The name of their file in the library.
pub const FILE: &str = "radio.pack";
/// A station that has fewer songs of its own plays some of the others as well.
const ENOUGH: usize = 3;
/// A song begins and ends where it is not much quieter than it is as a whole, in decibels: on the air nobody
/// waits for the next one. So many seconds of what is still quieter stay.
const FAINT: f32 = 28.0;
const STAYS: f32 = 0.4;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RadioIndex {
    pub stations: Vec<Station>,
    pub songs: Vec<Song>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Station {
    /// What its picture is called.
    pub id: String,
    pub name: String,
    /// What it plays, and who talks there.
    pub plays: String,
    pub hosts: String,
    /// The numbers of its songs, in their order.
    pub songs: Vec<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Song {
    pub title: String,
    pub artist: String,
    /// What whoever made it wants to see on the screen with it, if anything.
    pub credit: String,
    /// Where it lies in the pack, and how the name of its file ends.
    pub block: usize,
    pub ending: String,
    /// Frames a second.
    pub rate: u32,
    /// The seconds between which it is heard.
    pub from: f32,
    pub until: f32,
    /// Multiplied by this, it is as loud as every other sound in the library.
    pub gain: f32,
}

impl Song {
    /// How long one hears it.
    pub fn seconds(&self) -> f32 {
        self.until - self.from
    }
}

/// What there is to hear, without the songs themselves.
pub fn index(file: &Path) -> Result<RadioIndex, String> {
    Ok(Pack::<RadioIndex>::open(file)?.about)
}

/// The list that people write. What else stands in it is for them.
#[derive(Deserialize)]
struct List {
    stations: Vec<Planned>,
    songs: Vec<Sent>,
    /// What is said between the songs.
    #[serde(default)]
    talks: Vec<Talk>,
}

/// Somebody on the air says something right before some songs, on the stations whose own songs those are.
#[derive(Deserialize)]
struct Talk {
    file: String,
    title: String,
    artist: String,
    /// The files of those songs.
    before: Vec<String>,
}

#[derive(Deserialize)]
struct Planned {
    id: String,
    name: String,
    plays: String,
    hosts: String,
    /// What it plays is heard nowhere else, and it borrows nothing: people talk there.
    #[serde(default)]
    alone: bool,
}

#[derive(Deserialize)]
struct Sent {
    file: String,
    title: String,
    artist: String,
    #[serde(default)]
    credit: String,
    /// The stations that play it, by their ids.
    stations: Vec<String>,
}

/// Packs the songs of that list, whose files lie in a folder, or beside the list.
pub fn prepare(list: &Path, from: &Path, to: &Path, tell: impl Fn(&str)) -> Result<(), String> {
    let wrong = |error: String| format!("{}: {error}", list.display());
    let text = fs::read_to_string(list).map_err(|error| wrong(error.to_string()))?;
    let List { stations, songs, talks } = serde_json::from_str(&text).map_err(|error| wrong(error.to_string()))?;
    if stations.is_empty() || songs.is_empty() {
        return Err(wrong("there is nothing to hear".into()));
    }
    let mut pack = PackWriter::create(to)?;
    let mut about = RadioIndex::default();
    let mut own = vec![Vec::new(); stations.len()];
    // The songs come first, so that what is said between them never counts as one.
    let mut said: Vec<Vec<String>> = Vec::new();
    let mut files = Vec::new();
    let all = songs.into_iter().map(|it| (it, Vec::new())).chain(talks.into_iter().map(|it| {
        (Sent { file: it.file, title: it.title, artist: it.artist, credit: String::new(), stations: Vec::new() }, it.before)
    }));
    for (sent, before) in all {
        for id in &sent.stations {
            let station = stations.iter().position(|it| it.id == *id);
            own[station.ok_or_else(|| wrong(format!("no station is called {id}, as {} wants it", sent.title)))?].push(about.songs.len());
        }
        let path = [from.join(&sent.file), list.with_file_name(&sent.file)].into_iter().find(|it| it.is_file()).unwrap_or_else(|| from.join(&sent.file));
        let ending = path.extension().and_then(|it| it.to_str()).unwrap_or_default().to_lowercase();
        let problem = |error: String| format!("{}: {error}", path.display());
        let heard = Heard::of(&path, &ending).map_err(problem)?;
        let bytes = fs::read(&path).map_err(|error| problem(error.to_string()))?;
        let on = if sent.stations.is_empty() { format!("before {} songs", before.len()) } else { format!("on {}", sent.stations.join(", ")) };
        let song = Song {
            title: sent.title,
            artist: sent.artist,
            credit: sent.credit,
            block: pack.add(&bytes)?,
            ending,
            rate: heard.rate,
            from: heard.from,
            until: heard.until,
            gain: 10_f32.powf((LOUDNESS - heard.level) / 20.0),
        };
        tell(&format!("{} by {}: {:.0} s, {:.1} LUFS, {on}", song.title, song.artist, song.seconds(), heard.level));
        about.songs.push(song);
        files.push(sent.file);
        said.push(before);
    }
    for before in said.iter().flatten() {
        if !files.contains(before) {
            return Err(wrong(format!("nobody plays {before}, and somebody talks before it")));
        }
    }
    let alone: Vec<bool> = stations.iter().map(|it| it.alone).collect();
    if let Some(station) = stations.iter().zip(&own).find(|(it, own)| it.alone && own.is_empty()) {
        return Err(wrong(format!("{} has nothing to play", station.0.name)));
    }
    // What is said before a song, but nobody announces one that is only borrowed.
    let introduced = |station: usize, song: usize| -> Vec<usize> {
        let announced = |talk: &usize| own[station].contains(&song) && said[*talk].contains(&files[song]);
        (0..said.len()).filter(announced).chain([song]).collect()
    };
    let programmes = (0..stations.len()).map(|it| programme(&own, &alone, it).into_iter().flat_map(|song| introduced(it, song)).collect::<Vec<_>>());
    let plan = |(it, songs): (Planned, Vec<usize>)| Station { id: it.id, name: it.name, plays: it.plays, hosts: it.hosts, songs };
    about.stations = stations.into_iter().zip(programmes.collect::<Vec<_>>()).map(plan).collect();
    pack.finish(about)
}

/// The songs that a station plays: its own, and as long as those are too few, some of the others. Every second
/// station goes through those the other way round, or all of them would play the same songs in the same order.
/// Whoever is `alone` neither borrows nor lends.
fn programme(own: &[Vec<usize>], alone: &[bool], station: usize) -> Vec<usize> {
    let mut songs = own[station].clone();
    if alone[station] {
        return songs;
    }
    let mut lent: Vec<usize> = own.iter().zip(alone).filter(|it| !it.1).flat_map(|it| it.0.iter().copied()).collect();
    lent.sort_unstable();
    lent.dedup();
    let count = lent.len();
    for step in 0..count {
        if songs.len() >= ENOUGH {
            break;
        }
        let other = lent[(station + if station.is_multiple_of(2) { step } else { count - step }) % count];
        if !songs.contains(&other) {
            songs.push(other);
        }
    }
    songs
}

/// What one can say about a song without knowing it.
struct Heard {
    rate: u32,
    level: f32,
    from: f32,
    until: f32,
}

impl Heard {
    fn of(path: &Path, ending: &str) -> Result<Self, String> {
        let mut reel = Reel::open(File::open(path).map_err(|error| error.to_string())?, ending)?;
        let (mut rate, mut frames) = (0, Vec::new());
        while let Some((own, piece)) = reel.unpack()? {
            if rate != 0 && own != rate {
                return Err("its rate changes".into());
            }
            rate = own;
            frames.extend_from_slice(piece);
        }
        let level = if frames.is_empty() { f32::MIN } else { loudness(&frames, rate) };
        if level < -60.0 {
            return Err("no sound in it".into());
        }
        // Rumble below what anybody hears doesn't count.
        let mut filters = [Biquad::pass(true, rate, 80.0, 0.7); 2];
        let piece = rate as usize / 20;
        let loud = |frames: &[[f32; 2]]| {
            let sum: f32 = frames.iter().flat_map(|it| [0, 1].map(|side| filters[side].next(it[side]).powi(2))).sum();
            10.0 * (sum / frames.len() as f32).max(1e-12).log10() > level - FAINT
        };
        let heard: Vec<bool> = frames.chunks(piece).map(loud).collect();
        let at = |piece: usize| piece as f32 / 20.0;
        let length = frames.len() as f32 / rate as f32;
        let first = heard.iter().position(|it| *it).unwrap_or(0);
        let last = heard.iter().rposition(|it| *it).unwrap_or(heard.len());
        Ok(Self { rate, level, from: (at(first) - 0.05).max(0.0), until: (at(last + 1) + STAYS).min(length) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_station_with_few_songs_borrows_some_until_it_has_enough() {
        let own = [vec![0], vec![1], vec![2], vec![]];
        let all: Vec<Vec<usize>> = (0..4).map(|it| programme(&own, &[false; 4], it)).collect();
        assert!(all.iter().all(|it| it.len() == 3 && (0..3).all(|song| it.contains(&song))), "{all:?}");
        assert!(all[..3].iter().zip(0..).all(|(it, first)| it[0] == first), "its own ones come first");
        // What comes after the first song on the air is not the same everywhere.
        let next = |it: &Vec<usize>| it[(it.iter().position(|song| *song == 0).unwrap() + 1) % 3];
        assert_eq!(all.iter().map(next).collect::<Vec<_>>(), [1, 2, 1, 2]);
        // Once it has enough of its own, nobody hears the others there.
        assert_eq!(programme(&[vec![4, 0, 2, 3], vec![1]], &[false; 2], 0), [4, 0, 2, 3]);
        assert_eq!(programme(&[vec![0, 2, 3], vec![1, 4]], &[false; 2], 1).len(), 3);
    }

    #[test]
    fn a_podcast_stays_on_its_own_station() {
        let own = [vec![0], vec![1], vec![2], vec![], vec![3, 4]];
        let alone = [false, false, false, false, true];
        assert_eq!(programme(&own, &alone, 4), [3, 4], "nobody sings between two episodes");
        for station in 0..4 {
            let songs = programme(&own, &alone, station);
            assert!(songs.len() == 3 && songs.iter().all(|it| *it < 3), "{songs:?}");
        }
    }

    #[test]
    fn every_station_has_songs_that_can_be_heard_from_anywhere() {
        let file = crate::library_folder().join(FILE);
        let Ok(pack) = Pack::<RadioIndex>::open(&file) else { return };
        let RadioIndex { stations, songs } = &pack.about;
        for station in stations {
            assert!(!station.songs.is_empty() && station.songs.iter().all(|it| *it < songs.len()), "{}", station.name);
            // Whoever talks does so between songs, and there are enough of those.
            let sung = station.songs.iter().filter(|it| songs[**it].seconds() > 100.0).count();
            assert!(sung >= 5, "{} has only {sung} songs", station.name);
        }
        for song in songs {
            assert!(song.seconds() > 4.0 && (0.0..=1.0).contains(&song.gain), "{}", song.title);
            let mut reel = Reel::part(pack.part(song.block).unwrap(), &song.ending).unwrap();
            // The same place, once from the beginning and once at once.
            let place = song.from + (0.5 * song.seconds()).min(20.0);
            let mut whole = Vec::new();
            while whole.len() < ((place + 0.5) * song.rate as f32) as usize {
                whole.extend_from_slice(reel.unpack().unwrap().expect("it is longer than that").1);
            }
            reel.turn_to(place).unwrap();
            let mut there = Vec::new();
            while there.len() < song.rate as usize / 4 {
                there.extend_from_slice(reel.unpack().unwrap().unwrap().1);
            }
            let first = (place * song.rate as f32) as usize;
            // Its first moments may still miss a little of what came before.
            let apart = |shift: usize| (4000..8000).map(|it| (there[it][0] - whole[first + it + shift - 2000][0]).abs()).sum::<f32>();
            let best = (0..4000).min_by(|a, b| apart(*a).total_cmp(&apart(*b))).unwrap();
            assert!(apart(best) < 4.0 && best.abs_diff(2000) < 1400, "{} is {} frames off by {}", song.title, best as i32 - 2000, apart(best));
        }
    }
}
