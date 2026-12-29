//! Packs what the scripts in scripts/character/wardrobe have written: the body with nothing on, the cuts, and each
//! garment of the list beside them with its picture.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::{File, same, shares};
use crate::people::wardrobe::{About, BODY, Garment, LIST, Look, Piece, Slot, Under};
use crate::people::{Model, Rig, SIDE, stuff};
use crate::library::{forget, squeeze};
use crate::{Content, Format, Image, PackWriter};

/// What the points in the file of a cut are called that say what it does to the skin below.
pub(super) const UNDER: &str = "under";
/// How many pixels the pictures of shoes have to each side: they show less than others do.
const OF_SHOES: u32 = 1024;

/// A line of the list. A garment without a cut has a file of its own, with its picture in it.
#[derive(Deserialize)]
struct Listed {
    #[serde(flatten)]
    garment: Garment,
    cut: Option<String>,
}

/// `looks` is the folder with the pictures. Those that have not changed since the last time come out of the folder `cache`.
pub fn prepare(from: &Path, looks: &Path, to: &Path, cache: &Path, pictures: Option<&Path>, tell: impl Fn(&str)) -> Result<(), String> {
    let list = from.join(LIST);
    let problem = |error: &dyn std::fmt::Display| format!("{}: {error}", list.display());
    let text = std::fs::read_to_string(&list).map_err(|error| problem(&error))?;
    let listed: Vec<Listed> = serde_json::from_str(&text).map_err(|error| problem(&error))?;
    let mut writer = PackWriter::create(to)?;
    let (kept, mut used) = (Some(cache.to_path_buf()), Vec::new());
    let file = File::read(&from.join(format!("{BODY}.glb")))?;
    let rig = Rig { bones: file.bones()?, ..Default::default() };
    let skin = file.skin()?;
    let body = file.model(&rig, Some(&skin))?;
    let mut look = |writer: &mut PackWriter, name: &str, picture, side| look(writer, name, picture, side, &kept, &mut used);
    let piece = (add(&mut writer, BODY, &body, &tell)?, look(&mut writer, BODY, skin, SIDE)?);
    // A cut knows the corners of the skin by where they are.
    let place = |it: [f32; 3]| it.map(|it| (it + 0.0).to_bits());
    let mut skin: HashMap<[u32; 3], Vec<u32>> = HashMap::new();
    for (index, it) in (0..).zip(&body.corners).filter(|(_, it)| it.look[0] == stuff::SKIN) {
        skin.entry(place(it.position)).or_default().push(index);
    }
    let mut known: HashMap<String, usize> = HashMap::new();
    let (mut cuts, mut garments) = (Vec::new(), Vec::new());
    for Listed { garment, cut } in listed {
        let name = cut.as_ref().unwrap_or(&garment.id);
        let mut inside = None;
        if !known.contains_key(name) {
            let file = File::read(&from.join(format!("{name}.glb")))?;
            if !same(&file.bones()?, &rig.bones) {
                return Err(format!("{name} hangs on other bones than his"));
            }
            inside = (cut.is_none() && file.document.images().len() > 0).then(|| file.skin()).transpose()?;
            // All of it is cloth, and only shoes do not hang.
            let cloth = Image { width: 1, height: 1, pixels: vec![[0; 4]] };
            let model = file.model(&rig, (garment.slot() != Slot::Shoes).then_some(&cloth))?;
            let piece = add(&mut writer, name, &model, &tell)?;
            let mut under: Vec<Under> = Vec::new();
            for (at, it) in file.under()? {
                under.extend(skin.get(&place(at)).into_iter().flatten().map(|&corner| Under { corner, ..it }));
            }
            if under.is_empty() {
                return Err(format!("{name} was made for another body"));
            }
            known.insert(name.clone(), cuts.len());
            cuts.push((piece, writer.add(bytemuck::cast_slice(&under))?));
        }
        let cut_of = known[name];
        if cut.is_some() {
            let path = looks.join(format!("{}.png", garment.id));
            let problem = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
            let bytes = std::fs::read(&path).map_err(|error| problem(&error))?;
            inside = Some(Image::decode(&bytes).map_err(|error| problem(&error))?);
        }
        if let Some((folder, picture)) = pictures.zip(inside.as_ref()) {
            std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
            picture.write_for_viewing(&folder.join(format!("{}-worn.png", garment.id)))?;
        }
        let side = if garment.slot() == Slot::Shoes { OF_SHOES } else { SIDE };
        let picture = inside.map(|it| look(&mut writer, &garment.id, it, side)).transpose()?;
        garments.push((garment, cut_of, picture));
    }
    forget(cache, &used);
    tell(&format!("{} garments of {} cuts", garments.len(), cuts.len()));
    writer.finish(About { body: piece, cuts, garments })
}

fn add(writer: &mut PackWriter, name: &str, model: &Model, tell: &impl Fn(&str)) -> Result<Piece, String> {
    let sizes: Vec<String> = model.levels.iter().map(|it| (it.len() / 3).to_string()).collect();
    tell(&format!("{name}: {} triangles, {} corners", sizes.join(", "), model.corners.len()));
    Ok(Piece {
        levels: model.levels.clone(),
        corners: writer.add(bytemuck::cast_slice(&model.corners))?,
        faces: writer.add(bytemuck::cast_slice(&model.faces))?,
        indices: writer.add(bytemuck::cast_slice(&model.indices))?,
    })
}

fn look(writer: &mut PackWriter, name: &str, picture: Image, side: u32, kept: &Option<PathBuf>, used: &mut Vec<PathBuf>) -> Result<Look, String> {
    if (picture.width, picture.height) != (side, side) {
        return Err(format!("the picture of {name} is not {side} pixels wide and high"));
    }
    let blocks = squeeze(kept, &picture.levels(Content::Colour), Format::Colour, used)?;
    Ok(Look { block: writer.add(&blocks)?, side })
}

impl File {
    /// What a cut does to the skin below it, by where that is.
    fn under(&self) -> Result<Vec<([f32; 3], Under)>, String> {
        let primitive = self.document.meshes().flat_map(|it| it.primitives()).find(|it| it.material().name() == Some(UNDER));
        let primitive = primitive.ok_or_else(|| self.wrong("nobody knows what is below it"))?;
        let reader = primitive.reader(|_| Some(&self.bytes));
        let missing = || self.wrong("what is below it lacks some of its numbers");
        let places = reader.read_positions().ok_or_else(missing)?;
        // These stand for something else than in a mesh: how far it goes, how much light it keeps, and whether it is gone.
        let goes = reader.read_normals().ok_or_else(missing)?;
        let shades = reader.read_colors(0).ok_or_else(missing)?.into_rgba_f32();
        let bones = reader.read_joints(0).ok_or_else(missing)?.into_u16();
        let weights = reader.read_weights(0).ok_or_else(missing)?.into_f32();
        let all = places.zip(goes).zip(shades).zip(bones).zip(weights);
        Ok(all
            .map(|((((at, goes), shade), bones), weights)| {
                let gone = u32::from(shade[1] > 0.5);
                (at, Under { corner: 0, goes, bones: bones.map(|it| it as u8), weights: shares(weights), keeps: shade[0], gone })
            })
            .collect())
    }
}
