//! The scene, the commands that change it, and the terrain it describes.
//! It uses the GPU to build terrain, but never opens a window.
//!
//! Axes: X east, Y up, Z south, right-handed. Lengths are metres.

mod brush;
mod command;
mod gpu;
mod lake;
mod layer;
mod picture;
mod planting;
pub mod project;
mod raster;
mod readback;
mod scene;
pub mod sites;
mod terrain;

pub use brush::{Stamp, Stroke, Touch};
pub use command::{Command, CommandError, Document, Outcome};
pub use gpu::Gpu;
pub use lake::{Lake, Pool};
pub use layer::*;
pub use planting::{
    BUILT_IN, BuiltIn, Group, Import, Object, Planting, Share, find_built_in, key_for,
};
pub use raster::{Area, Raster, Tile};
pub use readback::read_texture;
pub use scene::{Scene, Sun};
pub use terrain::{Atlas, HeightField, Terrain};
