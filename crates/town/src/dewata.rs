//! The name of the island in red script beside the terminal car park, after
//! the sign that greets arrivals at the airport of Bali: solid letters on white posts,
//! round ends with white flowers, a white seam along every stroke, and behind
//! them a garuda and a barong (see masks.rs).
use crate::masks::{self, disc, ribbon};
use crate::mesh::{Kit, Paint, look};
use glam::{Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;
const RED: Paint = Paint::new(look::PAINT, [204, 29, 45]).with([149, 0, 0]);
const TEAL: Paint = Paint::new(look::PAINT, [17, 114, 124]);
const WHITE: Paint = Paint::new(look::PAINT, [244, 242, 236]).with([120, 0, 0]);
// How far in front of the plinth the face of the letters lies, and how deep they are.
const LETTERS: [f32; 2] = [-0.98, 0.34];

fn oval(k: &mut Kit<'_>, p: Vec3, w: f32, h: f32, paint: Paint) {
    let at = |i| {
        let v = Vec2::from_angle(i as f32 * TAU / 28.);
        p + vec3(w * v.x, h * v.y, 0.)
    };
    for i in 0..28 {
        let (a, b) = (at(i), at(i + 1));
        k.tri([p, a, b], Vec3::NEG_Z, 1., paint);
        let d = Vec3::Z * 0.19;
        k.face([a, b, b + d, a + d], a - p, 0.8, paint.shaded(0.68));
        k.tri([p + d, a + d, b + d], Vec3::Z, 0.9, paint);
    }
}

// A stroke of the name: a line through `knots`, each a place and how bold the
// stroke is there, made into a solid band. Its ends are round, and the boldest
// carry discs with a white flower. A white seam runs along its middle.
fn stroke(k: &mut Kit<'_>, x: f32, knots: &[[f32; 3]], index: usize) {
    let mut line = Vec::new();
    let mut widths = Vec::new();
    for i in 0..knots.len() - 1 {
        let knot = |n| Vec3::from_array(knots[n]);
        let (a, b, c, d) = (
            knot(i.saturating_sub(1)),
            knot(i),
            knot(i + 1),
            knot((i + 2).min(knots.len() - 1)),
        );
        for j in 0..8 {
            let t = j as f32 / 8.;
            let p = b
                + (c - a + (a * 2. - b * 5. + c * 4. - d + (b * 3. - c * 3. + d - a) * t) * t)
                    * (0.5 * t);
            line.push(vec2(x + p.x, 0.82 + p.y));
            widths.push(bold(p.z));
        }
    }
    let [u, y, r] = knots[knots.len() - 1];
    line.push(vec2(x + u, 0.82 + y));
    widths.push(bold(r));
    // Later strokes lie a little in front of earlier ones where they cross.
    let z = [LETTERS[0] - 0.012 * index as f32, LETTERS[1]];
    let edges = RED.shaded(0.8);
    ribbon(k, &line, &widths, z, [RED, edges]);
    for (end, knot) in [(0, knots[0]), (line.len() - 1, knots[knots.len() - 1])] {
        let wide = widths[end];
        if knot[2] > 0.1 {
            let radius = 0.75 * wide + 0.06;
            disc(k, line[end], Vec2::splat(radius), [z[0] - 0.03, z[1]], [RED, edges]);
            if k.sees(0.3) {
                flower(k, line[end], radius * 0.8, z[0] - 0.034);
            }
        } else {
            disc(k, line[end], Vec2::splat(0.5 * wide), z, [RED, edges]);
        }
    }
    // Short white dashes along the middle, on every other piece of the line.
    if k.sees(0.15) {
        for (i, pair) in line.windows(2).enumerate().skip(2) {
            if i % 2 == 1 || i + 3 > line.len() {
                continue;
            }
            let (a, b) = (pair[0].lerp(pair[1], 0.2), pair[0].lerp(pair[1], 0.8));
            let side = (b - a).normalize_or(Vec2::X).perp() * 0.022;
            let at = |p: Vec2| vec3(p.x, p.y, z[0] - 0.004);
            k.face([at(a - side), at(b - side), at(b + side), at(a + side)], Vec3::NEG_Z, 0.95, WHITE);
        }
    }
}

// How wide a stroke is for how bold its knots say it is.
fn bold(weight: f32) -> f32 {
    (0.24 + 1.4 * weight).clamp(0.28, 0.54)
}

// A white flower of eight pointed petals, as on the ends of the letters.
fn flower(k: &mut Kit<'_>, centre: Vec2, radius: f32, z: f32) {
    let at = |angle: f32, reach: f32| {
        let p = centre + Vec2::from_angle(angle) * reach;
        vec3(p.x, p.y, z)
    };
    for i in 0..8 {
        let angle = i as f32 * TAU / 8.;
        let petal = [at(0., 0.), at(angle - 0.3, 0.34 * radius), at(angle, radius), at(angle + 0.3, 0.34 * radius)];
        k.face(petal, Vec3::NEG_Z, 0.95, WHITE);
    }
    disc(k, centre, Vec2::splat(0.16 * radius), [z - 0.004, 0.004], [RED, RED]);
}

pub fn monument(k: &mut Kit<'_>) {
    let grey = Paint::new(look::STONE, [90, 86, 80]);
    // Clip the outer tiles to an oval plinth.
    let outside = |x: i32, z: i32| vec2(x as f32 / 10., z as f32 / 6.).length() >= 1.;
    for i in -10..10 {
        for j in -6..6 {
            if [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].into_iter().all(|(x, z)| outside(x, z)) {
                continue;
            }
            let corner = |x: i32, z: i32| {
                let v = vec2(x as f32 / 10., z as f32 / 6.);
                let p = v / v.length().max(1.);
                vec3(p.x * 7.8, 0.09, p.y * 4.5)
            };
            let paint = if (i + j) % 2 == 0 {
                Paint::new(look::STONE, [219, 216, 202])
            } else {
                Paint::new(look::STONE, [52, 51, 57])
            };
            k.face(
                [
                    corner(i, j),
                    corner(i + 1, j),
                    corner(i + 1, j + 1),
                    corner(i, j + 1),
                ],
                Vec3::Y,
                1.,
                paint,
            );
        }
    }
    k.post(vec3(0., 0., 0.), vec3(12., 0.52, 1.9), grey);
    // White posts carry the letters, as at the airport.
    for i in 0..9 {
        let x = -5.2 + i as f32 * 1.3;
        k.post(vec3(x, 0.45, LETTERS[0] + 0.5 * LETTERS[1]), vec3(0.13, 0.9, 0.13), WHITE);
    }
    // Terraced foliage and a spread of gilt feathers.
    for i in -6..=6 {
        let x = i as f32;
        for j in 0..4 {
            oval(
                k,
                // Neighbours overlap, so every other one lies a little behind.
                vec3(x, 0.76, -0.06 * j as f32 + 0.008 * (i & 1) as f32),
                0.88,
                1.15 - j as f32 * 0.23,
                if (i + j) % 2 == 0 {
                    Paint::new(look::PAINT, [93, 153, 37])
                } else {
                    TEAL
                },
            );
        }
    }
    // The garuda spreads its wings behind the first letters, and the barong
    // rises behind the last ones, each held up by a post behind it.
    for x in [-3.1, 4.05] {
        k.post(vec3(x, 0.45, 0.62), vec3(0.24, 4., 0.24), WHITE);
    }
    masks::garuda(&mut k.at(vec3(-3.1, 4.55, 0.32), 0.).sized(0.95));
    masks::barong(&mut k.at(vec3(4.05, 4.75, 0.35), 0.).sized(0.95));
    // Nirwana, drawn for this sign: N, i and its dot, r, w, a, n, a.
    let strokes: [(f32, &[[f32; 3]]); 14] = [
        (-6.05, &[[0.34, 0.02, 0.05], [0.14, 0.55, 0.14], [0.12, 1.7, 0.16], [0.18, 2.98, 0.19]]),
        (-6.05, &[[0.2, 2.9, 0.05], [0.5, 2.3, 0.14], [0.96, 1.3, 0.16], [1.38, 0.35, 0.14], [1.5, 0.12, 0.05]]),
        (-6.05, &[[1.5, 0.12, 0.05], [1.56, 1.1, 0.15], [1.53, 2.2, 0.14], [1.55, 2.98, 0.19]]),
        (-3.85, &[[0.12, 1.84, 0.1], [0.1, 1.2, 0.15], [0.14, 0.5, 0.14], [0.34, 0.2, 0.09], [0.6, 0.34, 0.03]]),
        (-3.85, &[[0.12, 2.56, 0.2], [0.13, 2.62, 0.09]]),
        (-3.05, &[[0.24, 0.02, 0.05], [0.14, 0.5, 0.14], [0.12, 1.4, 0.16], [0.1, 2.1, 0.1]]),
        (-3.05, &[[0.14, 1.45, 0.05], [0.4, 1.9, 0.12], [0.76, 2.07, 0.15], [1.04, 1.9, 0.11], [1.06, 1.62, 0.09]]),
        (-1.85, &W),
        (0.71, &A_BOWL),
        (0.71, &A_STEM),
        (2.55, &[[0.14, 2.05, 0.18], [0.12, 1.3, 0.14], [0.13, 0.6, 0.15], [0.16, 0.06, 0.05]]),
        (
            2.55,
            &[
                [0.16, 1.35, 0.05],
                [0.42, 1.84, 0.12],
                [0.88, 2.07, 0.15],
                [1.3, 1.82, 0.14],
                [1.45, 1.2, 0.15],
                [1.46, 0.5, 0.16],
                [1.54, 0.16, 0.09],
                [1.76, 0., 0.04],
            ],
        ),
        (4.27, &A_BOWL),
        (4.27, &A_STEM),
    ];
    for (index, (x, knots)) in strokes.into_iter().enumerate() {
        stroke(k, x, knots, index);
    }
}

// The one stroke of a w.
const W: [[f32; 3]; 8] = [
    [0., 2.11, 0.2],
    [0.17, 0.55, 0.15],
    [0.54, 0.16, 0.15],
    [1.05, 1.47, 0.12],
    [1.46, 0.17, 0.15],
    [1.94, 0.4, 0.13],
    [2.12, 1.78, 0.15],
    [1.86, 2.12, 0.19],
];
// The two strokes of an a: its bowl, and its stem with the tail.
const A_BOWL: [[f32; 3]; 7] = [
    [0.64, 0.78, 0.2],
    [0.21, 0.63, 0.14],
    [0.18, 1.37, 0.16],
    [0.89, 1.85, 0.13],
    [1.44, 1.41, 0.12],
    [1.1, 0.44, 0.13],
    [0.49, 0.23, 0.09],
];
const A_STEM: [[f32; 3]; 5] = [
    [0.02, 2.05, 0.18],
    [0.74, 2.41, 0.1],
    [1.51, 1.91, 0.14],
    [1.58, 0.43, 0.17],
    [1.77, 0., 0.04],
];
