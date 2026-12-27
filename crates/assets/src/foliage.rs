//! Textures of the leaves and stems that are meshes of their own.

use glam::{Vec2, Vec3, vec2, vec3};

use crate::image::linear;
use crate::mesh::{Dice, mix, smoothstep};
use crate::{Content, Image};

/// Fine lines that run along a leaf. The plain ground around them has half the
/// light of white, which is what tints are measured against.
pub fn blade(side: u32) -> [Image; 2] {
    let mut dice = Dice::new(5, 0);
    let count = 40;
    let strength: Vec<f32> = (0..count).map(|_| dice.range(0.3, 1.0)).collect();
    let line = |u: f32| {
        let at = u * count as f32;
        let index = (at as usize).min(count - 1);
        let off = (at.fract() - 0.5).abs() * 2.0;
        smoothstep(0.35, 1.0, off) * strength[index]
    };
    let mut colours = Vec::with_capacity((side * side) as usize);
    let mut normals = Vec::with_capacity((side * side) as usize);
    for index in 0..side * side {
        let (x, y) = (index % side, index / side);
        let u = (x as f32 + 0.5) / side as f32;
        let slow = ((y as f32 / side as f32) * std::f32::consts::TAU * 3.0 + u * 9.0).sin();
        let light = 0.5 * (1.0 - 0.22 * line(u) + 0.05 * slow);
        let step = 0.25 / count as f32;
        let lean = (line(u + step).max(0.0) - line((u - step).max(0.0))) * 0.35;
        colours.push(
            [crate::srgb(light); 3]
                .into_iter()
                .chain([255])
                .collect::<Vec<u8>>(),
        );
        let byte = |v: f32| ((v * 0.5 + 0.5) * 255.0).round() as u8;
        normals.push([byte(lean.clamp(-1.0, 1.0)), 128, 255, 255]);
    }
    let image = |pixels| Image {
        width: side,
        height: side,
        pixels,
    };
    let colours = colours.iter().map(|it| [it[0], it[1], it[2], it[3]]);
    [image(colours.collect()), image(normals)]
}

/// Half a leaf of taro: side veins leave the middle rib in wide curves, a net of
/// fine ones lies between them, and the leaf bulges in every mesh.
pub fn heart(side: u32) -> [Image; 2] {
    // Where the stalk meets the leaf, between its lobes and its point.
    const JOINT: f32 = 0.24;
    let unit = |x: i32, y: i32, salt: u32| {
        Dice::new(
            (x as u32).wrapping_mul(7919) ^ (y as u32).wrapping_mul(104_729),
            salt,
        )
        .unit()
    };
    // How near the closest seam between scattered points is, from 0 to 1.
    let net = |p: Vec2, salt: u32| {
        let cell = p.floor();
        let (mut first, mut second) = (9.0_f32, 9.0_f32);
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (x, y) = (cell.x as i32 + dx, cell.y as i32 + dy);
                let middle = vec2(x as f32 + unit(x, y, salt), y as f32 + unit(x, y, salt + 1));
                let distance = p.distance(middle);
                if distance < first {
                    (first, second) = (distance, first);
                } else {
                    second = second.min(distance);
                }
            }
        }
        1.0 - smoothstep(0.0, 0.16, second - first)
    };
    // A strong vein, a fine one, and how far the leaf bulges up.
    let shape = |x: f32, y: f32| {
        let (ahead, gap, curve) = if y >= JOINT {
            (y - JOINT - 0.20 * x.powf(1.35), 0.098, 1.0)
        } else {
            (JOINT - y - 0.10 * x, 0.085, 0.8)
        };
        let t = ahead / gap + 0.35;
        let off = (t - t.round()).abs() * gap;
        // The first ones start at the joint. None runs along the edge.
        let there = smoothstep(-0.6, 0.0, t) * (1.0 - smoothstep(0.90, 0.985, x));
        let width = mix(0.0065, 0.0022, x) * curve;
        let vein = (1.0 - smoothstep(width, width * 2.4, off)) * there;
        let rib = 1.0 - smoothstep(0.016, 0.034, x * mix(1.0, 1.8, y));
        let edge = smoothstep(0.972, 0.99, x);
        let strong = vein.max(rib).max(0.6 * edge);
        let bulge = smoothstep(0.0, 0.5, off / gap).min(smoothstep(0.02, 0.16, x));
        (strong, net(vec2(x * 11.0, (y + x * 0.2) * 26.0), 3), bulge)
    };
    let relief = |x: f32, y: f32| {
        let (strong, fine, bulge) = shape(x, y);
        bulge - 0.5 * strong - 0.10 * fine
    };
    let image = |pixels| Image {
        width: side,
        height: side,
        pixels,
    };
    let mut colours = Vec::with_capacity((side * side) as usize);
    let mut normals = Vec::with_capacity((side * side) as usize);
    let step = 1.0 / side as f32;
    for row in 0..side {
        for column in 0..side {
            let (x, y) = ((column as f32 + 0.5) * step, (row as f32 + 0.5) * step);
            let (strong, fine, bulge) = shape(x, y);
            let slow = (x * 9.0 + y * 4.0).sin() * (y * 13.0 - x * 5.0).sin();
            let light = 0.5 * (0.92 + 0.10 * bulge + 0.07 * slow + 0.10 * fine);
            let green = vec3(0.97, 1.0, 0.95) * light;
            // Veins are pale, with a hint of yellow.
            let pale = vec3(0.98, 0.92, 0.78);
            let colour = green.lerp(pale, 0.34 * strong);
            let [r, g, b] = colour.to_array().map(|it| crate::srgb(it.min(1.0)));
            colours.push([r, g, b, 255]);
            let lean = |ahead: f32, back: f32| ((back - ahead) * 5.0).clamp(-0.6, 0.6);
            let across = lean(relief(x + 2.0 * step, y), relief(x - 2.0 * step, y));
            let down = lean(relief(x, y + 2.0 * step), relief(x, y - 2.0 * step));
            let normal = vec3(across, -down, 1.0).normalize();
            let [x, y, z] = normal
                .to_array()
                .map(|it| ((it * 0.5 + 0.5) * 255.0).round() as u8);
            normals.push([x, y, z, 255]);
        }
    }
    [image(colours), image(normals)]
}

/// The photo in the downloads that the colours of leaves are taken from.
pub const PIGMENT: &str = "anthurium_botany_01/textures/anthurium_botany_01_diff_2k.jpg";

/// Noise from 0 to 1 that repeats after so many cells in both directions.
fn patches(p: Vec2, cells: [i32; 2], salt: u32) -> f32 {
    let (at, off) = (p.floor(), p - p.floor());
    let off = off * off * (3.0 - 2.0 * off);
    let value = |dx: i32, dy: i32| {
        let x = (at.x as i32 + dx).rem_euclid(cells[0]) as u32;
        let y = (at.y as i32 + dy).rem_euclid(cells[1]) as u32;
        Dice::new(x.wrapping_mul(7919) ^ y.wrapping_mul(104_729), salt).unit()
    };
    mix(mix(value(0, 0), value(1, 0), off.x), mix(value(0, 1), value(1, 1), off.x), off.y)
}

/// The same with finer and finer patches in it. `x` and `y` run from 0 to 1.
fn mottled(x: f32, y: f32, cells: [i32; 2], salt: u32) -> f32 {
    let (mut sum, mut share) = (0.0, 0.5);
    for octave in 0..4 {
        let cells = cells.map(|it| it << octave);
        sum += share * patches(vec2(x * cells[0] as f32, y * cells[1] as f32), cells, salt + octave);
        share *= 0.5;
    }
    sum / 0.9375
}

/// Draws a picture from what it shows at each place, a colour as light and a height,
/// and works out its normals from the heights.
fn relief(side: u32, deep: f32, shape: impl Fn(f32, f32) -> (Vec3, f32)) -> [Image; 2] {
    let step = 1.0 / side as f32;
    let spots: Vec<(Vec3, f32)> = (0..side * side)
        .map(|index| shape(((index % side) as f32 + 0.5) * step, ((index / side) as f32 + 0.5) * step))
        .collect();
    let height = |x: u32, y: u32| spots[((y % side) * side + x % side) as usize].1;
    let mut sheets = [(); 2].map(|()| Vec::with_capacity(spots.len()));
    for (index, (colour, _)) in (0..).zip(&spots) {
        let (x, y) = (index % side, index / side);
        let [r, g, b] = colour.to_array().map(|it| crate::srgb(it.clamp(0.0, 1.0)));
        sheets[0].push([r, g, b, 255]);
        let across = (height(x + side - 1, y) - height(x + 1, y)) * deep;
        let down = (height(x, y + side - 1) - height(x, y + 1)) * deep;
        let normal = vec3(across.clamp(-0.8, 0.8), -down.clamp(-0.8, 0.8), 1.0).normalize();
        let [x, y, z] = normal.to_array().map(|it| ((it * 0.5 + 0.5) * 255.0).round() as u8);
        sheets[1].push([x, y, z, 255]);
    }
    sheets.map(|pixels| Image { width: side, height: side, pixels })
}

/// How the pigment of a real leaf varies from place to place, taken from the scan of
/// an anthurium: 1 on average. It is mirrored, so that it repeats without a seam.
fn pigment(photo: &Image) -> impl Fn(f32, f32) -> Vec3 {
    // The slanted field between two side veins of one of its leaves, as shares of the picture.
    const FROM: Vec2 = vec2(0.336, 0.822);
    const ACROSS: Vec2 = vec2(0.034, 0.0);
    const ALONG: Vec2 = vec2(0.045, -0.066);
    let light = |u: f32, v: f32| {
        let at = FROM + ACROSS * u + ALONG * v;
        let (x, y) = ((at.x * photo.width as f32) as u32, (at.y * photo.height as f32) as u32);
        let [r, g, b, _] = photo.pixels[(y * photo.width + x) as usize];
        vec3(linear(r), linear(g), linear(b))
    };
    let mut mean = Vec3::ZERO;
    for index in 0..1024 {
        mean += light((index % 32) as f32 / 32.0, (index / 32) as f32 / 32.0) / 1024.0;
    }
    move |x, y| {
        let mirrored = |t: f32| 1.0 - (t.rem_euclid(1.0) * 2.0 - 1.0).abs();
        (light(mirrored(x) * 0.999, mirrored(y) * 0.999) / mean).clamp(Vec3::splat(0.5), Vec3::splat(1.6))
    }
}

/// Half a leaf of a banana, from its middle rib on the left to its edge on the right.
/// Hundreds of fine veins run across, and the leaf is pleated between the stronger ones.
pub fn banana(photo: &Image, side: u32) -> [Image; 2] {
    const VEINS: i32 = 210;
    let pigment = pigment(photo);
    relief(side, 2.4, |x, y| {
        // Veins bend towards the tip a little, and none is quite straight.
        let along = y + 0.012 * (patches(vec2(x * 5.0, y * 9.0), [5, 9], 40) - 0.5);
        let at = along * VEINS as f32;
        let strength = |vein: f32| Dice::new(vein.rem_euclid(VEINS as f32) as u32, 41).unit();
        let vein = (1.0 - smoothstep(0.10, 0.42, (at - at.round()).abs())) * mix(0.25, 1.0, strength(at.round()));
        let pleat = patches(vec2(x * 1.0, along * 34.0), [1, 34], 42);
        let wide = mottled(x, y, [2, 5], 43);
        // The photo is much wider than it is seen here, along with its own patches.
        let real = Vec3::ONE.lerp(pigment(x * 0.5, y), 0.6);
        let streak = mottled(x, along, [2, 60], 47);
        let light = 0.5 * (0.80 + 0.22 * pleat + 0.20 * (wide - 0.5) + 0.30 * (streak - 0.5) + 0.13 * vein);
        let mut colour = real * light * vec3(1.0, 1.0, 0.92);
        // Pale where it joins the rib.
        let pale = 1.0 - smoothstep(0.0, 0.07, x);
        colour = colour.lerp(vec3(0.86, 0.80, 0.62) * mix(0.8, 1.1, streak), 0.55 * pale);
        // Dry along its edge, further in at some places, and spots that follow the veins.
        let dry = mottled(x * 0.5, along, [2, 70], 51);
        let edge = smoothstep(0.985 - 0.16 * smoothstep(0.58, 0.80, dry), 1.0, x);
        let spot = smoothstep(0.73, 0.80, mottled(x, along, [9, 90], 57)) * smoothstep(0.45, 0.7, wide);
        colour = colour.lerp(vec3(0.62, 0.30, 0.22) * mix(0.6, 1.2, streak), (0.85 * edge).max(0.55 * spot));
        (colour, 0.30 * vein + 0.75 * pleat + 0.12 * streak)
    })
}

/// A leaflet of a palm, from edge to edge: a pale middle rib and fine lines along it.
pub fn leaflet(photo: &Image, side: u32) -> [Image; 2] {
    let pigment = pigment(photo);
    relief(side, 5.0, |x, y| {
        let line = patches(vec2(x * 46.0, y * 3.0), [46, 3], 60);
        let fine = patches(vec2(x * 150.0, y * 4.0), [150, 4], 61);
        let wide = mottled(x, y, [2, 6], 62);
        let rib = 1.0 - smoothstep(0.015, 0.05, (x - 0.5).abs());
        let real = Vec3::ONE.lerp(pigment(x * 0.25, y), 0.5);
        let light = 0.5 * (0.78 + 0.24 * line + 0.12 * fine + 0.26 * (wide - 0.5));
        let colour = (real * light).lerp(vec3(0.80, 0.72, 0.50), 0.55 * rib);
        let rim = smoothstep(0.465, 0.5, (x - 0.5).abs());
        let spot = smoothstep(0.70, 0.78, mottled(x, y, [8, 40], 66));
        let brown = vec3(0.60, 0.34, 0.20);
        (colour.lerp(brown, (0.35 * rim).max(0.5 * spot)), 0.5 * line + 0.2 * fine + 1.2 * rib)
    })
}

/// The stem of a banana: the feet of its leaves, wrapped around each other like paper.
/// Their edges climb around it, dry and brown, with a shadow below each.
pub fn sheaths(side: u32) -> [Image; 2] {
    relief(side, 4.0, |x, y| {
        let wave = 0.34 * (mottled(x, y, [2, 2], 70) - 0.5);
        // One edge every half turn.
        let across = (2.0 * x + y + wave).rem_euclid(1.0);
        let fibre = patches(vec2(x * 170.0, y * 5.0), [170, 5], 74);
        let coarse = patches(vec2(x * 38.0, y * 3.0), [38, 3], 75);
        let wide = mottled(x, y, [3, 3], 76);
        let green = vec3(0.150, 0.215, 0.055).lerp(vec3(0.270, 0.290, 0.095), wide);
        let mut colour = green * (0.68 + 0.34 * fibre + 0.30 * coarse);
        // Dark blotches, as nearly all kinds of banana have.
        let blotch = smoothstep(0.50, 0.68, mottled(x, y, [26, 7], 80)) * smoothstep(0.40, 0.62, mottled(x, y, [3, 4], 88));
        colour = colour.lerp(vec3(0.060, 0.038, 0.026) * (0.7 + 0.8 * fibre), 0.70 * blotch);
        let ragged = 0.05 + 0.20 * smoothstep(0.35, 0.75, mottled(x, y, [6, 14], 84));
        let dry = smoothstep(1.0 - ragged, 1.0 - 0.55 * ragged, across);
        colour = colour.lerp(vec3(0.300, 0.190, 0.095) * (0.45 + 0.9 * fibre * coarse + 0.3 * fibre), dry);
        let shadow = 1.0 - smoothstep(0.0, 0.09, across);
        (colour * (1.0 - 0.62 * shadow), 0.9 * across + 0.10 * fibre + 0.16 * coarse + 0.12 * dry)
    })
}

/// How much of a picture is solid.
fn solid(image: &Image, scale: f32) -> f32 {
    let count = image
        .pixels
        .iter()
        .filter(|pixel| f32::from(pixel[3]) * scale >= 127.5);
    count.count() as f32 / image.pixels.len() as f32
}

/// Smaller versions of a picture with holes. Plain averages would make leaves
/// thinner with every step, until trees further away are bare.
pub fn levels_with_holes(image: Image) -> Vec<Image> {
    let wanted = solid(&image, 1.0);
    let mut levels = image.levels(Content::Cutout);
    for level in levels.iter_mut().skip(1) {
        let (mut low, mut high) = (0.25_f32, 8.0_f32);
        for _ in 0..12 {
            let middle = 0.5 * (low + high);
            if solid(level, middle) < wanted {
                low = middle;
            } else {
                high = middle;
            }
        }
        for pixel in &mut level.pixels {
            pixel[3] = (f32::from(pixel[3]) * high).round().min(255.0) as u8;
        }
    }
    levels
}
