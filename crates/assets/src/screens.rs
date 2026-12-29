//! The adverts of the LED screens on the streets. `scripts/make-screens.py` draws every picture of
//! them, and all of those lie in one file, small enough to be read while they are shown.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::image::{Content, Image, linear};
use crate::pack::{Pack, PackWriter};

pub const FILE: &str = "screens.pack";
/// So many lamps are next to each other and on top of each other. A picture has a colour for each.
pub const LAMPS: [u32; 2] = [320, 160];
/// Pictures in a second.
pub const RATE: f32 = 25.0;
/// An advert is at least so many seconds long. It may be as long as it likes.
pub const SHORTEST: f32 = 5.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Advert {
    pub name: String,
    /// The number of its first picture, and how many there are.
    pub first: usize,
    pub count: usize,
}

/// So many parts of a screen, side by side, shed light of their own.
pub const PARTS: usize = 3;

/// What a screen shows for a moment.
pub struct Picture {
    /// Red, green, blue and 255 for each lamp, row by row from the top, and then the same half as
    /// wide and high again and again, for whoever is further away.
    pub levels: Vec<Vec<[u8; 4]>>,
    /// The mean colour of its parts from left to right, linear.
    pub sheds: [[f32; 3]; PARTS],
}

pub struct Adverts {
    pack: Pack<Vec<Advert>>,
}

impl Adverts {
    pub fn open(path: &Path) -> Result<Self, String> {
        let pack: Pack<Vec<Advert>> = Pack::open(path)?;
        if pack.about.iter().all(|it| it.count == 0) {
            return Err(format!("{} has no pictures", path.display()));
        }
        Ok(Self { pack })
    }

    pub fn list(&self) -> &[Advert] {
        &self.pack.about
    }

    pub fn picture(&mut self, number: usize) -> Result<Picture, String> {
        let mut image = unpacked(&self.pack.read(number)?)?;
        let mut levels = Vec::new();
        let mut sheds = [[0.0; 3]; PARTS];
        loop {
            // Small enough to be added up, and still with enough columns for all parts.
            if image.width == 20 {
                let part_of = |index: usize| index % 20 * PARTS / 20;
                for (part, sheds) in sheds.iter_mut().enumerate() {
                    let own = || image.pixels.iter().enumerate().filter(|it| part_of(it.0) == part).map(|it| it.1);
                    let mean = |channel: usize| own().map(|it| linear(it[channel])).sum::<f32>() / own().count() as f32;
                    *sheds = [mean(0), mean(1), mean(2)];
                }
            }
            let last = image.width == 1 && image.height == 1;
            let next = image.halved(Content::Colour);
            levels.push(std::mem::replace(&mut image, next).pixels);
            if last {
                return Ok(Picture { levels, sheds });
            }
        }
    }
}

fn unpacked(bytes: &[u8]) -> Result<Image, String> {
    let image = Image::decode(bytes)?;
    if [image.width, image.height] != LAMPS {
        return Err(format!("it has {} x {} points instead of {} x {}", image.width, image.height, LAMPS[0], LAMPS[1]));
    }
    Ok(image)
}

/// Packs the folders with pictures that lie in `from`, one for each advert.
pub fn prepare(from: &Path, to: &Path, tell: impl Fn(&str)) -> Result<(), String> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(from).map_err(|error| format!("{}: {error}", from.display()))?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // What was filmed for some of them lies beside them, and what is still being drawn.
        if entry.path().is_dir() && name != "clips" && !name.contains('.') {
            names.push(name);
        }
    }
    names.sort();
    let mut writer = PackWriter::create(to)?;
    let mut adverts: Vec<Advert> = Vec::new();
    let mut first = 0;
    for name in names {
        let folder = from.join(&name);
        let mut count = 0;
        loop {
            let path = folder.join(format!("{count:04}.jpg"));
            let Ok(bytes) = std::fs::read(&path) else { break };
            unpacked(&bytes).map_err(|problem| format!("{}: {problem}", path.display()))?;
            writer.add(&bytes)?;
            count += 1;
        }
        let seconds = count as f32 / RATE;
        if seconds < SHORTEST {
            return Err(format!("the advert {name} is {seconds} s long, and none may be shorter than {SHORTEST} s"));
        }
        tell(&format!("{name}: {seconds:.1} s"));
        adverts.push(Advert { name, first, count });
        first += count;
    }
    if adverts.is_empty() {
        return Err(format!("{} has no adverts", from.display()));
    }
    writer.finish(&adverts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_advert_is_shorter_than_five_seconds() {
        let path = crate::library_folder().join(FILE);
        let Ok(mut adverts) = Adverts::open(&path) else { return };
        for it in adverts.list() {
            assert!(it.count as f32 / RATE >= SHORTEST, "{} is too short", it.name);
        }
        let last = adverts.list().iter().map(|it| it.first + it.count).max().unwrap();
        let picture = adverts.picture(last - 1).unwrap();
        assert_eq!(picture.levels[0].len(), (LAMPS[0] * LAMPS[1]) as usize);
        assert_eq!(picture.levels.len(), 9);
        assert!(picture.sheds.as_flattened().iter().all(|it| (0.0..=1.05).contains(it)));
        assert!(adverts.picture(last).is_err());
    }
}
