//! The cables that hang from lamp to lamp over the harbour, and to the roofs that need light.

use glam::vec3;
use studio_core::harbour::{LOWER, QUAY, TOP, UPPER};

use crate::layout::Lot;
use crate::lines::{Cable, CableKind};

/// How high they hang on the masts.
const HIGH: f32 = 5.7;

/// Both ends of each on the plan, and how far it hangs through.
const LINES: [([f32; 3], [f32; 3], f32); 13] = [
    // From the forecourt down to the terraces and the quay in the west.
    ([-20.0, TOP + HIGH, 20.8], [-6.4, UPPER + HIGH, 41.8], 0.9),
    ([-6.4, UPPER + HIGH, 41.8], [-9.0, LOWER + HIGH, 62.8], 0.8),
    ([-9.0, LOWER + HIGH, 62.8], [-8.4, QUAY + HIGH, 83.5], 0.8),
    ([-8.4, QUAY + HIGH, 83.5], [-9.0, QUAY + HIGH, 101.5], 0.6),
    ([-9.0, QUAY + HIGH, 101.5], [-29.5, QUAY + HIGH, 104.5], 0.8),
    ([-8.4, QUAY + HIGH, 83.5], [-28.0, QUAY + HIGH, 72.5], 0.9),
    ([-9.0, QUAY + HIGH, 101.5], [-9.9, QUAY + 3.6, 99.9], 0.15),
    // And down the slope into the yard for the trucks.
    ([22.0, TOP + HIGH, 15.8], [8.3, QUAY + HIGH, 47.0], 1.4),
    ([8.3, QUAY + HIGH, 47.0], [29.7, QUAY + HIGH, 60.0], 1.0),
    ([29.7, QUAY + HIGH, 60.0], [29.7, QUAY + HIGH, 80.5], 0.8),
    ([29.7, QUAY + HIGH, 80.5], [30.4, QUAY + 3.1, 83.8], 0.15),
    ([14.8, QUAY + HIGH, 96.6], [17.2, QUAY + 3.1, 96.2], 0.15),
    ([14.8, QUAY + HIGH, 96.6], [14.6, QUAY + HIGH, 113.6], 0.6),
];

pub(crate) fn cables(lot: &Lot) -> Vec<Cable> {
    let world = |[x, y, z]: [f32; 3]| {
        let place = lot.at(x, z);
        vec3(place.x, lot.level + y, place.y)
    };
    let black = |radius: f32, sag: f32, from: [f32; 3], to: [f32; 3]| {
        Cable { from: world(from), to: world(to), sag, radius, kind: CableKind::Rubber, serves: None }
    };
    let both = |&(from, to, sag): &([f32; 3], [f32; 3], f32)| {
        // A second one was strung beside the first, and nobody pulled it tight.
        let lower = |[x, y, z]: [f32; 3]| [x + 0.05, y - 0.16, z];
        [black(0.012, sag, from, to), black(0.007, 1.5 * sag, lower(from), lower(to))]
    };
    LINES.iter().flat_map(both).collect()
}
