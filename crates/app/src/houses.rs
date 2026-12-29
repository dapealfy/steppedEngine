//! Buildings, poles and cables for other programs: a glTF file for every square
//! of the world that has some, with four levels of detail, and the pictures
//! that all of them share. Unity's importer turns the levels into an LOD group.

use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::TAU;
use std::fs;
use std::path::Path;
use std::sync::Mutex;

use glam::{Vec3, vec2, vec3};
use serde_json::{Value, json};
use studio_assets::town::Pictures;
use studio_assets::ground::{self, MATERIALS};
use studio_assets::{Image, linear, srgb};
use studio_render::Settled;
use studio_town::mesh::{Corner, joinery, look};
use studio_town::{Cable, Detail};

/// Side of a square, in metres. Whole squares of every level fit into it.
const SIDE: f32 = 256.0;
const LEVELS: [Detail; 4] = Detail::ALL;
/// Pictures of walls and roofs are grey on average, and a colour multiplies them.
/// They are this much brighter in the files, where no colour can be above one.
const LIFT: f32 = 1.7;

/// A square that was written.
pub struct Tile {
    pub name: String,
    /// The file, from the folder that all of them are in.
    pub file: String,
    /// Where its origin lies in the world.
    pub origin: Vec3,
    /// A box around everything in it, in the world.
    pub low: Vec3,
    pub high: Vec3,
    /// For each level.
    pub triangles: [usize; LEVELS.len()],
}

/// A material: how something looks, and which kind of that. See `look` of
/// studio-town.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Stuff {
    look: u8,
    kind: u8,
}

/// Cables have no look of their own.
const CABLE: Stuff = Stuff { look: u8::MAX, kind: 0 };

impl Stuff {
    fn of(corner: &Corner) -> Self {
        let [look, first, _, last] = corner.look;
        let kind = match look {
            look::SIGN | look::CLOTH => first,
            look::CONCRETE if matches!(first, 1 | 2) => 1,
            look::JOINERY => last,
            _ => 0,
        };
        Self { look, kind }
    }

    fn name(self) -> String {
        const NAMES: [&str; look::COUNT] = [
            "plaster", "old plaster", "brick", "carved bands", "carved panel", "roof tiles", "fine roof tiles",
            "thatch", "wood", "paint", "corrugated iron", "shutter", "rubble", "stone", "floor tiles", "bamboo",
            "pavers", "window", "sign", "shelves", "cloth", "pool", "lawn", "earth", "concrete", "lamp", "leaf",
            "inside", "copper", "traffic light", "neon", "glazed tiles", "peeling plaster", "bare bricks", "washed paint",
            "coral stone", "worn bricks", "mossy stones", "cladding",
        ];
        match (self.look, self.kind) {
            (look::CONCRETE, 1) => "asphalt".into(),
            (look::SIGN, page) => format!("signs {}", page + 1),
            (look::JOINERY, joinery::PANELLED) => "door".into(),
            (look::JOINERY, joinery::LOUVRES) => "louvres".into(),
            (look::JOINERY, joinery::GLASS_DOOR) => "glass door".into(),
            (look::CLOTH, 1) => "chequered cloth".into(),
            (look::CLOTH, 2) => "striped cloth".into(),
            _ if self == CABLE => "cable".into(),
            _ => NAMES[self.look as usize].into(),
        }
    }

    /// Its picture in the library, and how many metres that covers.
    fn scan(self) -> Option<(usize, f32)> {
        if self == CABLE {
            return None;
        }
        let [layer, metres, ..] = studio_render::SKINS[self.look as usize];
        (layer >= 0.0).then_some((layer as usize, metres))
    }

    // The town shader borrows these four scans from surfaces.wgsl.
    fn ground(self) -> Option<usize> {
        match self.look {
            look::LAWN => Some(1),
            look::EARTH => Some(3),
            look::CONCRETE if self.kind == 1 => Some(9),
            look::CONCRETE => Some(14),
            _ => None,
        }
    }

    /// Whether it has a picture at all.
    fn pictured(self) -> bool {
        self.scan().is_some()
            || matches!(self.look, look::SIGN | look::JOINERY | look::COPPER)
            || (self.look == look::CLOTH && self.kind > 0)
    }

    fn roughness(self) -> f32 {
        match self.look {
            look::JOINERY => 0.25,
            look::WATER => 0.05,
            _ if self == CABLE => 0.6,
            other => studio_render::SKINS[other as usize][2],
        }
    }

    /// A picture that is worked out here: windows, doors and cloth, one pane or
    /// one square metre of it.
    fn drawn(self) -> Option<Image> {
        const SIZE: u32 = 128;
        let grey = |it: f32| [srgb(it), srgb(it), srgb(it), 255];
        let draw = |pixel: &dyn Fn(f32, f32) -> [u8; 4]| Image {
            width: SIZE,
            height: SIZE,
            pixels: (0..SIZE * SIZE)
                .map(|it| pixel(((it % SIZE) as f32 + 0.5) / SIZE as f32, ((it / SIZE) as f32 + 0.5) / SIZE as f32))
                .collect(),
        };
        let rim = |x: f32, y: f32| x.min(1.0 - x).min(y.min(1.0 - y));
        Some(match (self.look, self.kind) {
            (look::JOINERY, joinery::PANELLED) => draw(&|x, y| {
                let field = [(0.05, 0.40), (0.44, 0.60), (0.64, 0.95)].into_iter().find(|(from, to)| (*from..*to).contains(&y));
                let deep = field.map_or(0.0, |(from, to)| (y - from).min(to - y).min(x - 0.1).min(0.9 - x));
                grey(if deep <= 0.0 { 0.80 } else if deep < 0.025 { 0.38 } else { 0.95 })
            }),
            (look::JOINERY, joinery::LOUVRES) => draw(&|x, y| {
                let slat = (y * 16.0).fract();
                grey(if rim(x, y) < 0.06 { 0.95 } else { 0.95 - 0.7 * ((slat - 0.6) / 0.4).max(0.0) })
            }),
            (look::JOINERY, _) => draw(&|x, y| {
                if rim(x, y) < 0.055 { grey(0.95) } else { [30, 36, 40, 255] }
            }),
            (look::CLOTH, 1) => draw(&|x, y| {
                let odd = |it: f32| (it * 8.0) as u32 % 2;
                grey([0.60, 0.20, 0.02][(odd(x) + odd(y)) as usize])
            }),
            (look::CLOTH, 2) => draw(&|x, _| grey(if x < 0.5 { 1.0 } else { 0.45 })),
            // One plate of a statue: a patina in patches, and a seam around it.
            (look::COPPER, _) => draw(&|x, y| {
                let wave = |a: f32, b: f32| (a * TAU).sin() * (b * TAU).cos();
                let patina = 0.86 + 0.07 * wave(x, y + 0.3) + 0.05 * wave(2.0 * x + 0.4, 3.0 * y);
                grey(if rim(x, y) < 0.012 { 0.45 } else { patina })
            }),
            _ => return None,
        })
    }

    /// Where a corner lies in the picture of a file.
    fn place(self, corner: &Corner) -> [f32; 2] {
        let [x, y] = corner.uv;
        if let Some(index) = self.ground() {
            let metres = MATERIALS[index].near.metres;
            return [x / metres, y / metres];
        }
        match self.look {
            look::JOINERY => {
                let pane = joinery::pane([corner.look[1], corner.look[2], corner.look[3]]);
                [x / pane[0], y / pane[1]]
            }
            // Eight squares of the chequered one, and two stripes.
            look::CLOTH if self.kind == 1 => [x / 0.6, y / 0.6],
            look::CLOTH => [x / 0.5, y / 0.5],
            look::COPPER => [x / 2.4, y / 1.6],
            _ => match self.scan() {
                Some((_, metres)) => [x / metres, y / metres],
                None => [x, y],
            },
        }
    }

    fn described(self, picture: Option<usize>, normals: Option<usize>) -> Value {
        let mut value = json!({
            "name": self.name(),
            "pbrMetallicRoughness": { "metallicFactor": 0.0, "roughnessFactor": self.roughness() },
            "doubleSided": true,
        });
        if let Some(index) = picture {
            value["pbrMetallicRoughness"]["baseColorTexture"] = json!({ "index": index });
        }
        if let Some(index) = normals {
            value["normalTexture"] = json!({ "index": index });
        }
        if self.look == look::LAMP {
            value["emissiveFactor"] = json!([1.0, 0.75, 0.42]);
        }
        value
    }
}

/// What belongs to one material in one level of a square.
#[derive(Default)]
struct Patch {
    places: Vec<[f32; 3]>,
    normals: Vec<[i8; 4]>,
    uvs: Vec<[f32; 2]>,
    colours: Vec<[u8; 4]>,
    triangles: Vec<u32>,
}

impl Patch {
    fn add(&mut self, corner: &Corner, stuff: Stuff, origin: Vec3, ground: bool) -> u32 {
        // Whoever has a picture gets back what that is brighter than it should be.
        let share = if stuff.scan().is_some() {
            2.0 / LIFT
        } else if ground && stuff.ground().is_some() {
            LIFT
        } else {
            1.0
        };
        let [r, g, b, _] = corner.tint;
        let colour = [r, g, b].map(|it| ((linear(it) * share).min(1.0) * 255.0).round() as u8);
        let [x, y, z, _] = corner.normal;
        self.places.push((Vec3::from(corner.position) - origin).to_array());
        self.normals.push([x, y, z, 0]);
        self.uvs.push(stuff.place(corner));
        // Signs and shelves show their pictures as they are.
        let plain = matches!(stuff.look, look::SIGN | look::SHELVES);
        self.colours.push(if plain { [255; 4] } else { [colour[0], colour[1], colour[2], 255] });
        self.places.len() as u32 - 1
    }

    /// A cable as two ribbons that cross each other.
    fn hang(&mut self, cable: &Cable, origin: Vec3) {
        const PARTS: u32 = 6;
        let span = cable.to - cable.from;
        let aside = span.cross(Vec3::Y).normalize_or(Vec3::X);
        let half = cable.radius.max(0.011);
        for across in [aside, Vec3::Y] {
            let first = self.places.len() as u32;
            for step in 0..=PARTS {
                let t = step as f32 / PARTS as f32;
                let at = cable.from + span * t - Vec3::Y * cable.sag * 4.0 * t * (1.0 - t);
                for side in [-1.0, 1.0] {
                    self.places.push((at + across * side * half - origin).to_array());
                    self.normals.push([0, 127, 0, 0]);
                    self.uvs.push([0.0; 2]);
                    self.colours.push([5, 5, 6, 255]);
                }
            }
            for step in 0..PARTS {
                let [a, b, c, d] = [0, 1, 2, 3].map(|it| first + 2 * step + it);
                self.triangles.extend([a, b, c, b, d, c]);
            }
        }
    }
}

/// Everything in a square, by its material.
fn patches(settled: &Settled, detail: Detail, square: (i32, i32), origin: Vec3, ground: bool) -> BTreeMap<Stuff, Patch> {
    let mut all: BTreeMap<Stuff, Patch> = BTreeMap::new();
    let count = (SIDE / Settled::side(detail)) as i32;
    for z in 0..count {
        for x in 0..count {
            let mesh = settled.mesh(detail, (square.0 * count + x, square.1 * count + z));
            // All corners of a triangle look the same.
            let known: Vec<(Stuff, u32)> = (mesh.corners.iter())
                .map(|corner| {
                    let stuff = Stuff::of(corner);
                    (stuff, all.entry(stuff).or_default().add(corner, stuff, origin, ground))
                })
                .collect();
            for triangle in mesh.indices.chunks_exact(3).chain(mesh.small.chunks_exact(3)) {
                let (stuff, _) = known[triangle[0] as usize];
                let corners = triangle.iter().map(|it| known[*it as usize].1);
                all.get_mut(&stuff).expect("it was just added").triangles.extend(corners);
            }
        }
    }
    all.retain(|_, patch| !patch.triangles.is_empty());
    all
}

/// Where the pictures of walls and roofs are, if the library has been made.
pub fn pictures() -> Option<std::path::PathBuf> {
    let pack = studio_assets::library_folder().join(studio_assets::town::FILE);
    pack.is_file().then_some(pack)
}

/// Lists where every square belongs, for programs that put them together.
pub fn write_places(folder: &Path, tiles: &[Tile]) -> Result<(), String> {
    let places: Vec<Value> = tiles
        .iter()
        .map(|it| json!({ "file": it.file, "position": it.origin.to_array(), "min": it.low.to_array(), "max": it.high.to_array(), "triangles": it.triangles }))
        .collect();
    let path = folder.join("places.json");
    let text = serde_json::to_string_pretty(&places).expect("it is plain data");
    fs::write(&path, text).map_err(|error| format!("{}: {error}", path.display()))
}

/// Writes the squares of a settled world into a folder, and the pictures that
/// they use from the library's pack. Without one they only have colours.
pub fn write(folder: &Path, settled: &Settled, pack: Option<&Path>) -> Result<Vec<Tile>, String> {
    let problem = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    if folder.exists() {
        fs::remove_dir_all(folder).map_err(|error| problem(folder, error))?;
    }
    let pictures = folder.join("textures");
    fs::create_dir_all(&pictures).map_err(|error| problem(&pictures, error))?;

    // Cables hang in the square of their middle.
    let mut cables: BTreeMap<(i32, i32), Vec<&Cable>> = BTreeMap::new();
    for cable in &settled.cables {
        let middle = 0.5 * (cable.from + cable.to);
        let cell = (vec2(middle.x, middle.z) / SIDE).floor().as_ivec2();
        cables.entry((cell.x, cell.y)).or_default().push(cable);
    }
    let mut squares: BTreeSet<(i32, i32)> = cables.keys().copied().collect();
    squares.extend(settled.squares(Detail::Distant).keys());
    let waiting = Mutex::new(squares.into_iter().collect::<Vec<_>>());
    let workers = std::thread::available_parallelism().map_or(2, |it| it.get()).clamp(1, 4);
    let made = std::thread::scope(|scope| {
        let jobs: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut made = Vec::new();
                    loop {
                        let Some(square) = waiting.lock().expect("no other thread panics").pop() else {
                            return Ok(made);
                        };
                        let own = cables.get(&square).map_or(&[][..], Vec::as_slice);
                        made.extend(write_square(folder, settled, square, own, pack.is_some())?);
                    }
                })
            })
            .collect();
        jobs.into_iter()
            .map(|job| job.join().expect("squares can be written"))
            .collect::<Result<Vec<_>, String>>()
    })?;
    let mut tiles = Vec::new();
    let mut used = BTreeSet::new();
    for (tile, stuff) in made.into_iter().flatten() {
        tiles.push(tile);
        used.extend(stuff);
    }
    tiles.sort_by(|a, b| a.name.cmp(&b.name));
    if let Some(pack) = pack {
        write_pictures(&pictures, pack, &used)?;
    }
    Ok(tiles)
}

type Made = Option<(Tile, Vec<Stuff>)>;

fn write_square(folder: &Path, settled: &Settled, square: (i32, i32), cables: &[&Cable], pictured: bool) -> Result<Made, String> {
    let middle = (vec2(square.0 as f32, square.1 as f32) + 0.5) * SIDE;
    let level = settled.squares(Detail::Distant).get(&square).map_or(0.0, |it| it.low.y);
    let origin = vec3(middle.x, level.round(), middle.y);
    let mut bytes: Vec<u8> = Vec::new();
    let (mut views, mut accessors) = (Vec::new(), Vec::new());
    let (mut meshes, mut nodes) = (Vec::new(), Vec::new());
    let mut stuffs: Vec<Stuff> = Vec::new();
    let mut triangles = [0; LEVELS.len()];
    let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
    let ground = pictured && studio_assets::library_folder().join(ground::FILE).is_file();
    for (index, detail) in LEVELS.into_iter().enumerate() {
        let mut all = patches(settled, detail, square, origin, ground);
        if index <= 1 && !cables.is_empty() {
            let patch = all.entry(CABLE).or_default();
            cables.iter().for_each(|cable| patch.hang(cable, origin));
        }
        let mut primitives = Vec::new();
        for (stuff, patch) in &all {
            let count = patch.places.len();
            let (near, far) = patch.places.iter().fold((Vec3::MAX, Vec3::MIN), |(near, far), at| {
                (near.min(Vec3::from(*at)), far.max(Vec3::from(*at)))
            });
            (low, high) = (low.min(near + origin), high.max(far + origin));
            triangles[index] += patch.triangles.len() / 3;
            // 5120 are signed bytes, 5121 bytes, 5125 whole numbers, 5126 floats.
            let mut add = |contents: &[u8], target: u32, about: Value| {
                views.push(json!({ "buffer": 0, "byteOffset": bytes.len(), "byteLength": contents.len(), "target": target }));
                bytes.extend(contents);
                let mut about = about;
                about["bufferView"] = (views.len() - 1).into();
                accessors.push(about);
                accessors.len() - 1
            };
            let places = json!({ "componentType": 5126, "type": "VEC3", "count": count, "min": near.to_array(), "max": far.to_array() });
            let position = add(bytemuck::cast_slice(&patch.places), 34962, places);
            let normal = add(bytemuck::cast_slice(&patch.normals), 34962, json!({ "componentType": 5120, "normalized": true, "type": "VEC3", "count": count }));
            let uv = add(bytemuck::cast_slice(&patch.uvs), 34962, json!({ "componentType": 5126, "type": "VEC2", "count": count }));
            let colour = add(bytemuck::cast_slice(&patch.colours), 34962, json!({ "componentType": 5121, "normalized": true, "type": "VEC4", "count": count }));
            let indices = add(bytemuck::cast_slice(&patch.triangles), 34963, json!({ "componentType": 5125, "type": "SCALAR", "count": patch.triangles.len() }));
            let material = stuffs.iter().position(|it| it == stuff).unwrap_or_else(|| {
                stuffs.push(*stuff);
                stuffs.len() - 1
            });
            primitives.push(json!({
                "attributes": { "POSITION": position, "NORMAL": normal, "TEXCOORD_0": uv, "COLOR_0": colour },
                "indices": indices, "material": material,
            }));
        }
        if !primitives.is_empty() {
            let name = format!("LOD{index}");
            nodes.push(json!({ "name": name, "mesh": meshes.len() }));
            meshes.push(json!({ "name": name, "primitives": primitives }));
        }
    }
    if nodes.is_empty() {
        return Ok(None);
    }
    // Normals take three bytes of every four.
    for accessor in accessors.iter().filter(|it| it["componentType"] == 5120) {
        views[accessor["bufferView"].as_u64().expect("it was just written") as usize]["byteStride"] = 4.into();
    }

    let mut images = Vec::new();
    let mut picture = |name: String| {
        images.push(json!({ "uri": format!("textures/{}", name.replace(' ', "%20")) }));
        images.len() - 1
    };
    let materials: Vec<Value> = (stuffs.iter())
        .map(|stuff| {
            let own = (pictured && (stuff.pictured() || (ground && stuff.ground().is_some()))).then(|| picture(format!("{}.jpg", stuff.name())));
            let relief = stuff.scan().is_some_and(|(layer, _)| layer < studio_assets::town::RELIEFS);
            let normals = (pictured && relief).then(|| picture(format!("{} normals.png", stuff.name())));
            stuff.described(own, normals)
        })
        .collect();
    let textures: Vec<Value> = (0..images.len()).map(|it| json!({ "source": it })).collect();
    let name = format!("Town {} {}", square.0, square.1);
    let mut document = json!({
        "asset": { "version": "2.0", "generator": "Terrain Studio" },
        "extensionsUsed": ["KHR_mesh_quantization"],
        "extensionsRequired": ["KHR_mesh_quantization"],
        "scene": 0,
        "scenes": [{ "name": name, "nodes": (0..nodes.len()).collect::<Vec<_>>() }],
        "nodes": nodes,
        "meshes": meshes,
        "materials": materials,
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{ "uri": format!("{}.bin", name.replace(' ', "%20")), "byteLength": bytes.len() }],
    });
    if !images.is_empty() {
        document["images"] = images.into();
        document["textures"] = textures.into();
    }
    let file = format!("{name}.gltf");
    for (path, contents) in [(folder.join(format!("{name}.bin")), bytes), (folder.join(&file), document.to_string().into_bytes())] {
        fs::write(&path, contents).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    Ok(Some((Tile { name, file, origin, low, high, triangles }, stuffs)))
}

/// The pictures of all materials that were used.
fn write_pictures(folder: &Path, pack: &Path, used: &BTreeSet<Stuff>) -> Result<(), String> {
    let mut library = Pictures::open(pack)?;
    let path = studio_assets::library_folder().join(ground::FILE);
    let mut ground = path.is_file().then(|| studio_assets::Pack::<ground::GroundIndex>::open(&path)).transpose()?;
    for stuff in used {
        let name = stuff.name();
        let scan = stuff.scan().map(|it| it.0);
        let layer = if stuff.look == look::SIGN { Some(studio_assets::town::RELIEFS + stuff.kind as usize) } else { scan };
        let mut image = if let (Some(index), Some(pack)) = (stuff.ground(), &mut ground) {
            // Normalize the scan so the mesh tint still sets the average colour.
            let side = pack.about.side;
            let material = &pack.about.materials[index];
            let average = material.colour;
            let block = 2 * material.near.0 as usize;
            let data = pack.read(block)?;
            let format = studio_assets::Format::Colour;
            let mut image = studio_assets::decompress(&data[..format.size(side, side)], format, side, side);
            for pixel in &mut image.pixels {
                for (channel, mean) in pixel[..3].iter_mut().zip(average) {
                    *channel = srgb((linear(*channel) / (mean.max(0.01) * LIFT)).min(1.0));
                }
            }
            image
        } else {
            match (stuff.drawn(), layer) {
                (Some(drawn), _) => drawn,
                (None, Some(layer)) => library.colours(layer)?,
                (None, None) => continue,
            }
        };
        if scan.is_some_and(|it| it < studio_assets::town::RELIEFS) {
            for pixel in &mut image.pixels {
                for value in &mut pixel[..3] {
                    *value = srgb((linear(*value) * LIFT).min(1.0));
                }
            }
        }
        let path = folder.join(format!("{name}.jpg"));
        let problem = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
        let rgb: Vec<u8> = image.pixels.iter().flat_map(|it| [it[0], it[1], it[2]]).collect();
        let encoder = jpeg_encoder::Encoder::new_file(&path, 90).map_err(|error| problem(&error))?;
        encoder
            .encode(&rgb, image.width as u16, image.height as u16, jpeg_encoder::ColorType::Rgb)
            .map_err(|error| problem(&error))?;
        if let Some(layer) = scan.filter(|it| *it < studio_assets::town::RELIEFS) {
            library.normals(layer)?.write_for_viewing(&folder.join(format!("{name} normals.png")))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;
    use studio_core::{HeightField, Id, Network, Road, RoadKind, RoadPoint, Scene, Town};

    #[test]
    fn a_town_can_be_read_back() {
        let mut scene = Scene::new(1024.0);
        let points = [-90.0, 90.0].map(|x| RoadPoint { place: vec2(x, 20.0), height: 10.0, bridge: false, tunnel: false });
        scene.roads = vec![Road { id: Id(901), ..Road::new(RoadKind::Street, points.to_vec()) }];
        scene.towns = vec![Town { id: Id(903), ..Town::new("Desa", Vec2::ZERO, 90.0) }];
        let ground = HeightField::new(1024.0, 1025, vec![10.0; 1025 * 1025]);
        let settled = Settled::new(&scene, &Network::of(&scene), &ground, &[]);
        assert!(settled.lots.len() > 10);
        let folder = std::env::temp_dir().join(format!("terrain-studio-houses-{}", std::process::id()));
        let tiles = write(&folder, &settled, None).unwrap();
        // The origin of the world is a corner of four squares.
        assert_eq!(tiles.len(), 4);
        for tile in &tiles {
            let [near, middle, far, distant] = tile.triangles;
            assert!(near > middle && middle > far && far > distant && distant > 0, "{:?}", tile.triangles);
            assert!(tile.low.y > 5.0 && tile.high.y < 60.0);
            let model: Value = serde_json::from_str(&fs::read_to_string(folder.join(&tile.file)).unwrap()).unwrap();
            let bytes = fs::read(folder.join(format!("{}.bin", tile.name))).unwrap();
            assert_eq!(model["buffers"][0]["byteLength"], bytes.len());
            assert_eq!(model["nodes"].as_array().unwrap().len(), LEVELS.len());
            let views = model["bufferViews"].as_array().unwrap();
            let size = |it: &Value| it["byteLength"].as_u64().unwrap() as usize;
            assert_eq!(views.iter().map(size).sum::<usize>(), bytes.len());
            // Every triangle has corners that are there.
            for mesh in model["meshes"].as_array().unwrap() {
                for primitive in mesh["primitives"].as_array().unwrap() {
                    let accessor = |it: &Value| &model["accessors"][it.as_u64().unwrap() as usize];
                    let corners = accessor(&primitive["attributes"]["POSITION"])["count"].as_u64().unwrap() as u32;
                    let view = &views[accessor(&primitive["indices"])["bufferView"].as_u64().unwrap() as usize];
                    let from = view["byteOffset"].as_u64().unwrap() as usize;
                    let indices: Vec<u32> = bytes[from..from + size(view)].chunks_exact(4).map(|it| u32::from_le_bytes(it.try_into().unwrap())).collect();
                    assert!(indices.iter().all(|it| *it < corners));
                }
            }
        }
        fs::remove_dir_all(folder).unwrap();
    }
}
