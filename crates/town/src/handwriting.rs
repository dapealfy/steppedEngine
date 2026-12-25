//! Writing that one can watch: strokes that appear one after the other, as a ball pen leaves
//! them on paper.

use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::LazyLock;

use glam::{Vec2, Vec3, vec2};
use serde::Deserialize;

use crate::mesh::{Kit, Paint, look};

pub(crate) const INK: Paint = Paint::new(look::PAINT, [20, 44, 150]).with([70, 0, 0]).aged(0.0);

/// How far the pen is in the air between two strokes, in small letters, and how high, in metres.
const PAUSE: f32 = 0.7;
const HOPS: f32 = 0.006;

/// Strokes in units of a small letter: to the right, and up from the line.
pub(crate) struct Writing(Vec<Vec<Vec2>>);

impl Writing {
    /// `leans` turns the corners of a stroke into places on the line, for nobody writes
    /// perfectly upright and straight.
    pub fn new<'a>(strokes: impl IntoIterator<Item = &'a [(f32, f32)]>, leans: impl Fn(f32, f32) -> Vec2) -> Self {
        let through = |it: &[(f32, f32)]| smooth(&it.iter().map(|it| leans(it.0, it.1)).collect::<Vec<_>>());
        Self(strokes.into_iter().map(through).collect())
    }

    /// How far the pen travels for all of it.
    fn effort(&self) -> f32 {
        self.0.iter().map(|it| length(it)).sum::<f32>() + PAUSE * self.0.len().saturating_sub(1) as f32
    }

    /// Draws as much of it as `written` says, from 0 to 1. `at` tells where a place on the line
    /// lies on the paper, which looks up.
    pub fn draw(&self, kit: &mut Kit<'_>, written: f32, at: &dyn Fn(Vec2) -> Vec3) {
        let mut left = written.clamp(0.0, 1.0) * self.effort();
        for stroke in &self.0 {
            if left <= 0.0 {
                break;
            }
            let long = length(stroke);
            pen(kit, stroke, left.min(long), at);
            left -= long + PAUSE;
        }
    }

    /// Where the tip of the pen is by then, and how high above the paper: between two strokes it
    /// is a little above it.
    pub fn tip(&self, written: f32) -> (Vec2, f32) {
        let mut left = written.clamp(0.0, 1.0) * self.effort();
        for (index, stroke) in self.0.iter().enumerate() {
            let long = length(stroke);
            let Some(next) = self.0.get(index + 1) else { return (along(stroke, left.min(long)), 0.0) };
            if left <= long {
                return (along(stroke, left), 0.0);
            }
            left -= long;
            if left <= PAUSE {
                let t = left / PAUSE;
                return (stroke[stroke.len() - 1].lerp(next[0], t), HOPS * 4.0 * t * (1.0 - t));
            }
            left -= PAUSE;
        }
        (Vec2::ZERO, 0.0)
    }
}

/// A soft line through some places.
fn smooth(places: &[Vec2]) -> Vec<Vec2> {
    const STEPS: usize = 7;
    let place = |index: isize| places[index.clamp(0, places.len() as isize - 1) as usize];
    let mut line = vec![place(0)];
    for index in 0..places.len() as isize - 1 {
        let [a, b, c, d] = [place(index - 1), place(index), place(index + 1), place(index + 2)];
        for step in 1..=STEPS {
            let t = step as f32 / STEPS as f32;
            let bend = (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * (b - c) + d - a) * t * t * t;
            line.push(0.5 * (2.0 * b + (c - a) * t + bend));
        }
    }
    line
}

fn length(line: &[Vec2]) -> f32 {
    line.windows(2).map(|it| it[0].distance(it[1])).sum()
}

fn along(line: &[Vec2], mut far: f32) -> Vec2 {
    for pair in line.windows(2) {
        let long = pair[0].distance(pair[1]);
        if far <= long {
            return pair[0].lerp(pair[1], far / long.max(1e-6));
        }
        far -= long;
    }
    line[line.len() - 1]
}

/// Draws the first part of a stroke, `far` long, as a ball pen does: thinner where it is fast.
fn pen(kit: &mut Kit<'_>, stroke: &[Vec2], far: f32, at: &dyn Fn(Vec2) -> Vec3) {
    let mut line: Vec<Vec2> = Vec::new();
    let mut left = far;
    for pair in stroke.windows(2) {
        line.push(pair[0]);
        let long = pair[0].distance(pair[1]);
        if left <= long {
            line.push(pair[0].lerp(pair[1], (left / long.max(1e-6)).max(0.0)));
            break;
        }
        left -= long;
        if std::ptr::eq(&pair[1], &stroke[stroke.len() - 1]) {
            line.push(pair[1]);
        }
    }
    let count = line.len();
    if count < 2 {
        return;
    }
    let mut run = 0.0;
    let mut edges = Vec::with_capacity(count);
    for index in 0..count {
        let (before, after) = (line[index.saturating_sub(1)], line[(index + 1).min(count - 1)]);
        let aside = (after - before).normalize_or(Vec2::X).perp();
        run += line[index].distance(before);
        let end = (run / 0.12).min(1.0);
        let wide = (0.112 + 0.02 * (run * 1.7).sin()) * (0.55 + 0.45 * end) * 0.5;
        edges.push([line[index] - aside * wide, line[index] + aside * wide]);
    }
    let corners: Vec<[u32; 2]> = edges.into_iter().map(|it| it.map(|spot| kit.corner(at(spot), Vec3::Y, spot, 1.0, INK))).collect();
    for pair in corners.windows(2) {
        kit.triangle([pair[0][0], pair[0][1], pair[1][1]]);
        kit.triangle([pair[0][0], pair[1][1], pair[1][0]]);
    }
    // Both ends are round, and so is every turn of the line.
    for end in [line[0], line[count - 1]] {
        let rim: Vec<Vec3> = (0..8).map(|it| at(end + Vec2::from_angle(it as f32 / 8.0 * TAU) * 0.046)).collect();
        kit.fan(&rim, Vec3::Y, 1.0, INK);
    }
}

/// A letter in units of a small one, and its strokes as places one after the other, x and y.
#[derive(Deserialize)]
struct Letter {
    wide: f32,
    strokes: Vec<Vec<f32>>,
}

/// How Ibu Komang writes. The script that makes the movement of her hand reads the same file.
static LETTERS: LazyLock<HashMap<char, Letter>> =
    LazyLock::new(|| serde_json::from_slice(include_bytes!("../../../assets/town/handwriting.json")).expect("the letters are whole"));

/// A line in the hand of Ibu Komang, and how long it is.
pub(crate) fn hers(text: &str) -> (Writing, f32) {
    let mut strokes: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut long = 0.0;
    for letter in text.chars().filter_map(|it| LETTERS.get(&it)) {
        strokes.extend(letter.strokes.iter().map(|it| it.chunks_exact(2).map(|it| (long + it[0], it[1])).collect()));
        long += letter.wide;
    }
    let writing = Writing::new(strokes.iter().map(Vec::as_slice), |x, y| vec2(x + 0.11 * y, y + 0.012 * x + 0.045 * (0.8 * x).sin()));
    (writing, long)
}
