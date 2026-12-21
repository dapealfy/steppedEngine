//! The scene, the commands that change it, and the terrain it describes.
//! It uses the GPU to build terrain, but never opens a window.
//!
//! Axes: X east, Y up, Z south, right-handed. Lengths are metres.

mod brush;
mod command;
mod course;
mod gpu;
mod lake;
mod layer;
mod material;
mod network;
mod picture;
mod planting;
pub mod project;
mod raster;
mod readback;
mod road;
mod profile;
pub mod route;
mod scene;
pub mod sites;
pub mod structures;
mod terrain;
mod town;
mod water;

pub use brush::{Stamp, Stroke, Touch};
pub use command::{Command, CommandError, Document, Outcome};
pub use course::{Course, Piece, Station, right_of};
pub use gpu::Gpu;
pub use lake::{Lake, Pool};
pub use material::{Look, Material};
pub use layer::*;
pub use network::{
    CORNER, Footing, Junction, Near, Network, PackedFall, PackedPiece, Pathway, STOREY, Taper, Tiles, Way,
    corner, mark, rounded,
};
pub use planting::{
    BUILT_IN, BuiltIn, Group, Import, Object, Planting, Share, find_built_in, key_for,
};
pub use raster::{Area, Raster, Tile};
pub use readback::{half_to_float, read_layer, read_texture};
pub use road::{Pavement, Road, RoadKind, RoadPoint, Surface, Trees};
pub use scene::{Scene, Sun};
pub use terrain::{Atlas, EROSION_FACTOR, EROSION_FORMAT, HeightField, PIECES, Terrain};
pub use town::{Building, BuildingKind, Lines, Town};
pub use water::{River, RiverPoint, Waterfall};
