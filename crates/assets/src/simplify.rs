//! Makes meshes cheaper to draw.

use meshopt::SimplifyOptions;

use crate::mesh::Mesh;

/// The same shape with about `share` of the triangles. `error` is how far its
/// surface may move at most, as a share of its size.
pub fn coarser(mesh: &Mesh, share: f32, error: f32) -> Mesh {
    let places: Vec<[f32; 3]> = mesh
        .corners
        .iter()
        .map(|it| it.position.to_array())
        .collect();
    let others: Vec<[f32; 5]> = mesh
        .corners
        .iter()
        .map(|it| {
            let [x, y, z] = it.normal.to_array();
            [x, y, z, it.uv.x, it.uv.y]
        })
        .collect();
    let free = vec![false; places.len()];
    let fewer = |indices: &[u32]| {
        if indices.is_empty() {
            return Vec::new();
        }
        let wanted = ((indices.len() as f32 * share) as usize / 3 * 3).max(12);
        let simplify = |options| {
            meshopt::simplify_with_attributes_and_locks_decoder(
                indices,
                &places,
                others.as_flattened(),
                &[0.4, 0.4, 0.4, 0.5, 0.5],
                5 * size_of::<f32>(),
                &free,
                wanted,
                error,
                options,
                None,
            )
        };
        // Scans are cut into hundreds of patches. Some only get simpler once the
        // seams between those may move.
        let careful = simplify(SimplifyOptions::Prune);
        if careful.len() <= 2 * wanted {
            return careful;
        }
        let bold = simplify(SimplifyOptions::Prune | SimplifyOptions::Permissive);
        if bold.len() <= 3 * wanted {
            return bold;
        }
        meshopt::simplify_sloppy_decoder(indices, &places, wanted, error, None)
    };
    tidy(&Mesh {
        corners: mesh.corners.clone(),
        solid: fewer(&mesh.solid),
        cutout: fewer(&mesh.cutout),
    })
}

/// Drops corners that nothing uses, and puts the rest into an order that suits
/// the GPU, which remembers only the last few corners it has worked on.
pub fn tidy(mesh: &Mesh) -> Mesh {
    let count = mesh.corners.len();
    let order = |indices: &[u32]| match indices {
        [] => Vec::new(),
        _ => meshopt::optimize_vertex_cache(indices, count),
    };
    let (mut solid, mut cutout) = (order(&mesh.solid), order(&mesh.cutout));
    let mut places = vec![u32::MAX; count];
    let mut corners = Vec::with_capacity(count);
    for index in solid.iter_mut().chain(&mut cutout) {
        let place = &mut places[*index as usize];
        if *place == u32::MAX {
            *place = corners.len() as u32;
            corners.push(mesh.corners[*index as usize]);
        }
        *index = *place;
    }
    Mesh {
        corners,
        solid,
        cutout,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{Corner, Ring, Skin};
    use glam::{Vec3, vec2, vec3};

    #[test]
    fn coarser_meshes_keep_their_size() {
        let mut mesh = Mesh::default();
        let rings: Vec<Ring> = (0..40)
            .map(|index| Ring {
                centre: Vec3::Y * index as f32 * 0.1,
                radius: 0.5,
                colour: Vec3::ONE,
                open: 1.0,
                sway: Vec3::ZERO,
                phase: 0.0,
            })
            .collect();
        mesh.tube(&rings, 24, vec2(1.0, 1.0), Skin::default());
        mesh.add(Corner::default());
        let before = mesh.bounds();
        let less = coarser(&mesh, 0.2, 0.05);
        assert!(less.triangles() < mesh.triangles() / 3);
        let after = less.bounds();
        assert!(after.0.abs_diff_eq(before.0, 0.1) && after.1.abs_diff_eq(before.1, 0.1));
        assert!(less.corners.len() < mesh.corners.len());
        assert!(before.1.abs_diff_eq(vec3(0.5, 3.9, 0.5), 0.02));
    }
}
