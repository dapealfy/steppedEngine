//! Textures of the leaves that are meshes of their own.

use glam::{Vec2, vec2, vec3};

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
            let colour = green.lerp(pale, 0.62 * strong);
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
