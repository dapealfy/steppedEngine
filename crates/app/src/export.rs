//! Writes what other programs read: heightmaps as 16-bit PNG, RAW or EXR, splat
//! maps of the ground's materials, and meshes as GLB. Files go into the user's
//! folder for projects, and nowhere else.

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use glam::{UVec2, Vec3};
use serde_json::json;
use studio_core::structures::Structures;
use studio_core::{HeightField, Network, Scene};

/// What can be exported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 16 bits a sample, from the lowest to the highest ground.
    HeightmapPng,
    /// The same as little-endian numbers without a header, as Unity reads them.
    HeightmapRaw,
    /// Metres, as 32-bit floating-point numbers.
    HeightmapExr,
    /// How much of each material lies where, four in each picture.
    SplatMaps,
    /// The ground, the roads and the water, as one GLB.
    Meshes,
    /// Houses, monuments, poles and cables, as a glTF for every square of the
    /// world that has some. See houses.rs.
    Buildings,
    /// A folder for a Unity project's Assets, and the script that builds the
    /// scene there. See unity.rs.
    Unity,
}

impl Kind {
    pub const ALL: [Self; 7] = [
        Self::HeightmapPng,
        Self::HeightmapRaw,
        Self::HeightmapExr,
        Self::SplatMaps,
        Self::Meshes,
        Self::Buildings,
        Self::Unity,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::HeightmapPng => "Heightmap as 16-bit PNG",
            Self::HeightmapRaw => "Heightmap as RAW",
            Self::HeightmapExr => "Heightmap as EXR",
            Self::SplatMaps => "Splat maps",
            Self::Meshes => "Meshes as GLB",
            Self::Buildings => "Buildings as glTF",
            Self::Unity => "For Unity",
        }
    }
}

/// Where exports of a project go.
pub fn folder(project: &str) -> Option<PathBuf> {
    let projects = crate::files::projects_folder()?;
    let name: String = project
        .chars()
        .map(|it| {
            if it.is_alphanumeric() || it == ' ' || it == '-' {
                it
            } else {
                '_'
            }
        })
        .collect();
    Some(projects.join("Exports").join(name.trim()))
}

/// Writes one kind of export into a folder, and returns the files it wrote and
/// a sentence about them.
pub fn write(
    kind: Kind,
    folder: &Path,
    scene: &Scene,
    ground: &HeightField,
    network: &Network,
    splat: Option<(u32, Vec<[u8; 8]>)>,
) -> Result<(Vec<PathBuf>, String), String> {
    let problem = |error: std::io::Error| format!("{}: {error}", folder.display());
    fs::create_dir_all(folder).map_err(problem)?;
    let (low, high) = ground.range();
    let side = ground.resolution();
    let range = format!(
        "{side} samples a side over {} m, from {low:.2} m to {high:.2} m",
        scene.size
    );
    let file = |name: &str| folder.join(name);
    match kind {
        Kind::HeightmapPng => {
            let path = file("heightmap.png");
            heightmap_png(ground, &path).map_err(|error| error.to_string())?;
            Ok((vec![path], format!("16-bit grey, {range}.")))
        }
        Kind::HeightmapRaw => {
            let path = file("heightmap.r16");
            let bytes: Vec<u8> = normalised(ground).flat_map(u16::to_le_bytes).collect();
            fs::write(&path, bytes).map_err(problem)?;
            Ok((
                vec![path],
                format!("16-bit little-endian, north first, {range}."),
            ))
        }
        Kind::HeightmapExr => {
            let path = file("heightmap.exr");
            heightmap_exr(ground, &path).map_err(problem)?;
            Ok((vec![path], format!("Metres as 32-bit floats, {range}.")))
        }
        Kind::SplatMaps => {
            let (side, texels) = splat.ok_or("the materials have not been baked")?;
            let paths = [file("splat-0.png"), file("splat-1.png")];
            splat_maps(side, &texels, &paths).map_err(|error| error.to_string())?;
            let names: Vec<&str> = scene.materials.iter().map(|it| it.name.as_str()).collect();
            let channels = |part: &[&str]| -> String {
                let colours = ["red", "green", "blue", "alpha"];
                let named = part.iter().zip(colours).map(|(name, colour)| format!("{name} in {colour}"));
                named.collect::<Vec<_>>().join(", ")
            };
            let (first, second) = names.split_at(names.len().min(4));
            let mut note = format!("{side} texels a side. The first holds {}", channels(first));
            if !second.is_empty() {
                note += &format!("; the second {}", channels(second));
            }
            Ok((paths.to_vec(), note + "."))
        }
        Kind::Unity | Kind::Buildings => Err("the studio makes this export itself".into()),
        Kind::Meshes => {
            let path = file("scene.glb");
            meshes(ground, network, scene.sea, &path).map_err(problem)?;
            Ok((
                vec![path],
                "The ground, every 4 m, and the kerbs, bridges and water of roads and rivers. Y is up, Z is south.".into(),
            ))
        }
    }
}

/// Heights from 0 for the lowest ground to 65535 for the highest.
fn normalised(ground: &HeightField) -> impl Iterator<Item = u16> + '_ {
    let (low, high) = ground.range();
    let span = (high - low).max(1e-3);
    ground
        .heights()
        .iter()
        .map(move |height| (((height - low) / span) * 65535.0).round() as u16)
}

fn heightmap_png(ground: &HeightField, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let side = ground.resolution() as u32;
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), side, side);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Sixteen);
    let bytes: Vec<u8> = normalised(ground).flat_map(u16::to_be_bytes).collect();
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&bytes)?;
    writer.finish()?;
    Ok(())
}

/// An OpenEXR file with one channel of 32-bit floats, without compression.
fn heightmap_exr(ground: &HeightField, path: &Path) -> std::io::Result<()> {
    let side = ground.resolution() as i32;
    let mut header: Vec<u8> = Vec::new();
    header.extend(20000630_u32.to_le_bytes());
    header.extend(2_u32.to_le_bytes());
    let mut attribute = |name: &str, kind: &str, value: &[u8]| {
        for text in [name, kind] {
            header.extend(text.as_bytes());
            header.push(0);
        }
        header.extend((value.len() as u32).to_le_bytes());
        header.extend(value);
    };
    // One channel, Y, of floats, sampled at every pixel.
    let mut channels = b"Y\0".to_vec();
    channels.extend(2_i32.to_le_bytes());
    channels.extend([0, 0, 0, 0]);
    channels.extend(1_i32.to_le_bytes());
    channels.extend(1_i32.to_le_bytes());
    channels.push(0);
    attribute("channels", "chlist", &channels);
    attribute("compression", "compression", &[0]);
    let window: Vec<u8> = [0, 0, side - 1, side - 1]
        .iter()
        .flat_map(|it| it.to_le_bytes())
        .collect();
    attribute("dataWindow", "box2i", &window);
    attribute("displayWindow", "box2i", &window);
    attribute("lineOrder", "lineOrder", &[0]);
    attribute("pixelAspectRatio", "float", &1.0_f32.to_le_bytes());
    attribute("screenWindowCenter", "v2f", &[0; 8]);
    attribute("screenWindowWidth", "float", &1.0_f32.to_le_bytes());
    header.push(0);
    // Where each line begins, then the lines.
    let line = 8 + 4 * side as u64;
    let first = header.len() as u64 + 8 * side as u64;
    let mut file = BufWriter::new(File::create(path)?);
    file.write_all(&header)?;
    for row in 0..side as u64 {
        file.write_all(&(first + row * line).to_le_bytes())?;
    }
    for (row, heights) in ground.heights().chunks(side as usize).enumerate() {
        file.write_all(&(row as i32).to_le_bytes())?;
        file.write_all(&(4 * side).to_le_bytes())?;
        for height in heights {
            file.write_all(&height.to_le_bytes())?;
        }
    }
    file.flush()
}

/// How much of each material lies at every texel, four materials to a picture,
/// as the ground is drawn with them.
fn splat_maps(
    side: u32,
    texels: &[[u8; 8]],
    paths: &[PathBuf; 2],
) -> Result<(), Box<dyn std::error::Error>> {
    for (half, path) in paths.iter().enumerate() {
        let bytes: Vec<u8> = texels
            .iter()
            .flat_map(|texel| texel[half * 4..half * 4 + 4].to_vec())
            .collect();
        let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), side, side);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&bytes)?;
        writer.finish()?;
    }
    Ok(())
}

/// One mesh for each part, in one binary glTF file.
fn meshes(
    ground: &HeightField,
    network: &Network,
    sea: Option<f32>,
    path: &Path,
) -> std::io::Result<()> {
    const STEP: f32 = 4.0;
    let mut buffer: Vec<u8> = Vec::new();
    let mut accessors = Vec::new();
    let mut views = Vec::new();
    let mut meshes = Vec::new();
    let mut nodes = Vec::new();
    let mut add = |name: &str, places: &[Vec3], triangles: &[u32]| {
        if triangles.is_empty() {
            return;
        }
        let (low, high) = places
            .iter()
            .fold((Vec3::MAX, Vec3::MIN), |(low, high), at| {
                (low.min(*at), high.max(*at))
            });
        let start = buffer.len();
        buffer.extend(
            places
                .iter()
                .flat_map(|at| at.to_array())
                .flat_map(f32::to_le_bytes),
        );
        let middle = buffer.len();
        buffer.extend(triangles.iter().flat_map(|it| it.to_le_bytes()));
        views.push(json!({ "buffer": 0, "byteOffset": start, "byteLength": middle - start, "target": 34962 }));
        views.push(json!({ "buffer": 0, "byteOffset": middle, "byteLength": buffer.len() - middle, "target": 34963 }));
        let view = views.len() - 2;
        accessors.push(json!({
            "bufferView": view, "componentType": 5126, "count": places.len(), "type": "VEC3",
            "min": low.to_array(), "max": high.to_array(),
        }));
        accessors.push(json!({
            "bufferView": view + 1, "componentType": 5125, "count": triangles.len(), "type": "SCALAR",
        }));
        let accessor = accessors.len() - 2;
        meshes.push(json!({ "name": name, "primitives": [{ "attributes": { "POSITION": accessor }, "indices": accessor + 1 }] }));
        nodes.push(json!({ "name": name, "mesh": meshes.len() - 1 }));
    };

    // The ground, from the samples every few metres.
    let size = ground.size();
    let count = (size / STEP) as u32 + 1;
    let half = 0.5 * size;
    let places: Vec<Vec3> = (0..count * count)
        .map(|index| {
            let (x, z) = (
                (index % count) as f32 * STEP - half,
                (index / count) as f32 * STEP - half,
            );
            Vec3::new(x, ground.height(x, z), z)
        })
        .collect();
    let mut triangles = Vec::with_capacity(((count - 1) * (count - 1) * 6) as usize);
    for z in 0..count - 1 {
        for x in 0..count - 1 {
            let a = z * count + x;
            let (b, c, d) = (a + 1, a + count, a + count + 1);
            triangles.extend([a, c, b, b, c, d]);
        }
    }
    add("Ground", &places, &triangles);

    let made = Structures::new(network, ground, sea);
    let places: Vec<Vec3> = made
        .corners
        .iter()
        .map(|it| Vec3::from(it.position))
        .collect();
    add("Kerbs and bridges", &places, &made.indices);
    let places: Vec<Vec3> = made
        .water
        .iter()
        .map(|it| Vec3::from(it.position))
        .collect();
    add("Rivers and pools", &places, &made.water_indices);

    while !buffer.len().is_multiple_of(4) {
        buffer.push(0);
    }
    let scene_nodes: Vec<usize> = (0..nodes.len()).collect();
    let document = json!({
        "asset": { "version": "2.0", "generator": "Terrain Studio" },
        "scene": 0,
        "scenes": [{ "nodes": scene_nodes }],
        "nodes": nodes,
        "meshes": meshes,
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{ "byteLength": buffer.len() }],
    });
    let mut text = document.to_string().into_bytes();
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    let whole = 12 + 8 + text.len() + 8 + buffer.len();
    let mut file = BufWriter::new(File::create(path)?);
    file.write_all(b"glTF")?;
    file.write_all(&2_u32.to_le_bytes())?;
    file.write_all(&(whole as u32).to_le_bytes())?;
    file.write_all(&(text.len() as u32).to_le_bytes())?;
    file.write_all(b"JSON")?;
    file.write_all(&text)?;
    file.write_all(&(buffer.len() as u32).to_le_bytes())?;
    file.write_all(b"BIN\0")?;
    file.write_all(&buffer)?;
    file.flush()
}

/// A picture as an 8-bit PNG, from four bytes a pixel.
pub fn photo(path: &Path, size: UVec2, rgba: &[u8]) -> Result<(), String> {
    let write = || -> Result<(), Box<dyn std::error::Error>> {
        let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), size.x, size.y);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        let rgb: Vec<u8> = rgba
            .chunks_exact(4)
            .flat_map(|it| [it[0], it[1], it[2]])
            .collect();
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&rgb)?;
        writer.finish()?;
        Ok(())
    };
    write().map_err(|error| format!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_can_be_read_back() {
        let folder =
            std::env::temp_dir().join(format!("terrain-studio-export-{}", std::process::id()));
        let heights: Vec<f32> = (0..1025 * 1025)
            .map(|it| (it % 1025) as f32 * 0.1)
            .collect();
        let ground = HeightField::new(1024.0, 1025, heights);
        let scene = Scene::new(1024.0);
        let network = Network::default();
        // Splat maps with every share there is, in a pattern.
        let texels: Vec<[u8; 8]> = (0..513 * 513_u32)
            .map(|it| std::array::from_fn(|channel| (it * 7 + channel as u32 * 31) as u8))
            .collect();
        for kind in Kind::ALL.into_iter().filter(|it| !matches!(it, Kind::Unity | Kind::Buildings)) {
            let splat = Some((513, texels.clone()));
            let (files, _) = write(kind, &folder, &scene, &ground, &network, splat).unwrap();
            assert!(
                files
                    .iter()
                    .all(|file| file.metadata().unwrap().len() > 1000),
                "{kind:?}"
            );
        }
        let raw = fs::read(folder.join("heightmap.r16")).unwrap();
        assert_eq!(raw.len(), 1025 * 1025 * 2);
        assert_eq!(u16::from_le_bytes([raw[2048], raw[2049]]), 65535);
        let decoder = png::Decoder::new(std::io::BufReader::new(
            File::open(folder.join("heightmap.png")).unwrap(),
        ));
        let reader = decoder.read_info().unwrap();
        assert_eq!(reader.info().bit_depth, png::BitDepth::Sixteen);
        let glb = fs::read(folder.join("scene.glb")).unwrap();
        assert_eq!(&glb[..4], b"glTF");
        assert_eq!(
            u32::from_le_bytes(glb[8..12].try_into().unwrap()) as usize,
            glb.len()
        );
        let exr = fs::read(folder.join("heightmap.exr")).unwrap();
        assert_eq!(&exr[..4], &20000630_u32.to_le_bytes());
        let last = f32::from_le_bytes(exr[exr.len() - 4..].try_into().unwrap());
        assert!((last - 102.4).abs() < 1e-3);
        fs::remove_dir_all(folder).unwrap();
    }
}
