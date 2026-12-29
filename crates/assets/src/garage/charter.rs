//! The helicopter that flies tourists around the island, for whoever takes it. It has the model of
//! that of the police, without whatever only they need: nobody sits in it, its front doors open, and
//! whoever flies it has a stick between his knees and a lever at his left. What is written on it comes
//! from one drawing, which scripts/cars/langit.py makes.

use super::others::rod;
use super::police::{along, elang as elang_of_the_police, is_piece, print, whirls};
use super::recipes::{INSIDE, Other, Recipe, STEERING, beside, sheet};
use super::signs::Area;
use super::*;

const PICTURE: usize = 0;
const DOORS: [Home; 2] = [(Role::Door, 0), (Role::Door, 1)];
/// The lever that lifts it. It turns around its lower end, like the motor of a boat.
const LEVER: Home = (Role::Motor, 0);
/// The edges of a front door as scripts/cars/elang.py cuts them, each place as z and y, and how
/// round its corners are.
const DOOR: [(f32, f32); 7] = [(0.35, 0.68), (1.60, 0.72), (2.10, 0.98), (2.02, 1.12), (1.44, 1.93), (1.22, 2.03), (0.35, 2.045)];
const ROUND: f32 = 0.06;
/// Its skin and what lines it are so far apart, in metres.
const DEEP: f32 = 0.035;
/// Where whoever flies it sits, to its right, and where his stick and his lever begin.
const SEAT: f32 = -0.36;
const STICK: Vec3 = vec3(SEAT, 0.63, 0.98);
const HINGE: Vec3 = vec3(-0.085, 0.76, 0.40);
/// Where the lever ends while nobody pulls it.
const GRIP: Vec3 = vec3(-0.085, 0.985, 0.90);

/// A part of the drawing, in its pixels.
const fn area(left: f32, top: f32, right: f32, low: f32) -> Area {
    [left / 512.0, top / 512.0, right / 512.0, low / 512.0]
}

const NAME: Area = area(8.0, 8.0, 504.0, 88.0);
const TOURS: Area = area(8.0, 104.0, 504.0, 152.0);
const DANGER: Area = area(8.0, 168.0, 248.0, 200.0);
const STRIPES: Area = area(264.0, 168.0, 504.0, 200.0);
const WING: Area = area(16.0, 224.0, 272.0, 480.0);
/// The middles of its plain colours.
const WHITE: Vec2 = vec2(313.5 / 512.0, 440.0 / 512.0);
const INK: Vec2 = vec2(365.5 / 512.0, 440.0 / 512.0);
const GOLD: Vec2 = vec2(417.5 / 512.0, 440.0 / 512.0);

/// Paints everything beyond a line in these colours of the drawing, each as wide as this. Nothing but
/// what has no colour of its own yet gets any, and none after the last of them.
fn sweep(parts: &mut Parts, line: &[Vec2], bands: &[(f32, Option<Vec2>)]) {
    let ways: Vec<Vec2> = line.windows(2).map(|it| (it[0] - it[1]).perp().normalize()).collect();
    // As far from the first line everywhere.
    let moved = |far: f32| -> Vec<Vec2> {
        let place = |it: usize| {
            let (one, other) = (ways[it.saturating_sub(1)], ways[it.min(ways.len() - 1)]);
            let half = (one + other).normalize();
            line[it] + half * (far / half.dot(one))
        };
        (0..line.len()).map(place).collect()
    };
    for (_, faces) in &mut parts.0 {
        let paints = |it: &Face| it.look.stuff == stuff::PAINT && it.look.picture.is_none();
        let (paint, others): (Vec<Face>, Vec<Face>) = std::mem::take(faces).into_iter().partition(paints);
        *faces = others;
        let mut far = 0.0;
        let [before, mut rest] = along(paint, &moved(far));
        faces.extend(before);
        for &(wide, colour) in bands {
            far += wide;
            let [own, beyond] = if wide.is_finite() { along(rest, &moved(far)) } else { [rest, Vec::new()] };
            rest = beyond;
            faces.extend(own.into_iter().map(|face| colour.map_or(face, |uv| dyed(face, uv))));
        }
        faces.extend(rest);
    }
}

/// Paint that shows one colour of the drawing instead of that of the helicopter.
fn dyed(face: Face, uv: Vec2) -> Face {
    let look = Look { picture: Some(PICTURE), ..Look::new(stuff::PAINT, [255; 3], 255, 255) };
    Face { points: face.points.map(|it| Point { uv, ..it }), look }
}

/// An outline with round corners, whose places are close together.
fn rounded(corners: &[(f32, f32)], by: f32) -> Vec<Vec2> {
    let corners: Vec<Vec2> = corners.iter().map(|&it| it.into()).collect();
    let count = corners.len();
    let middle = corners.iter().sum::<Vec2>() / count as f32;
    let inner: Vec<Vec2> = corners.iter().map(|&it| middle + (it - middle) * (1.0 - 1.25 * by / (it - middle).length())).collect();
    let out = |one: Vec2, other: Vec2| {
        let way = (other - one).perp().normalize();
        if way.dot(one - middle) < 0.0 { -way } else { way }
    };
    let mut edge: Vec<Vec2> = Vec::new();
    for index in 0..count {
        let [before, here, after] = [inner[(index + count - 1) % count], inner[index], inner[(index + 1) % count]];
        let (from, to) = (out(before, here), out(here, after));
        let bends = from.angle_to(to);
        let steps = (bends.abs() / 0.30).ceil().max(1.0) as usize;
        let round = (0..=steps).map(|step| here + by * Vec2::from_angle(bends * step as f32 / steps as f32).rotate(from));
        for place in round {
            // A long edge follows the skin, which is round.
            if let Some(&last) = edge.last() {
                let pieces = (last.distance(place) / 0.07).ceil().max(1.0) as usize;
                edge.extend((1..pieces).map(|it| last.lerp(place, it as f32 / pieces as f32)));
            }
            edge.push(place);
        }
    }
    let (first, last) = (edge[0], edge[edge.len() - 1]);
    let pieces = (last.distance(first) / 0.07).ceil().max(1.0) as usize;
    edge.extend((1..pieces).map(|it| last.lerp(first, it as f32 / pieces as f32)));
    edge
}

/// How far some faces are to one side, as far ahead and as high as this.
fn aside(faces: &[Face], side: f32, at: Vec2) -> Option<f32> {
    let hits = faces.iter().filter_map(|face| {
        let [a, b, c] = face.points.map(|it| it.at.zy());
        let area = (b - a).perp_dot(c - a);
        let shares = [(b - at).perp_dot(c - at) / area, (c - at).perp_dot(a - at) / area, (a - at).perp_dot(b - at) / area];
        let inside = area.abs() > 1e-9 && shares.iter().all(|&it| it >= -1e-3);
        inside.then(|| side * (0..3).map(|it| face.points[it].at.x * shares[it]).sum::<f32>())
    });
    hits.filter(|&it| it > 0.2).reduce(f32::max)
}

/// Closes the gap between the skin and what lines it, all around a door and around where that was.
fn rims(parts: &mut Parts) {
    let (seal, metal) = (Look::plain([15, 15, 17], 205), Look::plain([52, 54, 58], 170));
    let edge = rounded(&DOOR, ROUND);
    let middle = edge.iter().sum::<Vec2>() / edge.len() as f32;
    for (home, side) in DOORS.into_iter().zip([1.0, -1.0]) {
        // The door ends a little within the outline, and the skin around it as far beyond.
        for (home, within, look) in [(home, 0.006, metal), (BODY, -0.004, seal)] {
            let place = |at: Vec2| at + (middle - at).normalize() * within;
            let own = std::mem::take(parts.of(home));
            // Where there is no skin right there, it is as far out as beside that.
            let mut far: Vec<Option<f32>> = edge.iter().map(|&it| [0.0, 0.008, 0.016].iter().find_map(|more| aside(&own, side, it + (middle - it).normalize() * (within + more * within.signum())))).collect();
            let known = far.iter().flatten().next().copied().unwrap_or(0.7);
            let mut last = far.iter().rev().flatten().next().copied().unwrap_or(known);
            far.iter_mut().for_each(|it| last = *it.get_or_insert(last));
            let faces = parts.of(home);
            *faces = own;
            for index in 0..edge.len() {
                let next = (index + 1) % edge.len();
                let spot = |it: usize, deep: f32| {
                    let at = place(edge[it]);
                    vec3(side * (far[it].unwrap_or(known) - deep), at.y, at.x)
                };
                let mut corners = [spot(index, 0.001), spot(next, 0.001), spot(next, 1.25 * DEEP), spot(index, 1.25 * DEEP)];
                let out = (0.5 * (edge[index] + edge[next]) - middle).normalize() * within.signum();
                let normal = vec3(0.0, out.y, out.x);
                if (corners[1] - corners[0]).cross(corners[2] - corners[0]).dot(normal) < 0.0 {
                    corners.reverse();
                }
                sheet(faces, corners, normal, look);
            }
        }
    }
}

/// What whoever flies it holds in his hands, and what else belongs there.
fn levers(parts: &mut Parts) {
    let (dark, metal) = (Look::plain([24, 24, 26], 150), Look::new(stuff::PLAIN, [138, 140, 145], 95, 215));
    // The handle on the stick, with two buttons.
    let top = vec3(SEAT, 1.20, 0.985);
    let stick = parts.of(STEERING);
    rod(stick, top - vec3(0.0, 0.10, -0.004), top + vec3(0.0, 0.022, 0.004), 0.021, dark);
    rod(stick, top + vec3(0.0, 0.010, -0.018), top + vec3(0.0, 0.014, -0.028), 0.007, Look::plain([176, 24, 20], 120));
    rod(stick, top + vec3(0.0, 0.020, 0.0), top + vec3(0.0, 0.030, 0.002), 0.008, metal);
    let lever = parts.of(LEVER);
    let way = (GRIP - HINGE).normalize();
    rod(lever, HINGE, GRIP - way * 0.12, 0.013, metal);
    rod(lever, GRIP - way * 0.14, GRIP + way * 0.015, 0.021, dark);
    rod(lever, GRIP + way * 0.010, GRIP + way * 0.040, 0.026, dark);
    // What the lever and the stick come out of.
    let body = parts.of(BODY);
    rod(body, HINGE.with_y(0.665), HINGE + Vec3::Y * 0.012, 0.034, dark);
    rod(body, STICK.with_y(0.665), STICK + Vec3::Y * 0.035, 0.040, dark);
}

/// A light helicopter for sightseeing.
pub fn elang() -> Recipe {
    let own = elang_of_the_police();
    let sort = own.sort;
    let kept = move |it: &Island<'_>| {
        let (home, look) = sort(it)?;
        let (middle, size) = (it.middle(), it.high - it.low);
        // Nobody sits in it, and no ball with cameras hangs below its nose. On the other seat there
        // is no stick, so that a guest can sit there.
        let ball = middle.distance(vec3(-0.31, 0.45, 1.62)) < 0.17 && middle.x < -0.2;
        let stick = is_piece(it, "Seats") && it.material == "dark" && size.x < 0.05;
        if is_piece(it, "Pilots") || is_piece(it, "Skin") && ball || stick && middle.x > 0.0 {
            return None;
        }
        // What of its skin lies within the edges of a front door goes with that.
        let door = is_piece(it, "Skin") && middle.x.abs() > 0.3 && it.low.z > 0.34 && it.high.z < 2.11 && it.low.y > 0.67 && it.high.y < 2.06;
        let home = match it.material {
            "lining" => INSIDE,
            _ if stick => STEERING,
            "paint" | "rubber" | "grip" if door => DOORS[usize::from(it.side())],
            _ => home,
        };
        Some((home, look))
    };
    // From above its engine down behind the doors and below the boom, and then up its fin.
    let front: Vec<Vec2> = [
        (3.40, 3.90),
        (0.10, 3.40),
        (-0.28, 2.75),
        (-0.56, 2.42),
        (-0.86, 2.10),
        (-1.18, 1.79),
        (-1.54, 1.50),
        (-1.98, 1.24),
        (-2.54, 1.06),
        (-3.40, 0.95),
        (-8.00, 0.90),
    ]
    .map(Vec2::from)
    .into();
    let fin: Vec<Vec2> = [(3.40, 9.0), (-4.40, 9.0), (-4.62, 3.10), (-5.02, 2.42), (-5.44, 1.86), (-5.90, 1.34), (-6.40, 0.92), (-8.00, 0.60)].map(Vec2::from).into();
    Recipe {
        name: "Falkstad Elang Wisata",
        pictures: vec![Picture { side: 512, from: From::Drawn("langit.png"), rings: &[], grey: false }],
        sort: Box::new(kept),
        cuts: [1.0, -1.0].into_iter().zip(DOORS).map(|(side, to)| Cut { from: INSIDE, to, planes: beside(side, 0.25, &DOOR) }).collect(),
        extras: Box::new(move |parts| {
            whirls(parts);
            rims(parts);
            levers(parts);
            // Behind the doors its own colour gives way to white, which goes on as far as the fin. That
            // has its own colour once more.
            sweep(parts, &fin, &[(0.05, Some(GOLD)), (0.16, Some(INK)), (f32::INFINITY, None)]);
            let own = std::mem::take(&mut parts.0);
            let mut boom = Parts::default();
            // What is painted beyond the fin's line already has the colour that it keeps.
            for (home, faces) in own {
                let [before, beyond] = along(faces, &fin);
                boom.of(home).extend(before);
                parts.of(home).extend(beyond);
            }
            sweep(&mut boom, &front, &[(0.035, Some(WHITE)), (0.20, Some(INK)), (0.040, Some(GOLD)), (f32::INFINITY, Some(WHITE))]);
            for (home, faces) in boom.0 {
                parts.of(home).extend(faces);
            }
            for side in [Vec3::X, Vec3::NEG_X] {
                let at = |z: f32, y: f32| vec3(0.3 * side.x, y, z);
                let mut on = |own, area, at, size| print(parts, own, (PICTURE, area), at, size, [side, Vec3::Y], 0.6);
                on(Some(PICTURE), NAME, at(-3.36, 1.815), vec2(1.55, 0.25));
                on(Some(PICTURE), TOURS, at(-3.36, 1.625), vec2(1.18, 0.114));
                on(Some(PICTURE), DANGER, at(-4.38, 1.70), vec2(0.36, 0.048));
                on(Some(PICTURE), STRIPES, at(-4.38, 1.645), vec2(0.36, 0.048));
                on(None, WING, at(-6.32, 2.66), vec2(0.42, 0.42));
            }
        }),
        other: Some(Other {
            class: Class::Aircraft,
            seat: [vec3(SEAT, 1.00, 0.62), vec3(SEAT, 0.68, 1.50)],
            fork: [STICK, Vec3::Y],
            motors: vec![HINGE],
            off: 0.0025,
        }),
        ..own
    }
}
