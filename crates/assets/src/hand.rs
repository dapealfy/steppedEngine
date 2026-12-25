//! The hand that holds his phone where the player looks at it: his hand with the arm behind it, the
//! phone, and the glass that shows its pages. They lie in the phone's own frame, in metres from the
//! middle of the glass, with x to the right, y up and z towards whoever looks at it.

use std::path::Path;

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use gltf::Semantic;
use gltf::accessor::Iter;
use serde::{Deserialize, Serialize};

use crate::people::many;
use crate::{Content, Format, Image, Pack, PackWriter, compress};

/// The name of the pack in the library.
pub const FILE: &str = "hand.pack";
/// What the thumb can do, in the order in which [`Carried`] tells it.
pub const MOVES: [&str; 5] = ["up", "down", "left", "right", "press"];

/// What a corner belongs to. Matches hand.wgsl.
pub mod stuff {
    pub const SKIN: u8 = 0;
    pub const CASE: u8 = 1;
    pub const GLASS: u8 = 2;
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Corner {
    pub place: [f32; 3],
    /// The last number is not used.
    pub normal: [i16; 4],
    /// Which way the pictures go to the right on the surface, and whether they are mirrored.
    pub tangent: [i16; 4],
    pub uv: [f32; 2],
    /// Its colour, as light, if it has no picture.
    pub colour: [u8; 4],
    /// What it is, how open it is to the light, and how rough, if no picture says that.
    pub look: [u8; 4],
}

/// How far a corner goes along with each of [`MOVES`], and its normal. The last numbers are not used.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Carried {
    pub place: [[f32; 4]; MOVES.len()],
    pub normal: [[f32; 4]; MOVES.len()],
}

pub struct Hand {
    pub corners: Vec<Corner>,
    /// How the first corners go along with the thumb. The others stay where they are.
    pub carried: Vec<Carried>,
    pub indices: Vec<u32>,
    /// Pixels along each side of its pictures: the colour of the skin, with how rough it is in
    /// alpha, and its fine relief, both compressed, with all their levels.
    pub side: u32,
    pub skin: Vec<u8>,
    pub relief: Vec<u8>,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    side: u32,
    corners: usize,
    carried: usize,
    indices: usize,
    skin: usize,
    relief: usize,
}

/// The hand, if it was prepared.
pub fn open(path: &Path) -> Result<Option<Hand>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let damaged = || format!("{} is damaged", path.display());
    let mut pack: Pack<Entry> = Pack::open(path)?;
    let [corners, carried, indices, skin, relief] =
        [pack.about.corners, pack.about.carried, pack.about.indices, pack.about.skin, pack.about.relief].map(|it| pack.read(it));
    let hand = Hand {
        corners: many(corners?).ok_or_else(damaged)?,
        carried: many(carried?).ok_or_else(damaged)?,
        indices: many(indices?).ok_or_else(damaged)?,
        side: pack.about.side,
        skin: skin?,
        relief: relief?,
    };
    let sound = hand.indices.iter().all(|&it| (it as usize) < hand.corners.len()) && hand.carried.len() <= hand.corners.len();
    if sound { Ok(Some(hand)) } else { Err(damaged()) }
}

/// Turns the model at `from` into the pack at `to`.
pub fn prepare(from: &Path, to: &Path, tell: impl Fn(&str)) -> Result<(), String> {
    let problem = |error: &dyn std::fmt::Display| format!("{}: {error}", from.display());
    let file = std::fs::read(from).map_err(|error| problem(&error))?;
    let gltf = gltf::Gltf::from_slice(&file).map_err(|error| problem(&error))?;
    let bytes = gltf.blob.as_deref().ok_or_else(|| problem(&"it brings no data"))?;
    let own = |_: gltf::Buffer| Some(bytes);
    let (mut corners, mut carried, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    let mut pictures = None;
    for (name, stuff) in [("hand", stuff::SKIN), ("phone", stuff::CASE), ("glass", stuff::GLASS)] {
        let mesh = gltf.meshes().find(|it| it.name() == Some(name)).ok_or_else(|| problem(&format!("there is no {name}")))?;
        let part = mesh.primitives().next().ok_or_else(|| problem(&format!("the {name} is empty")))?;
        let reader = part.reader(own);
        let places: Vec<[f32; 3]> = reader.read_positions().ok_or_else(|| problem(&"it has no corners"))?.collect();
        let normals: Vec<[f32; 3]> = reader.read_normals().ok_or_else(|| problem(&"it has no normals"))?.collect();
        let tangents: Vec<[f32; 4]> = reader.read_tangents().map_or_else(|| vec![[1.0, 0.0, 0.0, 1.0]; places.len()], Iterator::collect);
        let uvs: Vec<[f32; 2]> = reader.read_tex_coords(0).map_or_else(|| vec![[0.0; 2]; places.len()], |it| it.into_f32().collect());
        let colours: Vec<[u8; 4]> = reader.read_colors(0).map_or_else(|| vec![[255; 4]; places.len()], |it| it.into_rgba_u8().collect());
        let rough = part.attributes().find(|(it, _)| matches!(it, Semantic::Extras(name) if name == "ROUGHNESS"));
        let rough: Vec<f32> = rough.and_then(|it| Iter::new(it.1, own)).map_or_else(|| vec![0.1; places.len()], Iterator::collect);
        let triangles: Vec<u32> = reader.read_indices().ok_or_else(|| problem(&"it has no triangles"))?.into_u32().collect();
        if [normals.len(), tangents.len(), uvs.len(), colours.len(), rough.len()].iter().any(|it| *it != places.len()) {
            return Err(problem(&format!("the {name} does not know enough about its corners")));
        }
        // Those that go along with the thumb come first.
        let ways = if stuff == stuff::SKIN { moves(&mesh, &reader, places.len()).map_err(|error| problem(&error))? } else { Vec::new() };
        let goes = |it: &usize| ways.get(*it).is_some_and(|way: &Carried| *way != Carried::default());
        let mut order: Vec<usize> = (0..places.len()).filter(goes).collect();
        let moving = order.len();
        order.extend((0..places.len()).filter(|it| !goes(it)));
        carried.extend(order[..moving].iter().map(|&it| ways[it]));
        let mut place_of = vec![0; places.len()];
        order.iter().enumerate().for_each(|(new, &old)| place_of[old] = (corners.len() + new) as u32);
        let short = |it: f32| (it.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        let byte = |it: f32| (it.clamp(0.0, 1.0) * 255.0).round() as u8;
        corners.extend(order.iter().map(|&it| {
            let ([x, y, z], [tx, ty, tz, side]) = (normals[it], tangents[it]);
            let (colour, open) = if stuff == stuff::SKIN { ([255; 4], colours[it][0]) } else { (colours[it], 255) };
            Corner {
                place: places[it],
                normal: [short(x), short(y), short(z), 0],
                tangent: [short(tx), short(ty), short(tz), short(side)],
                uv: uvs[it],
                colour,
                look: [stuff, open, byte(rough[it]), 0],
            }
        }));
        if stuff == stuff::GLASS && triangles.is_empty() {
            return Err(problem(&"its glass is empty"));
        }
        indices.extend(triangles.iter().map(|&it| place_of[it as usize]));
        tell(&format!("{name}: {} corners, {moving} of them go along with the thumb, {} triangles", places.len(), triangles.len() / 3));
        if stuff == stuff::SKIN {
            let look = part.material();
            let shine = look.pbr_metallic_roughness();
            let picture = |it: Option<gltf::Texture>, what| {
                let source = it.ok_or_else(|| problem(&format!("the skin has no {what}")))?.source().source();
                let gltf::image::Source::View { view, .. } = source else { return Err(problem(&"its pictures lie elsewhere")) };
                let image = Image::decode(&bytes[view.offset()..view.offset() + view.length()]).map_err(|error| problem(&error))?;
                let fits = image.width == image.height && image.width.is_power_of_two() && image.width >= 256;
                if fits { Ok(image) } else { Err(problem(&format!("its {what} has {} by {} pixels", image.width, image.height))) }
            };
            pictures = Some([
                picture(shine.base_color_texture().map(|it| it.texture()), "colour")?,
                picture(shine.metallic_roughness_texture().map(|it| it.texture()), "roughness")?,
                picture(look.normal_texture().map(|it| it.texture()), "relief")?,
            ]);
        }
    }
    let [mut colour, rough, relief] = pictures.expect("the hand comes first");
    let side = colour.width;
    if rough.width != side || relief.width != side {
        return Err(problem(&"its pictures are not all of the same size"));
    }
    // How rough the skin is goes along with its colour.
    colour.pixels.iter_mut().zip(&rough.pixels).for_each(|(colour, rough)| colour[3] = rough[1]);
    let pressed = |image: Image, content, format| -> Vec<u8> { image.levels(content).iter().flat_map(|it| compress(it, format)).collect() };
    let mut writer = PackWriter::create(to)?;
    let entry = Entry {
        side,
        corners: writer.add(bytemuck::cast_slice(&corners))?,
        carried: writer.add(bytemuck::cast_slice(&carried))?,
        indices: writer.add(bytemuck::cast_slice(&indices))?,
        skin: writer.add(&pressed(colour, Content::Colour, Format::Colour))?,
        relief: writer.add(&pressed(relief, Content::Normal, Format::Pair))?,
    };
    writer.finish(entry)
}

/// How far each corner of the hand goes along with each of [`MOVES`].
fn moves<'a, 's, F>(mesh: &gltf::Mesh<'a>, reader: &gltf::mesh::Reader<'a, 's, F>, count: usize) -> Result<Vec<Carried>, String>
where
    F: Clone + Fn(gltf::Buffer<'a>) -> Option<&'s [u8]>,
{
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Names {
        target_names: Vec<String>,
    }
    let names = mesh.extras().as_ref().and_then(|it| serde_json::from_str::<Names>(it.get()).ok());
    let names = names.ok_or("nobody says what its thumb can do")?.target_names;
    let mut all = vec![Carried::default(); count];
    let targets: Vec<_> = reader.read_morph_targets().collect();
    if names.len() != targets.len() {
        return Err("its thumb can do other things than it says".into());
    }
    let mut found = [false; MOVES.len()];
    for (name, (places, normals, _)) in names.iter().zip(targets) {
        let Some(which) = MOVES.iter().position(|it| it == name) else { continue };
        found[which] = true;
        let (places, normals) = places.zip(normals).ok_or_else(|| format!("nothing says how its thumb goes {name}"))?;
        for ((own, place), normal) in all.iter_mut().zip(places).zip(normals) {
            // Less than a hundredth of a millimetre nobody sees.
            if Vec3::from(place).length() < 1e-5 && Vec3::from(normal).length() < 0.004 {
                continue;
            }
            own.place[which] = [place[0], place[1], place[2], 0.0];
            own.normal[which] = [normal[0], normal[1], normal[2], 0.0];
        }
    }
    match found.iter().position(|it| !it) {
        Some(which) => Err(format!("its thumb can't do {}", MOVES[which])),
        None => Ok(all),
    }
}
