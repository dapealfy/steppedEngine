//! Balinese masks for the sign at the airport: the barong, the island's guardian, and
//! the garuda, the eagle that Vishnu rides. Both are reliefs that look towards
//! the street, which is -z, after carved and gilded masks: faces sculpted as
//! surfaces, eyes as caps of balls, and plates, leaves and scrolls of gold.

use crate::mesh::{Kit, Paint, look};
use glam::{Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

const GILT: Paint = Paint::new(look::PAINT, [196, 140, 38]).with([215, 0, 0]);
const MIRROR: Paint = Paint::new(look::PAINT, [232, 238, 242]).with([250, 0, 0]);
const BLACK: Paint = Paint::new(look::PAINT, [18, 15, 14]).with([170, 0, 0]);
const TEETH: Paint = Paint::new(look::PAINT, [240, 236, 224]).with([140, 0, 0]);
const CREAM: Paint = Paint::new(look::PAINT, [238, 226, 196]).with([170, 0, 0]);
const RED: Paint = Paint::new(look::PAINT, [182, 30, 20]).with([160, 0, 0]);
const GREEN: Paint = Paint::new(look::PAINT, [26, 112, 74]).with([150, 0, 0]);
const YELLOW: Paint = Paint::new(look::PAINT, [240, 196, 56]).with([120, 0, 0]);

/// A flat band along a line in the plane of a relief, as wide at each place as
/// `widths` says, and solid from its face at `z[0]` back by `z[1]`. The first
/// paint is for its face, the second for its back and its edges.
pub(crate) fn ribbon(k: &mut Kit<'_>, line: &[Vec2], widths: &[f32], z: [f32; 2], paints: [Paint; 2]) {
    let count = line.len();
    let across: Vec<Vec2> = (0..count)
        .map(|i| {
            let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(count - 1)]);
            (b - a).normalize_or(Vec2::X).perp()
        })
        .collect();
    let width = |i: usize| widths[i.min(widths.len() - 1)];
    let edge = |i: usize, side: f32, depth: f32| {
        let p = line[i] + across[i] * side * 0.5 * width(i);
        vec3(p.x, p.y, z[0] + depth)
    };
    for i in 0..count - 1 {
        let j = i + 1;
        let [face, back] = [0., z[1]].map(|depth| [edge(i, 1., depth), edge(i, -1., depth), edge(j, -1., depth), edge(j, 1., depth)]);
        k.face(face, Vec3::NEG_Z, 0.95, paints[0]);
        k.face(back, Vec3::Z, 0.8, paints[1]);
        for side in [-1., 1.] {
            let out = (across[i] + across[j]) * side;
            let open = if out.y < -0.5 { 0.55 } else { 0.9 };
            let rim = [edge(i, side, 0.), edge(j, side, 0.), edge(j, side, z[1]), edge(i, side, z[1])];
            k.face(rim, out.extend(0.), open, paints[1]);
        }
    }
}

/// A flat round or oval piece in the plane of a relief, made solid like a ribbon.
pub(crate) fn disc(k: &mut Kit<'_>, centre: Vec2, radii: Vec2, z: [f32; 2], paints: [Paint; 2]) {
    let sides = k.round(24);
    let rim: Vec<Vec2> = (0..sides)
        .map(|i| centre + Vec2::from_angle(i as f32 / sides as f32 * TAU) * radii)
        .collect();
    let ring = |depth: f32| -> Vec<Vec3> { rim.iter().map(|p| p.extend(z[0] + depth)).collect() };
    let (face, back) = (ring(0.), ring(z[1]));
    k.fan(&face, Vec3::NEG_Z, 0.95, paints[0]);
    k.fan(&back, Vec3::Z, 0.8, paints[1]);
    for i in 0..sides {
        let j = (i + 1) % sides;
        let out = rim[i] + rim[j] - centre * 2.;
        k.face([face[i], face[j], back[j], back[i]], out.extend(0.), 0.85, paints[1]);
    }
}

/// A ball, turned on a lathe.
pub(crate) fn ball(k: &mut Kit<'_>, centre: Vec3, radius: f32, paint: Paint) {
    let profile: Vec<(f32, f32)> = (0..=8)
        .map(|i| {
            let angle = i as f32 / 8. * PI;
            (radius * angle.sin(), radius * (1. - angle.cos()))
        })
        .collect();
    let sides = k.round(16);
    k.lathe(centre - Vec3::Y * radius, &profile, sides, paint);
}

/// A gilt leaf, as the carvers draw it: it grows from `base` along `way`,
/// `size[0]` long and `size[1]` wide, and curls over by `size[2]` radians
/// towards its tip, anticlockwise where that is positive.
pub(crate) fn leaf(k: &mut Kit<'_>, base: Vec2, way: Vec2, size: [f32; 3], z: [f32; 2], paint: Paint) {
    let [long, wide, curl] = size;
    let mut line = vec![base];
    let mut way = way.normalize_or(Vec2::Y);
    for i in 1..=10 {
        let t = i as f32 / 10.;
        way = Vec2::from_angle(curl * 2. * t / 10.).rotate(way);
        line.push(line[i - 1] + way * long / 10.);
    }
    let widths: Vec<f32> = (0..=10)
        .map(|i| {
            let t = i as f32 / 10.;
            wide * (0.55 + 0.75 * (t * PI).sin()).min(1.) * (1. - t * t * t).max(0.06)
        })
        .collect();
    ribbon(k, &line, &widths, z, [paint, paint.shaded(0.72)]);
}

/// How strongly a place lies under a soft round bump.
fn bump(p: Vec2, centre: Vec2, reach: Vec2) -> f32 {
    (-((p - centre) / reach).length_squared()).exp()
}

/// How far from `from` along `way` the edge of a rounded rectangle lies, given
/// by its centre and its half size.
fn edge(from: Vec2, way: Vec2, [centre, half]: [Vec2; 2]) -> f32 {
    let inside = |r: f32| {
        let q = (from + way * r - centre) / half;
        q.x.powi(4) + q.y.powi(4) < 1.
    };
    let (mut low, mut high) = (0., 4. * half.max_element());
    for _ in 0..22 {
        let middle = 0.5 * (low + high);
        if inside(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    low
}

/// A face carved in relief: the ring between an inner outline and an outer one,
/// both rounded rectangles (an inner one of no size is a point), raised towards
/// the street as far as `depth` says for a place and for how far it lies from
/// the inner outline towards the outer one, from 0 to 1.
fn relief(k: &mut Kit<'_>, inner: [Vec2; 2], outer: [Vec2; 2], depth: &dyn Fn(Vec2, f32) -> f32, paint: Paint) {
    let around = k.round(48);
    let rings = if k.near() { 16 } else { 8 };
    k.surface(
        [around, rings],
        vec2(TAU, 1.),
        &|u, v| {
            let way = Vec2::from_angle(u * TAU);
            let from = if inner[1] == Vec2::ZERO {
                inner[0]
            } else {
                inner[0] + way * edge(inner[0], way, inner)
            };
            let p = from.lerp(inner[0] + way * edge(inner[0], way, outer), v);
            p.extend(depth(p, v))
        },
        &|_| Vec3::NEG_Z,
        0.9,
        paint,
    );
}

/// A cap of a ball that looks towards the street, reaching `angle` radians
/// around from its middle.
fn cap(k: &mut Kit<'_>, centre: Vec3, radius: f32, angle: f32, paint: Paint) {
    let around = k.round(20);
    k.surface(
        [around, 6],
        Vec2::ONE,
        &|u, v| {
            let (tilt, round) = (v * angle, Vec2::from_angle(u * TAU));
            centre + (round * tilt.sin()).extend(-tilt.cos()) * radius
        },
        &|place| place - centre,
        0.95,
        paint,
    );
}

/// A ring of round bar in the plane of a relief.
fn hoop(k: &mut Kit<'_>, centre: Vec3, radius: f32, thick: f32, paint: Paint) {
    let count = k.round(24);
    let line: Vec<Vec3> = (0..=count)
        .map(|i| centre + (Vec2::from_angle(i as f32 / count as f32 * TAU) * radius).extend(0.))
        .collect();
    let sides = k.sides(8);
    k.tube(&line, &[thick], sides, paint);
}

/// A round bar along a smooth line through `points`, as thick as `radii` says
/// at each of them.
fn bend(k: &mut Kit<'_>, points: &[Vec3], radii: &[f32], paint: Paint) {
    let mut line = Vec::new();
    let mut thick = Vec::new();
    for i in 0..points.len() - 1 {
        let (a, b, c, d) = (
            points[i.saturating_sub(1)],
            points[i],
            points[i + 1],
            points[(i + 2).min(points.len() - 1)],
        );
        for j in 0..6 {
            let t = j as f32 / 6.;
            line.push(b + (c - a + (a * 2. - b * 5. + c * 4. - d + (b * 3. - c * 3. + d - a) * t) * t) * (0.5 * t));
            thick.push(radii[i] + (radii[i + 1] - radii[i]) * t);
        }
    }
    line.push(points[points.len() - 1]);
    thick.push(radii[radii.len() - 1]);
    let sides = k.sides(10);
    k.tube(&line, &thick, sides, paint);
}

/// A scroll of gilt: a round bar that winds inwards around `centre`, starting at
/// `start` radians, `turns` times, anticlockwise where that is positive.
fn scroll(k: &mut Kit<'_>, centre: Vec3, radius: f32, start: f32, turns: f32, thick: f32, paint: Paint) {
    let steps = (turns.abs() * 18.).ceil() as usize;
    let line: Vec<Vec3> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let reach = Vec2::from_angle(start + t * turns * TAU) * radius * (1. - 0.78 * t);
            centre + reach.extend(-0.04 * t)
        })
        .collect();
    let radii: Vec<f32> = (0..=steps).map(|i| thick * (1. - 0.55 * i as f32 / steps as f32)).collect();
    let sides = k.sides(8);
    k.tube(&line, &radii, sides, paint);
}

/// A plate in the shape of an outline that can be seen whole from `middle`,
/// made solid: its face lies where `z` says, and it is `depth` thick.
fn plate(k: &mut Kit<'_>, outline: &[Vec2], middle: Vec2, z: &dyn Fn(Vec2) -> f32, depth: f32, paints: [Paint; 2]) {
    let at = |p: Vec2, back: f32| p.extend(z(p) + back);
    for i in 0..outline.len() {
        let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
        k.tri([at(middle, 0.), at(a, 0.), at(b, 0.)], Vec3::NEG_Z, 0.95, paints[0]);
        k.tri([at(middle, depth), at(a, depth), at(b, depth)], Vec3::Z, 0.8, paints[1]);
        let out = (a + b) * 0.5 - middle;
        k.face([at(a, 0.), at(b, 0.), at(b, depth), at(a, depth)], out.extend(0.), 0.85, paints[1]);
    }
}

/// A square standing on one corner, flat in the plane of a relief.
fn diamond(k: &mut Kit<'_>, centre: Vec2, size: f32, z: f32, paint: Paint) {
    let at = |x: f32, y: f32| vec3(centre.x + x, centre.y + y, z);
    k.face([at(0., -size), at(size, 0.), at(0., size), at(-size, 0.)], Vec3::NEG_Z, 0.95, paint);
}

/// A flower of pointed petals around a round heart.
fn blossom(k: &mut Kit<'_>, centre: Vec3, radius: f32, petals: usize, paints: [Paint; 2]) {
    for i in 0..petals {
        let way = Vec2::from_angle(i as f32 * TAU / petals as f32 + 0.4);
        let z = [centre.z + 0.003 * i as f32, 0.03];
        leaf(k, centre.truncate() + way * 0.1 * radius, way, [radius, 0.8 * radius, 0.5], z, paints[0]);
    }
    ball(k, centre - Vec3::Z * 0.02, 0.2 * radius, paints[1]);
}

/// Locks of hair that hang from a line between two places: `count` of them,
/// each as long as `long` says for its share of the way. Each tapers to a point
/// and waves a little as it falls, and those at the sides spread outwards.
/// Every fourth is of the second paint.
fn locks(k: &mut Kit<'_>, from: [Vec3; 2], count: usize, long: &dyn Fn(f32) -> f32, paints: [Paint; 2]) {
    let wide = from[0].distance(from[1]) / count as f32 * 1.5;
    let rows = if k.near() { 8 } else { 4 };
    for i in 0..count {
        let share = (i as f32 + 0.5) / count as f32;
        let top = from[0].lerp(from[1], share);
        let length = long(share);
        let spread = (share - 0.5) * 0.4 * length;
        let lift = 0.012 * (i % 3) as f32;
        let phase = i as f32 * 2.3;
        k.surface(
            [2, rows],
            vec2(wide, length),
            &|u, v| {
                let x = (u - 0.5) * wide * (1. - 0.85 * v) + spread * v + 0.05 * (phase + v * 7.).sin() * v;
                top + vec3(x, -v * length, -lift - 0.05 * (1. - v))
            },
            &|_| Vec3::NEG_Z,
            0.8,
            if i % 4 == 2 { paints[1] } else { paints[0] },
        );
    }
}

/// A round staring eye at a place on a face: a ball of cream sunk into it, with
/// an iris and a big black pupil, and a rim of gold around it.
fn eye(k: &mut Kit<'_>, on: Vec3, radius: f32, iris: Paint) {
    let centre = on + Vec3::Z * 0.25 * radius;
    let reach: f32 = 1.25;
    cap(k, centre, radius, reach, CREAM);
    cap(k, centre, radius * 1.015, 0.82, iris);
    cap(k, centre, radius * 1.03, 0.52, BLACK);
    hoop(k, centre - Vec3::Z * radius * reach.cos(), radius * reach.sin() + 0.02, 0.18 * radius, GILT);
}

/// The barong, after the masks of the Barong Ket: a red face with an open mouth
/// of square teeth and fangs, round staring eyes under heavy gilt brows, a crown
/// band of mirrors, and on both sides great wings of gilt around red ears,
/// curling into scrolls, with red flowers, a white mane and a black beard.
pub(crate) fn barong(k: &mut Kit<'_>) {
    let throat = Paint::new(look::PAINT, [40, 8, 6]);
    let orange = Paint::new(look::PAINT, [212, 112, 34]).with([170, 0, 0]);
    let hair = Paint::new(look::CLOTH, [32, 26, 22]);
    let mane = Paint::new(look::CLOTH, [222, 214, 196]);
    let face = [vec2(0., -0.07), vec2(0.95, 0.93)];
    let mouth = [vec2(0., -0.54), vec2(0.64, 0.24)];
    let depth = |p: Vec2, out: f32| {
        let q = (p - face[0]) / face[1];
        let slab = (1. - q.x.powi(4) - q.y.powi(4)).max(0.).powf(0.3);
        let mut z = -0.36 * slab;
        for side in [-1., 1.] {
            z -= 0.08 * bump(p, vec2(side * 0.42, 0.64), vec2(0.34, 0.12));
            z += 0.05 * bump(p, vec2(side * 0.42, 0.34), vec2(0.27, 0.22));
            z -= 0.1 * bump(p, vec2(side * 0.14, -0.05), vec2(0.11, 0.08));
            z -= 0.06 * bump(p, vec2(side * 0.8, -0.42), vec2(0.2, 0.4));
        }
        z -= 0.14 * bump(p, vec2(0., 0.1), vec2(0.13, 0.22));
        // The lips stand out around the mouth.
        z - 0.07 * (-(out / 0.09).powi(2)).exp() * slab
    };
    let on = |x: f32, y: f32, lift: f32| vec3(x, y, depth(vec2(x, y), 1.) - lift);
    relief(k, mouth, face, &depth, RED);

    // Inside the open mouth: dark walls down to a dark back.
    let count = k.round(40);
    let rim: Vec<Vec2> = (0..count)
        .map(|i| {
            let way = Vec2::from_angle(i as f32 / count as f32 * TAU);
            mouth[0] + way * edge(mouth[0], way, mouth)
        })
        .collect();
    let back: Vec<Vec3> = rim.iter().map(|p| p.extend(-0.08)).collect();
    k.fan(&back, Vec3::NEG_Z, 0.3, throat);
    for i in 0..count {
        let j = (i + 1) % count;
        let inward = mouth[0] * 2. - rim[i] - rim[j];
        k.face(
            [rim[i].extend(depth(rim[i], 0.)), rim[j].extend(depth(rim[j], 0.)), back[j], back[i]],
            inward.extend(0.),
            0.4,
            throat,
        );
    }
    // Square teeth above and below, and a fang at each corner.
    let lip = |x: f32, y: f32| depth(vec2(x, y), 0.) + 0.03;
    if k.sees(0.1) {
        for i in 0..8 {
            let x = -0.53 + i as f32 * 0.151;
            k.post(vec3(x, -0.45, lip(x, -0.3)), vec3(0.13, 0.15, 0.08), TEETH);
        }
        for i in 0..7 {
            let x = -0.45 + i as f32 * 0.15;
            k.post(vec3(x, -0.785, lip(x, -0.78)), vec3(0.13, 0.12, 0.08), TEETH);
        }
    }
    for side in [-1., 1.] {
        let z = lip(side * 0.5, -0.32);
        let fang = [vec3(side * 0.5, -0.3, z), vec3(side * 0.57, -0.52, z - 0.06), vec3(side * 0.53, -0.74, z - 0.03)];
        bend(k, &fang, &[0.07, 0.055, 0.01], TEETH);
    }

    // The eyes, with heavy brows of gilt that curl at their outer ends, black
    // nostrils, and gilt curls on the cheeks.
    for side in [-1., 1.] {
        eye(k, on(side * 0.42, 0.34, 0.), 0.24, orange);
        let brow: Vec<Vec3> = (0..=4)
            .map(|i| {
                let t = i as f32 / 4.;
                on(side * (0.12 + 0.72 * t), 0.6 + 0.14 * (t * PI).sin() - 0.2 * t * t, 0.03)
            })
            .collect();
        bend(k, &brow, &[0.05, 0.08, 0.08, 0.07, 0.05], GILT);
        scroll(k, on(side * 0.8, 0.3, 0.04), 0.1, PI * 0.5, -side * 1.2, 0.035, GILT);
        ball(k, on(side * 0.13, -0.1, -0.01), 0.045, BLACK);
        scroll(k, on(side * 0.8, -0.18, 0.03), 0.14, if side > 0. { 0. } else { PI }, side * 1.3, 0.035, GILT);
    }
    // A band of gilt over the brow, with a jewel in the middle.
    let band: Vec<Vec3> = (0..=6)
        .map(|i| {
            let x = -0.88 + i as f32 * 0.88 / 3.;
            on(x, 0.8 + 0.06 * (1. - (x / 0.88).powi(2)), 0.03)
        })
        .collect();
    bend(k, &band, &[0.05; 7], GILT);
    let brow = depth(vec2(0., 0.6), 1.);
    leaf(k, vec2(0., 0.48), Vec2::Y, [0.34, 0.26, 0.], [brow - 0.03, 0.05], GILT);
    disc(k, vec2(0., 0.6), Vec2::splat(0.055), [brow - 0.07, 0.02], [RED, RED]);

    // The crown: a band of gilt with a row of mirrors, small leaves along its
    // top, and a tall one in the middle.
    let crown = |x: f32| 0.98 + 0.1 * (1. - (x / 1.05).powi(2));
    let line: Vec<Vec2> = (0..=14).map(|i| vec2(-1.05 + i as f32 * 0.15, crown(-1.05 + i as f32 * 0.15))).collect();
    ribbon(k, &line, &[0.26], [-0.1, 0.14], [GILT, GILT.shaded(0.7)]);
    if k.sees(0.1) {
        for i in 0..9 {
            let x = -0.8 + i as f32 * 0.2;
            diamond(k, vec2(x, crown(x)), 0.075, -0.104, MIRROR);
        }
    }
    for i in 0..7 {
        let x = -0.9 + i as f32 * 0.3;
        leaf(k, vec2(x, crown(x) + 0.1), vec2(0.3 * x, 1.), [0.36, 0.22, 0.], [-0.06, 0.05], GILT);
    }
    leaf(k, vec2(0., crown(0.) + 0.08), Vec2::Y, [0.8, 0.4, 0.], [-0.08, 0.06], GILT);
    leaf(k, vec2(0., crown(0.) + 0.2), Vec2::Y, [0.5, 0.16, 0.], [-0.09, 0.01], RED);

    // On both sides a great wing of gilt around the ear, curling into scrolls at
    // its top and set with mirrors, with a red ear, a red flower, and a white
    // mane hanging behind it.
    let hibiscus = Paint::new(look::PAINT, [206, 26, 40]).with([120, 0, 0]);
    for side in [-1., 1.] {
        let outline: Vec<Vec2> = [
            (0.82, 0.95),
            (1.05, 1.32),
            (1.4, 1.55),
            (1.82, 1.5),
            (2.12, 1.2),
            (2.24, 0.74),
            (2.2, 0.24),
            (2.03, -0.22),
            (1.72, -0.58),
            (1.3, -0.8),
            (0.92, -0.86),
            (0.86, 0.06),
        ]
        .iter()
        .map(|&(x, y)| vec2(side * x, y))
        .collect();
        let lean = |p: Vec2| 0.03 + 0.26 * (p.x.abs() - 0.85).max(0.);
        let middle = vec2(side * 1.48, 0.35);
        plate(k, &outline, middle, &lean, 0.09, [GILT, GILT.shaded(0.7)]);
        let wing = |x: f32, y: f32, lift: f32| vec3(side * x, y, lean(vec2(side * x, y)) - lift);
        // A red field inside the gilt, and small leaves like flames along its edge.
        let inside: Vec<Vec2> = outline.iter().map(|p| middle.lerp(*p, 0.62)).collect();
        plate(k, &inside, middle, &|p| lean(p) - 0.02, 0.02, [RED, RED]);
        if k.sees(0.2) {
            for pair in outline[..8].windows(2) {
                for t in [0.25, 0.75] {
                    let at = pair[0].lerp(pair[1], t);
                    let out = (at - middle).normalize_or(Vec2::Y);
                    leaf(k, at - out * 0.06, out, [0.3, 0.17, side * 0.9], [lean(at) - 0.01, 0.05], GILT);
                }
            }
        }
        scroll(k, wing(1.74, 1.12, 0.06), 0.34, if side > 0. { PI } else { 0. }, -side * 1.6, 0.07, GILT);
        scroll(k, wing(1.12, 1.22, 0.05), 0.2, if side > 0. { 0. } else { PI }, side * 1.4, 0.05, GILT);
        scroll(k, wing(1.86, -0.12, 0.05), 0.24, PI * 0.5, side * 1.5, 0.055, GILT);
        if k.sees(0.1) {
            for i in 0..9 {
                let angle = (-0.55 + i as f32 * 0.1375) * PI;
                let at = vec2(1.48, 0.35) + Vec2::from_angle(angle) * vec2(0.6, 0.72);
                let place = wing(at.x, at.y, 0.03);
                disc(k, place.truncate(), Vec2::splat(0.055), [place.z, 0.02], [MIRROR, GILT]);
            }
        }
        let way = vec2(side * 0.75, 0.66);
        let ear = lean(vec2(1.2, 0.)) - 0.07;
        leaf(k, vec2(side * 0.9, 0.1), way, [0.92, 0.52, -side * 0.5], [ear, 0.05], GILT);
        leaf(k, vec2(side * 0.94, 0.15), way, [0.74, 0.36, -side * 0.5], [ear - 0.015, 0.02], RED);
        blossom(k, wing(1.02, 0.98, 0.12), 0.2, 5, [hibiscus, YELLOW]);
        locks(
            k,
            [vec3(side * 1.3, -0.52, 0.3), vec3(side * 2.15, -0.15, 0.42)],
            10,
            &|u| 1.5 + 0.35 * (u * 11.).sin().abs(),
            [mane, mane.shaded(0.86)],
        );
    }

    // A long black beard below the jaw, with a few white locks in it.
    locks(
        k,
        [vec3(-0.72, -0.93, -0.2), vec3(0.72, -0.93, -0.2)],
        15,
        &|u| 1.1 + 0.35 * (1. - (2. * u - 1.).powi(2)) + 0.12 * (u * 23.).sin(),
        [hair, mane],
    );
}

/// The garuda, after Balinese masks: a green face with red-rimmed eyes, a great
/// hooked beak of gold with a red tongue hanging from it, a tall crown with red
/// horns, white flowers at its ears, and wings of gilt feathers banded with
/// green and red, spread wide to both sides.
pub(crate) fn garuda(k: &mut Kit<'_>) {
    let skin = Paint::new(look::PAINT, [22, 80, 58]).with([150, 0, 0]);
    let beak = Paint::new(look::PAINT, [226, 156, 44]).with([210, 0, 0]);
    let tongue = Paint::new(look::PAINT, [204, 52, 66]).with([140, 0, 0]);
    let white = Paint::new(look::PAINT, [246, 242, 232]).with([120, 0, 0]);

    // The wings: from each shoulder an arm of gilt bows up and out, and rows of
    // feathers hang from it, longest towards its tip, each gilt with a band of
    // colour along it. The shortest rows lie in front.
    for side in [-1., 1.] {
        let (shoulder, tip) = (vec2(side * 0.52, -0.05), vec2(side * 1.95, 2.05));
        let arm = |u: f32| shoulder.lerp(tip, u) + vec2(-side * 0.18, 0.3) * (u * PI).sin();
        let along = |u: f32| (arm((u + 0.01).min(1.)) - arm((u - 0.01).max(0.))).normalize_or(Vec2::Y);
        for (count, reach, wide, z, inlay) in [(12, 1.15, 0.3, 0.42, GREEN), (10, 0.68, 0.27, 0.32, RED), (7, 0.38, 0.24, 0.22, GREEN)] {
            for i in 0..count {
                let u = 0.12 + 0.88 * i as f32 / (count - 1) as f32;
                let way = Vec2::from_angle(-side * (100. - 62. * u).to_radians()).rotate(along(u));
                let size = [reach * (0.55 + 1.5 * u * u), wide, side * 0.35];
                let z = z + 0.006 * i as f32;
                leaf(k, arm(u), way, size, [z, 0.05], GILT);
                if k.sees(0.25) {
                    let inner = [0.7 * size[0], 0.34 * wide, size[2]];
                    leaf(k, arm(u) + way * 0.15 * size[0], way, inner, [z - 0.008, 0.008], inlay);
                }
            }
        }
        let bone: Vec<Vec3> = (0..=6).map(|i| arm(i as f32 / 6.).extend(0.16)).collect();
        bend(k, &bone, &[0.09, 0.08, 0.08, 0.07, 0.06, 0.05, 0.03], GILT);
    }

    // The face, sculpted: brows, sunken eyes and cheeks.
    let face = [vec2(0., 0.02), vec2(0.6, 0.7)];
    let depth = |p: Vec2, _: f32| {
        let q = (p - face[0]) / face[1];
        let slab = (1. - q.x.powi(4) - q.y.powi(4)).max(0.).powf(0.3);
        let mut z = -0.3 * slab;
        for side in [-1., 1.] {
            z -= 0.07 * bump(p, vec2(side * 0.28, 0.44), vec2(0.24, 0.1));
            z += 0.04 * bump(p, vec2(side * 0.28, 0.2), vec2(0.2, 0.18));
            z -= 0.05 * bump(p, vec2(side * 0.45, -0.3), vec2(0.16, 0.3));
        }
        z
    };
    let on = |x: f32, y: f32, lift: f32| vec3(x, y, depth(vec2(x, y), 1.) - lift);
    relief(k, [vec2(0., -0.1), Vec2::ZERO], face, &depth, skin);

    for side in [-1., 1.] {
        eye(k, on(side * 0.28, 0.2, 0.), 0.19, RED);
        let brow: Vec<Vec3> = (0..=4)
            .map(|i| {
                let t = i as f32 / 4.;
                on(side * (0.06 + 0.5 * t), 0.42 + 0.12 * (t * PI).sin() - 0.1 * t * t, 0.03)
            })
            .collect();
        bend(k, &brow, &[0.04, 0.065, 0.065, 0.055, 0.04], GILT);
        // Red horns stand up beside the crown, and white flowers sit at the ears.
        let horn = [vec3(side * 0.3, 0.86, -0.12), vec3(side * 0.5, 1.28, -0.08), vec3(side * 0.66, 1.62, -0.02)];
        bend(k, &horn, &[0.07, 0.05, 0.01], RED);
        blossom(k, vec3(side * 0.68, 0.42, -0.06), 0.2, 5, [white, YELLOW]);
    }

    // The beak: a great hook of gold over a smaller lower one, a red tongue
    // hanging out between them, and a white fang at each side.
    bend(
        k,
        &[on(0., 0.36, 0.), vec3(0., 0.1, -0.5), vec3(0., -0.22, -0.68), vec3(0., -0.5, -0.62), vec3(0., -0.62, -0.42)],
        &[0.13, 0.18, 0.15, 0.08, 0.015],
        beak,
    );
    bend(k, &[vec3(0., -0.3, -0.36), vec3(0., -0.46, -0.46), vec3(0., -0.52, -0.38)], &[0.1, 0.07, 0.01], beak);
    bend(
        k,
        &[vec3(0., -0.42, -0.42), vec3(0.03, -0.72, -0.5), vec3(-0.02, -0.96, -0.46), vec3(-0.08, -1.08, -0.38)],
        &[0.07, 0.065, 0.05, 0.015],
        tongue,
    );
    for side in [-1., 1.] {
        let fang = [vec3(side * 0.15, -0.32, -0.38), vec3(side * 0.19, -0.48, -0.42), vec3(side * 0.17, -0.6, -0.4)];
        bend(k, &fang, &[0.04, 0.03, 0.006], TEETH);
    }

    // A tall crown of gilt: a band set with mirrors, a pointed middle leaf with
    // a red one inside it, and curling leaves at its sides.
    let band: Vec<Vec2> = (0..=8)
        .map(|i| {
            let x = -0.62 + i as f32 * 0.155;
            vec2(x, 0.74 + 0.06 * (1. - (x / 0.62).powi(2)))
        })
        .collect();
    ribbon(k, &band, &[0.22], [-0.14, 0.12], [GILT, GILT.shaded(0.7)]);
    if k.sees(0.1) {
        for p in band.iter().skip(1).step_by(2) {
            diamond(k, *p, 0.06, -0.144, MIRROR);
        }
    }
    leaf(k, vec2(0., 0.8), Vec2::Y, [1.2, 0.62, 0.], [-0.1, 0.08], GILT);
    leaf(k, vec2(0., 0.95), Vec2::Y, [0.8, 0.26, 0.], [-0.115, 0.01], RED);
    for side in [-1., 1.] {
        leaf(k, vec2(side * 0.3, 0.82), vec2(side * 0.5, 1.), [0.85, 0.42, -side * 1.2], [-0.08, 0.07], GILT);
        leaf(k, vec2(side * 0.55, 0.7), vec2(side, 0.6), [0.7, 0.36, -side * 1.6], [-0.06, 0.07], GILT);
        leaf(k, vec2(side * 0.34, 0.9), vec2(side * 0.5, 1.), [0.55, 0.16, -side * 1.2], [-0.09, 0.01], GREEN);
    }

    // A collar of gilt below the face, over a red breast.
    let collar: Vec<Vec2> = (0..=10)
        .map(|i| {
            let angle = PI * (1.15 + 0.07 * i as f32);
            vec2(0.72 * angle.cos(), -0.55 + 0.4 * angle.sin())
        })
        .collect();
    ribbon(k, &collar, &[0.2], [-0.1, 0.1], [GILT, GILT.shaded(0.7)]);
    disc(k, vec2(0., -1.05), vec2(0.55, 0.35), [0., 0.1], [RED, RED]);
}
