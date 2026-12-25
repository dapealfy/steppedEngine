//! Reads models that others have made, from glTF, GLB and OBJ files.

use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use base64::Engine;
use glam::{Mat4, Vec2, Vec3, vec2, vec3};

use crate::Image;

/// A model the way its file describes it. Y is up, and lengths are metres.
#[derive(Default)]
pub struct Model {
    pub pieces: Vec<Piece>,
    pub materials: Vec<Material>,
}

/// Triangles that share a material.
#[derive(Clone)]
pub struct Piece {
    /// Name of the object they belong to.
    pub name: String,
    /// Where that object stands in the file.
    pub origin: Vec3,
    pub places: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub uvs: Vec<Vec2>,
    pub triangles: Vec<u32>,
    pub material: usize,
}

#[derive(Clone)]
pub struct Material {
    pub name: String,
    pub colour: Option<Image>,
    /// Multiplies the picture, in linear light.
    pub tint: Vec3,
    pub normals: Option<Image>,
    pub roughness: f32,
    pub metal: f32,
    /// How little light reaches each place in red, and what multiplies the roughness
    /// and the metal in green and blue.
    pub surface: Option<Image>,
    /// Whether the picture has holes.
    pub holes: bool,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            name: String::new(),
            colour: None,
            tint: Vec3::ONE,
            normals: None,
            roughness: 0.8,
            metal: 0.0,
            surface: None,
            holes: false,
        }
    }
}

impl Model {
    /// More triangles than this can't be meant for a landscape.
    const MOST: usize = 5_000_000;

    pub fn read(path: &Path) -> Result<Self, String> {
        let kind = path.extension().unwrap_or_default().to_ascii_lowercase();
        let model = match kind.to_str() {
            Some("gltf" | "glb") => from_gltf(path)?,
            Some("obj") => from_obj(path)?,
            _ => return Err("only glTF, GLB and OBJ files can be imported".into()),
        };
        let triangles: usize = model.pieces.iter().map(|it| it.triangles.len() / 3).sum();
        if triangles == 0 {
            return Err("there are no triangles in it".into());
        }
        if triangles > Self::MOST {
            return Err(format!(
                "it has {triangles} triangles, more than {}",
                Self::MOST
            ));
        }
        let finite = |piece: &Piece| piece.places.iter().all(|place| place.is_finite());
        if !model.pieces.iter().all(finite) {
            return Err("some of its corners are nowhere".into());
        }
        Ok(model)
    }
}

/// Reads a file that a model names. It has to lie beside the model or in a
/// folder below, so that a model can't reach anything else on the disk.
fn linked(folder: &Path, name: &str) -> Result<Vec<u8>, String> {
    if let Some(data) = name.strip_prefix("data:") {
        let (_, text) = data
            .split_once(";base64,")
            .ok_or("it holds data of an unknown kind")?;
        let decoded = base64::engine::general_purpose::STANDARD.decode(text);
        return decoded.map_err(|error| error.to_string());
    }
    let path = PathBuf::from(unescaped(name).replace('\\', "/"));
    let inside = path
        .components()
        .all(|it| matches!(it, Component::Normal(_) | Component::CurDir));
    if !inside || name.contains("://") {
        return Err(format!("it refers to {name}, which is outside its folder"));
    }
    fs::read(folder.join(path)).map_err(|error| format!("{name}: {error}"))
}

/// Turns %20 and the like back into characters.
fn unescaped(name: &str) -> String {
    let bytes = name.as_bytes();
    let mut result = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let code = name
            .get(at + 1..at + 3)
            .filter(|_| bytes[at] == b'%')
            .and_then(|code| u8::from_str_radix(code, 16).ok());
        result.push(code.unwrap_or(bytes[at]));
        at += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&result).into_owned()
}

fn from_gltf(path: &Path) -> Result<Model, String> {
    let folder = path.parent().unwrap_or(Path::new(""));
    let gltf::Gltf { document, mut blob } =
        gltf::Gltf::open(path).map_err(|error| error.to_string())?;
    let mut buffers = Vec::new();
    for buffer in document.buffers() {
        let bytes = match buffer.source() {
            gltf::buffer::Source::Bin => blob.take().ok_or("its binary part is missing")?,
            gltf::buffer::Source::Uri(uri) => linked(folder, uri)?,
        };
        if bytes.len() < buffer.length() {
            return Err("its data ends too early".into());
        }
        buffers.push(bytes);
    }
    let image = |texture: gltf::Texture<'_>| {
        let bytes = match texture.source().source() {
            gltf::image::Source::View { view, .. } => {
                let range = view.offset()..view.offset() + view.length();
                let bytes = buffers[view.buffer().index()].get(range);
                bytes.ok_or("a picture in it ends too early")?.to_vec()
            }
            gltf::image::Source::Uri { uri, .. } => linked(folder, uri)?,
        };
        Image::decode(&bytes)
    };

    let mut model = Model::default();
    for material in document.materials() {
        let surface = material.pbr_metallic_roughness();
        // Older files have another way to say what something is made of.
        let older = material.pbr_specular_glossiness();
        let [r, g, b, _] = older.as_ref().map_or_else(|| surface.base_color_factor(), |it| it.diffuse_factor());
        let colour = match &older {
            Some(it) => it.diffuse_texture(),
            None => surface.base_color_texture(),
        };
        let colour = colour.map(|it| image(it.texture()));
        let normals = material.normal_texture().map(|it| image(it.texture()));
        let rough = surface.metallic_roughness_texture().map(|it| it.texture());
        let shade = material.occlusion_texture().map(|it| it.texture());
        // Both often lie in the same picture. Without the second, its red means nothing.
        let same = rough.as_ref().zip(shade.as_ref()).is_some_and(|(a, b)| a.source().index() == b.source().index());
        let mut finish = rough.map(&image).transpose()?;
        if !same && let Some(finish) = &mut finish {
            finish.pixels.iter_mut().for_each(|it| it[0] = 255);
        }
        model.materials.push(Material {
            name: material.name().unwrap_or_default().into(),
            colour: colour.transpose()?,
            tint: vec3(r, g, b),
            normals: normals.transpose()?,
            roughness: older.as_ref().map_or_else(|| surface.roughness_factor(), |it| 1.0 - it.glossiness_factor()),
            metal: if older.is_some() { 0.0 } else { surface.metallic_factor() },
            surface: finish,
            holes: material.alpha_mode() != gltf::material::AlphaMode::Opaque,
        });
    }
    // Triangles without a material get a plain one.
    model.materials.push(Material::default());

    let scene = document
        .default_scene()
        .or_else(|| document.scenes().next());
    let mut open: Vec<(gltf::Node<'_>, Mat4)> = match &scene {
        Some(scene) => scene.nodes().map(|node| (node, Mat4::IDENTITY)).collect(),
        None => return Err("there is no scene in it".into()),
    };
    let plain = model.materials.len() - 1;
    while let Some((node, outer)) = open.pop() {
        let matrix = outer * Mat4::from_cols_array_2d(&node.transform().matrix());
        open.extend(node.children().map(|child| (child, matrix)));
        let Some(mesh) = node.mesh() else { continue };
        for primitive in mesh.primitives() {
            if primitive.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let reader = primitive.reader(|buffer| buffers.get(buffer.index()).map(Vec::as_slice));
            let Some(places) = reader.read_positions() else {
                continue;
            };
            let places: Vec<Vec3> = places
                .map(|at| matrix.transform_point3(at.into()))
                .collect();
            let mut triangles: Vec<u32> = match reader.read_indices() {
                Some(indices) => indices.into_u32().collect(),
                None => (0..places.len() as u32).collect(),
            };
            triangles.truncate(triangles.len() / 3 * 3);
            if triangles
                .iter()
                .any(|&index| index as usize >= places.len())
            {
                return Err("a triangle in it has no corners".into());
            }
            if matrix.determinant() < 0.0 {
                // A mirrored object would be inside out.
                triangles.chunks_exact_mut(3).for_each(|it| it.swap(1, 2));
            }
            let turn = matrix.inverse().transpose();
            let normals = match reader.read_normals() {
                Some(normals) => normals
                    .map(|normal| turn.transform_vector3(normal.into()).normalize_or(Vec3::Y))
                    .collect(),
                None => smooth(&places, &triangles),
            };
            let uvs = match reader.read_tex_coords(0) {
                Some(uvs) => uvs.into_f32().map(Vec2::from).collect(),
                None => vec![Vec2::ZERO; places.len()],
            };
            if normals.len() != places.len() || uvs.len() != places.len() {
                return Err("its corners are incomplete".into());
            }
            model.pieces.push(Piece {
                name: node.name().unwrap_or_default().into(),
                origin: matrix.w_axis.truncate(),
                places,
                normals,
                uvs,
                triangles,
                material: primitive.material().index().unwrap_or(plain),
            });
        }
    }
    Ok(model)
}

/// Normals for a mesh that comes without any.
pub fn smooth(places: &[Vec3], triangles: &[u32]) -> Vec<Vec3> {
    let mut normals = vec![Vec3::ZERO; places.len()];
    for triangle in triangles.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|i| places[triangle[i] as usize]);
        let facing = (b - a).cross(c - a);
        for &index in triangle {
            normals[index as usize] += facing;
        }
    }
    let unit = |normal: Vec3| normal.normalize_or(Vec3::Y);
    normals.into_iter().map(unit).collect()
}

fn from_obj(path: &Path) -> Result<Model, String> {
    let folder = path.parent().unwrap_or(Path::new(""));
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let text = String::from_utf8_lossy(&bytes);
    let mut model = Model::default();
    model.materials.push(Material::default());
    let mut known: HashMap<String, usize> = HashMap::new();
    let (mut places, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
    let mut name = String::new();
    let mut material = 0;
    // Pieces by object and material, and the corners each of them has so far.
    let mut pieces: HashMap<(String, usize), usize> = HashMap::new();
    let mut corners: Vec<HashMap<[i64; 3], u32>> = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let wrong = || format!("line {} makes no sense: {line}", number + 1);
        let mut words = line.split_whitespace();
        let kind = words.next().unwrap_or_default();
        let rest: Vec<&str> = words.collect();
        let numbers = |count: usize| -> Result<Vec<f32>, String> {
            let parsed = rest.iter().take(count).map(|word| word.parse::<f32>());
            let parsed = parsed.collect::<Result<Vec<_>, _>>().map_err(|_| wrong())?;
            if parsed.len() < count {
                Err(wrong())
            } else {
                Ok(parsed)
            }
        };
        match kind {
            "v" => places.push(Vec3::from_slice(&numbers(3)?)),
            "vn" => normals.push(Vec3::from_slice(&numbers(3)?)),
            "vt" => {
                let uv = numbers(2)?;
                // OBJ counts from the bottom of a picture.
                uvs.push(vec2(uv[0], 1.0 - uv[1]));
            }
            "o" | "g" => name = rest.join(" "),
            "mtllib" => {
                for (title, made) in read_mtl(folder, &rest.join(" "))? {
                    known.insert(title, model.materials.len());
                    model.materials.push(made);
                }
            }
            "usemtl" => material = known.get(&rest.join(" ")).copied().unwrap_or(0),
            "f" => {
                let index = *pieces.entry((name.clone(), material)).or_insert_with(|| {
                    corners.push(HashMap::new());
                    model.pieces.push(Piece {
                        name: name.clone(),
                        origin: Vec3::ZERO,
                        places: Vec::new(),
                        normals: Vec::new(),
                        uvs: Vec::new(),
                        triangles: Vec::new(),
                        material,
                    });
                    model.pieces.len() - 1
                });
                let mut polygon = Vec::with_capacity(rest.len());
                for word in &rest {
                    let mut key = [0_i64; 3];
                    for (slot, part) in key.iter_mut().zip(word.split('/')) {
                        if !part.is_empty() {
                            *slot = part.parse().map_err(|_| wrong())?;
                        }
                    }
                    // Negative numbers count back from the latest.
                    let lengths = [places.len(), uvs.len(), normals.len()];
                    for (slot, length) in key.iter_mut().zip(lengths) {
                        if *slot < 0 {
                            *slot += length as i64 + 1;
                        }
                    }
                    let at = |slot: i64| usize::try_from(slot - 1).ok();
                    let place = at(key[0]).and_then(|it| places.get(it)).ok_or_else(wrong)?;
                    let piece = &mut model.pieces[index];
                    polygon.push(*corners[index].entry(key).or_insert_with(|| {
                        piece.places.push(*place);
                        let uv = at(key[1]).and_then(|it| uvs.get(it)).copied();
                        piece.uvs.push(uv.unwrap_or_default());
                        let normal = at(key[2]).and_then(|it| normals.get(it)).copied();
                        piece.normals.push(normal.unwrap_or_default());
                        piece.places.len() as u32 - 1
                    }));
                }
                for pair in polygon.windows(2).skip(1) {
                    model.pieces[index]
                        .triangles
                        .extend([polygon[0], pair[0], pair[1]]);
                }
            }
            _ => {}
        }
    }
    for piece in &mut model.pieces {
        if piece.normals.contains(&Vec3::ZERO) {
            piece.normals = smooth(&piece.places, &piece.triangles);
        }
    }
    Ok(model)
}

/// The materials of an OBJ file. If their file is missing, the model is plain.
fn read_mtl(folder: &Path, file: &str) -> Result<Vec<(String, Material)>, String> {
    let Ok(bytes) = linked(folder, file) else {
        return Ok(Vec::new());
    };
    let text = String::from_utf8_lossy(&bytes);
    let mut materials: Vec<(String, Material)> = Vec::new();
    for line in text.lines() {
        let (kind, rest) = line
            .trim()
            .split_once(char::is_whitespace)
            .unwrap_or_default();
        if kind == "newmtl" {
            materials.push((rest.trim().into(), Material::default()));
            continue;
        }
        let Some((_, material)) = materials.last_mut() else {
            continue;
        };
        // Options come before the name of a picture.
        let picture = || {
            let file = rest.split_whitespace().last().unwrap_or_default();
            linked(folder, file).and_then(|bytes| Image::decode(&bytes))
        };
        match kind {
            "Kd" => {
                let numbers: Vec<f32> = rest.split_whitespace().flat_map(str::parse).collect();
                if let [r, g, b, ..] = numbers[..] {
                    material.tint = vec3(r, g, b);
                }
            }
            "map_Kd" => material.colour = Some(picture()?),
            "map_Bump" | "map_bump" | "norm" | "bump" => material.normals = picture().ok(),
            "map_d" => material.holes = true,
            _ => {}
        }
    }
    Ok(materials)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = format!("terrain-studio-model-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn an_obj_becomes_triangles() {
        let folder = folder("obj");
        let path = folder.join("roof.obj");
        fs::write(folder.join("a.mtl"), "newmtl red\nKd 0.8 0.1 0.1\n").unwrap();
        let text = "mtllib a.mtl\no Roof\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvt 0 0\nusemtl red\nf 1/1 2/1 3/1 4/1\nf -4 -3 -2\n";
        fs::write(&path, text).unwrap();
        let model = Model::read(&path).unwrap();
        assert_eq!(model.pieces.len(), 1);
        let piece = &model.pieces[0];
        assert_eq!((piece.name.as_str(), piece.triangles.len()), ("Roof", 9));
        assert_eq!(model.materials[piece.material].tint, vec3(0.8, 0.1, 0.1));
        assert!(piece.normals.iter().all(|it| it.abs_diff_eq(Vec3::Z, 1e-6)));
        assert_eq!(piece.uvs[0], vec2(0.0, 1.0));

        for bad in ["v 1 2\nf 1 1 1\n", "v 0 0 0\nf 1 2 3\n", "nothing\n"] {
            fs::write(&path, bad).unwrap();
            assert!(Model::read(&path).is_err(), "{bad}");
        }
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn models_reach_nothing_outside_their_folder() {
        let folder = folder("links");
        fs::write(folder.join("a b.bin"), b"data").unwrap();
        assert_eq!(linked(&folder, "a%20b.bin").unwrap(), b"data");
        assert_eq!(
            linked(&folder, "data:text/plain;base64,aGk=").unwrap(),
            b"hi"
        );
        for bad in [
            "../a",
            "/etc/hosts",
            "%2e%2e/a",
            "https://example.com/a",
            "..\\a",
        ] {
            let refused = linked(&folder, bad).unwrap_err();
            assert!(refused.contains("outside"), "{bad}: {refused}");
        }
        fs::remove_dir_all(folder).unwrap();
    }
}
