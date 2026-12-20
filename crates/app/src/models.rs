//! Brings models into the project. Preparing one takes some seconds, so that
//! happens beside the interface.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use studio_core::project::model_name;
use studio_core::{Id, Import, Scene, key_for};

/// A model that is being prepared.
pub struct Importing {
    /// What people will call it.
    pub name: String,
    job: JoinHandle<Result<Import, String>>,
    progress: Arc<Mutex<String>>,
}

impl Importing {
    /// Begins to prepare a model. `keep` is where its result waits until the
    /// project is saved.
    pub fn start(from: &Path, name: Option<String>, keep: PathBuf) -> Self {
        let stem = from.file_stem().unwrap_or_default().to_string_lossy();
        let name = name.unwrap_or_else(|| stem.chars().take(60).collect());
        let progress = Arc::new(Mutex::new(String::from("starting")));
        let job = {
            let (from, name, progress) = (from.to_path_buf(), name.clone(), progress.clone());
            thread::spawn(move || {
                let tell = |what: &str| {
                    let mut progress = progress.lock().unwrap_or_else(PoisonError::into_inner);
                    *progress = what.into();
                };
                prepare(&from, name, &keep, tell)
            })
        };
        Self {
            name,
            job,
            progress,
        }
    }

    /// What it is doing right now.
    pub fn progress(&self) -> String {
        let progress = self.progress.lock();
        progress.unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn is_finished(&self) -> bool {
        self.job.is_finished()
    }

    /// Waits for the result. Its key fits into the scene.
    pub fn finish(self, scene: &Scene) -> Result<Import, String> {
        // A broken file may trip the code that reads it. That only ends its thread.
        let result = self.job.join();
        let import = result.unwrap_or_else(|_| Err("the file makes no sense".into()))?;
        let key = key_for(&import.name, |key| scene.has_asset(key));
        Ok(Import { key, ..import })
    }
}

fn prepare(
    from: &Path,
    name: String,
    keep: &Path,
    tell: impl FnMut(&str),
) -> Result<Import, String> {
    let problem = |error: std::io::Error| format!("{}: {error}", keep.display());
    fs::create_dir_all(keep).map_err(problem)?;
    let draft = keep.join(format!(
        "{}-{:?}.part",
        std::process::id(),
        thread::current().id()
    ));
    let made = studio_assets::import::prepare(from, &draft, tell);
    let made = made.inspect_err(|_| {
        let _ = fs::remove_file(&draft);
    })?;
    let file = model_name(&fs::read(&draft).map_err(problem)?);
    let path = keep.join(&file);
    fs::rename(&draft, &path).map_err(problem)?;
    Ok(Import {
        id: Id::default(),
        key: String::new(),
        name,
        file,
        size: made.size,
        triangles: made.triangles,
        path,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_prepared_beside_the_interface() {
        let folder = format!("terrain-studio-importing-{}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        fs::create_dir_all(&folder).unwrap();
        let from = folder.join("Temple Gate.obj");
        fs::write(&from, "v 0 0 0\nv 1 0 0\nv 0 2 0\nf 1 2 3\n").unwrap();
        let scene = Scene::new(1024.0);
        let importing = Importing::start(&from, None, folder.join("models"));
        let import = importing.finish(&scene).unwrap();
        assert_eq!(
            (import.key.as_str(), import.name.as_str()),
            ("temple_gate", "Temple Gate")
        );
        assert!(import.path.is_file() && import.size.y == 2.0);

        fs::write(&from, "v 0 0\n").unwrap();
        let importing = Importing::start(&from, Some("Broken".into()), folder.join("models"));
        assert!(importing.finish(&scene).is_err());
        let left = fs::read_dir(folder.join("models")).unwrap().count();
        assert_eq!(left, 1, "nothing half-made stays behind");
        fs::remove_dir_all(folder).unwrap();
    }
}
