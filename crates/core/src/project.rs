//! Projects on disk. A project is a folder: the scene as readable text, and
//! beside it a file for every painted map and every picture.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hasher};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{error, fmt};

use serde_json::{Value, json};

use crate::command::check_scene;
use crate::{LayerKind, Lines, MaskBy, Picture, Raster, Scene, Tile};

const SCENE: &str = "scene.json";
const MAPS: &str = "maps";
const MODELS: &str = "models";
/// Goes up when older versions of the app can't read what this one writes.
const FORMAT: u64 = 6;
/// As many samples a side as the largest world has.
const MAX_SIDE: usize = 4097;
/// How a file with a painted map begins.
const MAP: &[u8] = b"terrain map 1\n";

#[derive(Debug)]
pub enum ProjectError {
    /// The folder has no scene in it.
    NotAProject(PathBuf),
    /// Made by a newer version of the app.
    TooNew,
    Disk(PathBuf, io::Error),
    /// Something in a file makes no sense.
    Broken(PathBuf, String),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAProject(path) => write!(f, "{} is not a project", path.display()),
            Self::TooNew => write!(f, "this project needs a newer version of Terrain Studio"),
            Self::Disk(path, error) => write!(f, "{}: {error}", path.display()),
            Self::Broken(path, problem) => write!(f, "{}: {problem}", path.display()),
        }
    }
}

impl error::Error for ProjectError {}

/// Whether a folder holds a project.
pub fn is_project(folder: &Path) -> bool {
    folder.join(SCENE).is_file()
}

/// Writes a project. The old version stays intact until the new one is complete.
pub fn save(scene: &Scene, folder: &Path) -> Result<(), ProjectError> {
    let maps = folder.join(MAPS);
    fs::create_dir_all(&maps).map_err(|error| ProjectError::Disk(maps.clone(), error))?;
    // Files are named after what is in them. So unchanged maps are not written
    // again, and changed ones never overwrite those of the old version.
    let mut used = BTreeSet::new();
    let mut store = |bytes: &[u8], kind: &str| {
        let mut hasher = DefaultHasher::new();
        hasher.write(bytes);
        let name = format!("{:016x}.{kind}", hasher.finish());
        let path = maps.join(&name);
        let there = fs::metadata(&path).is_ok_and(|file| file.len() == bytes.len() as u64);
        if !there {
            write_whole(&path, bytes)?;
        }
        used.insert(name.clone());
        Ok(Value::from(name))
    };

    let mut text = serde_json::to_value(scene).expect("a scene is plain data");
    for (index, layer) in scene.layers.iter().enumerate() {
        let text = &mut text["layers"][index];
        match &layer.kind {
            LayerKind::Sculpt(it) => text["map"] = store(&map_to_bytes(&it.map), "map")?,
            LayerKind::Heightmap(it) => text["picture"] = store(&it.picture.to_png(), "png")?,
            _ => {}
        }
        for (index, rule) in layer.mask.iter().enumerate() {
            if rule.by == MaskBy::Painted {
                text["mask"][index]["map"] = store(&map_to_bytes(&rule.map), "map")?;
            }
        }
    }
    for (index, planting) in scene.plantings.iter().enumerate() {
        for (number, rule) in planting.mask.iter().enumerate() {
            if rule.by == MaskBy::Painted {
                let map = store(&map_to_bytes(&rule.map), "map")?;
                text["plantings"][index]["mask"][number]["map"] = map;
            }
        }
    }
    for (index, material) in scene.materials.iter().enumerate() {
        if material.paint.painted().is_some() {
            text["materials"][index]["paint"] = store(&map_to_bytes(&material.paint), "map")?;
        }
    }
    keep_models(scene, &folder.join(MODELS))?;
    tidy(&mut text);
    let whole = json!({ "format": FORMAT, "scene": text });
    let whole = serde_json::to_string_pretty(&whole).expect("it is plain data");
    write_whole(&folder.join(SCENE), whole.as_bytes())?;

    // Nothing refers to the maps of the old version any more.
    let old = fs::read_dir(&maps).into_iter().flatten().flatten();
    for file in old {
        let name = file.file_name();
        let name = name.to_string_lossy();
        if is_map_name(&name) && !used.contains(&*name) {
            // A file that can't be deleted does no harm.
            let _ = fs::remove_file(file.path());
        }
    }
    Ok(())
}

/// Copies the prepared models of a scene into its project. Those that nothing
/// uses any more stay until the project is opened again, because undoing can
/// still bring them back.
fn keep_models(scene: &Scene, models: &Path) -> Result<(), ProjectError> {
    for import in &scene.imports {
        let to = models.join(&import.file);
        if to.is_file() {
            continue;
        }
        let draft = to.with_extension("part");
        let copy = || {
            fs::create_dir_all(models)?;
            fs::copy(&import.path, &draft)?;
            fs::rename(&draft, &to)
        };
        copy().map_err(|error| {
            let _ = fs::remove_file(&draft);
            ProjectError::Disk(import.path.clone(), error)
        })?;
    }
    Ok(())
}

pub fn load(folder: &Path) -> Result<Scene, ProjectError> {
    let path = folder.join(SCENE);
    let text = fs::read_to_string(&path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => {
            ProjectError::NotAProject(folder.into())
        }
        _ => ProjectError::Disk(path.clone(), error),
    })?;
    let broken = |problem: String| ProjectError::Broken(path.clone(), problem);
    let whole: Value = serde_json::from_str(&text).map_err(|error| broken(error.to_string()))?;
    let format = match whole["format"].as_u64() {
        // The first format had no plants, the second no roads, the third no
        // rivers, the fourth no materials, the fifth no towns.
        Some(format @ 1..=FORMAT) => format,
        Some(later) if later > FORMAT => return Err(ProjectError::TooNew),
        _ => return Err(broken("it does not say which format it has".into())),
    };
    let text = &whole["scene"];
    let mut scene: Scene =
        serde_json::from_value(text.clone()).map_err(|error| broken(error.to_string()))?;

    let read = |name: &Value| {
        // Nothing but maps: a project must not lead to files elsewhere.
        let name = name.as_str().filter(|name| is_map_name(name));
        let name = name.ok_or_else(|| broken("a map has no proper file name".into()))?;
        let path = folder.join(MAPS).join(name);
        match fs::read(&path) {
            Ok(bytes) => Ok((path, bytes)),
            Err(error) => Err(ProjectError::Disk(path, error)),
        }
    };
    let map = |name: &Value| {
        let (path, bytes) = read(name)?;
        let map = map_from_bytes(&bytes);
        map.map(Arc::new)
            .map_err(|problem| ProjectError::Broken(path, problem))
    };
    for (index, layer) in scene.layers.iter_mut().enumerate() {
        let text = &text["layers"][index];
        match &mut layer.kind {
            LayerKind::Sculpt(it) => it.map = map(&text["map"])?,
            LayerKind::Heightmap(it) => {
                let (path, bytes) = read(&text["picture"])?;
                let picture = Picture::from_png(&bytes);
                let (picture, _) =
                    picture.map_err(|problem| ProjectError::Broken(path, problem))?;
                it.picture = picture.into();
            }
            _ => {}
        }
        for (index, rule) in layer.mask.iter_mut().enumerate() {
            if rule.by == MaskBy::Painted {
                rule.map = map(&text["mask"][index]["map"])?;
            }
        }
    }
    for (index, planting) in scene.plantings.iter_mut().enumerate() {
        for (number, rule) in planting.mask.iter_mut().enumerate() {
            if rule.by == MaskBy::Painted {
                rule.map = map(&text["plantings"][index]["mask"][number]["map"])?;
            }
        }
    }
    for (index, material) in scene.materials.iter_mut().enumerate() {
        let paint = &text["materials"][index]["paint"];
        if !paint.is_null() {
            material.paint = map(paint)?;
        }
    }
    if format < 5 {
        // Its ground was made of the materials that its climate brought.
        scene.last_id = scene.last_id.max(scene.highest_id());
        scene.cover(scene.sea.is_some());
    }
    if format < 6 {
        for road in &mut scene.roads {
            road.lines = Lines::usual(road.kind);
        }
    }
    let models = folder.join(MODELS);
    for import in &mut scene.imports {
        if !is_model_name(&import.file) {
            return Err(broken("a model has no proper file name".into()));
        }
        import.path = models.join(&import.file);
        if !import.path.is_file() {
            let missing = io::Error::from(io::ErrorKind::NotFound);
            return Err(ProjectError::Disk(import.path.clone(), missing));
        }
    }
    check_scene(&mut scene).map_err(|error| broken(error.to_string()))?;
    for file in fs::read_dir(&models).into_iter().flatten().flatten() {
        let name = file.file_name();
        let name = name.to_string_lossy();
        if is_model_name(&name) && !scene.imports.iter().any(|it| it.file == name) {
            // A file that can't be deleted does no harm.
            let _ = fs::remove_file(file.path());
        }
    }
    Ok(scene)
}

/// The name of a prepared model with this content.
pub fn model_name(bytes: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    hasher.write(bytes);
    format!("{:016x}.model", hasher.finish())
}

fn is_model_name(name: &str) -> bool {
    let hash = name.strip_suffix(".model").unwrap_or_default();
    hash.len() == 16 && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// The names that [`save`] gives to maps.
fn is_map_name(name: &str) -> bool {
    let Some((stem, kind)) = name.split_once('.') else {
        return false;
    };
    let hash = stem.len() == 16 && stem.bytes().all(|byte| byte.is_ascii_hexdigit());
    hash && ["map", "png"].contains(&kind)
}

/// Writes a file so that it is never seen half-written, even if the power fails.
fn write_whole(path: &Path, bytes: &[u8]) -> Result<(), ProjectError> {
    let draft = path.with_extension("part");
    let write = || {
        let mut file = File::create(&draft)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&draft, path)
    };
    write().map_err(|error| {
        let _ = fs::remove_file(&draft);
        ProjectError::Disk(path.into(), error)
    })
}

/// A map in a file: its side, how many tiles are painted, and for each of those
/// its number and its samples. Numbers start with their lowest byte.
fn map_to_bytes(map: &Raster) -> Vec<u8> {
    let painted = || {
        let tiles = map.tiles().iter().enumerate();
        tiles.filter_map(|(index, tile)| Some((index as u32, tile.as_ref()?)))
    };
    let mut bytes = MAP.to_vec();
    bytes.extend((map.side() as u32).to_le_bytes());
    bytes.extend((painted().count() as u32).to_le_bytes());
    for (index, tile) in painted() {
        bytes.extend(index.to_le_bytes());
        bytes.extend(tile.0.iter().flat_map(|sample| sample.to_le_bytes()));
    }
    bytes
}

fn map_from_bytes(bytes: &[u8]) -> Result<Raster, String> {
    const SAMPLES: usize = Raster::TILE * Raster::TILE;
    let rest = bytes.strip_prefix(MAP).ok_or("it is not a painted map")?;
    let (numbers, _) = rest.as_chunks::<4>();
    let [side, count, tiles @ ..] = numbers else {
        return Err("it ends too early".into());
    };
    let whole = |number: &[u8; 4]| u32::from_le_bytes(*number) as usize;
    let (side, count) = (whole(side), whole(count));
    if side > MAX_SIDE || rest.len() != 4 * (2 + count * (1 + SAMPLES)) {
        return Err("its size makes no sense".into());
    }
    let mut map = Raster::new(side);
    for tile in tiles.chunks(1 + SAMPLES) {
        let samples: Vec<f32> = tile[1..].iter().map(|n| f32::from_le_bytes(*n)).collect();
        if whole(&tile[0]) >= map.tiles().len() || !samples.iter().all(|n| n.is_finite()) {
            return Err("a tile in it makes no sense".into());
        }
        map.set_tile(whole(&tile[0]), Tile(samples.into()));
    }
    Ok(map)
}

/// Writes numbers the way people would: 0.55 instead of 0.550000011920929,
/// which is how the same number looks with twice the digits.
pub fn tidy(value: &mut Value) {
    match value {
        Value::Number(number) => {
            let exact = number.as_f64().filter(|_| number.is_f64());
            let Some(exact) = exact.filter(|exact| f64::from(*exact as f32) == *exact) else {
                return;
            };
            let short = (exact as f32).to_string().parse::<f64>();
            *value = short.map_or(Value::Null, Value::from);
        }
        Value::Array(values) => values.iter_mut().for_each(tidy),
        Value::Object(values) => values.values_mut().for_each(tidy),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Area, Heightmap, Layer, MaskRule, Sculpt};

    /// A folder that disappears with the test.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = format!("terrain-studio-{name}-{}", std::process::id());
            Self(std::env::temp_dir().join(folder))
        }

        fn maps(&self) -> Vec<String> {
            let files = fs::read_dir(self.0.join(MAPS)).unwrap();
            files
                .map(|file| file.unwrap().file_name().into_string().unwrap())
                .collect()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn painted(side: usize, value: f32) -> Arc<Raster> {
        let mut map = Raster::new(side);
        let area = Area {
            low: [100, 900],
            high: [300, 1025],
        };
        map.edit(area, |x, _, _| value + x as f32 * 0.1);
        map.into()
    }

    /// The valley with one of everything that has a file of its own.
    fn scene() -> Scene {
        let mut scene = Scene::island();
        scene.layers.truncate(3);
        scene.size = 2048.0;
        let sculpt = LayerKind::Sculpt(Sculpt {
            map: painted(2049, 7.0),
        });
        let heightmap = LayerKind::Heightmap(Heightmap {
            centre: glam::vec2(10.0, -20.5),
            width: 512.0,
            lowest: -3.3,
            highest: 80.0,
            picture: Picture {
                width: 2,
                height: 3,
                values: vec![9, 8, 7, 6, 5, 65_000],
            }
            .into(),
        });
        for kind in [sculpt, heightmap] {
            scene.push(Layer::new(kind));
        }
        scene.layers[1].mask = vec![
            MaskRule::new(MaskBy::Slope),
            MaskRule {
                map: painted(2049, 0.1),
                ..MaskRule::new(MaskBy::Painted)
            },
        ];
        scene.materials[2].paint = painted(2049, 0.6);
        // The island keeps its rice off painted places, on a map of its own size.
        for planting in &mut scene.plantings {
            planting.mask.retain(|rule| rule.by != MaskBy::Painted);
        }
        scene
    }

    #[test]
    fn everything_comes_back() {
        let folder = Folder::new("round-trip");
        let mut scene = scene();
        save(&scene, &folder.0).unwrap();
        assert_eq!(load(&folder.0).unwrap(), scene);
        assert_eq!(folder.maps().len(), 4);

        // Saving again keeps what is the same, and nothing that is old.
        scene.layers[3].kind = LayerKind::Sculpt(Sculpt {
            map: painted(2049, 9.0),
        });
        let before = folder.maps();
        save(&scene, &folder.0).unwrap();
        let after = folder.maps();
        assert_eq!(after.len(), 4);
        assert_eq!(after.iter().filter(|map| before.contains(map)).count(), 3);
        assert_eq!(load(&folder.0).unwrap(), scene);
    }

    #[test]
    fn the_scene_is_readable() {
        let folder = Folder::new("readable");
        save(&scene(), &folder.0).unwrap();
        let text = fs::read_to_string(folder.0.join(SCENE)).unwrap();
        assert!(text.contains("\"ruggedness\": 0.55,"), "{text}");
        assert!(text.find("\"name\"") < text.find("\"kind\""));
    }

    #[test]
    fn broken_projects_are_refused() {
        let folder = Folder::new("broken");
        let nothing = load(&folder.0).unwrap_err();
        assert!(matches!(nothing, ProjectError::NotAProject(_)));
        save(&scene(), &folder.0).unwrap();
        let path = folder.0.join(SCENE);
        let good = fs::read_to_string(&path).unwrap();
        let map = folder
            .maps()
            .into_iter()
            .find(|name| name.ends_with(".map"));
        let map = map.unwrap();
        let format = format!("\"format\": {FORMAT}");
        for (from, to) in [
            (format.as_str(), "\"format\": 999"),
            (format.as_str(), "\"fromat\": 6"),
            ("\"size\": 2048.0", "\"size\": 2000.0"),
            ("\"size\": 2048.0", "\"size\": 1024.0"),
            ("\"ruggedness\": 0.55", "\"ruggedness\": 55"),
            // The second layer takes the ID of the first.
            ("\"id\": 18", "\"id\": 17"),
            (map.as_str(), "../scene.json"),
            (map.as_str(), "0000000000000000.map"),
            ("{", "["),
        ] {
            let bad = good.replacen(from, to, 1);
            assert_ne!(bad, good, "{from}");
            fs::write(&path, bad).unwrap();
            assert!(load(&folder.0).is_err(), "{from} became {to}");
        }
        fs::write(&path, good).unwrap();
        let file = folder.0.join(MAPS).join(&map);
        let bytes = fs::read(&file).unwrap();
        for bad in [&bytes[..bytes.len() - 4], b"terrain map 1\n", b""] {
            fs::write(&file, bad).unwrap();
            assert!(load(&folder.0).is_err(), "{} bytes", bad.len());
        }
    }

    #[test]
    fn numbers_look_tidy() {
        let mut value = json!([0.55_f32, 1.0e-3_f32, 4096.0_f32, 7, { "deep": -0.1_f32 }, 0.1]);
        tidy(&mut value);
        let text = value.to_string();
        assert_eq!(text, r#"[0.55,0.001,4096.0,7,{"deep":-0.1},0.1]"#);
    }
}
