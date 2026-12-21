//! Reads textures and models, and prepares them so that the app can load them
//! fast. It knows nothing about scenes, windows or the GPU.

mod compress;
mod foliage;
pub mod ground;
mod image;
pub mod import;
pub mod library;
pub mod mesh;
pub mod model;
mod pack;
mod paint;
pub mod plants;
pub mod sheet;
pub mod simplify;
pub mod town;

use std::path::{Path, PathBuf};

pub use compress::{Format, compress, decompress};
pub use image::{Content, Image, linear, srgb};
pub use pack::{Pack, PackWriter};

/// Where prepared textures and models lie: inside the app, or in this
/// repository while the app runs from there.
pub fn library_folder() -> PathBuf {
    let program = std::env::current_exe().unwrap_or_default();
    let bundled = program
        .parent()
        .map(|folder| folder.join("../Resources/library"));
    bundled
        .filter(|folder| folder.is_dir())
        .unwrap_or_else(|| repository().join("library"))
}

/// Where downloads lie, before they are prepared.
pub fn downloads() -> PathBuf {
    repository().join("downloads")
}

/// Where the pictures of signs lie, which are part of the repository.
pub fn drawings() -> PathBuf {
    repository().join("town")
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}
