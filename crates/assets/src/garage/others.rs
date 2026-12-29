//! A scooter and three boats, which are made like the cars. Places are in metres: x to the
//! left, y up and z ahead. The scooter stands on the road, and the boats on their keels.

use std::path::Path;

use super::recipes::{Other, PANE, Recipe, SIGNS, STEERING, badge, block, sheet, signs};
use super::signs::Maker;
use super::*;

const LID: Home = (Role::Lid, 0);
/// Pieces that came in the wrong place, until they are where they belong.
const ASTRAY: u8 = 90;

const SEAT: Look = Look::plain([52, 53, 58], 190);
const GELCOAT: Look = Look::plain([206, 208, 205], 95);
const BLACK: Look = Look::plain([21, 21, 23], 75);
const ROPE: Look = Look::plain([74, 68, 57], 235);

/// A scooter from this island, as everybody has one.
pub fn lebah() -> Recipe {
    let picture = |material| Picture::painted(material, 1024, Painted::Like([71, 157, 172]));
    Recipe {
        name: "Suryaka Lebah",
        stand: Stand::new(Vec3::Z, 1.0, false),
        body: [vec3(-0.24, 0.17, -0.80), vec3(0.24, 0.84, 0.80)],
        cabin: [vec3(-0.17, 0.84, 0.18), vec3(0.17, 1.02, 0.36)],
        pictures: vec![signs(), picture("Main_Body"), picture("SmallParts"), Picture::of("Lamp__Glass", 512), Picture::of("Tire", 512)],
        sort: Box::new(|it| {
            let (middle, turns, side) = (it.middle(), it.piece.starts_with("Sphere"), it.side());
            // In front there are the headlamp and two blinkers, and the same behind.
            let lamp = 3 * u8::from(middle.z < 0.0) + if middle.x.abs() < 0.05 { 0 } else { 1 + side };
            Some(match it.material {
                "Sticker" => return None,
                "Tire" => ((Role::Wheel(if turns { 0 } else { 2 }), 0), Look::from(4)),
                // The dial shows without its glass as well.
                "Glass" if turns => return None,
                "Glass" => ((Role::Lamp, 10 + lamp), if lamp == 3 { RED_COVER } else { COVER }),
                "Lamp__Glass" => {
                    let stuff = match lamp {
                        0 => stuff::HEAD,
                        3 => stuff::TAIL,
                        _ => stuff::BLINK,
                    };
                    // The one below the plate only throws light back.
                    let stuff = if middle.z < -0.79 { stuff::PLAIN } else { stuff };
                    ((Role::Lamp, lamp), Look { rough: 90, metal: 0, ..Look::from(3).of(stuff) })
                }
                "Main_Body" => (if turns { STEERING } else { BODY }, Look::from(1).of(stuff::PAINT)),
                _ => {
                    let high = turns && it.high.y > 0.985 && middle.x.abs() > 0.14;
                    let home = if high { (Role::Mirror, side) } else if turns { STEERING } else { BODY };
                    (home, Look::from(2).of(stuff::PAINT))
                }
            })
        }),
        cuts: Vec::new(),
        extras: Box::new(|parts| {
            boards(parts, SIGNS, signs::plate(3));
        }),
        other: Some(Other {
            class: Class::Scooter,
            seat: [vec3(0.0, 0.715, -0.17), vec3(0.0, 0.277, 0.17)],
            fork: [vec3(0.0, 0.90, 0.28), vec3(0.0, -0.919, 0.394)],
            motors: Vec::new(),
            off: 0.0012,
        }),
    }
}

/// The number plates of a scooter, which are smaller than those of cars. One leans on the flap
/// behind, and the other one hangs below the headlamp.
pub fn boards(parts: &mut Parts, picture: usize, area: signs::Area) {
    board(parts.of(BODY), vec3(0.0, 0.365, -0.800), vec3(0.0, 0.30, -0.954), 0.25, picture, area);
    board(parts.of(BODY), vec3(0.0, 0.625, 0.535), vec3(0.0, 0.20, 0.98), 0.25, picture, area);
}

/// A number plate with a board behind it, this wide, that looks this way.
fn board(faces: &mut Vec<Face>, middle: Vec3, out: Vec3, wide: f32, picture: usize, area: signs::Area) {
    let out = out.normalize();
    let right = Vec3::Y.cross(out).normalize();
    let half = 0.5 * wide * vec2(1.0, 1.0 / signs::PLATE);
    let place = |x: f32, y: f32, far: f32| middle + right * half.x * x + out.cross(right) * half.y * y + out * far;
    let [left, up, end, low] = area;
    let corners = [(-1.0, -1.0, left, low), (1.0, -1.0, end, low), (1.0, 1.0, end, up), (-1.0, 1.0, left, up)];
    let [a, b, c, d] = corners.map(|(x, y, u, v)| Point { at: place(x, y, 0.003), normal: out, uv: vec2(u, v) });
    let look = Look::from(picture);
    faces.extend([[a, b, c], [a, c, d]].map(|points| Face { points, look }));
    // What one sees of it from the side and from behind.
    let ring = [(-1.04, -1.12), (1.04, -1.12), (1.04, 1.12), (-1.04, 1.12)];
    let look = Look::plain([28, 28, 30], 170);
    sheet(faces, ring.map(|(x, y)| place(x, y, 0.001)), out, look);
    sheet(faces, [3, 2, 1, 0].map(|it| place(ring[it].0, ring[it].1, -0.004)), -out, look);
}

/// A small boat with a cabin, for fishing off the coast.
pub fn torsk() -> Recipe {
    Recipe {
        name: "Falkstad Torsk",
        stand: Stand::new(Vec3::Z, 1.0, false),
        body: [vec3(-0.86, 0.43, -2.0), vec3(0.86, 1.16, 2.05)],
        cabin: [vec3(-0.70, 1.16, -0.35), vec3(0.70, 2.78, 1.35)],
        pictures: vec![
            signs(),
            Picture::painted("Engine_Base_Other_01", 1024, Painted::Like([240, 230, 24])),
            // The sign of a real maker goes from it.
            Picture { rings: &[([0.79, 0.789], [0.0, 0.205])], ..Picture::of("Registration_Other_02", 1024) },
            Picture::of("Other_03", 512),
        ],
        sort: Box::new(|it| {
            let (low, high) = (it.low, it.high);
            // Nothing but its steering wheel fits into this box.
            let helm = low.cmpge(vec3(-0.58, 1.45, -0.21)).all() && high.cmple(vec3(-0.09, 1.89, 0.05)).all();
            Some(match it.material {
                "Glass" => (PANE, GLASS),
                "Registration_Other_02" => {
                    // Its number and the sign of a maker.
                    let lettered = low.x.abs() > 0.75 || (helm && it.count < 40);
                    if lettered {
                        return None;
                    }
                    (BODY, Look::from(2))
                }
                "Other_03" => (BODY, Look::from(3)),
                _ => {
                    let motor = low.z < -2.005 && low.x.abs() < 0.3 && high.x < 0.3;
                    let home = if motor { (Role::Motor, 0) } else if helm { STEERING } else { BODY };
                    (home, Look::from(1).of(stuff::PAINT))
                }
            })
        }),
        cuts: Vec::new(),
        extras: Box::new(|parts| {
            badge(parts, Maker::Falkstad, vec2(0.52, 0.86), Vec3::NEG_Z, 0.055);
            lid(parts, &[(-1.93, 1.0), (-1.4, 1.08), (1.2, 1.10), (1.95, 1.12)], 0.05);
        }),
        other: Some(Other {
            class: Class::Boat,
            seat: [vec3(-0.375, 1.322, -0.44), vec3(-0.36, 0.71, 0.02)],
            fork: [Vec3::ZERO; 2],
            motors: vec![vec3(0.01, 0.9, -1.93)],
            off: 0.0025,
        }),
    }
}

/// How far out the side of a boat is, this high and this far ahead.
fn aside(faces: &[Face], y: f32, z: f32) -> Option<f32> {
    let at = vec2(y, z);
    let hits = faces.iter().filter_map(|face| {
        let [a, b, c] = face.points.map(|it| vec2(it.at.y, it.at.z));
        let area = (b - a).perp_dot(c - a);
        let shares = [(b - at).perp_dot(c - at) / area, (c - at).perp_dot(a - at) / area, (a - at).perp_dot(b - at) / area];
        let inside = area.abs() > 1e-9 && shares.iter().all(|&it| it >= -1e-4);
        inside.then(|| (0..3).map(|it| face.points[it].at.x * shares[it]).sum::<f32>())
    });
    hits.filter(|&it| it > 0.0).reduce(f32::max)
}

/// Closes a boat between its sides, so far within them. `rim` says how high it is where.
fn lid(parts: &mut Parts, rim: &[(f32, f32)], within: f32) {
    const STEPS: usize = 28;
    let (from, to) = (rim[0].0, rim[rim.len() - 1].0);
    let high = |z: f32| {
        let pair = rim.windows(2).find(|it| z <= it[1].0).unwrap_or(&rim[rim.len() - 2..]);
        let share = ((z - pair[0].0) / (pair[1].0 - pair[0].0)).clamp(0.0, 1.0);
        pair[0].1 + (pair[1].1 - pair[0].1) * share
    };
    let faces = parts.of(BODY);
    let edge = |step: usize| {
        let z = from + (to - from) * step as f32 / STEPS as f32;
        let y = high(z);
        vec3((aside(faces, y, z).unwrap_or(0.0) - within).max(0.02), y, z)
    };
    let edges: Vec<Vec3> = (0..=STEPS).map(edge).collect();
    let across = |it: Vec3| vec3(-it.x, it.y, it.z);
    for pair in edges.windows(2) {
        sheet(parts.of(LID), [across(pair[0]), pair[0], pair[1], across(pair[1])], Vec3::Y, BLACK);
    }
}

const RICCIOLA: Stand = Stand { middle: vec3(0.0, 0.72, 0.36), ..Stand::new(Vec3::NEG_Z, 1.6, false) };
/// What its outboard motors turn around.
const MOTORS: [Vec3; 2] = [vec3(0.355, 0.62, -3.16), vec3(-0.355, 0.62, -3.16)];

/// Which of the two outboard motors a piece belongs to, if it does, and how it looks.
fn outboard(piece: &str) -> Option<(Home, Look)> {
    let own = |which: u8, look| Some(((Role::Motor, which), look));
    match piece {
        "Object_29" | "Object_31" => own(0, BLACK),
        "Object_9" | "Object_13" => own(1, BLACK),
        "Object_46" | "Object_47" => own(0, STEEL),
        "Object_41" | "Object_42" => own(1, STEEL),
        // Its propellers are far from it in the file.
        "Object_49" => own(ASTRAY, STEEL),
        "Object_44" => own(ASTRAY + 1, STEEL),
        _ => None,
    }
}

/// Brings the propellers to their motors.
fn propel(parts: &mut Parts) {
    for (which, side) in [(0, 1.0), (1, -1.0)] {
        let mut faces = std::mem::take(parts.of((Role::Motor, ASTRAY + which)));
        let (low, high) = bounds(&faces);
        let shift = vec3(side * 0.356, -0.013, -3.66) - 0.5 * (low + high);
        faces.iter_mut().flat_map(|it| &mut it.points).for_each(|it| it.at += shift);
        parts.of((Role::Motor, which)).extend(faces);
    }
}

/// A large inflatable with two motors, as they take divers out.
pub fn ricciola() -> Recipe {
    Recipe {
        name: "Verrani Ricciola",
        stand: RICCIOLA,
        body: [vec3(-1.30, 0.0, -3.60), vec3(1.30, 1.14, 3.63)],
        cabin: [vec3(-0.45, 1.14, -1.05), vec3(0.45, 1.98, -0.51)],
        pictures: vec![signs()],
        sort: Box::new(|it| {
            if let Some(known) = outboard(it.piece) {
                return Some(known);
            }
            let number: u32 = it.piece.strip_prefix("Object_")?.parse().ok()?;
            Some(match (it.material, number) {
                ("Glass", _) => (PANE, GLASS),
                (_, 89) => (STEERING, Look::plain([30, 30, 32], 150)),
                ("Rubber", _) => (BODY, Look { rough: 150, ..PAINT }),
                ("LightRubber", _) => (BODY, Look::plain([46, 48, 52], 190)),
                ("Cloth", _) => (BODY, SEAT),
                ("DarkNylonRope", _) => (BODY, Look::plain([58, 60, 64], 225)),
                ("ShinyMetal", _) => (BODY, CHROME),
                ("Light", 37) => (BODY, Look::plain([24, 148, 62], 40)),
                ("Light", _) => (BODY, Look::plain([190, 26, 24], 40)),
                ("Carbon_Fiber", _) => (BODY, GELCOAT),
                // The frame behind, and the rails at the console and the seats.
                (_, 35 | 83 | 85 | 87 | 91 | 93 | 99..=109 | 139..=149) => (BODY, SATIN),
                // Screens and dials.
                (_, 23 | 25 | 27 | 133) => (BODY, Look::plain([13, 15, 19], 25)),
                _ => (BODY, Look::plain([34, 35, 38], 175)),
            })
        }),
        cuts: Vec::new(),
        extras: Box::new(|parts| {
            propel(parts);
            badge(parts, Maker::Verrani, vec2(0.0, 0.66), Vec3::NEG_Z, 0.06);
            lid(parts, &[(-3.05, 0.86), (0.0, 0.94), (2.2, 1.02), (3.35, 1.16)], 0.12);
        }),
        other: Some(Other {
            class: Class::Boat,
            seat: [vec3(0.215, 1.36, -1.42), vec3(0.215, 0.462, -1.44)],
            fork: [Vec3::ZERO; 2],
            motors: MOTORS.to_vec(),
            off: 0.003,
        }),
    }
}

/// A jukung: the outrigger canoe that fishermen have here. Its model came without a motor,
/// so it gets one of those of the inflatable, on a board at its side.
pub fn camar(folder: &Path) -> Result<Recipe, String> {
    /// How large that motor is now, and where the middle of its clamp is.
    const SIZE: f32 = 0.8;
    const CLAMP: Vec3 = vec3(-0.66, 0.47, -2.45);
    /// Where a hand holds the tiller.
    const GRIP: Vec3 = vec3(-0.44, 0.83, -1.92);
    let lender = read(&folder.join("ricciola"))?;
    let mut lent = Parts::default();
    for (island, mut faces) in apart(&lender, &RICCIOLA) {
        if let Some((home, look)) = outboard(island.piece) {
            faces.iter_mut().for_each(|it| it.look = look);
            lent.of(home).extend(faces);
        }
    }
    propel(&mut lent);
    let mut motor = std::mem::take(lent.of((Role::Motor, 0)));
    for point in motor.iter_mut().flat_map(|it| &mut it.points) {
        point.at = (point.at - MOTORS[0]) * SIZE + CLAMP;
    }
    Ok(Recipe {
        name: "Segara Camar",
        stand: Stand::new(Vec3::X, 1.15, false),
        body: [vec3(-0.65, 0.0, -3.06), vec3(0.65, 0.66, 3.06)],
        cabin: [vec3(-0.30, 0.66, -3.02), vec3(0.30, 0.86, -2.40)],
        pictures: vec![signs(), Picture::of("Boat_inner", 1024)],
        sort: Box::new(|it| {
            Some(match (it.material, it.piece) {
                ("Boat_inner", _) => (BODY, WOOD),
                ("Tali", _) => (BODY, ROPE),
                ("Boar_Luar_Strip", _) => (BODY, Look::plain([28, 74, 186], 120)),
                (_, "Object_7") => (BODY, Look { rough: 115, ..PAINT }),
                // Its benches are of wood as well, but not its beams and floats.
                _ if it.high.x < 0.64 && it.count > 1000 => (BODY, WOOD),
                _ => (BODY, Look::plain([226, 224, 214], 130)),
            })
        }),
        cuts: Vec::new(),
        extras: Box::new(move |parts| {
            let faces = parts.of(BODY);
            // Two planks across the stern, and the board between their ends.
            for z in [-2.56, -2.36] {
                let y = 0.80 - 0.35 * (z + 2.56);
                block(faces, vec3(-0.90, y, z - 0.045), vec3(0.36, y + 0.035, z + 0.045), WOOD);
            }
            block(faces, vec3(-0.88, 0.28, -2.425), vec3(-0.44, 0.80, -2.385), WOOD);
            // The grain of the wood runs along the boat.
            for point in faces.iter_mut().filter(|it| it.look == WOOD).flat_map(|it| &mut it.points) {
                let along = if point.normal.y.abs() > 0.5 { point.at.x } else { point.at.y };
                point.uv = vec2(0.5 + along / 1.5, 0.5 + point.at.z / 6.4);
            }
            lid(parts, &[(-2.45, 0.74), (-2.2, 0.66), (-1.5, 0.55), (0.0, 0.52), (1.5, 0.55), (2.2, 0.66), (2.45, 0.74)], 0.02);
            let own = parts.of((Role::Motor, 0));
            own.extend(motor.iter().copied());
            rod(own, CLAMP + vec3(0.0, 0.26, 0.06), GRIP - 0.30 * (GRIP - CLAMP - vec3(0.0, 0.26, 0.06)).normalize(), 0.016, STEEL);
            rod(own, GRIP - 0.31 * (GRIP - CLAMP - vec3(0.0, 0.26, 0.06)).normalize(), GRIP + vec3(0.02, 0.01, 0.06), 0.021, BLACK);
        }),
        other: Some(Other {
            class: Class::Boat,
            seat: [vec3(0.0, 0.592, -2.02), vec3(0.0, 0.06, -1.38)],
            fork: [GRIP, Vec3::Z],
            motors: vec![CLAMP],
            off: 0.0025,
        }),
    })
}

/// The wood inside the jukung.
const WOOD: Look = Look { stuff: stuff::PLAIN, tint: [198, 170, 142], rough: 235, metal: 0, picture: Some(1) };

/// A round rod from one place to another.
pub fn rod(faces: &mut Vec<Face>, from: Vec3, to: Vec3, radius: f32, look: Look) {
    const SIDES: usize = 12;
    let along = (to - from).normalize();
    let (right, up) = along.any_orthonormal_pair();
    let out = |side: usize| {
        let turn = side as f32 / SIDES as f32 * std::f32::consts::TAU;
        right * turn.cos() + up * turn.sin()
    };
    let point = |at: Vec3, normal: Vec3| Point { at, normal, uv: Vec2::ZERO };
    for side in 0..SIDES {
        let (one, other) = (out(side), out(side + 1));
        let corners = [(from, one), (from, other), (to, other), (to, one)].map(|(end, it)| point(end + radius * it, it));
        let [a, b, c, d] = corners;
        faces.extend([[a, b, c], [a, c, d]].map(|points| Face { points, look }));
        for (end, way, [one, other]) in [(from, -along, [other, one]), (to, along, [one, other])] {
            let points = [end, end + radius * one, end + radius * other].map(|at| point(at, way));
            faces.push(Face { points, look });
        }
    }
}
