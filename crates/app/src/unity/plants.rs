//! Shared geometry and cutout textures for instanced vegetation. The renderer
//! concatenates the library and project packs in this same order.
use super::to_unity;
use glam::{Quat, Vec3Swizzles};
use std::{collections::BTreeMap, fs, path::Path};
use studio_assets::{
    Pack,
    library::{self, ModelIndex},
    mesh::Packed,
};
use studio_core::Scene;
use studio_render::Instance;

pub fn write(folder: &Path, scene: &Scene, plants: &mut [Instance]) -> Result<(), String> {
    for (name, source) in [
        (
            "StudioPlants.cs",
            include_str!("../../unity/StudioPlants.cs"),
        ),
        (
            "StudioPlants.shader",
            include_str!("../../unity/StudioPlants.shader"),
        ),
    ] {
        fs::write(folder.join(name), source).map_err(|e| e.to_string())?;
    }
    if plants.is_empty() {
        return Ok(());
    }
    // Keep adjacent plants together so Unity can cull whole batches.
    let cell = |it: &Instance| (it.position.xz() / 48.0).floor().as_ivec2().to_array();
    plants.sort_unstable_by_key(|it| {
        (
            it.model,
            cell(it),
            it.position.x.to_bits(),
            it.position.z.to_bits(),
            it.position.y.to_bits(),
            it.turn.map(f32::to_bits),
            it.scale.to_bits(),
        )
    });
    let mut placements = Vec::new();
    let mut meshes = Vec::new();
    let mut first = 0;
    let mut written = 0;
    let library = studio_assets::library_folder().join(library::FILE);
    for path in std::iter::once(&library).chain(scene.imports.iter().map(|it| &it.path)) {
        let mut pack: Pack<ModelIndex> = Pack::open(path)?;
        let end = first + pack.about.forms.len();
        let used = plants.partition_point(|it| (it.model as usize) < end);
        if used == written {
            first = end;
            continue;
        }
        let vertices: Vec<Packed> = bytemuck::pod_collect_to_vec(&pack.read(0)?);
        let indices: Vec<u32> = bytemuck::pod_collect_to_vec(&pack.read(1)?);
        let mut layers = BTreeMap::new();
        let mut geometry = Vec::new();
        let mut count = 0u32;
        for group in plants[written..used].chunk_by(|a, b| a.model == b.model) {
            let form = &pack.about.forms[group[0].model as usize - first];
            count += 1;
            geometry.extend((form.details.len() as u32).to_le_bytes());
            for span in &form.details {
                let range =
                    |[start, length]: [u32; 2]| &indices[start as usize..(start + length) as usize];
                let (solid, cutout) = (range(span.solid), range(span.cutout));
                let n = solid
                    .iter()
                    .chain(cutout)
                    .max()
                    .map_or(0, |i| *i as usize + 1);
                for length in [n, solid.len(), cutout.len()] {
                    geometry.extend((length as u32).to_le_bytes());
                }
                for mut vertex in vertices[span.corner as usize..][..n].iter().copied() {
                    let next = layers.len() as u8;
                    vertex.surface[0] = *layers.entry(vertex.surface[0]).or_insert(next);
                    geometry.extend(bytemuck::bytes_of(&vertex));
                }
                geometry.extend(bytemuck::cast_slice::<_, u8>(solid));
                geometry.extend(bytemuck::cast_slice::<_, u8>(cutout));
            }
            placements.extend((group.len() as u32).to_le_bytes());
            for batch in group
                .chunk_by(|a, b| cell(a) == cell(b))
                .flat_map(|it| it.chunks(500))
            {
                placements.extend((batch.len() as u32).to_le_bytes());
                for it in batch {
                    let [x, y, z, w] = it.turn;
                    let q = Quat::from_xyzw(-x, -y, z, w);
                    for v in to_unity(it.position)
                        .to_array()
                        .into_iter()
                        .chain(q.to_array())
                        .chain([it.scale])
                    {
                        placements.extend(v.to_le_bytes());
                    }
                }
            }
        }
        meshes.extend(count.to_le_bytes());
        meshes.extend(pack.about.textures.side.to_le_bytes());
        meshes.extend((layers.len() as u32).to_le_bytes());
        for (layer, slot) in layers {
            let data = pack.read(2 + layer as usize * 2)?;
            meshes.push(slot);
            meshes.extend((data.len() as u32).to_le_bytes());
            meshes.extend(data);
        }
        meshes.extend(geometry);
        first = end;
        written = used;
    }
    if written != plants.len() {
        return Err("The loaded plant library differs from the files on disk".into());
    }
    for (name, data) in [("Plants.bytes", placements), ("PlantModels.bytes", meshes)] {
        fs::write(folder.join(name), data).map_err(|e| e.to_string())?;
    }
    Ok(())
}
