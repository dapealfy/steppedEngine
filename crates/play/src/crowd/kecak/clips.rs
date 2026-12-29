//! What the dancers of the temple do that was recorded, and how the singers sound from one moment of the show to the next.
//! scripts/kecak/show.py has cut both.

use std::sync::LazyLock;

use studio_assets::people::Joint;

use crate::crowd::Bones;
use crate::crowd::party::dance::{Moment, Recorded, read};

/// So many pictures a second everything in the file has.
const RATE: f32 = 30.0;

/// The recordings, in the order in which they lie in the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clip {
    /// Three kicks: with some steps before it, high up, and on the run.
    Steps,
    High,
    Runs,
    /// Three dances of India.
    Rama,
    Sita,
    Ravana,
    /// Crouches, beats his chest and throws up his arms.
    Beats,
    /// Waves his arms, looks around and scratches himself.
    Waves,
    /// Leaps from one foot to the other.
    Leaps,
}

struct Show {
    clips: Vec<Recorded>,
    /// For every picture of the chant how loud it is, and how many of its pulses are over.
    chant: Vec<[f32; 2]>,
}

static SHOW: LazyLock<Show> = LazyLock::new(|| {
    let (clips, rest) = read(include_bytes!("../../../../../assets/town/kecak/show.bin")).expect("the show is whole");
    let numbers = rest[4..].chunks_exact(2).map(|it| f32::from(u16::from_le_bytes([it[0], it[1]])));
    let numbers: Vec<f32> = numbers.collect();
    Show { clips, chant: numbers.chunks_exact(2).map(|it| [it[0] / 65_535.0, it[1] / 64.0]).collect() }
});

impl Clip {
    /// How long it is, and when the foot hits something, both in seconds.
    pub fn seconds(self) -> f32 {
        (SHOW.clips[self as usize].pictures() - 1) as f32 / RATE
    }

    pub fn hits(self) -> f32 {
        SHOW.clips[self as usize].tells
    }

    /// How somebody holds themselves so many seconds after its beginning. Before that and after its end they keep still.
    pub fn at(self, seconds: f32, bones: &Bones, placed: &mut Vec<Joint>) -> Moment {
        let it = &SHOW.clips[self as usize];
        let last = it.pictures() - 1;
        let at = (seconds * RATE).clamp(0.0, last as f32 - 1e-3);
        it.between(0, [at as usize, at as usize + 1], at.fract(), bones, placed)
    }
}

/// How loud the many sing so many seconds after the beginning of the show, from 0 to 1, and how many pulses of it are over.
pub fn chant(seconds: f32) -> [f32; 2] {
    let chant = &SHOW.chant;
    let at = (seconds * RATE).clamp(0.0, chant.len() as f32 - 1.001);
    let [a, b] = [chant[at as usize], chant[at as usize + 1]];
    if !(0.0..chant.len() as f32 / RATE).contains(&seconds) {
        return [0.0, b[1]];
    }
    [0, 1].map(|it| a[it] + (b[it] - a[it]) * at.fract())
}
