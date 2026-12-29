//! What is carved around a screen, as the screens of Bali wear it: a lotus between two vines on
//! top of the frame, and curls at its corners, with knobs that get smaller along its sides. The
//! lines were traced from a photograph of one, in metres.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, vec2, vec3};

use crate::mesh::{Detail, Kit, Paint, look};

/// A place on the middle of something carved, and half of how wide it is there.
type Knot = [f32; 3];

/// Painted like old gold once, and grey from the rain since.
const GILT: Paint = Paint::new(look::PAINT, [104, 106, 88]).with([70, 0, 0]).aged(0.55);

/// Stems are flat in front, with slanted edges. Leaves have a ridge along their middle.
const STEM: &[Vec2] = &[vec2(-1.0, 0.0), vec2(-0.5, 1.0), vec2(0.5, 1.0), vec2(1.0, 0.0), vec2(0.5, -1.0), vec2(-0.5, -1.0)];
const LEAF: &[Vec2] = &[vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(0.0, -1.0)];

/// The bud of the lotus, over the middle of the frame.
const BUD: &[Knot] = &[[0.0, 0.36, 0.10], [0.0, 0.46, 0.155], [0.0, 0.57, 0.15], [0.0, 0.67, 0.10], [0.0, 0.76, 0.0]];
/// The right half of all that stands beside it. The left one mirrors it.
const VINE: &[(&[Vec2], &[Knot])] = &[
    // A petal, and one that hangs down and curls below it.
    (LEAF, &[[0.08, 0.46, 0.05], [0.24, 0.50, 0.085], [0.42, 0.485, 0.065], [0.58, 0.425, 0.0]]),
    (STEM, &[[0.32, 0.47, 0.06], [0.40, 0.38, 0.072], [0.40, 0.29, 0.066], [0.345, 0.245, 0.048], [0.30, 0.275, 0.03]]),
    // What carries it: one leg on each side of the gap in the middle.
    (STEM, &[[0.14, 0.45, 0.05], [0.13, 0.32, 0.042], [0.145, 0.18, 0.046], [0.24, 0.08, 0.05]]),
    // The vine, which rises, and rolls up into an eye.
    (
        STEM,
        &[
            [0.0, 0.06, 0.06], [0.25, 0.085, 0.075], [0.50, 0.105, 0.08], [0.72, 0.15, 0.075], [0.90, 0.235, 0.075], [1.05, 0.31, 0.066],
            [1.20, 0.33, 0.055], [1.31, 0.275, 0.048], [1.32, 0.19, 0.042], [1.25, 0.145, 0.036], [1.18, 0.18, 0.032], [1.20, 0.24, 0.03],
        ],
    ),
    // Its leaves.
    (LEAF, &[[0.94, 0.25, 0.05], [0.84, 0.31, 0.075], [0.74, 0.365, 0.05], [0.64, 0.40, 0.0]]),
    (LEAF, &[[0.94, 0.27, 0.07], [0.945, 0.35, 0.088], [0.97, 0.43, 0.055], [1.01, 0.51, 0.0]]),
    (LEAF, &[[1.10, 0.33, 0.04], [1.17, 0.375, 0.045], [1.27, 0.385, 0.0]]),
    // What grows out of it further on, and ends low.
    (STEM, &[[1.04, 0.05, 0.03], [1.22, 0.07, 0.05], [1.42, 0.125, 0.075], [1.62, 0.145, 0.07], [1.80, 0.12, 0.055], [1.98, 0.055, 0.02]]),
    (LEAF, &[[1.48, 0.14, 0.06], [1.475, 0.24, 0.088], [1.43, 0.33, 0.06], [1.36, 0.42, 0.0]]),
    (LEAF, &[[1.58, 0.17, 0.045], [1.68, 0.215, 0.055], [1.77, 0.235, 0.035], [1.88, 0.25, 0.0]]),
];

/// The curl at the upper right corner of a frame, from that corner.
const CORNER: &[(&[Vec2], &[Knot])] = &[
    (STEM, &[[-0.30, 0.01, 0.015], [-0.14, 0.06, 0.052], [0.02, 0.105, 0.082], [0.155, 0.09, 0.09], [0.225, 0.0, 0.088], [0.195, -0.08, 0.07], [0.13, -0.075, 0.045]]),
    // The strip along the side, and its knobs.
    (STEM, &[[0.0, 0.06, 0.05], [0.0, -0.25, 0.046], [-0.005, -0.60, 0.038], [-0.02, -1.02, 0.01]]),
    (STEM, &[[0.02, -0.19, 0.03], [0.085, -0.215, 0.05], [0.115, -0.28, 0.055], [0.07, -0.325, 0.035]]),
    (STEM, &[[0.02, -0.51, 0.025], [0.065, -0.53, 0.042], [0.085, -0.58, 0.046], [0.05, -0.62, 0.03]]),
    (STEM, &[[0.01, -0.80, 0.02], [0.035, -0.82, 0.034], [0.045, -0.865, 0.036], [0.02, -0.90, 0.02]]),
    // Two more on the upper edge.
    (STEM, &[[-0.35, 0.0, 0.03], [-0.40, 0.085, 0.062], [-0.48, 0.10, 0.064], [-0.55, 0.03, 0.035]]),
    (STEM, &[[-0.56, 0.0, 0.03], [-0.60, 0.10, 0.066], [-0.69, 0.115, 0.066], [-0.77, 0.045, 0.045], [-0.90, 0.01, 0.0]]),
];

/// One of the two volutes beside the gable of the post below: the left one, from the middle of
/// that gable and from the floor.
const VOLUTE: &[Knot] = &[
    [-1.452, 3.12, 0.207], [-1.462, 3.45, 0.215], [-1.529, 3.752, 0.205], [-1.658, 4.005, 0.178], [-1.845, 4.145, 0.160], [-2.050, 4.130, 0.150],
    [-2.186, 3.995, 0.140], [-2.195, 3.829, 0.129], [-2.090, 3.715, 0.118], [-1.96, 3.70, 0.105],
];

/// A curve through all of the knots.
fn curve(knots: &[Knot], fine: usize) -> Vec<Knot> {
    let at = |index: isize| knots[index.clamp(0, knots.len() as isize - 1) as usize];
    let mut line = Vec::with_capacity((knots.len() - 1) * fine + 1);
    for index in 0..knots.len() as isize - 1 {
        let four = [at(index - 1), at(index), at(index + 1), at(index + 2)];
        for step in 0..fine {
            let t = step as f32 / fine as f32;
            line.push(std::array::from_fn(|it| {
                let [a, b, c, d] = four.map(|knot| knot[it]);
                (b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))).max(if it == 2 { 0.0 } else { f32::MIN })
            }));
        }
    }
    line.extend(knots.last());
    line
}

impl Kit<'_> {
    /// Carves something along a line that lies upright in front of `from`, mirrored where `side`
    /// is negative. `deep` is half of how thick it is, and one sees it from both sides.
    fn carved(&mut self, from: Vec3, side: Vec2, section: &[Vec2], knots: &[Knot], deep: f32, paint: Paint) {
        let fine = match self.detail {
            Detail::Near => 4,
            Detail::Middle => 2,
            _ => 1,
        };
        let line = curve(knots, fine);
        let widest = line.iter().fold(0.01_f32, |most, it| most.max(it[2]));
        // Each ring around it: where its corners are, and which way its faces look.
        let mut run = 0.0;
        let rings: Vec<Vec<[u32; 2]>> = (0..line.len())
            .map(|index| {
                let place = |it: usize| vec2(line[it][0], line[it][1]);
                let (before, after) = (place(index.saturating_sub(1)), place((index + 1).min(line.len() - 1)));
                let aside = (after - before).normalize_or(Vec2::Y).perp();
                run += place(index).distance(place(index.saturating_sub(1)));
                let wide = line[index][2];
                let thick = deep * (wide / widest).sqrt().max(0.3);
                let corner = |it: Vec2| place(index) + aside * it.x * wide;
                (0..section.len())
                    .map(|face| {
                        let (a, b) = (section[face], section[(face + 1) % section.len()]);
                        let out = vec2((b.y - a.y) * thick, (a.x - b.x) * wide.max(0.01));
                        let out = if out.dot(a + b) < 0.0 { -out } else { out };
                        let flat = aside * out.x * side;
                        let normal = vec3(flat.x, flat.y, out.y).normalize_or(Vec3::Z);
                        [a, b].map(|it| {
                            let at = corner(it) * side;
                            self.corner(from + vec3(at.x, at.y, it.y * thick), normal, vec2(run, it.x * wide), 0.9, paint)
                        })
                    })
                    .collect()
            })
            .collect();
        for pair in rings.windows(2) {
            for ([a, b], [c, d]) in pair[0].iter().zip(&pair[1]) {
                self.triangle([*a, *b, *d]);
                self.triangle([*a, *d, *c]);
            }
        }
    }

    /// The lotus between its vines. It stands on the middle of the upper edge of a frame.
    pub(super) fn lotus(&mut self, foot: Vec3) {
        let mut kit = self.little();
        kit.carved(foot, Vec2::ONE, LEAF, BUD, 0.075, GILT);
        for side in [vec2(-1.0, 1.0), Vec2::ONE] {
            for (section, knots) in VINE {
                kit.carved(foot, side, section, knots, 0.055, GILT);
            }
        }
        // A bar holds all of it, and beside its bud a rod takes the lightning.
        kit.block_shaded(foot + vec3(-1.98, 0.0, -0.02), foot + vec3(1.98, 0.022, 0.02), GILT, [0.7, 0.8], false);
        if kit.sees(0.2) {
            kit.tube(&[foot + vec3(-0.135, 0.0, 0.0), foot + vec3(-0.135, 1.2, 0.0)], &[0.016, 0.006], 5, GILT.shaded(0.8));
        }
    }

    /// What curls around a corner of a frame. `side` says which one it is: right and up.
    pub(super) fn curls(&mut self, corner: Vec3, side: Vec2) {
        let mut kit = self.little();
        for (section, knots) in CORNER {
            kit.carved(corner, side, section, knots, 0.05, GILT);
        }
    }

    /// The two volutes of stone beside a gable, whose middle is at `foot`.
    pub(super) fn volutes(&mut self, foot: Vec3, stone: Paint) {
        // Broad and flat in front, with a narrow slanted edge.
        const BROAD: &[Vec2] =
            &[vec2(-1.0, 0.82), vec2(-0.82, 1.0), vec2(0.82, 1.0), vec2(1.0, 0.82), vec2(1.0, -0.82), vec2(0.82, -1.0), vec2(-0.82, -1.0), vec2(-1.0, -0.82)];
        for side in [Vec2::ONE, vec2(-1.0, 1.0)] {
            self.carved(foot, side, BROAD, VOLUTE, 0.17, stone);
            // It rolls up around a boss.
            if self.sees(0.2) {
                let middle = foot + vec3(side.x * -1.955, 3.80, 0.0);
                let rim: Vec<Vec3> = (0..=14).map(|it| (Vec2::from_angle(it as f32 / 14.0 * TAU) * 0.135).extend(-0.20)).collect();
                self.tube(&[middle - Vec3::Z * 0.20, middle + Vec3::Z * 0.20], &[0.135], 14, stone);
                self.fan(&rim[..14].iter().map(|it| middle + *it).collect::<Vec<_>>(), Vec3::NEG_Z, 1.0, stone);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curve_runs_through_all_of_its_knots() {
        for (_, knots) in VINE.iter().chain(CORNER) {
            let line = curve(knots, 4);
            assert_eq!(line.len(), (knots.len() - 1) * 4 + 1);
            for (index, knot) in knots.iter().enumerate() {
                assert!(line[index * 4].iter().zip(knot).all(|(a, b)| (a - b).abs() < 1e-5));
            }
            assert!(line.iter().all(|it| it[2] >= 0.0));
        }
    }
}
