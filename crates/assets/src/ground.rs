//! What the ground is made of, from scans.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::image::{linear, srgb};
use crate::{Content, Format, Image, PackWriter, compress};

/// The file in the library that holds the textures.
pub const FILE: &str = "ground.pack";
/// Pixels along each side of every texture.
const SIDE: u32 = 2048;

/// A scan of a piece of ground.
pub struct Scan {
    /// Its name at Poly Haven.
    pub source: &'static str,
    /// How much ground it covers from side to side, in metres.
    pub metres: f32,
}

pub struct Material {
    pub name: &'static str,
    /// Its average, in linear light. Scans come from all over the world, and
    /// these colours make them belong to one place.
    pub colour: [f32; 3],
    /// How far every spot of it takes on the hue of the average, from 0 to 1.
    /// Scans hold things that do not belong here, like pink roots in grass.
    unity: f32,
    /// From 0 for a mirror to 1 for chalk.
    pub roughness: f32,
    /// What it looks like up close, and from further away.
    pub near: Scan,
    pub far: Scan,
}

const fn scan(source: &'static str, metres: f32) -> Scan {
    Scan { source, metres }
}

/// Their order matches surfaces.wgsl. The first nine lie on natural ground, the
/// others on roads.
pub const MATERIALS: [Material; 15] = [
    Material {
        name: "Sand",
        colour: [0.42, 0.355, 0.262],
        unity: 0.3,
        roughness: 0.85,
        near: scan("dense_sand", 1.8),
        far: scan("aerial_beach_01", 30.0),
    },
    Material {
        name: "Grass",
        colour: [0.085, 0.112, 0.032],
        unity: 0.6,
        roughness: 0.95,
        near: scan("forrest_ground_01", 2.0),
        far: scan("rocky_terrain_02", 90.0),
    },
    Material {
        name: "Litter",
        colour: [0.095, 0.078, 0.040],
        unity: 0.45,
        roughness: 0.95,
        near: scan("forest_leaves_02", 3.0),
        far: scan("forest_leaves_02", 17.0),
    },
    Material {
        name: "Soil",
        colour: [0.105, 0.073, 0.046],
        unity: 0.3,
        roughness: 0.95,
        near: scan("mud_forest", 2.35),
        far: scan("dirt_aerial_02", 20.0),
    },
    Material {
        name: "Rock",
        colour: [0.165, 0.150, 0.132],
        unity: 0.35,
        roughness: 0.8,
        near: scan("rock_face_03", 2.7),
        far: scan("coast_land_rocks_01", 20.0),
    },
    Material {
        name: "Mossy rock",
        colour: [0.105, 0.108, 0.062],
        unity: 0.15,
        roughness: 0.85,
        near: scan("mossy_rock", 3.0),
        far: scan("aerial_rocks_02", 50.0),
    },
    Material {
        name: "Scree",
        colour: [0.180, 0.158, 0.130],
        unity: 0.3,
        roughness: 0.9,
        near: scan("rocky_trail", 2.0),
        far: scan("aerial_ground_rock", 20.0),
    },
    Material {
        name: "Pebbles",
        colour: [0.170, 0.150, 0.122],
        unity: 0.1,
        roughness: 0.75,
        near: scan("dry_river_pebbles", 2.0),
        far: scan("dry_river_pebbles", 9.0),
    },
    Material {
        name: "Snow",
        colour: [0.74, 0.77, 0.81],
        unity: 0.5,
        roughness: 0.7,
        near: scan("snow_02", 2.0),
        far: scan("snow_field_aerial", 80.0),
    },
    Material {
        name: "Asphalt",
        colour: [0.128, 0.124, 0.117],
        unity: 0.55,
        roughness: 0.88,
        near: scan("tarred_gravel", 2.2),
        far: scan("aerial_asphalt_01", 30.0),
    },
    // Only its colour differs: a scan with cracks in it shows them again and again.
    Material {
        name: "Bleached asphalt",
        colour: [0.148, 0.142, 0.132],
        unity: 0.55,
        roughness: 0.9,
        near: scan("tarred_gravel", 2.2),
        far: scan("aerial_asphalt_01", 30.0),
    },
    Material {
        name: "Fresh asphalt",
        colour: [0.056, 0.056, 0.058],
        unity: 0.7,
        roughness: 0.8,
        near: scan("asphalt_pit_lane", 2.0),
        far: scan("aerial_asphalt_01", 30.0),
    },
    Material {
        name: "Broken road",
        colour: [0.118, 0.100, 0.082],
        unity: 0.4,
        roughness: 0.95,
        near: scan("road_damaged", 2.2),
        far: scan("aerial_asphalt_01", 30.0),
    },
    Material {
        name: "Paving",
        colour: [0.270, 0.252, 0.228],
        unity: 0.45,
        roughness: 0.85,
        near: scan("concrete_pavers", 1.92),
        far: scan("concrete_pavers", 7.7),
    },
    Material {
        name: "Concrete",
        colour: [0.330, 0.316, 0.292],
        unity: 0.45,
        roughness: 0.85,
        near: scan("dirty_concrete", 3.0),
        far: scan("dirty_concrete", 13.0),
    },
];

/// What the pack says about itself. Each layer has two blocks: its colours with
/// the height in alpha, and its normals, each with all mip levels.
#[derive(Serialize, Deserialize)]
pub struct GroundIndex {
    pub side: u32,
    pub levels: u32,
    /// The scans, in the order of their layers.
    pub layers: Vec<String>,
    pub materials: Vec<Prepared>,
}

#[derive(Serialize, Deserialize)]
pub struct Prepared {
    pub name: String,
    pub colour: [f32; 3],
    pub roughness: f32,
    /// Layer and metres.
    pub near: (u32, f32),
    pub far: (u32, f32),
}

/// Turns the downloaded scans into one file that the GPU can read directly.
pub fn prepare(downloads: &Path, to: &Path, mut tell: impl FnMut(&str)) -> Result<(), String> {
    let mut pack = PackWriter::create(to)?;
    let mut layers: Vec<String> = Vec::new();
    let mut count = 0;
    for material in &MATERIALS {
        for scan in [&material.near, &material.far] {
            if layers.iter().any(|known| known == scan.source) {
                continue;
            }
            tell(&format!("{}: {}", material.name, scan.source));
            let [colours, normals] = textures(&downloads.join(scan.source), material)?;
            for (image, content, format) in [
                (colours, Content::Colour, Format::Colour),
                (normals, Content::Normal, Format::Pair),
            ] {
                let levels = image.levels(content);
                count = levels.len() as u32;
                let blocks = levels.iter().flat_map(|level| compress(level, format));
                pack.add(&blocks.collect::<Vec<u8>>())?;
            }
            layers.push(scan.source.into());
        }
    }
    let place = |scan: &Scan| {
        let layer = layers.iter().position(|known| known == scan.source);
        (layer.expect("every scan has a layer") as u32, scan.metres)
    };
    let materials = MATERIALS.iter().map(|material| Prepared {
        name: material.name.into(),
        colour: material.colour,
        roughness: material.roughness,
        near: place(&material.near),
        far: place(&material.far),
    });
    let materials = materials.collect();
    pack.finish(GroundIndex {
        side: SIDE,
        levels: count,
        layers,
        materials,
    })
}

/// The files of a terrain layer for Unity, and how many metres it covers.
pub struct UnityLayer {
    pub colour: String,
    pub normal: String,
    pub mask: String,
    pub metres: f32,
}

/// Writes one of the natural materials into a folder as Unity's terrain reads
/// it: the colours the studio shows, normals the way they were downloaded, and
/// a mask with metal, occlusion, height and smoothness. Names begin with `name`.
pub fn unity_layer(
    downloads: &Path,
    index: usize,
    folder: &Path,
    name: &str,
) -> Result<UnityLayer, String> {
    let material = &MATERIALS[index];
    let source = downloads.join(material.near.source);
    let [colours, _] = textures(&source, material)?;
    let open = Image::read(&source.join("arm.jpg"))?;
    let (colour, normal, mask) = (
        format!("{name}_colour.png"),
        format!("{name}_normal.jpg"),
        format!("{name}_mask.png"),
    );
    let rgb: Vec<u8> = colours.pixels.iter().flat_map(|it| [it[0], it[1], it[2]]).collect();
    write_png(&folder.join(&colour), colours.width, colours.height, png::ColorType::Rgb, &rgb)?;
    std::fs::copy(source.join("nor_gl.jpg"), folder.join(&normal))
        .map_err(|error| format!("{}: {error}", source.display()))?;
    // Half as fine is plenty for these: metal, occlusion, height, smoothness.
    let packed = Image {
        pixels: colours
            .pixels
            .iter()
            .zip(&open.pixels)
            .map(|(colour, open)| [0, open[0], colour[3], 255 - open[1]])
            .collect(),
        ..colours
    };
    let half = packed.halved(Content::Numbers);
    let rgba: Vec<u8> = half.pixels.iter().flatten().copied().collect();
    write_png(&folder.join(&mask), half.width, half.height, png::ColorType::Rgba, &rgba)?;
    Ok(UnityLayer {
        colour,
        normal,
        mask,
        metres: material.near.metres,
    })
}

fn write_png(
    path: &Path,
    width: u32,
    height: u32,
    colour: png::ColorType,
    bytes: &[u8],
) -> Result<(), String> {
    let problem = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
    let file = std::fs::File::create(path).map_err(|error| problem(&error))?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    encoder.set_color(colour);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|error| problem(&error))?;
    writer.write_image_data(bytes).map_err(|error| problem(&error))
}

/// Colours with the height in alpha, and normals.
fn textures(folder: &Path, material: &Material) -> Result<[Image; 2], String> {
    let wanted = material.colour;
    let read = |name: &str| {
        let path = folder.join(name).with_extension("jpg");
        let image = Image::read(&path)?;
        if (image.width, image.height) == (SIDE, SIDE) {
            Ok(image)
        } else {
            Err(format!("{} is not {SIDE} pixels wide", path.display()))
        }
    };
    let mut colours = read("Diffuse")?;
    // Red says how much light reaches each spot between its neighbours.
    let open = read("arm")?;
    let relief = read("Displacement")?;

    let count = f64::from(SIDE) * f64::from(SIDE);
    let mean = |image: &Image, value: &dyn Fn(&[u8; 4]) -> f32| {
        let sum: f64 = image.pixels.iter().map(|it| f64::from(value(it))).sum();
        (sum / count) as f32
    };
    let tint: [f32; 3] = std::array::from_fn(|channel| {
        wanted[channel] / mean(&colours, &|pixel| linear(pixel[channel])).max(1e-3)
    });
    let usual = mean(&open, &|pixel| f32::from(pixel[0])).max(1.0);
    let (low, high) = span(&relief);
    for ((pixel, open), relief) in colours
        .pixels
        .iter_mut()
        .zip(&open.pixels)
        .zip(&relief.pixels)
    {
        let light = 1.0 + 0.6 * (f32::from(open[0]) / usual - 1.0);
        let tinted: [f32; 3] = std::array::from_fn(|it| linear(pixel[it]) * tint[it] * light);
        let share = brightness(tinted) / brightness(wanted);
        for channel in 0..3 {
            let plain = wanted[channel] * share;
            pixel[channel] = srgb(tinted[channel] + (plain - tinted[channel]) * material.unity);
        }
        let height = 0.1 + 0.8 * (f32::from(relief[0]) - low) / (high - low);
        pixel[3] = (height * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    Ok([colours, read("nor_gl")?])
}

fn brightness([r, g, b]: [f32; 3]) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// The values that nearly all heights lie between. Outliers would leave the
/// rest of the relief flat.
fn span(relief: &Image) -> (f32, f32) {
    let mut counts = [0_usize; 256];
    for pixel in &relief.pixels {
        counts[usize::from(pixel[0])] += 1;
    }
    let reach = |share: f64| {
        let mut left = (relief.pixels.len() as f64 * share) as usize;
        let passed = counts.iter().position(|&count| {
            let found = left < count;
            left = left.saturating_sub(count);
            found
        });
        passed.unwrap_or(255) as f32
    };
    let (low, high) = (reach(0.03), reach(0.97));
    (low, high.max(low + 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outliers_do_not_flatten_the_relief() {
        let mut pixels = vec![[0; 4]; 1000];
        for (index, pixel) in pixels.iter_mut().enumerate() {
            pixel[0] = 100 + (index % 50) as u8;
        }
        pixels[3][0] = 0;
        pixels[4][0] = 255;
        let relief = Image {
            width: 1000,
            height: 1,
            pixels,
        };
        let (low, high) = span(&relief);
        assert!((100.0..104.0).contains(&low) && (145.0..150.0).contains(&high));
    }
}
