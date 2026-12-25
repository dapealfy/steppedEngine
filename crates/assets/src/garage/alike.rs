//! Cars by one maker, who builds all of them alike: names say what their pieces and
//! materials are, and where a body is all of one piece, grooves run around its doors
//! and lids. So a look at the pieces tells almost everything that a recipe needs, and
//! a plan only what they don't.

use glam::{Vec2, Vec3, Vec3Swizzles, vec2, vec3};

use super::recipes::{
    BACK, BONNET, BOOT, FLAP, FRONT, INSIDE, PANE, Recipe, STEERING, badge, bay, beside, furnish, mirrored, plate, signs, steer, wheel,
};
use super::signs::Maker;
use super::*;

/// Pieces of a door that others hang together with, such as the rubber around both.
const SHARED: Home = (Role::Body, 2);

/// What the pieces of a car don't tell.
#[derive(Clone, Copy)]
pub struct Plan {
    pub name: &'static str,
    pub folder: &'static str,
    maker: Maker,
    /// Which number plate it has.
    plate: usize,
    /// Which way it looks in its file, if its lamps don't say.
    ahead: Vec3,
    /// What opens at its back: a lid, or a flap as pickups have it.
    back: Option<Home>,
    /// Outlines of its doors as places along the car and up, the front one first, if
    /// nothing else shows where they are.
    doors: &'static [&'static [(f32, f32)]],
    /// The left half of the outline of its bonnet as seen from above, if nothing else shows
    /// it: how far to the left and how far ahead. All above a height belongs to it.
    bonnet: Option<(&'static [(f32, f32)], f32)>,
    /// The same for the lid at its back as seen from behind: how far to the left and how
    /// high, and how far behind its middle that begins.
    lid: Option<(&'static [(f32, f32)], f32)>,
    /// What of its pictures has the colour of the car.
    painted: Painted,
    /// Where lamps are painted on its body, as two corners in the picture.
    lamps: Option<[Vec2; 2]>,
    /// How everything looks that is painted in another colour than the rest.
    second: Look,
    /// Where its plates are ahead and behind if it came without: how far to the left
    /// and how high.
    plates: [Option<Vec2>; 2],
    /// The same for the badges of its maker, and how large they are.
    badges: [Option<Vec3>; 2],
    /// The middle of its steering wheel, if it came without one.
    steering: Option<Vec3>,
    /// The box of its cabin, if its windows don't tell.
    cabin: Option<[Vec3; 2]>,
    /// Whether an engine is added below its bonnet if it has none.
    engine: bool,
    /// It has nothing inside below its windows: how high its floor is, and how far ahead
    /// that begins and ends.
    hollow: Option<[f32; 3]>,
    /// Where letters stand all around in the picture of a material.
    letters: Option<(&'static str, Rings)>,
    /// How much further out than its windows all of its mirrors are.
    mirrors: f32,
    /// Pieces that are painted in the other colour, and those that are left out.
    apart: &'static [&'static str],
    without: &'static [&'static str],
    /// Around which places the emblems were that it came with.
    emblems: &'static [Vec3],
    /// Pieces that belong to another part than one would think.
    moved: &'static [(&'static str, Home)],
}

const CAR: Plan = Plan {
    name: "",
    folder: "",
    maker: Maker::Suryaka,
    plate: 0,
    ahead: Vec3::ZERO,
    back: Some(BOOT),
    doors: &[],
    bonnet: None,
    lid: None,
    painted: Painted::Nothing,
    lamps: None,
    second: Look::plain([24, 24, 26], 110),
    plates: [None; 2],
    badges: [None; 2],
    steering: None,
    cabin: None,
    engine: true,
    hollow: None,
    letters: None,
    mirrors: 0.12,
    apart: &[],
    without: &[],
    emblems: &[],
    moved: &[],
};

/// A place in the middle of either end, by how high it is.
const fn at(high: f32) -> Option<Vec2> {
    Some(vec2(0.0, high))
}

/// A badge there with this radius.
const fn mark(high: f32, radius: f32) -> Option<Vec3> {
    Some(vec3(0.0, high, radius))
}

/// Where letters stand around the tyres of some of these.
const SIDES: Rings = &[([0.40, 0.38], [0.23, 0.33])];

pub const PLANS: &[Plan] = &[
    Plan {
        name: "Kitamori Kotori",
        folder: "kotori",
        maker: Maker::Kitamori,
        plate: 4,
        painted: Painted::Bright(196, [0.10, 0.22]),
        lamps: Some([vec2(0.02, 0.72), vec2(0.11, 0.84)]),
        plates: [at(0.54), at(0.725)],
        badges: [mark(0.64, 0.042), mark(0.90, 0.04)],
        ..CAR
    },
    Plan {
        name: "Kitamori Kogane",
        folder: "kogane",
        maker: Maker::Kitamori,
        plate: 6,
        bonnet: Some((&[(0.66, 1.33), (0.665, 1.42), (0.60, 1.70), (0.47, 1.95), (0.40, 2.05), (0.0, 2.085)], 0.60)),
        lid: Some((&[(0.60, 1.17), (0.60, 0.93), (0.42, 0.70), (0.33, 0.665), (0.0, 0.665)], 1.45)),
        plates: [at(0.425), at(0.75)],
        badges: [mark(0.56, 0.042), mark(0.855, 0.035)],
        ..CAR
    },
    Plan {
        name: "Suryaka Capung",
        folder: "capung",
        maker: Maker::Suryaka,
        plate: 5,
        ahead: Vec3::NEG_X,
        doors: &[&[(0.495, 0.27), (0.60, 0.60), (0.595, 0.94), (0.10, 1.44), (-0.45, 1.44), (-0.70, 0.95), (-0.343, 0.46), (-0.20, 0.37)]],
        plates: [at(0.335), at(0.72)],
        badges: [mark(0.60, 0.045), mark(0.87, 0.035)],
        ..CAR
    },
    Plan {
        name: "Falkstad Vind",
        folder: "vind",
        maker: Maker::Falkstad,
        plate: 8,
        badges: [mark(0.70, 0.04), mark(0.905, 0.032)],
        ..CAR
    },
    Plan {
        name: "Kitamori Akane",
        folder: "akane",
        maker: Maker::Kitamori,
        plate: 9,
        badges: [mark(0.64, 0.045), mark(0.838, 0.03)],
        ..CAR
    },
    Plan {
        name: "Tolliver Caldera",
        folder: "caldera",
        maker: Maker::Tolliver,
        plate: 10,
        plates: [at(0.715), None],
        badges: [mark(1.0, 0.045), None],
        emblems: &[vec3(0.0, 1.235, 2.068)],
        ..CAR
    },
    Plan {
        name: "Tolliver Longpine",
        folder: "longpine",
        maker: Maker::Tolliver,
        plate: 11,
        painted: Painted::Like([212, 160, 23]),
        badges: [mark(1.235, 0.035), None],
        letters: Some(("RO2_Duster_white", SIDES)),
        ..CAR
    },
    Plan {
        name: "Kitamori Iwao",
        folder: "iwao",
        maker: Maker::Kitamori,
        plate: 12,
        back: Some(FLAP),
        badges: [mark(0.87, 0.045), mark(1.06, 0.04)],
        cabin: Some([vec3(-0.68, 1.23, -0.38), vec3(0.68, 1.66, 0.85)]),
        letters: Some(("RIMOFFROAD_01_3", SIDES)),
        ..CAR
    },
    Plan {
        name: "Kitamori Tagaya",
        folder: "tagaya",
        maker: Maker::Kitamori,
        plate: 13,
        back: Some(FLAP),
        badges: [mark(0.90, 0.045), mark(1.06, 0.04)],
        cabin: Some([vec3(-0.70, 1.25, -0.30), vec3(0.70, 1.85, 0.80)]),
        ..CAR
    },
    Plan {
        name: "Suryaka Kerbau",
        folder: "kerbau",
        maker: Maker::Suryaka,
        plate: 7,
        back: None,
        second: Look::plain([226, 226, 222], 120),
        apart: &["cargo"],
        badges: [mark(1.12, 0.065), None],
        cabin: Some([vec3(-1.02, 1.34, -2.95), vec3(1.02, 2.80, 2.20)]),
        ..CAR
    },
    Plan {
        name: "Tolliver Tidewater",
        folder: "tidewater",
        maker: Maker::Tolliver,
        plate: 14,
        badges: [mark(0.92, 0.05), None],
        cabin: Some([vec3(-0.85, 1.44, -2.15), vec3(0.85, 1.96, 1.60)]),
        ..CAR
    },
    Plan {
        name: "Falkstad Knapp",
        folder: "knapp",
        maker: Maker::Falkstad,
        plate: 15,
        plates: [at(0.30), None],
        badges: [mark(0.615, 0.035), mark(0.70, 0.03)],
        ..CAR
    },
    Plan {
        name: "Kitamori Hibari",
        folder: "hibari",
        maker: Maker::Kitamori,
        plate: 16,
        doors: &[
            &[(-0.135, 0.20), (0.87, 0.20), (0.87, 0.90), (0.27, 1.32), (-0.135, 1.32)],
            &[(-1.10, 0.20), (-0.135, 0.20), (-0.135, 1.32), (-1.10, 1.32)],
        ],
        plates: [at(0.41), at(0.565)],
        badges: [mark(0.625, 0.035), mark(0.725, 0.03)],
        ..CAR
    },
    Plan {
        name: "Verrani Strega",
        folder: "strega",
        maker: Maker::Verrani,
        plate: 17,
        plates: [at(0.445), at(0.60)],
        badges: [mark(0.583, 0.035), mark(0.86, 0.045)],
        emblems: &[vec3(0.0, 0.583, 2.049)],
        ..CAR
    },
    Plan {
        name: "Verrani Falena",
        folder: "falena",
        maker: Maker::Verrani,
        plate: 4,
        engine: false,
        plates: [at(0.225), at(0.56)],
        badges: [mark(0.64, 0.035), mark(0.70, 0.035)],
        ..CAR
    },
    Plan {
        name: "Verrani Brina",
        folder: "brina",
        maker: Maker::Verrani,
        plate: 5,
        plates: [at(0.475), None],
        badges: [mark(0.66, 0.05), mark(0.915, 0.03)],
        ..CAR
    },
    Plan {
        name: "Falkstad Skarv",
        folder: "skarv",
        maker: Maker::Falkstad,
        plate: 8,
        badges: [mark(0.55, 0.05), mark(0.855, 0.035)],
        ..CAR
    },
    Plan {
        name: "Falkstad Nordlys",
        folder: "nordlys",
        maker: Maker::Falkstad,
        plate: 9,
        ahead: Vec3::Z,
        bonnet: Some((&[(0.64, 1.27), (0.62, 1.40), (0.53, 1.70), (0.42, 1.94), (0.31, 2.04), (0.0, 2.09)], 0.66)),
        lid: Some((&[(0.53, 1.275), (0.66, 1.0), (0.60, 0.80), (0.36, 0.605), (0.0, 0.605)], 1.45)),
        steering: Some(vec3(-0.37, 0.88, 0.42)),
        hollow: Some([0.24, 0.92, -1.05]),
        plates: [at(0.385), at(0.685)],
        badges: [mark(0.70, 0.04), mark(0.80, 0.035)],
        ..CAR
    },
    Plan {
        name: "Tolliver Bluestem",
        folder: "bluestem",
        maker: Maker::Tolliver,
        plate: 17,
        back: Some(FLAP),
        badges: [mark(0.62, 0.04), mark(0.80, 0.035)],
        cabin: Some([vec3(-0.66, 0.87, -0.45), vec3(0.66, 1.23, 0.75)]),
        ..CAR
    },
    Plan {
        name: "Kitamori Shigure",
        folder: "shigure",
        maker: Maker::Kitamori,
        plate: 11,
        second: Look::plain([13, 13, 14], 60),
        badges: [mark(0.59, 0.035), mark(0.80, 0.03)],
        ..CAR
    },
    Plan {
        name: "Tolliver Harrow",
        folder: "harrow",
        maker: Maker::Tolliver,
        plate: 12,
        badges: [mark(0.62, 0.045), mark(0.763, 0.03)],
        without: &["front_plate_badge"],
        ..CAR
    },
    Plan {
        name: "Tolliver Ambrose",
        folder: "ambrose",
        maker: Maker::Tolliver,
        plate: 13,
        badges: [mark(0.65, 0.045), mark(0.856, 0.035)],
        emblems: &[vec3(0.0, 0.819, 2.207), vec3(0.0, 0.856, -2.305)],
        ..CAR
    },
    Plan {
        name: "Tolliver Brimstone",
        folder: "brimstone",
        maker: Maker::Tolliver,
        plate: 14,
        plates: [at(0.365), None],
        badges: [mark(0.775, 0.045), mark(0.80, 0.035)],
        ..CAR
    },
    Plan {
        name: "Suryaka Landak",
        folder: "landak",
        maker: Maker::Suryaka,
        plate: 15,
        plates: [at(0.31), at(0.60)],
        badges: [mark(0.51, 0.04), mark(0.755, 0.03)],
        mirrors: 0.05,
        ..CAR
    },
    Plan {
        name: "Verrani Tafano",
        folder: "tafano",
        maker: Maker::Verrani,
        plate: 16,
        doors: &[&[(-0.483, 0.24), (0.665, 0.24), (0.69, 0.62), (0.665, 0.83), (0.12, 1.265), (-0.483, 1.285)]],
        bonnet: Some((&[(0.55, 0.83), (0.55, 1.585), (0.0, 1.60)], 0.69)),
        lid: Some((&[(0.45, 1.30), (0.575, 0.92), (0.575, 0.735), (0.0, 0.735)], 1.0)),
        steering: Some(vec3(-0.29, 0.86, 0.36)),
        hollow: Some([0.22, 0.72, -0.62]),
        plates: [at(0.415), at(0.60)],
        badges: [mark(0.605, 0.038), mark(0.76, 0.03)],
        ..CAR
    },
];

/// What something is, as far as the names of its piece and its material say.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Made {
    Paint,
    /// What is painted in another colour.
    Second,
    /// Plastic, rubber, chrome and all that hangs below.
    Trim,
    Pane,
    /// What lies in front of a lamp.
    Cover,
    /// Its mirrors and bulbs, and the frame around them.
    Lamp,
    Wheel,
    Within,
    Plate,
    Badge,
}

/// Where a piece belongs by its name.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    Door,
    Mirror,
    Bonnet,
    Boot,
    Bumper,
    Steering,
    Elsewhere,
}

/// All that hangs together, and what it is.
struct Lump<'a> {
    it: Island<'a>,
    /// The name of its piece without that of its material.
    name: String,
    made: Made,
    place: Place,
    /// It covers the edges of a door or a lid, which one sees only while that is open.
    edge: bool,
    faces: Vec<Face>,
}

impl Lump<'_> {
    fn is(&self, words: &[&str]) -> bool {
        words.iter().any(|it| self.name.contains(it))
    }

    /// It lies on one side only.
    fn aside(&self) -> bool {
        self.it.low.x * self.it.high.x > 0.0
    }

    fn size(&self) -> Vec3 {
        self.it.high - self.it.low
    }

    /// How far it reaches to its side.
    fn out(&self) -> f32 {
        self.it.low.x.abs().max(self.it.high.x.abs())
    }

    /// Which part of its length lies beside something.
    fn along(&self, low: Vec3, high: Vec3) -> f32 {
        (self.it.high.z.min(high.z) - self.it.low.z.max(low.z)) / self.size().z.max(1e-3)
    }

    /// Metal and plastic, neither glass nor what is inside.
    fn solid(&self) -> bool {
        matches!(self.made, Made::Paint | Made::Second | Made::Trim)
    }
}

/// A door: where it is, and its outline as places along the car and up.
struct Leaf {
    home: Home,
    low: Vec3,
    high: Vec3,
    outline: Vec<(f32, f32)>,
    /// What covers it from within is a piece of its own.
    lined: bool,
    /// Nothing but its outline tells it from the body.
    cut: bool,
}

/// What a car is like, by its pieces.
struct Survey {
    /// Half its width without mirrors, and the height at which its side windows begin.
    half: f32,
    belt: f32,
    /// How far ahead its axles are.
    axles: [f32; 2],
    screen: (Vec3, Vec3),
    doors: Vec<Leaf>,
    /// How far out the windows of the front doors are.
    pane: f32,
    /// A box around the steering wheel.
    steering: Option<(Vec3, Vec3)>,
}

pub fn recipe(plan: &Plan, model: &model::Model) -> Result<Recipe, String> {
    let wrong = |what: &str| format!("{}: {what}", plan.name);
    let stand = stand(plan, model).map_err(|it| wrong(&it))?;
    let lumps = lumps(plan, model, &stand);
    let survey = survey(plan, &lumps).map_err(|it| wrong(&it))?;
    let numbers = lamps(&lumps);
    let homes = homes(plan, &survey, &lumps, &numbers);
    let box_of = |home: Home| {
        let own = lumps.iter().filter(|it| homes[it.it.number] == Some(home));
        own.map(|it| (it.it.low, it.it.high)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    };

    // Every material that has a picture, and those that don't.
    let mut pictures = vec![signs()];
    let mut looks: Vec<Look> = Vec::new();
    for (number, it) in model.materials.iter().enumerate() {
        let made = |made: Made| lumps.iter().any(|lump| lump.it.picture == number && lump.made == made);
        let shown = lumps.iter().any(|lump| lump.it.picture == number && !matches!(lump.made, Made::Plate | Made::Badge | Made::Pane));
        let mut look = Look::new(
            stuff::PLAIN,
            it.tint.to_array().map(srgb),
            (it.roughness.clamp(0.05, 1.0) * 255.0) as u8,
            (it.metal * 255.0) as u8,
        );
        if let (Some(picture), true) = (&it.colour, shown) {
            // What is seen from close by, and what is not.
            let most = if made(Made::Wheel) || made(Made::Trim) || made(Made::Paint) { 1024 } else { 512 };
            let side = most.min(picture.width.max(picture.height)).next_power_of_two();
            let rings = plan.letters.filter(|(material, _)| *material == it.name).map_or(&[][..], |(_, rings)| rings);
            pictures.push(Picture { side, from: From::Number(number, plan.painted), rings, grey: false });
            look.picture = Some(pictures.len() - 1);
        } else {
            // Nothing is as black as nothing, and chrome is not white.
            look.tint = look.tint.map(|it| it.clamp(17, 205));
        }
        looks.push(look);
    }
    // Which lamps have something behind their covers that shines.
    let end = 0.55 * bounds(lumps.iter().flat_map(|it| &it.faces)).1.z;
    let shining = |lump: &Lump<'_>| {
        let material = &model.materials[lump.it.picture];
        lump.made == Made::Lamp
            && match &material.colour {
                Some(_) if parted(&material.name) => false,
                Some(picture) => {
                    let lamp = if atlas(&material.name) { REFLECTORS } else { LAMPS };
                    lump.faces.iter().any(|it| shines(lamp, Some(picture), it, end) != stuff::PLAIN)
                }
                None => looks[lump.it.picture].tint.iter().any(|&it| it >= 90),
            }
    };
    let mut lit = [false; 100];
    for it in lumps.iter().filter(|it| shining(it)) {
        lit[usize::from(numbers[it.it.number])] = true;
    }
    let look = |lump: &Lump<'_>| {
        let material = &model.materials[lump.it.picture];
        let own = looks[lump.it.picture];
        let ahead = lump.it.middle().z > 0.0;
        let lit = lit[usize::from(numbers[lump.it.number])];
        let lamp = |stuff| Look { tint: [255; 3], rough: 80, metal: 0, ..own.of(stuff) };
        let named = match () {
            _ if lump.is(&["signal", "blink", "_ts"]) => Some(stuff::BLINK),
            _ if lump.is(&["revers"]) => Some(stuff::BACK),
            _ if lump.is(&["brake", "stop", "stiop"]) => Some(stuff::TAIL),
            _ => None,
        };
        match lump.made {
            Made::Pane => GLASS,
            Made::Paint if own.picture.is_some() => own.of(stuff::PAINT),
            Made::Paint => PAINT,
            Made::Second => plan.second,
            // One sees the mirrors behind clear glass, unless it has a picture of them.
            Made::Cover if lit && own.picture.is_none() => COVER,
            Made::Cover if lit && ahead && !lens(&material.name) && clear(material, &lump.faces) => COVER,
            Made::Cover if own.picture.is_some() => lamp(LENSES),
            Made::Cover => Look { tint: if ahead { [226, 230, 234] } else { [150, 14, 16] }, ..lamp(if ahead { stuff::HEAD } else { stuff::TAIL }) },
            Made::Lamp if own.picture.is_none() && lit => match named {
                // Dark frames don't shine.
                _ if own.tint.iter().all(|&it| it < 90) => own,
                Some(stuff) => Look { metal: 0, ..own.of(stuff) },
                None => Look { metal: 0, ..own.of(if ahead { stuff::HEAD } else { stuff::TAIL }) },
            },
            Made::Lamp if !lit => own.of(BOWLS),
            Made::Lamp if parted(&material.name) => own,
            Made::Lamp if atlas(&material.name) => lamp(REFLECTORS),
            Made::Lamp => lamp(named.unwrap_or(LAMPS)),
            _ => own,
        }
    };
    let sorted: Vec<Option<(Home, Look)>> = lumps
        .iter()
        .map(|it| {
            let look = look(it);
            homes[it.it.number].map(|home| match home {
                // Glass and what is behind it break on their own.
                (Role::Lamp, number) if look.stuff == stuff::GLASS => ((Role::Lamp, 100 + number), look),
                _ => (home, look),
            })
        })
        .collect();

    let mut cuts = Vec::new();
    for it in &survey.doors {
        let side = if it.home.1 % 2 == 0 { 1.0 } else { -1.0 };
        let mut cut = |from, share| cuts.push(Cut { from, to: it.home, planes: beside(side, share * survey.half, &it.outline) });
        if !it.lined {
            cut(INSIDE, 0.77);
        }
        if it.cut {
            cut(BODY, 0.56);
        }
        cut(SHARED, 0.5);
    }
    if let Some((outline, over)) = plan.bonnet {
        let mut planes = mirrored(Vec3::Y, outline);
        planes.push(beyond(Vec3::Y, over));
        cuts.push(Cut { from: BODY, to: BONNET, planes });
    }
    if let Some((outline, behind)) = plan.lid {
        let mut planes = mirrored(Vec3::Z, outline);
        planes.push(beyond(Vec3::NEG_Z, behind));
        cuts.push(Cut { from: BODY, to: plan.back.unwrap_or(BODY), planes });
    }
    // A mirror and the frame of the window can be all of one piece.
    for it in survey.doors.iter().filter(|it| it.home.1 < 2) {
        let (side, home) = (if it.home.1 == 0 { 1.0 } else { -1.0 }, (Role::Mirror, it.home.1));
        if !homes.contains(&Some(home)) {
            let ahead = it.high.z - 0.45 * (it.high.z - it.low.z);
            let planes = vec![
                beyond(Vec3::X * side, survey.pane + 0.09),
                beyond(Vec3::Y, survey.belt - 0.06),
                beyond(Vec3::Z, ahead),
            ];
            cuts.push(Cut { from: it.home, to: home, planes });
        }
    }
    let places = |made: Made, ahead: bool| {
        let own = lumps.iter().filter(move |it| it.made == made && (it.it.middle().z > 0.0) == ahead);
        own.map(|it| (it.it.middle().truncate(), it.size()))
    };
    let mut plates = Vec::new();
    let mut badges = Vec::new();
    for (end, (ahead, out)) in [(true, Vec3::Z), (false, Vec3::NEG_Z)].into_iter().enumerate() {
        // The largest one, since frames around them have their picture as well.
        let own = places(Made::Plate, ahead).max_by(|a, b| a.1.x.total_cmp(&b.1.x)).map(|it| it.0);
        plates.extend(plan.plates[end].or(own).map(|at| (at, out)));
        let own = places(Made::Badge, ahead).filter(|it| it.0.x.abs() < 0.12 && it.1.x < 0.3);
        let own = own.max_by(|a, b| a.0.y.total_cmp(&b.0.y));
        let own = own.map(|(at, size)| at.with_x(0.0).extend((0.5 * size.y).clamp(0.035, 0.055)));
        badges.extend(plan.badges[end].or(own).map(|it| (it.truncate(), out, it.z)));
    }
    let bare = !lumps.iter().any(|it| it.is(&["engine"]));
    let drawn = plan.bonnet.map(|(outline, over)| {
        let places = outline.iter().flat_map(|&(x, z)| [vec3(x, over, z), vec3(-x, over + 0.2, z)]);
        places.fold((Vec3::MAX, Vec3::MIN), |(low, high), at| (low.min(at), high.max(at)))
    });
    let engine = box_of(BONNET).or(drawn).filter(|_| plan.engine && bare).map(|(low, high)| {
        (vec3(low.x + 0.07, 0.45, low.z + 0.10), vec3(high.x - 0.07, low.y - 0.03, high.z - 0.12))
    });
    let (body, cabin) = boxes(plan, &survey, &lumps);
    let (plan, half, belt) = (*plan, survey.half, survey.belt);
    Ok(Recipe {
        name: plan.name,
        stand,
        body,
        cabin,
        pictures,
        sort: Box::new(move |it| sorted[it.number]),
        cuts,
        extras: Box::new(move |parts| {
            for &(at, out) in &plates {
                plate(parts, plan.plate, at, out);
            }
            for &(at, out, radius) in &badges {
                badge(parts, plan.maker, at, out, radius);
            }
            if let Some(at) = plan.steering {
                steer(parts, at);
            }
            if let Some([floor, front, back]) = plan.hollow {
                furnish(parts, vec3(half - 0.12, floor, back), vec3(plan.steering.map_or(0.35, |it| it.x.abs()), belt, front));
            }
            if let Some([from, to]) = plan.lamps {
                light_up(parts, from, to);
            }
            twin(parts);
            if let Some((low, high)) = engine {
                bay(parts, low, high);
            }
        }),
        other: None,
    })
}

/// The picture with parts of all kinds, some of which are lamps.
fn atlas(material: &str) -> bool {
    material.eq_ignore_ascii_case("UCB_BOTTOM")
}

/// Older ones of these have no lamps.
fn parted(material: &str) -> bool {
    material.to_lowercase().ends_with("bottom") && !atlas(material)
}

/// Lamps that are only painted on the back of a car shine as well.
fn light_up(parts: &mut Parts, from: Vec2, to: Vec2) {
    let mut found = [Vec::new(), Vec::new()];
    for (home, faces) in &mut parts.0 {
        if !matches!(home.0, Role::Body | Role::Boot | Role::BackBumper) {
            continue;
        }
        let (lamps, rest): (Vec<Face>, Vec<Face>) = std::mem::take(faces).into_iter().partition(|it| {
            let uv = it.points.iter().map(|it| it.uv).sum::<Vec2>() / 3.0;
            let uv = uv - uv.floor();
            it.look.stuff == stuff::PAINT && it.middle().z < 0.0 && uv.cmpge(from).all() && uv.cmple(to).all()
        });
        *faces = rest;
        for it in lamps {
            let look = Look { rough: 70, metal: 0, ..it.look.of(stuff::TAIL) };
            found[usize::from(it.middle().x < 0.0)].push(Face { look, ..it });
        }
    }
    for (side, faces) in found.into_iter().enumerate() {
        parts.of((Role::Lamp, 90 + side as u8)).extend(faces);
    }
}

/// Some came with a mirror on one side only. The other gets the same one.
fn twin(parts: &mut Parts) {
    let sides = [0, 1].map(|side| parts.of((Role::Mirror, side)).clone());
    let from = usize::from(sides[0].is_empty());
    if sides[from].is_empty() || !sides[1 - from].is_empty() {
        return;
    }
    let other = |it: &Point| Point { at: it.at * vec3(-1.0, 1.0, 1.0), normal: it.normal * vec3(-1.0, 1.0, 1.0), uv: it.uv };
    let faces = sides[from].iter().map(|it| {
        let [a, b, c] = it.points.each_ref().map(other);
        Face { points: [a, c, b], look: it.look }
    });
    parts.of((Role::Mirror, 1 - from as u8)).extend(faces);
}

/// Covers of lamps in whose pictures one sees all of the lamp.
fn lens(material: &str) -> bool {
    ["GENERIC_LIGHT", "Riverside88", "SHVAN95"].iter().any(|it| material.contains(it))
}

/// Whether most of a cover has no colour of its own.
fn clear(material: &model::Material, faces: &[Face]) -> bool {
    let Some(picture) = &material.colour else { return true };
    let of = |face: &Face| {
        let coloured = matches!(shines(LENSES, Some(picture), face, 0.0), stuff::TAIL | stuff::BLINK);
        if coloured { -face.across().length() } else { face.across().length() }
    };
    faces.iter().map(of).sum::<f32>() > 0.0
}

/// Lamps tell which way a car looks, its steering wheel where the driver sat, and its
/// wheels where its middle is.
fn stand(plan: &Plan, model: &model::Model) -> Result<Stand, String> {
    let places = || model.pieces.iter().flat_map(|it| &it.places);
    let (low, high) = places().fold((Vec3::MAX, Vec3::MIN), |(low, high), at| (low.min(*at), high.max(*at)));
    // Models come in centimetres, inches and metres.
    let long = (high - low).with_y(0.0).max_element();
    let scale = if long > 300.0 { 0.01 } else if long > 20.0 { 0.0254 } else { 1.0 };
    let mut stand = Stand { ahead: Vec3::X, scale, mirrored: false, grooved: false, middle: Vec3::ZERO };
    let middle = |lumps: &[Lump<'_>], words: &[&str]| {
        let all: Vec<Vec3> = lumps.iter().filter(|it| it.is(words)).map(|it| it.it.middle()).collect();
        (!all.is_empty()).then(|| all.iter().sum::<Vec3>() / all.len() as f32)
    };
    stand.ahead = plan.ahead;
    if plan.ahead == Vec3::ZERO {
        // The first look takes X for ahead: its Z counts along that, and its X to the left.
        stand.ahead = Vec3::X;
        let as_is = lumps(plan, model, &stand);
        let front = middle(&as_is, &["headl", "heal"]).ok_or("no lamps tell which way it looks")?;
        let all = bounds(as_is.iter().flat_map(|it| &it.faces));
        let back = middle(&as_is, &["brakel", "taill", "stopl", "backl"]).unwrap_or(0.5 * (all.0 + all.1));
        let way = front - back;
        stand.ahead = if way.z.abs() > way.x.abs() { Vec3::X * way.z.signum() } else { Vec3::NEG_Z * way.x.signum() };
    }
    let ahead = lumps(plan, model, &stand);
    // Without doors of their own, only grooves show where they are.
    stand.grooved = !ahead.iter().any(|it| it.place == Place::Door && it.made == Made::Paint && it.size().z > 0.4);
    let wheels = ahead.iter().filter(|it| it.made == Made::Wheel);
    let (low, high) = bounds(wheels.flat_map(|it| &it.faces));
    let across = 0.5 * (low.x + high.x);
    stand.mirrored = match steering(&ahead) {
        Some((from, to)) => from.x + to.x > 2.0 * across,
        None if plan.steering.is_some() => false,
        None => return Err("it has no steering wheel".into()),
    };
    let (from, to) = bounds(ahead.iter().flat_map(|it| &it.faces));
    stand.middle = vec3(if stand.mirrored { -across } else { across }, 0.0, 0.5 * (from.z + to.z));
    Ok(stand)
}

/// A box around the steering wheel: by its name, or else by its shape.
fn steering(lumps: &[Lump<'_>]) -> Option<(Vec3, Vec3)> {
    let around = |a: (Vec3, Vec3), b: (Vec3, Vec3)| (a.0.min(b.0), a.1.max(b.1));
    let named = lumps.iter().filter(|it| it.place == Place::Steering).map(|it| (it.it.low, it.it.high));
    if let Some(found) = named.reduce(around) {
        return Some(found);
    }
    // A ring as wide as it is high, most of which lies far from its middle.
    let ring = |it: &&Lump<'_>| {
        let size = it.size();
        let high = size.yz().length();
        let round = (0.26..0.46).contains(&size.x) && (0.8..1.25).contains(&(high / size.x));
        let (mut sum, mut far) = (0.0, 0.0);
        for face in &it.faces {
            let area = face.across().length();
            sum += area;
            far += area * (face.middle() - it.it.middle()).length();
        }
        round && far / sum > 0.36 * size.x
    };
    let found = lumps.iter().filter(|it| it.made == Made::Within).filter(ring);
    found.max_by(|a, b| a.it.middle().z.total_cmp(&b.it.middle().z)).map(|it| (it.it.low, it.it.high))
}

fn lumps<'a>(plan: &Plan, model: &'a model::Model, stand: &Stand) -> Vec<Lump<'a>> {
    let name = |it: &Island<'_>| {
        let own = it.piece.strip_suffix("_0").and_then(|piece| piece.strip_suffix(it.material));
        own.unwrap_or(it.piece).to_lowercase()
    };
    let lump = |(it, faces): (Island<'a>, Vec<Face>)| {
        let name = name(&it);
        let made = made(&name, &model.materials[it.picture]);
        // What has no use in the game keeps its number, but nothing more.
        let emblem = |at: &Vec3| it.low.distance(*at).max(it.high.distance(*at)) < 0.10;
        let left_out = plan.without.iter().any(|it| name.contains(it)) || plan.emblems.iter().any(emblem);
        let made = match made {
            _ if left_out => None,
            Some(Made::Paint) if plan.apart.iter().any(|it| name.contains(it)) => Some(Made::Second),
            _ => made,
        };
        let edge = it.material.to_lowercase().contains("doorshut");
        Lump { place: place(&name), name, it, made: made.unwrap_or(Made::Badge), edge, faces }
    };
    apart(model, stand).into_iter().map(lump).collect()
}

fn made(name: &str, material: &model::Material) -> Option<Made> {
    let of = material.name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|it| of.contains(it));
    let is = |words: &[&str]| words.iter().any(|it| name.contains(it));
    let lights = is(&["ligh", "healdi", "signal", "revers", "blink", "lamp"]) && !is(&["plastic"]);
    let wheel = is(&["wheel", "tier", "rims", "brake"]) && !is(&["steering", "brakel"]);
    Some(match () {
        _ if has(&["badge"]) => Made::Badge,
        // Some are only called by their numbers: plates, and stickers on windows.
        _ if has(&["numberplate", "material_2061", "material_574"]) => Made::Plate,
        _ if has(&["material_2062"]) => Made::Badge,
        // Springs with holes between their turns, and callipers, which would turn along.
        _ if has(&["coil"]) || is(&["caliper"]) => return None,
        _ if wheel => Made::Wheel,
        _ if material.holes && (lights || has(&["light"])) => Made::Cover,
        _ if material.holes && has(&["glass", "transp"]) => Made::Pane,
        _ if lights && material.colour.is_some() => Made::Lamp,
        _ if has(&["secondary"]) && !has(&["glass"]) => Made::Second,
        _ if has(&["body", "doorshut", "frame_colour"]) || of == "wx220" => Made::Paint,
        _ if lights || has(&["light"]) => Made::Lamp,
        _ if has(&["interior"]) || is(&["interior", "dashboard", "seat", "doorcard", "steering", "gearknob"]) => Made::Within,
        _ => Made::Trim,
    })
}

fn place(name: &str) -> Place {
    let is = |words: &[&str]| words.iter().any(|it| name.contains(it));
    let sided = is(&["left", "right"]);
    match () {
        _ if is(&["steering"]) && !is(&["column"]) => Place::Steering,
        _ if is(&["mirror"]) && !is(&["rearview", "rarview"]) => Place::Mirror,
        _ if is(&["trunkdoor", "trunk_door", "door_trunk", "rear_door"]) => Place::Boot,
        _ if is(&["door_rear"]) && !sided => Place::Boot,
        _ if is(&["hood"]) => Place::Bonnet,
        _ if is(&["bumper", "splitter", "bullbar"]) => Place::Bumper,
        _ if is(&["door"]) && !is(&["cargo"]) => Place::Door,
        _ => Place::Elsewhere,
    }
}

fn survey(plan: &Plan, lumps: &[Lump<'_>]) -> Result<Survey, String> {
    let of = |made: Made| lumps.iter().filter(move |it| it.made == made);
    let mut axles = [Vec::new(), Vec::new()];
    for it in of(Made::Wheel).filter(|it| it.size().y > 0.4 && it.it.middle().x.abs() > 0.35) {
        axles[usize::from(it.it.middle().z < 0.0)].push(it);
    }
    if axles.iter().any(Vec::is_empty) {
        return Err("some of its wheels are missing".into());
    }
    let axles = axles.map(|it| it.iter().map(|it| it.it.middle().z).sum::<f32>() / it.len() as f32);

    // Windows on its sides, and the ones across it ahead and behind.
    let sides: Vec<&Lump<'_>> = of(Made::Pane).filter(|it| it.aside() && it.size().z > 0.25).collect();
    let belt = sides.iter().map(|it| it.it.low.y).fold(f32::MAX, f32::min);
    let named = of(Made::Pane).filter(|it| it.is(&["windsh", "wiendsh", "front_glass", "window_front"]));
    let named = named.map(|it| (it.it.low, it.it.high)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
    let across = of(Made::Pane).filter(|it| !it.aside());
    let across = across.max_by(|a, b| a.it.middle().z.total_cmp(&b.it.middle().z)).map(|it| (it.it.low, it.it.high));
    let screen = named.or(across).ok_or("it has no windscreen")?;
    let painted = of(Made::Paint).filter(|it| it.place != Place::Mirror).flat_map(|it| &it.faces).flat_map(|it| it.points);
    let half = painted.filter(|it| it.at.y < belt - 0.08).map(|it| it.at.x.abs()).fold(0.0, f32::max);

    let named = |it: &Lump<'_>| it.place == Place::Door && it.made == Made::Paint && it.aside();
    let mut doors = if plan.doors.is_empty() { doors(lumps) } else { drawn(plan, !lumps.iter().any(named)) };
    if doors.is_empty() {
        doors = panels(lumps, half, belt, axles);
    }
    // Where a groove has a gap on one side only, the other side shows the door.
    let alone = |door: &&Leaf| !doors.iter().any(|it| it.home.1 == door.home.1 ^ 1);
    let missing: Vec<Leaf> = doors.iter().filter(alone).map(Leaf::other).collect();
    doors.extend(missing);
    if doors.is_empty() {
        return Err("it has no doors".into());
    }
    let front = doors.iter().find(|it| it.home.1 == 0).map_or((0.0, 0.0), |it| (it.low.z, it.high.z));
    let pane = sides.iter().filter(|it| (front.0..front.1).contains(&it.it.middle().z)).map(|it| it.out()).fold(0.0, f32::max);
    let pane = if pane > 0.0 { pane } else { half - 0.10 };
    Ok(Survey { half, belt, axles, screen, doors, pane, steering: steering(lumps) })
}

impl Leaf {
    /// The same door on the other side, which has to be cut out of the body there.
    fn other(&self) -> Self {
        let (low, high) = (vec3(-self.high.x, self.low.y, self.low.z), vec3(-self.low.x, self.high.y, self.high.z));
        Self { home: (Role::Door, self.home.1 ^ 1), low, high, outline: self.outline.clone(), lined: self.lined, cut: self.cut || !self.lined }
    }
}

/// Doors on the left as a plan gives their outlines. If they are pieces of their own,
/// nothing has to be cut out of the body.
fn drawn(plan: &Plan, cut: bool) -> Vec<Leaf> {
    let leaf = |(row, outline): (usize, &&[(f32, f32)])| {
        let places = outline.iter().map(|&(z, y)| vec3(0.0, y, z));
        let (low, high) = places.fold((Vec3::MAX, Vec3::MIN), |(low, high), at| (low.min(at), high.max(at)));
        let (low, high) = (low.with_x(0.4), high.with_x(1.2));
        Leaf { home: (Role::Door, 2 * row as u8), low, high, outline: outline.to_vec(), lined: !cut, cut }
    };
    plan.doors.iter().enumerate().map(leaf).collect()
}

/// So far something may reach beyond its door, in metres.
const REACH: f32 = 0.14;

/// Doors that are pieces of their own.
fn doors(lumps: &[Lump<'_>]) -> Vec<Leaf> {
    let named: Vec<&Lump<'_>> = lumps.iter().filter(|it| it.place == Place::Door && it.aside()).collect();
    let mut doors = Vec::new();
    for side in 0..2 {
        let own = || named.iter().filter(move |it| it.it.side() == side);
        // Large ones that lie beside each other are the same door.
        let mut boxes: Vec<(Vec3, Vec3)> = Vec::new();
        let large = |it: &&&Lump<'_>| it.made == Made::Paint && !it.edge && it.size().y > 0.3 && it.size().z > 0.4;
        let mut large: Vec<_> = own().filter(large).collect();
        large.sort_by(|a, b| b.size().z.total_cmp(&a.size().z));
        for it in large {
            match boxes.iter_mut().find(|(low, high)| it.along(*low, *high) > 0.5) {
                Some(door) => *door = (door.0.min(it.it.low), door.1.max(it.it.high)),
                None => boxes.push((it.it.low, it.it.high)),
            }
        }
        boxes.sort_by(|a, b| (b.0.z + b.1.z).total_cmp(&(a.0.z + a.1.z)));
        for (row, door) in boxes.iter().enumerate().take(2) {
            let is_own = |it: &&&Lump<'_>| {
                let share = |it: &Lump<'_>, door: &(Vec3, Vec3)| it.along(door.0, door.1);
                boxes.iter().all(|other| share(it, other) <= share(it, door))
            };
            let beside = |it: &&&Lump<'_>| it.it.low.z > door.0.z - REACH && it.it.high.z < door.1.z + REACH;
            let faces: Vec<&Face> = own().filter(|it| it.solid()).filter(is_own).filter(beside).flat_map(|it| &it.faces).collect();
            let (low, high) = bounds(faces.iter().copied());
            let places = faces.iter().flat_map(|it| it.points.map(|it| vec2(it.at.z, it.at.y)));
            let lined = own().filter(is_own).any(|it| it.made == Made::Within && it.size().z > 0.3);
            let home = (Role::Door, side + 2 * row as u8);
            doors.push(Leaf { home, low, high, outline: hull(places.collect()), lined, cut: false });
        }
    }
    doors
}

/// Doors in a body that is all of one piece: large pieces of a side between its axles,
/// with grooves around them.
fn panels(lumps: &[Lump<'_>], half: f32, belt: f32, axles: [f32; 2]) -> Vec<Leaf> {
    let mut panels: Vec<&Lump<'_>> = lumps
        .iter()
        .filter(|it| it.made == Made::Paint && it.aside() && it.out() > 0.8 * half && it.size().y > 0.35 && it.size().z > 0.45)
        .filter(|it| axles.iter().all(|axle| it.it.low.z > axle - 0.12 || it.it.high.z < axle + 0.12))
        .filter(|it| it.it.middle().z < axles[0] && it.it.middle().z > axles[1])
        // The frame of a window begins above its door.
        .filter(|it| it.it.low.y < belt - 0.25)
        .collect();
    panels.sort_by(|a, b| b.it.middle().z.total_cmp(&a.it.middle().z));
    // The frame of a window stands on the door that most of it lies above.
    let above = |it: &Lump<'_>, panel: &Lump<'_>| {
        if it.it.side() == panel.it.side() { it.along(panel.it.low, panel.it.high) } else { 0.0 }
    };
    let mut frames: Vec<Vec<&Lump<'_>>> = vec![Vec::new(); panels.len()];
    for it in lumps.iter().filter(|it| it.solid() && it.aside()) {
        let share = |panel: &usize| above(it, panels[*panel]);
        let Some(panel) = (0..panels.len()).max_by(|a, b| share(a).total_cmp(&share(b))) else { break };
        if share(&panel) > 0.75 && it.size().y > 0.2 && it.it.low.y > panels[panel].it.high.y - 0.15 {
            frames[panel].push(it);
        }
    }
    let first = panels.first().map_or(0.0, |it| it.it.middle().z);
    let mut doors: Vec<Leaf> = Vec::new();
    for (panel, frames) in panels.into_iter().zip(frames) {
        // The second row lies well behind the first one.
        let number = panel.it.side() + 2 * u8::from(panel.it.middle().z < first - 0.4);
        if doors.iter().any(|it| it.home.1 == number) {
            continue;
        }
        let faces: Vec<&Face> = panel.faces.iter().chain(frames.iter().flat_map(|it| &it.faces)).collect();
        let (low, high) = bounds(faces.iter().copied());
        let places = faces.iter().flat_map(|it| it.points.map(|it| vec2(it.at.z, it.at.y)));
        doors.push(Leaf { home: (Role::Door, number), low, high, outline: hull(places.collect()), lined: false, cut: false });
    }
    doors
}

/// Which part each lump belongs to. Nothing for what is left out.
fn homes(plan: &Plan, survey: &Survey, lumps: &[Lump<'_>], numbers: &[u8]) -> Vec<Option<Home>> {
    let inside = |it: &Lump<'_>, low: Vec3, high: Vec3| it.it.low.cmpge(low).all() && it.it.high.cmple(high).all();
    let within = |it: &Lump<'_>, (low, high): (Vec3, Vec3)| inside(it, low - 0.02, high + 0.02);
    let lid = plan.back.unwrap_or(BODY);
    let doors = survey.doors.iter().filter(|it| it.home.1 < 2);
    let doors = doors.map(|it| (it.low.z, it.high.z)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))).unwrap_or_default();
    let has = |place: Place| lumps.iter().any(|it| it.place == place && it.made == Made::Paint);
    let mut homes: Vec<Option<Home>> = lumps
        .iter()
        .map(|it| {
            let middle = it.it.middle();
            // Mirrors stand further out than the windows, near the front end of them.
            let mirror = it.solid()
                && it.aside()
                && it.out() > survey.pane + plan.mirrors
                && it.size().z < 0.45
                && it.size().y < 0.5
                && (survey.belt - 0.12..survey.belt + 0.45).contains(&middle.y)
                && (0.4 * doors.0 + 0.6 * doors.1..doors.1 + 0.35).contains(&middle.z);
            let door = || {
                let near = survey.doors.iter().filter(|door| door.home.1 % 2 == it.it.side());
                let near = near.max_by(|a, b| it.along(a.low, a.high).total_cmp(&it.along(b.low, b.high)));
                let near = near.map(|door| {
                    let whole = it.it.low.z > door.low.z - REACH && it.it.high.z < door.high.z + REACH;
                    if whole { door.home } else { SHARED }
                });
                near.unwrap_or(BODY)
            };
            if let Some(moved) = plan.moved.iter().find(|(name, _)| it.name.contains(name)) {
                return Some(moved.1);
            }
            Some(match it.made {
                Made::Plate | Made::Badge => return None,
                Made::Wheel if middle.x.abs() < 0.35 => BODY,
                Made::Wheel => wheel(&it.it),
                Made::Pane => PANE,
                Made::Cover | Made::Lamp => (Role::Lamp, numbers[it.it.number]),
                _ if it.place == Place::Steering || survey.steering.is_some_and(|around| within(it, around)) => STEERING,
                _ if mirror || it.place == Place::Mirror => (Role::Mirror, it.it.side()),
                _ if it.place == Place::Door && it.aside() => door(),
                // Some count the one at the back as well.
                _ if it.place == Place::Door && it.it.high.z < survey.axles[1] => lid,
                _ if it.place == Place::Boot => lid,
                _ if it.place == Place::Bonnet => BONNET,
                _ if it.place == Place::Bumper && middle.z > 0.0 => FRONT,
                _ if it.place == Place::Bumper => BACK,
                Made::Within => INSIDE,
                _ => BODY,
            })
        })
        .collect();
    if !has(Place::Door) {
        let margin = vec3(0.06, 0.01, 0.01);
        for it in lumps.iter().filter(|it| it.solid()) {
            let door = survey.doors.iter().find(|door| inside(it, door.low - margin, door.high + margin));
            if let (Some(door), Some(BODY)) = (door, homes[it.it.number]) {
                homes[it.it.number] = Some(door.home);
            }
        }
    }
    // Without names, the lowest thing across each end is its bumper.
    let named = |ahead: bool| lumps.iter().any(|it| it.place == Place::Bumper && it.made != Made::Trim && (it.it.middle().z > 0.0) == ahead);
    for (ahead, home) in [(true, FRONT), (false, BACK)] {
        let axle = survey.axles[usize::from(!ahead)];
        let end = |it: &&Lump<'_>| {
            let beyond = if ahead { it.it.low.z > axle } else { it.it.high.z < axle };
            it.made == Made::Paint && !it.aside() && it.size().x > 1.6 * survey.half && beyond && it.it.low.y < 0.38 && it.it.high.y < survey.belt - 0.05
        };
        if named(ahead) {
            continue;
        }
        let found: Vec<usize> = lumps.iter().filter(end).map(|it| it.it.number).collect();
        for it in found.into_iter().filter(|&it| homes[it] == Some(BODY)).collect::<Vec<_>>() {
            homes[it] = Some(home);
        }
    }
    // Lids reach across: the bonnet ahead of the windscreen, the boot behind the axle.
    let wide = |it: &&Lump<'_>| {
        it.made == Made::Paint && !it.aside() && it.size().x > 0.9 * survey.half && it.it.low.y > 0.45
    };
    let free: Vec<&Lump<'_>> = lumps.iter().filter(wide).filter(|it| homes[it.it.number] == Some(BODY)).collect();
    let bonnet = free.iter().filter(|it| it.it.low.z > survey.screen.0.z && it.size().z > 0.35);
    let bonnet = bonnet.max_by(|a, b| a.size().z.total_cmp(&b.size().z)).filter(|_| !has(Place::Bonnet));
    let boot = free.iter().filter(|it| it.it.high.z < survey.axles[1] + 0.45 && it.size().z < 1.3);
    let boot = boot.max_by(|a, b| a.size().x.total_cmp(&b.size().x));
    let boot = boot.filter(|_| plan.back.is_some() && !homes.contains(&Some(lid)));
    for (found, home) in [(bonnet, BONNET), (boot, lid)] {
        let Some(found) = found else { continue };
        let (low, high) = (found.it.low - vec3(0.02, 0.02, 0.02), found.it.high + vec3(0.02, 0.12, 0.02));
        for it in lumps.iter().filter(|it| inside(it, low, high)) {
            if homes[it.it.number] == Some(BODY) {
                homes[it.it.number] = Some(home);
            }
        }
    }
    homes
}

/// Numbers for all lamps. What touches is the same lamp, but not on both ends or sides.
fn lamps(lumps: &[Lump<'_>]) -> Vec<u8> {
    let mut order: Vec<&Lump<'_>> = lumps.iter().filter(|it| matches!(it.made, Made::Cover | Made::Lamp)).collect();
    order.sort_by(|a, b| b.size().length().total_cmp(&a.size().length()));
    let mut numbers = vec![0; lumps.len()];
    let mut known: Vec<(Vec3, Vec3, (bool, u8))> = Vec::new();
    for it in order {
        let side = if it.aside() { it.it.side() } else { 2 };
        let end = (it.it.middle().z > 0.0, side);
        let touches = |(low, high, other): &(Vec3, Vec3, (bool, u8))| {
            *other == end && it.it.low.cmple(*high + 0.02).all() && it.it.high.cmpge(*low - 0.02).all()
        };
        let number = known.iter().position(touches).unwrap_or_else(|| {
            known.push((it.it.low, it.it.high, end));
            known.len() - 1
        });
        known[number].0 = known[number].0.min(it.it.low);
        known[number].1 = known[number].1.max(it.it.high);
        numbers[it.it.number] = number.min(99) as u8;
    }
    numbers
}

/// The boxes that stand for its body and its cabin in crashes.
fn boxes(plan: &Plan, survey: &Survey, lumps: &[Lump<'_>]) -> ([Vec3; 2], [Vec3; 2]) {
    let solid = lumps.iter().filter(|it| it.solid() && it.out() < survey.half + 0.04);
    let (low, high) = bounds(solid.flat_map(|it| &it.faces));
    let sill = survey.doors.iter().map(|it| it.low.y).fold(f32::MAX, f32::min);
    let sides: Vec<&Lump<'_>> = lumps.iter().filter(|it| it.made == Made::Pane && it.aside()).collect();
    let aside = sides.iter().map(|it| it.it.middle().x.abs()).sum::<f32>() / sides.len().max(1) as f32;
    let behind = lumps.iter().filter(|it| it.made == Made::Pane).map(|it| it.it.middle().z).fold(f32::MAX, f32::min);
    let (belt, half) = (survey.belt + 0.02, survey.half - 0.02);
    let (from, to) = survey.screen;
    (
        [vec3(-half, sill - 0.05, low.z + 0.05), vec3(half, belt, high.z - 0.05)],
        plan.cabin.unwrap_or([vec3(-aside, belt, behind), vec3(aside, high.y - 0.03, from.z + 0.35 * (to.z - from.z))]),
    )
}

/// The corners of the smallest outline without dents around some places. At most a
/// dozen are left, those that matter the most.
fn hull(mut places: Vec<Vec2>) -> Vec<(f32, f32)> {
    places.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let half = |places: &mut dyn Iterator<Item = Vec2>| {
        let mut line: Vec<Vec2> = Vec::new();
        for at in places {
            while line.len() > 1 && (line[line.len() - 1] - line[line.len() - 2]).perp_dot(at - line[line.len() - 1]) <= 0.0 {
                line.pop();
            }
            line.push(at);
        }
        line.pop();
        line
    };
    let mut around = half(&mut places.iter().copied());
    around.extend(half(&mut places.iter().rev().copied()));
    while around.len() > 12 {
        let count = around.len();
        let loses = |it: usize| {
            let [a, b, c] = [it + count - 1, it, it + 1].map(|it| around[it % count]);
            (b - a).perp_dot(c - a).abs()
        };
        let least = (0..count).min_by(|&a, &b| loses(a).total_cmp(&loses(b))).unwrap_or(0);
        around.remove(least);
    }
    around.into_iter().map(|it| (it.x, it.y)).collect()
}
