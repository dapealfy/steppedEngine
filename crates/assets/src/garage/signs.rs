//! Number plates, the badges of the makers and the name of one of them. All of them are
//! invented, and drawn here stroke by stroke. Plates begin with NW, for Nirwana.

use glam::{Vec2, vec2};

use crate::Image;

/// Parts of the picture from 0 to 1: left, top, right and bottom.
pub type Area = [f32; 4];

/// The numbers on plates, and whether they are yellow, as for buses, taxis and trucks.
const PLATES: [(&str, &str, bool); 18] = [
    ("NW 1742 AB", "08.29", false),
    ("NW 7215 JU", "03.28", true),
    ("NW 8094 SE", "11.27", false),
    ("NW 1386 RI", "05.30", false),
    ("NW 1907 KT", "02.28", false),
    ("NW 1458 LA", "09.30", false),
    ("NW 7031 PA", "06.27", true),
    ("NW 8826 BU", "01.29", true),
    ("NW 1270 ID", "10.28", false),
    ("NW 1533 MN", "04.30", false),
    ("NW 1864 PE", "12.27", false),
    ("NW 1129 UK", "07.29", false),
    ("NW 1675 DE", "03.30", false),
    ("NW 1392 SL", "08.27", false),
    ("NW 1018 NA", "05.28", false),
    ("NW 1786 TB", "11.30", false),
    ("NW 1241 KE", "02.29", false),
    ("NW 1950 RA", "06.30", false),
];

/// How wide a plate and the name of the maker are for their height.
pub const PLATE: f32 = 430.0 / 135.0;
pub const NAME: f32 = 6.4;

pub fn plate(number: usize) -> Area {
    let (left, top) = ((number % 3) as f32 / 3.0, 0.107 * (number / 3) as f32);
    let wide = 1.0 / 3.0 - 0.008;
    [left + 0.004, top + 0.004, left + 0.004 + wide, top + 0.004 + wide / PLATE]
}

pub const MAKER: Area = [0.004, 0.865, 0.496, 0.865 + 0.492 / NAME];

/// Who makes the cars on the island.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Maker {
    /// From Indonesia: the sun rising over the sea.
    Suryaka,
    /// From Japan: a fir, since the name means a forest in the north.
    Kitamori,
    /// From Sweden: the tower of a town.
    Falkstad,
    /// From America: a horseshoe.
    Tolliver,
    /// From Italy: a comet.
    Verrani,
}

pub const fn badge(maker: Maker) -> Area {
    let left = 0.2 * maker as usize as f32 + 0.005;
    [left, 0.655, left + 0.19, 0.845]
}

const CHROME: [u8; 3] = [214, 216, 219];

/// A sheet with all of them: colours, normals and surfaces. Around the name there is
/// paint, in the colour of the car.
pub fn draw(side: u32) -> [Image; 3] {
    let mut sheet = Sheet::new(side);
    for (number, (words, until, yellow)) in PLATES.into_iter().enumerate() {
        let area = plate(number);
        let ground = if yellow { [222, 172, 16] } else { [228, 228, 222] };
        sheet.fill(area, ground, 0, 110, 0);
        let [left, top, right, bottom] = area;
        let (w, h) = (right - left, bottom - top);
        let dark = |sheet: &mut Sheet, strokes: &[Vec<Vec2>], width| sheet.ink(strokes, width, [17, 17, 19], [0, 120, 0], 0.4);
        let main = [left + 0.05 * w, top + 0.12 * h, right - 0.05 * w, top + 0.70 * h];
        dark(&mut sheet, &write(words, main), 0.045 * h);
        let small = [left + 0.36 * w, top + 0.80 * h, right - 0.36 * w, top + 0.93 * h];
        dark(&mut sheet, &write(until, small), 0.013 * h);
        let rim = 0.045 * h;
        let (a, b, c, d) = (left + rim, top + rim, right - rim, bottom - rim);
        dark(&mut sheet, &[vec![vec2(a, b), vec2(c, b), vec2(c, d), vec2(a, d), vec2(a, b)]], 0.016 * h);
    }
    let [left, top, right, bottom] = MAKER;
    sheet.fill(MAKER, [255; 3], 255, 80, 0);
    let (w, h) = (right - left, bottom - top);
    let area = [left + 0.03 * w, top + 0.2 * h, right - 0.03 * w, bottom - 0.2 * h];
    sheet.ink(&write("SURYAKA", area), 0.095 * h, [16, 16, 18], [0, 120, 0], 0.8);
    for maker in [Maker::Suryaka, Maker::Kitamori, Maker::Falkstad, Maker::Tolliver, Maker::Verrani] {
        emblem(&mut sheet, maker);
    }
    sheet.finish()
}

/// What a maker has on its badge, in a ring.
fn emblem(sheet: &mut Sheet, maker: Maker) {
    let area = badge(maker);
    let [left, top, right, bottom] = area;
    let (middle, half) = (vec2(0.5 * (left + right), 0.5 * (top + bottom)), 0.5 * (right - left));
    let ground = match maker {
        Maker::Suryaka => [12, 13, 16],
        Maker::Kitamori => [9, 46, 31],
        Maker::Falkstad => [13, 27, 66],
        Maker::Tolliver => [84, 13, 15],
        Maker::Verrani => [226, 222, 210],
    };
    sheet.fill(area, ground, 0, 50, 0);
    // Counted from the middle, in halves of its width, with y down.
    let line = |places: &[(f32, f32)]| -> Vec<Vec2> { places.iter().map(|&(x, y)| middle + vec2(x, y) * half).collect() };
    let bright = |sheet: &mut Sheet, strokes: &[Vec<Vec2>], width: f32| sheet.ink(strokes, width * half, CHROME, [0, 36, 255], 1.6);
    bright(sheet, &[arc(middle, Vec2::splat(0.9 * half), 0.0, 360.0)], 0.09);
    match maker {
        Maker::Suryaka => {
            let sun = middle + vec2(0.0, 0.18 * half);
            let disc: Vec<Vec<Vec2>> = (1..=6).map(|it| arc(sun, Vec2::splat(it as f32 * 0.05 * half), 180.0, 360.0)).collect();
            bright(sheet, &disc, 0.035);
            let rays: Vec<Vec<Vec2>> = [200.0_f32, 235.0, 270.0, 305.0, 340.0]
                .iter()
                .map(|it| Vec2::from_angle(it.to_radians()) * half)
                .map(|way| vec![sun + 0.44 * way, sun + 0.68 * way])
                .collect();
            bright(sheet, &rays, 0.045);
            let waves = [(0.33, 0.62), (0.50, 0.44)].map(|(down, wide)| {
                let at = |x: f32| middle + vec2(x * wide, down + 0.03 * (x * 9.0).sin()) * half;
                (0..=24).map(|it| at(it as f32 / 12.0 - 1.0)).collect()
            });
            bright(sheet, &waves, 0.035);
        }
        Maker::Kitamori => {
            let mut fir = vec![line(&[(0.0, -0.64), (0.0, 0.62)])];
            for (up, wide) in [(-0.60, 0.20), (-0.34, 0.33), (-0.06, 0.45)] {
                fir.push(line(&[(-wide, up + 1.05 * wide), (0.0, up), (wide, up + 1.05 * wide)]));
            }
            bright(sheet, &fir, 0.08);
        }
        Maker::Falkstad => {
            let right = [(0.09, -0.52), (0.09, -0.36), (0.22, -0.36), (0.22, -0.52), (0.40, -0.52), (0.40, -0.20), (0.28, -0.10), (0.28, 0.54)];
            let mut walls: Vec<(f32, f32)> = right.iter().rev().map(|&(x, y)| (-x, y)).collect();
            walls.extend(right);
            walls.push((-0.28, 0.54));
            bright(sheet, &[line(&walls)], 0.07);
            let gate = arc(middle + vec2(0.0, 0.22) * half, Vec2::splat(0.11 * half), 180.0, 360.0);
            let gate = [line(&[(-0.11, 0.54)]), gate, line(&[(0.11, 0.54)])].concat();
            bright(sheet, &[gate], 0.05);
        }
        Maker::Tolliver => {
            let bow = arc(middle + vec2(0.0, 0.08) * half, vec2(0.40, 0.42) * half, -25.0, 205.0);
            let iron = [line(&[(0.27, -0.55)]), bow, line(&[(-0.27, -0.55)])].concat();
            bright(sheet, &[iron], 0.20);
            let nails = [-10.0_f32, 25.0, 60.0, 120.0, 155.0, 190.0].map(|it| {
                let at = middle + (vec2(0.0, 0.08) + vec2(0.40, 0.42) * Vec2::from_angle(it.to_radians())) * half;
                vec![at, at + vec2(0.0, 0.02 * half)]
            });
            sheet.ink(&nails, 0.055 * half, [30, 8, 9], [0, 90, 0], 0.0);
        }
        Maker::Verrani => {
            let red = |sheet: &mut Sheet, strokes: &[Vec<Vec2>], width: f32| sheet.ink(strokes, width * half, [158, 14, 22], [0, 40, 0], 1.2);
            let star = vec2(0.26, -0.24);
            let points = (0..=10).map(|it| {
                let far = if it % 2 == 0 { 0.30 } else { 0.115 };
                let at = star + far * Vec2::from_angle((36.0 * it as f32 - 90.0).to_radians());
                (at.x, at.y)
            });
            let points: Vec<(f32, f32)> = points.collect();
            // Filled from its middle outwards.
            let rings: Vec<Vec<Vec2>> = (1..=8)
                .map(|it| {
                    let share = it as f32 / 8.0;
                    let ring: Vec<(f32, f32)> =
                        points.iter().map(|&(x, y)| (star.x + (x - star.x) * share, star.y + (y - star.y) * share)).collect();
                    line(&ring)
                })
                .collect();
            red(sheet, &rings, 0.03);
            let tails = [(0.05, -0.36, -0.55, 0.12), (0.10, -0.06, -0.42, 0.42), (0.34, 0.10, -0.06, 0.60)];
            let tails = tails.map(|(x, y, u, v)| {
                let bow = vec2(0.5 * (x + u) - 0.05, 0.5 * (y + v) - 0.12);
                let at = |t: f32| (1.0 - t) * (1.0 - t) * vec2(x, y) + 2.0 * t * (1.0 - t) * bow + t * t * vec2(u, v);
                (0..=12).map(|it| middle + at(it as f32 / 12.0) * half).collect::<Vec<Vec2>>()
            });
            red(sheet, &tails, 0.06);
        }
    }
}

/// An arc around a middle. At 0 degrees it is on the right, at 90 it is below.
fn arc(middle: Vec2, size: Vec2, from: f32, to: f32) -> Vec<Vec2> {
    let steps = ((to - from).abs() / 12.0).ceil().max(1.0) as usize;
    let at = |step: usize| (from + (to - from) * step as f32 / steps as f32).to_radians();
    (0..=steps).map(|step| middle + size * Vec2::from_angle(at(step))).collect()
}

/// How wide a letter is and its strokes, for a height of 1 downwards.
fn letter(it: char) -> (f32, Vec<Vec<Vec2>>) {
    let w = 0.50;
    let r = 0.5 * w;
    let v = |x: f32, y: f32| vec2(x * w, y);
    let round = |x: f32, y: f32, a: f32, b: f32, from: f32, to: f32| arc(v(x, y), vec2(a * w, b), from, to);
    let join = |lines: &[&[Vec2]]| lines.concat();
    let stem = vec![v(0.0, 0.0), v(0.0, 1.0)];
    let six = |turned: bool| {
        let upper = vec![v(0.0, 0.69), v(0.03, 0.42), v(0.22, 0.14), v(0.55, 0.0), v(0.9, 0.03)];
        let flip = move |line: Vec<Vec2>| line.into_iter().map(|it| if turned { vec2(w, 1.0) - it } else { it }).collect();
        vec![flip(round(0.5, 0.69, 0.5, 0.31, 0.0, 360.0)), flip(upper)]
    };
    let strokes = match it {
        '0' => {
            let line = [arc(vec2(r, r), Vec2::splat(r), 180.0, 360.0), arc(vec2(r, 1.0 - r), Vec2::splat(r), 0.0, 180.0), vec![vec2(0.0, r)]];
            vec![line.concat()]
        }
        '1' => return (0.24, vec![vec![vec2(0.0, 0.2), vec2(0.18, 0.0), vec2(0.18, 1.0)]]),
        '2' => vec![join(&[&round(0.5, 0.27, 0.5, 0.27, 190.0, 395.0), &[v(0.0, 1.0), v(1.0, 1.0)]])],
        '3' => vec![join(&[&round(0.48, 0.245, 0.46, 0.245, 205.0, 450.0), &round(0.48, 0.745, 0.52, 0.255, 270.0, 515.0)])],
        '4' => vec![vec![v(0.75, 1.0), v(0.75, 0.0), v(0.0, 0.7), v(1.0, 0.7)]],
        '5' => vec![join(&[&[v(0.92, 0.0), v(0.1, 0.0), v(0.03, 0.46)], &round(0.5, 0.69, 0.5, 0.31, 230.0, 515.0)])],
        '6' => six(false),
        '7' => vec![vec![v(0.0, 0.0), v(1.0, 0.0), v(0.3, 1.0)]],
        '8' => vec![round(0.5, 0.245, 0.44, 0.245, 0.0, 360.0), round(0.5, 0.745, 0.5, 0.255, 0.0, 360.0)],
        '9' => six(true),
        'A' => vec![vec![v(0.0, 1.0), v(0.5, 0.0), v(1.0, 1.0)], vec![v(0.19, 0.66), v(0.81, 0.66)]],
        'B' => vec![
            stem,
            join(&[&[v(0.0, 0.0), v(0.5, 0.0)], &round(0.5, 0.24, 0.42, 0.24, 270.0, 450.0), &[v(0.0, 0.48)]]),
            join(&[&[v(0.5, 0.48)], &round(0.5, 0.74, 0.5, 0.26, 270.0, 450.0), &[v(0.0, 1.0)]]),
        ],
        'D' => vec![stem, join(&[&[v(0.0, 0.0), v(0.35, 0.0)], &round(0.4, 0.5, 0.6, 0.5, 270.0, 450.0), &[v(0.0, 1.0)]])],
        'E' => vec![vec![v(0.95, 0.0), v(0.0, 0.0), v(0.0, 1.0), v(0.95, 1.0)], vec![v(0.0, 0.48), v(0.8, 0.48)]],
        'I' => return (0.0, vec![vec![Vec2::ZERO, Vec2::Y]]),
        'J' => vec![join(&[&[v(1.0, 0.0)], &arc(vec2(r, 1.0 - r), Vec2::splat(r), 0.0, 175.0)])],
        'K' => vec![stem, vec![v(0.95, 0.0), v(0.0, 0.62)], vec![v(0.34, 0.40), v(1.0, 1.0)]],
        'L' => vec![vec![v(0.0, 0.0), v(0.0, 1.0), v(0.95, 1.0)]],
        'M' => return (0.62, vec![[(0.0, 1.0), (0.0, 0.0), (0.31, 0.66), (0.62, 0.0), (0.62, 1.0)].map(Vec2::from).to_vec()]),
        'N' => vec![vec![v(0.0, 1.0), v(0.0, 0.0), v(1.0, 1.0), v(1.0, 0.0)]],
        'P' | 'R' => {
            let mut all = vec![stem, join(&[&[v(0.0, 0.0), v(0.5, 0.0)], &round(0.5, 0.27, 0.5, 0.27, 270.0, 450.0), &[v(0.0, 0.54)]])];
            if it == 'R' {
                all.push(vec![v(0.45, 0.54), v(1.0, 1.0)]);
            }
            all
        }
        'S' => vec![join(&[&round(0.5, 0.255, 0.48, 0.255, -25.0, -270.0), &round(0.5, 0.755, 0.5, 0.245, -90.0, 155.0)])],
        'T' => vec![vec![v(0.0, 0.0), v(1.0, 0.0)], vec![v(0.5, 0.0), v(0.5, 1.0)]],
        'U' => vec![join(&[&[v(0.0, 0.0)], &arc(vec2(r, 1.0 - r), Vec2::splat(r), 180.0, 0.0), &[v(1.0, 0.0)]])],
        'W' => return (0.7, vec![[(0.0, 0.0), (0.18, 1.0), (0.35, 0.36), (0.52, 1.0), (0.7, 0.0)].map(Vec2::from).to_vec()]),
        'Y' => vec![vec![v(0.0, 0.0), v(0.5, 0.5), v(1.0, 0.0)], vec![v(0.5, 0.5), v(0.5, 1.0)]],
        '.' => return (0.0, vec![vec![vec2(0.0, 0.5), vec2(0.0, 0.52)]]),
        _ => return (0.16, Vec::new()),
    };
    (w, strokes)
}

/// The strokes of some words, as large as they fit into the middle of an area.
fn write(words: &str, [left, top, right, bottom]: Area) -> Vec<Vec<Vec2>> {
    const GAP: f32 = 0.26;
    let letters: Vec<(f32, Vec<Vec<Vec2>>)> = words.chars().map(letter).collect();
    let wide = letters.iter().map(|it| it.0 + GAP).sum::<f32>() - GAP;
    let high = bottom - top;
    // Names spread over all of their width, and long numbers move together.
    let across = (right - left) / wide;
    let scale = vec2(across.min(1.25 * high), high);
    let mut at = 0.5 * (left + right) - 0.5 * wide * scale.x;
    let mut strokes = Vec::new();
    for (width, lines) in letters {
        let place = |it: Vec2| vec2(at, top) + it * scale;
        strokes.extend(lines.into_iter().map(|line| line.into_iter().map(place).collect::<Vec<Vec2>>()));
        at += (width + GAP) * scale.x;
    }
    strokes
}

struct Sheet {
    side: u32,
    colours: Image,
    surfaces: Image,
    /// How far each pixel is raised, in pixels.
    high: Vec<f32>,
}

impl Sheet {
    fn new(side: u32) -> Self {
        let plain = |pixel| Image { width: side, height: side, pixels: vec![pixel; (side * side) as usize] };
        Self { side, colours: plain([20, 20, 20, 0]), surfaces: plain([255, 200, 0, 255]), high: vec![0.0; (side * side) as usize] }
    }

    fn pixels(&self, [left, top, right, bottom]: Area) -> impl Iterator<Item = (usize, Vec2)> + use<> {
        let side = self.side;
        let cell = |at: f32| (at * side as f32).clamp(0.0, side as f32) as u32;
        let across = cell(left)..cell(right).max(cell(left));
        (cell(top)..cell(bottom)).flat_map(move |y| across.clone().map(move |x| (x, y))).map(move |(x, y)| {
            ((y * side + x) as usize, vec2(x as f32 + 0.5, y as f32 + 0.5) / side as f32)
        })
    }

    fn fill(&mut self, area: Area, [r, g, b]: [u8; 3], paint: u8, rough: u8, metal: u8) {
        for (index, _) in self.pixels(area) {
            self.colours.pixels[index] = [r, g, b, paint];
            self.surfaces.pixels[index] = [255, rough, metal, 255];
        }
    }

    /// Draws strokes of a width. `finish` says how much paint of the car there is on
    /// them, how rough they are and how much of a metal, and `raised` how far they
    /// stand out, in pixels.
    fn ink(&mut self, strokes: &[Vec<Vec2>], width: f32, colour: [u8; 3], finish: [u8; 3], raised: f32) {
        let pixel = 1.0 / self.side as f32;
        let round = 0.5 * width + 2.0 * pixel;
        for line in strokes {
            for pair in line.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let (low, high) = (a.min(b) - round, a.max(b) + round);
                for (index, at) in self.pixels([low.x, low.y, high.x, high.y]) {
                    let t = ((at - a).dot(b - a) / (b - a).length_squared().max(1e-12)).clamp(0.0, 1.0);
                    let away = (at.distance(a.lerp(b, t)) - 0.5 * width) / pixel;
                    let covers = (0.5 - away).clamp(0.0, 1.0);
                    if covers > 0.0 {
                        let mix = |old: u8, new: u8| (f32::from(old) + (f32::from(new) - f32::from(old)) * covers).round() as u8;
                        let [r, g, b, a] = self.colours.pixels[index];
                        self.colours.pixels[index] = [mix(r, colour[0]), mix(g, colour[1]), mix(b, colour[2]), mix(a, finish[0])];
                        let [shade, rough, metal, rest] = self.surfaces.pixels[index];
                        self.surfaces.pixels[index] = [shade, mix(rough, finish[1]), mix(metal, finish[2]), rest];
                    }
                    let height = raised * (0.5 - away / 1.5).clamp(0.0, 1.0);
                    self.high[index] = self.high[index].max(height);
                }
            }
        }
    }

    fn finish(self) -> [Image; 3] {
        let side = self.side as usize;
        let at = |x: usize, y: usize| self.high[y.min(side - 1) * side + x.min(side - 1)];
        let pixels = (0..side * side).map(|index| {
            let (x, y) = (index % side, index / side);
            let across = 0.5 * (at(x + 1, y) - at(x.saturating_sub(1), y));
            let down = 0.5 * (at(x, y + 1) - at(x, y.saturating_sub(1)));
            // Green points up the picture.
            let normal = glam::vec3(-across, down, 1.0).normalize() * 127.5 + 127.5;
            [normal.x.round() as u8, normal.y.round() as u8, 0, 255]
        });
        let normals = Image { width: self.side, height: self.side, pixels: pixels.collect() };
        [self.colours, normals, self.surfaces]
    }
}
