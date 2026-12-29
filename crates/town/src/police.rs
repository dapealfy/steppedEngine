//! What the police hold in their right fist: a pistol and a baton. Neither says who made it.
//!
//! Both are drawn in the frame of that fist, in metres: y runs along what it holds, past the thumb, z
//! out of the palm, and the origin is the middle of the fist. An arm that points at something has its
//! fingers, and with them the muzzle, along -x.

use std::f32::consts::TAU;

use glam::{Mat4, Vec2, Vec3, vec2, vec3};

use crate::mesh::{Corner, Kit, Mesh, Paint, look};
use crate::papers::loose;

/// Where the barrel ends, in the frame of the fist. Shots come out of it along -x.
pub const MUZZLE: Vec3 = vec3(-0.142, 0.0655, 0.0);

const fn plain(colour: [u8; 3], gloss: u8) -> Paint {
    Paint::new(look::PAINT, colour).aged(0.0).with([gloss, 0, 0])
}

const SLIDE: Paint = plain([33, 34, 37], 132);
const FRAME: Paint = plain([25, 25, 27], 46);
const GROOVE: Paint = plain([11, 11, 12], 20);
const BARREL: Paint = plain([92, 94, 98], 190);
const DOT: Paint = plain([226, 230, 224], 60);
const RUBBER: Paint = plain([22, 22, 24], 58);

/// Draws something in its own frame, and puts it into the mesh in another one.
fn put(mesh: &mut Mesh, frame: Mat4, draw: impl Fn(&mut Kit<'_>)) {
    let mut own = Mesh::default();
    draw(&mut loose(&mut own));
    let first = mesh.corners.len() as u32;
    mesh.corners.extend(own.corners.iter().map(|it| {
        let [x, y, z, open] = it.normal;
        let normal = frame.transform_vector3(vec3(f32::from(x), f32::from(y), f32::from(z))).normalize_or(Vec3::Y) * 127.0;
        let place = frame.transform_point3(Vec3::from(it.position));
        Corner { position: place.into(), normal: [normal.x as i8, normal.y as i8, normal.z as i8, open], ..*it }
    }));
    mesh.indices.extend(own.indices.iter().map(|it| it + first));
}

impl Kit<'_> {
    /// Rings of places one after the other, each with as many, and closed at both ends. Its faces are flat.
    fn hull(&mut self, rings: &[Vec<Vec3>], paint: Paint) {
        let middle = |ring: &[Vec3]| ring.iter().sum::<Vec3>() / ring.len() as f32;
        for pair in rings.windows(2) {
            let (one, two) = (&pair[0], &pair[1]);
            let inside = 0.5 * (middle(one) + middle(two));
            for at in 0..one.len() {
                let next = (at + 1) % one.len();
                let places = [one[at], one[next], two[next], two[at]];
                let out = places.iter().sum::<Vec3>() * 0.25 - inside;
                self.face(places, out, 0.9, paint);
            }
        }
        for (end, other) in [(0, 1), (rings.len() - 1, rings.len() - 2)] {
            let out = middle(&rings[end]) - middle(&rings[other]);
            self.fan(&rings[end], out, 0.9, paint);
        }
    }

    /// A bar along x whose upper edges are cut off, between two heights.
    fn cut_bar(&mut self, xs: [f32; 2], ys: [f32; 2], half: f32, cut: f32, paint: Paint) {
        let ring = |x: f32| -> Vec<Vec3> {
            [(-half, ys[0]), (-half, ys[1] - cut), (-half + cut, ys[1]), (half - cut, ys[1]), (half, ys[1] - cut), (half, ys[0])].map(|(z, y)| vec3(x, y, z)).to_vec()
        };
        self.hull(&[ring(xs[0]), ring(xs[1])], paint);
    }

    /// The grip: rings around a line that leans back below, each with its half depth and half width.
    fn grip(&mut self) {
        const RINGS: [(f32, f32, f32, f32); 8] = [
            // How high, how far back, and half of its depth and its width.
            (0.0490, 0.0100, 0.0290, 0.0118),
            (0.0360, 0.0095, 0.0255, 0.0128),
            (0.0230, 0.0090, 0.0222, 0.0142),
            (0.0060, 0.0110, 0.0226, 0.0148),
            (-0.0160, 0.0165, 0.0238, 0.0150),
            (-0.0360, 0.0220, 0.0236, 0.0150),
            (-0.0500, 0.0262, 0.0246, 0.0152),
            (-0.0545, 0.0275, 0.0258, 0.0156),
        ];
        const SIDES: usize = 16;
        let at = |(y, back, deep, wide): (f32, f32, f32, f32), side: usize| {
            let way = Vec2::from_angle(TAU * side as f32 / SIDES as f32);
            // Its back is round, and its sides are nearly flat.
            let round = |it: f32| it.signum() * it.abs().powf(0.72);
            vec3(back + deep * round(way.x), y - 0.20 * (deep * round(way.x)), wide * round(way.y))
        };
        self.surface(
            [SIDES, RINGS.len() - 1],
            vec2(0.12, 0.10),
            &|u, v| {
                let (high, side) = (v * (RINGS.len() - 1) as f32, u * SIDES as f32);
                let (row, column) = ((high as usize).min(RINGS.len() - 2), (side as usize).min(SIDES - 1));
                let ring = |row: usize| at(RINGS[row], column).lerp(at(RINGS[row], (column + 1) % SIDES), side - column as f32);
                ring(row).lerp(ring(row + 1), high - row as f32)
            },
            &|place| vec3(place.x - 0.016, 0.0, place.z * 2.5),
            0.85,
            FRAME,
        );
        let foot: Vec<Vec3> = (0..SIDES).map(|side| at(RINGS[7], side)).collect();
        let lower: Vec<Vec3> = foot.iter().map(|it| *it - vec3(-0.0010, 0.0075, 0.0)).collect();
        self.hull(&[foot, lower], FRAME);
        // It is rough at both sides, where the hand holds it.
        for row in 0..9 {
            let y = 0.012 - 0.0065 * row as f32;
            let back = 0.0125 + 0.25 * (0.006 - y);
            for side in [-1.0, 1.0] {
                self.beam(vec3(back - 0.0135, y + 0.003, side * 0.0146), vec3(back + 0.0125, y - 0.003, side * 0.0146), 0.0022, 0.0016, GROOVE);
            }
        }
    }
}

/// A pistol in the right fist: `frame` is that of the fist, see above. Its muzzle is at [`MUZZLE`].
pub fn pistol(mesh: &mut Mesh, frame: Mat4) {
    put(mesh, frame, |kit| {
        // The slide, a little narrower in front, with grooves to pull it by.
        let section = |x: f32, half: f32, top: f32| -> Vec<Vec3> {
            let (low, cut) = (0.0510, 0.0042);
            [(-half, low), (-half, top - cut), (-half + 0.6 * cut, top - 0.25 * cut), (-half + 1.4 * cut, top), (half - 1.4 * cut, top), (half - 0.6 * cut, top - 0.25 * cut), (half, top - cut), (half, low)]
                .map(|(z, y)| vec3(x, y, z))
                .to_vec()
        };
        kit.hull(&[section(0.0475, 0.0122, 0.0785), section(0.0450, 0.0129, 0.0800), section(-0.1240, 0.0129, 0.0800), section(-0.1330, 0.0120, 0.0790), section(-0.1375, 0.0106, 0.0765)], SLIDE);
        for groove in 0..7 {
            let x = 0.0400 - 0.0040 * groove as f32;
            for side in [-1.0, 1.0] {
                kit.beam(vec3(x, 0.0545, side * 0.01265), vec3(x - 0.0014, 0.0755, side * 0.01265), 0.0011, 0.0016, GROOVE);
            }
        }
        // Where cases come out, on the right, one sees the barrel. In a kit that is on its left.
        kit.hull(&[section(-0.0190, 0.0131, 0.0802), section(-0.0515, 0.0131, 0.0802)].map(|ring| ring[..].iter().map(|it| vec3(it.x, it.y.max(0.0655), it.z.max(-0.004))).collect::<Vec<_>>()), BARREL);
        // The barrel and the rod below it look out in front.
        kit.tube(&[vec3(-0.1300, 0.0655, 0.0), vec3(MUZZLE.x, 0.0655, 0.0)], &[0.0070, 0.0068], 14, BARREL);
        kit.tube(&[vec3(MUZZLE.x, 0.0655, 0.0), vec3(MUZZLE.x - 0.0002, 0.0655, 0.0), vec3(MUZZLE.x + 0.0060, 0.0655, 0.0)], &[0.0068, 0.0047, 0.0045], 14, GROOVE);
        kit.fan(&(0..12).map(|it| Vec2::from_angle(TAU * it as f32 / 12.0) * 0.0047).map(|it| vec3(MUZZLE.x + 0.0015, 0.0655 + it.x, it.y)).collect::<Vec<_>>(), Vec3::NEG_X, 0.1, GROOVE);
        kit.tube(&[vec3(-0.1300, 0.0545, 0.0), vec3(-0.1385, 0.0545, 0.0), vec3(-0.1390, 0.0545, 0.0)], &[0.0036, 0.0036, 0.0002], 10, GROOVE);
        // Sights: a notch between two white dots, and a third one in front.
        for side in [-1.0, 1.0] {
            kit.sight([0.0440, 0.0375], [0.0790, 0.0845], side * 0.0050, 0.0028, SLIDE);
            kit.tube(&[vec3(0.0440, 0.0822, side * 0.0050), vec3(0.0443, 0.0822, side * 0.0050), vec3(0.0444, 0.0822, side * 0.0050)], &[0.0011, 0.0011, 0.0001], 8, DOT);
        }
        kit.sight([-0.1225, -0.1290], [0.0785, 0.0840], 0.0, 0.0018, SLIDE);
        kit.tube(&[vec3(-0.1225, 0.0820, 0.0), vec3(-0.1222, 0.0820, 0.0), vec3(-0.1221, 0.0820, 0.0)], &[0.0011, 0.0011, 0.0001], 8, DOT);
        // The frame below the slide, with a rail in front, and what keeps the slide from biting the hand.
        kit.cut_bar([0.0440, -0.1210], [0.0365, 0.0512], 0.0113, 0.0, FRAME);
        kit.cut_bar([-0.0700, -0.1200], [0.0335, 0.0370], 0.0100, 0.0, FRAME);
        for notch in 0..3 {
            let x = -0.0840 - 0.0115 * notch as f32;
            kit.cut_bar([x, x - 0.0050], [0.0331, 0.0352], 0.0104, 0.0, GROOVE);
        }
        kit.hull(
            &[(0.0400, 0.0360, 0.0510, 0.0112), (0.0500, 0.0400, 0.0508, 0.0100), (0.0580, 0.0435, 0.0490, 0.0070)]
                .map(|(x, low, high, half)| [(-half, low), (-half, high), (half, high), (half, low)].map(|(z, y)| vec3(x, y, z)).to_vec()),
            FRAME,
        );
        kit.grip();
        // The guard, the trigger in it, and the levers above the thumb.
        let guard = [(-0.0100, 0.0095), (-0.0185, 0.0052), (-0.0320, 0.0030), (-0.0470, 0.0032), (-0.0570, 0.0068), (-0.0622, 0.0150), (-0.0640, 0.0260), (-0.0650, 0.0380)];
        for side in [-0.0024, 0.0024] {
            kit.tube(&guard.map(|(x, y)| vec3(x, y, side)), &[0.0034], 8, FRAME);
        }
        kit.tube(&[vec3(-0.0330, 0.0380, 0.0), vec3(-0.0362, 0.0280, 0.0), vec3(-0.0362, 0.0190, 0.0), vec3(-0.0325, 0.0115, 0.0)], &[0.0042, 0.0036, 0.0032, 0.0022], 8, SLIDE);
        kit.beam(vec3(-0.0010, 0.0455, -0.0122), vec3(-0.0260, 0.0462, -0.0122), 0.0030, 0.0044, SLIDE);
        kit.tube(&[vec3(-0.0180, 0.0240, -0.0135), vec3(-0.0180, 0.0240, -0.0155), vec3(-0.0180, 0.0240, -0.0157)], &[0.0042, 0.0040, 0.0002], 10, SLIDE);
        for x in [-0.0480, -0.0060, 0.0260] {
            for side in [-1.0, 1.0] {
                kit.tube(&[vec3(x, 0.0420, side * 0.0110), vec3(x, 0.0420, side * 0.0117), vec3(x, 0.0420, side * 0.0118)], &[0.0018, 0.0018, 0.0001], 8, SLIDE);
            }
        }
    });
}

impl Kit<'_> {
    /// A small block across the slide, with its middle at `z`.
    fn sight(&mut self, xs: [f32; 2], ys: [f32; 2], z: f32, half: f32, paint: Paint) {
        self.hull(&xs.map(|x| [(-half, ys[0]), (-half, ys[1]), (half, ys[1]), (half, ys[0])].map(|(aside, y)| vec3(x, y, z + aside)).to_vec()), paint);
    }
}

/// How far a baton reaches past the thumb, and how far below the fist.
pub const BATON: [f32; 2] = [0.50, 0.070];

/// A baton of black rubber in the right fist, `frame` as above.
pub fn baton(mesh: &mut Mesh, frame: Mat4) {
    put(mesh, frame, |kit| {
        let [high, low] = [BATON[0], -BATON[1]];
        // The grip has ribs, and a ring above that keeps the hand on it.
        let mut handle = vec![(0.0005, low - 0.0060), (0.0090, low - 0.0050), (0.0150, low), (0.0162, low + 0.0050), (0.0150, low + 0.0100)];
        for rib in 0..11 {
            let y = low + 0.0125 + 0.0105 * rib as f32;
            handle.extend([(0.0136, y), (0.0148, y + 0.0022), (0.0148, y + 0.0062), (0.0136, y + 0.0084)]);
        }
        let top = low + 0.0125 + 0.0105 * 11.0;
        handle.extend([(0.0140, top), (0.0200, top + 0.0030), (0.0208, top + 0.0075), (0.0196, top + 0.0120), (0.0150, top + 0.0150)]);
        kit.lathe(Vec3::ZERO, &handle, 16, RUBBER);
        let shaft = [(0.0150, top + 0.0150), (0.0156, top + 0.0250), (0.0158, 0.28), (0.0160, high - 0.0200), (0.0152, high - 0.0080), (0.0122, high - 0.0022), (0.0070, high), (0.0005, high + 0.0008)];
        kit.lathe(Vec3::ZERO, &shaft, 16, plain([20, 20, 22], 96));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How large what somebody holds is, in the frame of the fist.
    fn drawn(draw: impl Fn(&mut Mesh, Mat4)) -> (Vec3, Vec3, usize) {
        let mut mesh = Mesh::default();
        // Wherever the fist is, it lies the same in it.
        let frame = Mat4::from_rotation_translation(glam::Quat::from_rotation_y(0.7) * glam::Quat::from_rotation_x(-1.1), vec3(3.0, 1.2, -8.0));
        draw(&mut mesh, frame);
        let back = frame.inverse();
        let places = mesh.corners.iter().map(|it| back.transform_point3(Vec3::from(it.position)));
        let (low, high) = places.fold((Vec3::MAX, Vec3::MIN), |(low, high), it| (low.min(it), high.max(it)));
        (low, high, mesh.triangles())
    }

    #[test]
    fn a_pistol_is_as_large_as_one_and_its_muzzle_is_its_end() {
        let (low, high, many) = drawn(pistol);
        let size = high - low;
        assert!((0.18..0.21).contains(&size.x) && (0.13..0.155).contains(&size.y) && (0.024..0.036).contains(&size.z), "{size}");
        assert!((low.x - MUZZLE.x).abs() < 0.001 && many < 3_000, "{low}, {many} triangles");
    }

    #[test]
    fn a_baton_reaches_far_past_the_thumb() {
        let (low, high, many) = drawn(baton);
        assert!((high.y - BATON[0]).abs() < 0.002 && (low.y + BATON[1]).abs() < 0.008 && many < 3_000, "{low} to {high}, {many} triangles");
    }
}
