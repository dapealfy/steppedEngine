//! Simpler versions of a car, for further away and for its shadow. They use the corners of
//! the car itself, so all that each of them needs is a shorter list of triangles.

use std::ops::Range;

use glam::Vec3;
use meshopt::SimplifyOptions;

use crate::cars::{Corner, Model, NO_PICTURE, stuff};

/// How far a surface of each version may be off, in metres, how far it may face another
/// way, and how far its pictures may slip on it, as a share of their size.
const OFF: [[f32; 3]; VERSIONS] = [[0.004, 0.07, 0.002], [0.018, 0.14, 0.006], [0.07, 0.35, 0.03]];
/// So many versions there are besides the car itself.
pub const VERSIONS: usize = 3;

/// Triangles in which every part of the car has its place: first all those that let no
/// light through, one after the other, and then those of glass.
#[derive(Clone)]
pub struct Coarse {
    pub indices: Vec<u32>,
    pub parts: Vec<Range<u32>>,
    /// How far off it is at most, in metres.
    pub off: f32,
}

/// All versions of a car, each simpler than the one before.
pub fn coarser(model: &Model) -> Vec<Coarse> {
    let places: Vec<[f32; 3]> = model.corners.iter().map(|it| it.position).collect();
    let others: Vec<[f32; 5]> = model.corners.iter().map(looks).collect();
    let glass = |part: usize| {
        let first = model.parts[part].first as usize;
        model.indices.get(first).is_some_and(|&it| matches!(model.corners[it as usize].look[0], stuff::GLASS | stuff::WHIRL))
    };
    let mut order: Vec<usize> = (0..model.parts.len()).collect();
    order.sort_by_key(|&it| glass(it));
    let mut left: Vec<Vec<u32>> =
        model.parts.iter().map(|it| model.indices[it.first as usize..][..it.count as usize].to_vec()).collect();
    OFF.iter()
        .enumerate()
        .map(|(version, &[off, facing, slips])| {
            let mut made = Coarse { indices: Vec::new(), parts: vec![0..0; model.parts.len()], off };
            for &part in &order {
                let own = &mut left[part];
                let size = (model.parts[part].high - model.parts[part].low).max_element();
                // Seams between pictures and colours only move where nobody sees it.
                let bold = if version == 0 { SimplifyOptions::None } else { SimplifyOptions::Permissive };
                *own = fewer(own, (&places, &others), size, [off, facing, slips], bold);
                let first = made.indices.len() as u32;
                made.indices.extend(&*own);
                made.parts[part] = first..made.indices.len() as u32;
            }
            made
        })
        .collect()
}

/// The same surface with fewer triangles, of something that is as large as `size`. See
/// [`OFF`] for how far off it may be.
fn fewer(
    indices: &[u32],
    (places, others): (&[[f32; 3]], &[[f32; 5]]),
    size: f32,
    [off, facing, slips]: [f32; 3],
    bold: SimplifyOptions,
) -> Vec<u32> {
    if indices.is_empty() {
        return Vec::new();
    }
    let error = off / size.max(0.01);
    let [facing, slips] = [facing, slips].map(|it| error / it);
    let fewer = meshopt::simplify_with_attributes_and_locks_decoder(
        indices,
        places,
        others.as_flattened(),
        &[facing, facing, facing, slips, slips],
        size_of::<[f32; 5]>(),
        &vec![false; places.len()],
        0,
        error,
        SimplifyOptions::Sparse | SimplifyOptions::Prune | bold,
        None,
    );
    if fewer.is_empty() { fewer } else { meshopt::optimize_vertex_cache(&fewer, places.len()) }
}

/// Part of a model that came with far more triangles than anybody can see: as many fewer
/// of them as there can be if no place moves by more than `off`, in metres.
pub fn thinner(corners: &[Corner], indices: &[u32], off: f32) -> (Vec<Corner>, Vec<u32>) {
    let places: Vec<[f32; 3]> = corners.iter().map(|it| it.position).collect();
    let others: Vec<[f32; 5]> = corners.iter().map(looks).collect();
    let size = |axis: usize| {
        let own = || places.iter().map(|it| it[axis]);
        own().fold(f32::MIN, f32::max) - own().fold(f32::MAX, f32::min)
    };
    let size = Vec3::from([0, 1, 2].map(size)).max_element();
    let mut indices = fewer(indices, (&places, &others), size, [off, 0.12, 0.003], SimplifyOptions::None);
    // Corners that nothing uses any longer go as well.
    let mut known = vec![u32::MAX; corners.len()];
    let mut kept = Vec::new();
    for index in &mut indices {
        let place = &mut known[*index as usize];
        if *place == u32::MAX {
            *place = kept.len() as u32;
            kept.push(corners[*index as usize]);
        }
        *index = *place;
    }
    (kept, indices)
}

/// What makes one place of a surface look unlike another, besides where it is.
fn looks(corner: &Corner) -> [f32; 5] {
    let [x, y, z, _] = corner.normal.map(|it| f32::from(it) / 32767.0);
    let pictured = corner.tint[3] != NO_PICTURE || matches!(corner.look[0], stuff::GLASS | stuff::WHIRL);
    let [u, v] = corner.uv.map(|it| if pictured { f32::from(it) / 65535.0 } else { 0.0 });
    [x, y, z, u, v]
}

#[cfg(test)]
mod tests {
    use glam::vec3;

    use super::*;
    use crate::cars::Role;

    /// A smooth ball around a place, made of one thing.
    fn ball(middle: Vec3, of: u8) -> (Vec<Corner>, Vec<u32>) {
        const RINGS: u32 = 40;
        let corner = |ring: u32, step: u32| {
            let [up, around] = [ring as f32 / RINGS as f32 * std::f32::consts::PI, step as f32 / RINGS as f32 * std::f32::consts::TAU];
            let way = vec3(up.sin() * around.cos(), up.cos(), up.sin() * around.sin());
            let normal = way.to_array().map(|it| (it * 32767.0) as i16);
            Corner {
                position: (middle + 0.5 * way).to_array(),
                normal: [normal[0], normal[1], normal[2], i16::MAX],
                tint: [200, 20, 20, NO_PICTURE],
                look: [of, 0, 90, 0],
                ..Corner::default()
            }
        };
        let corners = (0..=RINGS).flat_map(|ring| (0..=RINGS).map(move |step| corner(ring, step))).collect();
        let square = |at: u32| [at, at + 1, at + RINGS + 2, at, at + RINGS + 2, at + RINGS + 1];
        let indices = (0..RINGS).flat_map(|ring| (0..RINGS).flat_map(move |step| square(ring * (RINGS + 1) + step))).collect();
        (corners, indices)
    }

    #[test]
    fn versions_get_simpler_and_keep_their_size() {
        let mut model = Model { name: "balls".into(), ..Model::default() };
        for (index, of) in [stuff::PAINT, stuff::GLASS, stuff::PLAIN].into_iter().enumerate() {
            let (corners, indices) = ball(Vec3::X * 2.0 * index as f32, of);
            model.add(Role::Body, &corners, &indices);
        }
        let mut before = model.indices.len();
        for it in coarser(&model) {
            assert!(it.indices.len() * 3 < before * 2, "{} after {before}", it.indices.len());
            before = it.indices.len();
            // Both that let no light through follow each other, and the glass comes last.
            assert_eq!((it.parts[0].start, it.parts[0].end), (0, it.parts[2].start));
            assert_eq!((it.parts[1].start, it.parts[1].end), (it.parts[2].end, it.indices.len() as u32));
            for (part, range) in it.parts.iter().enumerate() {
                let own = it.indices[range.start as usize..range.end as usize].iter().map(|&it| Vec3::from(model.corners[it as usize].position));
                let (low, high) = own.fold((Vec3::MAX, Vec3::MIN), |(low, high), it| (low.min(it), high.max(it)));
                let size = high - low;
                assert!(size.min_element() > 0.84 && size.max_element() < 1.01, "part {part} is {size} large with {} off", it.off);
            }
        }
    }
}
