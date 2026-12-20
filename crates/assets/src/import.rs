//! Prepares a model that someone has chosen, so that it can be drawn, scattered
//! and placed like those of the library.

use std::path::Path;

use glam::Vec3;

use crate::library::{Baker, add_piece, finish};
use crate::mesh::{Mesh, Skin};
use crate::model::{Material, Model};
use crate::simplify::{coarser, tidy};

/// Every picture takes up eleven megabytes on the GPU.
const MOST_PICTURES: usize = 8;

/// What became of a model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prepared {
    /// Width, height and depth in metres.
    pub size: Vec3,
    pub triangles: u32,
}

/// Reads a model and writes it the way the app draws it. Its lowest point comes
/// to stand on the ground, above the middle of the world.
pub fn prepare(from: &Path, to: &Path, mut tell: impl FnMut(&str)) -> Result<Prepared, String> {
    tell("reading the model");
    let model = Model::read(from)?;
    let with_picture = |material: &&Material| material.colour.is_some();
    let pictures = model.materials.iter().filter(with_picture).count();
    if pictures > MOST_PICTURES {
        return Err(format!(
            "it has {pictures} materials with pictures, but there is room for {MOST_PICTURES}"
        ));
    }
    let mut baker = Baker::new(None);
    // Materials without a picture share a plain one.
    let mut plain: Option<Skin> = None;
    let mut skins = Vec::new();
    for (index, material) in model.materials.iter().enumerate() {
        if !model.pieces.iter().any(|piece| piece.material == index) {
            skins.push(Skin::default());
        } else if material.colour.is_some() || material.normals.is_some() {
            skins.push(baker.material(material, 0.0));
        } else {
            let shared = *plain.get_or_insert_with(|| baker.material(&Material::default(), 0.0));
            skins.push(Skin {
                roughness: material.roughness,
                ..shared
            });
        }
    }

    let mut mesh = Mesh::default();
    for piece in &model.pieces {
        let material = &model.materials[piece.material];
        let first = mesh.corners.len();
        add_piece(
            &mut mesh,
            piece,
            skins[piece.material],
            material.holes,
            Vec3::ZERO,
        );
        for corner in &mut mesh.corners[first..] {
            corner.colour *= material.tint.clamp(Vec3::ZERO, Vec3::ONE);
        }
    }
    let (low, high) = mesh.bounds();
    let size = high - low;
    if size.max_element() < 1e-3 {
        return Err("it is smaller than a millimetre".into());
    }
    let foot = Vec3::new(0.5 * (low.x + high.x), low.y, 0.5 * (low.z + high.z));
    for corner in &mut mesh.corners {
        corner.position -= foot;
    }
    finish(&mut mesh, 1.0, false);

    tell("making coarser versions for further away");
    let triangles = mesh.triangles();
    let mut details = vec![tidy(&mesh)];
    for (share, error) in [(0.25, 0.03), (0.05, 0.12)] {
        // Simple shapes are fast enough as they are.
        if triangles as f32 * share > 100.0 {
            details.push(coarser(&mesh, share, error));
        }
    }
    // Something as large as a house is seen from far away.
    let far = size.max_element() > 4.0;
    baker.form("imported", details, far);
    baker.write(to, None, tell)?;
    Ok(Prepared {
        size,
        triangles: triangles as u32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Pack;
    use crate::library::ModelIndex;

    #[test]
    fn a_model_comes_to_stand_on_the_ground() {
        let folder = format!("terrain-studio-import-{}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        std::fs::create_dir_all(&folder).unwrap();
        let from = folder.join("wall.obj");
        let text = "o Wall\nv 10 5 3\nv 12 5 3\nv 12 6 3\nv 10 6 3\nf 1 2 3 4\n";
        std::fs::write(&from, text).unwrap();
        let to = folder.join("wall.model");
        let prepared = prepare(&from, &to, |_| {}).unwrap();
        assert_eq!(prepared.size, Vec3::new(2.0, 1.0, 0.0));
        assert_eq!(prepared.triangles, 2);
        let pack: Pack<ModelIndex> = Pack::open(&to).unwrap();
        let form = &pack.about.forms[0];
        assert_eq!((form.low, form.high), ([-1.0, 0.0, 0.0], [1.0, 1.0, 0.0]));
        assert_eq!((form.details.len(), form.sheet.is_none()), (1, true));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
