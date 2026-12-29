//! What is written in the harbour: the times of the boats, what a ticket costs, when the window
//! opens, and what one may not do. All of it is painted, so its letters are flat faces.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, vec2, vec3};

use super::{BLUE_STEEL, GREY_STEEL, WHITE_STEEL};
use crate::fish::{FISH, ROD};
use crate::lettering::Hand;
use crate::mesh::{Kit, Paint, look};

const BOARD: Paint = Paint::new(look::PAINT, [30, 62, 78]).aged(0.5).with([50, 0, 0]);
const CREAM: Paint = Paint::new(look::PAINT, [232, 226, 206]).aged(0.3).with([40, 0, 0]);
const YELLOW: Paint = Paint::new(look::PAINT, [236, 190, 66]).aged(0.3).with([40, 0, 0]);
const RED: Paint = Paint::new(look::PAINT, [186, 40, 36]).aged(0.3).with([60, 0, 0]);
const BLACK: Paint = Paint::new(look::PAINT, [30, 30, 32]).aged(0.3).with([40, 0, 0]);
const FRAME: Paint = Paint::new(look::WOOD, [92, 64, 42]).aged(0.5);

/// When boats leave for Lombok, which ones, and what it costs.
const BOATS: [[&str; 3]; 4] = [
    ["07.00", "Bintang Laut", "110K"],
    ["10.30", "Putri Karang", "110K"],
    ["14.00", "Bintang Laut", "110K"],
    ["17.30", "Dewi Samudra", "95K"],
];

impl Kit<'_> {
    /// A line of text on an upright board that one reads from the street. `middle` is the middle
    /// of its foot, and `wide` the most room it may take.
    fn line(&mut self, hand: Hand, text: &str, middle: Vec3, [size, wide]: [f32; 2], paint: Paint) {
        if self.sees(0.9 * size) {
            self.little().centred(hand, text, [size, wide], &|at| middle + vec3(at.x, at.y, 0.0), Vec3::NEG_Z, paint);
        }
    }

    /// The same, from its left end on.
    fn line_from(&mut self, hand: Hand, text: &str, start: Vec3, size: f32, paint: Paint) {
        if self.sees(0.9 * size) {
            self.little().text(hand, text, size, &|at| start + vec3(at.x, at.y, 0.0), Vec3::NEG_Z, paint);
        }
    }

    /// A flat disc that one sees from the street.
    fn dot(&mut self, middle: Vec3, radius: Vec2, sides: usize, paint: Paint) {
        let at = |it: usize| {
            let out = Vec2::from_angle(it as f32 / sides as f32 * TAU) * radius;
            middle + vec3(out.x, out.y, 0.0)
        };
        let ring: Vec<Vec3> = (0..sides).map(at).collect();
        self.little().fan(&ring, Vec3::NEG_Z, 0.95, paint);
    }

    fn sheet_of(&mut self, [x0, y0, x1, y1]: [f32; 4], z: f32, paint: Paint) {
        self.little().upright(vec2(x0, z), vec2(x1, z), y0, y1, [0.9, 0.95], paint);
    }
}

/// The board with the times, whose foot stands in the middle of the kit.
pub(super) fn times(kit: &mut Kit<'_>) {
    let (half, tall) = (1.45, 1.62);
    kit.block_shaded(vec3(-half - 0.05, -0.05, -0.05), vec3(half + 0.05, tall + 0.05, 0.0), FRAME, [0.7, 0.8], true);
    kit.sheet_of([-half, 0.0, half, tall], -0.056, BOARD);
    let z = -0.060;
    let at = |x: f32, y: f32| vec3(x, y, z);
    kit.line(Hand::Heavy, "JADWAL KEBERANGKATAN", at(0.0, tall - 0.22), [0.19, 2.7], CREAM);
    kit.line(Hand::Heavy, "MACANRAJA – LOMBOK", at(0.0, tall - 0.43), [0.17, 2.7], YELLOW);
    kit.sheet_of([-half + 0.1, tall - 0.495, half - 0.1, tall - 0.483], z, CREAM);
    let columns = [-1.32, -0.62, 0.62];
    for (x, head) in columns.into_iter().zip(["JAM", "KAPAL", "TIKET Rs"]) {
        kit.line_from(Hand::Print, head, at(x, tall - 0.62), 0.105, CREAM);
    }
    for (row, texts) in BOATS.into_iter().enumerate() {
        for (x, text) in columns.into_iter().zip(texts) {
            kit.line_from(Hand::Brush, text, at(x, tall - 0.81 - 0.185 * row as f32), 0.185, if x < -1.0 { YELLOW } else { CREAM });
        }
    }
    kit.line(Hand::Print, "Harap datang 30 menit sebelum berangkat", at(0.0, 0.07), [0.085, 2.6], CREAM);
}

/// What the way through the gate costs, on a board whose foot stands in the middle of the kit.
pub(super) fn charges(kit: &mut Kit<'_>) {
    const PRICES: [[&str; 2]; 4] = [["Pejalan kaki", "2K"], ["Sepeda motor", "3K"], ["Mobil", "6K"], ["Truk dan bus", "15K"]];
    let (half, tall) = (0.72, 1.0);
    kit.block_shaded(vec3(-half - 0.04, -0.04, -0.04), vec3(half + 0.04, tall + 0.04, 0.0), FRAME, [0.7, 0.8], true);
    kit.sheet_of([-half, 0.0, half, tall], -0.045, CREAM);
    let z = -0.049;
    kit.sheet_of([-half, tall - 0.24, half, tall], z, BLUE_STEEL);
    kit.line(Hand::Heavy, "TARIF MASUK", vec3(0.0, tall - 0.17, z - 0.002), [0.14, 1.3], WHITE_STEEL);
    for (row, [who, price]) in PRICES.into_iter().enumerate() {
        let y = tall - 0.38 - 0.14 * row as f32;
        kit.line_from(Hand::Print, who, vec3(-half + 0.08, y, z), 0.115, BLACK);
        kit.line_from(Hand::Heavy, price, vec3(0.22, y, z), 0.12, BLACK);
    }
    kit.line(Hand::Print, "Simpan karcis Anda", vec3(0.0, 0.05, z), [0.08, 1.3], RED);
}

/// The small sign beside the window that says when it opens.
pub(super) fn opens(kit: &mut Kit<'_>) {
    let half = vec2(0.24, 0.17);
    kit.block_shaded(vec3(-half.x, -half.y, -0.012), vec3(half.x, half.y, 0.0), CREAM, [0.8, 0.9], true);
    let z = -0.0135;
    for [x0, y0, x1, y1] in [[-0.225, 0.143, 0.225, 0.155], [-0.225, -0.155, 0.225, -0.143], [-0.225, -0.155, -0.213, 0.155], [0.213, -0.155, 0.225, 0.155]] {
        kit.sheet_of([x0, y0, x1, y1], z, BLUE_STEEL);
    }
    kit.line(Hand::Heavy, "BUKA", vec3(0.0, 0.028, z), [0.125, 0.4], BLUE_STEEL);
    kit.line(Hand::Heavy, "06.00", vec3(0.0, -0.110, z), [0.165, 0.4], RED);
    for x in [-0.205, 0.205] {
        kit.dot(vec3(x, 0.135, z - 0.002), Vec2::splat(0.008), 6, GREY_STEEL);
    }
}

/// A name on a board as wide as `wide`, in white on blue.
pub(super) fn name(kit: &mut Kit<'_>, text: &str, [wide, tall]: [f32; 2]) {
    let half = 0.5 * wide;
    kit.block_shaded(vec3(-half, 0.0, -0.05), vec3(half, tall, 0.0), BLUE_STEEL, [0.8, 0.9], true);
    let edge = 0.07 * tall;
    for [x0, y0, x1, y1] in [[-half + edge, edge, half - edge, 1.6 * edge], [-half + edge, tall - 1.6 * edge, half - edge, tall - edge]] {
        kit.sheet_of([x0, y0, x1, y1], -0.053, WHITE_STEEL);
    }
    let size = 0.72 * tall;
    kit.line(Hand::Heavy, text, vec3(0.0, 0.5 * tall - 0.35 * size, -0.054), [size, wide - 4.0 * edge], WHITE_STEEL);
}

/// What the market pays for a kilo of each kind of fish, on a blackboard whose foot stands in the
/// middle of the kit.
pub(super) fn catch(kit: &mut Kit<'_>) {
    let (half, tall) = (0.44, 1.30);
    let chalk = |colour: [u8; 3]| Paint::new(look::PAINT, colour).aged(0.35).with([8, 0, 0]);
    kit.block_shaded(vec3(-half - 0.035, -0.035, -0.03), vec3(half + 0.035, tall + 0.035, 0.0), FRAME, [0.7, 0.8], true);
    kit.sheet_of([-half, 0.0, half, tall], -0.034, chalk([34, 40, 38]));
    let z = -0.037;
    let (white, yellow) = (chalk([232, 230, 220]), chalk([244, 206, 92]));
    kit.line(Hand::Brush, "KAMI BELI IKAN", vec3(0.0, tall - 0.17, z), [0.165, 0.80], yellow);
    kit.sheet_of([-half + 0.06, tall - 0.212, half - 0.06, tall - 0.204], z, white);
    for (row, it) in FISH.iter().enumerate() {
        let y = tall - 0.335 - 0.122 * row as f32;
        kit.line_from(Hand::Brush, it.sign, vec3(-half + 0.05, y, z), 0.112, white);
        kit.line_from(Hand::Brush, &format!("{}K", it.kilo), vec3(half - 0.19, y, z), 0.125, yellow);
    }
    kit.line(Hand::Brush, "per kilo", vec3(0.0, 0.055, z), [0.095, 0.7], white);
}

/// What a fishing rod costs, on a board that hangs from the middle of its upper edge.
pub(super) fn rods(kit: &mut Kit<'_>) {
    let (half, tall) = (0.36, 0.42);
    kit.block_shaded(vec3(-half, -tall, -0.018), vec3(half, 0.0, 0.0), YELLOW, [0.8, 0.9], true);
    let z = -0.0205;
    kit.line(Hand::Heavy, "JORAN PANCING", vec3(0.0, -0.155, z), [0.105, 0.64], BLUE_STEEL);
    kit.line(Hand::Heavy, &format!("{}K", ROD / 1000), vec3(0.0, -0.365, z), [0.235, 0.62], RED);
    for x in [-0.8, 0.8] {
        kit.little().tube(&[vec3(x * half, 0.0, -0.01), vec3(x * half, 0.86, -0.01)], &[0.003], 4, GREY_STEEL);
    }
}

/// What one reads who drives out through the gate. Its middle is that of the board.
pub(super) fn farewell(kit: &mut Kit<'_>) {
    kit.line(Hand::Heavy, "SELAMAT JALAN", vec3(0.0, -0.27, 0.0), [0.78, 8.6], WHITE_STEEL);
}

/// What one may not do, or should: a red ring or a blue disc, and a few words below it.
pub(super) fn rule(kit: &mut Kit<'_>, what: Rule) {
    let half = vec2(0.21, 0.29);
    kit.block_shaded(vec3(-half.x, -half.y, -0.008), vec3(half.x, half.y, 0.0), CREAM, [0.8, 0.9], true);
    if !kit.sees(0.2) {
        return;
    }
    let (z, up) = (-0.0095, 0.075);
    let at = |x: f32, y: f32, layer: f32| vec3(x, up + y, z - 0.001 * layer);
    match what {
        Rule::NoSmoking | Rule::NoSwimming => {
            kit.dot(at(0.0, 0.0, 0.0), Vec2::splat(0.165), 32, RED);
            kit.dot(at(0.0, 0.0, 1.0), Vec2::splat(0.128), 32, CREAM);
            if what == Rule::NoSmoking {
                kit.sheet_of([-0.095, up - 0.030, 0.045, up - 0.004], z - 0.002, BLACK);
                kit.sheet_of([0.050, up - 0.030, 0.085, up - 0.004], z - 0.002, RED);
                kit.little().tube(&[at(0.068, 0.005, 3.0), at(0.052, 0.030, 3.0), at(0.075, 0.050, 3.0), at(0.058, 0.080, 3.0)], &[0.004], 4, BLACK);
            } else {
                kit.dot(at(0.045, 0.028, 2.0), Vec2::splat(0.024), 14, BLACK);
                kit.little().tube(&[at(-0.070, 0.010, 2.0), at(-0.015, 0.036, 2.0), at(0.020, 0.002, 2.0)], &[0.013], 5, BLACK);
                for low in [-0.030, -0.062] {
                    let wave: Vec<Vec3> = (0..=12).map(|it| at(-0.09 + 0.015 * it as f32, low + 0.009 * (it as f32 * 1.3).sin(), 2.0)).collect();
                    kit.little().tube(&wave, &[0.005], 4, BLACK);
                }
            }
            let bar = vec2(0.70, 0.71) * 0.145;
            kit.little().beam(at(-bar.x, bar.y, 3.0), at(bar.x, -bar.y, 3.0), 0.004, 0.030, RED);
        }
        Rule::LifeJacket => {
            kit.dot(at(0.0, 0.0, 0.0), Vec2::splat(0.165), 32, BLUE_STEEL);
            // Two halves of the jacket with its straps.
            for side in [-1.0, 1.0] {
                let outline = [(0.012, -0.085), (0.075, -0.085), (0.085, 0.020), (0.060, 0.090), (0.034, 0.090), (0.012, 0.030)];
                let ring: Vec<Vec3> = outline.map(|(x, y)| at(side * x, y, 1.0)).to_vec();
                kit.little().fan(&ring, Vec3::NEG_Z, 0.95, WHITE_STEEL);
            }
            for y in [-0.055, -0.010] {
                kit.sheet_of([-0.080, up + y - 0.007, 0.080, up + y + 0.007], z - 0.002, BLUE_STEEL);
            }
        }
    }
    let [one, two] = what.words();
    kit.line(Hand::Heavy, one, vec3(0.0, -0.175, z), [0.062, 0.37], BLACK);
    kit.line(Hand::Heavy, two, vec3(0.0, -0.245, z), [0.062, 0.37], BLACK);
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Rule {
    NoSmoking,
    NoSwimming,
    LifeJacket,
}

impl Rule {
    fn words(self) -> [&'static str; 2] {
        match self {
            Self::NoSmoking => ["DILARANG", "MEROKOK"],
            Self::NoSwimming => ["DILARANG", "BERENANG"],
            Self::LifeJacket => ["PAKAI JAKET", "PELAMPUNG"],
        }
    }
}

/// A poster for whoever travels: the sun goes down behind a boat with a sail. It has hung there
/// for years.
pub(super) fn poster(kit: &mut Kit<'_>) {
    let half = vec2(0.36, 0.52);
    let faded = |colour: [u8; 3]| Paint::new(look::PAINT, colour).aged(0.6).with([90, 0, 0]);
    kit.sheet_of([-half.x, -half.y, half.x, half.y], -0.004, faded([236, 226, 204]));
    if !kit.sees(0.2) {
        return;
    }
    let (left, right, z) = (-half.x + 0.03, half.x - 0.03, -0.0055);
    // The sky, from orange at the horizon to violet.
    let bands = [[238, 150, 82], [232, 120, 84], [204, 98, 100], [158, 84, 112], [112, 74, 116]];
    for (index, colour) in bands.into_iter().enumerate() {
        let low = -0.10 + 0.095 * index as f32;
        kit.sheet_of([left, low, right, low + 0.095], z, faded(colour));
    }
    kit.dot(vec3(0.06, 0.0, z - 0.001), Vec2::splat(0.115), 28, faded([252, 220, 140]));
    kit.sheet_of([left, -0.27, right, -0.10], z - 0.002, faded([46, 92, 116]));
    for step in 0..5 {
        let y = -0.125 - 0.026 * step as f32;
        let wide = 0.10 - 0.012 * step as f32;
        kit.sheet_of([0.06 - wide, y, 0.06 + wide, y + 0.008], z - 0.003, faded([240, 186, 118]));
    }
    // The boat in front of it.
    let dark = faded([42, 40, 52]);
    let at = |x: f32, y: f32| vec3(x, y, z - 0.004);
    kit.little().fan(&[at(-0.22, -0.145), at(-0.02, -0.145), at(0.02, -0.110), at(-0.02, -0.120), at(-0.20, -0.120), at(-0.25, -0.105)], Vec3::NEG_Z, 0.95, dark);
    kit.little().tri([at(-0.13, -0.115), at(-0.20, 0.13), at(0.0, 0.10)], Vec3::NEG_Z, 0.95, faded([196, 62, 52]));
    kit.line(Hand::Heavy, "NIRWANA", vec3(0.0, -0.385, z), [0.125, 0.62], faded([176, 62, 54]));
    kit.line(Hand::Brush, "pulau seribu senja", vec3(0.0, -0.465, z), [0.085, 0.6], faded([46, 92, 116]));
}

/// A round clock that stopped at some time long ago.
pub(super) fn clock(kit: &mut Kit<'_>) {
    let sides = if kit.near() { 32 } else { 12 };
    let z = -0.055;
    let ring = |radius: f32, z: f32| -> Vec<Vec3> {
        (0..sides).map(|it| Vec2::from_angle(it as f32 / sides as f32 * TAU) * radius).map(|it| vec3(it.x, it.y, z)).collect()
    };
    let (outer, back) = (ring(0.20, z), ring(0.20, 0.0));
    for one in 0..sides {
        let next = (one + 1) % sides;
        kit.little().face([outer[one], outer[next], back[next], back[one]], outer[one].with_z(0.0), 0.8, BLACK);
    }
    kit.little().fan(&outer, Vec3::NEG_Z, 0.9, BLACK);
    kit.little().fan(&ring(0.178, z - 0.001), Vec3::NEG_Z, 0.95, CREAM);
    if !kit.near() {
        return;
    }
    let hand = |kit: &mut Kit<'_>, turn: f32, from: f32, to: f32, wide: f32, layer: f32, paint: Paint| {
        let way = vec2(turn.sin(), turn.cos());
        let aside = vec2(way.y, -way.x) * 0.5 * wide;
        let at = |far: f32, side: f32| (way * far + aside * side).extend(z - 0.001 * layer);
        kit.little().face([at(from, -1.0), at(from, 1.0), at(to, 1.0), at(to, -1.0)], Vec3::NEG_Z, 0.95, paint);
    };
    for hour in 0..12 {
        let long = if hour % 3 == 0 { 0.035 } else { 0.018 };
        hand(kit, hour as f32 / 12.0 * TAU, 0.168 - long, 0.168, 0.009, 2.0, BLACK);
    }
    hand(kit, (5.0 + 47.0 / 60.0) / 12.0 * TAU, -0.02, 0.095, 0.013, 3.0, BLACK);
    hand(kit, 47.0 / 60.0 * TAU, -0.03, 0.145, 0.008, 4.0, BLACK);
    hand(kit, 12.0 / 60.0 * TAU, -0.04, 0.150, 0.003, 5.0, RED);
    kit.dot(vec3(0.0, 0.0, z - 0.006), Vec2::splat(0.010), 10, BLACK);
}
