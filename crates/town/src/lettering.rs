//! Letters as flat faces instead of pictures, for what has to be sharp from very close: forms,
//! cards and painted boards. `scripts/letters.py` takes them from typefaces.

use std::collections::HashMap;
use std::sync::LazyLock;

use glam::{Vec2, Vec3, vec2};
use serde::Deserialize;

use crate::mesh::{Kit, Paint};

/// Which typeface, as letters.json calls it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hand {
    /// Clean, as forms are printed.
    Print,
    Heavy,
    /// With a thick felt pen.
    Marker,
    /// With a brush.
    Brush,
    /// Lines in Balinese script, each of them written as one letter: P is "Pos Polisi".
    Bali,
}

#[derive(Deserialize)]
struct Letter {
    /// In thousandths of the size, like its places.
    wide: f32,
    places: Vec<f32>,
    faces: Vec<u32>,
}

static LETTERS: LazyLock<HashMap<String, HashMap<char, Letter>>> =
    LazyLock::new(|| serde_json::from_slice(include_bytes!("../../../assets/town/letters.json")).expect("the letters are whole"));

fn letters(hand: Hand) -> &'static HashMap<char, Letter> {
    let name = match hand {
        Hand::Print => "print",
        Hand::Heavy => "heavy",
        Hand::Marker => "marker",
        Hand::Brush => "brush",
        Hand::Bali => "bali",
    };
    &LETTERS[name]
}

/// How long a line of text is if its letters have a size of 1.
pub(crate) fn width(hand: Hand, text: &str) -> f32 {
    text.chars().filter_map(|it| letters(hand).get(&it)).map(|it| it.wide * 0.001).sum()
}

impl Kit<'_> {
    /// Writes a line of text. `at` says where a place on the sheet lies, in metres to the right
    /// of the beginning of the line and above its foot, and `out` which way the sheet faces.
    /// Capitals are about 0.7 of `size` high.
    pub(crate) fn text(&mut self, hand: Hand, text: &str, size: f32, at: &dyn Fn(Vec2) -> Vec3, out: Vec3, paint: Paint) {
        let mut along = 0.0;
        for letter in text.chars().filter_map(|it| letters(hand).get(&it)) {
            let corners: Vec<u32> = letter
                .places
                .chunks_exact(2)
                .map(|place| (vec2(place[0], place[1]) * 0.001 + vec2(along, 0.0)) * size)
                .map(|place| self.corner(at(place), out, place, 0.95, paint))
                .collect();
            for face in letter.faces.chunks_exact(3) {
                self.triangle([corners[face[0] as usize], corners[face[1] as usize], corners[face[2] as usize]]);
            }
            along += letter.wide * 0.001;
        }
    }

    /// The same around the middle of its line, and as wide as `wide` at most.
    pub(crate) fn centred(&mut self, hand: Hand, text: &str, [size, wide]: [f32; 2], at: &dyn Fn(Vec2) -> Vec3, out: Vec3, paint: Paint) {
        let long = width(hand, text);
        let size = size.min(wide / long.max(0.01));
        self.text(hand, text, size, &|it| at(it - vec2(0.5 * long * size, 0.0)), out, paint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_hand_knows_the_letters_that_are_needed() {
        for hand in [Hand::Print, Hand::Heavy, Hand::Marker, Hand::Brush] {
            for letter in ('A'..='Z').chain('a'..='z').chain('0'..='9').chain(" .,-/:&".chars()) {
                let it = letters(hand).get(&letter).unwrap_or_else(|| panic!("{hand:?} lacks {letter}"));
                assert!(it.wide > 100.0 && it.faces.iter().all(|&corner| (corner as usize) < it.places.len() / 2));
                assert_eq!(it.faces.is_empty(), letter == ' ');
            }
        }
        assert!(width(Hand::Print, "Nama") > width(Hand::Print, "Na"));
    }
}
