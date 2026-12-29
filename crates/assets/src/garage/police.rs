//! What the police drives: vehicles that others drive as well, in white and dark blue with a
//! yellow line, with their letters and blue lights on top. All that is written on them comes from
//! one drawing, which scripts/cars/livery.py makes.

use super::others::{boards, rod};
use super::recipes::{Other, PANE, Recipe, STEERING, badge, bay, block, stick};
use super::signs::{Area, Maker};
use super::*;

const NAVY: Look = Look::new(stuff::PAINT, [15, 29, 68], 90, 0);
const YELLOW: Look = Look::new(stuff::PAINT, [246, 190, 24], 90, 0);
const BLACK: Look = Look::plain([19, 20, 22], 120);
/// The hoods over blue lights, and what holds the lights below them.
const BLUE: [u8; 3] = [14, 62, 206];
const TRAY: Look = Look::new(stuff::PLAIN, [150, 154, 160], 80, 200);

fn drawing() -> Picture {
    Picture { side: 1024, from: From::Drawn("police.png"), rings: &[], grey: false }
}

/// A part of the drawing, in its pixels.
const fn area(left: f32, top: f32, right: f32, low: f32) -> Area {
    [left / 1024.0, top / 1024.0, right / 1024.0, low / 1024.0]
}

/// White on dark blue, and dark blue on white.
const POLICE: Area = area(12.0, 12.0, 1012.0, 172.0);
/// The same with less around it.
const LARGE_POLICE: Area = area(150.0, 24.0, 874.0, 160.0);
const DARK_POLICE: Area = area(12.0, 196.0, 652.0, 336.0);
/// White on black, for a light bar.
const SMALL_POLICE: Area = area(700.0, 360.0, 1012.0, 420.0);
const ROOF_27: Area = area(676.0, 196.0, 1012.0, 336.0);
const UNIT_27: Area = area(12.0, 360.0, 332.0, 440.0);
const PLATE_27: Area = area(356.0, 360.0, 676.0, 460.0);
const UNIT_31: Area = area(12.0, 484.0, 332.0, 564.0);
const PLATE_31: Area = area(356.0, 484.0, 676.0, 584.0);
const UNIT_05: Area = area(700.0, 444.0, 1012.0, 524.0);
const SHIELD: Area = area(24.0, 624.0, 304.0, 984.0);

/// Something written on paint.
const fn written(picture: usize) -> Look {
    Look { picture: Some(picture), ..Look::new(stuff::PAINT, [255; 3], 255, 255) }
}

/// Divides faces along a line on the side of a vehicle, whose places are z and y from the front
/// to the back: into what lies below it, and above.
pub(super) fn along(faces: Vec<Face>, line: &[Vec2]) -> [Vec<Face>; 2] {
    let (mut below, mut above, mut rest) = (Vec::new(), Vec::new(), faces);
    for (index, pair) in line.windows(2).enumerate() {
        let (from, to) = (pair[0], pair[1]);
        // The last stretch goes on without an end.
        let (here, behind) = if index + 2 < line.len() { carve(rest, &[beyond(Vec3::Z, to.x)]) } else { (rest, Vec::new()) };
        rest = behind;
        let up = (from - to).perp().normalize();
        for face in here {
            let [over, under] = split(&face, |it| (it.at.zy() - from).dot(up));
            above.extend(over);
            below.extend(under);
        }
    }
    [below, above]
}

/// Paints all below a line dark blue, with a thin yellow line of this width on top of that. Only
/// what has `own` for its picture gets it.
fn livery(parts: &mut Parts, own: Option<usize>, line: &[Vec2], thin: f32) {
    // Where the yellow line ends: as far from the first one everywhere.
    let ways: Vec<Vec2> = line.windows(2).map(|it| (it[0] - it[1]).perp().normalize()).collect();
    let edge = |it: usize| {
        let (one, other) = (ways[it.saturating_sub(1)], ways[it.min(ways.len() - 1)]);
        let half = (one + other).normalize();
        line[it] + half * (thin / half.dot(one))
    };
    let upper: Vec<Vec2> = (0..line.len()).map(edge).collect();
    for (_, faces) in &mut parts.0 {
        let paints = |it: &Face| it.look.stuff == stuff::PAINT && it.look.picture == own;
        let (paint, others): (Vec<Face>, Vec<Face>) = std::mem::take(faces).into_iter().partition(paints);
        let [low, rest] = along(paint, line);
        let [middle, high] = along(rest, &upper);
        let dye = |faces: Vec<Face>, look: Look| faces.into_iter().map(move |it| Face { look: Look { picture: it.look.picture, ..look }, ..it });
        *faces = others;
        faces.extend(dye(low, NAVY));
        faces.extend(dye(middle, YELLOW));
        faces.extend(high);
    }
}

/// Prints a part of the drawing onto the paint around a place, as large as this. One sees it
/// from `out`, with `up` above. It gets onto nothing that is further than `deep` behind that
/// place or in front of it, and only onto what has `own` for its picture.
pub(super) fn print(parts: &mut Parts, own: Option<usize>, (picture, area): (usize, Area), at: Vec3, size: Vec2, [out, up]: [Vec3; 2], deep: f32) {
    let right = up.cross(out).normalize();
    let up = out.cross(right).normalize();
    let half = 0.5 * size;
    let within = |way: Vec3, far: f32| [beyond(way, way.dot(at) - far), beyond(-way, -way.dot(at) - far)];
    let planes = [within(right, half.x), within(up, half.y), within(out, deep)].concat();
    let [left, top, end, low] = area;
    let faces_it = |it: &Face| it.look.stuff == stuff::PAINT && it.look.picture == own && it.across().normalize_or_zero().dot(out) > 0.2;
    for (_, faces) in &mut parts.0 {
        let (paint, others): (Vec<Face>, Vec<Face>) = std::mem::take(faces).into_iter().partition(faces_it);
        let (inside, outside) = carve(paint, &planes);
        *faces = others;
        faces.extend(outside);
        faces.extend(inside.into_iter().map(|mut face| {
            face.look = written(picture);
            for point in &mut face.points {
                let off = point.at - at;
                let share = vec2(0.5 + off.dot(right) / size.x, 0.5 - off.dot(up) / size.y);
                point.uv = vec2(left + (end - left) * share.x, top + (low - top) * share.y);
            }
            face
        }));
    }
}

/// A flat picture that stands on its own, such as the letters on a light bar.
fn label(faces: &mut Vec<Face>, (picture, area): (usize, Area), at: Vec3, size: Vec2, [out, up]: [Vec3; 2]) {
    let right = up.cross(out);
    let [left, top, end, low] = area;
    let corners = [(-0.5, -0.5, left, low), (0.5, -0.5, end, low), (0.5, 0.5, end, top), (-0.5, 0.5, left, top)];
    let points = corners.map(|(x, y, u, v)| Point { at: at + right * size.x * x + up * size.y * y, normal: out, uv: vec2(u, v) });
    let [a, b, c, d] = points;
    faces.extend([[a, b, c], [a, c, d]].map(|points| Face { points, look: written(picture) }));
}

/// A long hood with a round back: from one place to another along x, so deep and so high. It gets
/// narrower towards the ends that are round, over this much of their length.
fn hood(faces: &mut Vec<Face>, from: Vec3, to: Vec3, [deep, high]: [f32; 2], round: [f32; 2], look: Look) {
    const RINGS: usize = 22;
    const STEPS: usize = 16;
    /// How square it is: along itself, and across.
    const LONG: f32 = 2.6;
    const ROUND: f32 = 2.7;
    let ring = |index: usize| {
        // Closer together where it is round.
        let share = 0.5 - 0.5 * (index as f32 / RINGS as f32 * std::f32::consts::PI).cos();
        let at = from.lerp(to, share);
        let ends = [at.x - from.x, to.x - at.x];
        let (mut left, mut lean) = (1.0_f32, 0.0);
        for ((far, round), way) in ends.into_iter().zip(round).zip([-1.0, 1.0]) {
            if far < round {
                let into = 1.0 - far / round;
                left = (1.0 - into.powf(LONG)).max(0.0);
                lean = way * LONG * into.powf(LONG - 1.0) / round;
            }
        }
        let size = left.powf(1.0 / ROUND).max(1e-3);
        std::array::from_fn::<Point, { STEPS + 1 }, _>(|step| {
            let (sin, cos) = (step as f32 / STEPS as f32 * std::f32::consts::PI).sin_cos();
            let (y, z) = (sin.max(0.0).powf(2.0 / ROUND) * size, cos.abs().powf(2.0 / ROUND) * cos.signum() * size);
            let normal = vec3(lean, ROUND * y.powf(ROUND - 1.0) / high, ROUND * z.abs().powf(ROUND - 1.0) * z.signum() / deep);
            Point { at: at + vec3(0.0, high * y, deep * z), normal: normal.normalize_or(Vec3::Y), uv: Vec2::ZERO }
        })
    };
    let rings: Vec<_> = (0..=RINGS).map(ring).collect();
    for pair in rings.windows(2) {
        for step in 0..STEPS {
            let [a, b, c, d] = [pair[0][step], pair[1][step], pair[1][step + 1], pair[0][step + 1]];
            // So that they face outwards.
            for points in [[a, c, b], [a, d, c]] {
                let face = Face { points, look };
                if face.across().length_squared() > 1e-14 {
                    faces.push(face);
                }
            }
        }
    }
}

/// Something with four round corners, seen from above, that stands on the middle of its lower
/// side. For each level there is how high it is, how much smaller than the largest outline, and
/// how it looks from there to the next one.
fn stack(faces: &mut Vec<Face>, at: Vec3, half: Vec2, round: f32, levels: &[(f32, f32, Look)]) {
    const STEPS: usize = 7;
    let mut around = Vec::new();
    for (corner, (x, z)) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].into_iter().enumerate() {
        for step in 0..=STEPS {
            let way = Vec2::from_angle((corner as f32 + step as f32 / STEPS as f32) * std::f32::consts::FRAC_PI_2);
            around.push((vec2(x * (half.x - round), z * (half.y - round)) + way * round, way));
        }
    }
    let count = around.len();
    let place = |index: usize, (high, less, _): (f32, f32, Look)| {
        let (spot, way) = around[index % count];
        let spot = spot - way * less;
        at + vec3(spot.x, high, spot.y)
    };
    for pair in levels.windows(2) {
        let (rise, less, look) = (pair[1].0 - pair[0].0, pair[1].1 - pair[0].1, pair[0].2);
        for index in 0..count {
            let point = |index: usize, level| {
                let way = around[index % count].1;
                Point { at: place(index, level), normal: vec3(way.x * rise, less, way.y * rise).normalize_or(Vec3::Y), uv: Vec2::ZERO }
            };
            let [a, b, c, d] = [point(index, pair[0]), point(index + 1, pair[0]), point(index + 1, pair[1]), point(index, pair[1])];
            faces.extend([[a, c, b], [a, d, c]].map(|points| Face { points, look }));
        }
    }
    for (level, normal) in [(levels[0], Vec3::NEG_Y), (levels[levels.len() - 1], Vec3::Y)] {
        for index in 1..count - 1 {
            let mut points = [0, index, index + 1].map(|it| Point { at: place(it, level), normal, uv: Vec2::ZERO });
            if normal.y > 0.0 {
                points.swap(1, 2);
            }
            faces.push(Face { points, look: level.2 });
        }
    }
}

/// A flat plate with round corners: its middle, half its size and how round it is.
fn slab(faces: &mut Vec<Face>, middle: Vec3, half: Vec3, round: f32, look: Look) {
    stack(faces, middle, vec2(half.x, half.z), round, &[(-half.y, 0.0, look), (half.y, 0.0, look)]);
}

/// How a blue light looks that flashes in the turn of those on the left, on the right or of both.
const fn beam(turn: usize) -> Look {
    Look::new(stuff::SIREN, [255; 3], stuff::TURNS[turn], 0)
}

/// What stands over it.
const fn over(turn: usize) -> Look {
    Look::new(stuff::GLASS, BLUE, stuff::TURNS[turn], 0)
}

/// A low light bar whose middle is here, on a roof that is so much lower below its feet: half its
/// width, half its depth and the height of its hoods.
fn light_bar(parts: &mut Parts, picture: usize, at: Vec3, [wide, deep, high]: [f32; 3], feet: f32) {
    /// Half of the housing between the hoods, and how thick the plate below them is.
    const MIDDLE: f32 = 0.165;
    const PLATE: f32 = 0.022;
    let body = parts.of(BODY);
    for side in [-1.0, 1.0] {
        let foot = at + vec3(side * 0.70 * wide, -0.5 * feet, 0.0);
        slab(body, foot, vec3(0.055, 0.5 * feet + 0.004, 0.62 * deep), 0.03, BLACK);
    }
    slab(body, at + Vec3::Y * 0.5 * PLATE, vec3(wide, 0.5 * PLATE, deep), 0.93 * deep, BLACK);
    let top = at + Vec3::Y * PLATE;
    // The housing for the horn, with letters ahead and behind.
    slab(body, top + Vec3::Y * 0.47 * high, vec3(MIDDLE, 0.47 * high, 0.94 * deep), 0.018, BLACK);
    for out in [Vec3::Z, Vec3::NEG_Z] {
        label(body, (picture, SMALL_POLICE), top + Vec3::Y * 0.47 * high + out * (0.94 * deep + 0.0015), vec2(0.29, 0.29 / 5.2), [out, Vec3::Y]);
    }
    for (turn, side) in [(0, 1.0), (1, -1.0)] {
        let x = |far: f32| side * far;
        let span = |one: f32, other: f32| (x(one).min(x(other)), x(one).max(x(other)));
        // The modules stand in rows on a tray, and look ahead, back and to the side.
        let (from, to) = span(MIDDLE, wide - 0.05);
        slab(parts.of(BODY), top + vec3(0.5 * (from + to), 0.004, 0.0), vec3(0.5 * (to - from), 0.004, 0.86 * deep), 0.02, TRAY);
        let lights = parts.of((Role::Lamp, 20 + turn as u8));
        let count = ((wide - 0.10 - MIDDLE) / 0.125).floor() as usize;
        for index in 0..count {
            let (from, to) = span(MIDDLE + 0.02 + 0.125 * index as f32, MIDDLE + 0.02 + 0.125 * index as f32 + 0.108);
            for z in [-0.60, 0.60] {
                let low = top + vec3(from, 0.016, z * deep - 0.014);
                block(lights, low, low + vec3(to - from, 0.60 * high, 0.028), beam(turn));
            }
        }
        let (from, to) = span(wide - 0.085, wide - 0.062);
        block(lights, top + vec3(from, 0.016, -0.42 * deep), top + vec3(to, 0.016 + 0.55 * high, 0.42 * deep), beam(turn));
        let (from, to) = span(MIDDLE + 0.002, wide);
        let round = if side > 0.0 { [0.0, 0.85 * deep] } else { [0.85 * deep, 0.0] };
        hood(parts.of((Role::Lamp, 22 + turn as u8)), top + Vec3::X * from, top + Vec3::X * to, [deep, high], round, over(turn));
    }
}

/// The SUV with a light bar.
pub fn rimba() -> Recipe {
    let mut own = recipes::rimba();
    let picture = own.pictures.len();
    own.pictures.push(drawing());
    // Low along the doors, and then up to the end of the roof.
    let mut line: Vec<Vec2> = [(2.2, 0.700), (1.0, 0.722), (0.0, 0.738), (-0.42, 0.748)].map(Vec2::from).into();
    line.extend([(-0.56, 0.762), (-0.70, 0.800), (-0.84, 0.862), (-0.98, 0.946), (-1.10, 1.035), (-1.72, 1.56)].map(Vec2::from));
    Recipe {
        name: "Suryaka Rimba Patroli",
        extras: Box::new(move |parts| {
            livery(parts, None, &line, 0.026);
            for side in [Vec3::X, Vec3::NEG_X] {
                let at = |z: f32, y: f32| vec3(0.80 * side.x, y, z);
                let mut on = |area, at, size| print(parts, None, (picture, area), at, size, [side, Vec3::Y], 0.3);
                on(POLICE, at(0.02, 0.560), vec2(1.56, 0.25));
                on(SHIELD, at(0.44, 0.868), vec2(0.153, 0.197));
                on(UNIT_27, at(-1.66, 0.985), vec2(0.40, 0.10));
            }
            print(parts, None, (picture, DARK_POLICE), vec3(0.0, 1.0, 1.44), vec2(0.96, 0.21), [Vec3::Y, Vec3::NEG_Z], 0.25);
            print(parts, None, (picture, POLICE), vec3(0.0, 1.03, -2.0), vec2(0.72, 0.1152), [Vec3::NEG_Z, Vec3::Y], 0.3);
            print(parts, None, (picture, ROOF_27), vec3(0.0, 1.5, -0.86), vec2(0.86, 0.358), [Vec3::Y, Vec3::Z], 0.2);
            for (y, out) in [(0.455, Vec3::Z), (0.775, Vec3::NEG_Z)] {
                stick(parts, PLATE_27, vec2(0.0, y), vec2(0.43, 0.135), out, Look::from(picture), Some(0.006));
            }
            badge(parts, Maker::Suryaka, vec2(0.0, 0.727), Vec3::Z, 0.045);
            bay(parts, vec3(-0.60, 0.45, 1.13), vec3(0.60, 0.83, 1.93));
            light_bar(parts, picture, vec3(0.0, 1.545, -0.06), [0.585, 0.135, 0.078], 0.045);
        }),
        ..own
    }
}

/// A single blue light with a black foot, whose hood looks this way: how wide and how high that
/// is, and its number among the lamps.
fn beacon(parts: &mut Parts, at: Vec3, out: Vec3, [wide, high]: [f32; 2], number: u8, turn: usize) {
    let half = 0.5 * wide;
    let turned = Quat::from_rotation_arc(Vec3::Y, out);
    let put = |own: Vec<Face>, into: &mut Vec<Face>| {
        into.extend(own.into_iter().map(|mut face| {
            face.points.iter_mut().for_each(|it| (it.at, it.normal) = (at + turned * it.at, turned * it.normal));
            face
        }));
    };
    let (mut foot, mut light, mut cover) = (Vec::new(), Vec::new(), Vec::new());
    stack(&mut foot, Vec3::ZERO, Vec2::splat(1.08 * half), 0.7 * half, &[(-0.012, 0.004, BLACK), (-0.006, 0.0, BLACK), (0.004, 0.0, BLACK), (0.007, 0.003, BLACK)]);
    stack(&mut light, Vec3::ZERO, Vec2::splat(0.52 * half), 0.3 * half, &[(0.007, 0.0, beam(turn)), (0.68 * high, 0.08 * half, beam(turn))]);
    hood(&mut cover, vec3(-half, 0.006, 0.0), vec3(half, 0.006, 0.0), [half, high], [half, half], over(turn));
    put(foot, parts.of(BODY));
    put(light, parts.of((Role::Lamp, number)));
    put(cover, parts.of((Role::Lamp, number + 10)));
}

/// A box for what an officer has along, with letters on three sides. `at` is the middle of its
/// floor, and the rest half its size and its height.
fn top_box(parts: &mut Parts, picture: usize, at: Vec3, half: Vec2, high: f32) {
    let faces = parts.of(BODY);
    let line = 0.60 * high;
    let levels = [
        (0.0, 0.014, NAVY),
        (0.010, 0.002, NAVY),
        (0.018, 0.0, NAVY),
        (line, 0.0, YELLOW),
        (line + 0.012, 0.0, PAINT),
        (high - 0.045, 0.003, PAINT),
        (high - 0.022, 0.011, PAINT),
        (high - 0.008, 0.026, PAINT),
        (high - 0.001, 0.046, PAINT),
        (high + 0.002, 0.075, PAINT),
    ];
    stack(faces, at, half, 0.055, &levels);
    // A groove goes around it where it opens, above the line, and a lock sits behind.
    slab(faces, at + Vec3::Y * (line + 0.016), vec3(half.x + 0.0012, 0.0022, half.y + 0.0012), 0.055, BLACK);
    slab(faces, at + vec3(0.0, line + 0.010, -half.y - 0.004), vec3(0.026, 0.016, 0.007), 0.004, BLACK);
    let middle = 0.5 * line + 0.004;
    let mut on = |area, out: Vec3, far, size| label(faces, (picture, area), at + Vec3::Y * middle + out * (far + 0.0012), size, [out, Vec3::Y]);
    on(LARGE_POLICE, Vec3::NEG_Z, half.y, vec2(0.29, 0.0545));
    on(UNIT_31, Vec3::X, half.x, vec2(0.23, 0.0575));
    on(UNIT_31, Vec3::NEG_X, half.x, vec2(0.23, 0.0575));
}

/// A clear screen on the handlebars, that leans back and is bent around whoever sits behind it.
fn windscreen(parts: &mut Parts, picture: usize) {
    const ACROSS: usize = 14;
    const UP: usize = 12;
    let place = |x: f32, up: f32| {
        // Narrower at the top, with round corners.
        let half = 0.215 * (1.0 - ((up - 0.30).max(0.0) / 0.70).powf(3.4)).max(0.0).powf(0.42) * (0.86 + 0.14 * (up * 5.0).min(1.0));
        let aside = x * half;
        vec3(aside, 0.900 + 0.425 * up, 0.462 - 0.175 * up.powf(1.15) - 1.9 * aside * aside)
    };
    let look = Look::new(stuff::GLASS, [226, 234, 238], 10, 0);
    let point = |i: usize, j: usize| {
        let (x, up) = (i as f32 / ACROSS as f32 * 2.0 - 1.0, j as f32 / UP as f32 * 0.995);
        let across = place((x + 0.02).min(1.0), up) - place((x - 0.02).max(-1.0), up);
        let along = place(x, (up + 0.01).min(1.0)) - place(x, (up - 0.01).max(0.0));
        Point { at: place(x, up), normal: across.with_y(0.0).cross(along).normalize_or(Vec3::Z), uv: Vec2::ZERO }
    };
    let faces = parts.of(PANE);
    for (i, j) in (0..UP).flat_map(|j| (0..ACROSS).map(move |i| (i, j))) {
        let [a, b, c, d] = [point(i, j), point(i + 1, j), point(i + 1, j + 1), point(i, j + 1)];
        faces.extend([[a, b, c], [a, c, d]].map(|points| Face { points, look }));
    }
    // Two arms hold it, and what is written on it stands low.
    let bars = parts.of(STEERING);
    for side in [-1.0, 1.0] {
        let at = place(side * 0.55, 0.16);
        rod(bars, vec3(side * 0.125, 0.935, 0.262), at, 0.006, BLACK);
        rod(bars, at - vec3(0.0, 0.0, 0.004), at + vec3(0.0, 0.0, 0.006), 0.013, BLACK);
    }
    let size = vec2(0.235, 0.235 / 5.2);
    let lean = (place(0.0, 0.20) - place(0.0, 0.08)).normalize();
    label(bars, (picture, SMALL_POLICE), place(0.0, 0.15) + vec3(0.0, 0.0, 0.003), size, [Vec3::X.cross(lean), lean]);
}

/// The scooter with a windscreen, a box and three blue lights.
pub fn lebah() -> Recipe {
    const BODYWORK: Option<usize> = Some(1);
    let mut own = others::lebah();
    let picture = own.pictures.len();
    own.pictures.push(drawing());
    let line = [(0.90, 0.452), (0.30, 0.452), (0.05, 0.500), (-0.12, 0.548), (-0.36, 0.570), (-0.90, 0.606)].map(Vec2::from);
    Recipe {
        name: "Suryaka Lebah Patroli",
        extras: Box::new(move |parts| {
            livery(parts, BODYWORK, &line, 0.013);
            for side in [Vec3::X, Vec3::NEG_X] {
                print(parts, BODYWORK, (picture, POLICE), vec3(0.17 * side.x, 0.502, -0.325), vec2(0.44, 0.0704), [side, Vec3::Y], 0.14);
                print(parts, BODYWORK, (picture, SHIELD), vec3(0.148 * side.x, 0.516, 0.45), vec2(0.066, 0.0849), [Vec3::Z, Vec3::Y], 0.12);
            }
            boards(parts, picture, PLATE_31);
            windscreen(parts, picture);
            // The box stands on a rack, which two bars hold at the tail.
            let floor = vec3(0.0, 0.742, -0.655);
            slab(parts.of(BODY), floor - Vec3::Y * 0.010, vec3(0.13, 0.010, 0.135), 0.04, BLACK);
            for side in [-1.0, 1.0] {
                rod(parts.of(BODY), vec3(side * 0.075, 0.66, -0.56), vec3(side * 0.085, 0.735, -0.70), 0.009, BLACK);
                rod(parts.of(BODY), vec3(side * 0.075, 0.68, -0.50), vec3(side * 0.085, 0.735, -0.545), 0.009, BLACK);
            }
            top_box(parts, picture, floor, vec2(0.185, 0.160), 0.245);
            // One light stands on a pole behind it, and two look ahead beside the headlamp.
            let pole = vec3(0.150, 1.210, -0.840);
            rod(parts.of(BODY), pole.with_y(0.735), pole, 0.0085, BLACK);
            rod(parts.of(BODY), vec3(0.085, 0.732, -0.775), pole.with_y(0.740), 0.0085, BLACK);
            beacon(parts, pole + Vec3::Y * 0.010, Vec3::Y, [0.088, 0.078], 20, 2);
            for (turn, side) in [(0, 1.0), (1, -1.0)] {
                let at = vec3(side * 0.152, 0.728, 0.520);
                rod(parts.of(BODY), at - vec3(side * 0.012, 0.0, 0.075), at, 0.010, BLACK);
                beacon(parts, at, Vec3::Z, [0.056, 0.034], 21 + turn as u8, turn);
            }
        }),
        ..own
    }
}

/// Whether something is part of that piece of the helicopter.
pub(super) fn is_piece(it: &Island<'_>, name: &str) -> bool {
    it.piece.split('.').next() == Some(name)
}

/// The blurred discs of its rotors know where on them each place is.
pub(super) fn whirls(parts: &mut Parts) {
    for (number, [across, along]) in [(2, [Vec3::X, Vec3::Z]), (3, [Vec3::Z, Vec3::Y])] {
        let faces = parts.of((Role::Rotor, number));
        let (low, high) = bounds(&*faces);
        let place = |at: Vec3, axis: Vec3| (at - low).dot(axis) / (high - low).dot(axis);
        faces.iter_mut().flat_map(|it| &mut it.points).for_each(|it| it.uv = vec2(place(it.at, across), place(it.at, along)));
    }
}

/// A light helicopter, whose model scripts/cars/elang.py makes.
pub fn elang() -> Recipe {
    const PICTURE: usize = 0;
    fn sort(it: &Island<'_>) -> Option<(Home, Look)> {
        let metal = |tint, rough| Look::new(stuff::PLAIN, tint, rough, 220);
        let look = match it.material {
            "paint" => PAINT,
            "glass" => return Some((PANE, Look::new(stuff::GLASS, [138, 150, 152], 10, 0))),
            "film" => return Some((PANE, Look::new(stuff::GLASS, [74, 80, 84], 10, 0))),
            "rubber" => Look::plain([17, 17, 18], 185),
            "gap" => Look::plain([10, 10, 11], 230),
            "grip" => Look::plain([26, 26, 28], 110),
            "grille" => Look::plain([12, 12, 13], 215),
            "tunnel" => Look::plain([62, 65, 70], 140),
            "lining" => Look::plain([46, 47, 51], 225),
            "floor" => Look::plain([32, 32, 34], 230),
            "seat" => Look::plain([40, 42, 49], 225),
            "uniform" => Look::plain([24, 29, 46], 230),
            "helmet" => Look::plain([224, 226, 222], 55),
            "visor" => Look::plain([7, 8, 11], 18),
            "screen" => Look::plain([12, 24, 34], 22),
            "metal" => metal([150, 152, 156], 80),
            "skid" => Look::plain([33, 34, 37], 105),
            "blade" => Look::plain([36, 37, 40], 150),
            "tips" => Look::plain([228, 180, 32], 120),
            "fan" => metal([92, 95, 100], 110),
            "exhaust" => metal([126, 108, 94], 120),
            "soot" => Look::plain([6, 6, 6], 250),
            "lens" => Look::plain([240, 242, 244], 60).of(stuff::HEAD),
            "whirl" => Look::new(stuff::WHIRL, [255; 3], 0, 0),
            _ => Look::plain([27, 28, 30], 140),
        };
        let home = match it.piece.split('.').next()? {
            "Rotor" => (Role::Rotor, 0),
            "Tail rotor" => (Role::Rotor, 1),
            "Disc" => (Role::Rotor, 2),
            "Tail disc" => (Role::Rotor, 3),
            "Search light" => (Role::Lamp, 0),
            _ => BODY,
        };
        Some((home, look))
    }
    // Low along the cabin, up behind its doors and over the boom. The tip of the fin is white.
    let line = [
        (3.2, 1.030),
        (2.2, 1.010),
        (0.4, 1.020),
        (-0.45, 1.045),
        (-0.85, 1.110),
        (-1.20, 1.260),
        (-1.55, 1.480),
        (-2.45, 2.120),
        (-2.90, 2.330),
        (-3.40, 2.440),
        (-5.60, 2.560),
        (-8.00, 2.690),
    ]
    .map(Vec2::from);
    Recipe {
        name: "Falkstad Elang",
        stand: Stand::new(Vec3::Z, 1.0, false),
        // The middle of its body is below its mast, which it turns around.
        body: [vec3(-0.84, 0.45, -3.15), vec3(0.84, 2.10, 2.95)],
        cabin: [vec3(-0.45, 2.10, -2.40), vec3(0.45, 2.56, 0.80)],
        pictures: vec![drawing()],
        sort: Box::new(sort),
        cuts: Vec::new(),
        extras: Box::new(move |parts| {
            whirls(parts);
            livery(parts, None, &line, 0.040);
            for side in [Vec3::X, Vec3::NEG_X] {
                let mut on = |area, z: f32, y: f32, size| print(parts, None, (PICTURE, area), vec3(0.4 * side.x, y, z), size, [side, Vec3::Y], 0.6);
                on(POLICE, -3.42, 1.735, vec2(1.90, 0.304));
                on(UNIT_05, 1.05, 0.845, vec2(0.62, 0.159));
                on(SHIELD, -1.13, 1.725, vec2(0.265, 0.341));
            }
            print(parts, None, (PICTURE, LARGE_POLICE), vec3(0.0, 0.60, 0.28), vec2(2.45, 0.460), [Vec3::NEG_Y, Vec3::X], 0.3);
            beacon(parts, vec3(0.0, 0.745, -1.27), Vec3::NEG_Y, [0.15, 0.10], 20, 0);
            beacon(parts, vec3(0.0, 3.118, -6.62), Vec3::Y, [0.10, 0.10], 21, 1);
        }),
        other: Some(Other {
            class: Class::Aircraft,
            seat: [vec3(-0.36, 1.00, 0.62), vec3(-0.36, 0.68, 1.50)],
            fork: [Vec3::ZERO; 2],
            motors: Vec::new(),
            off: 0.0025,
        }),
    }
}
