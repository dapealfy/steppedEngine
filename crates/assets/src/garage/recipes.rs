//! What becomes of each of the downloaded cars. All places are in metres, with the
//! car on the road: x to the left, y up and z ahead.

use glam::{Vec2, Vec3, Vec4, vec2, vec3};

use super::signs::Maker;
use super::*;

pub struct Recipe {
    pub name: &'static str,
    pub stand: Stand,
    /// Two corners of its body below the windows and of its cabin.
    pub body: [Vec3; 2],
    pub cabin: [Vec3; 2],
    /// The first one is always the sheet with plates.
    pub pictures: Vec<Picture>,
    /// Which part a piece belongs to and how it looks. Nothing for what is left out.
    #[allow(clippy::type_complexity)]
    pub sort: Box<dyn Fn(&Island<'_>) -> Option<(Home, Look)>>,
    pub cuts: Vec<Cut>,
    /// Adds what the model lacks, once it is sorted.
    pub extras: Box<dyn Fn(&mut Parts)>,
    /// What there is to say about it if it is no car.
    pub other: Option<Other>,
}

/// A scooter, a boat or a helicopter. Its places count like those of its recipe.
pub struct Other {
    pub class: Class,
    /// Where whoever rides it has their hips, and the middle between their feet.
    pub seat: [Vec3; 2],
    /// A place on the axis that the handlebars turn around, and which way that points. The lower
    /// end of the stick of a helicopter.
    pub fork: [Vec3; 2],
    /// What each outboard motor turns around, and the lever that lifts a helicopter.
    pub motors: Vec<Vec3>,
    /// Its model has more triangles than anybody could see. Some are left out, but nothing
    /// moves by more than this, in metres.
    pub off: f32,
}

/// A car by the folder that its file lies in, and what makes a recipe for it. That gets
/// the folder with all of them as well.
pub struct Source {
    pub folder: &'static str,
    /// Its model is our own, and part of the repository.
    pub ours: bool,
    #[allow(clippy::type_complexity)]
    pub recipe: Box<dyn Fn(&model::Model, &Path) -> Result<Recipe, String>>,
}

/// The sheet with plates, the badge and the name of the maker.
pub const SIGNS: usize = 0;
/// Pieces that a door takes along, but that come in one with other things.
pub const INSIDE: Home = (Role::Body, 1);

pub const BONNET: Home = (Role::Bonnet, 0);
pub const BOOT: Home = (Role::Boot, 0);
pub const FLAP: Home = (Role::Flap, 0);
pub const FRONT: Home = (Role::FrontBumper, 0);
pub const BACK: Home = (Role::BackBumper, 0);
pub const PANE: Home = (Role::Pane, 0);
pub const STEERING: Home = (Role::SteeringWheel, 0);

/// Every car, in the order in which the game has them.
pub fn all() -> Vec<Source> {
    let own = |folder, recipe: fn() -> Recipe| Source { folder, ours: false, recipe: Box::new(move |_, _| Ok(recipe())) };
    let mut all = vec![own("rimba", rimba), own("penyu", penyu), own("semut", semut), own("jalak", jalak)];
    all.extend(alike::PLANS.iter().map(|plan| Source {
        folder: plan.folder,
        ours: false,
        recipe: Box::new(move |model, _| alike::recipe(plan, model)),
    }));
    all.extend([own("lebah", others::lebah), own("torsk", others::torsk), own("ricciola", others::ricciola)]);
    all.push(Source { folder: "camar", ours: false, recipe: Box::new(|_, folder| others::camar(folder)) });
    all.extend([own("rimba", police::rimba), own("lebah", police::lebah), Source { ours: true, ..own("elang", police::elang) }]);
    all.push(Source { ours: true, ..own("elang", charter::elang) });
    all
}

pub fn signs() -> Picture {
    Picture { side: 1024, from: From::Own(signs::draw), rings: &[], grey: false }
}

/// The wheel that a piece is part of, by where it is.
pub fn wheel(it: &Island<'_>) -> Home {
    (Role::Wheel(2 * u8::from(it.middle().z < 0.0) + it.side()), 0)
}

/// Lamps have numbers: in front from 0 and behind from 2, the left one first. What
/// lies in front of them has ten more.
pub fn lamp(it: &Island<'_>) -> u8 {
    2 * u8::from(it.middle().z < 0.0) + it.side()
}

/// Planes around an outline on the side of a car, each place as z and y, for all
/// that is at least this far out on one side.
pub fn beside(side: f32, from: f32, corners: &[(f32, f32)]) -> Vec<Vec4> {
    let corners: Vec<Vec3> = corners.iter().map(|&(z, y)| vec3(0.0, y, z)).collect();
    let mut planes = outline(Vec3::X, &corners);
    planes.push(beyond(Vec3::X * side, from));
    planes
}

/// The same in an outline that is the same on both sides, whose left half is given as
/// x and one of the other two.
pub fn mirrored(along: Vec3, half: &[(f32, f32)]) -> Vec<Vec4> {
    let place = |x: f32, other: f32| if along == Vec3::Y { vec3(x, 0.0, other) } else { vec3(x, other, 0.0) };
    let mut corners: Vec<Vec3> = half.iter().map(|&(x, other)| place(x, other)).collect();
    corners.extend(half.iter().rev().filter(|it| it.0 != 0.0).map(|&(x, other)| place(-x, other)));
    outline(along, &corners)
}

/// A compact SUV of 2010, all of one piece.
pub fn rimba() -> Recipe {
    const BELOW: usize = 1;
    const WITHIN: usize = 2;
    const TYRES: usize = 3;
    const LIGHTS: usize = 4;
    fn sort(it: &Island<'_>) -> Option<(Home, Look)> {
        let is = |name: &str| it.piece.contains(name);
        let (side, middle, behind) = (it.side(), it.middle(), it.middle().z < 0.0);
        Some(match it.material {
            "Carbadges_misc_U" | "Numberplates_Misk_U" => return None,
            "RB1c_Tire_1k" => (wheel(it), Look::from(TYRES)),
            "UCB_Lights_and_Glass_Transperent" if is("Headlight") => ((Role::Lamp, 10 + lamp(it)), COVER),
            "UCB_Lights_and_Glass_Transperent" if is("Taillights") => ((Role::Lamp, 10 + lamp(it)), RED_COVER),
            "UCB_Lights_and_Glass_Transperent" => (PANE, GLASS),
            "UCB_Lights_and_Glass" => {
                let stuff = match () {
                    _ if is("blinkers") => stuff::BLINK,
                    _ if is("Brakelights") => stuff::TAIL,
                    _ if is("Reverse") => stuff::BACK,
                    _ => stuff::HEAD,
                };
                let number = if middle.y > 1.3 { 6 } else { lamp(it) };
                ((Role::Lamp, number), Look { rough: 80, metal: 0, ..Look::from(LIGHTS).of(stuff) })
            }
            "UCB_Interiors_2" if is("Steering") => (STEERING, Look::from(WITHIN)),
            "UCB_Interiors_2" => (INSIDE, Look::from(WITHIN)),
            "Urban10_bodymat" => {
                let home = match () {
                    _ if is("Bumper_Front") => FRONT,
                    _ if is("Bumper_Rear") => BACK,
                    _ if it.low.x.abs().max(it.high.x.abs()) > 0.9 => (Role::Mirror, side),
                    _ => BODY,
                };
                (home, PAINT)
            }
            _ => {
                let home = match () {
                    _ if is("Bumper_Front") => FRONT,
                    _ if is("Bumper_Rear") => BACK,
                    _ if it.low.x.abs().max(it.high.x.abs()) > 0.9 => (Role::Mirror, side),
                    // The frame of the window behind, and the bar above the plate.
                    _ if behind && it.low.z < -2.03 && it.high.x > 0.25 && it.low.x < -0.25 && it.low.y > 0.8 => BOOT,
                    _ => BODY,
                };
                (home, Look::from(BELOW))
            }
        })
    }
    let mut cuts = Vec::new();
    for (side, x) in [(0, 1.0), (1, -1.0)] {
        let front = [(-0.137, 0.355), (0.86, 0.355), (0.89, 0.70), (0.835, 1.13), (0.55, 1.29), (0.15, 1.44), (-0.24, 1.475)];
        let back = [(-0.66, 0.355), (-0.137, 0.355), (-0.24, 1.475), (-0.935, 1.475), (-1.19, 0.90), (-0.80, 0.40)];
        for (number, corners) in [(side, &front[..]), (2 + side, &back[..])] {
            cuts.push(Cut { from: BODY, to: (Role::Door, number), planes: beside(x, 0.56, corners) });
            cuts.push(Cut { from: INSIDE, to: (Role::Door, number), planes: beside(x, 0.67, corners) });
        }
    }
    let mut lid = mirrored(Vec3::Y, &[(0.64, 1.0), (0.667, 1.06), (0.612, 1.89), (0.40, 1.985), (0.0, 2.03)]);
    lid.push(beyond(Vec3::Y, 0.866));
    cuts.push(Cut { from: BODY, to: BONNET, planes: lid });
    let mut boot = mirrored(Vec3::Z, &[(0.50, 1.462), (0.543, 1.0), (0.542, 0.70), (0.50, 0.657)]);
    boot.push(beyond(Vec3::NEG_Z, 1.70));
    cuts.push(Cut { from: BODY, to: BOOT, planes: boot });
    Recipe {
        name: "Suryaka Rimba",
        stand: Stand::new(Vec3::X, 1.0, true),
        body: [vec3(-0.85, 0.30, -2.12), vec3(0.85, 1.02, 2.06)],
        cabin: [vec3(-0.65, 1.02, -1.88), vec3(0.65, 1.50, 0.62)],
        pictures: vec![
            signs(),
            Picture::of("UCB_BOTTOM_LT", 1024),
            Picture::of("UCB_Interiors_2", 1024),
            // Letters stand around the tyre, and the rim was golden.
            Picture { rings: &[([0.4146, 0.5855], [0.280, 0.372])], grey: true, ..Picture::of("RB1c_Tire_1k", 1024) },
            Picture::of("UCB_Lights_and_Glass", 1024),
        ],
        sort: Box::new(sort),
        cuts,
        extras: Box::new(|parts| {
            plate(parts, 0, vec2(0.0, 0.455), Vec3::Z);
            plate(parts, 0, vec2(0.0, 0.775), Vec3::NEG_Z);
            badge(parts, Maker::Suryaka, vec2(0.0, 0.727), Vec3::Z, 0.045);
            bay(parts, vec3(-0.60, 0.45, 1.13), vec3(0.60, 0.83, 1.93));
        }),
        other: None,
    }
}

/// A bemo: a tiny bus, high and narrow, whose engine sits below the seats.
fn penyu() -> Recipe {
    const BODYWORK: usize = 1;
    const TRIMS: usize = 2;
    const LIGHTS: usize = 3;
    const FRAME: usize = 4;
    const TYRES: usize = 5;
    fn sort(it: &Island<'_>) -> Option<(Home, Look)> {
        let is = |name: &str| it.piece.starts_with(name);
        let side = it.side();
        let shell = Look::from(BODYWORK).of(stuff::PAINT);
        Some(match it.material {
            "Wheel" => (wheel(it), Look::from(TYRES)),
            "Windows" => (PANE, GLASS),
            // The springs in front, which nobody ever sees.
            "suspension" if is("Suspension.001") => return None,
            "suspension" => (BODY, Look::from(FRAME)),
            // Several sheets of glass lie one on the other.
            "Lights" if is("Lights.004") || is("Lights.007") => return None,
            "Lights" if is("Lights.008") => ((Role::Lamp, 10 + lamp(it)), COVER),
            "Lights" => {
                let number = if is("Lights.001") { 4 + side } else if is("Lights.002") { 6 } else { lamp(it) };
                ((Role::Lamp, number), Look { metal: 0, ..Look::from(LIGHTS).of(LAMPS) })
            }
            "Trims" if is("Trims.002") || is("Trims.003") => ((Role::Mirror, side), Look::from(TRIMS)),
            "Trims" => (BODY, Look::from(TRIMS)),
            _ if is("BlackStuff") => match it.count {
                332 => (STEERING, Look::from(BODYWORK)),
                // What covers the doors from within.
                121 => (INSIDE, Look::from(BODYWORK)),
                _ => (BODY, Look::from(BODYWORK)),
            },
            _ => {
                let home = match it.count {
                    463 => (Role::Door, side),
                    342 => (Role::Door, 2 + side),
                    876 => BOOT,
                    2224 => FRONT,
                    1173 => BACK,
                    _ => BODY,
                };
                (home, shell)
            }
        })
    }
    let mut cuts = Vec::new();
    for (side, x) in [(0, 1.0), (1, -1.0)] {
        for (number, from, to) in [(side, 0.385, 1.44), (2 + side, -0.71, 0.385)] {
            let corners = [(from, 0.2), (to, 0.2), (to, 1.62), (from, 1.62)];
            cuts.push(Cut { from: INSIDE, to: (Role::Door, number), planes: beside(x, 0.5, &corners) });
        }
    }
    Recipe {
        name: "Suryaka Penyu",
        stand: Stand::new(Vec3::NEG_X, 1.0, true),
        body: [vec3(-0.70, 0.32, -1.69), vec3(0.70, 1.06, 1.68)],
        cabin: [vec3(-0.60, 1.06, -1.52), vec3(0.60, 1.83, 1.16)],
        pictures: vec![
            signs(),
            Picture::painted("Body", 1024, Painted::Blue([30, 62, 98])),
            Picture::of("Trims", 512),
            Picture::of("Lights", 512),
            Picture::of("suspension", 512),
            Picture::of("Wheel", 1024),
        ],
        sort: Box::new(sort),
        cuts,
        extras: Box::new(|parts| {
            plate(parts, 1, vec2(0.0, 0.495), Vec3::Z);
            plate(parts, 1, vec2(0.0, 0.745), Vec3::NEG_Z);
        }),
        other: None,
    }
}

/// A small pickup whose cab stands over the front wheels.
fn semut() -> Recipe {
    const BODYWORK: usize = 1;
    const TYRES: usize = 2;
    const GLAZED: usize = 3;
    fn sort(it: &Island<'_>) -> Option<(Home, Look)> {
        let (side, middle) = (it.side(), it.middle());
        let shell = Look::from(BODYWORK).of(stuff::PAINT);
        Some(match it.material {
            // The spare wheel hangs below the bed.
            "blinn2SG" if middle.x.abs() < 0.35 => (BODY, Look::from(TYRES)),
            "blinn2SG" => (wheel(it), Look::from(TYRES)),
            "blinn1SG" if middle.x.abs() > 0.66 => ((Role::Mirror, side), Look::from(GLAZED)),
            "blinn1SG" if it.count > 100 && middle.y > 1.4 => (BODY, Look::from(GLAZED)),
            "blinn1SG" if middle.y > 1.0 => (PANE, GLASS),
            "blinn1SG" => {
                let number = if it.low.z > 1.0 && middle.y < 0.65 { 4 + side } else { lamp(it) };
                ((Role::Lamp, number), Look { metal: 0, ..Look::from(GLAZED).of(LAMPS) })
            }
            _ => match it.count {
                134 => return None,
                390 => (FRONT, shell),
                406 => (STEERING, Look::from(BODYWORK)),
                _ => (BODY, shell),
            },
        })
    }
    let mut cuts = Vec::new();
    for (side, x) in [(0, 1.0), (1, -1.0)] {
        let corners =
            [(0.345, 0.54), (0.60, 0.54), (1.25, 0.62), (1.45, 0.87), (1.46, 1.14), (1.15, 1.55), (1.0, 1.655), (0.85, 1.69), (0.345, 1.69)];
        cuts.push(Cut { from: BODY, to: (Role::Door, side), planes: beside(x, 0.50, &corners) });
    }
    let planes = vec![beyond(Vec3::NEG_Z, 1.645), beyond(Vec3::Y, 0.655)];
    cuts.push(Cut { from: BODY, to: FLAP, planes });
    Recipe {
        name: "Suryaka Semut",
        stand: Stand::new(Vec3::Z, 1.7, false),
        body: [vec3(-0.675, 0.36, -1.67), vec3(0.675, 0.94, 1.64)],
        cabin: [vec3(-0.60, 0.94, 0.34), vec3(0.60, 1.73, 1.36)],
        pictures: vec![
            signs(),
            Picture::painted("lambert2SG", 2048, Painted::Bright(188, [0.40, 0.66])),
            Picture::of("blinn2SG", 1024),
            Picture::of("blinn1SG", 512),
        ],
        sort: Box::new(sort),
        cuts,
        extras: Box::new(|parts| {
            plate(parts, 2, vec2(0.0, 0.47), Vec3::Z);
            plate(parts, 2, vec2(0.0, 0.50), Vec3::NEG_Z);
            name(parts, vec2(0.0, 0.765), 0.062, Vec3::Z);
        }),
        other: None,
    }
}

/// A family car with three rows of seats, made of many pieces.
fn jalak() -> Recipe {
    fn sort(it: &Island<'_>) -> Option<(Home, Look)> {
        let is = |name: &str| it.piece.starts_with(name);
        let (side, middle) = (it.side(), it.middle());
        let ahead = middle.z > 0.0;
        let black = Look::plain([22, 22, 23], 150);
        let cloth = Look::plain([112, 103, 90], 230);
        // Wheels: all that lies around their axles, but not the brakes' callipers.
        let axle = if ahead { 1.731 } else { -1.018 };
        // So high above the road they are, which has nothing to do with π.
        #[allow(clippy::approx_constant)]
        let high = 0.318;
        let near = middle.x.abs() > 0.68 && vec2(middle.z - axle, middle.y - high).length() < 0.30;
        let round = (it.high.y - it.low.y) < 0.66 && (it.high.z - it.low.z) < 0.66 && it.high.y < 0.66;
        Some(match it.material {
            "caliper" => return None,
            "Ban.007" => (wheel(it), RUBBER),
            "disc" => (wheel(it), STEEL),
            _ if it.material.starts_with("SILVERRIM") && near && round => (wheel(it), ALLOY),
            // Springs and struts with far more triangles than anyone could see.
            "BLACK" if it.count > 5000 => return None,
            "Windows" => (PANE, GLASS),
            "windows2" => (if is("glass.002") { BOOT } else { BODY }, black),
            "Material.004" => return None,
            "STEERPLAST" => (STEERING, Look::plain([30, 30, 31], 170)),
            "Material.007" => (STEERING, Look::plain([88, 88, 90], 110)),
            "mica_lampu" => ((Role::Lamp, 10 + lamp(it)), if ahead { COVER } else { Look::new(stuff::TAIL, [150, 10, 12], 40, 0) }),
            "LAMPU" | "LAMPU.001" | "LAMPU.002" | "LAMP" | "innerside_lamp" => return lamps(it),
            "SILVERRIM.002" => ((Role::Lamp, lamp(it)), CHROME),
            "crome" | "crome.001" if is("Cylinder") || is("paint.009") => return None,
            "crome" | "crome.001" => {
                // The exhaust below, and otherwise trim that goes with its door or lid.
                let mirror = middle.x.abs() > 0.8 && middle.y > 1.1;
                (if mirror { (Role::Mirror, side) } else { BODY }, if middle.y < 0.4 { STEEL } else { CHROME })
            }
            "unknown" => (if middle.x.abs() > 0.7 { (Role::Mirror, side) } else { BODY }, Look::new(stuff::PLAIN, [120, 126, 132], 18, 255)),
            "INTERIOR" => (INSIDE, cloth),
            "INTERIOR.001" | "INTERIOR.003" => (INSIDE, Look::plain([150, 141, 124], 220)),
            "pAINT.005" => (FRONT, black),
            "pAINT.004" => (FRONT, black),
            "Ram_bar" => (BACK, Look::plain([18, 18, 19], 110)),
            _ if it.material.starts_with("SILVERRIM") => (BODY, STEEL),
            // The bars of its grille stood upright. Slivers lie below the doors.
            "BLACK" if is("Cube.095") => return None,
            "pAINT" if it.count == 2 => return None,
            "pAINT" => {
                let home = match () {
                    _ if is("paint.003") => (Role::Door, 2 + side),
                    _ if is("paint.004") => (Role::Door, side),
                    _ if is("paint.052") => FRONT,
                    _ if is("paint.016") => BACK,
                    _ if is("paint.011") || is("paint.007") || is("Cube.121") => BONNET,
                    _ if is("paint.013") || is("boot trim") || is("paint.010") || is("paint.047") => BOOT,
                    _ => BODY,
                };
                (home, PAINT)
            }
            _ if is("Cylinder.005") => return None,
            _ if is("Cube.018") => (BACK, black),
            _ if is("paint.049") || is("Cube.050") || is("paint.046") => (FRONT, black),
            _ => (BODY, black),
        })
    }
    /// What lies behind the covers of its lamps, by where it is.
    fn lamps(it: &Island<'_>) -> Option<(Home, Look)> {
        let is = |name: &str| it.piece.starts_with(name);
        let home = (Role::Lamp, lamp(it));
        let white = Look::new(stuff::HEAD, [236, 238, 240], 40, 0);
        let red = Look::new(stuff::TAIL, [168, 12, 14], 50, 0);
        let orange = Look::new(stuff::BLINK, [214, 104, 10], 50, 0);
        Some(match () {
            // Repeaters on the mirrors, and lamps in the bumpers.
            _ if is("Cube.027") || is("Cube.111") => ((Role::Mirror, it.side()), orange),
            _ if is("Cube.033") => ((Role::Lamp, 4 + it.side()), white),
            _ if is("Cube.066") => ((Role::Lamp, 6 + it.side()), red),
            _ if is("Cube.081") => ((Role::Lamp, 8), red),
            _ if is("Cube.047") => return None,
            _ if is("Cube.072") => (home, orange),
            _ if is("Cube.004") || is("Cube.068") => (home, CHROME),
            _ if is("Cube.011") || is("Cube.031") || is("Cube.075") => (home, white),
            _ => (home, red),
        })
    }
    let mut cuts = Vec::new();
    for (side, x) in [(0, 1.0), (1, -1.0)] {
        for (number, from, to) in [(side, 0.20, 1.24), (2 + side, -0.62, 0.20)] {
            let corners = [(from, 0.36), (to, 0.36), (to, 1.13), (from, 1.16)];
            cuts.push(Cut { from: INSIDE, to: (Role::Door, number), planes: beside(x, 0.74, &corners) });
        }
    }
    Recipe {
        name: "Suryaka Jalak",
        stand: Stand::new(Vec3::NEG_Z, 0.03665, false),
        body: [vec3(-0.86, 0.30, -1.98), vec3(0.86, 1.12, 2.46)],
        cabin: [vec3(-0.66, 1.12, -1.78), vec3(0.66, 1.68, 1.02)],
        pictures: vec![signs()],
        sort: Box::new(sort),
        cuts,
        extras: Box::new(|parts| {
            slats(parts, &[(0.700, 0.385), (0.732, 0.40), (0.764, 0.415), (0.796, 0.43)], SATIN);
            plate(parts, 3, vec2(0.0, 0.52), Vec3::Z);
            plate(parts, 3, vec2(0.0, 0.885), Vec3::NEG_Z);
            badge(parts, Maker::Suryaka, vec2(0.0, 0.79), Vec3::Z, 0.055);
            badge(parts, Maker::Suryaka, vec2(0.0, 1.10), Vec3::NEG_Z, 0.045);
            bay(parts, vec3(-0.60, 0.50, 1.62), vec3(0.60, 0.92, 2.30));
        }),
        other: None,
    }
}

/// How far out the surface of a part is at a place, seen from its front or back, and
/// which way it faces there. The place is x and y.
pub fn surface(faces: &[Face], at: Vec2, out: Vec3) -> Option<(f32, Vec3)> {
    let mut best: Option<(f32, Vec3)> = None;
    for face in faces.iter().filter(|it| it.look.stuff != stuff::GLASS) {
        let [a, b, c] = face.points.map(|it| it.at.truncate());
        let area = (b - a).perp_dot(c - a);
        if area.abs() < 1e-9 {
            continue;
        }
        let shares = [(b - at).perp_dot(c - at) / area, (c - at).perp_dot(a - at) / area, (a - at).perp_dot(b - at) / area];
        if shares.iter().any(|&it| it < -1e-4) {
            continue;
        }
        let mix = |value: fn(&Point) -> Vec3| (0..3).map(|it| value(&face.points[it]) * shares[it]).sum::<Vec3>();
        let far = mix(|it| it.at).z * out.z;
        if best.is_none_or(|it| it.0 < far) {
            let normal = mix(|it| it.normal).normalize_or(out);
            best = Some((far, if normal.dot(out) < 0.0 { -normal } else { normal }));
        }
    }
    best
}

/// The part that sticks out the furthest at a place, seen from the front or the back,
/// and how far.
fn foremost(parts: &Parts, at: Vec2, out: Vec3) -> Option<(Home, f32)> {
    let solid = parts.0.iter().filter(|it| !matches!(it.0.0, Role::Pane | Role::Lamp));
    let far = solid.filter_map(|(home, faces)| Some((*home, surface(faces, at, out)?.0)));
    far.max_by(|a, b| a.1.total_cmp(&b.1))
}

/// A sheet over the foremost part at a place that takes its picture from an area of the
/// one that its look names. It follows the surface, or lies flat, this far above what sticks out the most.
pub fn stick(parts: &mut Parts, area: signs::Area, at: Vec2, size: Vec2, out: Vec3, look: Look, flat: Option<f32>) {
    let Some((home, _)) = foremost(parts, at, out) else { return };
    let (across, down) = (24, 6);
    let right = Vec3::Y.cross(out);
    let place = |i: usize, j: usize| {
        let share = vec2(i as f32 / across as f32, j as f32 / down as f32);
        let offset = (share - 0.5) * size;
        (share, at + vec2(right.x * offset.x, -offset.y))
    };
    let places = || (0..=down).flat_map(|j| (0..=across).map(move |i| (i, j)));
    // Nothing of any part may stick through a flat one: no surface and no corner.
    let covers = |it: &Vec3| (it.truncate() - at).abs().cmple(0.5 * size).all();
    let solid = parts.0.iter().filter(|it| !matches!(it.0.0, Role::Pane | Role::Lamp)).flat_map(|it| &it.1);
    let corners = solid.flat_map(|it| it.points.map(|it| it.at)).filter(covers).map(|it| it.z * out.z);
    let surfaces = places().filter_map(|(i, j)| Some(foremost(parts, place(i, j).1, out)?.1));
    let top = surfaces.chain(corners).fold(f32::MIN, f32::max);
    let faces = parts.of(home);
    let found: Vec<Option<(f32, Vec3)>> = places().map(|(i, j)| surface(faces, place(i, j).1, out)).collect();
    let [left, up, end, low] = area;
    let points: Vec<Point> = places()
        .zip(found)
        .map(|((i, j), found)| {
            let (share, spot) = place(i, j);
            let (far, normal) = match flat {
                Some(over) => (top + over, out),
                None => found.map_or((top, out), |(far, normal)| (far + 0.0025, normal)),
            };
            let uv = vec2(left + (end - left) * share.x, up + (low - up) * share.y);
            Point { at: spot.extend(far * out.z), normal, uv }
        })
        .collect();
    for j in 0..down {
        for i in 0..across {
            let [a, b, c, d] = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|(i, j)| points[j * (across + 1) + i]);
            faces.push(Face { points: [a, c, b], look });
            faces.push(Face { points: [a, d, c], look });
        }
    }
}

/// Number plates are 43 cm wide.
pub fn plate(parts: &mut Parts, number: usize, at: Vec2, out: Vec3) {
    let size = vec2(0.43, 0.43 / signs::PLATE);
    stick(parts, signs::plate(number), at, size, out, Look::from(SIGNS), Some(0.006));
}

/// The name of the maker with letters of this height, on the paint of the car.
pub fn name(parts: &mut Parts, at: Vec2, height: f32, out: Vec3) {
    let high = height / 0.6;
    let look = Look::from(SIGNS).of(stuff::PAINT);
    stick(parts, signs::MAKER, at, vec2(high * signs::NAME, high), out, look, None);
}

/// Bars across a grille that follow it from side to side: how high each of them is, and
/// how far it reaches to the left and the right.
pub fn slats(parts: &mut Parts, bars: &[(f32, f32)], look: Look) {
    /// How high and how deep a bar is, and how far it stands out.
    const SIZE: Vec3 = vec3(0.0, 0.010, 0.024);
    const OUT: f32 = 0.014;
    for &(height, half) in bars {
        let places = (0..=20).map(|it| vec2(half * (it as f32 / 10.0 - 1.0), height));
        let found: Vec<(Home, Vec3)> = places
            .filter_map(|at| foremost(parts, at, Vec3::Z).map(|(home, far)| (home, at.extend(far + OUT))))
            .collect();
        let Some(&(home, _)) = found.get(found.len() / 2) else { continue };
        let faces = parts.of(home);
        // Which way it faces at each place, across what lies on both sides of that.
        let last = found.len() - 1;
        let front = |it: usize| {
            let along = found[(it + 2).min(last)].1 - found[it.saturating_sub(2)].1;
            Vec3::Y.cross(along).with_y(0.0).normalize_or(Vec3::Z) * -along.x.signum()
        };
        for it in 0..last {
            let ends = [it, it + 1].map(|it| (found[it].1, front(it)));
            let up = Vec3::Y * 0.5 * SIZE.y;
            // Its front leans back, so that it shines in the light of the sky.
            let mut side = |from: fn(Vec3, Vec3) -> [Vec3; 2], normal: fn(Vec3) -> Vec3| {
                let [a, b] = ends.map(|(at, front)| from(-front * SIZE.z, up).map(|off| Point { at: at + off, normal: normal(front).normalize(), uv: Vec2::ZERO }));
                faces.push(Face { points: [a[0], b[0], b[1]], look });
                faces.push(Face { points: [a[0], b[1], a[1]], look });
            };
            side(|back, up| [-up, up + 0.2 * back], |front| front + 0.5 * Vec3::Y);
            side(|back, up| [up + 0.2 * back, up + back], |_| Vec3::Y);
            side(|back, up| [-up + back, -up], |_| Vec3::NEG_Y);
        }
    }
}

/// The badge of a maker: a flat dome this large, that leans as far as what it is on.
pub fn badge(parts: &mut Parts, maker: Maker, at: Vec2, out: Vec3, radius: f32) {
    let Some((home, _)) = foremost(parts, at, out) else { return };
    let faces = parts.of(home);
    let around: Vec<Vec2> = (0..=32).map(|it| Vec2::from_angle(it as f32 / 32.0 * std::f32::consts::TAU)).collect();
    let spots = [0.95, 0.5].into_iter().flat_map(|share| around[1..].iter().map(move |it| *it * share * radius));
    let spots: Vec<(Vec2, f32)> = spots.filter_map(|it| Some((it, surface(faces, at + it, out)?.0))).collect();
    if spots.is_empty() {
        return;
    }
    // The plane through all of these places, moved out until nothing sticks through it.
    let far = spots.iter().map(|it| it.1).sum::<f32>() / spots.len() as f32;
    let (rise, wide) = spots.iter().fold((Vec2::ZERO, Vec2::ZERO), |(rise, wide), it| (rise + it.0 * (it.1 - far), wide + it.0 * it.0));
    let rise = rise / wide.max(Vec2::splat(1e-9));
    let top = far + spots.iter().map(|it| it.1 - far - it.0.dot(rise)).fold(0.0, f32::max);
    let out = vec3(-rise.x, -rise.y, out.z).normalize();
    let middle = at.extend(top * out.z.signum());
    let right = Vec3::Y.cross(out).normalize();
    let up = out.cross(right);
    let [from, upper, to, lower] = signs::badge(maker);
    let (centre, half) = (vec2(0.5 * (from + to), 0.5 * (upper + lower)), 0.5 * (to - from));
    let ring = |share: f32, over: f32, lean: f32| {
        around.iter().map(move |it| {
            let aside = right * it.x + up * it.y;
            Point {
                at: middle + aside * share * radius + out * over,
                normal: (out + aside * lean).normalize(),
                uv: centre + vec2(it.x, -it.y) * share * half * 0.985,
            }
        })
    };
    let rings: Vec<Vec<Point>> =
        [(1.0, -0.002, 1.2), (0.96, 0.006, 0.6), (0.6, 0.008, 0.12), (0.001, 0.009, 0.0)].map(|(a, b, c)| ring(a, b, c).collect()).into();
    let look = Look::from(SIGNS);
    for pair in rings.windows(2) {
        for step in 0..32 {
            let [a, b, c, d] = [pair[0][step], pair[0][step + 1], pair[1][step + 1], pair[1][step]];
            faces.push(Face { points: [a, b, c], look });
            faces.push(Face { points: [a, c, d], look });
        }
    }
}

/// What one sees through open doors of a car that has nothing below its windows: a floor
/// with a tunnel along it, seats and what lines the doors. `low` says how far to the side
/// that reaches, how high the floor is and where it ends behind, and `high` how far to the
/// side the seats are, how high the windows begin and where the floor ends ahead.
pub fn furnish(parts: &mut Parts, low: Vec3, high: Vec3) {
    let (dark, cloth) = (Look::plain([25, 25, 27], 215), Look::plain([44, 45, 49], 235));
    let (wide, floor, back) = low.into();
    let (aside, belt, front) = high.into();
    let faces = parts.of(BODY);
    let at = |x: f32, y: f32, z: f32| vec3(x, y, z);
    sheet(faces, [at(-wide, floor, back), at(wide, floor, back), at(wide, floor, front), at(-wide, floor, front)], Vec3::Y, dark);
    sheet(faces, [at(-wide, floor, front), at(wide, floor, front), at(wide, belt, front), at(-wide, belt, front)], Vec3::NEG_Z, dark);
    sheet(faces, [at(-wide, floor, back), at(wide, floor, back), at(wide, belt, back), at(-wide, belt, back)], Vec3::Z, dark);
    block(faces, at(-0.09, floor, back), at(0.09, floor + 0.15, front), dark);
    block(faces, at(-wide, belt - 0.14, front - 0.26), at(wide, belt - 0.02, front), dark);
    for side in [-1.0, 1.0] {
        let middle = side * aside;
        // Its cushion, and its back up to where the model has one.
        block(faces, at(middle - 0.23, floor + 0.04, -0.40), at(middle + 0.23, floor + 0.24, 0.12), cloth);
        block(faces, at(middle - 0.22, floor + 0.10, -0.52), at(middle + 0.22, belt + 0.02, -0.38), cloth);
    }
    for (home, faces) in parts.0.iter_mut().filter(|it| it.0.0 == Role::Door) {
        let side = if home.1 % 2 == 0 { 1.0 } else { -1.0 };
        let (from, to) = bounds(&*faces);
        // Just inside the thinnest place of its skin below the window.
        let points = faces.iter().flat_map(|it| it.points.map(|it| it.at)).filter(|it| it.y < belt - 0.05 && it.y > from.y + 0.10);
        let deep = points.map(|it| it.x * side).fold(f32::MAX, f32::min).max(0.5) - 0.012;
        let (one, other) = (vec3(side * deep, from.y + 0.05, from.z + 0.04), vec3(side * deep, belt - 0.01, to.z - 0.04));
        let corners = [one, one.with_z(other.z), other, other.with_z(one.z)];
        sheet(faces, corners, Vec3::X * -side, dark);
        // The rest for an arm.
        let rest = belt - 0.24;
        let [a, b] = [side * (deep - 0.055), side * deep];
        block(faces, vec3(a.min(b), rest, one.z + 0.12), vec3(a.max(b), rest + 0.05, one.z + 0.55), cloth);
    }
}

/// A steering wheel with three spokes around this place, for cars that came without.
pub fn steer(parts: &mut Parts, at: Vec3) {
    const RADIUS: f32 = 0.175;
    const THICK: f32 = 0.014;
    let dark = Look::plain([27, 27, 28], 165);
    // Its column leads ahead and down from the driver.
    let ahead = vec3(0.0, -0.42, 0.91).normalize();
    let (right, up) = (Vec3::X, ahead.cross(Vec3::X));
    let faces = parts.of(STEERING);
    let ring = |turn: usize, round: usize| {
        let (turn, round) = (turn as f32 / 32.0 * std::f32::consts::TAU, round as f32 / 8.0 * std::f32::consts::TAU);
        let out = right * turn.cos() + up * turn.sin();
        let normal = out * round.cos() + ahead * round.sin();
        Point { at: at + out * RADIUS + normal * THICK, normal, uv: Vec2::ZERO }
    };
    for (turn, round) in (0..32).flat_map(|turn| (0..8).map(move |round| (turn, round))) {
        let [a, b, c, d] = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(i, j)| ring(turn + i, round + j));
        faces.push(Face { points: [a, b, c], look: dark });
        faces.push(Face { points: [a, c, d], look: dark });
    }
    // The hub, the spokes to both sides and down, and the column.
    let mut slab = |middle: Vec3, along: Vec3, half: Vec3| {
        let side = ahead.cross(along);
        let corner = |x: f32, y: f32, z: f32| middle + along * half.x * x + side * half.y * y + ahead * half.z * z;
        for (axis, one, other) in [(Vec3::X, Vec3::Y, Vec3::Z), (Vec3::Y, Vec3::Z, Vec3::X), (Vec3::Z, Vec3::X, Vec3::Y)] {
            for end in [-1.0, 1.0] {
                let place = |a: f32, b: f32| corner_of(corner, axis * end + one * a + other * b);
                let normal = along * axis.x * end + side * axis.y * end + ahead * axis.z * end;
                let mut corners = [place(-1.0, -1.0), place(1.0, -1.0), place(1.0, 1.0), place(-1.0, 1.0)];
                if (corners[1] - corners[0]).cross(corners[2] - corners[0]).dot(normal) < 0.0 {
                    corners.reverse();
                }
                sheet(faces, corners, normal, dark);
            }
        }
    };
    slab(at + ahead * 0.012, right, vec3(0.052, 0.042, 0.016));
    slab(at + ahead * 0.014 - right * 0.105, right, vec3(0.062, 0.014, 0.006));
    slab(at + ahead * 0.014 + right * 0.105, right, vec3(0.062, 0.014, 0.006));
    slab(at + ahead * 0.014 - up * 0.10, up, vec3(0.066, 0.016, 0.006));
    slab(at + ahead * 0.13, right, vec3(0.026, 0.026, 0.11));
}

fn corner_of(corner: impl Fn(f32, f32, f32) -> Vec3, at: Vec3) -> Vec3 {
    corner(at.x, at.y, at.z)
}

/// Four corners one after the other around a flat side.
pub fn sheet(faces: &mut Vec<Face>, corners: [Vec3; 4], normal: Vec3, look: Look) {
    let [a, b, c, d] = corners.map(|at| Point { at, normal, uv: Vec2::ZERO });
    faces.push(Face { points: [a, b, c], look });
    faces.push(Face { points: [a, c, d], look });
}

pub fn block(faces: &mut Vec<Face>, low: Vec3, high: Vec3, look: Look) {
    for (axis, one, other) in [(Vec3::X, Vec3::Y, Vec3::Z), (Vec3::Y, Vec3::Z, Vec3::X), (Vec3::Z, Vec3::X, Vec3::Y)] {
        let size = high - low;
        for (from, normal) in [(low, -axis), (low + size * axis, axis)] {
            let (a, b) = (size * one, size * other);
            sheet(faces, [from, from + a, from + a + b, from + b], normal, look);
        }
    }
}

/// What one sees below an open bonnet: a dark bay with the engine and its cover, the
/// battery, the air filter and the radiator.
pub fn bay(parts: &mut Parts, low: Vec3, high: Vec3) {
    let faces = parts.of(BODY);
    let dark = Look::plain([26, 26, 27], 200);
    let size = high - low;
    let at = |x: f32, y: f32, z: f32| low + size * vec3(x, y, z);
    sheet(faces, [at(0.0, 0.0, 0.0), at(1.0, 0.0, 0.0), at(1.0, 0.0, 1.0), at(0.0, 0.0, 1.0)], Vec3::Y, dark);
    sheet(faces, [at(0.0, 0.0, 0.0), at(1.0, 0.0, 0.0), at(1.0, 1.0, 0.0), at(0.0, 1.0, 0.0)], Vec3::Z, dark);
    for (x, normal) in [(0.0, Vec3::X), (1.0, Vec3::NEG_X)] {
        sheet(faces, [at(x, 0.0, 0.0), at(x, 0.0, 1.0), at(x, 0.8, 1.0), at(x, 1.0, 0.0)], normal, dark);
    }
    block(faces, at(0.26, 0.0, 0.22), at(0.68, 0.62, 0.78), STEEL);
    block(faces, at(0.29, 0.62, 0.27), at(0.65, 0.78, 0.73), Look::plain([34, 34, 36], 120));
    block(faces, at(0.33, 0.78, 0.34), at(0.61, 0.81, 0.66), Look::plain([58, 59, 62], 100));
    block(faces, at(0.75, 0.0, 0.14), at(0.94, 0.66, 0.42), Look::plain([30, 31, 34], 130));
    block(faces, at(0.77, 0.66, 0.17), at(0.80, 0.71, 0.21), STEEL);
    block(faces, at(0.89, 0.66, 0.17), at(0.92, 0.71, 0.21), Look::new(stuff::PLAIN, [150, 24, 20], 120, 0));
    block(faces, at(0.05, 0.0, 0.18), at(0.21, 0.60, 0.52), Look::plain([40, 40, 42], 150));
    block(faces, at(0.08, 0.0, 0.88), at(0.92, 0.80, 0.95), Look::new(stuff::PLAIN, [74, 76, 80], 140, 160));
}
