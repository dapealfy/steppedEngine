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
/// Four sprays of wide leaves, one in each quarter. See sprays.rs.
pub const LEAVES: u8 = 3;
/// The same with small, glossy leaves.
pub const SMALL_LEAVES: u8 = 4;
/// Half a leaf like a heart, from its middle rib on the left to its edge, and
/// from its lobes at the top to its point.
pub const HEART: u8 = 5;
/// Sprays of fronds with hundreds of leaflets.
pub const FEATHERS: u8 = 6;
/// Sprays of the thick leaves of garden shrubs.
pub const GLOSSY: u8 = 7;
/// Curtains of long leaves.
pub const LONG_LEAVES: u8 = 8;
/// Sprays of fresh leaves with teeth.
pub const TOOTHED: u8 = 9;
/// Bunches of flowers: those of the frangipani, of the bougainvillea, of the
/// flame tree, and yellow ones.
pub const BLOOMS: u8 = 10;
/// Half a leaf of a banana, from its middle rib to its edge. See foliage.rs.
pub const BANANA: u8 = 11;
/// A leaflet of a palm, from edge to edge.
pub const LEAFLET: u8 = 12;
/// The stem of a banana.
pub const SHEATHS: u8 = 13;

/// Turning by this much never puts two leaves on top of each other.
const GOLDEN_ANGLE: f32 = 2.399_963;

fn leaf_skin(layer: u8) -> Skin {
    Skin {
        layer,
        glow: 0.6,
        roughness: 0.42,
    }
}

/// The part of a texture with four sprays that shows one of them, as its left
/// and top edge.
fn quarter(index: u32) -> (f32, f32) {
    (0.5 * (index % 2) as f32, 0.5 * (index / 2 % 2) as f32)
}

/// A giant like the rain tree, trembesi in Indonesia: a bare trunk on roots
/// like walls, and an umbrella of feathers high above the others.
pub fn canopy_tree(seed: u32, detail: Detail) -> Mesh {
    let habit = Habit {
        height: (23.0, 29.0),
        clear: 0.56,
        spread: 0.62,
        domes: 9,
        flat: 0.42,
        trunk: 0.0175,
        buttress: 2.0,
        roots: 0,
        spray: 1.75,
        sprays: 3,
        leaves: FEATHERS,
        dark: vec3(0.30, 0.34, 0.30),
        bright: vec3(0.60, 0.62, 0.48),
        blooms: 0.0,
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
        flat: 0.42,
        trunk: 0.024,
        buttress: 0.7,
        roots: 0,
        spray: 1.5,
        sprays: 4,
        leaves: SMALL_LEAVES,
        dark: vec3(0.30, 0.34, 0.32),
        bright: vec3(0.66, 0.70, 0.56),
        blooms: 0.0,
    };
    tree(seed, &habit, detail)
}

/// A slim, young tree that fills the space below the others: waru, or a teak.
pub fn slim_tree(seed: u32, detail: Detail) -> Mesh {
    let habit = Habit {
        height: (7.0, 11.0),
        clear: 0.34,
        spread: 0.5,
        domes: 5,
        flat: 0.42,
        trunk: 0.013,
        buttress: 0.15,
        roots: 0,
        spray: 1.25,
        sprays: 5,
        leaves: LEAVES,
        dark: vec3(0.32, 0.36, 0.34),
        bright: vec3(0.64, 0.68, 0.54),
        blooms: 0.0,
    };
    tree(seed, &habit, detail)
}

/// The banyan, beringin in Indonesia, which is holy and stands at the temples:
/// a broad, dark dome on a trunk of many strands, with roots that hang down
/// from its branches like ropes.
pub fn banyan(seed: u32, detail: Detail) -> Mesh {
    let habit = Habit {
        height: (15.0, 18.0),
        clear: 0.22,
        spread: 1.18,
        domes: 10,
        flat: 0.40,
        trunk: 0.050,
        buttress: 1.3,
        roots: 74,
        spray: 1.9,
        sprays: 4,
        leaves: SMALL_LEAVES,
        dark: vec3(0.24, 0.29, 0.28),
        bright: vec3(0.54, 0.62, 0.50),
        blooms: 0.0,
    };
    tree(seed, &habit, detail)
}

/// The flame tree, flamboyan in Indonesia: a flat umbrella of feathers that is
/// red with flowers when the rains begin.
pub fn flame_tree(seed: u32, detail: Detail) -> Mesh {
    let habit = Habit {
        height: (8.0, 10.5),
        clear: 0.36,
        spread: 1.30,
        domes: 8,
        flat: 0.30,
        trunk: 0.026,
        buttress: 0.35,
        roots: 0,
        spray: 1.45,
        sprays: 4,
        leaves: FEATHERS,
        dark: vec3(0.34, 0.38, 0.32),
        bright: vec3(0.68, 0.72, 0.54),
        blooms: 0.72,
    };
    tree(seed, &habit, detail)
}
