//! Letters cut from thick sheet metal, as they stand on the signs of the harbour.

use glam::{Vec2, Vec3, vec2, vec3};

use super::{BLUE_STEEL, WHITE_STEEL};
use crate::mesh::{Detail, Kit, Paint};

/// How thick the strokes of a letter are that is one high.
const STROKE: f32 = 0.17;
/// What lies between two letters, and the width of a gap between words.
const GAP: f32 = 0.13;
const SPACE: f32 = 0.34;

type Line = &'static [(f32, f32)];

/// How wide a letter is, and the lines through the middle of its strokes. The box around it is one
/// high and begins at its lower left corner.
fn strokes(letter: char) -> (f32, &'static [Line]) {
    const L: f32 = 0.085;
    const R: f32 = 0.535;
    const T: f32 = 0.915;
    match letter {
        'A' => (0.66, &[&[(0.07, L), (0.33, T), (0.59, L)], &[(0.17, 0.33), (0.49, 0.33)]]),
        'B' => (0.62, &[&[(L, L), (L, T), (0.40, T), (R, 0.81), (R, 0.63), (0.40, 0.52), (L, 0.52)], &[(0.40, 0.52), (R, 0.40), (R, 0.20), (0.40, L), (L, L)]]),
        'C' => (0.62, &[&[(R, 0.72), (R, 0.80), (0.42, T), (0.20, T), (L, 0.80), (L, 0.20), (0.20, L), (0.42, L), (R, 0.20), (R, 0.28)]]),
        'E' => (0.58, &[&[(0.50, T), (L, T), (L, L), (0.50, L)], &[(L, 0.50), (0.44, 0.50)]]),
        'H' => (0.62, &[&[(L, L), (L, T)], &[(R, L), (R, T)], &[(L, 0.50), (R, 0.50)]]),
        'J' => (0.56, &[&[(0.475, T), (0.475, 0.20), (0.34, L), (0.20, L), (L, 0.20), (L, 0.28)]]),
        'K' => (0.62, &[&[(L, L), (L, T)], &[(0.52, T), (0.14, 0.45)], &[(0.25, 0.60), (R, L)]]),
        'L' => (0.55, &[&[(L, T), (L, L), (0.47, L)]]),
        'M' => (0.76, &[&[(L, L), (L, T), (0.38, 0.40), (0.675, T), (0.675, L)]]),
        'N' => (0.64, &[&[(L, L), (L, T), (0.555, L), (0.555, T)]]),
        'O' => (0.64, &[&[(0.20, L), (0.44, L), (0.555, 0.20), (0.555, 0.80), (0.44, T), (0.20, T), (L, 0.80), (L, 0.20), (0.20, L)]]),
        'P' => (0.60, &[&[(L, L), (L, T), (0.39, T), (0.515, 0.80), (0.515, 0.58), (0.39, 0.46), (L, 0.46)]]),
        'R' => (0.62, &[&[(L, L), (L, T), (0.39, T), (0.52, 0.80), (0.52, 0.60), (0.39, 0.48), (L, 0.48)], &[(0.32, 0.48), (R, L)]]),
        'T' => (0.58, &[&[(0.05, T), (0.53, T)], &[(0.29, T), (0.29, L)]]),
        'U' => (0.62, &[&[(L, T), (L, 0.20), (0.20, L), (0.42, L), (R, 0.20), (R, T)]]),
        _ => (SPACE - GAP, &[]),
    }
}

/// How long a line of text is whose letters are one high.
fn length(text: &str) -> f32 {
    text.chars().map(|it| strokes(it).0 + GAP).sum::<f32>() - GAP
}

impl Kit<'_> {
    /// Text that stands out by `deep` from an upright board and is read from the street. `middle` is
    /// the middle of its foot, on the board.
    pub(super) fn raised(&mut self, text: &str, middle: Vec3, high: f32, deep: f32, paint: Paint) {
        let mut x = middle.x - 0.5 * length(text) * high;
        let mut kit = self.little();
        for letter in text.chars() {
            let (wide, lines) = strokes(letter);
            for line in lines {
                let line: Vec<Vec2> = line.iter().map(|&(right, up)| vec2(x + right * high, middle.y + up * high)).collect();
                // Where it turns back sharply, a new stroke begins.
                let mut from = 0;
                for corner in 1..line.len() {
                    let ends = corner + 1 == line.len();
                    if ends || (line[corner] - line[corner - 1]).normalize().dot((line[corner + 1] - line[corner]).normalize()) < -0.2 {
                        kit.stroke(&line[from..=corner], middle.z, [STROKE * high, deep], paint);
                        from = corner;
                    }
                }
            }
            x += (wide + GAP) * high;
        }
    }

    /// One stroke along a line on an upright board at `z`, with clean corners.
    fn stroke(&mut self, line: &[Vec2], z: f32, [wide, deep]: [f32; 2], paint: Paint) {
        let half = 0.5 * wide;
        let last = line.len() - 1;
        let ways: Vec<Vec2> = line.windows(2).map(|it| (it[1] - it[0]).normalize_or(Vec2::X)).collect();
        // The edge on one side of it, and as far out from the board as `out` says.
        let edge = |index: usize, side: f32, out: f32| {
            let both = ways[index.max(1) - 1].perp() + ways[index.min(last - 1)].perp();
            // It runs on for half its width, so that corners between two strokes are filled.
            let more = if index == 0 { -0.92 * half * ways[0] } else if index == last { 0.92 * half * ways[last - 1] } else { Vec2::ZERO };
            (line[index] + more + side * half * both * 2.0 / both.length_squared()).extend(z - out)
        };
        for (part, way) in ways.iter().enumerate() {
            let next = part + 1;
            self.face([edge(part, -1.0, deep), edge(next, -1.0, deep), edge(next, 1.0, deep), edge(part, 1.0, deep)], Vec3::NEG_Z, 0.95, paint);
            if self.detail >= Detail::Far {
                // Nobody sees from there how thick they are.
                continue;
            }
            for side in [-1.0, 1.0] {
                let out = (side * way.perp()).extend(0.0);
                self.face([edge(part, side, 0.0), edge(next, side, 0.0), edge(next, side, deep), edge(part, side, deep)], out, 0.8, paint);
            }
        }
        if self.detail < Detail::Far {
            for (index, out) in [(0, -ways[0]), (last, ways[last - 1])] {
                self.face([edge(index, -1.0, 0.0), edge(index, 1.0, 0.0), edge(index, 1.0, deep), edge(index, -1.0, deep)], out.extend(0.0), 0.8, paint);
            }
        }
    }
}

/// The board above the gate, `[x0, y0, x1, y1]`, in blue with white letters.
pub(super) fn board(kit: &mut Kit<'_>, [x0, y0, x1, y1]: [f32; 4]) {
    let deep = 0.09;
    kit.block_shaded(vec3(x0, y0, -deep), vec3(x1, y1, deep), BLUE_STEEL, [0.85, 1.0], true);
    if !kit.sees(1.1) {
        return;
    }
    if kit.sees(0.2) {
        for y in [y0 + 0.04, y1 - 0.04] {
            kit.little().beam(vec3(x0, y, -deep - 0.02), vec3(x1, y, -deep - 0.02), 0.05, 0.06, WHITE_STEEL);
        }
    }
    let high = 0.66;
    kit.raised("PELABUHAN MACANRAJA", vec3(0.5 * (x0 + x1), 0.5 * (y0 + y1) - 0.5 * high, -deep), high, 0.06, WHITE_STEEL);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_on_the_signs_is_known_and_stays_in_its_box() {
        for letter in "PELABUHAN MACANRAJA LOKET".chars().filter(|it| *it != ' ') {
            let (wide, lines) = strokes(letter);
            assert!(!lines.is_empty(), "{letter}");
            for &(x, y) in lines.iter().flat_map(|it| it.iter()) {
                assert!((0.0..=wide).contains(&x) && (0.0..=1.0).contains(&y), "{letter}");
            }
        }
        // The name fits onto its board.
        assert!(length("PELABUHAN MACANRAJA") * 0.66 < 9.3, "{}", length("PELABUHAN MACANRAJA") * 0.66);
    }
}
