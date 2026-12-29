//! Packs what the scripts in scripts/character have written: a mesh on bones in one
//! file, and how the bones move in another one beside it.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::ops::Range;
use std::path::{Path, PathBuf};

use glam::{Quat, Vec3, Vec4};
use gltf::animation::util::ReadOutputs;
use gltf::mesh::Mode;
use meshopt::{SimplifyOptions, SimplifyVertex};

use serde::Deserialize;

use super::even;
use super::moves::{Held, Kind, Moves, Take, Way};
use super::{Bone, Carried, Carry, Corner, Entry, FROM_HEM, FURTHEST, Joint, LEVELS, Model, Rig, SHAPES, SIDE, THICKEST, stuff};
use crate::{Content, Format, Image, PackWriter, compress};

mod denser;
mod drape;
mod outfits;

use drape::Hangs;
pub use outfits::prepare as prepare_wardrobe;

/// How far each version may be off: in metres, in the direction that a surface
/// faces, in pixels of the skin, and in the share that a bone has in a place. All but
/// the first count for triangles with sides as long as the last number says, in metres:
/// larger ones may be off by less, and smaller ones by more.
const MAY_BE_OFF: [[f32; 5]; LEVELS] = [
    [0.0003, 0.10, 1.5, 0.03, 0.003],
    [0.0011, 0.28, 4.0, 0.08, 0.010],
    [0.0040, 0.60, 14.0, 0.20, 0.025],
    [0.0130, 0.90, 60.0, 0.45, 0.060],
];

/// Bones with one of these in their names carry the skin that is seen from one metre. The finest
/// version keeps all of it: long thin triangles look like scars in light from the side.
const CLOSE: [&str; 3] = ["Head", "Neck", "Hand"];

/// How many pixels of the skin a metre has as a rule, and at how many a triangle must
/// reach across the picture.
const USUAL: f32 = 1000.0;
const TORN: f32 = 6000.0;

/// How bright hair is counts so much less than where a corner lies in the picture.
const BRIGHTNESS: f32 = 0.006;

/// Of every so many hairs one is left, with so many places along it. The others make
/// up for the missing ones by being thicker.
type Thinning = (usize, usize);

fn thinning(kind: u8, level: usize) -> Option<Thinning> {
    let all = match kind {
        stuff::CURLS => [Some((1, 20)), Some((4, 11)), Some((12, 7)), Some((40, 5))],
        stuff::FADE => [Some((1, 6)), Some((3, 4)), Some((10, 3)), None],
        stuff::BROWS => [Some((1, 8)), Some((2, 4)), None, None],
        // Further away the picture of the skin is enough.
        _ => [Some((1, 4)), Some((4, 2)), None, None],
    };
    all[level]
}

/// Packs everybody in a folder. What doesn't end in `-moves` is a person. Without a file of moves
/// it is another outfit of somebody else: `kupang-shirt` is what `kupang` wears later on.
pub fn prepare(from: &Path, to: &Path, pictures: Option<&Path>, tell: impl Fn(&str)) -> Result<(), String> {
    let problem = |error: std::io::Error| format!("{}: {error}", from.display());
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    for it in std::fs::read_dir(from).map_err(problem)? {
        let path = it.map_err(problem)?.path();
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        if path.extension().is_some_and(|it| it == "glb") && !name.ends_with("-moves") {
            files.push((name, path));
        }
    }
    // Nobody comes after their other outfits.
    files.sort();
    let mut writer = PackWriter::create(to)?;
    let mut entries: Vec<Entry> = Vec::new();
    for (name, path) in files {
        let body = File::read(&path)?;
        let wearer = if moves_of(&path).exists() { None } else { entries.iter().position(|it| wears(it, &name)) };
        let rig = if wearer.is_some() { Rig { bones: body.bones()?, ..Default::default() } } else { body.rig(&path)? };
        if let Some(wearer) = wearer.filter(|&it| !same(&entries[it].bones, &rig.bones)) {
            return Err(format!("{name} has other bones than {}", entries[wearer].name));
        }
        let skin = body.skin()?;
        if (skin.width, skin.height) != (SIDE, SIDE) {
            return Err(format!("the skin of {name} is not {SIDE} pixels wide and high"));
        }
        let model = body.model(&rig, Some(&skin))?;
        if let Some(folder) = pictures {
            std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
            skin.write_for_viewing(&folder.join(format!("{name}-skin.png")))?;
        }
        let sizes: Vec<String> = model.levels.iter().map(|it| (it.len() / 3).to_string()).collect();
        let seconds = rig.moves.ways.len() as f32 / super::moves::RATE;
        let moves = match wearer {
            Some(wearer) => format!("moves like {}", entries[wearer].name),
            None => format!("{} moves of {seconds:.0} s", rig.moves.takes.len()),
        };
        let counts = format!("{} corners, {} of them in the face", model.corners.len(), model.faces.len());
        tell(&format!("{name}: {} triangles, {counts}, {moves}", sizes.join(", ")));
        let levels = skin.levels(Content::Colour);
        let skin: Vec<u8> = levels.iter().flat_map(|it| compress(it, Format::Colour)).collect();
        entries.push(Entry {
            corners: writer.add(bytemuck::cast_slice(&model.corners))?,
            faces: writer.add(bytemuck::cast_slice(&model.faces))?,
            indices: writer.add(bytemuck::cast_slice(&model.indices))?,
            skin: writer.add(&skin)?,
            ways: writer.add(bytemuck::cast_slice(&rig.moves.ways))?,
            hips: writer.add(bytemuck::cast_slice(&rig.moves.hips))?,
            down: writer.add(bytemuck::cast_slice(&rig.moves.down))?,
            turns: writer.add(bytemuck::cast_slice(&rig.moves.turns))?,
            levels: model.levels,
            bones: if wearer.is_some() { Vec::new() } else { rig.bones },
            takes: rig.moves.takes,
            wearer,
            name,
        });
    }
    writer.finish(entries)
}

/// Where the moves of a person lie.
fn moves_of(path: &Path) -> PathBuf {
    path.with_file_name(format!("{}-moves.glb", path.file_stem().unwrap_or_default().to_string_lossy()))
}

/// Whether this is the name of another outfit of a person who has bones of their own.
fn wears(person: &Entry, name: &str) -> bool {
    person.wearer.is_none() && name.strip_prefix(&person.name).is_some_and(|it| it.starts_with('-'))
}

/// Whether two people have the same bones in the same order, at the same places.
fn same(one: &[Bone], other: &[Bone]) -> bool {
    one.len() == other.len()
        && one.iter().zip(other).all(|(a, b)| {
            let near = a.rest.place.abs_diff_eq(b.rest.place, 1e-4) && a.rest.turn.dot(b.rest.turn).abs() > 0.99999;
            near && a.name == b.name && a.parent == b.parent
        })
}

/// The bones of somebody whose file this is, and the moves from the one beside it.
pub fn rig(path: &Path) -> Result<Rig, String> {
    File::read(path)?.rig(path)
}

/// Bones without a body, and all that is done with them in the same file.
pub(crate) fn only_bones(path: &Path) -> Result<Rig, String> {
    let file = File::read(path)?;
    let bones = file.bones()?;
    let moves = file.moves(&bones)?;
    Ok(Rig { bones, moves })
}

/// An open binary glTF.
struct File {
    name: String,
    document: gltf::Document,
    bytes: Vec<u8>,
}

/// What the file says of a take: what it is good for, and in which of its moments each
/// foot is down, and he is in the air.
#[derive(Deserialize)]
struct About {
    kind: Kind,
    circle: bool,
    down: [Vec<[usize; 2]>; 2],
    air: Option<[usize; 2]>,
    #[serde(default)]
    marks: Vec<(String, usize)>,
    #[serde(default)]
    holds: Vec<Held>,
}

/// Everything solid, or all hairs of one kind, before it is made coarser.
#[derive(Default)]
struct Part {
    corners: Vec<Loose>,
    indices: Vec<u32>,
}

/// A corner with all its numbers as they come.
#[derive(Clone)]
struct Loose {
    kind: u8,
    at: Vec3,
    normal: Vec3,
    uv: [f32; 2],
    open: f32,
    /// How wet it is, and how much light gets through it from behind.
    wet: f32,
    thin: f32,
    bones: [u8; 4],
    weights: [f32; 4],
    /// How it goes along with the face, if it does.
    face: Option<Box<Ways>>,
    /// Whether it is seen from so close that the finest version may not leave it out.
    close: bool,
    /// How cloth hangs there.
    hangs: Hangs,
}

/// How a corner goes along with each of [`SHAPES`].
type Ways = [Moved; SHAPES.len()];

#[derive(Clone, Copy, Default, PartialEq)]
struct Moved {
    place: Vec3,
    normal: Vec3,
    open: f32,
}

impl File {
    fn read(path: &Path) -> Result<Self, String> {
        let problem = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
        let file = std::fs::read(path).map_err(|error| problem(&error))?;
        let gltf = gltf::Gltf::from_slice(&file).map_err(|error| problem(&error))?;
        Ok(Self {
            name: path.display().to_string(),
            document: gltf.document,
            bytes: gltf.blob.ok_or_else(|| problem(&"it brings no data"))?,
        })
    }

    fn rig(&self, path: &Path) -> Result<Rig, String> {
        let moves = Self::read(&moves_of(path))?;
        let bones = self.bones()?;
        let moves = moves.moves(&bones)?;
        Ok(Rig { bones, moves })
    }

    fn wrong(&self, what: &str) -> String {
        format!("{}: {what}", self.name)
    }

    /// The nodes that are bones, in the order of the skin or of the file.
    fn bones(&self) -> Result<Vec<Bone>, String> {
        let skin = self.document.skins().next().ok_or_else(|| self.wrong("nobody has bones"))?;
        let nodes: Vec<usize> = skin.joints().map(|it| it.index()).collect();
        let place = |node: usize| nodes.iter().position(|&it| it == node);
        let mut parents = vec![None; nodes.len()];
        for (index, node) in skin.joints().enumerate() {
            for child in node.children().filter_map(|it| place(it.index())) {
                parents[child] = Some(index);
            }
        }
        let mut bones = Vec::new();
        for (index, node) in skin.joints().enumerate() {
            if parents[index].is_some_and(|parent| parent >= index) || (parents[index].is_none() && index > 0) {
                return Err(self.wrong("the bones are not in order"));
            }
            let (place, turn, _) = node.transform().decomposed();
            bones.push(Bone {
                name: node.name().unwrap_or_default().into(),
                parent: parents[index],
                rest: Joint { turn: Quat::from_array(turn).normalize(), place: place.into() },
            });
        }
        if bones.len() > 256 {
            return Err(self.wrong("more than 256 bones"));
        }
        Ok(bones)
    }

    /// Every take, for bones that may have another order there.
    fn moves(&self, bones: &[Bone]) -> Result<Moves, String> {
        let mut moves = Moves::default();
        for it in self.document.animations() {
            let name = it.name().unwrap_or_default().to_string();
            let wrong = |what: &str| self.wrong(&format!("{name} {what}"));
            let about = it.extras().as_ref().ok_or_else(|| wrong("doesn't say what it is good for"))?;
            let about: About = serde_json::from_str(about.get()).map_err(|error| wrong(&error.to_string()))?;
            let mut tracks: Vec<Vec<Quat>> = bones.iter().map(|it| vec![it.rest.turn]).collect();
            let (mut hips, mut places, mut turns) = (Vec::new(), Vec::new(), Vec::new());
            for channel in it.channels() {
                let node = channel.target().node().name().unwrap_or_default().to_string();
                let bone = bones.iter().position(|it| it.name == node);
                let way = node == "Way";
                if bone.is_none() && !way {
                    return Err(wrong(&format!("moves {node}, which is no bone")));
                }
                match channel.reader(|_| Some(&self.bytes)).read_outputs() {
                    Some(ReadOutputs::Rotations(read)) => {
                        let read = read.into_f32().map(|it| Quat::from_array(it).normalize()).collect();
                        *bone.map_or(&mut turns, |bone| &mut tracks[bone]) = read;
                    }
                    Some(ReadOutputs::Translations(read)) if way => places = read.collect(),
                    Some(ReadOutputs::Translations(read)) if bone == Some(0) => hips = read.collect(),
                    _ => return Err(wrong(&format!("does more to {node} than turn it"))),
                }
            }
            let count = places.len();
            let fits = |it: &Vec<Quat>| it.len() == 1 || it.len() == count;
            if count < 2 || hips.len() != count || turns.len() != count || !tracks.iter().all(fits) {
                return Err(wrong("has tracks of several lengths"));
            }
            let start = moves.ways.len();
            // However often he turns round, the angle goes on.
            let mut turn = 0.0;
            for (place, now) in places.into_iter().zip(&turns) {
                let angle = 2.0 * now.y.atan2(now.w);
                turn += (angle - turn + PI).rem_euclid(TAU) - PI;
                moves.ways.push(Way { place, turn });
            }
            moves.hips.extend(hips);
            let is_down = |foot: usize, moment| about.down[foot].iter().any(|it| (it[0]..it[1]).contains(&moment));
            moves.down.extend((0..count).map(|moment| [0, 1].map(|foot| u8::from(is_down(foot, moment)))));
            let moving: Vec<usize> = (0..bones.len()).filter(|&bone| tracks[bone].len() > 1).collect();
            let first = moves.turns.len();
            let packed = |it: Quat| it.to_array().map(|it| (it * 32767.0).round() as i16);
            let all = (0..count).flat_map(|moment| moving.iter().map(move |&bone| (moment, bone)));
            moves.turns.extend(all.map(|(moment, bone)| packed(tracks[bone][moment])));
            moves.takes.push(Take {
                kind: about.kind,
                circle: about.circle,
                moments: start..start + count,
                air: about.air.map(|it| start + it[0]..start + it[1]),
                marks: about.marks,
                holds: about.holds,
                still: tracks.iter().map(|it| it[0]).collect(),
                moving: moving.into_iter().map(|it| it as u8).collect(),
                first,
                name,
            });
        }
        if !moves.is_sound(bones.len()) {
            return Err(self.wrong("the moves don't fit together"));
        }
        Ok(moves)
    }

    fn skin(&self) -> Result<Image, String> {
        let image = self.document.images().next().ok_or_else(|| self.wrong("the skin has no picture"))?;
        let gltf::image::Source::View { view, .. } = image.source() else {
            return Err(self.wrong("the picture of the skin is not in the file"));
        };
        Image::decode(&self.bytes[view.offset()..view.offset() + view.length()]).map_err(|it| self.wrong(&it))
    }

    /// The mesh in all its versions, for somebody with these bones and this picture of the skin. Shoes alone have none.
    fn model(&self, rig: &Rig, skin: Option<&Image>) -> Result<Model, String> {
        let bones = rig.bones.as_slice();
        let close: Vec<bool> = bones.iter().map(|it| CLOSE.iter().any(|part| it.name.contains(part))).collect();
        let mut solid = Part::default();
        // Which of its corners came as one piece.
        let mut pieces: Vec<Range<usize>> = Vec::new();
        let mut hairs: Vec<(u8, Part)> = Vec::new();
        self.document.meshes().try_for_each(|it| self.knows_shapes(&it))?;
        for primitive in self.document.meshes().flat_map(|it| it.primitives()) {
            let material = primitive.material();
            let name = material.name().unwrap_or_default();
            if name == outfits::UNDER {
                continue;
            }
            let kind = stuff::NAMES.iter().position(|&it| it == name);
            let kind = kind.ok_or_else(|| self.wrong(&format!("nobody knows how {name} looks")))? as u8;
            let reader = primitive.reader(|_| Some(&self.bytes));
            let missing = || self.wrong(&format!("{name} lacks some of its numbers"));
            let places = reader.read_positions().ok_or_else(missing)?;
            let normals = reader.read_normals().ok_or_else(missing)?;
            let uvs = reader.read_tex_coords(0).ok_or_else(missing)?.into_f32();
            let shades = reader.read_colors(0).ok_or_else(missing)?.into_rgba_f32();
            let joints = reader.read_joints(0).ok_or_else(missing)?.into_u16();
            let weights = reader.read_weights(0).ok_or_else(missing)?.into_f32();
            let indices = reader.read_indices().ok_or_else(missing)?.into_u32();
            let part = if primitive.mode() == Mode::Lines {
                let slot = hairs.iter().position(|(it, _)| *it == kind).unwrap_or_else(|| {
                    hairs.push((kind, Part::default()));
                    hairs.len() - 1
                });
                &mut hairs[slot].1
            } else {
                &mut solid
            };
            let first = part.corners.len() as u32;
            let mut ways = ways(reader.read_morph_targets(), places.len()).into_iter();
            for (((((at, normal), uv), shade), joints), weights) in
                places.zip(normals).zip(uvs).zip(shades).zip(joints).zip(weights)
            {
                if joints.iter().any(|&it| usize::from(it) >= bones.len()) {
                    return Err(self.wrong("a corner hangs on a bone that is not there"));
                }
                let face = ways.next().flatten();
                let shown = matches!(kind, stuff::SKIN | stuff::EYE)
                    && joints.iter().zip(&weights).any(|(&bone, &weight)| weight > 0.5 && close[usize::from(bone)]);
                part.corners.push(Loose {
                    kind,
                    at: at.into(),
                    normal: Vec3::from(normal).normalize_or_zero(),
                    uv,
                    open: shade[0].clamp(0.0, 1.0),
                    wet: shade[1],
                    thin: shade[2],
                    bones: joints.map(|it| it as u8),
                    weights,
                    close: shown || face.is_some(),
                    face,
                    hangs: Hangs::default(),
                });
            }
            part.indices.extend(indices.map(|it| first + it));
            if primitive.mode() != Mode::Lines {
                pieces.push(first as usize..solid.corners.len());
            }
        }
        even_out(&mut solid.corners, bones);
        if let Some(skin) = skin {
            drape::drape(&mut solid.corners, &pieces, skin, (bones, &rig.at_rest()));
        }
        let hairs: Vec<(u8, Part)> = hairs.into_iter().map(|(kind, part)| (kind, denser::denser(kind, part, &solid))).collect();
        let mut model = Model::default();
        solid.corners.iter().for_each(|it| add(&mut model, it, of_solid(it)));
        for level in 0..LEVELS {
            let start = model.indices.len() as u32;
            let mut left = coarser(&solid, level);
            mend(&solid, &mut left, &mut model);
            model.indices.extend(left);
            let solids = model.indices.len();
            for (kind, part) in &hairs {
                if let Some(thinning) = thinning(*kind, level) {
                    comb(part, thinning, &mut model);
                }
            }
            for range in [start as usize..solids, solids..model.indices.len()] {
                let order = meshopt::optimize_vertex_cache(&model.indices[range.clone()], model.corners.len());
                model.indices[range].copy_from_slice(&order);
            }
            model.levels.push(start..model.indices.len() as u32);
        }
        Ok(tidy(model))
    }

    /// Whether a face does what the app knows, in the same order.
    fn knows_shapes(&self, mesh: &gltf::Mesh<'_>) -> Result<(), String> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Extras {
            target_names: Vec<String>,
        }
        if mesh.primitives().all(|it| it.morph_targets().len() == 0) {
            return Ok(());
        }
        let names = mesh.extras().as_ref().and_then(|it| serde_json::from_str::<Extras>(it.get()).ok());
        match names.map(|it| it.target_names) {
            Some(names) if names == SHAPES => Ok(()),
            names => Err(self.wrong(&format!("a face does {names:?} instead of {SHAPES:?}"))),
        }
    }
}

/// Evens out the skin of the head and the neck, which is seen from so close that every roll in it
/// shows: see even.rs.
fn even_out(corners: &mut [Loose], bones: &[Bone]) {
    let high: Vec<bool> = bones.iter().map(|it| it.name.contains("Head") || it.name.contains("Neck")).collect();
    let held = |it: &Loose| it.bones.iter().zip(&it.weights).filter(|(bone, _)| high[usize::from(**bone)]).map(|it| it.1).sum::<f32>();
    let own: Vec<usize> = (0..corners.len()).filter(|&it| corners[it].kind == stuff::SKIN && held(&corners[it]) > 0.5).collect();
    let places: Vec<Vec3> = own.iter().map(|&it| corners[it].at).collect();
    let normals: Vec<Vec3> = own.iter().map(|&it| corners[it].normal).collect();
    let open: Vec<f32> = own.iter().map(|&it| corners[it].open).collect();
    for (&it, (normal, open)) in own.iter().zip(even::evened(&places, &normals, &open)) {
        (corners[it].normal, corners[it].open) = (normal, open);
    }
}

/// How each of so many corners goes along with the face. The files say so with morph targets, whose
/// tangents are how much more open to the light a place gets.
fn ways<'a, 's, F>(targets: gltf::mesh::util::ReadMorphTargets<'a, 's, F>, count: usize) -> Vec<Option<Box<Ways>>>
where
    F: Clone + Fn(gltf::Buffer<'a>) -> Option<&'s [u8]>,
{
    let mut ways: Vec<Option<Box<Ways>>> = vec![None; count];
    for (shape, (places, normals, opens)) in targets.enumerate() {
        let mut change = |corner: usize, to: &dyn Fn(&mut Moved)| {
            to(&mut ways[corner].get_or_insert_default()[shape]);
        };
        for (corner, it) in places.into_iter().flatten().enumerate().filter(|(_, it)| *it != [0.0; 3]) {
            change(corner, &|moved| moved.place = it.into());
        }
        for (corner, it) in normals.into_iter().flatten().enumerate().filter(|(_, it)| *it != [0.0; 3]) {
            change(corner, &|moved| moved.normal = it.into());
        }
        for (corner, it) in opens.into_iter().flatten().enumerate().filter(|(_, it)| it[0] != 0.0) {
            change(corner, &|moved| moved.open = it[0]);
        }
    }
    ways
}

/// How far a corner goes for each thing that the face does. Shutting the lids takes two shapes.
const MOVES: usize = 3 * (SHAPES.len() - 1);

fn furthest(ways: &Ways) -> [f32; MOVES] {
    let mut far = [0.0; MOVES];
    let [shut, glide, others @ ..] = ways;
    let all = std::iter::once(shut.place + glide.place).chain(others.iter().map(|it| it.place));
    far.iter_mut().zip(all.flat_map(|it| it.to_array())).for_each(|(to, it)| *to = it);
    far
}

/// The triangles that are left when nothing may be off by more than its level allows.
fn coarser(part: &Part, level: usize) -> Vec<u32> {
    /// Which way a corner faces, its place in the picture, how open, wet and thin it is, and
    /// what pulls at it.
    const OWN: usize = 11;
    let places: Vec<[f32; 3]> = part.corners.iter().map(|it| it.at.to_array()).collect();
    let [metres, facing, pixels, share, side] = MAY_BE_OFF[level];
    let mut numbers: Vec<[f32; OWN + MOVES]> = (part.corners.iter())
        .map(|it| {
            // Each bone pulls in a direction of its own, so that three numbers tell
            // which bones hold a place, and how much.
            let mut pull = Vec3::ZERO;
            for (&bone, &weight) in it.bones.iter().zip(&it.weights) {
                let turn = f32::from(bone) * 2.4;
                let up = 1.0 - 2.0 * (f32::from(bone) * 0.618).fract();
                let flat = (1.0 - up * up).max(0.0).sqrt();
                pull += weight * Vec3::new(flat * turn.cos(), up, flat * turn.sin());
            }
            let [x, y, z] = it.normal.to_array();
            let uv = if it.kind == stuff::HAIR { it.uv.map(|it| it * BRIGHTNESS) } else { it.uv };
            let mut numbers = [0.0; OWN + MOVES];
            numbers[..OWN].copy_from_slice(&[x, y, z, uv[0], uv[1], it.open, it.wet, it.thin, pull.x, pull.y, pull.z]);
            if let Some(ways) = &it.face {
                numbers[OWN..].copy_from_slice(&furthest(ways));
            }
            // Between hairs and on shoes nobody sees where a surface faces exactly.
            let much = if matches!(it.kind, stuff::HAIR | stuff::LEATHER | stuff::RUBBER) { 0.25 } else { 1.0 };
            numbers.map(|it| it * much)
        })
        .collect();
    // Places in the picture count so much that rounding shows, less so around zero.
    for column in 3..5 {
        let middle = numbers.iter().map(|it| it[column]).sum::<f32>() / numbers.len().max(1) as f32;
        numbers.iter_mut().for_each(|it| it[column] -= middle);
    }
    let size = meshopt::simplify_scale_decoder(&places).max(1e-6);
    let error = metres / size;
    // Something that is off by one along a metre counts like a place that is off by a metre.
    let [facing, uv, open, wet, pull] =
        [facing, pixels / SIDE as f32, 2.0 * facing, 0.5 * facing, share].map(|it| metres / (it * side));
    // Wherever the face takes them, triangles may be off by as much as at rest.
    let mut weights = [1.0 / side; OWN + MOVES];
    weights[..OWN].copy_from_slice(&[facing, facing, facing, uv, uv, open, wet, wet, pull, pull, pull]);
    // From the third version on, places that a picture shows apart may become one.
    let joins = level > 1;
    let held: Vec<SimplifyVertex> = (part.corners.iter().zip(meetings(part)))
        .map(|(it, meets)| match level {
            0 if it.close => SimplifyVertex::Lock,
            2.. if meets => SimplifyVertex::Protect,
            _ => SimplifyVertex::None,
        })
        .collect();
    meshopt::simplify_with_attributes_and_locks_decoder(
        &part.indices,
        &places,
        numbers.as_flattened(),
        &weights,
        size_of::<[f32; OWN + MOVES]>(),
        &held,
        0,
        error,
        SimplifyOptions::Prune | if joins { SimplifyOptions::Permissive } else { SimplifyOptions::None },
        None,
    )
}

/// Where places became one that the picture shows apart, a triangle may have corners in two
/// pieces of the picture, or at both ends of one, and shows whatever lies between them. Its
/// corners all go to where one of them is, and `model` gets a new one wherever none is there.
fn mend(part: &Part, left: &mut [u32], model: &mut Model) {
    let pieces = pieces(part);
    let apart = |a: &Loose, b: &Loose| SIDE as f32 * (a.uv[0] - b.uv[0]).hypot(a.uv[1] - b.uv[1]);
    for triangle in left.as_chunks_mut::<3>().0 {
        let own = triangle.map(|it| &part.corners[it as usize]);
        let torn = [(0, 1), (1, 2), (2, 0)].into_iter().any(|(a, b)| {
            pieces[triangle[a] as usize] != pieces[triangle[b] as usize]
                || apart(own[a], own[b]) > 8.0 + TORN * own[a].at.distance(own[b].at)
        });
        if !torn || own[0].kind != stuff::SKIN {
            continue;
        }
        let middle = (own[0].at + own[1].at + own[2].at) / 3.0;
        let reach = 2.0 * own.map(|it| it.at.distance(middle)).into_iter().fold(0.0, f32::max);
        let around: Vec<u32> = (0..part.corners.len() as u32)
            .filter(|&it| part.corners[it as usize].at.distance_squared(middle) <= reach * reach)
            .collect();
        // Of the three pieces that one is best which has corners where they all are, or else
        // close by.
        let mut best = (f32::MAX, *triangle);
        for (&one, to) in triangle.iter().zip(own) {
            let (mut sum, mut found) = (0.0, *triangle);
            for (corner, from) in found.iter_mut().zip(own) {
                let far = |it: u32| {
                    let it = &part.corners[it as usize];
                    4.0 * it.at.distance(from.at) + apart(it, to) / USUAL
                };
                let near = around.iter().copied().filter(|&it| pieces[it as usize] == pieces[one as usize]);
                *corner = near.min_by(|&a, &b| far(a).total_cmp(&far(b))).unwrap_or(one);
                sum += far(*corner);
            }
            if sum < best.0 {
                best = (sum, found);
            }
        }
        for ((corner, near), from) in triangle.iter_mut().zip(best.1).zip(own) {
            let there = &part.corners[near as usize];
            *corner = near;
            if there.at != from.at {
                *corner = model.corners.len() as u32;
                let new = Loose { uv: there.uv, ..from.clone() };
                add(model, &new, of_solid(&new));
            }
        }
    }
}

/// In which piece of the picture each corner lies. Triangles hold a piece together.
fn pieces(part: &Part) -> Vec<u32> {
    fn first(pieces: &mut [u32], mut it: u32) -> u32 {
        while pieces[it as usize] != it {
            pieces[it as usize] = pieces[pieces[it as usize] as usize];
            it = pieces[it as usize];
        }
        it
    }
    let mut pieces: Vec<u32> = (0..part.corners.len() as u32).collect();
    for &[a, b, c] in part.indices.as_chunks::<3>().0 {
        for other in [b, c] {
            let (one, other) = (first(&mut pieces, a), first(&mut pieces, other));
            pieces[other as usize] = one;
        }
    }
    (0..part.corners.len() as u32).map(|it| first(&mut pieces, it)).collect()
}

/// Which corners lie where one thing ends and another begins, such as hair on the skin, or
/// where two parts of the face go apart, such as the lips. No triangle may ever reach across.
fn meetings(part: &Part) -> Vec<bool> {
    let place = |it: &Loose| it.at.to_array().map(|it| (it + 0.0).to_bits());
    let mut first: HashMap<[u32; 3], &Loose> = HashMap::new();
    let mut apart: HashMap<[u32; 3], bool> = HashMap::new();
    for it in &part.corners {
        let one = *first.entry(place(it)).or_insert(it);
        *apart.entry(place(it)).or_default() |= one.kind != it.kind || one.face != it.face;
    }
    part.corners.iter().map(|it| apart[&place(it)]).collect()
}

/// Turns hairs into ribbons that people.wgsl spreads towards the camera.
fn comb(part: &Part, (every, places): Thinning, model: &mut Model) {
    let thicker = (every as f32).powf(0.76);
    for (number, range) in strands(part).into_iter().enumerate().filter(|(number, _)| number % every == 0) {
        let hair = &part.corners[range];
        let first = model.corners.len() as u32;
        let own = (number as u32).wrapping_mul(2_654_435_761).to_be_bytes();
        for step in 0..places {
            let along = step as f32 / (places - 1) as f32;
            let mut it = between(hair, along);
            it.uv = [it.uv[0] * thicker / THICKEST, along];
            for side in [0, 255] {
                add(model, &it, [side, own[0], own[1]]);
            }
            if step > 0 {
                let [a, b, c, d] = [0, 1, 2, 3].map(|it| first + 2 * step as u32 - 2 + it);
                model.indices.extend([a, b, c, b, d, c]);
            }
        }
    }
}

/// Where each hair begins and ends among the corners: at gaps between the lines.
fn strands(part: &Part) -> Vec<Range<usize>> {
    let mut strands: Vec<Range<usize>> = Vec::new();
    for line in part.indices.as_chunks::<2>().0 {
        let [a, b] = line.map(|it| it as usize);
        match strands.last_mut() {
            Some(last) if last.end == b && b == a + 1 => last.end = b + 1,
            _ => strands.push(a..b + 1),
        }
    }
    strands
}

/// A place along a hair, on a smooth curve through all of its corners.
fn between(hair: &[Loose], along: f32) -> Loose {
    let last = hair.len() - 1;
    let at = along * last as f32;
    let first = (at as usize).min(last.saturating_sub(1));
    let t = at - first as f32;
    let [a, b, c, d] =
        [first.saturating_sub(1), first, (first + 1).min(last), (first + 2).min(last)].map(|it| hair[it].at);
    let (m, n) = (0.5 * (c - a), 0.5 * (d - b));
    let (t2, t3) = (t * t, t * t * t);
    let place = (2.0 * t3 - 3.0 * t2 + 1.0) * b + (t3 - 2.0 * t2 + t) * m + (3.0 * t2 - 2.0 * t3) * c + (t3 - t2) * n;
    let way = (6.0 * t2 - 6.0 * t) * (b - c) + (3.0 * t2 - 4.0 * t + 1.0) * m + (3.0 * t2 - 2.0 * t) * n;
    let (one, two) = (&hair[first], &hair[(first + 1).min(last)]);
    let face = one.face.as_ref().zip(two.face.as_ref()).map(|(one, two)| {
        Box::new(std::array::from_fn(|shape| {
            let (a, b) = (one[shape], two[shape]);
            Moved { place: a.place.lerp(b.place, t), normal: a.normal.lerp(b.normal, t), open: a.open + (b.open - a.open) * t }
        }))
    });
    Loose {
        at: place,
        normal: way.normalize_or(one.normal),
        uv: [one.uv[0] + (two.uv[0] - one.uv[0]) * t, along],
        open: one.open + (two.open - one.open) * t,
        face,
        ..one.clone()
    }
}

/// Gives a model one more corner.
fn add(model: &mut Model, it: &Loose, own: [u8; 3]) {
    model.corners.push(packed(it, own));
    model.faces.push(it.face.as_deref().map(carried).unwrap_or_default());
}

/// What a corner that is no hair says of itself: how cloth hangs, or how wet and how thin skin is.
fn of_solid(it: &Loose) -> [u8; 3] {
    let own = if it.hangs.loose > 0.002 { it.hangs.packed() } else { [it.wet, it.thin, 0.0] };
    own.map(|it| (it.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn carried(ways: &Ways) -> Carried {
    let share = |value: f32| (value.clamp(-1.0, 1.0) * 32767.0).round() as i16;
    let short = |value: f32| (value.clamp(-1.0, 1.0) * 127.0).round() as i8;
    let by = ways.map(|it| {
        let [x, y, z] = (0.5 * it.normal).to_array().map(short);
        Carry { place: (it.place / FURTHEST).to_array().map(share), open: share(it.open), normal: [x, y, z, 0] }
    });
    Carried { by }
}

/// A corner as the GPU reads it.
fn packed(it: &Loose, [one, two, three]: [u8; 3]) -> Corner {
    let signed = |value: f32| (value.clamp(-1.0, 1.0) * 32767.0).round() as i16;
    let whole = |value: f32| (value.clamp(0.0, 1.0) * 65535.0).round() as u16;
    let [x, y, z] = it.normal.to_array().map(signed);
    let cloth = matches!(it.kind, stuff::JERSEY | stuff::TWILL);
    let uv = if cloth { [it.uv[0] / FROM_HEM, it.uv[1]] } else { it.uv };
    Corner {
        position: it.at.to_array(),
        normal: [x, y, z, signed(it.open)],
        uv: uv.map(whole),
        bones: it.bones,
        weights: shares(it.weights),
        look: [it.kind, one, two, three],
    }
}

/// Weights that add up to exactly 255.
fn shares(weights: [f32; 4]) -> [u8; 4] {
    let sum = Vec4::from(weights).element_sum().max(1e-6);
    let mut shares = weights.map(|it| (it / sum * 255.0).round() as i32);
    let most = (0..4).max_by_key(|&it| shares[it]).unwrap_or(0);
    shares[most] += 255 - shares.iter().sum::<i32>();
    shares.map(|it| it.clamp(0, 255) as u8)
}

/// Drops corners that no version uses, and puts the rest in the order of their use, but first
/// those that go along with the face.
fn tidy(model: Model) -> Model {
    let Model { corners, faces, mut indices, levels } = model;
    let mut order = Vec::new();
    let mut met = vec![false; corners.len()];
    for &index in &indices {
        if !std::mem::replace(&mut met[index as usize], true) {
            order.push(index as usize);
        }
    }
    let (moving, still): (Vec<usize>, Vec<usize>) = order.into_iter().partition(|&it| faces[it] != Carried::default());
    let faces = moving.iter().map(|&it| faces[it]).collect();
    let mut places = vec![0; corners.len()];
    let order: Vec<usize> = moving.into_iter().chain(still).collect();
    for (place, &it) in order.iter().enumerate() {
        places[it] = place as u32;
    }
    indices.iter_mut().for_each(|it| *it = places[*it as usize]);
    Model { corners: order.into_iter().map(|it| corners[it]).collect(), faces, indices, levels }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loose(at: Vec3) -> Loose {
        Loose {
            kind: stuff::CURLS,
            at,
            normal: Vec3::X,
            uv: [0.5, 0.0],
            open: 1.0,
            wet: 0.0,
            thin: 0.0,
            bones: [0; 4],
            weights: [1.0, 0.0, 0.0, 0.0],
            face: None,
            close: false,
            hangs: Hangs::default(),
        }
    }

    #[test]
    fn weights_always_add_up() {
        for weights in [[0.3333, 0.3333, 0.3334, 0.0], [1.0, 0.0, 0.0, 0.0], [0.5, 0.25, 0.124, 0.126], [2.0, 2.0, 2.0, 2.0]] {
            let sum: u32 = shares(weights).iter().map(|&it| u32::from(it)).sum();
            assert_eq!(sum, 255, "{weights:?}");
        }
    }

    #[test]
    fn hairs_are_told_apart_and_thinned() {
        let corners = (0..12).map(|it| loose(Vec3::new((it % 4) as f32, (it / 4) as f32, 0.0))).collect();
        let indices = (0..12).filter(|it| it % 4 < 3).flat_map(|it| [it, it + 1]).collect();
        let part = Part { corners, indices };
        assert_eq!(strands(&part), [0..4, 4..8, 8..12]);
        let mut model = Model::default();
        comb(&part, (2, 5), &mut model);
        // Two of three hairs are left, each with four pieces of two triangles.
        assert_eq!(model.indices.len(), 2 * 4 * 6);
        assert_eq!(model.corners.len(), 2 * 5 * 2);
        let end = model.corners.last().unwrap();
        assert_eq!((end.position, end.look[1]), ([3.0, 2.0, 0.0], 255));
        assert!(end.uv[0] > model.corners[0].uv[0] / 2 && end.uv[1] == u16::MAX);
    }

    #[test]
    fn hairs_bend_smoothly_through_their_corners() {
        let round = |turn: f32| loose(Vec3::new(turn.cos(), turn.sin(), 0.0));
        let hair: Vec<Loose> = (0..5).map(|it| round(it as f32 * 0.6)).collect();
        assert!(between(&hair, 0.5).at.abs_diff_eq(hair[2].at, 1e-6));
        let middle = between(&hair, 0.375);
        assert!((middle.at.length() - 1.0).abs() < 0.01, "{}", middle.at.length());
        assert!(middle.normal.dot(middle.at).abs() < 0.05);
    }

    /// A square piece of a bumpy ground in two halves, of which the picture shows the second
    /// one further away.
    fn halves(side: u32, kinds: [u8; 2], away: f32) -> Part {
        let half = side / 2;
        let mut part = Part::default();
        for (kind, first, away) in [(kinds[0], 0, 0.0), (kinds[1], half, away)] {
            let start = part.corners.len() as u32;
            let wide = half + 1;
            part.corners.extend((0..wide * side).map(|it| {
                let (x, y) = ((first + it % wide) as f32 * 0.002, (it / wide) as f32 * 0.002);
                let at = Vec3::new(x, y, 0.004 * (x * 90.0).sin() * (y * 70.0).cos());
                Loose { kind, uv: [x + away, y], normal: Vec3::Z, ..loose(at) }
            }));
            let squares = (0..wide * side).filter(|it| it % wide < half && it / wide < side - 1);
            part.indices.extend(squares.flat_map(|it| {
                [it, it + 1, it + wide, it + 1, it + wide + 1, it + wide].map(|it| start + it)
            }));
        }
        part
    }

    /// Checks in all versions that two halves only meet at their rim, and that no gap opens there.
    fn stay_joined(part: &Part, same: impl Fn(&Loose, &Loose) -> bool) {
        assert_eq!(meetings(part).iter().filter(|it| **it).count(), 2 * 40);
        for level in 0..LEVELS {
            let left = coarser(part, level);
            let mut sides: HashMap<[[u32; 3]; 2], u32> = HashMap::new();
            for triangle in left.as_chunks::<3>().0 {
                let corners = triangle.map(|it| &part.corners[it as usize]);
                assert!(corners.iter().all(|it| same(it, corners[0])), "a triangle reaches across in version {level}");
                for side in 0..3 {
                    let mut ends = [corners[side], corners[(side + 1) % 3]].map(|it| it.at.to_array().map(f32::to_bits));
                    ends.sort_unstable();
                    *sides.entry(ends).or_default() += 1;
                }
            }
            // Everything has a triangle on both sides but the outline of the square, which may lose
            // its corners.
            let across = |it: &[u32; 3]| f32::from_bits(it[0]);
            let rim = |it: &[u32; 3]| {
                let (x, y) = (across(it), f32::from_bits(it[1]));
                [x, x - 0.080, y, y - 0.078].iter().any(|it| it.abs() < 1e-5)
            };
            for (ends, count) in sides {
                let seam = ends.iter().all(|it| (across(it) - 0.040).abs() < 1e-5);
                let outline = ends.iter().all(rim) && !seam;
                let ends = ends.map(|it| it.map(f32::from_bits));
                assert!(outline || count == 2, "version {level} has {count} triangles at {ends:?}");
            }
        }
    }

    #[test]
    fn hair_stays_joined_to_the_skin() {
        stay_joined(&halves(40, [stuff::SKIN, stuff::HAIR], 0.0), |a, b| a.kind == b.kind);
    }

    /// Two lips: the second half goes down when the mouth opens.
    fn lips() -> Part {
        let mut part = halves(40, [stuff::SKIN; 2], 0.0);
        let first = part.corners.len() / 2;
        for it in &mut part.corners[first..] {
            let mut ways = Ways::default();
            ways[2] = Moved { place: Vec3::NEG_Y * 0.02, normal: Vec3::ZERO, open: 0.25 };
            it.face = Some(Box::new(ways));
            it.close = true;
        }
        part
    }

    #[test]
    fn lips_can_part_in_every_version() {
        stay_joined(&lips(), |a, b| a.face == b.face);
    }

    #[test]
    fn what_is_seen_from_close_by_stays_whole() {
        let part = lips();
        let shown = |left: &[u32]| left.iter().filter(|it| part.corners[**it as usize].close).count();
        let [near, next] = [0, 1].map(|level| shown(&coarser(&part, level)));
        assert_eq!(near, shown(&part.indices));
        assert!(next < near / 2, "{next} of {near}");
    }

    #[test]
    fn corners_that_the_face_moves_come_first() {
        let part = lips();
        let mut model = Model::default();
        part.corners.iter().for_each(|it| add(&mut model, it, of_solid(it)));
        // The same triangle of each half, and last one of the first half again.
        let half = part.corners.len() as u32 / 2;
        model.indices = vec![0, 1, 21, half, half + 1, half + 21, 0, 1, 21];
        let model = tidy(model);
        assert_eq!((model.corners.len(), model.faces.len()), (6, 3));
        assert_eq!(model.indices, [3, 4, 5, 0, 1, 2, 3, 4, 5]);
        assert_eq!(model.corners[0].position, part.corners[half as usize].at.to_array());
        let Carry { place, open, .. } = model.faces[0].by[2];
        assert_eq!(place.map(|it| f32::from(it) / 32767.0 * FURTHEST).map(|it| (it * 1e4).round()), [0.0, -200.0, 0.0]);
        assert!((f32::from(open) / 32767.0 - 0.25).abs() < 1e-3);
    }

    #[test]
    fn no_triangle_reaches_across_the_picture() {
        let part = halves(40, [stuff::SKIN; 2], 0.5);
        let mut model = Model::default();
        part.corners.iter().for_each(|it| add(&mut model, it, of_solid(it)));
        // The last corner of each row in the first half lies where the first one does in the second.
        let one = |row: u32, column: u32| 21 * row + column;
        let two = |row: u32, column: u32| 21 * 40 + one(row, column);
        let whole = [one(5, 19), one(5, 20), one(6, 19)];
        let mut left = [whole, [one(5, 19), two(5, 0), one(6, 19)], [one(5, 20), two(5, 2), one(6, 20)]].concat();
        mend(&part, &mut left, &mut model);
        assert_eq!(left, [whole, whole, [two(5, 0), two(5, 2), two(6, 0)]].concat());
        assert_eq!(model.corners.len(), part.corners.len());
        // Here neither half has all three, so one of them needs a new corner.
        let mut left = [one(5, 10), two(5, 10), one(6, 10)];
        mend(&part, &mut left, &mut model);
        assert_eq!(left, [one(5, 10), part.corners.len() as u32, one(6, 10)]);
        let (new, there) = (model.corners[left[1] as usize], model.corners[two(5, 10) as usize]);
        assert_eq!((new.position, new.uv), (there.position, model.corners[one(5, 20) as usize].uv));
    }

    #[test]
    fn flat_places_need_few_triangles() {
        let side = 21_u32;
        let corners = (0..side * side)
            .map(|it| Loose { normal: Vec3::Z, ..loose(Vec3::new((it % side) as f32, (it / side) as f32, 0.0) * 0.05) })
            .collect();
        let squares = (0..side * side).filter(|it| it % side < side - 1 && it / side < side - 1);
        let indices = squares.flat_map(|it| [it, it + 1, it + side, it + 1, it + side + 1, it + side]).collect();
        let part = Part { corners, indices };
        let left = coarser(&part, 0).len() / 3;
        assert!(left < 40, "{left} of {} triangles are left", part.indices.len() / 3);
    }
}
