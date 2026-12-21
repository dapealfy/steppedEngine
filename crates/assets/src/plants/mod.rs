//! Plants that are made from rules. Each has a few forms, and coarser versions
//! of every form for further away.

mod banana;
mod column;
mod frangipani;
mod grass;
mod palm;
mod rice;
mod shrub;
mod taro;
mod tree;

use glam::vec3;

pub use banana::banana;
pub use column::column_tree;
pub use frangipani::frangipani;
pub use grass::{grass, turf};
pub use palm::coconut_palm;
pub use rice::rice;
pub use shrub::shrub;
pub use taro::taro;

use crate::mesh::{Detail, Mesh, Skin};
use tree::{Habit, tree};

// Layers of the textures that these plants use. See library.rs.

/// Fine veins along a leaf, on a plain ground.
pub const BLADE: u8 = 0;
pub const PALM_BARK: u8 = 1;
pub const TREE_BARK: u8 = 2;
/// Four bunches of large leaves, one in each quarter.
pub const LEAVES: u8 = 3;
/// The same with small leaves.
pub const SMALL_LEAVES: u8 = 4;
/// Half a leaf like a heart, from its middle rib on the left to its edge, and
/// from its lobes at the top to its point.
pub const HEART: u8 = 5;

/// Turning by this much never puts two leaves on top of each other.
const GOLDEN_ANGLE: f32 = 2.399_963;

fn leaf_skin(layer: u8) -> Skin {
    Skin {
        layer,
        glow: 0.6,
        roughness: 0.42,
    }
}

/// A giant of the rainforest: a bare trunk on roots like walls, and an
/// umbrella of leaves high above the others.
pub fn canopy_tree(seed: u32, detail: Detail) -> Mesh {
    let habit = Habit {
        height: (23.0, 29.0),
        clear: 0.56,
        spread: 0.62,
        domes: 9,
        trunk: 0.0175,
        buttress: 2.0,
        bunch: 1.5,
        leaves: LEAVES,
        dark: vec3(0.026, 0.058, 0.013),
        bright: vec3(0.098, 0.172, 0.030),
    };
    tree(seed, &habit, detail)
}

/// A dense, round tree, like a mango or a fig.
pub fn round_tree(seed: u32, detail: Detail) -> Mesh {
    let habit = Habit {
        height: (12.0, 17.0),
        clear: 0.24,
        spread: 0.82,
        domes: 8,
        trunk: 0.024,
        buttress: 0.7,
        bunch: 1.3,
        leaves: SMALL_LEAVES,
        dark: vec3(0.024, 0.050, 0.012),
        bright: vec3(0.080, 0.142, 0.026),
    };
    tree(seed, &habit, detail)
}

/// A slim, young tree that fills the space below the others.
pub fn slim_tree(seed: u32, detail: Detail) -> Mesh {
    let habit = Habit {
        height: (7.0, 11.0),
        clear: 0.34,
        spread: 0.5,
        domes: 5,
        trunk: 0.013,
        buttress: 0.15,
        bunch: 1.05,
        leaves: LEAVES,
        dark: vec3(0.034, 0.074, 0.016),
        bright: vec3(0.120, 0.205, 0.038),
    };
    tree(seed, &habit, detail)
}
