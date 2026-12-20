//! Reads textures and models, and prepares them so that the app can load them
//! fast. It knows nothing about scenes, windows or the GPU.

mod compress;
pub mod ground;
mod image;
mod pack;

use std::path::{Path, PathBuf};

pub use compress::{Format, compress};
pub use image::{Content, Image, srgb};
pub use pack::{Pack, PackWriter};

/// Where prepared textures and models lie: inside the app, or in this
/// repository while the app runs from there.
pub fn library() -> PathBuf {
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

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}
