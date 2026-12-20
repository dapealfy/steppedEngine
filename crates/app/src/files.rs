//! Opens and saves projects, and never lets go of changes without asking.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use studio_core::project::{self, ProjectError};
use studio_core::{Command, Gpu, Heightmap, Layer, LayerKind, Picture, Scene};

use crate::studio::Studio;

/// What the user asks for with the File menu, or by closing the window.
#[derive(Clone, Debug, PartialEq)]
pub enum FileAction {
    New(Box<Scene>),
    Open,
    Save,
    SaveAs,
    ImportHeightmap,
    ImportModel,
    /// Writes files for other programs into the folder for exports.
    Export(crate::export::Kind),
    /// Gathers frames from the camera as it is into a still, and saves it.
    Photo,
    Quit,
}

/// Something that only the user can answer.
#[derive(Clone, Debug, PartialEq)]
pub enum Question {
    /// Whether to save the changes before going on with an action.
    Unsaved(FileAction),
    /// Where to save, and what to go on with after that.
    SaveWhere(Option<FileAction>),
    OpenWhich,
    ImportWhich,
    ImportModelWhich,
}

#[derive(Debug)]
pub enum Answer {
    /// Save the changes, then go on.
    Save(FileAction),
    /// Let go of the changes and go on.
    Discard(FileAction),
    SaveTo(PathBuf, Option<FileAction>),
    Open(PathBuf),
    Import(PathBuf),
    ImportModel(PathBuf),
    NeverMind,
}

/// What the window has to do next.
#[derive(Debug, PartialEq)]
pub enum Next {
    Nothing,
    Ask(Question),
    Quit,
}

/// Keeps track of where the project is and whether it has changed.
pub struct Files {
    folder: Option<PathBuf>,
    /// The scene as it was saved or opened, or the example it started from.
    /// `None` if it has never been on disk.
    saved: Option<Scene>,
    safety: Option<Safety>,
}

impl Files {
    /// For a scene that comes from nowhere, such as an example.
    pub fn new(scene: &Scene) -> Self {
        Self {
            folder: None,
            saved: Some(scene.clone()),
            safety: None,
        }
    }

    /// Finds what to start with: changes that were lost to a crash, the project
    /// that was asked for, or the one from last time. `support` is the app's own
    /// folder. Also returns what to tell the user.
    pub fn start(
        support: Option<PathBuf>,
        wanted: Option<PathBuf>,
        example: Scene,
    ) -> (Self, Scene, Option<String>) {
        let mut safety = support.and_then(Safety::new);
        let mut message = None;
        if let Some((scene, folder)) = safety.as_ref().and_then(Safety::recover) {
            let files = Self {
                folder,
                saved: None,
                safety,
            };
            let text = "These are your unsaved changes from before the app stopped unexpectedly.";
            return (files, scene, Some(text.into()));
        }
        let last = safety.as_ref().and_then(Safety::last_project);
        if let Some(folder) = wanted.or(last) {
            match project::load(&folder) {
                Ok(scene) => {
                    let files = Self {
                        folder: Some(folder),
                        saved: Some(scene.clone()),
                        safety: safety.take(),
                    };
                    return (files, scene, None);
                }
                Err(error) => message = Some(format!("Could not open the project: {error}")),
            }
        }
        let files = Self {
            safety,
            ..Self::new(&example)
        };
        (files, example, message)
    }

    /// What the project is called.
    pub fn name(&self) -> String {
        let name = self.folder.as_ref().and_then(|folder| folder.file_name());
        name.map_or("Untitled".into(), |name| name.to_string_lossy().into())
    }

    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    pub fn is_modified(&self, scene: &Scene) -> bool {
        self.saved.as_ref() != Some(scene)
    }

    pub fn act(&mut self, gpu: &Gpu, studio: &mut Studio, action: FileAction) -> Next {
        match action {
            FileAction::Save => self.save_and(gpu, studio, None),
            FileAction::SaveAs => Next::Ask(Question::SaveWhere(None)),
            FileAction::ImportHeightmap => Next::Ask(Question::ImportWhich),
            FileAction::ImportModel => Next::Ask(Question::ImportModelWhich),
            FileAction::Export(kind) => {
                let done = studio.export(gpu, kind, &self.name());
                match done {
                    Ok((files, about)) => {
                        let place = files.first().and_then(|file| file.parent());
                        let place = place.map(|it| it.display().to_string()).unwrap_or_default();
                        studio.mention(&format!("Exported to {place}. {about}"));
                    }
                    Err(problem) => studio.tell(format!("Could not export: {problem}")),
                }
                Next::Nothing
            }
            FileAction::Photo => {
                match studio.photo(gpu, &self.name()) {
                    Ok(path) => studio.mention(&format!("The photo is in {}.", path.display())),
                    Err(problem) => studio.tell(format!("Could not take a photo: {problem}")),
                }
                Next::Nothing
            }
            // These replace the scene.
            FileAction::New(_) | FileAction::Open | FileAction::Quit => {
                if self.is_modified(studio.scene()) {
                    Next::Ask(Question::Unsaved(action))
                } else {
                    self.go_on(gpu, studio, action)
                }
            }
        }
    }

    pub fn answer(&mut self, gpu: &Gpu, studio: &mut Studio, answer: Answer) -> Next {
        let result = match answer {
            Answer::Save(action) => return self.save_and(gpu, studio, Some(action)),
            Answer::Discard(action) => return self.go_on(gpu, studio, action),
            Answer::NeverMind => return Next::Nothing,
            Answer::SaveTo(folder, action) => match self.save_to(studio.scene(), &folder) {
                Ok(()) => return action.map_or(Next::Nothing, |it| self.go_on(gpu, studio, it)),
                Err(problem) => Err(problem),
            },
            Answer::Open(folder) => self.open(gpu, studio, &folder),
            Answer::Import(path) => import(studio, &path),
            Answer::ImportModel(path) => {
                studio.import_model(&path, None, None);
                Ok(())
            }
        };
        if let Err(problem) = result {
            studio.tell(problem);
        }
        Next::Nothing
    }

    /// Does what replaces the scene, once nothing can be lost any more.
    fn go_on(&mut self, gpu: &Gpu, studio: &mut Studio, action: FileAction) -> Next {
        match action {
            FileAction::New(scene) => {
                self.start_new(gpu, studio, *scene);
                Next::Nothing
            }
            FileAction::Open => Next::Ask(Question::OpenWhich),
            FileAction::Quit => Next::Quit,
            other => self.act(gpu, studio, other),
        }
    }

    fn save_and(&mut self, gpu: &Gpu, studio: &mut Studio, then: Option<FileAction>) -> Next {
        let Some(folder) = self.folder.clone() else {
            return Next::Ask(Question::SaveWhere(then));
        };
        match self.save_to(studio.scene(), &folder) {
            Ok(()) => then.map_or(Next::Nothing, |action| self.go_on(gpu, studio, action)),
            Err(problem) => {
                studio.tell(problem);
                Next::Nothing
            }
        }
    }

    /// Replaces the scene. Whoever calls this makes sure that nothing is lost.
    pub fn start_new(&mut self, gpu: &Gpu, studio: &mut Studio, scene: Scene) {
        self.folder = None;
        self.saved = Some(scene.clone());
        studio.open(gpu, scene);
    }

    /// Opens a project. Whoever calls this makes sure that nothing is lost.
    pub fn open(&mut self, gpu: &Gpu, studio: &mut Studio, folder: &Path) -> Result<(), String> {
        let scene = project::load(folder).map_err(|error| error.to_string())?;
        self.saved = Some(scene.clone());
        self.settle(folder);
        studio.open(gpu, scene);
        Ok(())
    }

    /// Saves into a folder, which is the project's home from then on.
    pub fn save_to(&mut self, scene: &Scene, folder: &Path) -> Result<(), String> {
        let taken = fs::read_dir(folder).is_ok_and(|mut files| files.next().is_some());
        if taken && !project::is_project(folder) {
            return Err(format!(
                "{} holds other files. Choose another name.",
                folder.display()
            ));
        }
        project::save(scene, folder)
            .map_err(|error: ProjectError| format!("Could not save: {error}"))?;
        self.saved = Some(scene.clone());
        self.settle(folder);
        Ok(())
    }

    fn settle(&mut self, folder: &Path) {
        self.folder = Some(folder.into());
        if let Some(safety) = &self.safety {
            safety.remember(folder);
        }
    }

    /// Call it every frame: it keeps a copy of unsaved changes up to date.
    pub fn keep_safe(&mut self, scene: &Scene) {
        let modified = self.is_modified(scene);
        let folder = self.folder.as_deref();
        if let Some(safety) = &mut self.safety {
            safety.follow(scene, modified, folder);
        }
    }

    /// Call it before the app ends on purpose. The copy is for accidents only.
    pub fn finish(&mut self) {
        if let Some(safety) = &mut self.safety {
            safety.clear();
        }
    }
}

/// Adds a heightmap as a layer.
fn import(studio: &mut Studio, path: &Path) -> Result<(), String> {
    let (picture, bits) = Picture::read(path)
        .map_err(|problem| format!("Could not import {}: {problem}", path.display()))?;
    let mut layer = Layer::new(LayerKind::Heightmap(Heightmap {
        centre: glam::Vec2::ZERO,
        width: studio.scene().size,
        lowest: 0.0,
        highest: 500.0,
        picture: picture.into(),
    }));
    if let Some(name) = path.file_stem() {
        layer.name = name.to_string_lossy().chars().take(60).collect();
    }
    let command = Command::AddLayer {
        layer,
        position: None,
    };
    studio.apply(command).map_err(|error| error.to_string())?;
    if bits < 16 {
        studio.tell("This picture has only 256 shades, so its slopes have steps. Smooth them, or use one with 16 bits.".into());
    }
    Ok(())
}

/// Where imported models wait until their project is saved.
#[cfg(not(test))]
pub fn models_folder() -> PathBuf {
    let support = studio_mcp::support_folder();
    support
        .unwrap_or_else(std::env::temp_dir)
        .join("Imported models")
}

#[cfg(test)]
pub fn models_folder() -> PathBuf {
    let folder = format!("terrain-studio-models-{}", std::process::id());
    std::env::temp_dir().join(folder)
}

/// Where projects go unless the user chooses another place.
#[cfg(not(test))]
pub fn projects_folder() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    Some(home.join("Documents").join("Terrain Studio"))
}

/// Tests keep their hands off the user's projects.
#[cfg(test)]
pub fn projects_folder() -> Option<PathBuf> {
    let folder = format!("terrain-studio-projects-{}", std::process::id());
    Some(std::env::temp_dir().join(folder))
}

/// A copy of unsaved changes for when the app or the Mac crashes, and a note of
/// which project was open last.
struct Safety {
    support: PathBuf,
    /// Held as long as the app runs, so that a second one leaves the copy alone.
    _lock: File,
    /// What was copied last, and when.
    copied: Option<(Scene, Instant)>,
    copying: Option<JoinHandle<()>>,
}

impl Safety {
    const PAUSE: Duration = Duration::from_secs(30);

    fn new(support: PathBuf) -> Option<Self> {
        let lock = File::create(support.join("in-use")).ok()?;
        lock.try_lock().ok()?;
        Some(Self {
            support,
            _lock: lock,
            copied: None,
            copying: None,
        })
    }

    fn copy(&self) -> PathBuf {
        self.support.join("Recovered")
    }

    /// Says where the project of the copy belongs.
    fn origin(&self) -> PathBuf {
        self.support.join("recovered-from")
    }

    fn recover(&self) -> Option<(Scene, Option<PathBuf>)> {
        let mut scene = project::load(&self.copy()).ok()?;
        // The copy goes away once everything is saved, so its models move out.
        for import in &mut scene.imports {
            let to = models_folder().join(&import.file);
            let moved =
                fs::create_dir_all(models_folder()).and_then(|()| fs::copy(&import.path, &to));
            if moved.is_ok() {
                import.path = to;
            }
        }
        let folder = fs::read_to_string(self.origin()).ok().map(PathBuf::from);
        Some((scene, folder.filter(|folder| project::is_project(folder))))
    }

    fn last_project(&self) -> Option<PathBuf> {
        let folder = fs::read_to_string(self.support.join("last-project")).ok()?;
        Some(PathBuf::from(folder)).filter(|folder| project::is_project(folder))
    }

    fn remember(&self, folder: &Path) {
        // Forgetting which project was last is no disaster.
        let _ = fs::write(
            self.support.join("last-project"),
            folder.as_os_str().as_encoded_bytes(),
        );
    }

    fn follow(&mut self, scene: &Scene, modified: bool, folder: Option<&Path>) {
        self.copying.take_if(|copying| copying.is_finished());
        if self.copying.is_some() {
            return;
        }
        if !modified {
            if self.copied.is_some() {
                self.clear();
            }
            return;
        }
        let current = self
            .copied
            .as_ref()
            .is_some_and(|(copied, at)| at.elapsed() < Self::PAUSE || copied == scene);
        if current {
            return;
        }
        self.copied = Some((scene.clone(), Instant::now()));
        match folder {
            Some(folder) => {
                let _ = fs::write(self.origin(), folder.as_os_str().as_encoded_bytes());
            }
            None => {
                let _ = fs::remove_file(self.origin());
            }
        }
        // Large maps take a moment, and painted tiles are shared, not copied.
        let (scene, copy) = (scene.clone(), self.copy());
        self.copying = Some(thread::spawn(move || {
            if let Err(error) = project::save(&scene, &copy) {
                eprintln!("no safety copy: {error}");
            }
        }));
    }

    fn clear(&mut self) {
        if let Some(copying) = self.copying.take() {
            let _ = copying.join();
        }
        self.copied = None;
        let _ = fs::remove_dir_all(self.copy());
        let _ = fs::remove_file(self.origin());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::Sun;

    struct Rig {
        gpu: Gpu,
        studio: Studio,
        files: Files,
        folder: PathBuf,
    }

    impl Rig {
        fn new(name: &str) -> Self {
            let gpu = Gpu::open().expect("these tests need a GPU");
            let scene = Scene::new(1024.0);
            let folder = format!("terrain-studio-files-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(folder);
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            Self {
                studio: Studio::new(&gpu, wgpu::TextureFormat::Rgba8Unorm, scene.clone()),
                files: Files::new(&scene),
                gpu,
                folder,
            }
        }

        fn change(&mut self, azimuth: f32) {
            let sun = Sun {
                azimuth,
                elevation: 20.0,
            };
            self.studio.apply(Command::SetSun(sun)).unwrap();
        }

        fn act(&mut self, action: FileAction) -> Next {
            self.files.act(&self.gpu, &mut self.studio, action)
        }

        fn answer(&mut self, answer: Answer) -> Next {
            self.files.answer(&self.gpu, &mut self.studio, answer)
        }
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    fn other() -> FileAction {
        FileAction::New(Box::new(Scene::new(2048.0)))
    }

    #[test]
    fn unsaved_changes_are_never_dropped_without_asking() {
        let mut rig = Rig::new("asking");
        assert_eq!(rig.act(FileAction::Quit), Next::Quit, "nothing to lose yet");
        rig.change(11.0);
        for action in [other(), FileAction::Open, FileAction::Quit] {
            let question = Question::Unsaved(action.clone());
            assert_eq!(rig.act(action), Next::Ask(question));
        }
        assert_eq!(rig.answer(Answer::NeverMind), Next::Nothing);
        assert_eq!(rig.studio.scene().sun.azimuth, 11.0);

        // Saving first needs a place, and then goes on.
        let next = rig.answer(Answer::Save(other()));
        assert_eq!(next, Next::Ask(Question::SaveWhere(Some(other()))));
        let home = rig.folder.join("First");
        let next = rig.answer(Answer::SaveTo(home.clone(), Some(other())));
        assert_eq!(next, Next::Nothing);
        assert_eq!(rig.studio.scene().size, 2048.0);
        assert_eq!(rig.files.name(), "Untitled");

        assert_eq!(rig.answer(Answer::Open(home)), Next::Nothing);
        assert_eq!(rig.studio.scene().sun.azimuth, 11.0);
        assert_eq!(rig.files.name(), "First");
        assert!(!rig.files.is_modified(rig.studio.scene()));

        rig.change(22.0);
        assert_eq!(rig.answer(Answer::Discard(FileAction::Quit)), Next::Quit);
    }

    #[test]
    fn undoing_back_to_the_saved_scene_leaves_nothing_to_save() {
        let mut rig = Rig::new("undo");
        let home = rig.folder.join("Project");
        rig.answer(Answer::SaveTo(home.clone(), None));
        rig.change(33.0);
        assert!(rig.files.is_modified(rig.studio.scene()));
        assert_eq!(rig.act(FileAction::Save), Next::Nothing, "it has a place");
        assert!(!rig.files.is_modified(rig.studio.scene()));
        assert_eq!(project::load(&home).unwrap().sun.azimuth, 33.0);
    }

    #[test]
    fn other_files_are_left_alone() {
        let mut rig = Rig::new("others");
        let taken = rig.folder.join("Photos");
        fs::create_dir(&taken).unwrap();
        fs::write(taken.join("holiday.jpg"), "precious").unwrap();
        rig.change(44.0);
        rig.answer(Answer::SaveTo(taken.clone(), Some(FileAction::Quit)));
        assert!(rig.files.is_modified(rig.studio.scene()), "it was refused");
        assert_eq!(fs::read_dir(&taken).unwrap().count(), 1);
        rig.answer(Answer::Open(taken));
        assert_eq!(rig.studio.scene().sun.azimuth, 44.0);
    }

    #[test]
    fn a_crash_loses_nothing() {
        let rig = Rig::new("crash");
        let support = rig.folder.clone();
        let start = || Files::start(Some(support.clone()), None, Scene::new(1024.0));
        let (mut files, mut scene, message) = start();
        assert_eq!((scene.sun.azimuth, message), (135.0, None));
        scene.sea = Some(12.0);
        files.keep_safe(&scene);
        // A second copy of the app must not take the changes for lost ones.
        assert_eq!(start().1.sea, None);
        let copying = files.safety.as_mut().unwrap().copying.take();
        copying.unwrap().join().unwrap();
        // The app is gone without saying goodbye.
        drop(files);
        let (mut files, scene, message) = start();
        assert_eq!(scene.sea, Some(12.0));
        assert!(message.unwrap().contains("unsaved changes"));
        assert!(files.is_modified(&scene));

        // Once saved, there is nothing left to recover, and it opens by itself.
        files.save_to(&scene, &support.join("Island")).unwrap();
        files.keep_safe(&scene);
        files.finish();
        drop(files);
        let (files, scene, message) = start();
        assert_eq!((scene.sea, message), (Some(12.0), None));
        assert_eq!(files.name(), "Island");
        assert!(!files.is_modified(&scene));
    }

    #[test]
    fn a_heightmap_becomes_a_layer() {
        let mut rig = Rig::new("import");
        let path = rig.folder.join("hills.r16");
        let raw: Vec<u8> = (0..64 * 64_u32)
            .flat_map(|i| ((i % 64 * 1000) as u16).to_le_bytes())
            .collect();
        fs::write(&path, raw).unwrap();
        rig.answer(Answer::Import(path));
        let layer = &rig.studio.scene().layers[0];
        assert_eq!(layer.name, "hills");
        let LayerKind::Heightmap(heightmap) = &layer.kind else {
            panic!("{layer:?}");
        };
        assert_eq!((heightmap.width, heightmap.picture.width), (1024.0, 64));
    }
}
