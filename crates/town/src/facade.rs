//! The faces of buildings in busy streets. No two owners agree on one: slats of metal, battens of
//! timber, slabs of stone, panels in the colour of a firm, cornices and arches, balconies behind
//! columns, blocks that let the wind through, or plaster that nobody has painted for twenty years.

use glam::{Vec3, vec2, vec3};

use crate::dice::Dice;
use crate::layout::Manner;
use crate::lettering::Hand;
use crate::mesh::{Detail, Kit, Paint, cladding, look};
use crate::parts::{Fill, Opening, Rail, Shade, Wall};
use crate::signs::dealt;
use crate::style::Style;

/// What a building wears towards the street, above its shops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Face {
    /// Plaster and windows, as cheap as it gets.
    Plain,
    /// Balconies, most of them behind columns.
    Gallery,
    /// Cornices, pilasters and arches.
    Classic,
    /// Smooth panels, some of them in the colour of the firm.
    Panels,
    /// Slats of metal over everything.
    Slats,
    /// Upright battens, mostly of timber.
    Battens,
    /// Large slabs of stone with deep slots for windows.
    Slabs,
    /// Glass from floor to floor.
    Glass,
    /// Blocks that let the wind through.
    Screen,
    /// Concrete as it came out of its mould.
    Raw,
    /// Brick and carved stone, as the temples have it.
    Carved,
}

use Face::{Battens, Carved, Classic, Gallery, Glass, Panels, Plain, Raw, Screen, Slabs, Slats};

/// What is built in the capital, where the tourists are, and in quieter places. Whoever builds at
/// a street is dealt one of them like a card, so that neighbours hardly ever have the same.
const CAPITAL: [Face; 24] = [
    Plain, Panels, Gallery, Plain, Battens, Classic, Plain, Slats, Slabs, Plain, Gallery, Panels, Plain, Screen, Glass, Plain, Classic, Slats,
    Carved, Raw, Plain, Slabs, Gallery, Battens,
];
const RESORT: [Face; 24] = [
    Plain, Battens, Raw, Gallery, Carved, Screen, Plain, Slabs, Battens, Raw, Gallery, Slats, Carved, Plain, Screen, Classic, Battens, Raw,
    Gallery, Panels, Slabs, Carved, Plain, Slats,
];
const VILLAGE: [Face; 24] = [
    Plain, Carved, Gallery, Plain, Carved, Classic, Plain, Carved, Screen, Plain, Gallery, Carved, Plain, Battens, Carved, Gallery, Plain, Slabs,
    Carved, Plain, Classic, Carved, Gallery, Screen,
];

impl Face {
    /// The one that is dealt to the building with that number along its street.
    pub fn dealt(turn: u32, manner: &Manner) -> Self {
        let deck = if manner.signs > 0.6 {
            &RESORT
        } else if manner.urban > 0.38 {
            &CAPITAL
        } else {
            &VILLAGE
        };
        deck[dealt(turn, deck.len())]
    }

    /// Whether it has a skin in front of its wall that carries large letters.
    pub fn is_skin(self) -> bool {
        matches!(self, Panels | Slats | Battens | Slabs)
    }
}

/// Fresh white paint throws back two thirds of the light, and not more. In the sun of noon that is white enough.
const WHITES: [[u8; 3]; 6] = [[214, 210, 201], [207, 204, 196], [216, 209, 194], [199, 197, 191], [210, 201, 178], [192, 192, 187]];
const PASTELS: [[u8; 3]; 14] = [
    [232, 214, 168], [234, 198, 122], [224, 180, 150], [218, 158, 138], [174, 206, 190], [156, 194, 206], [188, 206, 150], [204, 186, 206],
    [212, 194, 160], [192, 118, 92], [128, 168, 178], [204, 208, 200], [226, 206, 186], [150, 178, 132],
];
const DARKS: [[u8; 3]; 5] = [[62, 64, 68], [50, 52, 56], [92, 94, 98], [76, 68, 60], [58, 70, 78]];
const STONES: [[u8; 3]; 6] = [[178, 173, 163], [140, 138, 133], [96, 96, 98], [204, 194, 174], [66, 67, 70], [188, 170, 142]];
const TIMBERS: [[u8; 3]; 5] = [[132, 86, 52], [108, 68, 42], [150, 106, 66], [88, 58, 40], [164, 122, 80]];
/// The colours of firms: signs, doors, awnings and whatever else is meant to be seen.
const ACCENTS: [[u8; 3]; 11] = [
    [190, 30, 36], [26, 84, 160], [236, 132, 28], [18, 124, 82], [244, 190, 40], [118, 28, 70], [22, 146, 166], [42, 42, 46], [206, 58, 104],
    [92, 62, 44], [70, 150, 60],
];

/// The materials of one building, which suit each other.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Dress {
    pub face: Face,
    pub wall: Paint,
    /// Ledges, columns and the edges of its floors.
    pub trim: Paint,
    /// What is fixed in front of its wall.
    pub skin: Paint,
    pub accent: Paint,
    pub frame: Paint,
    pub rail: Paint,
    /// Its letters, which stand out from what is behind them.
    pub letters: Paint,
    pub age: f32,
}

/// A smooth colour with some gloss.
pub(crate) const fn painted(colour: [u8; 3], gloss: u8) -> Paint {
    Paint::new(look::PAINT, colour).aged(0.1).with([gloss, 0, 0])
}

/// Panels of that size, in metres.
pub(crate) fn panels(colour: [u8; 3], [wide, high]: [f32; 2], age: f32) -> Paint {
    let units = |metres: f32| (metres * 20.0).round().clamp(2.0, 250.0) as u8;
    Paint::new(look::CLADDING, colour).aged(age).with([cladding::PANELS, units(wide), units(high)])
}

pub(crate) fn bright(colour: [u8; 3]) -> bool {
    colour.iter().map(|it| u32::from(*it)).sum::<u32>() > 400
}

/// The same colour with less of it, if it is a loud one.
fn calm(paint: Paint) -> Paint {
    let [r, g, b] = paint.colour.map(f32::from);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let loud = ((most - least - 60.0) / 110.0).clamp(0.0, 1.0);
    let grey = 0.3 * r + 0.55 * g + 0.15 * b;
    let less = |it: f32| ((it + (grey - it) * 0.42 * loud) * (1.0 - 0.14 * loud)) as u8;
    Paint { colour: [less(r), less(g), less(b)], ..paint }
}

impl Dress {
    /// The same for a building that isn't there to be seen from afar. The colours of firms are louder than those that one
    /// lives with.
    pub(crate) fn calm(self) -> Self {
        // Whoever lives there paints it before that happens.
        let peeling = matches!(self.wall.look, look::PEELED | look::BARE);
        let wall = if peeling { Paint { look: look::PLASTER, ..self.wall }.aged(0.45) } else { self.wall };
        Self { wall, trim: calm(self.trim), skin: calm(self.skin), accent: calm(self.accent), rail: calm(self.rail), ..self }
    }

    pub fn new(face: Face, dice: &Dice, style: &Style) -> Self {
        let mut pick = dice.fork(51);
        // A third was painted not long ago, most have seen a few rainy seasons, and the rest many.
        let luck = pick.unit();
        let mut age = if luck < 0.36 {
            pick.range(0.03, 0.12)
        } else if luck < 0.76 {
            pick.range(0.15, 0.36)
        } else {
            pick.range(0.48, 0.85)
        };
        if matches!(face, Panels | Slats | Battens | Slabs | Glass) {
            age *= 0.45;
        }
        let white = pick.pick(&WHITES);
        let pastel = pick.pick(&PASTELS);
        let dark = pick.pick(&DARKS);
        let accent = pick.pick(&ACCENTS);
        // How a wall looks depends on when it was painted last.
        let plaster = |colour: [u8; 3], luck: f32| {
            let look = if age < 0.14 {
                look::PLASTER
            } else if age < 0.45 {
                if luck < 0.55 { look::WASHED } else { look::PLASTER }
            } else if luck < 0.42 {
                look::PEELED
            } else if luck < 0.86 {
                look::WASHED
            } else {
                look::BARE
            };
            Paint::new(look, colour).aged(age)
        };
        let luck = pick.unit();
        let wall = match face {
            Plain => plaster(if pick.chance(0.62) { pastel } else { white }, luck),
            Classic => plaster(if pick.chance(0.5) { pick.pick(&PASTELS[..8]) } else { white }, 0.9 * luck + 0.1),
            Gallery | Screen => plaster(if pick.chance(0.35) { pastel } else { white }, luck),
            Raw => Paint::new(look::CONCRETE, pick.pick(&[[150, 148, 143], [134, 133, 130], [166, 162, 154]])).aged(age),
            Battens | Slabs => Paint::new(look::PLASTER, if pick.chance(0.5) { dark } else { white }).aged(age),
            Carved => style.wall,
            _ => Paint::new(look::PLASTER, white).aged(age),
        };
        let skin = match face {
            Slats => painted(pick.weigh(&[([232, 232, 230], 4.0), ([176, 180, 184], 2.0), ([70, 73, 78], 1.6), ([150, 118, 82], 0.9), (accent, 0.5)]), 90),
            Battens => {
                if pick.chance(0.8) {
                    Paint::new(look::WOOD, pick.pick(&TIMBERS)).aged(age)
                } else {
                    painted(pick.pick(&[[226, 224, 218], [58, 60, 64], [168, 140, 92]]), 80)
                }
            }
            Slabs => {
                let stone = pick.pick(&STONES);
                let size = pick.pick(&[[1.2, 0.6], [0.6, 0.6], [0.9, 0.45], [0.6, 1.2]]);
                let cut = Paint::new(look::STONE, stone).aged(age);
                let panel = panels(stone, size, age);
                if pick.chance(0.35) { cut } else { panel }
            }
            Panels => {
                let size = pick.pick(&[[1.2, 0.9], [1.5, 0.8], [0.8, 1.4], [2.0, 0.7]]);
                panels(pick.weigh(&[(white, 3.0), ([186, 190, 194], 2.0), (dark, 1.6), (accent, 1.0)]), size, age)
            }
            Screen => {
                let kind = pick.below(3) as u8;
                let colour = pick.pick(&[[226, 222, 212], [178, 106, 78], [168, 164, 156], [206, 192, 166]]);
                Paint::new(look::CLADDING, colour).aged(age).with([cladding::BLOCKS, pick.pick(&[20, 25, 30]), kind])
            }
            Glass => panels(pick.weigh(&[([66, 70, 76], 2.0), ([188, 192, 196], 1.5), ([44, 72, 104], 0.8)]), [1.2, 1.0], age),
            _ => wall,
        };
        let fresh = Paint::new(look::PLASTER, if bright(wall.colour) { [217, 214, 206] } else { [200, 197, 189] }).aged(age);
        let trim = match face {
            Carved => style.trim,
            Raw => wall.shaded(0.94),
            Plain if age > 0.45 => wall.shaded(0.86),
            Slats | Battens | Slabs | Panels | Glass => Paint::new(look::PLASTER, if pick.chance(0.5) { [207, 205, 199] } else { [84, 86, 90] }).aged(age),
            _ if pick.chance(0.22) => Paint::new(look::PLASTER, accent).aged(age),
            _ => fresh,
        };
        let frames = [([226, 226, 222], 2.4), ([42, 42, 44], 2.6), ([96, 66, 46], 1.8), ([162, 166, 170], 1.4), ([58, 92, 78], 0.5), ([54, 90, 134], 0.5)];
        let modern = matches!(face, Slats | Battens | Slabs | Panels | Glass | Raw);
        let frame = Paint::new(look::JOINERY, if modern { pick.weigh(&frames[..2]) } else { pick.weigh(&frames) });
        let rail = painted(pick.weigh(&[([40, 40, 42], 3.0), ([222, 220, 214], 1.6), ([150, 152, 154], 1.2), (accent, 0.6), ([96, 66, 44], 0.8)]), 100);
        // They stand on what is fixed to the wall, or on the wall itself.
        let behind = if face == Battens || !bright(skin.colour) { [0; 3] } else { skin.colour };
        let letters = painted(if bright(behind) { if pick.chance(0.6) && !bright(accent) { accent } else { [40, 40, 44] } } else { [244, 243, 238] }, 120);
        Self { face, wall, trim, skin, accent: painted(accent, 110), frame, rail, letters, age }
    }
}

/// The part of a front that lies above the shops.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Front {
    pub x: [f32; 2],
    /// Where its wall stands.
    pub z: f32,
    /// How high its lowest floor lies, and how high every one of them is.
    pub base: f32,
    pub high: f32,
    pub floors: usize,
    /// How many shops there are below it. Windows and balconies keep to them.
    pub units: usize,
    /// Whether a firm has its name in the middle of it, where nothing else may be then.
    pub named: bool,
}

impl Front {
    fn wide(&self) -> f32 {
        self.x[1] - self.x[0]
    }

    pub fn top(&self) -> f32 {
        self.base + self.high * self.floors as f32
    }

    /// From where to where one of its fields reaches, the outer ones up to its inner ends.
    fn bay(&self, unit: usize) -> [f32; 2] {
        let (wide, [x0, x1]) = (self.wide() / self.units as f32, self.inner());
        [self.x[0] + wide * unit as f32, self.x[0] + wide * (unit + 1) as f32].map(|it| it.clamp(x0, x1))
    }

    fn level(&self, floor: usize) -> [f32; 2] {
        [self.base + self.high * floor as f32, self.base + self.high * (floor + 1) as f32]
    }

    /// A hair inside of its ends, where the plain walls of the sides begin.
    fn inner(&self) -> [f32; 2] {
        [self.x[0] + 0.004, self.x[1] - 0.004]
    }
}

impl Kit<'_> {
    /// A part of a wall that looks at the street.
    fn face_wall(&mut self, [a, b]: [f32; 2], z: f32, [low, high]: [f32; 2], paint: Paint, thick: f32, openings: &[Opening]) {
        let shade = Shade { ground: None, eaves: Some(high + 0.9) };
        self.wall(&Wall { from: vec2(a, z), to: vec2(b, z), low, high, paint, shade, thick }, openings);
    }

    /// Slats of metal across a wall. Each leans out at its foot, so that the rain runs off.
    pub(crate) fn slats(&mut self, [a, b]: [f32; 2], [low, high]: [f32; 2], z: f32, centimetres: u8, paint: Paint) {
        if !self.near() {
            let whole = Paint { look: look::CLADDING, extra: [cladding::SLATS, centimetres, 0], ..paint };
            self.upright(vec2(a, z), vec2(b, z), low, high, [0.85, 0.95], whole);
            return;
        }
        let period = f32::from(centimetres) * 0.01;
        let first = (low / period).ceil() as i32;
        let last = ((high - 0.62 * period) / period).floor() as i32;
        for slat in first..=last {
            let foot = slat as f32 * period;
            let head = foot + 0.62 * period;
            let places = [vec3(a, foot, z - 0.03), vec3(b, foot, z - 0.03), vec3(b, head, z + 0.07), vec3(a, head, z + 0.07)];
            self.face(places, vec3(0.0, 0.5, -1.0), 0.92, paint);
            self.face(places, vec3(0.0, -0.5, 1.0), 0.3, paint.shaded(0.6));
        }
    }

    /// Battens that stand upright before a wall, about half as wide as it is from one to the next.
    pub(crate) fn battens(&mut self, [a, b]: [f32; 2], [low, high]: [f32; 2], z: f32, centimetres: u8, paint: Paint) {
        if !self.near() {
            let timber = u8::from(paint.look == look::WOOD);
            let whole = Paint { look: look::CLADDING, extra: [cladding::BATTENS, centimetres, timber], ..paint };
            self.upright(vec2(a, z), vec2(b, z), low, high, [0.85, 0.95], whole);
            return;
        }
        let period = f32::from(centimetres) * 0.01;
        let (first, last) = ((a / period).ceil() as i32, ((b - 0.46 * period) / period).floor() as i32);
        let deep = 0.42 * period;
        for batten in first..=last {
            let left = batten as f32 * period;
            let right = left + 0.46 * period;
            // Each comes from another plank.
            let own = paint.shaded(0.84 + 0.32 * (batten as f32 * 0.618).rem_euclid(1.0));
            for (from, to, way, open) in [
                (vec2(left, z), vec2(right, z), Vec3::NEG_Z, 0.95),
                (vec2(right, z), vec2(right, z + deep), Vec3::X, 0.6),
                (vec2(left, z + deep), vec2(left, z), Vec3::NEG_X, 0.6),
            ] {
                let places = [vec3(from.x, low, from.y), vec3(to.x, low, to.y), vec3(to.x, high, to.y), vec3(from.x, high, from.y)];
                // The grain runs up and down.
                let across = from.distance(to);
                let uvs = [vec2(low, 0.0), vec2(low, across), vec2(high, across), vec2(high, 0.0)].map(|it| it + vec2(0.0, 0.37 * batten as f32));
                self.quad(places, way, uvs, [open; 4], own);
            }
        }
    }

    /// Four boards around a part of a wall, which stand out from it.
    pub(crate) fn portal(&mut self, [a, b]: [f32; 2], [low, high]: [f32; 2], z: f32, [out, thick]: [f32; 2], paint: Paint) {
        if !self.sees(2.0 * out) {
            return;
        }
        let front = z - out;
        self.block_shaded(vec3(a, high - thick, front), vec3(b, high, z), paint, [0.8, 1.0], true);
        self.block_shaded(vec3(a, low, front), vec3(b, low + thick, z), paint, [0.8, 1.0], true);
        for x in [a, b - thick] {
            self.block_shaded(vec3(x, low + thick, front + 0.002), vec3(x + thick, high - thick, z), paint, [0.85, 0.85], false);
        }
    }

    /// Bars before a window, against thieves.
    fn grille(&mut self, [a, b]: [f32; 2], [low, high]: [f32; 2], z: f32, paint: Paint) {
        if !self.near() {
            return;
        }
        let mut kit = self.little();
        let count = ((b - a) / 0.14).round().max(2.0) as usize;
        for bar in 0..=count {
            let x = a + (b - a) * bar as f32 / count as f32;
            kit.upright(vec2(x - 0.008, z), vec2(x + 0.008, z), low, high, [0.9; 2], paint);
        }
        for t in [0.0, 0.5, 1.0] {
            let y = low + (high - low) * t;
            kit.beam(vec3(a, y, z), vec3(b, y, z), 0.02, 0.02, paint);
        }
    }

    /// A pipe that takes the rain from the roof down to the street.
    fn downpipe(&mut self, x: f32, z: f32, [low, high]: [f32; 2], paint: Paint) {
        if self.sees(0.15) {
            let sides = self.sides(8);
            self.tube(&[vec3(x, high, z), vec3(x, low, z)], &[0.05], sides, paint);
        }
    }

    /// Letters that stand on a wall, as thick as two fingers. `middle` is the middle of the line.
    pub(crate) fn lettered(&mut self, text: &str, [size, wide]: [f32; 2], middle: Vec3, paint: Paint) {
        if self.detail > Detail::Middle {
            return;
        }
        let mut kit = self.little();
        let layers = if kit.near() { 4 } else { 1 };
        for layer in 0..layers {
            // The ones behind the first are its flanks, which are darker.
            let paint = if layer == 0 { paint } else { paint.shaded(0.62) };
            let z = middle.z - 0.045 + 0.012 * layer as f32;
            let foot = middle.y - 0.35 * size;
            kit.centred(Hand::Heavy, text, [size, wide], &|it| vec3(middle.x + it.x, foot + it.y, z), Vec3::NEG_Z, paint);
        }
    }

    /// The sign of a firm: a disc or a square with the first letter of its name, the same one wherever that stands.
    pub(crate) fn emblem(&mut self, middle: Vec3, radius: f32, name: &str, [ground, letter]: [Paint; 2]) {
        if !self.sees(2.0 * radius) {
            return;
        }
        let own = name.bytes().fold(7, |it: u32, byte| it.wrapping_mul(31).wrapping_add(byte.into()));
        let corners = Dice::new(own).pick(&[4, 6, 24, 24, 24]);
        let start = if corners == 4 { 0.125 } else { 0.0 };
        let sides = if self.near() || corners < 8 { corners } else { 12 };
        let ring = |radius: f32, z: f32| -> Vec<Vec3> {
            (0..sides)
                .map(|it| (it as f32 / sides as f32 + start) * std::f32::consts::TAU)
                .map(|angle| middle + vec3(radius * angle.sin(), radius * angle.cos(), z))
                .collect()
        };
        self.fan(&ring(radius, -0.04), Vec3::NEG_Z, 0.95, ground);
        if self.detail <= Detail::Middle {
            self.fan(&ring(0.86 * radius, -0.052), Vec3::NEG_Z, 0.95, letter);
            self.fan(&ring(0.78 * radius, -0.064), Vec3::NEG_Z, 0.95, ground);
            let first: String = name.chars().take(1).collect();
            let size = 1.45 * radius;
            let foot = middle.y - 0.35 * size;
            self.little().centred(Hand::Heavy, &first, [size, 1.3 * radius], &|it| vec3(middle.x + it.x, foot + it.y, middle.z - 0.078), Vec3::NEG_Z, letter);
        }
    }
}

/// Builds what a front wears above its shops.
pub(crate) fn upper(kit: &mut Kit<'_>, it: &Front, dress: &Dress, dice: &Dice) {
    if it.floors == 0 {
        return;
    }
    match dress.face {
        Plain | Carved => plain(kit, it, dress, dice),
        Gallery => gallery(kit, it, dress, dice),
        Classic => classic(kit, it, dress, dice),
        Panels | Slabs => clad(kit, it, dress, dice),
        Slats | Battens => veiled(kit, it, dress, dice),
        Glass => glass(kit, it, dress, dice),
        Screen => screen(kit, it, dress, dice),
        Raw => raw(kit, it, dress, dice),
    }
}

/// A window from the middle of a bay that is `wide`, as shares of it.
fn window(dress: &Dress, middle: f32, size: [f32; 2], sill: f32, panes: [u8; 2]) -> Opening {
    Opening::new(middle, size[0], sill, size[1], Fill::Window { frame: dress.frame, panes })
}

/// A row of plants in a box that hangs before a wall or on a rail.
fn plant_box(kit: &mut Kit<'_>, middle: Vec3, half: f32, size: [f32; 2], paint: Paint, dice: &mut Dice) {
    let count = (half / 0.26) as usize;
    for one in 0..count {
        let x = middle.x - half + 2.0 * half * (one as f32 + 0.5) / count as f32;
        kit.plant(dice.pick(&["fern", "calathea", "shrub", "taro"]), vec3(x, middle.y + 0.5 * size[1] - 0.03, middle.z), dice.range(0.36, 0.56), dice.seed());
    }
    if kit.sees(0.6) {
        let reach = vec3(half, 0.5 * size[1], 0.5 * size[0]);
        kit.little().block_shaded(middle - reach, middle + reach, paint, [0.7, 1.0], true);
    }
}

/// What people keep on a balcony, and what hangs there.
fn lived_in(kit: &mut Kit<'_>, [a, b]: [f32; 2], [z, back]: [f32; 2], [low, high]: [f32; 2], dice: &mut Dice) {
    let deep = back - z;
    if dice.chance(0.55) {
        kit.cooler(vec3(a + (b - a) * dice.range(0.4, 0.6), high - 0.95, back));
    }
    match dice.below(6) {
        0 | 1 if kit.near() => {
            // Washing on a line.
            let mut wash = kit.little();
            let y = low + (high - low).min(2.6) * 0.74;
            wash.tube(&[vec3(a + 0.1, y + 0.02, z + 0.45 * deep), vec3(b - 0.1, y + 0.02, z + 0.45 * deep)], &[0.006], 3, painted([60, 60, 62], 40));
            let mut wash = wash.hanging(y);
            let count = ((b - a - 0.8) / 0.6).max(1.0) as usize;
            for one in 0..count {
                if dice.chance(0.2) {
                    continue;
                }
                let x = a + 0.4 + one as f32 * 0.6;
                let colour = dice.pick(&[[214, 210, 200], [60, 90, 140], [180, 60, 60], [90, 130, 100], [220, 180, 90], [50, 50, 56], [200, 130, 160]]);
                let (wide, drop) = (dice.range(0.35, 0.52), dice.range(0.45, 0.9));
                let at = |u: f32, v: f32| vec3(x + wide * u, y - drop * v, z + 0.45 * deep);
                wash.surface([3, 3], vec2(wide, drop), &at, &|_| Vec3::NEG_Z, 0.65, Paint::new(look::CLOTH, colour));
            }
        }
        2 => kit.pots(vec3(a + 0.4, low, z + 0.3), vec3(b - 0.4, low, z + 0.3), 3, dice),
        3 => {
            // Plants in a box on the rail.
            let paint = painted(dice.pick(&[[150, 82, 56], [60, 60, 62], [222, 220, 214]]), 50);
            plant_box(kit, vec3(0.5 * (a + b), low + 0.93, z - 0.04), 0.32 * (b - a), [0.2, 0.17], paint, dice);
        }
        _ => {}
    }
}

/// A balcony within the walls: a floor that is there already, a door and a window behind it, and a rail.
fn balcony(kit: &mut Kit<'_>, dress: &Dress, [a, b]: [f32; 2], [z, back]: [f32; 2], [low, high]: [f32; 2], rail: Rail, dice: &mut Dice) {
    let wide = b - a;
    let mirrored = dice.chance(0.5);
    let share = |it: f32| if mirrored { (1.0 - it) * wide } else { it * wide };
    let doors = match dice.below(4) {
        0 | 1 => vec![Opening::new(share(0.30), 1.2, 0.02, 2.2, Fill::GlassDoor { frame: dress.frame, panes: 2 }), window(dress, share(0.72), [1.15, 1.25], 0.95, [2, 1])],
        2 => vec![Opening::new(0.5 * wide, 0.62 * wide, 0.02, 2.25, Fill::GlassDoor { frame: dress.frame, panes: 4 })],
        _ => vec![
            Opening::new(share(0.24), 0.86, 0.02, 2.1, Fill::Door(Paint::new(look::JOINERY, [112, 74, 48]).aged(dress.age))),
            window(dress, share(0.66), [1.5, 1.2], 0.95, [3, 1]),
        ],
    };
    kit.face_wall([a, b], back, [low, high], dress.wall, 0.1, &doors);
    let paint = if rail == Rail::Bars { dress.rail } else { dress.trim };
    kit.railing(vec3(a + 0.05, low, z + 0.05), vec3(b - 0.05, low, z + 0.05), 0.95, paint, rail);
    lived_in(kit, [a, b], [z, back], [low, high], dice);
}

/// Plaster with windows. They come in half a dozen patterns, with bars, ledges against the rain, or
/// little roofs of iron that somebody added later.
fn plain(kit: &mut Kit<'_>, it: &Front, dress: &Dress, dice: &Dice) {
    let mut plan = dice.fork(1);
    let pattern = plan.weigh(&[(0, 2.6), (1, 2.6), (2, 1.6), (3, 1.4), (4, 1.6), (5, 2.4)]);
    let ledge = plan.chance(0.5);
    let barred = plan.chance(0.5);
    let hooded = !ledge && plan.chance(0.4);
    let banded = plan.chance(0.3);
    let iron = Style::iron(&mut plan);
    let rail = plan.pick(&[Rail::Bars, Rail::Bars, Rail::Balusters, Rail::Wall]);
    let [x0, x1] = it.inner();
    let recess = 1.15;
    for floor in 0..it.floors {
        let [low, high] = it.level(floor);
        // The edge of its floor.
        kit.block_shaded(vec3(x0, low - 0.12, it.z - 0.07), vec3(x1, low + 0.05, it.z + 1.2), dress.trim, [0.6, 0.85], true);
        for unit in 0..it.units {
            let [a, b] = it.bay(unit);
            let wide = b - a;
            let mut own = dice.fork(200 + 20 * floor as u32 + unit as u32);
            if pattern == 5 {
                let back = it.z + recess;
                kit.upright(vec2(a, back), vec2(a, it.z), low, high, [0.6, 0.5], dress.wall.shaded(0.95));
                kit.upright(vec2(b, it.z), vec2(b, back), low, high, [0.6, 0.5], dress.wall.shaded(0.95));
                balcony(kit, dress, [a, b], [it.z, back], [low + 0.05, high], rail, &mut own);
                continue;
            }
            let openings = match pattern {
                0 => vec![window(dress, 0.27 * wide, [1.05, 1.55], 0.85, [2, 1]), window(dress, 0.73 * wide, [1.05, 1.55], 0.85, [2, 1])],
                1 => vec![window(dress, 0.5 * wide, [0.62 * wide, 1.5], 0.9, [4, 1])],
                2 => vec![window(dress, 0.5 * wide, [0.94 * wide, 1.25], 1.0, [5, 1])],
                3 => [0.2, 0.5, 0.8].map(|at| window(dress, at * wide, [0.62, 1.45], 0.9, [1, 1])).to_vec(),
                _ => vec![window(dress, 0.34 * wide, [1.5, 1.35], 0.95, [3, 1]), window(dress, 0.8 * wide, [0.5, 0.5], 1.7, [1, 1])],
            };
            kit.face_wall([a, b], it.z, [low + 0.05, high], dress.wall, 0.12, &openings);
            for one in &openings {
                let ends = [a + one.left, a + one.left + one.width];
                let (sill, head) = (low + 0.05 + one.sill, low + 0.05 + one.sill + one.height);
                if barred {
                    kit.grille([ends[0] - 0.03, ends[1] + 0.03], [sill - 0.03, head + 0.03], it.z - 0.035, dress.rail);
                }
                if hooded && kit.sees(0.5) {
                    let (y, reach) = (head + 0.32, 0.62);
                    kit.sheet(
                        [vec3(ends[0] - 0.12, y, it.z), vec3(ends[1] + 0.12, y, it.z)],
                        [vec3(ends[0] - 0.12, y - 0.24, it.z - reach), vec3(ends[1] + 0.12, y - 0.24, it.z - reach)],
                        iron,
                        iron.shaded(0.6),
                    );
                }
            }
            if own.chance(0.55) {
                kit.cooler(vec3(a + wide * own.range(0.45, 0.55), low + 0.14, it.z));
            }
        }
        if pattern == 5 {
            kit.ceiling([x0, it.z, x1, it.z + recess], high - 0.12, 0.3, dress.trim);
            kit.block_shaded(vec3(x0, high - 0.42, it.z), vec3(x1, high - 0.12, it.z + 0.16), dress.trim, [0.7, 0.85], true);
        } else if ledge && kit.sees(0.4) {
            // A ledge of concrete over all windows.
            let y = low + 2.55;
            kit.block_shaded(vec3(x0, y, it.z - 0.55), vec3(x1, y + 0.09, it.z), dress.trim, [0.75, 1.0], true);
        }
        if banded && pattern != 5 && kit.sees(0.3) {
            kit.block_shaded(vec3(x0, low + 0.05, it.z - 0.03), vec3(x1, low + 0.72, it.z), dress.accent, [0.85, 0.95], false);
        }
    }
    if dress.face == Plain {
        let grey = painted(plan.pick(&[[196, 196, 192], [120, 122, 124], [214, 208, 196]]), 50);
        let bottom = it.base - 3.0;
        kit.downpipe(it.x[1] - 0.14, it.z - 0.06, [bottom, it.top()], grey);
    }
}

/// Balconies over the whole width of every floor, between columns or simply hanging out.
fn gallery(kit: &mut Kit<'_>, it: &Front, dress: &Dress, dice: &Dice) {
    let mut plan = dice.fork(1);
    let deep = plan.range(1.2, 1.7);
    let columns = plan.weigh(&[(0, 2.0), (1, 1.4), (2, 1.4), (3, 2.0)]);
    let arched = columns < 2 && plan.chance(0.4);
    let rail = plan.pick(&[Rail::Bars, Rail::Bars, Rail::Bars, Rail::Balusters, Rail::Wall, Rail::Glass]);
    // Those without columns hang out over the pavement a little.
    let front = if columns == 3 { it.z - 0.5 } else { it.z };
    let back = it.z + deep - if columns == 3 { 0.5 } else { 0.0 };
    let [x0, x1] = it.inner();
    for floor in 0..it.floors {
        let [low, high] = it.level(floor);
        kit.block_shaded(vec3(x0, low - 0.14, front - 0.05), vec3(x1, low + 0.05, back), dress.trim, [0.6, 0.85], true);
        for unit in 0..it.units {
            let bay = it.bay(unit);
            let mut own = dice.fork(200 + 20 * floor as u32 + unit as u32);
            balcony(kit, dress, bay, [front, back], [low + 0.05, high], rail, &mut own);
            // Walls between those who live side by side, or only a low one.
            if unit > 0 && plan.fork(9).chance(0.6) {
                let x = bay[0];
                for (from, to) in [(vec2(x + 0.05, front + 0.1), vec2(x + 0.05, back)), (vec2(x - 0.05, back), vec2(x - 0.05, front + 0.1))] {
                    kit.upright(from, to, low + 0.05, high - 0.14, [0.6, 0.5], dress.wall);
                }
            }
        }
        for (from, to) in [(vec2(x0, back), vec2(x0, front)), (vec2(x1, front), vec2(x1, back))] {
            // Its ends are open above the rail, or walled up.
            let whole = plan.fork(3).chance(0.5);
            kit.upright(from, to, low + 0.05, if whole { high - 0.14 } else { low + 1.0 }, [0.8, 0.9], dress.wall);
            kit.upright(to, from, low + 0.05, if whole { high - 0.14 } else { low + 1.0 }, [0.6, 0.7], dress.wall);
        }
        kit.ceiling([x0, front, x1, back], high - 0.142, 0.32, dress.trim);
        if arched {
            let bays: Vec<Opening> = (0..it.units)
                .map(|unit| Opening::new((unit as f32 + 0.5) * it.wide() / it.units as f32, it.wide() / it.units as f32 - 0.5, 1.0, high - low - 1.35, Fill::Through).arched(0.7))
                .collect();
            kit.face_wall([x0, x1], front + 0.02, [low + 0.05, high - 0.14], dress.trim, 0.2, &bays);
        }
    }
    let top = it.top();
    // The roof reaches as far as the lowest balcony does.
    kit.block_shaded(vec3(x0, top - 0.14, front - 0.12), vec3(x1, top + 0.04, back), dress.trim, [0.7, 0.9], true);
    if columns < 3 && !arched && kit.sees(0.5) {
        for column in 0..=it.units {
            let x = (it.x[0] + column as f32 * it.wide() / it.units as f32).clamp(it.x[0] + 0.17, it.x[1] - 0.17);
            let foot = vec3(x, it.base + 0.05, front + 0.14);
            let tall = top - it.base - 0.19;
            match columns {
                0 => kit.post(foot, vec3(0.28, tall, 0.24), dress.trim),
                1 => {
                    let sides = kit.sides(14);
                    kit.tube(&[foot, foot + Vec3::Y * tall], &[0.13], sides, dress.trim);
                }
                _ => {
                    let sides = kit.sides(8);
                    kit.tube(&[foot, foot + Vec3::Y * tall], &[0.05], sides, dress.rail);
                }
            }
        }
    }
}

/// Cornices, pilasters and tall windows, most of them arched, as whoever has made some money likes it.
fn classic(kit: &mut Kit<'_>, it: &Front, dress: &Dress, dice: &Dice) {
    let mut plan = dice.fork(1);
    let arched = plan.chance(0.65);
    let single = plan.chance(0.4);
    let [x0, x1] = it.inner();
    let cornice = |kit: &mut Kit<'_>, y: f32, size: f32| {
        // Three steps, each further out than the one below it.
        for (step, (out, tall)) in [(0.10, 0.12), (0.20, 0.10), (0.32, 0.10)].into_iter().enumerate() {
            let low = y + size * [0.0, 0.12, 0.22][step];
            if step == 2 || kit.sees(0.15) {
                kit.block_shaded(vec3(x0, low, it.z - out * size), vec3(x1, low + tall * size, it.z + 0.02), dress.trim, [0.7, 1.0], true);
            }
        }
    };
    for floor in 0..it.floors {
        let [low, high] = it.level(floor);
        for unit in 0..it.units {
            let [a, b] = it.bay(unit);
            let wide = b - a;
            let tall = (high - low - 1.35).min(1.95);
            let places: &[f32] = if single || wide < 3.2 { &[0.5] } else { &[0.29, 0.71] };
            let size = if places.len() == 1 { (0.42 * wide).min(1.7) } else { 1.05 };
            let openings: Vec<Opening> = places
                .iter()
                .map(|at| window(dress, at * wide, [size, tall], 0.72, [if size > 1.3 { 3 } else { 2 }, 1]).arched(if arched { 0.5 * size } else { 0.0 }))
                .collect();
            kit.face_wall([a, b], it.z, [low, high], dress.wall, 0.16, &openings);
            for one in &openings {
                let (from, to) = (a + one.left, a + one.left + one.width);
                let (sill, head) = (low + one.sill, low + one.sill + one.height);
                if kit.sees(0.2) {
                    // A ledge on two brackets, and a stone in the middle of the arch.
                    kit.block_shaded(vec3(from - 0.14, sill - 0.13, it.z - 0.16), vec3(to + 0.14, sill + 0.01, it.z), dress.trim, [0.8, 1.0], true);
                    let middle = 0.5 * (from + to);
                    kit.block_shaded(vec3(middle - 0.09, head - 0.04, it.z - 0.09), vec3(middle + 0.09, head + 0.26, it.z), dress.trim, [0.9, 0.9], true);
                }
                if kit.near() {
                    let mut kit = kit.little();
                    for x in [from - 0.12, to] {
                        kit.block_shaded(vec3(x, sill, it.z - 0.05), vec3(x + 0.12, head - one.arch, it.z), dress.trim, [0.9, 0.95], false);
                    }
                    if one.arch > 0.1 {
                        let middle = 0.5 * (from + to);
                        let steps = 10;
                        for step in 0..steps {
                            let at = |step: usize, radius: f32| {
                                let angle = std::f32::consts::PI * (1.0 - step as f32 / steps as f32);
                                vec3(middle + (0.5 * size + radius) * angle.cos(), head - one.arch + (one.arch + radius) * angle.sin(), it.z - 0.05)
                            };
                            kit.face([at(step, 0.0), at(step + 1, 0.0), at(step + 1, 0.12), at(step, 0.12)], Vec3::NEG_Z, 0.95, dress.trim);
                        }
                    }
                }
            }
        }
        if floor > 0 {
            cornice(kit, low - 0.16, 0.7);
        }
    }
    cornice(kit, it.base - 0.12, 0.9);
    cornice(kit, it.top() - 0.30, 1.0);
    for pier in 0..=it.units {
        let half = 0.2;
        let x = (it.x[0] + pier as f32 * it.wide() / it.units as f32).clamp(x0 + half, x1 - half);
        let (low, high) = (it.base + 0.18, it.top() - 0.3);
        if kit.sees(0.4) {
            kit.block_shaded(vec3(x - half, low, it.z - 0.09), vec3(x + half, high, it.z), dress.trim, [0.9, 0.95], false);
            kit.block_shaded(vec3(x - half - 0.04, high - 0.22, it.z - 0.13), vec3(x + half + 0.04, high, it.z), dress.trim, [0.85, 0.95], true);
        }
    }
}

/// Slabs of stone or panels over the whole front, a band of glass or deep slots, and often a tower
/// at one end in the colour of the firm.
fn clad(kit: &mut Kit<'_>, it: &Front, dress: &Dress, dice: &Dice) {
    let mut plan = dice.fork(1);
    let [x0, x1] = it.inner();
    let wide = x1 - x0;
    let side = plan.sign();
    let tower = if plan.chance(0.55) && wide > 6.0 { (0.24 * wide).clamp(1.7, 3.4) } else { 0.0 };
    let [a, b] = if side > 0.0 { [x0, x1 - tower] } else { [x0 + tower, x1] };
    let slots = dress.face == Slabs && plan.chance(0.65);
    let boxed = plan.chance(0.45);
    let clear = [0.5 * (x0 + x1) - 0.30 * wide, 0.5 * (x0 + x1) + 0.30 * wide];
    for floor in 0..it.floors {
        let [low, high] = it.level(floor);
        let long = b - a;
        let openings: Vec<Opening> = if slots {
            // Narrow and tall, in groups.
            let count = (long / 1.25) as usize;
            let mut own = dice.fork(60 + floor as u32);
            (0..count)
                .filter(|_| own.chance(0.72))
                .map(|one| window(dress, (one as f32 + 0.5) * long / count as f32, [0.5, it.high - 0.95], 0.45, [1, 1]))
                .collect()
        } else {
            let share = plan.range(0.72, 0.94);
            let panes = (share * long / 1.15).round().clamp(2.0, 20.0) as u8;
            vec![window(dress, 0.5 * long, [share * long, it.high - 1.55], 0.85, [panes, 1])]
        };
        // Around a name there are only slots at both ends.
        let openings: Vec<Opening> = if it.named {
            let count = (long / 1.1) as usize;
            let at = |one: usize| (one as f32 + 0.5) * long / count as f32;
            (0..count)
                .filter(|one| !(clear[0]..clear[1]).contains(&(a + at(*one))))
                .map(|one| window(dress, at(one), [0.55, it.high - 0.95], 0.45, [1, 1]))
                .collect()
        } else {
            openings
        };
        kit.face_wall([a, b], it.z, [low, high], dress.skin, if slots || it.named { 0.34 } else { 0.14 }, &openings);
        if !slots && boxed && !it.named {
            let one = openings[0];
            let ends = [a + one.left - 0.14, a + one.left + one.width + 0.14];
            kit.portal(ends, [low + one.sill - 0.14, low + one.sill + one.height + 0.14], it.z, [0.38, 0.12], dress.trim);
        }
    }
    if tower > 0.0 {
        let ends = if side > 0.0 { [x1 - tower, x1] } else { [x0, x0 + tower] };
        let panel = panels(dress.accent.colour, [0.5 * tower, 0.9], dress.age);
        // It stands out from the front, and rises above the roof.
        kit.block_shaded(vec3(ends[0], it.base - 0.1, it.z - 0.28), vec3(ends[1], it.top() + 1.5, it.z + 0.5), panel, [0.85, 1.0], true);
    } else if kit.sees(0.3) {
        kit.block_shaded(vec3(x0, it.base - 0.1, it.z - 0.12), vec3(x1, it.base + 0.18, it.z), dress.accent, [0.8, 0.95], true);
    }
}

/// A veil of slats or battens before a wall whose windows one can only guess, within a frame.
fn veiled(kit: &mut Kit<'_>, it: &Front, dress: &Dress, dice: &Dice) {
    let mut plan = dice.fork(1);
    let [x0, x1] = it.inner();
    let framed = plan.chance(0.6);
    let edge = if framed { 0.24 } else { 0.0 };
    let (low, high) = (it.base + edge, it.top() - edge);
    let behind = it.z + 0.24;
    if kit.sees(0.2) {
        // Nobody sees the wall behind them from further away.
        let dark = Paint::new(look::PLASTER, if dress.face == Battens { [58, 52, 46] } else { [120, 122, 124] }).aged(dress.age);
        for floor in 0..it.floors {
            let [foot, head] = it.level(floor);
            let windows: Vec<Opening> = (0..it.units).map(|unit| window(dress, (unit as f32 + 0.5) * (x1 - x0) / it.units as f32, [0.5 * (x1 - x0) / it.units as f32, 1.4], 0.9, [3, 1])).collect();
            kit.in_shade(0.45).face_wall([x0, x1], behind, [foot, head], dark, 0.05, &windows);
        }
    }
    let period = if dress.face == Slats { plan.pick(&[16, 20, 24]) } else { plan.pick(&[12, 15, 20]) };
    // One field, or some with a gap between them, or with a window that was left free.
    let ends = [x0 + edge, x1 - edge];
    let long = ends[1] - ends[0];
    let free = plan.chance(0.4) && long > 5.0 && !it.named;
    let mut fields: Vec<[f32; 2]> = Vec::new();
    if free {
        let at = ends[0] + long * plan.range(0.18, 0.62);
        let hole = [at, at + (0.24 * long).clamp(1.4, 3.2)];
        fields.extend([[ends[0], hole[0]], [hole[1], ends[1]]]);
        for floor in 0..it.floors {
            let [foot, head] = it.level(floor);
            let (foot, head) = (foot + 0.5, head - 0.45);
            let opening = [window(dress, 0.5 * (hole[1] - hole[0]), [hole[1] - hole[0] - 0.3, head - foot - 0.3], 0.15, [2, 1])];
            kit.face_wall(hole, it.z, [low.max(foot - 0.5), (head + 0.45).min(high)], dress.trim, 0.12, &opening);
            kit.portal(hole, [foot, head], it.z, [0.3, 0.1], dress.trim);
        }
    } else {
        let count = (long / plan.range(3.5, 9.0)).round().max(1.0);
        for field in 0..count as usize {
            let step = long / count;
            let from = ends[0] + step * field as f32;
            fields.push([from + if field > 0 { 0.05 } else { 0.0 }, from + step - if field + 1 < count as usize { 0.05 } else { 0.0 }]);
        }
    }
    for field in fields {
        if dress.face == Slats {
            kit.slats(field, [low, high], it.z, period, dress.skin);
        } else {
            kit.battens(field, [low, high], it.z, period, dress.skin);
        }
    }
    if framed {
        // It ends a hair below the roof, whose floor begins behind it.
        kit.portal([x0, x1], [it.base, it.top() - 0.008], it.z + 0.3, [0.42, edge], dress.trim);
    } else {
        // What holds the veil at its foot and its head.
        for y in [it.base - 0.1, it.top() - 0.128] {
            kit.block_shaded(vec3(x0, y, it.z - 0.05), vec3(x1, y + 0.12, it.z + 0.3), dress.trim, [0.8, 1.0], true);
        }
    }
}

/// Glass from floor to floor, with bands of panels before the floors and fins of metal.
fn glass(kit: &mut Kit<'_>, it: &Front, dress: &Dress, dice: &Dice) {
    let mut plan = dice.fork(1);
    let [x0, x1] = it.inner();
    let wide = x1 - x0;
    let panes = (wide / plan.range(1.1, 1.5)).round().max(2.0);
    for floor in 0..it.floors {
        let [low, high] = it.level(floor);
        let opening = window(dress, 0.5 * wide, [wide - 0.3, it.high - 0.95], 0.5, [panes.min(40.0) as u8, 1]);
        kit.face_wall([x0, x1], it.z, [low, high], dress.skin, 0.08, &[opening]);
    }
    let fins = plan.chance(0.6);
    let steel = painted(if bright(dress.skin.colour) { [196, 200, 204] } else { [58, 60, 64] }, 130);
    if fins && kit.sees(0.25) {
        let step = if panes > 8.0 { 2 } else { 1 };
        for fin in (0..=panes as usize).step_by(step) {
            let x = x0 + 0.15 + (wide - 0.3) * fin as f32 / panes;
            kit.block_shaded(vec3(x - 0.03, it.base + 0.1, it.z - 0.26), vec3(x + 0.03, it.top() - 0.1, it.z), steel, [0.9, 0.95], true);
        }
    } else if kit.sees(0.3) {
        for floor in 0..=it.floors {
            let y = it.base + it.high * floor as f32 - 0.06;
            kit.block_shaded(vec3(x0, y, it.z - 0.3), vec3(x1, y + 0.08, it.z), steel, [0.85, 1.0], true);
        }
    }
}

/// Fields of blocks with holes beside windows and balconies.
fn screen(kit: &mut Kit<'_>, it: &Front, dress: &Dress, dice: &Dice) {
    let mut plan = dice.fork(1);
    let [x0, x1] = it.inner();
    let rail = plan.pick(&[Rail::Bars, Rail::Glass, Rail::Wall]);
    let whole = plan.chance(0.35);
    let turn = plan.below(2);
    for floor in 0..it.floors {
        let [low, high] = it.level(floor);
        kit.block_shaded(vec3(x0, low - 0.14, it.z - 0.14), vec3(x1, low + 0.05, it.z + 1.2), dress.trim, [0.6, 0.85], true);
        for unit in 0..it.units {
            let [a, b] = it.bay(unit);
            let mut own = dice.fork(200 + 20 * floor as u32 + unit as u32);
            if whole || (unit + floor) % 2 == turn {
                kit.upright(vec2(a + 0.14, it.z + 0.06), vec2(b - 0.14, it.z + 0.06), low + 0.05, high - 0.14, [0.85, 0.75], dress.skin);
                for (from, to) in [(a, a + 0.14), (b - 0.14, b)] {
                    kit.block_shaded(vec3(from, low + 0.05, it.z), vec3(to, high - 0.14, it.z + 0.2), dress.wall, [0.85, 0.85], false);
                }
            } else {
                let back = it.z + 1.1;
                for (from, to) in [(vec2(a, back), vec2(a, it.z)), (vec2(b, it.z), vec2(b, back))] {
                    kit.upright(from, to, low, high, [0.6, 0.5], dress.wall);
                }
                balcony(kit, dress, [a, b], [it.z, back], [low + 0.05, high], rail, &mut own);
            }
        }
        kit.ceiling([x0, it.z, x1, it.z + 1.2], high - 0.142, 0.3, dress.trim);
    }
    kit.block_shaded(vec3(x0, it.top() - 0.14, it.z - 0.14), vec3(x1, it.top() + 0.02, it.z + 1.2), dress.trim, [0.7, 0.9], true);
}

/// Concrete with large windows in black frames, boxes for plants, and floors that stand out.
fn raw(kit: &mut Kit<'_>, it: &Front, dress: &Dress, dice: &Dice) {
    let mut plan = dice.fork(1);
    let [x0, x1] = it.inner();
    let timber = Paint::new(look::WOOD, plan.pick(&TIMBERS)).aged(dress.age);
    for floor in 0..it.floors {
        let [low, high] = it.level(floor);
        for unit in 0..it.units {
            let [a, b] = it.bay(unit);
            let wide = b - a;
            let mut own = dice.fork(200 + 20 * floor as u32 + unit as u32);
            let openings = match own.below(3) {
                0 => vec![window(dress, 0.5 * wide, [0.8 * wide, it.high - 0.95], 0.35, [3, 1])],
                1 => vec![window(dress, 0.36 * wide, [0.5 * wide, it.high - 1.0], 0.4, [2, 1]), window(dress, 0.8 * wide, [0.6, it.high - 1.0], 0.4, [1, 1])],
                _ => vec![window(dress, 0.5 * wide, [0.66 * wide, 1.5], 0.95, [3, 1])],
            };
            kit.face_wall([a, b], it.z, [low, high], dress.wall, 0.24, &openings);
            if own.chance(0.45) {
                // A box for plants, which hang down from it.
                plant_box(kit, vec3(0.5 * (a + b), low + 0.16, it.z - 0.22), 0.36 * wide, [0.44, 0.4], dress.wall.shaded(0.92), &mut own);
            } else if own.chance(0.3) {
                let half = 0.3 * wide;
                kit.battens([0.5 * (a + b) - half, 0.5 * (a + b) + half], [low + 0.3, high - 0.3], it.z - 0.1, 12, timber);
            }
        }
        if kit.sees(0.3) {
            kit.block_shaded(vec3(x0, low - 0.16, it.z - 0.3), vec3(x1, low + 0.04, it.z), dress.wall.shaded(0.9), [0.6, 0.95], true);
        }
    }
}
