//! A surfboard up close, for whoever rides one: two metres long, with a nose that bends up, round rails, a
//! pad for the back foot, three fins and a leash. In its own frame its nose points along z, its deck looks
//! up along y, x runs to its left, and the origin is the middle of its lower side.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Vec3, vec2, vec3};

use crate::mesh::{Mesh, Paint, look};
use crate::papers::loose;

/// Half as long as it is and half as wide, and so thick in its middle, in metres.
pub const LONG: f32 = 1.03;
pub const WIDE: f32 = 0.265;
pub const THICK: f32 = 0.068;
/// Where the pad for the back foot begins and ends, and where the leash hangs on it.
const PAD: [f32; 2] = [-0.88, -0.56];
pub const PLUG: Vec3 = vec3(0.0, 0.075, -0.93);
/// So much of its thickness is below the edge of its rails.
const BELOW: f32 = 0.40;

const fn plain(colour: [u8; 3], gloss: u8) -> Paint {
    Paint::new(look::PAINT, colour).aged(0.0).with([gloss, 0, 0])
}

const FOAM: Paint = plain([238, 233, 220], 170);
const WOOD: Paint = plain([122, 84, 52], 120);
const BLACK: Paint = plain([24, 25, 28], 20);
const FIN: Paint = plain([28, 34, 40], 190);
const CORD: Paint = plain([30, 52, 60], 90);

/// What a board looks like: its nose, and the line around that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colours {
    pub nose: [u8; 3],
    pub line: [u8; 3],
}

/// Those that lie in the racks on the beaches.
pub const COLOURS: [Colours; 4] = [
    Colours { nose: [30, 126, 146], line: [232, 150, 44] },
    Colours { nose: [206, 72, 46], line: [30, 38, 52] },
    Colours { nose: [226, 176, 40], line: [38, 96, 88] },
    Colours { nose: [34, 52, 84], line: [214, 92, 62] },
];

/// How wide it is there to each side.
pub fn half(z: f32) -> f32 {
    let far = (z / LONG).clamp(-1.0, 1.0);
    if far >= 0.0 {
        return WIDE * (1.0 - far.powf(2.35)).max(0.0).powf(0.70);
    }
    // Its tail is cut off, with round corners.
    let along = 0.66 + 0.34 * (FRAC_PI_2 * (1.0 + far)).sin().powf(0.8);
    let corner = ((1.0 + far) / 0.045).min(1.0);
    WIDE * along * (0.82 + 0.18 * (corner * (2.0 - corner)).sqrt())
}

/// How high its lower side is there, and how thick it is.
fn rocker(z: f32) -> f32 {
    let far = (z / LONG).clamp(-1.0, 1.0);
    0.145 * far.max(0.0).powf(2.6) + 0.045 * (-far).max(0.0).powf(2.2)
}

fn thick(z: f32) -> f32 {
    THICK * (0.30 + 0.70 * (1.0 - (z / LONG).abs().min(1.0).powf(2.8)))
}

/// Its surface all around: so far along it, and so far around, from its left rail over the deck.
fn skin(z: f32, turn: f32) -> Vec3 {
    let (sin, cos) = turn.sin_cos();
    let (high, across) = (thick(z), half(z));
    let up = if sin > 0.0 { (1.0 - BELOW) * sin.powf(0.72) } else { -BELOW * (-sin).powf(0.55) };
    vec3(across * cos.signum() * cos.abs().powf(0.88), rocker(z) + high * (BELOW + up), z)
}

/// How high its deck is above the origin so far along its middle.
pub fn deck(z: f32) -> f32 {
    rocker(z) + thick(z)
}

/// A place on its deck, so far from the middle as a share of how wide it is there.
fn on_deck(z: f32, across: f32) -> Vec3 {
    let turn = across.abs().min(1.0).powf(1.0 / 0.88).acos();
    skin(z, turn) * vec3(across.signum(), 1.0, 1.0)
}

/// From the frame of the board into that of a kit without a place, and back.
fn turned(it: Vec3) -> Vec3 {
    vec3(it.x, it.y, -it.z)
}

/// Draws one.
pub fn board(mesh: &mut Mesh, colours: Colours) {
    let mut kit = loose(mesh);
    // Its nose has another colour, with a line in front of that, which runs further ahead at the rails.
    let border = |turn: f32| 0.30 + 0.17 * turn.cos().abs().powf(1.6);
    let parts: [(&dyn Fn(f32) -> f32, &dyn Fn(f32) -> f32, usize, Paint); 3] = [
        (&|_| -LONG, &border, 26, FOAM),
        (&border, &|turn| border(turn) + 0.035, 1, plain(colours.line, 170)),
        (&|turn| border(turn) + 0.035, &|_| LONG, 16, plain(colours.nose, 170)),
    ];
    for (from, to, steps, paint) in parts {
        let at = |u: f32, v: f32| {
            let turn = TAU * u;
            turned(skin(from(turn) + (to(turn) - from(turn)) * v, turn))
        };
        let out = |it: Vec3| {
            let z = -it.z;
            vec3(it.x, 3.0 * (it.y - rocker(z) - BELOW * thick(z)), if z > 0.9 { -0.05 } else { 0.0 })
        };
        kit.surface([28, steps], vec2(1.1, 2.0 * LONG), &at, &out, 1.0, paint);
    }
    // The end of its tail is flat.
    let end: Vec<Vec3> = (0..20).map(|it| turned(skin(-LONG, TAU * it as f32 / 20.0))).collect();
    kit.fan(&end, Vec3::Z, 0.9, FOAM);
    // The strip of wood in its middle.
    let strip = |u: f32, v: f32| turned(on_deck((-0.98 + 1.94 * v) * LONG, 0.0) + vec3(0.006 * (u - 0.5), 0.0009, 0.0));
    kit.surface([1, 24], vec2(0.006, 2.0), &strip, &|_| Vec3::Y, 1.0, WOOD);
    // The pad gets higher at its back end, so that the foot does not slip off.
    let pad = |u: f32, v: f32| {
        let z = PAD[0] + (PAD[1] - PAD[0]) * v;
        let kick = 0.022 * (1.0 - v / 0.16).max(0.0).powi(2);
        let edge = (8.0 * u.min(1.0 - u)).min(1.0) * (10.0 * v.min(1.0 - v) + 0.3).min(1.0);
        let grain = 0.0012 * (60.0 * u).sin().abs();
        turned(on_deck(z, 1.44 * (u - 0.5)) + Vec3::Y * (0.0004 + (0.006 + kick + grain) * edge))
    };
    kit.surface([24, 14], vec2(0.34, 0.32), &pad, &|_| Vec3::Y, 0.92, BLACK);
    // Three fins, the one in the middle furthest back.
    for (x, z, high, leans) in [(0.150, -0.62, 0.112, 0.16), (-0.150, -0.62, 0.112, -0.16), (0.0, -0.84, 0.118, 0.0)] {
        let blade = |u: f32, v: f32, side: f32| {
            // It leans back, gets narrower to its tip, and is thin.
            let (ahead, back) = (0.058 - 0.135 * v.powf(1.5), -0.058 - 0.060 * v.powf(1.1));
            let along = ahead + (back - ahead) * u;
            let foil = 0.0042 * (std::f32::consts::PI * u.powf(0.7)).sin() * (1.0 - 0.7 * v);
            vec3(x + leans * high * v + side * foil, rocker(z) + 0.004 - high * v, z + along)
        };
        for side in [1.0, -1.0] {
            kit.surface([8, 7], vec2(0.12, high), &|u, v| turned(blade(u, v, side)), &|_| Vec3::X * side, 0.7, FIN);
        }
    }
    // Where the leash hangs.
    let plug = turned(on_deck(PLUG.z, 0.0));
    kit.tube(&[plug, plug + Vec3::Y * 0.004, plug + Vec3::Y * 0.004], &[0.013, 0.013, 0.0], 10, BLACK);
}

/// The leash between his ankle and the board, along these places.
pub fn leash(mesh: &mut Mesh, places: &[Vec3]) {
    let places: Vec<Vec3> = places.iter().copied().map(turned).collect();
    loose(mesh).tube(&places, &[0.0036], 6, CORD);
}

/// What holds it to his ankle, whose middle is there, with his shin along `up`.
pub fn cuff(mesh: &mut Mesh, ankle: Vec3, up: Vec3) {
    let (ankle, up) = (turned(ankle), turned(up).normalize_or(Vec3::Y));
    loose(mesh).tube(&[ankle - up * 0.024, ankle - up * 0.024, ankle + up * 0.024, ankle + up * 0.024], &[0.040, 0.0465, 0.0485, 0.042], 16, BLACK);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_board_is_as_large_as_it_says_and_its_nose_bends_up() {
        let mut mesh = Mesh::default();
        board(&mut mesh, COLOURS[0]);
        let (low, high) = mesh.bounds();
        println!("{} triangles from {low} to {high}", mesh.triangles());
        assert!((high.x - WIDE).abs() < 0.01 && (low.x + WIDE).abs() < 0.01);
        assert!((high.z - LONG).abs() < 0.01 && (low.z + LONG).abs() < 0.02);
        // Fins below it, and nothing far above its deck.
        assert!((-0.13..-0.07).contains(&low.y) && high.y < 0.20, "{low} {high}");
        assert!(deck(LONG) > deck(0.0) + 0.06 && deck(-LONG) < deck(LONG));
        assert!(mesh.triangles() < 6_000);
    }

    #[test]
    fn whoever_stands_on_it_stands_on_its_deck() {
        for z in [-0.6, -0.3, 0.0, 0.3, 0.6] {
            assert!((on_deck(z, 0.0).y - deck(z)).abs() < 1e-4);
            assert!(on_deck(z, 0.9).y < deck(z) && on_deck(z, 0.5).x > 0.0 && on_deck(z, -0.5).x < 0.0);
        }
    }
}
