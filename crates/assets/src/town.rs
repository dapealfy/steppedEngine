//! What buildings are made of: scans of walls and roofs, carved stone that is
//! worked out here, and the pictures of signs.

use std::path::Path;

use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};

use crate::image::{linear, srgb};
use crate::{Content, Format, Image, PackWriter, compress};

/// The file in the library that holds the textures.
pub const FILE: &str = "town.pack";
/// Pixels along each side of every texture.
const SIDE: u32 = 1024;

#[derive(Clone, Copy)]
enum Source {
    /// From Poly Haven. Its average becomes a middle grey, so that every
    /// building can give it a colour of its own.
    Scan,
    Made(fn() -> Relief),
    /// Drawn by scripts/make-signs.py or scripts/make-notes.py, and kept as it is.
    Picture,
}

/// Their order matches the layers in town.rs of studio-render.
const SURFACES: [(&str, Source); RELIEFS] = [
    ("painted_plaster_wall", Source::Scan),
    ("worn_mossy_plasterwall", Source::Scan),
    ("red_brick", Source::Scan),
    ("roof_09", Source::Scan),
    ("roof_tiles", Source::Scan),
    ("thatch_roof_angled", Source::Scan),
    ("wood_planks", Source::Scan),
    ("worn_corrugated_iron", Source::Scan),
    ("painted_metal_shutter", Source::Scan),
    ("volcanic_rock_tiles", Source::Scan),
    ("stone_tile_wall", Source::Scan),
    ("terracotta_floor_tiles", Source::Scan),
    ("bamboo_wall_02", Source::Scan),
    ("concrete_pavement", Source::Scan),
    ("carved bands", Source::Made(bands)),
    ("carved panel", Source::Made(panel)),
    ("damaged_plaster", Source::Scan),
    ("blue_plaster_weathered", Source::Scan),
    ("rustic_stone_wall", Source::Scan),
    ("worn_brick_floor", Source::Scan),
    ("mossy_stone_wall", Source::Scan),
];

/// Pages of signs, `signs-1` and so on, which come after all surfaces, and after them those
/// of the stores and of the banknotes. The goods on the shelves of shops are the last layer.
const SIGN_PAGES: usize = 41;
const STORES: [&str; 6] = ["stores/cicak", "stores/nyala", "stores/suluh", "stores/goods", "stores/kilat", "stores/kilat-walls"];
/// The banknotes, `notes-1` for a thousand rusos up to a hundred thousand: the front of each
/// in the upper half of its page and the back in the lower one.
pub const NOTE_PAGES: usize = 7;
/// Which page of the signs the first of them is.
pub const FIRST_NOTE: usize = SIGN_PAGES + STORES.len();

fn layers() -> impl Iterator<Item = (String, Source)> {
    let notes = (1..=NOTE_PAGES).map(|page| format!("notes-{page}"));
    let pages = (1..=SIGN_PAGES).map(|page| format!("signs-{page}"))
        .chain(STORES.map(String::from)).chain(notes).chain(["shelves".into()]);
    SURFACES.map(|(name, source)| (name.to_string(), source)).into_iter().chain(pages.map(|it| (it, Source::Picture)))
}

/// What the pack says about itself. It has a block for the colours of each layer,
/// with the height in alpha, and then one for the normals of each layer that is
/// not just a picture. Each has all mip levels.
#[derive(Serialize, Deserialize)]
pub struct TownIndex {
    pub side: u32,
    pub levels: u32,
    pub layers: Vec<String>,
}

/// How many layers there are, and how many of them have a relief. Those come first.
pub const LAYERS: usize = RELIEFS + SIGN_PAGES + STORES.len() + NOTE_PAGES + 1;
pub const RELIEFS: usize = 21;

/// The pictures of a pack, for programs that cannot read it.
pub struct Pictures(crate::Pack<TownIndex>);

impl Pictures {
    pub fn open(path: &Path) -> Result<Self, String> {
        let pack = crate::Pack::<TownIndex>::open(path)?;
        if pack.about.layers.len() != LAYERS {
            return Err(format!("{} was made by another version of the app", path.display()));
        }
        Ok(Self(pack))
    }

    /// The colours of a layer.
    pub fn colours(&mut self, layer: usize) -> Result<Image, String> {
        self.read(layer, Format::Colour)
    }

    /// The normals of one of the first layers, which have a relief.
    pub fn normals(&mut self, layer: usize) -> Result<Image, String> {
        let mut image = self.read(LAYERS + layer, Format::Pair)?;
        for pixel in &mut image.pixels {
            let [x, y] = [0, 1].map(|it| f32::from(pixel[it]) / 127.5 - 1.0);
            let z = (1.0 - x * x - y * y).max(0.0).sqrt();
            *pixel = [pixel[0], pixel[1], ((z * 0.5 + 0.5) * 255.0).round() as u8, 255];
        }
        Ok(image)
    }

    fn read(&mut self, block: usize, format: Format) -> Result<Image, String> {
        let side = self.0.about.side;
        let bytes = self.0.read(block)?;
        // The finest level comes first.
        Ok(crate::decompress(&bytes[..format.size(side, side)], format, side, side))
    }
}

/// Turns everything into one file that the GPU can read directly. `pictures` is
/// where the drawn ones lie.
pub fn prepare(
    downloads: &Path,
    pictures: &Path,
    to: &Path,
    look_at: Option<&Path>,
    mut tell: impl FnMut(&str),
) -> Result<(), String> {
    let mut pack = PackWriter::create(to)?;
    let mut count = 0;
    let mut reliefs: Vec<Vec<u8>> = Vec::new();
    for (index, (name, source)) in layers().enumerate() {
        tell(&name);
        let [colours, normals] = match source {
            Source::Scan => scan(&downloads.join(&name))?,
            Source::Made(make) => make().finished(),
            Source::Picture => {
                let mut image = Image::read(&pictures.join(&name).with_extension("jpg"))?;
                image.pixels.iter_mut().for_each(|it| it[3] = 128);
                let flat = vec![[128, 128, 255, 255]; image.pixels.len()];
                let normals = Image { pixels: flat, ..image.clone() };
                [image, normals]
            }
        };
        if (colours.width, colours.height) != (SIDE, SIDE) {
            return Err(format!("{name} is not {SIDE} pixels wide"));
        }
        if let Some(folder) = look_at {
            let mut solid = colours.clone();
            solid.pixels.iter_mut().for_each(|it| it[3] = 255);
            solid.write_for_viewing(&folder.join(format!("{}.png", name.replace('/', "-"))))?;
        }
        let levels = if name.starts_with("notes-") { print_levels(colours) } else { colours.levels(Content::Colour) };
        count = levels.len() as u32;
        let blocks = levels.iter().flat_map(|level| compress(level, Format::Colour));
        pack.add(&blocks.collect::<Vec<u8>>())?;
        if index < RELIEFS {
            let levels = normals.levels(Content::Normal);
            let blocks = levels.iter().flat_map(|level| compress(level, Format::Pair));
            reliefs.push(blocks.collect());
        }
    }
    for relief in &reliefs {
        pack.add(relief)?;
    }
    pack.finish(TownIndex {
        side: SIDE,
        levels: count,
        layers: layers().map(|it| it.0).collect(),
    })
}

/// A page of fine print with all its smaller versions. Lines that lie closer than the pixels
/// of a smaller version would turn into stripes that are not there if four pixels were simply
/// made one, and those flicker as soon as a note moves. So each pixel is weighed out of eight
/// along each side, which takes such lines away and leaves the rest sharp.
fn print_levels(image: Image) -> Vec<Image> {
    const WEIGHTS: [f32; 8] = [-0.00887, -0.04194, 0.1165, 0.43431, 0.43431, 0.1165, -0.04194, -0.00887];
    let mut levels = vec![image];
    while let Some(last) = levels.last().filter(|last| last.width.max(last.height) > 1) {
        let (wide, high) = (last.width as usize, last.height as usize);
        let (width, height) = ((wide / 2).max(1), (high / 2).max(1));
        let light: Vec<[f32; 3]> = last.pixels.iter().map(|it| [linear(it[0]), linear(it[1]), linear(it[2])]).collect();
        // What lies around a place along one side, from three before it to four after it.
        let weighed = |around: &dyn Fn(usize) -> [f32; 3], most: usize, middle: usize| {
            let mut sum = [0.0_f32; 3];
            for (step, weight) in WEIGHTS.iter().enumerate() {
                let part = around((2 * middle + step).saturating_sub(3).min(most - 1));
                (0..3).for_each(|it| sum[it] += weight * part[it]);
            }
            sum
        };
        let rows: Vec<[f32; 3]> = (0..width * high).map(|at| weighed(&|x| light[at / width * wide + x], wide, at % width)).collect();
        let pixels = (0..width * height).map(|at| {
            let [red, green, blue] = weighed(&|y| rows[y * width + at % width], high, at / width);
            [srgb(red), srgb(green), srgb(blue), last.pixels[0][3]]
        });
        let next = Image { width: width as u32, height: height as u32, pixels: pixels.collect() };
        levels.push(next);
    }
    levels
}

/// A scan whose average is a middle grey, with its height in alpha.
fn scan(folder: &Path) -> Result<[Image; 2], String> {
    let read = |name: &str| Image::read(&folder.join(name).with_extension("jpg"));
    let mut colours = read("Diffuse")?;
    let open = read("arm")?;
    // Some came without their heights. What lies deep sees less of the sky, so that says it as well.
    let relief = if folder.join("Displacement.jpg").exists() { read("Displacement")? } else { open.clone() };
    let count = colours.pixels.len() as f64;
    let mean = |image: &Image, value: &dyn Fn(&[u8; 4]) -> f32| {
        (image.pixels.iter().map(|it| f64::from(value(it))).sum::<f64>() / count) as f32
    };
    let usual: [f32; 3] = std::array::from_fn(|it| mean(&colours, &|pixel| linear(pixel[it])).max(1e-3));
    let light = mean(&open, &|pixel| f32::from(pixel[0])).max(1.0);
    let (mut low, mut high) = (255, 0);
    for pixel in relief.pixels.iter().step_by(7) {
        (low, high) = (low.min(pixel[0]), high.max(pixel[0]));
    }
    let span = f32::from(high.saturating_sub(low).max(1));
    for ((pixel, open), relief) in colours.pixels.iter_mut().zip(&open.pixels).zip(&relief.pixels) {
        let shade = 1.0 + 0.6 * (f32::from(open[0]) / light - 1.0);
        for channel in 0..3 {
            pixel[channel] = srgb((0.5 * linear(pixel[channel]) / usual[channel] * shade).min(1.0));
        }
        let height = (f32::from(relief[0]) - f32::from(low)) / span;
        pixel[3] = (height.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    Ok([colours, read("nor_gl")?])
}

/// Stone that is carved by pressing round shapes out of it. It goes on without
/// a seam from its right side to its left one.
struct Relief {
    heights: Vec<f32>,
    /// Nothing is carved above and below these rows.
    rows: (f32, f32),
}

impl Relief {
    fn new() -> Self {
        Self {
            heights: vec![0.0; (SIDE * SIDE) as usize],
            rows: (0.0, SIDE as f32),
        }
    }

    /// Raises every pixel around a place to what `shape` makes of its distance.
    fn press(&mut self, at: Vec2, reach: f32, shape: impl Fn(f32) -> f32) {
        let side = SIDE as i32;
        for y in (at.y - reach).floor() as i32..=(at.y + reach).ceil() as i32 {
            if (y as f32) < self.rows.0 || y as f32 >= self.rows.1 || !(0..side).contains(&y) {
                continue;
            }
            for x in (at.x - reach).floor() as i32..=(at.x + reach).ceil() as i32 {
                let distance = vec2(x as f32 + 0.5, y as f32 + 0.5).distance(at);
                if distance < reach {
                    let index = (y * side + x.rem_euclid(side)) as usize;
                    self.heights[index] = self.heights[index].max(shape(distance / reach));
                }
            }
        }
    }

    /// A round bead that reaches from `low` to `high`.
    fn bead(&mut self, at: Vec2, radius: f32, low: f32, high: f32) {
        self.press(at, radius, |t| low + (high - low) * (1.0 - t * t).sqrt());
    }

    /// A stem along a line, with a radius and a height at each place.
    fn stem(&mut self, line: &[(Vec2, f32, f32)]) {
        for pair in line.windows(2) {
            let steps = (pair[0].0.distance(pair[1].0) / 2.0).ceil().max(1.0) as usize;
            for step in 0..steps {
                let t = step as f32 / steps as f32;
                let mix = |a: f32, b: f32| a + (b - a) * t;
                let radius = mix(pair[0].1, pair[1].1);
                self.bead(pair[0].0.lerp(pair[1].0, t), radius, 0.3, mix(pair[0].2, pair[1].2));
            }
        }
    }

    /// A leaf with a groove along its middle and a curled point.
    fn leaf(&mut self, from: Vec2, angle: f32, long: f32, wide: f32, curl: f32, high: f32) {
        let mut at = from;
        let mut angle = angle;
        let steps = 14;
        for step in 0..=steps {
            let t = step as f32 / steps as f32;
            let width = wide * (std::f32::consts::PI * (0.18 + 0.82 * t)).sin().max(0.12);
            let aside = Vec2::from_angle(angle + std::f32::consts::FRAC_PI_2) * width * 0.5;
            let top = high * (0.86 + 0.14 * t);
            for side in [-1.0, 1.0] {
                self.bead(at + aside * side, width * 0.62, 0.25, top);
            }
            at += Vec2::from_angle(angle) * long / steps as f32;
            angle += curl / steps as f32;
        }
    }

    /// A stem that rolls up into a spiral, with leaves along its outer side.
    fn scroll(&mut self, middle: Vec2, radius: f32, start: f32, turn: f32, flip: f32) {
        let steps = 90;
        let mut line = Vec::with_capacity(steps + 1);
        for step in 0..=steps {
            let t = step as f32 / steps as f32;
            let angle = start + flip * turn * t;
            let away = radius * (1.0 - 0.86 * t).powf(0.9);
            line.push((middle + Vec2::from_angle(angle) * away, radius * (0.115 - 0.045 * t), 0.78 + 0.1 * t));
        }
        for leaf in 0..9 {
            let index = 4 + leaf * 6;
            let (at, _, _) = line[index];
            let out = (at - middle).to_angle();
            let size = radius * (0.62 - 0.045 * leaf as f32);
            self.leaf(at, out - flip * 0.75, size, size * 0.42, flip * 1.5, 0.66);
        }
        self.stem(&line);
        self.bead(middle, radius * 0.2, 0.4, 1.0);
    }

    /// The colours with the height in alpha, and the normals.
    fn finished(self) -> [Image; 2] {
        let side = SIDE as i32;
        let at = |x: i32, y: i32| {
            self.heights[(y.clamp(0, side - 1) * side + x.rem_euclid(side)) as usize]
        };
        // How much lower a place lies than what is around it.
        let ring: Vec<(i32, i32)> = (0..12)
            .map(|it| Vec2::from_angle(it as f32 * std::f32::consts::FRAC_PI_6) * if it % 2 == 0 { 9.0 } else { 20.0 })
            .map(|it| (it.x as i32, it.y as i32))
            .collect();
        let grain = |x: i32, y: i32| {
            let value = (x as u32).wrapping_mul(0x9e37_79b9) ^ (y as u32).wrapping_mul(0x85eb_ca6b);
            let value = (value ^ value >> 15).wrapping_mul(0x2c1b_3c6d);
            (value >> 24) as f32 / 255.0 - 0.5
        };
        let mut colours = Vec::with_capacity(self.heights.len());
        let mut normals = Vec::with_capacity(self.heights.len());
        for y in 0..side {
            for x in 0..side {
                let here = at(x, y);
                let around = ring.iter().map(|&(dx, dy)| at(x + dx, y + dy)).sum::<f32>() / ring.len() as f32;
                let hollow = ((around - here) * 1.7).clamp(-0.35, 0.9);
                let shade = 0.55 * (0.48 + 0.60 * here) * (1.0 - 0.80 * hollow) + 0.05 * grain(x, y);
                let grey = srgb(shade.clamp(0.05, 1.0));
                colours.push([grey, grey, grey, (here.clamp(0.0, 1.0) * 255.0) as u8]);
                let slope = vec2(at(x + 1, y) - at(x - 1, y), at(x, y + 1) - at(x, y - 1)) * 9.0;
                let length = (1.0 + slope.length_squared()).sqrt();
                let part = |value: f32| ((value * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
                normals.push([part(-slope.x / length), part(slope.y / length), 255, 255]);
            }
        }
        let image = |pixels| Image {
            width: SIDE,
            height: SIDE,
            pixels,
        };
        [image(colours), image(normals)]
    }
}

/// Four bands of ornament, one below the other: scrolls of leaves, a key fret,
/// lotus petals, and flowers in diamonds. The town's builder knows their rows.
fn bands() -> Relief {
    let mut made = Relief::new();
    let side = SIDE as f32;
    let edge = |made: &mut Relief, rows: (f32, f32)| {
        made.rows = rows;
        for y in [rows.0 + 9.0, rows.1 - 9.0] {
            made.stem(&[(vec2(0.0, y), 9.0, 0.7), (vec2(side, y), 9.0, 0.7)]);
        }
    };

    // Leaves that roll up on both sides of a winding stem.
    let rows = (0.0, 0.4 * side);
    edge(&mut made, rows);
    let middle = 0.5 * (rows.0 + rows.1);
    let period = side / 3.0;
    let wave = |x: f32| middle + 78.0 * (x / period * std::f32::consts::TAU).sin();
    let line: Vec<_> = (0..=256)
        .map(|it| it as f32 * side / 256.0)
        .map(|x| (vec2(x, wave(x)), 13.0, 0.82))
        .collect();
    for repeat in 0..3 {
        let from = repeat as f32 * period;
        made.scroll(vec2(from + 0.25 * period, middle - 62.0), 104.0, 1.9, 9.6, 1.0);
        made.scroll(vec2(from + 0.75 * period, middle + 62.0), 104.0, -1.24, 9.6, -1.0);
    }
    made.stem(&line);

    // A fret of straight lines.
    let rows = (0.4 * side, 0.6 * side);
    edge(&mut made, rows);
    let period = side / 8.0;
    let unit = period / 6.0;
    let y = |step: f32| rows.0 + 30.0 + (rows.1 - rows.0 - 60.0) * step / 5.0;
    for repeat in 0..8 {
        let x = |step: f32| (repeat as f32 * 6.0 + step) * unit;
        let line = [
            (0.0, 5.0), (0.0, 0.0), (5.0, 0.0), (5.0, 4.0), (2.0, 4.0), (2.0, 2.0), (3.5, 2.0),
        ];
        let run: Vec<_> = line.iter().map(|&(a, b)| (vec2(x(a), y(b)), 9.0, 0.8)).collect();
        made.stem(&run);
        made.stem(&[(vec2(x(0.0), y(5.0)), 9.0, 0.8), (vec2(x(6.0), y(5.0)), 9.0, 0.8)]);
    }

    // Two rows of petals that overlap.
    let rows = (0.6 * side, 0.8 * side);
    edge(&mut made, rows);
    let count = 12;
    for (row, shift, high) in [(0.0, 0.5, 0.62), (1.0, 0.0, 0.9)] {
        for petal in 0..count {
            let x = (petal as f32 + shift) * side / count as f32;
            let foot = rows.1 - 22.0;
            let tall = 150.0 - 34.0 * row;
            made.leaf(vec2(x, foot), -std::f32::consts::FRAC_PI_2, tall, 46.0, 0.0, high);
            made.bead(vec2(x, foot - tall * 0.42), 15.0, 0.5, high + 0.1);
        }
    }

    // Flowers between crossed ribbons.
    let rows = (0.8 * side, side);
    edge(&mut made, rows);
    let count = 8;
    let wide = side / count as f32;
    let (top, bottom) = (rows.0 + 18.0, rows.1 - 18.0);
    let middle = 0.5 * (top + bottom);
    for one in 0..count {
        let x = one as f32 * wide;
        made.stem(&[(vec2(x, top), 7.0, 0.7), (vec2(x + wide, bottom), 7.0, 0.7)]);
        made.stem(&[(vec2(x, bottom), 7.0, 0.7), (vec2(x + wide, top), 7.0, 0.7)]);
        for petal in 0..4 {
            let angle = petal as f32 * std::f32::consts::FRAC_PI_2;
            made.leaf(vec2(x, middle), angle, 44.0, 26.0, 0.0, 0.85);
        }
        made.bead(vec2(x, middle), 13.0, 0.5, 1.0);
    }
    made
}

/// A panel with a flower in the middle, and leaves that fill its corners.
fn panel() -> Relief {
    let mut made = Relief::new();
    let side = SIDE as f32;
    let half = 0.5 * side;
    // A frame of two ribs.
    for (inset, radius, high) in [(26.0, 22.0, 0.95), (70.0, 10.0, 0.7)] {
        let (a, b) = (inset, side - inset);
        let ring = [vec2(a, a), vec2(b, a), vec2(b, b), vec2(a, b), vec2(a, a)];
        let line: Vec<_> = ring.iter().map(|&at| (at, radius, high)).collect();
        made.stem(&line);
    }
    made.rows = (84.0, side - 84.0);
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let at = |x: f32, y: f32| vec2(half + sx * x, half + sy * y);
        let turn = sx * sy;
        // One large scroll in each corner, and a smaller one beside it.
        let angle = |x: f32, y: f32| vec2(sx * x, sy * y).to_angle();
        made.scroll(at(262.0, 268.0), 132.0, angle(-1.0, -0.2), 9.4, -turn);
        made.scroll(at(118.0, 352.0), 74.0, angle(0.4, 1.0), 8.2, turn);
        made.scroll(at(356.0, 112.0), 72.0, angle(1.0, 0.2), 8.2, -turn);
        made.leaf(at(150.0, 150.0), angle(1.0, 1.0), 150.0, 62.0, 0.5 * turn, 0.7);
    }
    let middle = Vec2::splat(half);
    let ring: Vec<_> = (0..=64)
        .map(|it| Vec2::from_angle(it as f32 / 64.0 * std::f32::consts::TAU))
        .map(|it| (middle + it * 176.0, 13.0, 0.92))
        .collect();
    made.stem(&ring);
    for (count, long, wide, shift, high) in [(12, 158.0, 62.0, 0.0, 0.72), (8, 112.0, 58.0, 0.2, 0.86), (6, 64.0, 40.0, 0.0, 0.95)] {
        for petal in 0..count {
            let angle = (petal as f32 + shift) / count as f32 * std::f32::consts::TAU;
            made.leaf(middle + Vec2::from_angle(angle) * 14.0, angle, long, wide, 0.25, high);
        }
    }
    made.bead(middle, 30.0, 0.6, 1.0);
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fine_lines_are_gone_from_the_smaller_versions_of_a_print() {
        // Lines three pixels apart: halved, they would be stripes six pixels apart.
        let stripe = |x: u32| if x.is_multiple_of(3) { [40, 40, 40, 128] } else { [230, 230, 230, 128] };
        let image = Image { width: 96, height: 96, pixels: (0..96 * 96).map(|at| stripe(at % 96)).collect() };
        let spread = |image: &Image| {
            let row = &image.pixels[image.width as usize * 8..][8..image.width as usize - 8];
            let (low, high) = row.iter().fold((255, 0), |(low, high), it| (low.min(it[0]), high.max(it[0])));
            high - low
        };
        let plain = image.clone().levels(Content::Colour);
        let print = print_levels(image);
        assert_eq!(print.len(), plain.len());
        assert!(print.iter().zip(&plain).all(|(a, b)| (a.width, a.height) == (b.width, b.height)));
        assert!(spread(&plain[1]) > 45 && spread(&print[1]) < 25, "{} and {}", spread(&plain[1]), spread(&print[1]));
        // What is even stays as it is, as light as before.
        let even = print_levels(Image { width: 16, height: 16, pixels: vec![[180, 90, 20, 128]; 256] });
        assert!(even.iter().all(|it| it.pixels.iter().all(|it| it[0].abs_diff(180) <= 1 && it[1].abs_diff(90) <= 1 && it[3] == 128)));
    }

    #[test]
    fn carvings_have_depth_and_no_seam() {
        for made in [bands(), panel()] {
            let side = SIDE as usize;
            let filled = made.heights.iter().filter(|it| **it > 0.3).count();
            let share = filled as f32 / made.heights.len() as f32;
            assert!((0.35..0.95).contains(&share), "{share}");
            let step = |x: usize, y: usize| {
                let next = (x + 1) % side;
                (made.heights[y * side + next] - made.heights[y * side + x]).abs()
            };
            let mean = |x: usize| (0..side).map(|y| step(x, y)).sum::<f32>() / side as f32;
            let usual = (0..side).step_by(16).map(mean).sum::<f32>() / (side / 16) as f32;
            assert!(mean(side - 1) < 4.0 * usual + 0.01);
        }
    }
}
