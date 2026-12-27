//! Sprays of real leaves. Poly Haven has scans of leaves lying flat, each a
//! photo with a hole around it. Here they are put on twigs again, bent, turned
//! and shaded in space, and drawn onto the cards that trees and shrubs carry.
//! So every leaf of a tree is a photo of a leaf, as every stone is of a stone.

use std::f32::consts::{PI, TAU};
use std::path::Path;

use glam::{Quat, Vec2, Vec3, vec2, vec3};

use crate::Image;
use crate::image::linear;
use crate::mesh::{Dice, mix, smoothstep};
use crate::paint::{Canvas, Dab};

/// Where a leaf lies in its photo, from 0 to 1: where it was plucked, its
/// point, and how far it reaches to either side.
#[derive(Clone, Copy)]
pub struct Scan {
    base: Vec2,
    tip: Vec2,
    half: f32,
}

const fn scan(base: [f32; 2], tip: [f32; 2], half: f32) -> Scan {
    Scan { base: Vec2::from_array(base), tip: Vec2::from_array(tip), half }
}

/// How leaves sit on their twig.
#[derive(Clone, Copy, PartialEq)]
pub enum Growth {
    /// A twig that forks, with leaves all along it.
    Forked,
    /// Long leaves that hang down from it on both sides.
    Hanging,
    /// Feathers that are leaves already, spread like fingers.
    Feathers,
}

/// One kind of foliage.
pub struct Kind {
    /// Folder of the photo, and its colours and holes.
    pub source: [&'static str; 3],
    /// The leaves in it, the more often the more they are named.
    pub leaves: &'static [Scan],
    pub growth: Growth,
    pub twigs: u32,
    pub count: u32,
    /// Length of a leaf as a share of its card.
    pub length: f32,
    /// What the photo's light is multiplied with.
    pub tint: Vec3,
    /// Photos whose holes have ragged edges are cut along the outline of a leaf.
    pub trim: bool,
}

/// Small glossy leaves, as figs and mangos have.
pub const FIG: Kind = Kind {
    source: ["island_tree_01", "leaves_diff", "leaves_alpha"],
    leaves: &[
        scan([0.096, 0.398], [0.088, 0.020], 0.068),
        scan([0.276, 0.386], [0.267, 0.020], 0.090),
        scan([0.276, 0.386], [0.267, 0.020], 0.090),
        scan([0.596, 0.360], [0.587, 0.050], 0.069),
        scan([0.755, 0.410], [0.708, 0.022], 0.067),
        scan([0.093, 0.955], [0.086, 0.630], 0.085),
    ],
    growth: Growth::Forked,
    twigs: 10,
    count: 8,
    length: 0.125,
    tint: vec3(0.74, 0.90, 1.7),
    trim: false,
};

/// Wide leaves like hearts: waru, teak and tropical almond.
pub const BROAD: Kind = Kind {
    source: ["shrub_03", "Diffuse", "Alpha"],
    leaves: &[
        scan([0.180, 0.600], [0.165, 0.312], 0.142),
        scan([0.180, 0.600], [0.165, 0.312], 0.142),
        scan([0.421, 0.342], [0.377, 0.122], 0.100),
        scan([0.530, 0.560], [0.530, 0.378], 0.066),
        scan([0.618, 0.890], [0.590, 0.605], 0.142),
    ],
    growth: Growth::Forked,
    twigs: 9,
    count: 5,
    length: 0.165,
    tint: vec3(0.42, 0.60, 0.95),
    trim: true,
};

/// Fronds with hundreds of leaflets: rain trees and flame trees.
pub const FEATHER: Kind = Kind {
    source: ["jacaranda_tree", "leaves_diff", "leaves_alpha"],
    leaves: &[
        scan([0.161, 0.228], [0.985, 0.215], 0.235),
        scan([0.998, 0.803], [0.238, 0.848], 0.225),
    ],
    growth: Growth::Feathers,
    twigs: 1,
    count: 10,
    length: 0.50,
    tint: vec3(0.62, 0.80, 0.70),
    trim: false,
};

/// Thick, glossy leaves of garden shrubs.
pub const GLOSSY: Kind = Kind {
    source: ["periwinkle_plant", "Diffuse", "opacity"],
    leaves: &[
        scan([0.612, 0.962], [0.873, 0.812], 0.075),
        scan([0.324, 0.958], [0.607, 0.812], 0.077),
        scan([0.587, 0.090], [0.752, 0.122], 0.038),
        scan([0.755, 0.292], [0.571, 0.328], 0.048),
        scan([0.553, 0.716], [0.744, 0.698], 0.052),
        scan([0.156, 0.408], [0.225, 0.228], 0.050),
    ],
    growth: Growth::Forked,
    twigs: 11,
    count: 9,
    length: 0.15,
    tint: vec3(0.62, 0.76, 3.6),
    trim: false,
};

/// Long leaves with a wave in them, as a mast tree has.
pub const LONG: Kind = Kind {
    source: ["shrub_02", "Diffuse", "Alpha"],
    leaves: &[
        scan([0.567, 0.842], [0.560, 0.303], 0.052),
        scan([0.772, 0.819], [0.688, 0.410], 0.040),
        scan([0.919, 0.816], [0.831, 0.366], 0.040),
        scan([0.267, 0.850], [0.236, 0.302], 0.068),
    ],
    growth: Growth::Hanging,
    twigs: 5,
    count: 13,
    length: 0.30,
    tint: vec3(0.34, 0.56, 0.32),
    trim: true,
};

/// Fresh leaves with teeth: hibiscus and what grows beside it.
pub const TOOTHED: Kind = Kind {
    source: ["shrub_01", "Diffuse", "Alpha"],
    leaves: &[
        scan([0.595, 0.356], [0.575, 0.016], 0.122),
        scan([0.365, 0.763], [0.335, 0.408], 0.137),
        scan([0.815, 0.704], [0.859, 0.393], 0.112),
        scan([0.822, 0.325], [0.778, 0.127], 0.072),
    ],
    growth: Growth::Forked,
    twigs: 9,
    count: 7,
    length: 0.17,
    tint: vec3(0.42, 0.60, 0.75),
    trim: true,
};

/// The two flowers in the photo of the glossy leaves: their hearts, and how
/// far their petals reach.
const FLOWERS: [(Vec2, f32); 2] = [(vec2(0.407, 0.362), 0.124), (vec2(0.877, 0.686), 0.090)];

/// A photo, with its holes in alpha.
struct Photo(Image);

impl Photo {
    fn read(downloads: &Path, [folder, colours, holes]: [&str; 3]) -> Result<Self, String> {
        let folder = downloads.join(folder);
        let mut image = Image::read(&folder.join(format!("{colours}.jpg")))?;
        let holes = Image::read(&folder.join(format!("{holes}.jpg")))?.fitted(image.width);
        for (pixel, hole) in image.pixels.iter_mut().zip(&holes.pixels) {
            pixel[3] = hole[0];
        }
        Ok(Self(image))
    }

    /// Its light at a place, or nothing in a hole.
    fn at(&self, uv: Vec2) -> Option<Vec3> {
        if uv.cmplt(Vec2::ZERO).any() || uv.cmpge(Vec2::ONE).any() {
            return None;
        }
        let (x, y) = ((uv.x * self.0.width as f32) as u32, (uv.y * self.0.height as f32) as u32);
        let pixel = self.0.pixels[(y * self.0.width + x) as usize];
        (pixel[3] > 120).then(|| vec3(linear(pixel[0]), linear(pixel[1]), linear(pixel[2])))
    }
}

/// One leaf in space. Places are shares of the card, with y down and z towards
/// whoever looks at it.
struct Leaf {
    from: Vec3,
    way: Vec3,
    /// Which way its upper side looks.
    face: Vec3,
    length: f32,
    /// How far its point bends down, and how far its halves are folded.
    curl: f32,
    fold: f32,
    tone: Vec3,
}

/// Four different sprays, one in each quarter of the picture.
pub fn sprays(downloads: &Path, seed: u32, side: u32, kind: &Kind) -> Result<[Image; 2], String> {
    let photo = Photo::read(downloads, kind.source)?;
    Ok(quarters(side, |quarter, canvas, side| spray(canvas, side, &photo, seed + quarter, kind)))
}

/// Flowers, one kind in each quarter: frangipani, bougainvillea, the red ones
/// of the flame tree, and yellow ones among glossy leaves.
pub fn blooms(downloads: &Path, side: u32) -> Result<[Image; 2], String> {
    let photo = Photo::read(downloads, GLOSSY.source)?;
    Ok(quarters(side, |quarter, canvas, side| bloom(canvas, side, &photo, quarter)))
}

fn quarters(side: u32, draw: impl Fn(u32, &mut Canvas, f32)) -> [Image; 2] {
    let half = side / 2;
    let blank = Image { width: side, height: side, pixels: vec![[0; 4]; (side * side) as usize] };
    let mut sheets = [blank.clone(), blank];
    for quarter in 0..4 {
        let mut canvas = Canvas::new(half as usize, 2);
        draw(quarter, &mut canvas, half as f32);
        let (left, top) = (quarter % 2 * half, quarter / 2 * half);
        for (sheet, drawn) in sheets.iter_mut().zip(&canvas.finish()) {
            for (y, row) in (top..).zip(drawn.pixels.chunks(half as usize)) {
                let from = (y * side + left) as usize;
                sheet.pixels[from..from + half as usize].copy_from_slice(row);
            }
        }
    }
    sheets
}

fn spray(canvas: &mut Canvas, side: f32, photo: &Photo, seed: u32, kind: &Kind) {
    let mut dice = Dice::new(seed, 0);
    let bow = dice.around(0.0, 0.10);
    let stem = |t: f32| vec3(0.5 + bow * (t * 3.0).sin(), mix(0.97, 0.18, t), -0.05);
    let mut leaves: Vec<(Leaf, Scan)> = Vec::new();
    let mut grow = |dice: &mut Dice, from: Vec3, way: Vec3, sizes: (f32, f32)| {
        let scan = kind.leaves[(dice.unit() * kind.leaves.len() as f32) as usize % kind.leaves.len()];
        let way = way.normalize_or(Vec3::NEG_Y);
        let loose = vec3(dice.around(0.0, 0.75), dice.around(0.0, 0.75) - 0.25, 1.0);
        let face = (loose - way * way.dot(loose)).normalize_or(Vec3::Z);
        // Some are fresh and light, some old and yellow.
        let tone = Vec3::splat(dice.range(0.80, 1.18)) * Vec3::ONE.lerp(vec3(1.26, 1.12, 0.85), dice.unit().powi(3));
        let leaf = Leaf {
            from,
            way,
            face,
            length: kind.length * dice.range(sizes.0, sizes.1),
            curl: dice.range(0.02, 0.32),
            fold: dice.range(0.10, 0.45),
            tone,
        };
        leaves.push((leaf, scan));
    };
    match kind.growth {
        Growth::Forked => {
            twig(canvas, side, &stem, 0.0065);
            for index in 0..kind.twigs {
                let mut dice = Dice::new(seed, 10 + index);
                let t = mix(0.10, 1.0, (index as f32 + 0.5) / kind.twigs as f32);
                let from = stem(t);
                let hand = if index % 2 == 0 { 1.0 } else { -1.0 };
                let rise = mix(0.15, 1.3, t * t) + dice.around(0.0, 0.3);
                let reach = mix(0.37, 0.15, t) * dice.range(0.75, 1.15);
                let way = vec3(hand * rise.cos(), -rise.sin(), dice.around(0.05, 0.7)).normalize();
                let sag = dice.range(0.0, 0.10);
                let branch = |s: f32| from + way * (reach * s) + Vec3::Y * sag * s * s;
                twig(canvas, side, &branch, 0.0032);
                for leaf in 0..kind.count {
                    let mut dice = Dice::new(seed, 1000 + index * 64 + leaf);
                    let s = mix(0.12, 1.0, (leaf as f32 + 0.5) / kind.count as f32);
                    // They stand around the twig, not only to its sides.
                    let around = leaf as f32 * 2.4 + dice.around(0.0, 0.5);
                    let spread = if leaf + 1 == kind.count { 0.1 } else { mix(1.1, 0.6, s) };
                    let across = Quat::from_axis_angle(way, around) * way.any_orthonormal_vector();
                    let out = way * spread.cos() + across * spread.sin() + Vec3::Y * dice.range(0.0, 0.35);
                    grow(&mut dice, branch(s), out, (0.72, 1.15));
                }
            }
        }
        Growth::Hanging => {
            for index in 0..kind.twigs {
                let mut dice = Dice::new(seed, 10 + index);
                let t = (index as f32 + 0.5) / kind.twigs as f32;
                let from = vec3(mix(0.22, 0.78, t) + dice.around(0.0, 0.05), dice.range(0.02, 0.10), dice.around(0.0, 0.1));
                let long = dice.range(0.50, 0.68);
                let lean = dice.around(0.0, 0.14);
                let branch = |s: f32| from + vec3(lean * s, long * s, 0.03 * (s * 5.0).sin());
                twig(canvas, side, &branch, 0.0035);
                for leaf in 0..kind.count {
                    let mut dice = Dice::new(seed, 1000 + index * 64 + leaf);
                    let s = (leaf as f32 + 0.5) / kind.count as f32;
                    let hand = if leaf % 2 == 0 { 1.0 } else { -1.0 };
                    let out = vec3(hand * dice.range(0.15, 0.75), 1.0, dice.around(0.15, 0.4));
                    grow(&mut dice, branch(s), out, (0.75, 1.1));
                }
            }
        }
        Growth::Feathers => {
            let short = |t: f32| stem(t * 0.62);
            twig(canvas, side, &short, 0.009);
            for index in 0..kind.count {
                let mut dice = Dice::new(seed, 10 + index);
                let t = (index as f32 + 0.5) / kind.count as f32;
                let hand = if index % 2 == 0 { 1.0 } else { -1.0 };
                let turn = hand * mix(1.75, 0.15, t.powf(0.8)) + dice.around(0.0, 0.18);
                let way = vec3(turn.sin(), -turn.cos(), dice.around(0.0, 0.45));
                grow(&mut dice, short(mix(0.12, 1.0, t)), way, (0.72, 1.0));
            }
        }
    }
    for (index, (leaf, scan)) in leaves.iter().enumerate() {
        let lift = Dice::new(seed, 90_000 + index as u32).unit();
        draw(canvas, side, photo, leaf, lift, *scan, kind);
    }
}

fn draw(canvas: &mut Canvas, side: f32, photo: &Photo, leaf: &Leaf, lift: f32, scan: Scan, kind: &Kind) {
    const LONG: usize = 8;
    const WIDE: [f32; 5] = [-1.0, -0.5, 0.0, 0.5, 1.0];
    let along = scan.tip - scan.base;
    let across = along.perp().normalize() * scan.half;
    let feather = kind.growth == Growth::Feathers;
    // Fronds of rain trees are narrower than those in the photo, and need sky
    // between them, or they melt into one big leaf from afar.
    let slender = if feather { 0.55 } else { 1.0 };
    let half = leaf.length * slender * scan.half / along.length();
    let right = leaf.way.cross(leaf.face).normalize_or(Vec3::X);
    let place = |s: f32, x: f32| {
        leaf.from + leaf.way * (leaf.length * s) + right * (half * x)
            + leaf.face * (half * leaf.fold * x.abs() - leaf.length * leaf.curl * s * s)
    };
    let mut places = [[Vec3::ZERO; 5]; LONG + 1];
    for (row, places) in places.iter_mut().enumerate() {
        for (place_at, x) in places.iter_mut().zip(WIDE) {
            *place_at = place(row as f32 / LONG as f32, x);
        }
    }
    for row in 0..LONG {
        for column in 0..4 {
            let spots = [(row, column), (row, column + 1), (row + 1, column), (row + 1, column + 1)];
            let corners = spots.map(|(r, c)| places[r][c]);
            let shares_at = spots.map(|(r, c)| vec2(r as f32 / LONG as f32, WIDE[c]));
            let facing = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or(Vec3::Z);
            let facing = if facing.z < 0.0 { -facing } else { facing };
            for three in [[0, 1, 2], [1, 3, 2]] {
                let spots = three.map(|index: usize| {
                    let at = corners[index];
                    vec3(at.x * side, at.y * side, at.z + 0.10 * lift)
                });
                canvas.triangle(spots, |shares| {
                    let mut at = Vec2::ZERO;
                    for (share, index) in shares.into_iter().zip(three) {
                        at += shares_at[index] * share;
                    }
                    if kind.trim && at.y.abs() > outline(at.x) {
                        return None;
                    }
                    let light = photo.at(scan.base + along * at.x + across * at.y)?;
                    // Whatever lies further down is in the shade of the others.
                    let depth = leaf.from.lerp(place(at.x, at.y), 0.7).z + 0.10 * lift;
                    let shade = mix(0.42, 1.0, smoothstep(-0.14, 0.14, depth));
                    // Photos of flat leaves have no sheen from their curves. This stands in.
                    let grain = if feather { 0.9 + 0.2 * (1.0 - at.y.abs()) } else { 1.0 + 0.10 * (at.x - 0.5) };
                    Some(Dab {
                        colour: light * kind.tint * leaf.tone * (shade * grain),
                        normal: vec3(facing.x, -facing.y, facing.z),
                        more: [shade, 1.0],
                    })
                });
            }
        }
    }
}

/// Half the width of a leaf along its length, as a share of its widest place.
/// It is a little generous, because the photo's own hole cuts it further.
fn outline(s: f32) -> f32 {
    let leaf = (PI * s.clamp(0.0, 1.0).powf(0.70)).sin().max(0.0).powf(0.62) * 1.08;
    leaf.max(if s < 0.12 { 0.10 } else { 0.0 })
}

fn twig(canvas: &mut Canvas, side: f32, path: &dyn Fn(f32) -> Vec3, width: f32) {
    const STEPS: usize = 10;
    let dab = |x: f32| Dab {
        colour: vec3(0.115, 0.090, 0.055) * mix(0.7, 1.15, 0.5 + 0.5 * x),
        normal: vec3(x, 0.0, 1.0).normalize(),
        more: [0.7, 0.0],
    };
    let mut last: Option<[Vec3; 2]> = None;
    for step in 0..=STEPS {
        let t = step as f32 / STEPS as f32;
        let ahead = (path(t + 0.01) - path(t)).truncate().normalize_or(Vec2::NEG_Y);
        let across = (ahead.perp() * width * mix(1.0, 0.45, t)).extend(0.0);
        let ends = [path(t) - across, path(t) + across].map(|p| vec3(p.x * side, p.y * side, p.z));
        if let Some([a, b]) = last {
            let [c, d] = ends;
            canvas.triangle([a, b, c], |[_, b, _]| Some(dab(b * 2.0 - 1.0)));
            canvas.triangle([b, d, c], |[b, d, _]| Some(dab((b + d) * 2.0 - 1.0)));
        }
        last = Some(ends);
    }
}

/// One flower: where it is, which way it looks, how wide it is, and what
/// becomes of a petal's colour. `x` runs from its heart to its edge.
struct Flower<'a> {
    at: Vec3,
    face: Vec3,
    size: f32,
    colour: &'a dyn Fn(Vec3, f32) -> Vec3,
}

fn bloom(canvas: &mut Canvas, side: f32, photo: &Photo, quarter: u32) {
    let grey = |light: Vec3| light.dot(vec3(0.30, 0.50, 0.20));
    // Thick white petals, and a heart of warm yellow.
    let frangipani = |light: Vec3, x: f32| {
        let petal = Vec3::splat(0.55 + 0.75 * grey(light)) * vec3(0.93, 0.90, 0.80);
        petal.lerp(vec3(0.86, 0.50, 0.05), 1.0 - smoothstep(0.12, 0.50, x))
    };
    let bougainvillea = |light: Vec3, x: f32| vec3(1.25, 0.10, 0.62) * (0.18 + 0.95 * grey(light)) * mix(0.72, 1.1, x);
    let flame = |light: Vec3, x: f32| vec3(1.60, 0.155, 0.030) * (0.18 + 1.0 * grey(light)) * mix(0.75, 1.1, x);
    let allamanda = |light: Vec3, x: f32| vec3(1.45, 0.90, 0.05) * (0.20 + 0.95 * grey(light)) * mix(0.72, 1.1, x);
    let (count, size, reach, colour): (u32, f32, f32, &dyn Fn(Vec3, f32) -> Vec3) = match quarter {
        0 => (9, 0.175, 0.27, &frangipani),
        1 => (95, 0.062, 0.42, &bougainvillea),
        2 => (62, 0.088, 0.41, &flame),
        _ => (15, 0.115, 0.38, &allamanda),
    };
    let leaves = [0, 26, 9, 60][quarter as usize];
    for index in 0..leaves {
        let mut dice = Dice::new(700 + quarter, index);
        let turn = dice.range(0.0, TAU);
        let far = dice.unit().sqrt() * reach * 0.9;
        let from = vec3(0.5 + turn.cos() * far, 0.5 + turn.sin() * far, -0.10);
        let way = vec3(turn.cos(), turn.sin(), dice.around(0.2, 0.5)).normalize();
        let leaf = Leaf {
            from,
            way,
            face: (Vec3::Z - way * way.z).normalize_or(Vec3::X),
            length: dice.range(0.10, 0.15),
            curl: 0.15,
            fold: 0.25,
            tone: Vec3::splat(dice.range(0.7, 1.1)),
        };
        let scan = GLOSSY.leaves[index as usize % GLOSSY.leaves.len()];
        draw(canvas, side, photo, &leaf, 0.0, scan, &GLOSSY);
    }
    for index in 0..count {
        let mut dice = Dice::new(800 + quarter, index);
        let turn = index as f32 * 2.4 + dice.around(0.0, 0.3);
        let share = ((index as f32 + 0.5) / count as f32).sqrt();
        let far = share * reach * dice.range(0.85, 1.12);
        let out = vec3(turn.cos(), turn.sin(), 0.0);
        let flower = Flower {
            at: vec3(0.5, 0.5, 0.0) + out * far + Vec3::Z * (0.12 * (1.0 - share) + dice.around(0.0, 0.05)),
            face: (Vec3::Z + out * 0.75 * share + vec3(dice.around(0.0, 0.45), dice.around(0.0, 0.45), 0.0)).normalize(),
            size: size * dice.range(0.82, 1.15),
            colour,
        };
        petals(canvas, side, photo, &flower, FLOWERS[index as usize % 2], dice.range(0.0, TAU));
    }
}

/// A flower from its photo, as a shallow bowl.
fn petals(canvas: &mut Canvas, side: f32, photo: &Photo, flower: &Flower<'_>, (heart, reach): (Vec2, f32), spin: f32) {
    const SIDES: usize = 20;
    let right = Quat::from_axis_angle(flower.face, spin) * flower.face.any_orthonormal_vector();
    let up = flower.face.cross(right);
    let bowl = |x: f32| 0.16 * x * x;
    let rows = [0.0, 0.5, 1.0];
    for piece in 0..SIDES {
        for ring in 0..2 {
            let spot = |r: f32, side_at: usize| (r, side_at as f32 / SIDES as f32 * TAU);
            let four = [spot(rows[ring], piece), spot(rows[ring], piece + 1), spot(rows[ring + 1], piece), spot(rows[ring + 1], piece + 1)];
            for three in [[0, 1, 3], [0, 3, 2]] {
                let flat = three.map(|index: usize| Vec2::from_angle(four[index].1) * four[index].0);
                let places = flat.map(|it| {
                    let at = flower.at + (right * it.x + up * it.y + flower.face * bowl(it.length())) * flower.size;
                    vec3(at.x * side, at.y * side, at.z)
                });
                canvas.triangle(places, |shares| {
                    let at = flat[0] * shares[0] + flat[1] * shares[1] + flat[2] * shares[2];
                    let light = photo.at(heart + at * reach)?;
                    let normal = (flower.face - (right * at.x + up * at.y) * 0.32).normalize();
                    let shade = mix(0.45, 1.0, smoothstep(-0.05, 0.14, flower.at.z + 0.03 * at.length()));
                    Some(Dab {
                        colour: ((flower.colour)(light, at.length()) * shade).min(Vec3::splat(0.95)),
                        normal: vec3(normal.x, -normal.y, normal.z),
                        more: [shade, 1.0],
                    })
                });
            }
        }
    }
}
