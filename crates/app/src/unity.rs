//! The export for Unity: a folder for a Unity project's Assets with the terrain
//! in tiles, its materials, the models and what was placed on it, a manifest,
//! and the editor script that builds the scene from them
//! (`unity/TerrainStudioImporter.cs`).
//!
//! Unity's axes are X east, Y up and Z north, and left-handed; the studio's Z
//! runs south. Every place and turn is converted here, in [`to_unity`] and
//! [`turn_to_unity`], and the manifest holds them as Unity uses them.

mod plants;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use glam::{EulerRot, Quat, Vec2, Vec3, vec2, vec3};
use serde_json::{Value, json};
use studio_assets::model::Model;
use studio_core::{HeightField, Scene};
use studio_render::Settled;

pub const SCRIPT: &str = include_str!("../unity/TerrainStudioImporter.cs");
/// The folder that goes into a Unity project's Assets.
pub const FOLDER: &str = "TerrainStudio";
/// Height samples along each side of a tile: Unity's terrains take 2ⁿ+1.
const TILE_SAMPLES: usize = 1025;
/// Cells of an alphamap along each side of a tile: a metre or two apart.
const ALPHAMAP: usize = 1024;
/// Unity blends materials evenly between cells, where the studio lets the
/// stronger one win quickly. Raising shares to this power comes close.
const CRISPNESS: f32 = 4.0;

/// From the studio's axes to Unity's: Z turns round.
pub fn to_unity(at: Vec3) -> Vec3 {
    vec3(at.x, at.y, -at.z)
}

/// How a model turned by `turn` in the studio has to be turned in Unity. Turning
/// Z round mirrors the turn; glTFast imports glTF with X turned round, and both
/// mirrors together are half a turn about the vertical.
pub fn turn_to_unity(turn: Quat) -> Quat {
    let mirrored = Quat::from_xyzw(-turn.x, -turn.y, turn.z, turn.w);
    mirrored * Quat::from_rotation_y(std::f32::consts::PI)
}

/// How an object is turned in the studio: see `Object::turn`.
fn object_turn(degrees: Vec3) -> Quat {
    let angles = degrees.map(f32::to_radians);
    Quat::from_euler(EulerRot::YXZ, -angles.y, angles.x, -angles.z)
}

/// What the export wrote, and a sentence about what it left out.
pub struct Written {
    pub files: Vec<PathBuf>,
    pub note: String,
}

/// What lies at every texel of the ground: texels along each side and eight
/// shares, rows from the north.
pub struct Splat<'a> {
    pub side: u32,
    pub texels: &'a [[u8; 8]],
}

/// Writes everything into `assets/TerrainStudio`, replacing what was there.
/// `settled` is what was built in the scene, and `camera` is the eye and the point it looks at, with the vertical angle of
/// view in degrees, for a picture to compare.
pub fn write(
    assets: &Path,
    scene: &Scene,
    heights: &HeightField,
    splat: &Splat<'_>,
    settled: &Settled,
    camera: (Vec3, Vec3, f32),
    mut baked: studio_render::BakedPlants,
) -> Result<Written, String> {
    let folder = assets.join(FOLDER);
    let problem = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    if folder.exists() {
        fs::remove_dir_all(&folder).map_err(|error| problem(&folder, error))?;
    }
    for part in ["Editor", "Heights", "Splat", "Layers", "Models"] {
        let path = folder.join(part);
        fs::create_dir_all(&path).map_err(|error| problem(&path, error))?;
    }
    let mut left_out = baked.missing;
    let script = folder.join("Editor/TerrainStudioImporter.cs");
    fs::write(&script, SCRIPT).map_err(|error| problem(&script, error))?;

    let (lowest, highest) = heights.range();
    let highest = highest.max(lowest + 1.0);
    let (tiles, cells, tile_size, samples) =
        write_tiles(&folder, heights, splat, (lowest, highest))?;
    let layers = write_layers(&folder, scene)?;
    let roads = road_surfaces(&settled.roads, heights);
    if !roads.is_empty() {
        studio_assets::ground::unity_layer(&studio_assets::downloads(), 9, &folder, "Layers/Road")?;
    }
    write_structures(&folder, &settled.roads, heights, scene.sea)?;
    let (mut models, mut objects, mut boxes) = write_objects(&folder, scene, heights, &mut left_out)?;
    if !settled.is_empty() {
        let built = crate::houses::write(&folder.join("Models/Buildings"), settled, crate::houses::pictures().as_deref())?;
        for tile in &built {
            models.push(json!({ "key": tile.name, "file": format!("Models/Buildings/{}", tile.file) }));
            objects.push(json!({
                "name": tile.name,
                "model": tile.name,
                "keep": "",
                "position": to_unity(tile.origin).to_array(),
                "rotation": turn_to_unity(Quat::IDENTITY).to_array(),
                "scale": 1.0,
                "collides": true,
            }));
            let (one, other) = (to_unity(tile.low), to_unity(tile.high));
            boxes.push(json!({ "name": tile.name, "min": one.min(other).to_array(), "max": one.max(other).to_array() }));
        }
    }
    plants::write(&folder, scene, &mut baked.instances)?;

    let half = scene.size * 0.5;
    let mut probes: Vec<Vec2> = vec![Vec2::ZERO];
    for (x, z) in [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        probes.push(vec2(x, z) * half * 0.5);
    }
    probes.extend(scene.objects.iter().map(|object| object.place));
    let (probes, expected_heights): (Vec<Value>, Vec<Value>) = probes
        .iter()
        .enumerate()
        .map(|(index, &place)| {
            let at = to_unity(vec3(place.x, 0.0, place.y));
            let name = format!("probe {index}");
            let height = heights.height(place.x, place.y);
            (
                json!({ "name": name, "x": at.x, "z": at.z }),
                json!({ "name": name, "x": at.x, "z": at.z, "height": height }),
            )
        })
        .unzip();
    let sun = to_unity(scene.sun.direction());
    let (eye, target, fov) = camera;
    let manifest = json!({
        "format": 1,
        "plantCount": baked.instances.len(),
        "size": scene.size,
        "hasSea": scene.sea.is_some(),
        "sea": scene.sea.unwrap_or(0.0),
        "lowest": lowest,
        "highest": highest,
        "tileSize": tile_size,
        "tileSamples": samples,
        "alphamapResolution": cells,
        "tiles": tiles,
        "layers": layers,
        "roads": roads,
        "sunDirection": sun.to_array(),
        "sunIntensity": 1.6,
        "sunColour": [1.0, 0.96, 0.9],
        "fogColour": [0.62, 0.7, 0.78],
        "fogDensity": 0.6 / scene.size,
        "models": models,
        "objects": objects,
        "probes": probes,
        "cameraEye": to_unity(eye).to_array(),
        "cameraTarget": to_unity(target).to_array(),
        "fieldOfView": fov,
    });
    let expected = json!({ "heights": expected_heights, "objects": boxes });
    for (name, value) in [("manifest.json", manifest), ("expected.json", expected)] {
        let path = folder.join(name);
        let text = serde_json::to_string_pretty(&value).expect("it is plain data");
        fs::write(&path, text).map_err(|error| problem(&path, error))?;
    }
    let mut note = format!(
        "Copy {FOLDER} into the Assets of a Unity project with URP, and choose Terrain Studio > Build Scene there."
    );
    if !baked.instances.is_empty() {
        note += &format!(" {} instanced plants and models.", baked.instances.len());
    }
    if !baked.thinned.is_empty() {
        let names: Vec<_> = scene.plantings.iter().filter(|p| baked.thinned.contains(&p.id)).map(|p| p.name.as_str()).collect();
        note += &format!(" Reduced density on large layers: {}.", names.join(", "));
    }
    if !left_out.is_empty() {
        left_out.sort();
        left_out.dedup();
        note += &format!(" Not exported yet: {}.", left_out.join(", "));
    }
    Ok(Written {
        files: vec![folder],
        note,
    })
}

/// Heights and splat maps, tile by tile. Returns the tiles for the manifest,
/// the cells of an alphamap along each side, how wide a tile is, and its
/// height samples along each side.
fn write_tiles(
    folder: &Path,
    heights: &HeightField,
    splat: &Splat<'_>,
    (lowest, highest): (f32, f32),
) -> Result<(Vec<Value>, usize, f32, usize), String> {
    let side = heights.resolution();
    let samples = TILE_SAMPLES.min(side);
    let across = (side - 1) / (samples - 1);
    let size = heights.size();
    let half = size * 0.5;
    let tile = size / across as f32;
    let cells = ALPHAMAP;
    let all = heights.heights();
    let span = highest - lowest;
    let mut tiles = Vec::new();
    for tz in 0..across {
        for tx in 0..across {
            // Rows from the south, as Unity's terrain wants them.
            let mut raw = Vec::with_capacity(samples * samples * 2);
            for row in 0..samples {
                let from_north = side - 1 - (tz * (samples - 1) + row);
                for column in 0..samples {
                    let height = all[from_north * side + tx * (samples - 1) + column];
                    let value = ((height - lowest) / span * 65535.0).round().clamp(0.0, 65535.0);
                    raw.extend((value as u16).to_le_bytes());
                }
            }
            let name = format!("Heights/{tx} {tz}.bytes");
            let path = folder.join(&name);
            fs::write(&path, raw).map_err(|error| format!("{}: {error}", path.display()))?;

            // Alphamap cells have their middles where the splat is sampled.
            let mut shares = Vec::with_capacity(cells * cells * 8);
            let (west, south) = (-half + tx as f32 * tile, -half + tz as f32 * tile);
            for row in 0..cells {
                for column in 0..cells {
                    let east = west + (column as f32 + 0.5) / cells as f32 * tile;
                    let north_of_south = south + (row as f32 + 0.5) / cells as f32 * tile;
                    // Back to the studio's Z, which runs south.
                    let place = vec2(east, -north_of_south);
                    shares.extend(sample(splat, place, size));
                }
            }
            let splat_name = format!("Splat/{tx} {tz}.bytes");
            let path = folder.join(&splat_name);
            fs::write(&path, shares).map_err(|error| format!("{}: {error}", path.display()))?;
            tiles.push(json!({
                "x": tx,
                "z": tz,
                "position": [west, lowest, south],
                "heights": name,
                "splat": splat_name,
            }));
        }
    }
    Ok((tiles, cells, tile, samples))
}

/// The eight shares at a place, between the four texels around it.
fn sample(splat: &Splat<'_>, place: Vec2, size: f32) -> [u8; 8] {
    let last = (splat.side - 1) as f32;
    let at = ((place / size + 0.5) * last).clamp(Vec2::ZERO, Vec2::splat(last));
    let low = at.floor();
    let t = at - low;
    let texel = |x: f32, y: f32| {
        let (x, y) = ((x as u32).min(splat.side - 1), (y as u32).min(splat.side - 1));
        splat.texels[(y * splat.side + x) as usize]
    };
    let corners = [
        (texel(low.x, low.y), (1.0 - t.x) * (1.0 - t.y)),
        (texel(low.x + 1.0, low.y), t.x * (1.0 - t.y)),
        (texel(low.x, low.y + 1.0), (1.0 - t.x) * t.y),
        (texel(low.x + 1.0, low.y + 1.0), t.x * t.y),
    ];
    let shares: [f32; 8] = std::array::from_fn(|channel| {
        let sum: f32 = corners
            .iter()
            .map(|(texel, weight)| f32::from(texel[channel]) * weight)
            .sum();
        (sum / 255.0).powf(CRISPNESS)
    });
    let whole = shares.iter().sum::<f32>().max(1e-6);
    shares.map(|share| (share / whole * 255.0).round().clamp(0.0, 255.0) as u8)
}

/// The viewport's unlit material blend and the displacement of its paddies.
/// The base height files stay untouched, so refreshing never stacks offsets.
pub fn write_surface(
    folder: &Path,
    gpu: &studio_core::Gpu,
    renderer: &studio_render::Renderer,
    heights: &HeightField,
) -> Result<(), String> {
    let folder = folder.join("Surface");
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let cells = TILE_SAMPLES.min(heights.resolution()) - 1;
    let across = (heights.resolution() - 1) / cells;
    let width = heights.size() / across as f32;
    let half = heights.size() * 0.5;
    let (low, high) = heights.range();
    let info = json!({"size": heights.size(), "samples": cells+1, "across": across,
                      "lowest": low, "highest": high.max(low + 1.0)});
    for z in 0..across {
        for x in 0..across {
            let origin = vec2(x as f32 * width - half, half - (z+1) as f32 * width);
            let (colour, displacement) = renderer.bake_ground(gpu, origin, width, cells as u32);
            let file = folder.join(format!("{x} {z}.png"));
            crate::export::photo(&file, glam::UVec2::splat(2048), &colour)?;
            // Unity heights have rows from the south. Signed millimetres.
            let mut offsets = Vec::with_capacity(displacement.len() / 2);
            for row in displacement.chunks_exact((cells+1)*4).rev() {
                for sample in row.chunks_exact(4) {
                    let metres = f32::from_le_bytes(sample.try_into().unwrap());
                    offsets.extend(((metres * 1000.0).round() as i16).to_le_bytes());
                }
            }
            fs::write(folder.join(format!("{x} {z}.bytes")), offsets).map_err(|e| e.to_string())?;
        }
    }
    fs::write(folder.join("surface.json"), info.to_string()).map_err(|e| e.to_string())
}

/// A terrain layer for each material, with textures for each look.
fn write_layers(folder: &Path, scene: &Scene) -> Result<Vec<Value>, String> {
    let downloads = studio_assets::downloads();
    if !downloads.is_dir() {
        return Err(format!(
            "the scans of the ground are not here: {}",
            downloads.display()
        ));
    }
    let mut written: HashMap<usize, studio_assets::ground::UnityLayer> = HashMap::new();
    let mut layers = Vec::new();
    for material in scene.materials.iter().take(Scene::MAX_MATERIALS) {
        let look = material.look as usize;
        let files = match written.entry(look) {
            std::collections::hash_map::Entry::Occupied(known) => known.into_mut(),
            std::collections::hash_map::Entry::Vacant(free) => {
                let name = format!("Layers/{}", file_name(material.look.label()));
                free.insert(studio_assets::ground::unity_layer(
                    &downloads, look, folder, &name,
                )?)
            }
        };
        layers.push(json!({
            "name": file_name(&material.name),
            "colour": files.colour,
            "normal": files.normal,
            "mask": files.mask,
            "tile": files.metres,
            "visible": material.visible,
        }));
    }
    Ok(layers)
}

/// For the manifest: the scanned models that objects use, the objects as Unity
/// places them, and the boxes around them that Unity is expected to find.
type Placed = (Vec<Value>, Vec<Value>, Vec<Value>);

fn write_objects(
    folder: &Path,
    scene: &Scene,
    heights: &HeightField,
    left_out: &mut Vec<String>,
) -> Result<Placed, String> {
    let downloads = studio_assets::downloads();
    let mut read: HashMap<&str, Model> = HashMap::new();
    let (mut models, mut objects, mut boxes) = (Vec::new(), Vec::new(), Vec::new());
    for object in &scene.objects {
        let Some((source, forms, scale)) = studio_assets::library::scanned(&object.asset) else {
            // Included with the renderer’s packed models.
            continue;
        };
        let pieces = forms[object.form as usize % forms.len()];
        if !read.contains_key(source) {
            let from = downloads.join(source);
            copy_folder(&from, &folder.join("Models").join(source))?;
            let model = Model::read(&from.join("model.gltf"))?;
            read.insert(source, model);
            models.push(json!({ "key": source, "file": format!("Models/{source}/model.gltf") }));
        }
        let model = &read[source];
        for (part, piece_name) in pieces.iter().enumerate() {
            let Some(piece) = model.pieces.iter().find(|it| it.name == *piece_name) else {
                return Err(format!("{source}: there is no {piece_name}"));
            };
            let others = model.pieces.iter().filter(|it| it.name == *piece_name);
            let (low, high) = others.flat_map(|it| &it.places).fold(
                (Vec3::MAX, Vec3::MIN),
                |(low, high), at| (low.min(*at - piece.origin), high.max(*at - piece.origin)),
            );
            // In the studio a piece stands on its own origin, scaled.
            let ground = heights.height(object.place.x, object.place.y);
            let place = vec3(object.place.x, ground + object.above, object.place.y);
            let turn = object_turn(object.turn);
            let grown = object.scale * scale;
            let corner = place - turn * (piece.origin * grown);
            let name = if pieces.len() == 1 { format!("{} {}", object.name, object.id.0) } else { format!("{} {} part {}", object.name, object.id.0, part + 1) };
            objects.push(json!({
                "name": name,
                "model": source,
                "keep": piece_name,
                "position": to_unity(corner).to_array(),
                "rotation": turn_to_unity(turn).to_array(),
                "scale": grown,
                "collides": true,
            }));
            let corners = (0..8).map(|bits| {
                let pick = |bit: u32, low: f32, high: f32| if bits >> bit & 1 == 0 { low } else { high };
                let local = vec3(pick(0, low.x, high.x), pick(1, low.y, high.y), pick(2, low.z, high.z));
                to_unity(place + turn * (local * grown))
            });
            let (min, max) = corners.fold((Vec3::MAX, Vec3::MIN), |(min, max), at| {
                (min.min(at), max.max(at))
            });
            boxes.push(json!({
                "name": name,
                "min": min.to_array(),
                "max": max.to_array(),
            }));
        }
    }

    if !scene.roads.is_empty() {
        left_out.push("some detailed road markings".into());
    }
    if !scene.lakes.is_empty() {
        left_out.push("lake surfaces".into());
    }
    if !scene.rivers.is_empty() || !scene.waterfalls.is_empty() {
        left_out.push("rivers and waterfalls".into());
    }
    Ok((models, objects, boxes))
}

/// The same processor-built kerbs, pavements and bridge meshes as the viewport.
fn write_structures(folder: &Path, network: &studio_core::Network, heights: &HeightField, sea: Option<f32>) -> Result<(), String> {
    let mesh = studio_core::structures::Structures::new(network, heights, sea);
    let mut bytes = Vec::with_capacity(8 + mesh.corners.len() * 16 + mesh.indices.len() * 4);
    bytes.extend((mesh.corners.len() as u32).to_le_bytes());
    bytes.extend((mesh.indices.len() as u32).to_le_bytes());
    for corner in &mesh.corners {
        for value in to_unity(Vec3::from(corner.position)).to_array() {
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend(corner.material.to_le_bytes());
    }
    for triangle in mesh.indices.chunks_exact(3) {
        for index in [triangle[0], triangle[2], triangle[1]] {
            bytes.extend(index.to_le_bytes());
        }
    }
    let path = folder.join("structures.bytes");
    fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))
}

/// Samples road centre lines and widths for the Unity importer. Roads in the
/// viewport are shaded into the ground, so they need explicit geometry there.
fn road_surfaces(network: &studio_core::Network, ground: &HeightField) -> Vec<Value> {
    network.ways.iter().filter(|way| !way.river && way.course.length > 0.0).map(|way| {
        let steps = way.course.length.ceil().max(1.0) as usize;
        let points: Vec<Value> = (0..=steps).map(|i| {
            let along = way.course.length * i as f32 / steps as f32;
            let station = way.course.at(along);
            let width = way.half_at(along);
            let bridge = way.bridges.iter().any(|range| range.contains(&along));
            let sides = [-1.0, 1.0].map(|side| {
                let p = station.place + station.right() * (side * width);
                let y = if bridge { station.height } else { ground.height(p.x, p.y).max(station.height - 0.05) } + 0.04;
                to_unity(vec3(p.x, y, p.y)).to_array()
            });
            let marks = network.marks.get(way.marks.clone())
                .and_then(|marks| marks.get((along as usize).min(marks.len().saturating_sub(1))))
                .copied().unwrap_or(0);
            json!({"left": sides[0], "right": sides[1], "marks": marks, "along": along})
        }).collect();
        json!({"points": points, "path": way.path})
    }).collect()
}

fn copy_folder(from: &Path, to: &Path) -> Result<(), String> {
    let problem = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    fs::create_dir_all(to).map_err(|error| problem(to, error))?;
    for entry in fs::read_dir(from).map_err(|error| problem(from, error))? {
        let entry = entry.map_err(|error| problem(from, error))?;
        let path = entry.path();
        let target = to.join(entry.file_name());
        if path.is_dir() {
            copy_folder(&path, &target)?;
        } else {
            fs::copy(&path, &target).map_err(|error| problem(&path, error))?;
        }
    }
    Ok(())
}

/// A name that can be a file's in Unity.
fn file_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .map(|it| if it.is_alphanumeric() || it == ' ' { it } else { '_' })
        .collect();
    kept.trim().to_string()
}

/// A world for proving that nothing is mirrored on its way to Unity: a ridge
/// that runs to the north-east, a peak there, a boulder turned and tilted in the
/// north-eastern corner, and a village at a street in the south-west.
pub fn lopsided() -> Scene {
    use studio_core::{Building, BuildingKind, Command, Document, Layer, LayerKind, Mountain, Object, Ridge, Road, RoadKind, RoadPoint, Town};
    let mut document = Document::new(Scene::new(1024.0));
    let ridge = LayerKind::Ridge(Ridge {
        start: vec2(-100.0, 100.0),
        end: vec2(380.0, -380.0),
        width: 160.0,
        height: 60.0,
        ruggedness: 0.2,
    });
    let peak = LayerKind::Mountain(Mountain {
        centre: vec2(260.0, -150.0),
        radius: 180.0,
        height: 110.0,
        steepness: 0.5,
        ruggedness: 0.3,
    });
    for kind in [ridge, peak] {
        let layer = Layer::new(kind);
        let add = Command::AddLayer {
            layer,
            position: None,
        };
        document.apply(add).expect("a valid layer");
    }
    let boulder = Object {
        id: Default::default(),
        name: "Lopsided boulder".into(),
        asset: "boulder".into(),
        form: 0,
        place: vec2(400.0, -400.0),
        above: 0.0,
        turn: vec3(12.0, 35.0, -6.0),
        scale: 2.5,
    };
    document
        .apply(Command::AddObject(boulder))
        .expect("a valid object");
    let point = |x: f32, z: f32| RoadPoint { place: vec2(x, z), height: 0.0, bridge: false, tunnel: false };
    let street = Road::new(RoadKind::Street, vec![point(-420.0, 170.0), point(-300.0, 200.0), point(-190.0, 260.0)]);
    document.apply(Command::AddRoad(street)).expect("a valid road");
    let village = Town::new("Lopsided village", vec2(-300.0, 210.0), 110.0);
    document.apply(Command::AddTown(village)).expect("a valid town");
    let temple = Building::new(BuildingKind::Temple, vec2(-120.0, 330.0), 300.0, 3);
    document.apply(Command::AddBuilding(temple)).expect("a valid building");
    document.scene().clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roads_are_sampled_in_unity_coordinates() {
        let scene = lopsided();
        let network = studio_core::Network::of(&scene);
        let heights = HeightField::new(1024.0, 1025, vec![0.0; 1025 * 1025]);
        let roads = road_surfaces(&network, &heights);
        assert_eq!(roads.len(), 1);
        let points = roads[0]["points"].as_array().unwrap();
        assert!(points.len() > 2);
        let left = points[0]["left"].as_array().unwrap();
        let right = points[0]["right"].as_array().unwrap();
        let centre_z = (left[2].as_f64().unwrap() + right[2].as_f64().unwrap()) / 2.0;
        assert!((centre_z + 170.0).abs() < 0.1);
    }

    #[test]
    fn road_structures_are_written_for_unity() {
        let scene = lopsided();
        let network = studio_core::Network::of(&scene);
        let heights = HeightField::new(1024.0, 1025, vec![0.0; 1025 * 1025]);
        let folder = std::env::temp_dir().join(format!("terrain-structures-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        write_structures(&folder, &network, &heights, scene.sea).unwrap();
        let bytes = fs::read(folder.join("structures.bytes")).unwrap();
        let count = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize;
        let indices = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        assert!(count > 0 && indices > 0);
        assert_eq!(bytes.len(), 8 + count * 16 + indices * 4);
        fs::remove_dir_all(folder).unwrap();
    }

    /// glTFast turns glTF's X round on its way in. A model turned in the
    /// studio has to cover the same ground in Unity, with Z turned round.
    #[test]
    fn turned_models_land_the_same_way() {
        let gltfast = |at: Vec3| vec3(-at.x, at.y, at.z);
        let turn = object_turn(vec3(12.0, 35.0, -6.0));
        let place = vec3(400.0, 45.0, -400.0);
        for corner in [vec3(1.0, 0.2, 0.3), vec3(-0.5, 2.0, 1.5), vec3(0.0, -1.0, -2.0)] {
            let studio = to_unity(place + turn * corner);
            let unity = to_unity(place) + turn_to_unity(turn) * gltfast(corner);
            assert!(studio.abs_diff_eq(unity, 1e-4), "{studio} in the studio, {unity} in Unity");
        }
    }

    #[test]
    fn the_export_holds_what_unity_reads() {
        let folder = std::env::temp_dir().join(format!("terrain-studio-unity-{}", std::process::id()));
        let mut scene = Scene::new(1024.0);
        scene.materials.truncate(2);
        // Rows run south in the studio, so the ground rises to the south.
        let heights: Vec<f32> = (0..1025 * 1025).map(|it| (it / 1025) as f32 * 0.1).collect();
        let heights = HeightField::new(1024.0, 1025, heights);
        let texels = vec![[255, 0, 0, 0, 0, 0, 0, 0]; 513 * 513];
        let splat = Splat {
            side: 513,
            texels: &texels,
        };
        write(&folder, &scene, &heights, &splat, &Settled::default(), (Vec3::ZERO, Vec3::X, 45.0), Default::default()).unwrap();
        let ours = folder.join(FOLDER);
        let manifest: Value =
            serde_json::from_str(&fs::read_to_string(ours.join("manifest.json")).unwrap()).unwrap();
        assert_eq!(manifest["format"], 1);
        assert_eq!(manifest["tiles"].as_array().unwrap().len(), 1);
        assert_eq!(manifest["layers"].as_array().unwrap().len(), 2);
        assert!(ours.join("Editor/TerrainStudioImporter.cs").exists());

        // Unity's first row is the southern edge, the highest here.
        let raw = fs::read(ours.join("Heights/0 0.bytes")).unwrap();
        assert_eq!(raw.len(), 1025 * 1025 * 2);
        assert_eq!(u16::from_le_bytes([raw[0], raw[1]]), 65535);
        assert_eq!(u16::from_le_bytes([raw[raw.len() - 2], raw[raw.len() - 1]]), 0);
        let shares = fs::read(ours.join("Splat/0 0.bytes")).unwrap();
        assert_eq!(shares.len(), ALPHAMAP * ALPHAMAP * 8);
        assert_eq!(&shares[..8], &[255, 0, 0, 0, 0, 0, 0, 0]);
        fs::remove_dir_all(folder).unwrap();
    }
}
