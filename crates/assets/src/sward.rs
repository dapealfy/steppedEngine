//! Grass as the ground shows it: a lawn drawn blade by blade, as somebody sees it who looks
//! down at their feet, and a meadow as it looks from further away. No scan of grass comes
//! with the app, and the forest floor that stood in for it was one green with twigs in it.

use std::path::Path;

use glam::{Vec2, Vec3, vec2, vec3};

use crate::ground::{GroundIndex, Prepared, write_png};
use crate::mesh::{Dice, mix, smoothstep};
use crate::{Content, Format, Image, PackWriter, compress, srgb};

/// The file in the library that holds it. A material in it takes the place of the one that
/// ground.pack has under the same name.
pub const FILE: &str = "sward.pack";
/// Pixels along each side, as many as the scans of the ground have.
const SIDE: usize = 2048;
/// How much ground each picture covers from side to side, in metres.
const LAWN: f32 = 2.0;
const MEADOW: f32 = 34.0;

/// The colours of blades, in linear light, and how many of them have each: fresh, in the
/// sun, deep, olive, bluish, and dry.
const GREENS: [(Vec3, f32); 6] = [
    (vec3(0.085, 0.165, 0.030), 0.30),
    (vec3(0.170, 0.235, 0.045), 0.22),
    (vec3(0.042, 0.092, 0.020), 0.16),
    (vec3(0.125, 0.150, 0.036), 0.14),
    (vec3(0.060, 0.130, 0.048), 0.08),
    (vec3(0.300, 0.250, 0.105), 0.10),
];
const STRAW: Vec3 = vec3(0.330, 0.265, 0.120);

/// A square of ground seen from above, which goes on with its other side wherever it ends.
struct Sheet {
    /// In linear light.
    colours: Vec<Vec3>,
    /// How high whatever is seen stands, in metres.
    heights: Vec<f32>,
    /// Metres from one pixel to the next.
    step: f32,
}

/// One blade of grass as it lies there.
struct Blade {
    root: Vec2,
    /// Where it points, and how far its tip is from its root, both seen from above.
    way: Vec2,
    reach: f32,
    /// How far its tip is off that line, as a share of the reach.
    curl: f32,
    wide: f32,
    /// How high its tip is.
    top: f32,
    colour: Vec3,
    /// How much of its width is left at the tip: none if it grew, some if it was mown.
    blunt: f32,
    /// How far its tip has dried, from 0 to 1.
    dry: f32,
}

impl Sheet {
    fn new(metres: f32) -> Self {
        Self {
            colours: vec![Vec3::ZERO; SIDE * SIDE],
            heights: vec![0.0; SIDE * SIDE],
            step: metres / SIDE as f32,
        }
    }

    fn index(x: i32, y: i32) -> usize {
        let side = SIDE as i32;
        (y.rem_euclid(side) * side + x.rem_euclid(side)) as usize
    }

    /// A round dot, so many pixels wide, over whatever does not stand clearly higher.
    fn dot(&mut self, at: Vec2, radius: f32, colour: Vec3, height: f32) {
        let reach = radius + 0.5;
        let (low, high) = ((at - reach).floor(), (at + reach).ceil());
        for y in low.y as i32..=high.y as i32 {
            for x in low.x as i32..=high.x as i32 {
                let away = vec2(x as f32 + 0.5, y as f32 + 0.5).distance(at);
                let cover = (reach - away).clamp(0.0, 1.0);
                let index = Self::index(x, y);
                if cover > 0.0 && height + 0.003 >= self.heights[index] {
                    self.colours[index] = self.colours[index].lerp(colour, cover);
                    self.heights[index] = mix(self.heights[index], height, cover);
                }
            }
        }
    }

    /// Dark at its root and light at its tip, which hangs over.
    fn draw(&mut self, blade: &Blade) {
        let steps = (2.0 * blade.reach / self.step).ceil().max(1.0) as usize;
        let aside = blade.way.perp() * blade.curl * blade.reach;
        for step in 0..=steps {
            let t = step as f32 / steps as f32;
            let at = blade.root + blade.way * blade.reach * t + aside * t * t;
            let slim = blade.blunt + (1.0 - blade.blunt) * (1.0 - t.powf(1.6));
            let lit = mix(0.42, 1.12, smoothstep(0.0, 0.65, t));
            let colour = (blade.colour * lit).lerp(STRAW, blade.dry * smoothstep(0.55, 1.0, t));
            let height = blade.top * (1.0 - (1.0 - t) * (1.0 - t)).powf(0.8);
            self.dot(at / self.step, 0.5 * blade.wide * slim / self.step, colour, height);
        }
    }

    /// Blades from low to high, so that each lies over those below it.
    fn grow(&mut self, mut blades: Vec<Blade>) {
        blades.sort_by(|a, b| a.top.total_cmp(&b.top));
        blades.iter().for_each(|blade| self.draw(blade));
    }

    /// Whatever lies lower than what is around it gets less light: the gaps between blades
    /// are dark. `around` is how far that looks, in pixels, and `deep` the depth in metres at
    /// which a gap is as dark as it gets.
    fn shade(&mut self, around: usize, deep: f32) {
        let mean = blurred(&blurred(&self.heights, around), around);
        for ((colour, height), mean) in self.colours.iter_mut().zip(&self.heights).zip(&mean) {
            *colour *= mix(0.30, 1.0, smoothstep(-deep, 0.25 * deep, height - mean));
        }
    }

    /// Colours with the height in alpha, and the way the surface leans. `steep` is how much
    /// of the slopes shows in that.
    fn images(&self, steep: f32) -> [Image; 2] {
        let highest = self.heights.iter().copied().fold(1e-6, f32::max);
        let image = |pixels: Vec<[u8; 4]>| Image { width: SIDE as u32, height: SIDE as u32, pixels };
        let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        let colours = self.colours.iter().zip(&self.heights).map(|(colour, height)| {
            let [r, g, b] = colour.to_array().map(srgb);
            [r, g, b, byte(0.1 + 0.8 * height / highest)]
        });
        let normals = (0..SIDE * SIDE).map(|index| {
            let (x, y) = ((index % SIDE) as i32, (index / SIDE) as i32);
            let at = |x: i32, y: i32| self.heights[Self::index(x, y)];
            let rise = vec2(at(x + 1, y) - at(x - 1, y), at(x, y + 1) - at(x, y - 1)) * steep / (2.0 * self.step);
            // Green points up the picture, as in the scans.
            let normal = vec3(-rise.x, rise.y, 1.0).normalize();
            [byte(normal.x * 0.5 + 0.5), byte(normal.y * 0.5 + 0.5), 255, 255]
        });
        [image(colours.collect()), image(normals.collect())]
    }

    fn mean(&self) -> Vec3 {
        self.colours.iter().sum::<Vec3>() / self.colours.len() as f32
    }

    /// Gives it another average colour.
    fn tone(&mut self, mean: Vec3) {
        let by = mean / self.mean();
        self.colours.iter_mut().for_each(|colour| *colour *= by);
    }
}

/// The average of so many pixels to each side, with the other side of the picture beyond its
/// edges.
fn blurred(values: &[f32], around: usize) -> Vec<f32> {
    let along = |values: &[f32], down: bool| -> Vec<f32> {
        let at = |line: usize, place: usize| if down { values[place * SIDE + line] } else { values[line * SIDE + place] };
        let mut blurred = vec![0.0; SIDE * SIDE];
        let count = (2 * around + 1) as f32;
        for line in 0..SIDE {
            let mut sum: f32 = (0..=2 * around).map(|it| at(line, (it + SIDE - around) % SIDE)).sum();
            for place in 0..SIDE {
                blurred[if down { place * SIDE + line } else { line * SIDE + place }] = sum / count;
                sum += at(line, (place + around + 1) % SIDE) - at(line, (place + SIDE - around) % SIDE);
            }
        }
        blurred
    };
    along(&along(values, false), true)
}

/// Soft patches from 0 to 1, so many of them along each side, that repeat with the picture.
fn patches(at: Vec2, cells: i32, seed: u32) -> f32 {
    let corner = |x: i32, y: i32| {
        let mut dice = Dice::new(seed, (y.rem_euclid(cells) * cells + x.rem_euclid(cells)) as u32);
        dice.unit()
    };
    let scaled = at * cells as f32;
    let (cell, part) = (scaled.floor(), scaled - scaled.floor());
    let (x, y) = (cell.x as i32, cell.y as i32);
    let ease = part * part * (Vec2::splat(3.0) - 2.0 * part);
    let upper = mix(corner(x, y), corner(x + 1, y), ease.x);
    let lower = mix(corner(x, y + 1), corner(x + 1, y + 1), ease.x);
    mix(upper, lower, ease.y)
}

fn green(dice: &mut Dice) -> Vec3 {
    let whole: f32 = GREENS.iter().map(|it| it.1).sum();
    let mut left = dice.unit() * whole;
    for (colour, share) in GREENS {
        if left < share {
            return colour;
        }
        left -= share;
    }
    GREENS[0].0
}

/// Every tuft stands in a square of its own, somewhere in it, so that none is missing and no
/// two are on top of each other.
fn tufts(metres: f32, apart: f32, seed: u32) -> impl Iterator<Item = (Vec2, Dice)> {
    let across = (metres / apart).round() as u32;
    (0..across * across).map(move |index| {
        let mut dice = Dice::new(seed, index);
        let cell = vec2((index % across) as f32, (index / across) as f32);
        let at = (cell + vec2(dice.unit(), dice.unit())) * metres / across as f32;
        (at, dice)
    })
}

/// A lawn that was mown some weeks ago, from so close that every blade shows.
fn lawn(seed: u32) -> Sheet {
    let mut sheet = Sheet::new(LAWN);
    // What lies between the blades: earth, and what has died and matted.
    for (index, (colour, height)) in sheet.colours.iter_mut().zip(&mut sheet.heights).enumerate() {
        let at = vec2((index % SIDE) as f32, (index / SIDE) as f32) / SIDE as f32;
        let fine = patches(at, 160, seed + 1) * 0.6 + patches(at, 610, seed + 2) * 0.4;
        let matted = smoothstep(0.35, 0.75, patches(at, 23, seed + 3) * 0.5 + fine * 0.5);
        *colour = vec3(0.034, 0.026, 0.015).lerp(vec3(0.115, 0.086, 0.046), matted) * mix(0.7, 1.3, fine);
        *height = 0.004 * fine;
    }
    let mut blades = Vec::new();
    // Straw of the last time it was mown.
    for (at, mut dice) in tufts(LAWN, 0.021, seed + 10) {
        let turn = dice.range(0.0, std::f32::consts::TAU);
        blades.push(Blade {
            root: at,
            way: Vec2::from_angle(turn),
            reach: dice.range(0.012, 0.045),
            curl: dice.around(0.0, 0.25),
            wide: dice.range(0.0012, 0.0024),
            top: dice.range(0.003, 0.009),
            colour: vec3(0.215, 0.165, 0.080) * dice.range(0.6, 1.25),
            blunt: 0.8,
            dry: 0.0,
        });
    }
    // The wind and the mower comb it one way here and another way there.
    let combed = |at: Vec2| patches(at / LAWN, 5, seed + 4) * 9.0 + patches(at / LAWN, 13, seed + 5) * 4.0;
    for (at, mut dice) in tufts(LAWN, 0.0165, seed + 20) {
        let colour = green(&mut dice) * dice.range(0.8, 1.2);
        let vigour = dice.range(0.6, 1.25) * mix(0.8, 1.15, patches(at / LAWN, 9, seed + 6));
        // A clump of the coarse grass that grows faster than the lawn around it.
        let coarse = dice.chance(0.022);
        let count = if coarse { 14 + (dice.unit() * 9.0) as u32 } else { 4 + (dice.unit() * 5.0) as u32 };
        let comb = combed(at);
        for number in 0..count {
            let turn = if coarse {
                (number as f32 + dice.unit()) / count as f32 * std::f32::consts::TAU
            } else if dice.chance(0.4) {
                comb + dice.around(0.0, 0.9)
            } else {
                dice.range(0.0, std::f32::consts::TAU)
            };
            let long = if coarse { dice.range(0.075, 0.150) } else { dice.range(0.035, 0.085) * vigour };
            let lean = if coarse { dice.range(0.75, 1.35) } else { dice.range(0.25, 1.30) };
            let dry = dice.chance(0.3);
            blades.push(Blade {
                root: at + Vec2::from_angle(dice.range(0.0, std::f32::consts::TAU)) * dice.range(0.0, 0.006),
                way: Vec2::from_angle(turn),
                reach: long * lean.sin(),
                curl: dice.around(0.0, 0.3),
                wide: if coarse { dice.range(0.0042, 0.0065) } else { dice.range(0.0024, 0.0042) },
                top: long * lean.cos() + 0.004,
                colour: if coarse { vec3(0.050, 0.118, 0.026) * dice.range(0.8, 1.25) } else { colour * dice.range(0.85, 1.15) },
                blunt: if coarse || dice.chance(0.45) { 0.0 } else { 0.55 },
                dry: if dry { dice.range(0.3, 1.0) } else { 0.0 },
            });
        }
    }
    // Clover in a few places.
    for (middle, mut dice) in tufts(LAWN, 0.5, seed + 30) {
        if dice.chance(0.5) {
            continue;
        }
        for _ in 0..12 + (dice.unit() * 22.0) as u32 {
            let stem = middle + Vec2::from_angle(dice.range(0.0, std::f32::consts::TAU)) * dice.unit().sqrt() * 0.09;
            let (turn, colour) = (dice.range(0.0, 2.1), vec3(0.052, 0.135, 0.040) * dice.range(0.8, 1.2));
            let (wide, top) = (dice.range(0.0075, 0.0105), dice.range(0.022, 0.042));
            for leaf in 0..3 {
                let way = Vec2::from_angle(turn + leaf as f32 * 2.094);
                blades.push(Blade { root: stem + way * 0.002, way, reach: 0.0065, curl: 0.0, wide, top, colour, blunt: 0.9, dry: 0.0 });
            }
        }
    }
    sheet.grow(blades);
    sheet.shade(5, 0.028);
    sheet
}

/// A meadow from so far away that tussocks are all that shows of it.
fn meadow(seed: u32) -> Sheet {
    let mut sheet = Sheet::new(MEADOW);
    for (index, colour) in sheet.colours.iter_mut().enumerate() {
        let at = vec2((index % SIDE) as f32, (index / SIDE) as f32) / SIDE as f32;
        let fine = patches(at, 190, seed + 1) * 0.5 + patches(at, 700, seed + 2) * 0.5;
        *colour = vec3(0.030, 0.045, 0.014) * mix(0.6, 1.3, fine);
    }
    let combed = |at: Vec2| patches(at / MEADOW, 4, seed + 4) * 7.0 + patches(at / MEADOW, 17, seed + 5) * 5.0;
    let mut blades = Vec::new();
    for (at, mut dice) in tufts(MEADOW, 0.105, seed + 20) {
        let place = at / MEADOW;
        // Greens change over some metres, and tussocks of one kind stand together.
        let kind = patches(place, 21, seed + 6) * 0.6 + patches(place, 70, seed + 7) * 0.4;
        let mut colour = green(&mut dice).lerp(GREENS[if kind > 0.5 { 1 } else { 2 }].0, 0.45) * dice.range(0.8, 1.2);
        colour *= mix(0.8, 1.2, patches(place, 9, seed + 8));
        let vigour = mix(0.55, 1.5, smoothstep(0.25, 0.8, patches(place, 31, seed + 9) * 0.6 + dice.unit() * 0.4));
        let comb = combed(at);
        for _ in 0..5 + (dice.unit() * 4.0) as u32 {
            let long = dice.range(0.10, 0.34) * vigour;
            let lean = dice.range(0.35, 1.25);
            blades.push(Blade {
                root: at + Vec2::from_angle(dice.range(0.0, std::f32::consts::TAU)) * dice.range(0.0, 0.05),
                way: Vec2::from_angle(if dice.chance(0.55) { comb + dice.around(0.0, 0.8) } else { dice.range(0.0, std::f32::consts::TAU) }),
                reach: long * lean.sin(),
                curl: dice.around(0.0, 0.35),
                wide: dice.range(0.030, 0.052),
                top: long * lean.cos() + 0.02,
                colour: colour * dice.range(0.85, 1.15),
                blunt: 0.25,
                dry: if dice.chance(0.2) { dice.range(0.2, 0.8) } else { 0.0 },
            });
        }
    }
    sheet.grow(blades);
    sheet.shade(3, 0.16);
    sheet
}

/// Draws both pictures and writes the pack. `pictures` is a folder for copies that people
/// can look at.
pub fn prepare(to: &Path, pictures: Option<&Path>, mut tell: impl FnMut(&str)) -> Result<(), String> {
    let mut pack = PackWriter::create(to)?;
    let mut levels = 0;
    let near = lawn(7);
    let mean = near.mean();
    // From far away it is as bright and as green as from close by.
    let mut far = meadow(11);
    far.tone(mean);
    for (name, sheet, steep) in [("sward", near, 0.5), ("meadow", far, 0.22)] {
        tell(&format!("Grass: {name}"));
        let [colours, normals] = sheet.images(steep);
        if let Some(folder) = pictures {
            let rgb: Vec<u8> = colours.pixels.iter().flat_map(|it| [it[0], it[1], it[2]]).collect();
            write_png(&folder.join(format!("{name}.png")), colours.width, colours.height, png::ColorType::Rgb, &rgb)?;
            let rgb: Vec<u8> = normals.pixels.iter().zip(&colours.pixels).flat_map(|(lean, colour)| [lean[0], lean[1], colour[3]]).collect();
            write_png(&folder.join(format!("{name}-relief.png")), colours.width, colours.height, png::ColorType::Rgb, &rgb)?;
        }
        for (image, content, format) in [(colours, Content::Colour, Format::Colour), (normals, Content::Normal, Format::Pair)] {
            let all = image.levels(content);
            levels = all.len() as u32;
            pack.add(&all.iter().flat_map(|level| compress(level, format)).collect::<Vec<u8>>())?;
        }
    }
    pack.finish(GroundIndex {
        side: SIDE as u32,
        levels,
        layers: vec!["sward".into(), "meadow".into()],
        materials: vec![Prepared {
            name: "Grass".into(),
            colour: mean.to_array(),
            roughness: 0.92,
            near: (0, LAWN),
            far: (1, MEADOW),
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blade_is_darker_at_its_root_and_stands_over_what_is_lower() {
        let mut sheet = Sheet::new(0.2);
        let blade = |top: f32, colour: Vec3| Blade { root: vec2(0.05, 0.1), way: Vec2::X, reach: 0.08, curl: 0.0, wide: 0.004, top, colour, blunt: 0.0, dry: 0.0 };
        sheet.grow(vec![blade(0.06, Vec3::Y), blade(0.02, Vec3::X)]);
        let at = |metres: f32| Sheet::index((metres / sheet.step) as i32, (0.1 / sheet.step) as i32);
        let (root, tip) = (at(0.055), at(0.11));
        assert!(sheet.colours[root].y < 0.6 * sheet.colours[tip].y, "{} and {}", sheet.colours[root], sheet.colours[tip]);
        assert!(sheet.heights[tip] > 0.04 && sheet.colours[tip].x < 0.05, "the lower blade shows through the higher one");
    }

    #[test]
    fn patches_go_on_across_the_edge_of_the_picture() {
        for step in 0..40 {
            let along = step as f32 / 40.0;
            let (left, right) = (patches(vec2(0.0, along), 7, 3), patches(vec2(1.0, along), 7, 3));
            assert!((left - right).abs() < 1e-4, "{left} and {right} at {along}");
        }
    }
}
