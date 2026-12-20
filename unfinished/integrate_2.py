# Placing, picking, painting and importing, in the app crate.
def sub(path, pairs):
    text = open(path).read()
    for old, new in pairs:
        assert text.count(old) == 1, (path, text.count(old), old[:90])
        text = text.replace(old, new)
    open(path, "w").write(text)

sub("crates/app/src/main.rs", [("mod map;\n", "mod map;\nmod models;\n")])
sub("crates/app/src/brush.rs", [
 ("    Canvas, Command, CommandError, Document, Gpu, HeightField, Id,", "    Canvas, Command, CommandError, Document, Gpu, Group, HeightField, Id,"),
 ("use crate::ground::Ground;\n", "use crate::ground::Ground;\nuse crate::ui::handles::Held;\n"),
 ("    /// Paints where the selected layer applies.\n    Mask,\n", "    /// Paints where the selected layer applies, or where the selected plants grow.\n    Mask,\n"),
 ("    /// Fills a hollow with water, with a single click.\n    Lake,\n}", "    /// Fills a hollow with water, with a single click.\n    Lake,\n    /// Places an object with every click.\n    Place,\n}"),
 ("            Self::Lake => \"Lake\",\n", "            Self::Lake => \"Lake\",\n            Self::Place => \"Place\",\n"),
 ("    /// How far a stamp is turned clockwise, in degrees.\n    pub turn: f32,\n}", "    /// How far a stamp is turned clockwise, in degrees.\n    pub turn: f32,\n    /// What is placed, and the group of assets that is on show.\n    pub asset: String,\n    pub shelf: Group,\n    /// The handle of an object that is being dragged.\n    pub held: Option<Held>,\n}"),
 ("            height: 80.0,\n            turn: 0.0,\n        }", "            height: 80.0,\n            turn: 0.0,\n            asset: String::new(),\n            shelf: Group::Trees,\n            held: None,\n        }"),
 ("        let painting = brush.tool.filter(|&tool| tool != Tool::Lake);\n", "        let clicks = |tool: &Tool| matches!(tool, Tool::Lake | Tool::Place);\n        let painting = brush.tool.filter(|tool| !clicks(tool));\n"),
 ("                    Tool::Stamp | Tool::Mask | Tool::Lake => {", "                    Tool::Stamp | Tool::Mask | Tool::Lake | Tool::Place => {"),
 ("        let layer = scene.layer(selected?)?;\n        let map = layer.map(Canvas::Mask)?;\n        (Work::Mask((**map).clone()), Some(layer.id))\n", "        let map = scene.map(selected?, Canvas::Mask)?;\n        (Work::Mask((**map).clone()), selected)\n"),
 ("        Tool::Lake => (12.0, 0.0),\n", "        Tool::Lake => (12.0, 0.0),\n        Tool::Place => (1.5, 0.0),\n"),
])
sub("crates/app/src/ui/brush.rs", [
 ("                Tool::Mask | Tool::Lake => \"\",\n            });", "                Tool::Mask | Tool::Lake | Tool::Place => \"\",\n            });"),
 ("pub fn properties(ui: &mut Ui, brush: &mut Brush) {\n    let Some(tool) = brush.tool else {\n        return;\n    };\n", "pub fn properties(ui: &mut Ui, brush: &mut Brush, scene: &Scene) {\n    let Some(tool) = brush.tool else {\n        return;\n    };\n    if tool == Tool::Place {\n        title(ui, \"Place\");\n        let name = super::plants::name_of(scene, &brush.asset);\n        empty(ui, &format!(\"{name}: click in the view, as often as you like. Esc stops.\"));\n        ui.add_space(14.0);\n        return;\n    }\n"),
 ("            Tool::Mask | Tool::Lake => \"Paints where the layer applies. Hold Option to erase.\",", "            Tool::Mask | Tool::Lake | Tool::Place => \"Paints where it applies. Hold Option to erase.\","),
 ("use studio_core::Stamp;\n", "use studio_core::{Scene, Stamp};\n"),
])
sub("crates/app/src/ui/mod.rs", [
 ("mod brush;\nmod lakes;\nmod layers;\n", "mod brush;\npub mod handles;\nmod lakes;\nmod layers;\nmod plants;\n"),
 ("use std::sync::Arc;\n", "use std::collections::HashMap;\nuse std::sync::Arc;\n"),
 ("    Panel, Rect, Response, RichText, ScrollArea, Sense, Separator, Slider, Stroke, TextStyle,\n    Theme, Ui, vec2,\n", "    Panel, PointerButton, Rect, Response, RichText, ScrollArea, Sense, Separator, Slider, Stroke,\n    TextStyle, TextureHandle, Theme, Ui, vec2,\n"),
 ("    pub setup: Option<&'a Setup>,\n    /// Changes to the scene", "    pub setup: Option<&'a Setup>,\n    /// A picture of every asset, and how many forms it has.\n    pub pictures: &'a HashMap<String, TextureHandle>,\n    pub counts: &'a HashMap<String, u32>,\n    /// Which way the user has clicked in the view, without a tool in hand.\n    pub clicked: &'a mut Option<Vec3>,\n    /// Changes to the scene"),
 ("/// What the interface needs to know about the ground.\npub trait Land {", "impl Workbench<'_> {\n    /// How many forms an asset has.\n    pub fn forms(&self, asset: &str) -> u32 {\n        self.counts.get(asset).copied().unwrap_or(1)\n    }\n}\n\n/// What the interface needs to know about the ground.\npub trait Land {"),
 ("                layers::list(ui, bench);\n                ui.add_space(14.0);\n                lakes::list(ui, bench);\n", "                layers::list(ui, bench);\n                ui.add_space(14.0);\n                lakes::list(ui, bench);\n                ui.add_space(14.0);\n                plants::list(ui, bench);\n"),
 ("                brush::properties(ui, bench.brush);\n", "                brush::properties(ui, bench.brush, bench.scene);\n"),
 ("                lakes::properties(ui, bench);\n                properties(", "                lakes::properties(ui, bench);\n                plants::properties(ui, bench);\n                properties("),
 ("        .default_size(110.0)\n        .size_range(70.0..=360.0)\n        .resizable(true)\n        .frame(panel)\n        .show(ui, |ui| {\n            title(ui, \"Assets\");\n            empty(\n                ui,\n                \"No assets yet. Rocks, plants and imports arrive in milestone 5.\",\n            );\n        });\n", "        .default_size(150.0)\n        .size_range(70.0..=360.0)\n        .resizable(true)\n        .frame(panel)\n        .show(ui, |ui| plants::shelf(ui, bench));\n"),
 ("            let brush_in_hand = bench.brush.tool.is_some();\n", "            // A tool or a handle takes the main button, which otherwise moves the view.\n            let on_handle = handles::show(ui, &viewport, bench);\n            let brush_in_hand = bench.brush.tool.is_some() || on_handle;\n"),
 ("            *bench.pointer = brush::point(ui, &viewport, bench);\n", "            *bench.pointer = brush::point(ui, &viewport, bench);\n            if !brush_in_hand {\n                *bench.clicked = click(ui, &viewport, bench.view);\n            }\n"),
 ("fn tools(ui: &mut Ui, bench: &mut Workbench<'_>) {\n", '''/// Which way a click went, if the pointer stayed where it was pressed.
fn click(ui: &Ui, viewport: &Response, view: &ViewState) -> Option<Vec3> {
    const STILL: f32 = 4.0;
    if !viewport.drag_stopped_by(PointerButton::Primary) {
        return None;
    }
    let (from, at) = ui.input(|input| {
        let pointer = &input.pointer;
        (pointer.press_origin(), pointer.latest_pos())
    });
    // egui forgets where the button went down once it is up.
    let from = from.or_else(|| at.map(|at| at - viewport.total_drag_delta().unwrap_or_default()))?;
    let at = at.filter(|at| at.distance(from) < STILL && viewport.rect.contains(*at))?;
    Some(view.ray(at, viewport.rect))
}

fn tools(ui: &mut Ui, bench: &mut Workbench<'_>) {
'''),
 ("        let hint = match (bench.brush.tool, bench.view.mode) {\n", "        let hint = match (bench.brush.tool, bench.view.mode) {\n            (Some(crate::brush::Tool::Place), _) => \"Click to place it, two fingers or the right button to look around, Esc to stop\",\n"),
 ("            for (label, scene) in [\n", "            for (label, scene) in [\n") if False else ("    let import = FileAction::ImportHeightmap;\n    choose(ui, \"Import heightmap…\", None, import);\n", "    let import = FileAction::ImportHeightmap;\n    choose(ui, \"Import heightmap…\", None, import);\n    choose(ui, \"Import model…\", None, FileAction::ImportModel);\n"),
 ("        pointer: Option<Pointer>,\n        time: f64,\n        viewport: Rect,\n", "        pointer: Option<Pointer>,\n        clicked: Option<Vec3>,\n        time: f64,\n        viewport: Rect,\n"),
 ("                pointer: None,\n                scene,\n", "                pointer: None,\n                clicked: None,\n                scene,\n"),
 ("                    setup: None,\n                    commands: &mut self.commands,\n", "                    setup: None,\n                    pictures: &HashMap::new(),\n                    counts: &HashMap::new(),\n                    clicked: &mut self.clicked,\n                    commands: &mut self.commands,\n"),
])
sub("crates/app/src/navigate.rs", [("    fn ray(&self, pointer: Pos2, viewport: Rect) -> Vec3 {", "    pub fn ray(&self, pointer: Pos2, viewport: Rect) -> Vec3 {")])
sub("crates/app/src/files.rs", [
 ("    ImportHeightmap,\n    Quit,\n}", "    ImportHeightmap,\n    ImportModel,\n    Quit,\n}"),
 ("    OpenWhich,\n    ImportWhich,\n}", "    OpenWhich,\n    ImportWhich,\n    ImportModelWhich,\n}"),
 ("    Import(PathBuf),\n    NeverMind,\n}", "    Import(PathBuf),\n    ImportModel(PathBuf),\n    NeverMind,\n}"),
 ("            FileAction::ImportHeightmap => Next::Ask(Question::ImportWhich),\n", "            FileAction::ImportHeightmap => Next::Ask(Question::ImportWhich),\n            FileAction::ImportModel => Next::Ask(Question::ImportModelWhich),\n"),
 ("            Answer::Import(path) => import(studio, &path),\n", "            Answer::Import(path) => import(studio, &path),\n            Answer::ImportModel(path) => {\n                studio.import_model(&path, None, None);\n                Ok(())\n            }\n"),
 ("/// Where projects go unless the user chooses another place.\n", '''/// Where imported models wait until their project is saved.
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
'''),
 ("        let scene = project::load(&self.copy()).ok()?;\n", '''        let mut scene = project::load(&self.copy()).ok()?;
        // The copy goes away once everything is saved, so its models move out.
        for import in &mut scene.imports {
            let to = models_folder().join(&import.file);
            let moved = fs::create_dir_all(models_folder())
                .and_then(|()| fs::copy(&import.path, &to));
            if moved.is_ok() {
                import.path = to;
            }
        }
'''),
])
sub("crates/app/src/window.rs", [
 ("            Question::ImportWhich => {\n", '''            Question::ImportModelWhich => {
                let file = AsyncFileDialog::new()
                    .set_parent(window)
                    .add_filter("Models", &["glb", "gltf", "obj"])
                    .pick_file();
                reply(Box::pin(async move {
                    let file = file.await;
                    let chosen = file.map(|it| Answer::ImportModel(it.path().into()));
                    chosen.unwrap_or(Answer::NeverMind)
                }));
            }
            Question::ImportWhich => {
'''),
 ("                // If nobody waits for it any more, it is done all the same.\n                let _ = reply.send(desk.answer(*call));\n", '''                // If nobody waits for it any more, it is done all the same.
                match *call {
                    // This takes a while, so the reply comes later.
                    Call::ImportAsset(wanted) => desk.import(&wanted, reply),
                    call => drop(reply.send(desk.answer(call))),
                }
'''),
 ("    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {\n        let Some(main) = &self.main else { return };\n", "    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {\n        let Some(main) = &mut self.main else { return };\n        // Models are finished even while the window is hidden.\n        if main.studio.finish_imports(&self.gpu) {\n            main.wake();\n        }\n"),
])
sub("crates/app/src/studio.rs", [
 ("use std::path::Path;\nuse std::time::{Duration, Instant};\n", "use std::collections::HashMap;\nuse std::path::{Path, PathBuf};\nuse std::time::{Duration, Instant};\n"),
 ("use glam::{UVec2, uvec2, vec2};\n", "use glam::{UVec2, Vec3, uvec2, vec2, vec3};\n"),
 ("use studio_core::{Command, CommandError, Document, Gpu, HeightField, Id, Lake, Pool, Scene};\nuse studio_render::{GpuTimer, Renderer, View, World};\n", "use studio_core::{\n    Command, CommandError, Document, Gpu, HeightField, Id, Lake, Object, Pool, Scene,\n};\nuse studio_mcp::{Reply, oneshot};\nuse studio_render::{GpuTimer, Renderer, View, World};\n"),
 ("use crate::ground::Ground;\n", "use crate::ground::Ground;\nuse crate::models::Importing;\n"),
 ("use crate::files::FileAction;\n", "use crate::files::{self, FileAction};\n"),
 ("    pub setup: Option<Setup>,\n    meter: Meter,\n", "    pub setup: Option<Setup>,\n    /// The models of the project that the renderer has, if it has the library.\n    loaded: Option<Vec<(String, PathBuf)>>,\n    pictures: HashMap<String, egui::TextureHandle>,\n    counts: HashMap<String, u32>,\n    /// Models on their way, and who waits for them.\n    importing: Vec<(Importing, Option<oneshot::Sender<Reply>>)>,\n    meter: Meter,\n"),
 ("            setup: None,\n            meter: Meter::default(),\n", "            setup: None,\n            loaded: None,\n            pictures: HashMap::new(),\n            counts: HashMap::new(),\n            importing: Vec::new(),\n            meter: Meter::default(),\n"),
 ("        if let Err(problem) = self.renderer.load(gpu, &studio_assets::library_folder(), &[]) {\n            eprintln!(\"{problem}\");\n            self.tell(\n                \"Textures are missing. Run scripts/fetch-assets.py, then cargo run --release --bin prepare-assets.\".into(),\n            );\n        }\n    }\n", '''        if let Err(problem) = self.take_models(gpu) {
            eprintln!("{problem}");
            self.tell(
                "Textures are missing. Run scripts/fetch-assets.py, then cargo run --release --bin prepare-assets.".into(),
            );
        }
    }

    /// Gives the renderer the library and the models of the project.
    fn take_models(&mut self, gpu: &Gpu) -> Result<(), String> {
        let models = project_models(self.scene());
        self.renderer
            .load(gpu, &studio_assets::library_folder(), &models)?;
        self.loaded = Some(models);
        self.counts.clear();
        for form in self.renderer.forms() {
            *self.counts.entry(form.asset.clone()).or_default() += 1;
        }
        self.pictures.clear();
        for portrait in self.renderer.portraits() {
            let size = [portrait.side as usize; 2];
            let image = egui::ColorImage::from_rgba_unmultiplied(size, &portrait.pixels);
            let options = egui::TextureOptions::LINEAR;
            let texture = self.ctx.load_texture(&portrait.asset, image, options);
            self.pictures.insert(portrait.asset.clone(), texture);
        }
        Ok(())
    }

    /// Notices when models have come into the project or left it.
    pub fn follow_models(&mut self, gpu: &Gpu) {
        let current = project_models(self.document.scene());
        if self.loaded.as_ref().is_some_and(|loaded| *loaded != current)
            && let Err(problem) = self.take_models(gpu)
        {
            // Trying again in every frame would not help.
            self.loaded = Some(current);
            self.tell(format!("Could not load the models: {problem}"));
        }
    }

    /// Begins to bring a model into the project. `reply` is told how it went.
    pub fn import_model(
        &mut self,
        path: &Path,
        name: Option<String>,
        reply: Option<oneshot::Sender<Reply>>,
    ) {
        let importing = Importing::start(path, name, files::models_folder());
        self.mention(&format!("Importing {}…", importing.name));
        self.importing.push((importing, reply));
    }

    /// Takes in models that are ready. Returns whether there are any under way.
    pub fn finish_imports(&mut self, gpu: &Gpu) -> bool {
        let busy = !self.importing.is_empty();
        while let Some(index) = self.importing.iter().position(|(it, _)| it.is_finished()) {
            let (importing, reply) = self.importing.swap_remove(index);
            let name = importing.name.clone();
            let import = importing.finish(self.scene()).and_then(|import| {
                let key = import.key.clone();
                let command = Command::AddImport(import);
                self.apply(command).map_err(|error| error.to_string())?;
                self.follow_models(gpu);
                Ok(key)
            });
            let answer = match import {
                Ok(key) => {
                    self.brush.shelf = studio_core::Group::Imported;
                    self.mention(&format!("{name} is ready. You find it under Assets."));
                    let import = self.scene().imports.iter().find(|it| it.key == key);
                    let import = import.expect("it was just added");
                    let [width, height, depth] = import.size.to_array();
                    Reply {
                        text: json!({
                            "asset": key,
                            "name": name,
                            "metres": { "width": width, "height": height, "depth": depth },
                            "triangles": import.triangles,
                        })
                        .to_string(),
                        picture: None,
                        failed: false,
                    }
                }
                Err(problem) => {
                    let problem = format!("Could not import {name}: {problem}");
                    self.tell(problem.clone());
                    Reply::failure(problem)
                }
            };
            if let Some(reply) = reply {
                // Nobody may be waiting any more.
                let _ = reply.send(answer);
            }
        }
        if let Some((importing, _)) = self.importing.first() {
            let news = format!("Importing {}: {}", importing.name, importing.progress());
            self.mention(&news);
            self.ctx.request_repaint_after(Duration::from_millis(200));
        }
        busy
    }
'''),
 ("        let adds = matches!(command, Command::AddLayer { .. } | Command::AddLake(_));\n", "        let adds = matches!(\n            command,\n            Command::AddLayer { .. }\n                | Command::AddLake(_)\n                | Command::AddPlanting(_)\n                | Command::AddObject(_)\n        );\n"),
 ("    /// Lets the brush do what the pointer asks for.\n", '''    /// Puts an object where the user has clicked.
    fn place_object(&mut self, pointer: Option<Pointer>) {
        // Holding the button down is still one click.
        let pressed = self.ctx.input(|input| input.pointer.primary_pressed());
        let at = pointer.filter(|it| it.pressed && pressed).and_then(|it| it.at);
        let Some(at) = at else { return };
        let asset = self.brush.asset.clone();
        let count = self.scene().objects.len() as u32;
        let forms = self.counts.get(&asset).copied().unwrap_or(1);
        // Neighbours should not all look the same, unless they are buildings.
        let built_in = studio_core::find_built_in(&asset).is_some();
        let turn = if built_in { (count * 137 % 360) as f32 - 180.0 } else { 0.0 };
        let object = Object {
            id: Id::default(),
            name: ui::name_of(self.scene(), &asset),
            asset,
            form: count % forms,
            place: vec2(at.x, at.z),
            above: 0.0,
            turn: vec3(0.0, turn, 0.0),
            scale: 1.0,
        };
        if let Err(error) = self.apply(Command::AddObject(object)) {
            self.tell(error.to_string());
        }
    }

    /// Selects the object that a ray from the camera meets first.
    fn pick(&mut self, ray: Vec3) {
        let eye = self.view.camera.eye;
        let ray = ray.normalize();
        let ground = self.heights().raycast(eye, ray, 20_000.0);
        // What stands in a meadow still shows above the ground behind it.
        let furthest = ground.map_or(f32::MAX, |at| at.distance(eye) + 1.0);
        let forms = self.renderer.forms();
        let hits = self.scene().objects.iter().filter_map(|object| {
            let own = forms.iter().filter(|form| form.asset == object.asset);
            let own: Vec<_> = own.collect();
            let form = own.get(object.form as usize % own.len().max(1))?;
            let height = self.heights().height(object.place.x, object.place.y) + object.above;
            let place = vec3(object.place.x, height, object.place.y);
            // Into the object's own space, where its box is straight.
            let back = studio_render::turn(object.turn).conjugate();
            let from = back * (eye - place) / object.scale;
            let along = back * ray / object.scale;
            let one = (Vec3::from(form.low) - from) / along;
            let other = (Vec3::from(form.high) - from) / along;
            let enter = one.min(other).max_element().max(0.0);
            let leave = one.max(other).min_element();
            (enter <= leave && enter < furthest).then_some((enter, object.id))
        });
        let nearest = hits.min_by(|a, b| a.0.total_cmp(&b.0));
        match nearest {
            Some((_, id)) => self.selected = Some(id),
            // A click into the open puts an object down, but nothing else.
            None => {
                let scene = self.document.scene();
                self.selected.take_if(|id| scene.object(*id).is_some());
            }
        }
    }

    /// Lets the brush do what the pointer asks for.
'''),
 ("            return self.fill_hollow(pointer);\n        }\n", "            return self.fill_hollow(pointer);\n        }\n        if self.brush.tool == Some(Tool::Place) {\n            return self.place_object(pointer);\n        }\n"),
 ("            .take_if(|id| scene.layer(*id).is_none() && scene.lake(*id).is_none());\n", "            .take_if(|id| {\n                scene.layer(*id).is_none()\n                    && scene.lake(*id).is_none()\n                    && scene.planting(*id).is_none()\n                    && scene.object(*id).is_none()\n            });\n"),
 ("    pub fn picture(&mut self, gpu: &Gpu, size: UVec2) -> Vec<u8> {\n", "    pub fn picture(&mut self, gpu: &Gpu, size: UVec2) -> Vec<u8> {\n        self.follow_models(gpu);\n"),
 ("        let mut viewport = egui::Rect::NOTHING;\n", "        let mut viewport = egui::Rect::NOTHING;\n        let mut clicked = None;\n        self.finish_imports(gpu);\n"),
 ("                setup: self.setup.as_ref(),\n", "                setup: self.setup.as_ref(),\n                pictures: &self.pictures,\n                counts: &self.counts,\n                clicked: &mut clicked,\n"),
 ("        self.sculpt(gpu, pointer);\n        let dragging", "        self.sculpt(gpu, pointer);\n        if let Some(ray) = clicked {\n            self.pick(ray);\n        }\n        self.follow_models(gpu);\n        let dragging"),
 ("impl ui::Land for Ground {", "/// The models that a scene brings along: what it calls them, and their files.\nfn project_models(scene: &Scene) -> Vec<(String, PathBuf)> {\n    let imports = scene.imports.iter();\n    imports\n        .map(|import| (import.key.clone(), import.path.clone()))\n        .collect()\n}\n\nimpl ui::Land for Ground {"),
 ("    const MIDDLE: Pos2 = pos2(610.0, 352.0);\n", "    const MIDDLE: Pos2 = pos2(610.0, 332.0);\n"),
])
text = open("crates/app/src/ui/mod.rs").read()
text = text.replace("mod plants;\n", "mod plants;\n", 1).replace("use crate::studio::Setup;\n", "use crate::studio::Setup;\n\npub use plants::name_of;\n", 1)
open("crates/app/src/ui/mod.rs", "w").write(text)
print("the app is integrated")
