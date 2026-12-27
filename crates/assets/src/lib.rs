//! Reads textures and models, and prepares them so that the app can load them
//! fast. It knows nothing about scenes, windows or the GPU.

pub mod acts;
pub mod cars;
pub mod club;
pub mod coarse;
mod compress;
pub mod crashes;
pub mod crowd;
pub mod foliage;
pub mod garage;
pub mod ground;
pub mod hand;
mod image;
pub mod import;
pub mod library;
pub mod mesh;
pub mod model;
mod pack;
mod paint;
pub mod people;
pub mod plants;
pub mod props;
pub mod sheet;
pub mod signal;
pub mod simplify;
pub mod sounds;
pub mod sprays;
pub mod story;
pub mod town;
pub mod voices;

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

/// Where the story is written down, which is part of the repository.
pub fn stories() -> PathBuf {
    repository().join("story")
}

/// Where people from Blender lie, which are part of the repository, too.
pub fn characters() -> PathBuf {
    repository().join("people")
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}
