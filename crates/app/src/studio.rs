use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui_wgpu::ScreenDescriptor;
use glam::{UVec2, Vec3, uvec2, vec2, vec3};
use serde_json::json;
use studio_core::route::{self, Land, Wishes};
use studio_core::{
    Building, BuildingKind, Command, CommandError, Document, Gpu, HeightField, Id, Lake, Network, Object, Pool, River,
    Road, Scene, Town, Waterfall,
};
use studio_mcp::{Reply, oneshot};
use studio_render::{GpuTimer, Renderer, View, World};

use crate::brush::Laying;
use crate::brush::{self, Brush, Hand, Pointer, Tool};
use crate::files::{self, FileAction};
use crate::ground::Ground;
use crate::models::Importing;
use crate::navigate::{self, ViewState};
use crate::perf::{Frame, Meter};
use crate::play::phone::held::Shot;
use crate::ui::{self, Action, Workbench};

/// Typing the same value again within this many seconds continues the last change.
const PAUSE: f64 = 0.8;

/// The whole app except its window. The window and `--screenshot --ui` both
/// draw with [`Studio::frame`], so a checked screenshot is what the window shows.
pub struct Studio {
    pub document: Document,
    pub ground: Ground,
    pub view: ViewState,
    selected: Option<Id>,
    brush: Brush,
    hand: Hand,
    /// The latest change made in the interface.
    last_change: Option<LastChange>,
    message: Option<Message>,
    /// What to tell MCP clients, if the server runs.
    pub setup: Option<Setup>,
    /// The models of the project that the renderer has, if it has the library.
    loaded: Option<Vec<(String, PathBuf)>>,
    pictures: HashMap<String, egui::TextureHandle>,
    counts: HashMap<String, u32>,
    /// Models on their way, and who waits for them.
    importing: Vec<(Importing, Option<oneshot::Sender<Reply>>)>,
    meter: Meter,
    /// Seconds that the wind has blown. It stands still while nothing is drawn, or
    /// plants would jump whenever an idle window is drawn anew.
    pub wind: f32,
    pub renderer: Renderer,
    /// What the GPU last said about the ground's materials and erosion, and
    /// for which bake and which heights.
    shares: Option<(u64, Arc<Shares>)>,
    traces: Option<(u64, Arc<Traces>)>,
    pub timer: Option<GpuTimer>,
    /// How large Play is drawn, so that it runs evenly.
    pub pace: crate::play::pace::Pace,
    ctx: egui::Context,
    painter: egui_wgpu::Renderer,
    /// The picture behind the cards of glass in Play: which of the renderer's it is, and its name
    /// in the interface.
    glass: Option<(u32, egui::TextureId)>,
    /// The same for the picture of the hand that holds his phone.
    grasp: Option<(u32, egui::TextureId)>,
    /// ▶ Play: the island as a game, and whether the pointer is caught for it.
    pub playing: Option<crate::play::Playing>,
    /// The cars in Play, in the order in which the renderer has them.
    makes: Vec<studio_play::Make>,
    /// Whether Play may be heard: only in a window.
    pub loud: bool,
    caught: bool,
}

/// What lies at every texel of the ground, as the GPU baked it.
pub struct Shares {
    pub side: u32,
    pub texels: Vec<[u8; 8]>,
}

impl Shares {
    /// The shares of the materials nearest to a place, from 0 to 1.
    pub fn at(&self, place: glam::Vec2, size: f32) -> [f32; 8] {
        let last = (self.side - 1) as f32;
        let texel = ((place / size + 0.5) * last).round().clamp(glam::Vec2::ZERO, glam::Vec2::splat(last));
        let index = texel.y as usize * self.side as usize + texel.x as usize;
        self.texels[index].map(|share| f32::from(share) / 255.0)
    }
}

/// Flow, wear and sediment at every sample of the erosion grid.
pub struct Traces {
    pub side: u32,
    pub values: Vec<[f32; 3]>,
}

impl Traces {
    pub fn at(&self, place: glam::Vec2, size: f32) -> [f32; 3] {
        let last = (self.side - 1) as f32;
        let at = ((place / size + 0.5) * last).clamp(glam::Vec2::ZERO, glam::Vec2::splat(last));
        let low = at.floor();
        let t = at - low;
        let get = |x: f32, y: f32| {
            let x = (x as u32).min(self.side - 1) as usize;
            let y = (y as u32).min(self.side - 1) as usize;
            self.values[y * self.side as usize + x]
        };
        let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
        mix(
            mix(get(low.x, low.y), get(low.x + 1.0, low.y), t.x),
            mix(get(low.x, low.y + 1.0), get(low.x + 1.0, low.y + 1.0), t.x),
            t.y,
        )
    }
}

/// Something the user should know for a while.
struct Message {
    text: String,
    /// In seconds.
    until: f64,
    /// Whether it is only news, and nothing went wrong.
    calm: bool,
}

/// How to connect an AI with the app.
pub struct Setup {
    /// A command for Claude Code.
    pub command: String,
    /// For the settings of other clients.
    pub json: String,
}

impl Setup {
    /// `bridge` is where the program that connects clients lies.
    pub fn new(bridge: &Path) -> Self {
        let bridge = bridge.display().to_string();
        let servers = json!({ "mcpServers": { "terrain-studio": { "command": bridge } } });
        Self {
            command: format!("claude mcp add terrain-studio -- \"{bridge}\""),
            json: format!("{servers:#}"),
        }
    }
}

struct LastChange {
    command: Command,
    /// When it was made, in seconds.
    at: f64,
    /// Of the document right after it.
    revision: u64,
}

pub struct FrameOutput {
    pub platform: egui::PlatformOutput,
    /// How long the picture stays right if nothing happens.
    pub repaint_after: Duration,
    pub cost: Frame,
    /// What the user wants done with files.
    pub files: Vec<FileAction>,
    /// Whether the window should now catch the pointer, for Play, or let it go.
    pub catch: Option<bool>,
}

impl Studio {
    /// How far a town reaches that was made with a click, in metres.
    pub const NEW_TOWN: f32 = 200.0;

    pub fn new(gpu: &Gpu, output_format: wgpu::TextureFormat, scene: Scene) -> Self {
        let ctx = egui::Context::default();
        ui::set_style(&ctx);
        let ground = Ground::new(gpu, &scene);
        Self {
            view: ViewState::new(ground.heights(), scene.sea),
            selected: None,
            brush: Brush::default(),
            hand: Hand::default(),
            last_change: None,
            message: None,
            setup: None,
            loaded: None,
            pictures: HashMap::new(),
            counts: HashMap::new(),
            importing: Vec::new(),
            meter: Meter::default(),
            wind: 0.0,
            renderer: Renderer::new(gpu, output_format),
            shares: None,
            traces: None,
            ground,
            document: Document::new(scene),
            timer: GpuTimer::new(gpu),
            pace: Default::default(),
            ctx,
            painter: egui_wgpu::Renderer::new(&gpu.device, output_format, Default::default()),
            glass: None,
            grasp: None,
            playing: None,
            makes: Vec::new(),
            loud: false,
            caught: false,
        }
    }

    /// ▶ Play: on foot where the camera looks, in a car below it, or on a test
    /// drive along the roads of these names.
    pub fn start_play(&mut self, gpu: &Gpu, drive: &[String], ride: bool) -> Result<(), String> {
        let settled = self.settled(gpu);
        let land = crate::play::land(self.document.scene(), &self.ground, settled);
        let camera = self.view.camera;
        let start = if ride {
            studio_play::Start::Riding { eye: camera.eye, forward: camera.forward() }
        } else if drive.is_empty() {
            studio_play::Start::Looking { eye: camera.eye, forward: camera.forward() }
        } else {
            let route = crate::play::route(self.document.scene(), &land.roads, drive)?;
            studio_play::Start::Drive { route, name: drive.join(", ") }
        };
        let mut playing = crate::play::Playing::new(land, camera, start);
        playing.play.bring(self.makes(gpu));
        playing.clock = crate::play::begins_at(self.document.scene().sun, self.loud);
        playing.pack(&self.ctx, self.document.scene(), None, self.loud);
        if self.loud
            && let Err(problem) = playing.open_sound()
        {
            eprintln!("Play is silent: {problem}");
            self.tell(format!("Play is silent: {problem}"));
        }
        self.playing = Some(playing);
        self.ctx.request_repaint();
        Ok(())
    }

    /// Plays the story from one of its parts on.
    pub fn start_story(&mut self, gpu: &Gpu, part: studio_play::story::Part) -> Result<(), String> {
        crate::play::story::takes_place_in(self.document.scene())?;
        let story = crate::play::story::open(part)?;
        let (feet, facing) = story.begins_at().ok_or("nobody knows where this part of the story begins")?;
        let settled = self.settled(gpu);
        let land = crate::play::land(self.document.scene(), &self.ground, settled);
        let start = studio_play::Start::Standing { feet, facing };
        let mut playing = crate::play::Playing::new(land, self.view.camera, start);
        playing.play.bring(self.makes(gpu));
        playing.pack(&self.ctx, self.document.scene(), Some(part), self.loud);
        playing.play.tell(story);
        if self.loud
            && let Err(problem) = playing.open_sound()
        {
            eprintln!("Play is silent: {problem}");
            self.tell(format!("Play is silent: {problem}"));
        }
        self.playing = Some(playing);
        self.ctx.request_repaint();
        Ok(())
    }

    /// The cars that there are in Play. The renderer takes in their models the first
    /// time that somebody plays.
    fn makes(&mut self, gpu: &Gpu) -> Vec<studio_play::Make> {
        if self.makes.is_empty() {
            let path = studio_assets::library_folder().join(studio_assets::garage::FILE);
            self.makes = match self.renderer.load_cars(gpu, &path) {
                Ok(cars) if !cars.is_empty() => studio_play::Make::all(&cars),
                found => {
                    let problem = found.err().unwrap_or("there are none".into());
                    eprintln!("Play has to do without its cars: {problem}");
                    self.renderer.add_car(gpu, &studio_play::STAND_IN);
                    vec![studio_play::Make::stand_in()]
                }
            };
        }
        self.makes.clone()
    }

    /// Back to editing, with the camera where it was.
    pub fn stop_play(&mut self) {
        if let Some(playing) = self.playing.take() {
            self.view.camera = playing.camera;
        }
        self.renderer.clear_movers();
        self.ctx.request_repaint();
    }

    pub fn wants_pointer_lock(&self) -> bool {
        self.playing.as_ref().is_some_and(|playing| !playing.shows_pointer())
    }

    /// The mouse moved while the pointer is caught, in its own units.
    pub fn mouse_moved(&mut self, delta: glam::Vec2) {
        if let Some(playing) = &mut self.playing {
            playing.mouse_moved(delta);
        }
    }

    /// Loads textures and models. Without them the app works, but looks plain.
    pub fn load_library(&mut self, gpu: &Gpu) {
        if let Err(problem) = self.take_models(gpu) {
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
        if self
            .loaded
            .as_ref()
            .is_some_and(|loaded| *loaded != current)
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

    /// Leaves the current scene for another one.
    pub fn open(&mut self, gpu: &Gpu, scene: Scene) {
        if scene.size == self.ground.heights().size() {
            self.ground.finish(gpu, &scene);
        } else {
            self.ground = Ground::new(gpu, &scene);
        }
        let heights = self.ground.heights();
        self.view
            .show_world(heights, scene.sea, navigate::SOUTH_EAST);
        self.document = Document::new(scene);
        self.selected = None;
        self.hand = Hand::default();
        self.last_change = None;
    }

    pub fn context(&self) -> &egui::Context {
        &self.ctx
    }

    pub fn scene(&self) -> &Scene {
        self.document.scene()
    }

    pub fn heights(&self) -> &HeightField {
        self.ground.heights()
    }

    /// Selects what has this name. Returns whether there is such a thing.
    pub fn select(&mut self, name: &str) -> bool {
        let scene = self.document.scene();
        let layers = scene.layers.iter().map(|it| (it.id, &it.name));
        let mut all = layers
            .chain(scene.lakes.iter().map(|it| (it.id, &it.name)))
            .chain(scene.roads.iter().map(|it| (it.id, &it.name)))
            .chain(scene.rivers.iter().map(|it| (it.id, &it.name)))
            .chain(scene.waterfalls.iter().map(|it| (it.id, &it.name)))
            .chain(scene.towns.iter().map(|it| (it.id, &it.name)))
            .chain(scene.buildings.iter().map(|it| (it.id, &it.name)))
            .chain(scene.plantings.iter().map(|it| (it.id, &it.name)))
            .chain(scene.objects.iter().map(|it| (it.id, &it.name)));
        let found = all.find(|it| it.1 == name).map(|it| it.0);
        if found.is_some() {
            self.selected = found;
        }
        found.is_some()
    }

    /// Changes the scene. A layer that this adds is selected.
    pub fn apply(&mut self, command: Command) -> Result<(), CommandError> {
        let adds = matches!(
            command,
            Command::AddLayer { .. }
                | Command::AddLake(_)
                | Command::AddPlanting(_)
                | Command::AddObject(_)
                | Command::AddRoad(_)
                | Command::AddTown(_)
                | Command::AddBuilding(_)
        );
        let outcome = self.document.apply(command)?;
        if adds {
            self.selected = outcome.id;
        }
        Ok(())
    }

    /// Applies a change from the interface. Everything that one drag or one burst
    /// of typing does to a value becomes a single step to undo.
    fn change(&mut self, command: Command) {
        let (now, held_since) = self
            .ctx
            .input(|input| (input.time, input.pointer.press_start_time()));
        let goes_on = self.last_change.as_ref().is_some_and(|last| {
            let same_gesture = match held_since {
                Some(since) => last.at >= since,
                None => now - last.at < PAUSE,
            };
            // Nobody else has changed anything since.
            let latest = last.revision == self.document.revision();
            same_gesture && latest && command.continues(&last.command)
        });
        let result = if goes_on {
            self.document.amend(command.clone()).map(drop)
        } else {
            self.apply(command.clone())
        };
        if let Err(error) = result {
            self.tell(error.to_string());
        }
        self.last_change = Some(LastChange {
            command,
            at: now,
            revision: self.document.revision(),
        });
    }

    /// Shows a problem for some seconds.
    pub fn tell(&mut self, problem: String) {
        self.say(problem, 6.0, false);
    }

    /// Shows what happens for a moment.
    pub fn mention(&mut self, news: &str) {
        self.say(news.into(), 3.0, true);
    }

    fn say(&mut self, text: String, seconds: f64, calm: bool) {
        let until = self.ctx.input(|input| input.time) + seconds;
        self.message = Some(Message { text, until, calm });
        self.ctx
            .request_repaint_after(Duration::from_secs_f64(seconds));
    }

    /// Fills the hollow under the pointer, if it can hold a lake.
    fn fill_hollow(&mut self, pointer: Option<Pointer>) {
        /// How far below its rim a new lake ends, in metres.
        const FREE: f32 = 0.5;
        let pressed = pointer.filter(|pointer| pointer.pressed);
        let Some(at) = pressed.and_then(|pointer| pointer.at) else {
            return;
        };
        self.brush.tool = None;
        let count = self.scene().lakes.len();
        let mut lake = Lake {
            id: Id::default(),
            name: match count {
                0 => "Lake".into(),
                _ => format!("Lake {}", count + 1),
            },
            place: vec2(at.x, at.z),
            level: Lake::BRIM,
        };
        let pool = lake.fill(self.heights(), self.scene().sea);
        let Some(pool) = pool.filter(|pool| pool.depth > 2.0 * FREE) else {
            self.tell("There is no hollow here to hold water. Lower the ground first.".into());
            return;
        };
        lake.level = pool.brim - FREE;
        if let Err(error) = self.apply(Command::AddLake(lake)) {
            self.tell(error.to_string());
        }
    }

    /// Begins a road where the user clicks first, and builds it on to every
    /// place clicked after that.
    fn lay_road(&mut self, pointer: Option<Pointer>) {
        let pressed = self.ctx.input(|input| input.pointer.primary_pressed());
        let at = pointer
            .filter(|it| it.pressed && pressed)
            .and_then(|it| it.at);
        let Some(at) = at else { return };
        let here = vec2(at.x, at.z);
        let scene = self.document.scene();
        let growing = match self.brush.laying {
            Some(Laying::Road(id)) => scene.road(id),
            _ => None,
        };
        let from = match (self.brush.laying, growing) {
            (Some(Laying::Start(place)), _) => place,
            (Some(Laying::Road(_)), Some(road)) => road.points[road.points.len() - 1].place,
            _ => {
                self.brush.laying = Some(Laying::Start(here));
                return;
            }
        };
        let kind = self.brush.road;
        let wishes = Wishes::of(kind);
        let land = Land {
            heights: self.ground.heights(),
            sea: scene.sea,
            pools: self.ground.pools(),
            roads: self.ground.network(),
        };
        let through = [from, here];
        let plan = if self.brush.finding {
            route::find(&land, &through, &wishes)
        } else {
            route::direct(&land, &through, &wishes)
        };
        let plan = match plan {
            Ok(plan) => plan,
            Err(problem) => return self.tell(format!("No road can go there: {problem}.")),
        };
        let growing = growing.cloned();
        let command = match &growing {
            Some(road) => {
                let mut road = road.clone();
                let last = road.points.len() - 1;
                road.points[last].bridge = plan.points[0].bridge;
                road.points.extend(&plan.points[1..]);
                Command::SetRoad(road)
            }
            None => {
                let same = scene.roads.iter().filter(|it| it.kind == kind).count();
                let mut road = Road::new(kind, plan.points.clone());
                road.name = match same {
                    0 => kind.label().into(),
                    _ => format!("{} {}", kind.label(), same + 1),
                };
                Command::AddRoad(road)
            }
        };
        match self.apply(command) {
            Ok(()) => {
                let id = growing.map(|road| road.id).or(self.selected);
                self.brush.laying = id.map(Laying::Road);
                let mut news = format!(
                    "{:.0} m more, rising {:.1} m on 100 m at most",
                    plan.length,
                    plan.steepest * 100.0
                );
                if !plan.bridges.is_empty() {
                    let long: f32 = plan.bridges.iter().sum();
                    news.push_str(&format!(", {long:.0} m of it on a bridge"));
                }
                self.mention(&format!("{news}."));
            }
            Err(error) => self.tell(error.to_string()),
        }
    }

    /// Lets a river run down from where the user clicked, or makes a waterfall
    /// there with a river below it.
    fn make_water(&mut self, pointer: Option<Pointer>) {
        let pressed = self.ctx.input(|input| input.pointer.primary_pressed());
        let at = pointer
            .filter(|it| it.pressed && pressed)
            .and_then(|it| it.at);
        let Some(at) = at else { return };
        let here = vec2(at.x, at.z);
        let waterfall = self.brush.tool == Some(Tool::Waterfall);
        self.brush.tool = None;
        let scene = self.document.scene();
        let land = Land {
            heights: self.ground.heights(),
            sea: scene.sea,
            pools: self.ground.pools(),
            roads: self.ground.network(),
        };
        let mut fall = None;
        let source = if waterfall {
            let down = -land.heights.rise(here.x, here.y);
            let bearing = down.x.atan2(-down.y).to_degrees().rem_euclid(360.0);
            let made = Waterfall::new(here, land.heights.height(here.x, here.y), bearing);
            let (pool, radius) = made.pool();
            let start = pool + made.ahead() * (radius + 2.0);
            fall = Some(made);
            start
        } else {
            here
        };
        let river = match route::trace_river(&land, source) {
            Ok(points) => River::new(points),
            Err(problem) => return self.tell(format!("No river can run from there: {problem}.")),
        };
        let count = scene.rivers.len();
        let river = River {
            name: match count {
                0 => "River".into(),
                _ => format!("River {}", count + 1),
            },
            ..river
        };
        let done = self.document.group(
            if waterfall {
                "Add a waterfall"
            } else {
                "Add a river"
            },
            |document| {
                let river = document.apply(Command::AddRiver(river))?.id;
                match fall {
                    Some(fall) => document.apply(Command::AddWaterfall(fall)).map(|it| it.id),
                    None => Ok(river),
                }
            },
        );
        match done {
            Ok(id) => self.selected = id,
            Err(error) => self.tell(error.to_string()),
        }
    }

    /// Gives a road new heights that suit the ground as it is now.
    fn follow_ground(&mut self, gpu: &Gpu, id: Id) {
        let scene = self.document.scene();
        let Some(road) = scene.road(id).cloned() else {
            return;
        };
        self.ground.finish(gpu, scene);
        let mut others = scene.roads.clone();
        others.retain(|it| it.id != id);
        let others = Network::new(&others, scene.size);
        let land = Land {
            heights: self.ground.heights(),
            sea: scene.sea,
            pools: self.ground.pools(),
            roads: &others,
        };
        let mut wishes = Wishes::of(road.kind);
        wishes.width = road.width;
        let plan = route::follow_ground(&land, &road, &wishes);
        let changed = plan.map(|plan| Road {
            points: plan.points,
            ..road
        });
        let done = changed.map(|road| self.apply(Command::SetRoad(road)));
        match done {
            Ok(Ok(())) => {}
            Ok(Err(error)) => self.tell(error.to_string()),
            Err(problem) => self.tell(format!("The road can't follow the ground: {problem}.")),
        }
    }

    /// Puts an object where the user has clicked.
    fn place_object(&mut self, pointer: Option<Pointer>) {
        // Holding the button down is still one click.
        let pressed = self.ctx.input(|input| input.pointer.primary_pressed());
        let at = pointer
            .filter(|it| it.pressed && pressed)
            .and_then(|it| it.at);
        let Some(at) = at else { return };
        let asset = self.brush.asset.clone();
        let count = self.scene().objects.len() as u32;
        let forms = self.counts.get(&asset).copied().unwrap_or(1);
        // Neighbours should not all look the same, unless they are buildings.
        let built_in = studio_core::find_built_in(&asset).is_some();
        let turn = if built_in {
            (count * 137 % 360) as f32 - 180.0
        } else {
            0.0
        };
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

    /// Where the user has clicked in this frame. Holding the button down is
    /// still one click.
    fn click(&self, pointer: Option<Pointer>) -> Option<glam::Vec2> {
        let pressed = self.ctx.input(|input| input.pointer.primary_pressed());
        let pointer = pointer.filter(|it| it.pressed && pressed)?;
        pointer.at.map(|at| vec2(at.x, at.z))
    }

    /// Builds houses along the streets around a click.
    fn found_town(&mut self, pointer: Option<Pointer>) {
        let Some(centre) = self.click(pointer) else {
            return;
        };
        let network = self.ground.network();
        if network.closest(centre, Self::NEW_TOWN).is_none() {
            return self.tell(
                "There are no streets here for houses to stand at. Lay some with the road tool first."
                    .into(),
            );
        }
        self.brush.tool = None;
        let count = self.scene().towns.len();
        let name = match count {
            0 => "Town".into(),
            _ => format!("Town {}", count + 1),
        };
        let town = Town {
            seed: count as u32 + 1,
            ..Town::new(&name, centre, Self::NEW_TOWN)
        };
        if let Err(error) = self.apply(Command::AddTown(town)) {
            self.tell(error.to_string());
        }
    }

    /// Puts a building where the user has clicked, with its front to the road.
    fn place_building(&mut self, pointer: Option<Pointer>) {
        let Some(place) = self.click(pointer) else {
            return;
        };
        let kind = self.brush.building;
        let facing = facing_road(self.ground.network(), kind, place);
        let seed = self.scene().buildings.len() as u32 + 1;
        let building = Building::new(kind, place, facing, seed);
        if let Err(error) = self.apply(Command::AddBuilding(building)) {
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
        // Houses stand in front of what is behind them.
        let settled = self.renderer.settled();
        let limit = nearest.map_or(furthest, |it| it.0);
        let house = settled
            .pick(eye, ray, limit)
            .map(|(away, index)| (away, settled.lots[index].owner));
        let nearest = house.or(nearest);
        // Without an object in the way, the road at that place.
        let network = self.ground.network();
        let road = ground
            .and_then(|at| network.at(vec2(at.x, at.z)))
            .filter(|near| near.edge < 1.5)
            .map(|near| network.ways[near.way].id);
        match nearest.map(|it| it.1).or(road) {
            Some(id) => self.selected = Some(id),
            // A click into the open puts an object down, but nothing else.
            None => {
                let scene = self.document.scene();
                let picked = |id: &mut Id| {
                    scene.object(*id).is_some()
                        || scene.road(*id).is_some()
                        || scene.town(*id).is_some()
                        || scene.building(*id).is_some()
                };
                self.selected.take_if(picked);
            }
        }
    }

    /// Lets the brush do what the pointer asks for.
    fn sculpt(&mut self, gpu: &Gpu, pointer: Option<Pointer>) {
        if self.brush.tool == Some(Tool::Lake) {
            return self.fill_hollow(pointer);
        }
        if self.brush.tool == Some(Tool::Place) {
            return self.place_object(pointer);
        }
        if self.brush.tool == Some(Tool::Road) {
            return self.lay_road(pointer);
        }
        if matches!(self.brush.tool, Some(Tool::River | Tool::Waterfall)) {
            return self.make_water(pointer);
        }
        if self.brush.tool == Some(Tool::Town) {
            return self.found_town(pointer);
        }
        if self.brush.tool == Some(Tool::Building) {
            return self.place_building(pointer);
        }
        self.brush.laying = None;
        let seconds = self.ctx.input(|input| input.stable_dt.min(0.1));
        let made = self.hand.work(
            gpu,
            &mut self.document,
            &self.ground,
            self.selected,
            (&self.brush, pointer),
            seconds,
        );
        match made {
            Ok(None) => {}
            Ok(layer) => self.selected = layer,
            Err(error) => self.tell(error.to_string()),
        }
        if pointer.is_some_and(|pointer| pointer.pressed) {
            // A brush goes on working while it is held still.
            self.ctx.request_repaint();
        }
    }

    fn step(&mut self, back: bool) {
        if back {
            self.document.undo();
        } else {
            self.document.redo();
        }
        self.outside_change();
    }

    /// Takes note that the scene has changed without the interface.
    pub fn outside_change(&mut self) {
        self.last_change = None;
        // What was selected may be gone.
        let scene = self.document.scene();
        self.selected.take_if(|id| {
            scene.layer(*id).is_none()
                && scene.lake(*id).is_none()
                && scene.planting(*id).is_none()
                && scene.object(*id).is_none()
                && scene.road(*id).is_none()
                && scene.river(*id).is_none()
                && scene.waterfall(*id).is_none()
                && scene.town(*id).is_none()
                && scene.building(*id).is_none()
        });
    }

    /// Moves the camera along the path that measurements use.
    pub fn tour(&mut self, seconds: f32) {
        self.view.tour(self.ground.heights(), seconds);
    }

    /// Writes files for other programs into the folder for this project's exports.
    pub fn export(
        &mut self,
        gpu: &Gpu,
        kind: crate::export::Kind,
        project: &str,
    ) -> Result<(Vec<PathBuf>, String), String> {
        let folder = crate::export::folder(project).ok_or("there is no folder for projects")?;
        if kind == crate::export::Kind::Unity {
            let written = self.export_unity(gpu, &folder)?;
            return Ok((written.files, written.note));
        }
        if kind == crate::export::Kind::Buildings {
            return self.export_buildings(gpu, &folder);
        }
        self.ground.finish(gpu, self.document.scene());
        let splat = (kind == crate::export::Kind::SplatMaps).then(|| {
            let shares = self.material_shares(gpu);
            (shares.side, shares.texels.clone())
        });
        // Kerbs open where the paths between houses begin.
        let network = match kind {
            crate::export::Kind::Meshes => self.settled(gpu).roads.clone(),
            _ => self.ground.network().clone(),
        };
        let scene = self.document.scene();
        crate::export::write(kind, &folder, scene, self.ground.heights(), &network, splat)
    }

    /// Everything that was built on the finished ground.
    fn settled(&mut self, gpu: &Gpu) -> Arc<studio_render::Settled> {
        self.ground.finish(gpu, self.document.scene());
        // A small picture waits until every house stands.
        self.picture(gpu, UVec2::splat(64), 1);
        self.renderer.settled().clone()
    }

    fn export_buildings(&mut self, gpu: &Gpu, folder: &Path) -> Result<(Vec<PathBuf>, String), String> {
        let settled = self.settled(gpu);
        let to = folder.join("Buildings");
        let tiles = crate::houses::write(&to, &settled, crate::houses::pictures().as_deref())?;
        if tiles.is_empty() {
            std::fs::remove_dir_all(&to).map_err(|error| error.to_string())?;
            return Err("nothing is built in this world: there are no towns, buildings or poles".into());
        }
        let triangles: usize = tiles.iter().map(|it| it.triangles[0]).sum();
        let note = format!(
            "{} buildings and {} poles in {} files, {:.1} million triangles, with four levels of detail each, LOD0 to LOD3. places.json says where each file belongs. Y is up, Z is south.",
            settled.lots.len(),
            settled.poles.len(),
            tiles.len(),
            triangles as f32 / 1e6,
        );
        crate::houses::write_places(&to, &tiles)?;
        Ok((vec![to], note))
    }

    /// What lies at every texel of the finished ground: texels along each side,
    /// and the shares of the scene's materials from 0 to 255, bottom first.
    pub fn material_shares(&mut self, gpu: &Gpu) -> Arc<Shares> {
        self.ground.finish(gpu, self.document.scene());
        // A small picture bakes the materials for the finished ground.
        self.picture(gpu, UVec2::splat(64), 1);
        let generation = self.renderer.splat().generation();
        if let Some((known, shares)) = &self.shares
            && *known == generation
        {
            return shares.clone();
        }
        let (side, texels) = self.renderer.splat().read(gpu);
        let shares = Arc::new(Shares { side, texels });
        self.shares = Some((generation, shares.clone()));
        shares
    }

    /// Flow, wear and sediment as erosion left them on the finished ground.
    pub fn erosion_traces(&mut self, gpu: &Gpu) -> Arc<Traces> {
        self.ground.finish(gpu, self.document.scene());
        let revision = self.ground.revision();
        if let Some((known, traces)) = &self.traces
            && *known == revision
        {
            return traces.clone();
        }
        // Finished, the full terrain is shown.
        let maps = self.ground.shown().erosion_maps();
        let side = maps.width();
        let bytes = studio_core::read_texture(gpu, maps);
        let values = bytes
            .chunks_exact(8)
            .map(|texel| {
                let channel = |at: usize| {
                    studio_core::half_to_float(u16::from_le_bytes([texel[at], texel[at + 1]]))
                };
                [channel(0), channel(2), channel(4)]
            })
            .collect();
        let traces = Arc::new(Traces { side, values });
        self.traces = Some((revision, traces.clone()));
        traces
    }

    /// Refresh just the ground on an unchanged world, without rewriting its models.
    pub fn export_unity_ground(&mut self, gpu: &Gpu, folder: &Path) -> Result<(), String> {
        self.settled(gpu);
        crate::unity::write_surface(folder, gpu, &self.renderer, self.ground.heights())
    }

    /// Writes the folder for a Unity project into `assets`, with the camera as
    /// it is now for a picture to compare.
    pub fn export_unity(
        &mut self,
        gpu: &Gpu,
        assets: &Path,
    ) -> Result<crate::unity::Written, String> {
        let shares = self.material_shares(gpu);
        let settled = self.settled(gpu);
        let camera = self.view.camera;
        let target = camera.eye + camera.forward() * 300.0;
        let splat = crate::unity::Splat {
            side: shares.side,
            texels: &shares.texels,
        };
        let scene = self.document.scene();
        let view = (camera.eye, target, camera.fov.to_degrees());
        let baked = self.renderer.bake_plants(gpu, scene, self.ground.heights())?;
        let mut written = crate::unity::write(assets, scene, self.ground.heights(), &splat, &settled, view, baked)?;

        crate::unity::write_surface(&assets.join(crate::unity::FOLDER), gpu, &self.renderer, self.ground.heights())?;

        // A picture from straight above, north at the top, for the game's mini-map.
        let half = 0.5 * scene.size;
        let area = studio_mcp::Bounds {
            west: -half,
            east: half,
            north: -half,
            south: half,
        };
        let lowest = self.ground.heights().range().0;
        self.view.camera = crate::map::camera(&area, lowest);
        let size = UVec2::splat(2048);
        let pixels = self.picture(gpu, size, 4);
        self.view.camera = camera;
        let path = assets.join(crate::unity::FOLDER).join("minimap.png");
        crate::export::photo(&path, size, &pixels)?;
        written.note += " minimap.png shows the world from above, north at the top.";
        Ok(written)
    }

    /// Gathers frames from the camera as it is now into a still as large as
    /// the viewport, and saves it with the exports.
    pub fn photo(&mut self, gpu: &Gpu, project: &str) -> Result<PathBuf, String> {
        const FRAMES: u32 = 48;
        let size = self.view.shown.max(UVec2::splat(64));
        let folder = crate::export::folder(project).ok_or("there is no folder for projects")?;
        std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |it| it.as_secs());
        let path = folder.join(format!("Photo {stamp}.png"));
        let pixels = self.picture(gpu, size, FRAMES);
        crate::export::photo(&path, size, &pixels)?;
        Ok(path)
    }

    /// Draws the scene alone, without the interface, from `frames` frames.
    pub fn picture(&mut self, gpu: &Gpu, size: UVec2, frames: u32) -> Vec<u8> {
        self.follow_models(gpu);
        let view = View {
            camera: self.view.camera,
            grid: self.view.grid && self.playing.is_none(),
            sky_engine: self.playing.is_some(),
            time: self.wind,
            ..Default::default()
        };
        loop {
            let world = World {
                scene: self.document.scene(),
                terrain: self.ground.shown(),
                heights: self.ground.heights(),
                pools: self.ground.pools(),
                roads: self.ground.network(),
                revision: self.ground.revision(),
            };
            let pixels = self.renderer.photo(gpu, world, &view, size, frames);
            // Where the towns only stand since this picture, it shows the ground before it was levelled for them.
            if !self.ground.level(gpu, self.renderer.settled()) {
                return pixels;
            }
        }
    }

    /// Draws his hand with the phone, which the interface lays over the world, and before that the
    /// page that its glass shows.
    fn draw_hand(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, shot: &Shot, page: Vec<egui::epaint::ClippedShape>, scale: f32) {
        let Some(paper) = self.renderer.page(gpu, shot.page) else { return };
        let shapes = self.ctx.tessellate(page, scale);
        let screen = ScreenDescriptor { size_in_pixels: shot.page.into(), pixels_per_point: scale };
        let mut own = gpu.device.create_command_encoder(&Default::default());
        self.painter.update_buffers(&gpu.device, &gpu.queue, &mut own, &shapes, &screen);
        {
            let mut pass = own
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("page of a phone"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &paper,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            self.painter.render(&mut pass, &shapes, &screen);
        }
        // Before the interface of the window takes the same buffers.
        gpu.queue.submit([own.finish()]);
        self.renderer.hold(gpu, encoder, &shot.grip, shot.size);
        if let Some((made, picture)) = self.renderer.hand(gpu)
            && let Some((before, texture)) = self.grasp.as_mut().filter(|it| it.0 != made)
        {
            self.painter.update_egui_texture_from_wgpu_texture(&gpu.device, &picture, wgpu::FilterMode::Linear, *texture);
            *before = made;
        }
    }

    /// Runs the interface, applies what it asks for and draws everything onto
    /// `target`. `interval` is the time since the last frame, if there was no pause.
    pub fn frame(
        &mut self,
        gpu: &Gpu,
        input: egui::RawInput,
        target: &wgpu::TextureView,
        size: UVec2,
        interval: Option<f32>,
    ) -> FrameOutput {
        let started = Instant::now();
        let gpu_ms = self.timer.as_mut().and_then(|timer| timer.take(gpu));

        let time = input.time.unwrap_or_default();
        // For the world little time passes while he looks for something.
        let pace = self.playing.as_ref().map_or(1.0, |it| it.pace());
        let passed = interval.map(|it| pace * it);
        self.wind += passed.unwrap_or_default();
        self.message.take_if(|message| message.until <= time);
        let (mut commands, mut actions) = (Vec::new(), Vec::new());
        let mut pointer = None;
        let mut viewport = egui::Rect::NOTHING;
        let mut clicked = None;
        self.finish_imports(gpu);
        let mut leave = false;
        if let Some(playing) = &mut self.playing {
            if self.grasp.is_none()
                && let Some((made, picture)) = self.renderer.hand(gpu)
            {
                let texture = self.painter.register_native_texture(&gpu.device, &picture, wgpu::FilterMode::Linear);
                self.grasp = Some((made, texture));
            }
            playing.display.handset.hand = self.grasp.map(|it| it.1);
        }
        let mut output = self.ctx.run_ui(input, |ui| {
            if let Some(playing) = &mut self.playing {
                // Advance once, even if egui asks for another layout pass.
                if ui.ctx().current_pass_index() == 0 {
                    let seconds = passed.unwrap_or(1.0 / 60.0).min(0.1);
                    leave = playing.update(ui.ctx(), seconds, self.wind, self.renderer.sun(self.document.scene()));
                }
                viewport = crate::play::overlay(ui, playing, self.document.scene());
                return;
            }
            let mut bench = Workbench {
                document: &self.document,
                scene: self.document.scene(),
                ground: &self.ground,
                view: &mut self.view,
                selected: &mut self.selected,
                brush: &mut self.brush,
                pointer: &mut pointer,
                reading: self.meter.reading(),
                message: self
                    .message
                    .as_ref()
                    .map(|message| (message.text.as_str(), message.calm)),
                setup: self.setup.as_ref(),
                pictures: &self.pictures,
                counts: &self.counts,
                houses: &self.renderer.settled().counts,
                clicked: &mut clicked,
                commands: &mut commands,
                actions: &mut actions,
            };
            viewport = ui::show(ui, &mut bench);
        });
        for command in commands {
            self.change(command);
        }
        let mut files = Vec::new();
        for action in actions {
            match action {
                Action::Undo => self.step(true),
                Action::Redo => self.step(false),
                Action::File(action) => files.push(action),
                Action::FollowGround(id) => self.follow_ground(gpu, id),
                Action::Story(part) => {
                    if let Err(problem) = self.start_story(gpu, part) {
                        self.tell(problem);
                    }
                }
                Action::Play => {
                    if let Err(problem) = self.start_play(gpu, &[], false) {
                        self.tell(problem);
                    }
                }
            }
        }
        if let Some(playing) = &mut self.playing {
            playing.follow_plants(gpu, &self.renderer, self.document.scene());
            self.view.camera = playing.camera();
            playing.show(gpu, &mut self.renderer, passed.unwrap_or(1.0 / 60.0).min(0.1));
            // Playing moves on all the time.
            self.ctx.request_repaint();
            if leave {
                self.stop_play();
            }
        }
        let lock = self.wants_pointer_lock();
        let catch = (lock != self.caught).then(|| {
            self.caught = lock;
            self.caught
        });
        self.sculpt(gpu, pointer);
        if let Some(ray) = clicked {
            self.pick(ray);
        }
        self.follow_models(gpu);
        let dragging = self.ctx.input(|input| input.pointer.any_down());
        if self.ground.follow(gpu, self.document.scene(), dragging) {
            self.ctx.request_repaint();
        }
        self.ground.level(gpu, self.renderer.settled());

        let device = &gpu.device;
        let scale = output.pixels_per_point;
        let corner = |at: egui::Pos2| {
            uvec2((at.x * scale).round() as u32, (at.y * scale).round() as u32).min(size)
        };
        let (from, to) = (corner(viewport.min), corner(viewport.max));
        let shown = to.saturating_sub(from).max(UVec2::ONE);
        /// A film can be drawn so small along each side when a scene of it costs too much, and the
        /// game only so small: there one looks at what is far away.
        const FILM: f32 = 0.45;
        const GAME: f32 = 0.72;
        /// So many pixels a film has in a cinema. Its frames are blended into no more of them.
        const CINEMA: f32 = 2048.0 * 858.0;
        let screen = self.playing.as_ref().and_then(|it| it.play.scene());
        let (film, framed) = screen.map_or((false, false), |it| (it.bars > 0.5, it.framed));
        let fine = if framed { (CINEMA / shown.element_product() as f32).sqrt().min(1.0) } else { 1.0 };
        let pace = self.playing.is_some().then(|| self.pace.next(gpu_ms, if film { FILM } else { GAME }));
        let share = self.view.resolution * pace.unwrap_or(1.0);
        let drawn = (shown.as_vec2() * share).round().as_uvec2();
        self.view.drawn = drawn.max(UVec2::ONE);
        self.view.shown = shown;

        let mut encoder = device.create_command_encoder(&Default::default());
        let view = View {
            camera: self.view.camera,
            grid: self.view.grid && self.playing.is_none(),
            sky_engine: self.playing.is_some(),
            brush: if self.playing.is_none() { brush::ring(&self.brush, pointer) } else { None },
            clear_air: false,
            time: self.wind,
            // The window keeps moving while kerbs and bridges are made anew.
            settled: false,
            // Frames are blended at about the size of the viewport, however small
            // they are drawn.
            shown: (shown.as_vec2() * fine).round().as_uvec2(),
            usual: (shown.y as f32 * self.view.resolution).round() as u32,
            blended: true,
        };
        let world = World {
            scene: self.document.scene(),
            terrain: self.ground.shown(),
            heights: self.ground.heights(),
            pools: self.ground.pools(),
            roads: self.ground.network(),
            revision: self.ground.revision(),
        };
        self.renderer.draw(
            gpu,
            &mut encoder,
            world,
            &view,
            self.view.drawn,
            self.timer.as_ref(),
        );

        // Made with the first frame of Play, when nobody minds that it takes a moment.
        if let Some(playing) = self.playing.as_mut().filter(|it| self.glass.is_none() || it.has_glass()) {
            let (made, picture) = self.renderer.frost(gpu, &mut encoder, shown);
            let texture = match self.glass {
                Some((it, texture)) if it == made => texture,
                Some((_, texture)) => {
                    self.painter.update_egui_texture_from_wgpu_texture(device, picture, wgpu::FilterMode::Linear, texture);
                    texture
                }
                None => self.painter.register_native_texture(device, picture, wgpu::FilterMode::Linear),
            };
            self.glass = Some((made, texture));
            playing.display.blurred = Some(crate::play::banner::Blurred { texture, rect: viewport });
        }

        for (id, changes) in &output.textures_delta.set {
            for change in changes {
                self.painter.update_texture(device, &gpu.queue, *id, change);
            }
        }
        let page = crate::play::phone::held::page(&mut output.shapes);
        if let Some(shot) = self.playing.as_mut().and_then(|it| it.display.handset.shot.take()) {
            self.draw_hand(gpu, &mut encoder, &shot, page, scale);
        }

        if self.renderer.is_building() {
            // What is built in the background appears in one of the next frames.
            self.ctx.request_repaint_after(Duration::from_millis(16));
        }

        let shapes = self.ctx.tessellate(output.shapes, scale);
        let screen = ScreenDescriptor {
            size_in_pixels: size.into(),
            pixels_per_point: scale,
        };
        self.painter
            .update_buffers(device, &gpu.queue, &mut encoder, &shapes, &screen);
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("window"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: target,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations::default(),
                    })],
                    timestamp_writes: self.timer.as_ref().map(GpuTimer::last_pass),
                    ..Default::default()
                })
                .forget_lifetime();
            let (at, span) = (from.as_vec2(), shown.as_vec2());
            pass.set_viewport(at.x, at.y, span.x, span.y, 0.0, 1.0);
            self.renderer.show(&mut pass);
            self.painter.render(&mut pass, &shapes, &screen);
        }
        if let Some(timer) = &mut self.timer {
            timer.finish(&mut encoder);
        }
        gpu.queue.submit([encoder.finish()]);
        if let Some(playing) = &mut self.playing {
            playing.shoot(&self.ctx, gpu, &self.renderer, shown);
            let world = World {
                scene: self.document.scene(),
                terrain: self.ground.shown(),
                heights: self.ground.heights(),
                pools: self.ground.pools(),
                roads: self.ground.network(),
                revision: self.ground.revision(),
            };
            playing.display.handset.pamer.after_frame(&self.ctx, gpu, &mut self.renderer, world, &mut playing.play);
        }
        for id in &output.textures_delta.free {
            self.painter.free_texture(id);
        }
        // egui panics if changes are dropped without being marked as handled.
        output.textures_delta.clear();

        let cost = Frame {
            interval,
            cpu_ms: started.elapsed().as_secs_f32() * 1000.0,
            gpu_ms,
        };
        self.meter.add(cost);
        FrameOutput {
            platform: output.platform_output,
            repaint_after: output
                .viewport_output
                .get(&egui::ViewportId::ROOT)
                .map_or(Duration::MAX, |viewport| viewport.repaint_delay),
            cost,
            files,
            catch,
        }
    }
}

/// The bearing from which a building looks at the closest road. A toll gate
/// looks along the road that it stands on.
pub fn facing_road(network: &Network, kind: BuildingKind, place: glam::Vec2) -> f32 {
    const REACH: f32 = 250.0;
    let way = if kind == BuildingKind::TollGate {
        network.at(place).map(|near| near.station.ahead)
    } else {
        network.closest(place, REACH).map(|road| road - place)
    };
    match way.filter(|way| way.length() > 0.1) {
        Some(way) => way.x.atan2(-way.y).to_degrees().rem_euclid(360.0),
        // Towards the sun if there is no road.
        None => 0.0,
    }
}

/// The models that a scene brings along: what it calls them, and their files.
fn project_models(scene: &Scene) -> Vec<(String, PathBuf)> {
    let imports = scene.imports.iter();
    imports
        .map(|import| (import.key.clone(), import.path.clone()))
        .collect()
}

impl ui::Land for Ground {
    fn heights(&self) -> &HeightField {
        self.heights()
    }

    fn pool(&self, lake: Id) -> Option<&Pool> {
        self.pool(lake)
    }

    fn eroding(&self) -> Option<f32> {
        self.eroding()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2};
    use studio_core::Sun;
    use studio_play::day::Clock;

    /// The whole app without a window, driven by made-up input.
    struct Rig {
        gpu: Gpu,
        studio: Studio,
        target: wgpu::TextureView,
        time: f64,
    }

    const SIZE: UVec2 = uvec2(1280, 800);

    impl Rig {
        fn new(scene: Scene) -> Self {
            let gpu = Gpu::open().expect("these tests need a GPU");
            let format = wgpu::TextureFormat::Rgba8Unorm;
            let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: SIZE.x,
                    height: SIZE.y,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let mut rig = Self {
                studio: Studio::new(&gpu, format, scene),
                target: target.create_view(&Default::default()),
                gpu,
                time: 0.0,
            };
            rig.frame(vec![]);
            rig.frame(vec![]);
            rig
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.time += 1.0 / 60.0;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(SIZE.x as f32, SIZE.y as f32),
                )),
                time: Some(self.time),
                events,
                focused: true,
                ..Default::default()
            };
            self.studio
                .frame(&self.gpu, input, &self.target, SIZE, None);
        }

        fn press(&mut self, key: Key, modifiers: Modifiers) {
            for pressed in [true, false] {
                self.frame(vec![
                    Event::ModifiersChanged(modifiers),
                    Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers,
                    },
                    Event::ModifiersChanged(Modifiers::NONE),
                ]);
            }
        }

        fn button(&self, pos: Pos2, pressed: bool) -> Event {
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }
        }

        fn sun(&self) -> Sun {
            self.studio.document.scene().sun
        }
    }

    #[test]
    fn play_map_toggles_and_returns_to_the_editor() {
        let mut rig = Rig::new(Scene::new(1024.0));
        let camera = rig.studio.view.camera;
        rig.studio.start_play(&rig.gpu, &[], false).unwrap();
        rig.frame(vec![]);
        assert!(rig.studio.caught);
        rig.press(Key::M, Modifiers::NONE);
        assert!(!rig.studio.caught);
        assert!(rig.studio.playing.as_ref().unwrap().map_expanded());
        let heading = rig.studio.view.camera.heading;
        rig.studio.mouse_moved(vec2(150.0, 100.0));
        rig.frame(vec![Event::PointerMoved(pos2(480.0, 320.0)), Event::Zoom(1.5)]);
        assert_eq!(rig.studio.view.camera.heading, heading);
        rig.press(Key::M, Modifiers::NONE);
        assert!(rig.studio.caught);
        assert!(!rig.studio.playing.as_ref().unwrap().map_expanded());
        rig.press(Key::Escape, Modifiers::NONE);
        assert!(rig.studio.playing.is_none());
        assert_eq!(rig.studio.view.camera, camera);
    }

    #[test]
    fn with_a_controller_the_map_needs_no_pointer() {
        use crate::play::pad::Button as Pad;
        let mut rig = Rig::new(Scene::new(1024.0));
        rig.studio.start_play(&rig.gpu, &[], false).unwrap();
        let hold = |rig: &mut Rig, buttons: &[Pad]| {
            rig.studio.playing.as_mut().unwrap().hold(buttons);
            rig.frame(vec![]);
        };
        let expanded = |rig: &Rig| rig.studio.playing.as_ref().unwrap().map_expanded();
        hold(&mut rig, &[]);
        hold(&mut rig, &[Pad::Menu]);
        assert!(expanded(&rig) && rig.studio.caught);
        // Held on it does nothing, and neither do the buttons that he walks and jumps with.
        (0..3).for_each(|_| hold(&mut rig, &[Pad::Menu, Pad::X, Pad::Rt]));
        assert!(expanded(&rig));
        // Whoever takes the mouse gets the pointer, until he takes the controller again.
        hold(&mut rig, &[]);
        rig.studio.mouse_moved(vec2(90.0, 0.0));
        rig.frame(vec![]);
        assert!(expanded(&rig) && !rig.studio.caught);
        hold(&mut rig, &[Pad::Y]);
        assert!(expanded(&rig) && rig.studio.caught);
        hold(&mut rig, &[]);
        hold(&mut rig, &[Pad::B]);
        assert!(!expanded(&rig) && rig.studio.caught);
        // There he leaves Play only if he holds the button for that.
        hold(&mut rig, &[Pad::Menu]);
        hold(&mut rig, &[Pad::View]);
        assert!(expanded(&rig));
        for _ in 0..120 {
            if rig.studio.playing.is_some() {
                hold(&mut rig, &[Pad::View]);
            }
        }
        assert!(rig.studio.playing.is_none());
    }

    #[test]
    fn a_day_goes_by_while_somebody_plays() {
        let mut rig = Rig::new(Scene::new(1024.0));
        let scene = rig.sun();
        let shines = |rig: &Rig| rig.studio.renderer.sun(rig.studio.document.scene());
        rig.studio.start_play(&rig.gpu, &[], false).unwrap();
        rig.frame(vec![]);
        assert_eq!(shines(&rig), scene, "pictures and tests keep their light");
        // Two seconds are a minute of the game.
        let mut clock = Clock::at(17.0);
        rig.studio.playing.as_mut().unwrap().clock = Some(clock);
        for _ in 0..30 {
            rig.frame(vec![]);
            clock.go_on(1.0 / 60.0, None);
            assert_eq!(shines(&rig), clock.sun());
        }
        assert!((60.0 * (clock.hour() - 17.0) - 0.25).abs() < 0.01, "{clock:?} after half a second");
        // The scene is as it was, and so is its light in the editor.
        rig.press(Key::Escape, Modifiers::NONE);
        assert!(rig.studio.playing.is_none());
        assert_eq!([rig.sun(), shines(&rig)], [scene; 2]);
    }

    #[test]
    fn a_cheat_code_is_typed_while_the_world_goes_on() {
        let mut rig = Rig::new(Scene::new(1024.0));
        rig.studio.start_play(&rig.gpu, &[], false).unwrap();
        rig.studio.playing.as_mut().unwrap().clock = Some(Clock::at(17.0));
        rig.frame(vec![]);
        while rig.studio.playing.as_ref().unwrap().play.status().loading {
            std::thread::sleep(Duration::from_millis(2));
            rig.frame(vec![]);
        }
        // Until he stands.
        (0..30).for_each(|_| rig.frame(vec![]));
        let rusos = |rig: &Rig| rig.studio.playing.as_ref().unwrap().play.pocket.purse.rusos();
        let typing = |rig: &Rig| rig.studio.playing.as_ref().is_some_and(|it| it.is_typing());
        let hour = |rig: &Rig| rig.studio.playing.as_ref().unwrap().clock.unwrap().hour();
        // How far he gets in a second in which that key is held.
        let walks = |rig: &mut Rig| {
            let key = |pressed| Event::Key { key: Key::W, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
            let from = rig.studio.playing.as_ref().unwrap().play.feet();
            rig.frame(vec![key(true)]);
            (0..60).for_each(|_| rig.frame(vec![]));
            rig.frame(vec![key(false)]);
            rig.studio.playing.as_ref().unwrap().play.feet().distance(from)
        };
        let before = rusos(&rig);
        rig.press(Key::C, Modifiers::CTRL | Modifiers::SHIFT);
        assert!(typing(&rig));
        // M would open the map, and with W he would walk.
        let since = hour(&rig);
        for letter in ["gimme", "M", "oney"] {
            rig.frame(vec![Event::Text(letter.into())]);
        }
        rig.press(Key::M, Modifiers::NONE);
        let still = walks(&mut rig);
        assert!(typing(&rig) && !rig.studio.playing.as_ref().unwrap().map_expanded());
        assert!(rusos(&rig) == before && hour(&rig) > since && still < 0.05, "{still} m while he types");
        rig.press(Key::Enter, Modifiers::NONE);
        assert!(!typing(&rig));
        assert_eq!(rusos(&rig) - before, 50_000);
        let gone = walks(&mut rig);
        assert!(gone > 0.3, "{gone} m afterwards");

        // Esc only closes the field, and so do the keys that open it.
        rig.press(Key::C, Modifiers::CTRL | Modifiers::SHIFT);
        rig.frame(vec![Event::Text("gimmeMoney".into())]);
        rig.press(Key::Escape, Modifiers::NONE);
        assert!(rig.studio.playing.is_some() && !typing(&rig));
        rig.press(Key::C, Modifiers::CTRL | Modifiers::SHIFT);
        rig.press(Key::C, Modifiers::CTRL | Modifiers::SHIFT);
        assert!(!typing(&rig));
        assert_eq!(rusos(&rig) - before, 50_000);
    }

    /// The handle of the sun's first slider, with nothing selected.
    const SUN_SLIDER: Pos2 = pos2(1150.0, 86.0);

    #[test]
    fn one_drag_is_one_step_to_undo() {
        let mut rig = Rig::new(Scene::new(1024.0));
        let before = rig.sun();
        let mut drags = vec![];
        for target in [1130.0, 1170.0] {
            rig.frame(vec![Event::PointerMoved(SUN_SLIDER)]);
            rig.frame(vec![rig.button(SUN_SLIDER, true)]);
            for step in 1..=5 {
                let x = SUN_SLIDER.x + (target - SUN_SLIDER.x) * step as f32 / 5.0;
                rig.frame(vec![Event::PointerMoved(pos2(x, SUN_SLIDER.y))]);
            }
            rig.frame(vec![rig.button(pos2(target, SUN_SLIDER.y), false)]);
            drags.push(rig.sun());
        }
        assert!(before != drags[0] && drags[0] != drags[1], "{drags:?}");

        rig.press(Key::Z, Modifiers::COMMAND);
        assert_eq!(rig.sun(), drags[0]);
        rig.press(Key::Z, Modifiers::COMMAND);
        assert_eq!(rig.sun(), before);
        rig.press(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
        assert_eq!(rig.sun(), drags[0]);
    }

    #[test]
    fn the_ground_catches_up_after_a_change() {
        let mut rig = Rig::new(Scene::valley());
        let before = rig.studio.heights().range();
        let layer = rig.studio.document.scene().layers[1].id;
        rig.studio.apply(Command::RemoveLayer(layer)).unwrap();
        settle(&mut rig);
        let after = rig.studio.heights().range();
        assert!(after.1 < before.1 - 50.0, "the summit is gone: {after:?}");
        assert_eq!(rig.studio.heights().heights().len(), 2049 * 2049);
    }

    /// The middle of the view.
    const MIDDLE: Pos2 = pos2(610.0, 332.0);

    /// Holds the main button down in the middle of the view for some frames.
    fn press_in_the_middle(rig: &mut Rig, frames: usize) {
        rig.frame(vec![Event::PointerMoved(MIDDLE)]);
        rig.frame(vec![rig.button(MIDDLE, true)]);
        (0..frames).for_each(|_| rig.frame(vec![]));
        rig.frame(vec![rig.button(MIDDLE, false)]);
        settle(rig);
    }

    /// Draws frames until the ground is up to date.
    fn settle(rig: &mut Rig) {
        for _ in 0..2000 {
            let scene = rig.studio.document.scene();
            if rig.studio.ground.finished(scene).is_some() {
                return rig.frame(vec![]);
            }
            rig.frame(vec![]);
        }
        panic!("the terrain is never finished");
    }

    #[test]
    fn a_stroke_shapes_the_ground_and_is_one_step() {
        let mut rig = Rig::new(Scene::valley());
        let before = rig.studio.document.scene().clone();
        let camera = rig.studio.view.camera;
        let heights = rig.studio.heights();
        let middle = heights.raycast(camera.eye, camera.forward(), 9000.0);
        let middle = middle.expect("the camera faces the ground");
        let height = |rig: &Rig| rig.studio.heights().height(middle.x, middle.z);
        let level = height(&rig);

        rig.studio.brush.tool = Some(Tool::Raise);
        press_in_the_middle(&mut rig, 30);
        let raised = height(&rig);
        assert!(raised > level + 3.0, "{level} became {raised}");
        let layers = &rig.studio.document.scene().layers;
        assert_eq!(layers.len(), before.layers.len() + 1);
        let sculpting = layers[before.layers.len()].id;
        assert_eq!(rig.studio.selected, Some(sculpting));

        // Another stroke goes onto the same layer, but is a step of its own.
        rig.studio.selected = Some(before.layers[0].id);
        press_in_the_middle(&mut rig, 10);
        assert!(height(&rig) > raised + 1.0);
        assert_eq!(
            rig.studio.document.scene().layers.len(),
            before.layers.len() + 1
        );
        rig.press(Key::Z, Modifiers::COMMAND);
        settle(&mut rig);
        assert!((height(&rig) - raised).abs() < 1e-3);
        assert_eq!(rig.studio.document.can_undo(), Some("Sculpt"));
        rig.press(Key::Z, Modifiers::COMMAND);
        assert_eq!(*rig.studio.document.scene(), before);
        assert_eq!(rig.studio.document.can_undo(), None);
    }

    #[test]
    fn a_click_fills_a_hollow_but_not_a_plain() {
        let mut rig = Rig::new(Scene::new(1024.0));
        rig.studio.brush.tool = Some(Tool::Lake);
        press_in_the_middle(&mut rig, 1);
        assert!(rig.studio.scene().lakes.is_empty());
        let message = rig.studio.message.as_ref().unwrap();
        assert!(message.text.contains("no hollow"), "{}", message.text);
        assert_eq!(rig.studio.brush.tool, None);

        rig.studio.brush.tool = Some(Tool::Lower);
        press_in_the_middle(&mut rig, 60);
        rig.studio.brush.tool = Some(Tool::Lake);
        press_in_the_middle(&mut rig, 1);
        let lake = rig.studio.scene().lakes[0].clone();
        assert_eq!(rig.studio.selected, Some(lake.id));
        let pool = rig.studio.ground.pool(lake.id).unwrap();
        assert!((pool.surface - -0.5).abs() < 0.1, "{}", pool.surface);
        assert!(pool.depth > 3.0 && pool.extent > 10_000.0, "{pool:?}");

        rig.press(Key::Z, Modifiers::COMMAND);
        assert!(rig.studio.ground.pools().is_empty());
        assert_eq!(rig.studio.selected, None);
    }

    /// Loads the prepared plants and rocks, if this machine has them.
    fn with_library(rig: &mut Rig) -> bool {
        let folder = studio_assets::library_folder();
        let ready = [studio_assets::library::FILE, studio_assets::ground::FILE];
        let ready = ready.iter().all(|file| folder.join(file).is_file());
        if ready {
            rig.studio.load_library(&rig.gpu);
            rig.frame(vec![]);
        } else {
            eprintln!("skipped, because there are no prepared assets");
        }
        ready
    }

    #[test]
    fn unity_surface_preserves_rice_banks_and_matches_at_tile_edges() {
        let mut scene = Scene::new(1024.0);
        scene.plantings.push(studio_core::Planting::new("rice", "Paddies"));
        let mut rig = Rig::new(scene);
        if !with_library(&mut rig) {
            return;
        }
        rig.studio.settled(&rig.gpu);
        let bake = |x| rig.studio.renderer.bake_ground(&rig.gpu, vec2(x, -512.0), 512.0, 512);
        let (colour, west) = bake(-512.0);
        let (_, east) = bake(0.0);
        assert_eq!(colour.len(), 2048 * 2048 * 4);
        assert!(colour.chunks_exact(4).any(|rgb| rgb[1] > rgb[0]));
        assert_eq!(west.len(), 513 * 513 * 4);
        assert!(west.chunks_exact(4).any(|sample| f32::from_le_bytes(sample.try_into().unwrap()) > 0.03));
        let rows = |bytes: Vec<u8>, column: usize| {
            bytes.chunks_exact(513 * 4).map(|row| {
                let sample = &row[column * 4..column * 4 + 4];
                (f32::from_le_bytes(sample.try_into().unwrap()) * 1000.0).round() as i16
            }).collect::<Vec<_>>()
        };
        assert_eq!(rows(west, 512), rows(east, 0));
    }

    #[test]
    fn unity_bakes_visible_plantings_across_the_whole_world() {
        let mut scene = Scene::new(1024.0);
        let mut palms = studio_core::Planting::new("coconut_palm", "Palms");
        palms.density = 4.0;
        let mut hidden = studio_core::Planting::new("banana", "Hidden");
        hidden.visible = false;
        scene.plantings = vec![palms, hidden];
        let mut rig = Rig::new(scene);
        if !with_library(&mut rig) {
            return;
        }
        let studio = &mut rig.studio;
        studio.settled(&rig.gpu);
        let baked = studio.renderer.bake_plants(&rig.gpu, studio.scene(), studio.heights()).unwrap();
        assert!(baked.thinned.is_empty());
        assert!((350..480).contains(&baked.instances.len()), "{}", baked.instances.len());
        let mut corners = [false; 4];
        for plant in baked.instances {
            assert_eq!(studio.renderer.forms()[plant.model as usize].asset, "coconut_palm");
            let p = plant.position;
            if p.x.abs() > 300.0 && p.z.abs() > 300.0 {
                corners[(p.x > 0.0) as usize + 2 * (p.z > 0.0) as usize] = true;
            }
        }
        assert_eq!(corners, [true; 4]);
    }

    #[test]
    fn a_click_places_an_object_and_another_one_selects_it() {
        let mut rig = Rig::new(Scene::new(1024.0));
        if !with_library(&mut rig) {
            return;
        }
        rig.studio.brush.tool = Some(Tool::Place);
        rig.studio.brush.asset = "boulder".into();
        press_in_the_middle(&mut rig, 5);
        let objects = &rig.studio.scene().objects;
        assert_eq!(objects.len(), 1, "holding the button down is one click");
        let object = objects[0].clone();
        assert_eq!(object.name, "Boulder");
        let camera = rig.studio.view.camera;
        let middle = rig
            .studio
            .heights()
            .raycast(camera.eye, camera.forward(), 9000.0);
        let middle = middle.expect("the camera faces the ground");
        assert!(object.place.distance(vec2(middle.x, middle.z)) < 3.0);
        assert_eq!(rig.studio.selected, Some(object.id));

        // From this far away a boulder is tiny, so the camera comes closer.
        rig.studio.brush.tool = None;
        rig.studio.selected = None;
        let at = vec3(object.place.x, 0.8, object.place.y);
        rig.studio.view.camera = studio_render::Camera::looking_at(at + vec3(4.0, 3.0, 6.0), at);
        rig.frame(vec![]);
        press_in_the_middle(&mut rig, 1);
        assert_eq!(rig.studio.selected, Some(object.id));
        let aside = MIDDLE + egui::vec2(-240.0, -120.0);
        rig.frame(vec![Event::PointerMoved(aside)]);
        rig.frame(vec![rig.button(aside, true)]);
        rig.frame(vec![rig.button(aside, false)]);
        rig.frame(vec![]);
        assert_eq!(rig.studio.selected, None, "a click beside it lets go");

        rig.press(Key::Z, Modifiers::COMMAND);
        assert!(rig.studio.scene().objects.is_empty());
    }

    #[test]
    fn an_imported_model_is_an_asset_like_any_other() {
        let mut rig = Rig::new(Scene::new(1024.0));
        if !with_library(&mut rig) {
            return;
        }
        let folder = format!("terrain-studio-import-{}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("Split gate.obj");
        let text = "v 0 0 0\nv 2 0 0\nv 0 3 0\nv 0 0 1\nf 1 3 2\nf 1 2 4\nf 1 4 3\nf 2 3 4\n";
        std::fs::write(&file, text).unwrap();
        let import = |rig: &mut Rig, file: &Path| {
            let (reply, mut answer) = oneshot::channel();
            rig.studio.import_model(file, None, Some(reply));
            for _ in 0..2000 {
                rig.frame(vec![]);
                if let Ok(answer) = answer.try_recv() {
                    return answer;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            panic!("the import never ends");
        };
        let answer = import(&mut rig, &file);
        assert!(!answer.failed, "{}", answer.text);
        let answer: serde_json::Value = serde_json::from_str(&answer.text).unwrap();
        assert_eq!(
            (&answer["asset"], &answer["metres"]["height"]),
            (&json!("split_gate"), &json!(3.0))
        );
        assert_eq!(rig.studio.counts["split_gate"], 1);
        assert!(rig.studio.pictures.contains_key("split_gate"));
        let missing = import(&mut rig, &folder.join("nothing.glb"));
        assert!(missing.failed && missing.text.contains("nothing"));

        // It goes when the step is undone, and comes back with it.
        rig.press(Key::Z, Modifiers::COMMAND);
        assert!(!rig.studio.counts.contains_key("split_gate"));
        rig.press(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
        assert!(rig.studio.counts.contains_key("split_gate"));
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// A click of the main button somewhere in the window.
    fn click_at(rig: &mut Rig, at: Pos2) {
        rig.frame(vec![Event::PointerMoved(at)]);
        rig.frame(vec![rig.button(at, true)]);
        rig.frame(vec![rig.button(at, false)]);
        rig.frame(vec![]);
    }

    #[test]
    fn clicks_lay_a_road_that_can_be_picked_and_moved() {
        let mut rig = Rig::new(Scene::new(1024.0));
        rig.studio.brush.tool = Some(Tool::Road);
        rig.studio.brush.road = studio_core::RoadKind::Lane;
        let [first, second, third] =
            [(-160.0, 70.0), (120.0, 40.0), (200.0, -60.0)].map(|(x, y)| MIDDLE + egui::vec2(x, y));
        click_at(&mut rig, first);
        assert!(
            rig.studio.scene().roads.is_empty(),
            "one click is only a beginning"
        );
        click_at(&mut rig, second);
        let road = rig.studio.scene().roads[0].clone();
        assert_eq!(
            (road.name.as_str(), road.kind),
            ("Lane", studio_core::RoadKind::Lane)
        );
        assert_eq!(rig.studio.selected, Some(road.id));
        click_at(&mut rig, third);
        let longer = rig.studio.scene().roads[0].clone();
        assert!(longer.points.len() > road.points.len());
        assert_eq!(
            longer.points[..road.points.len() - 1],
            road.points[..road.points.len() - 1]
        );
        rig.press(Key::Enter, Modifiers::NONE);
        assert_eq!(rig.studio.brush.laying, None);
        assert_eq!(
            rig.studio.brush.tool,
            Some(Tool::Road),
            "Enter ends only the road"
        );

        // Without a tool, a click on the road selects it, and its points can be dragged.
        rig.press(Key::Escape, Modifiers::NONE);
        assert_eq!(rig.studio.brush.tool, None);
        rig.studio.selected = None;
        click_at(&mut rig, second);
        assert_eq!(rig.studio.selected, Some(road.id));
        settle(&mut rig);
        let before = rig.studio.scene().roads[0].points[0].place;
        let moved = first + egui::vec2(0.0, 25.0);
        rig.frame(vec![Event::PointerMoved(first)]);
        rig.frame(vec![rig.button(first, true)]);
        for step in 1..=4 {
            let at = first + egui::vec2(0.0, 25.0 * step as f32 / 4.0);
            rig.frame(vec![Event::PointerMoved(at)]);
        }
        rig.frame(vec![rig.button(moved, false)]);
        let after = rig.studio.scene().roads[0].points[0].place;
        assert!(after.distance(before) > 5.0, "{before} {after}");
        assert_eq!(rig.studio.document.can_undo(), Some("Change a road"));
        rig.press(Key::Z, Modifiers::COMMAND);
        assert_eq!(rig.studio.scene().roads[0], longer, "the drag is one step");
        rig.press(Key::Z, Modifiers::COMMAND);
        rig.press(Key::Z, Modifiers::COMMAND);
        assert!(rig.studio.scene().roads.is_empty());
    }

    #[test]
    fn a_change_from_elsewhere_ends_a_stroke_without_harm() {
        let mut rig = Rig::new(Scene::new(1024.0));
        rig.studio.brush.tool = Some(Tool::Raise);
        rig.frame(vec![Event::PointerMoved(MIDDLE)]);
        rig.frame(vec![rig.button(MIDDLE, true)]);
        (0..10).for_each(|_| rig.frame(vec![]));
        // What an AI does while someone paints.
        rig.studio.apply(Command::SetSea(Some(-20.0))).unwrap();
        let mut frames = 0;
        while rig.studio.document.can_undo() != Some("Sculpt") {
            rig.frame(vec![]);
            frames += 1;
            assert!(frames < 2000, "the brush never goes on");
        }
        rig.frame(vec![rig.button(MIDDLE, false)]);
        let names = std::iter::from_fn(|| rig.studio.document.undo());
        let names: Vec<_> = names.collect();
        assert_eq!(names, ["Sculpt", "Change the sea", "Sculpt"]);
    }

    #[test]
    fn another_world_replaces_everything() {
        let mut rig = Rig::new(Scene::valley());
        rig.studio.selected = Some(rig.studio.document.scene().layers[0].id);
        rig.studio.open(&rig.gpu, Scene::new(4096.0));
        rig.frame(vec![]);
        assert_eq!(rig.studio.heights().size(), 4096.0);
        assert_eq!(rig.studio.heights().range(), (0.0, 0.0));
        assert_eq!(rig.studio.selected, None);
        assert_eq!(rig.studio.document.can_undo(), None);
    }
}
