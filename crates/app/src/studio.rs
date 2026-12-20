use std::path::Path;
use std::time::{Duration, Instant};

use egui_wgpu::ScreenDescriptor;
use glam::{UVec2, uvec2, vec2};
use serde_json::json;
use studio_core::{Command, CommandError, Document, Gpu, HeightField, Id, Lake, Pool, Scene};
use studio_render::{GpuTimer, Renderer, View, World};

use crate::brush::{self, Brush, Hand, Pointer, Tool};
use crate::files::FileAction;
use crate::ground::Ground;
use crate::navigate::{self, ViewState};
use crate::perf::{Frame, Meter};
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
    meter: Meter,
    pub renderer: Renderer,
    timer: Option<GpuTimer>,
    ctx: egui::Context,
    painter: egui_wgpu::Renderer,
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
}

impl Studio {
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
            meter: Meter::default(),
            renderer: Renderer::new(gpu, output_format),
            ground,
            document: Document::new(scene),
            timer: GpuTimer::new(gpu),
            ctx,
            painter: egui_wgpu::Renderer::new(&gpu.device, output_format, Default::default()),
        }
    }

    /// Loads textures and models. Without them the app works, but looks plain.
    pub fn load_library(&mut self, gpu: &Gpu) {
        if let Err(problem) = self
            .renderer
            .load(gpu, &studio_assets::library_folder(), &[])
        {
            eprintln!("{problem}");
            self.tell(
                "Textures are missing. Run scripts/fetch-assets.py, then cargo run --release --bin prepare-assets.".into(),
            );
        }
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

    /// Changes the scene. A layer that this adds is selected.
    pub fn apply(&mut self, command: Command) -> Result<(), CommandError> {
        let adds = matches!(command, Command::AddLayer { .. } | Command::AddLake(_));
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

    /// Lets the brush do what the pointer asks for.
    fn sculpt(&mut self, gpu: &Gpu, pointer: Option<Pointer>) {
        if self.brush.tool == Some(Tool::Lake) {
            return self.fill_hollow(pointer);
        }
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
        self.selected
            .take_if(|id| scene.layer(*id).is_none() && scene.lake(*id).is_none());
    }

    /// Moves the camera along the path that measurements use.
    pub fn tour(&mut self, seconds: f32) {
        self.view.tour(self.ground.heights(), seconds);
    }

    /// Draws the scene alone, without the interface.
    pub fn picture(&mut self, gpu: &Gpu, size: UVec2) -> Vec<u8> {
        let world = World {
            scene: self.document.scene(),
            terrain: self.ground.shown(),
            heights: self.ground.heights(),
            pools: self.ground.pools(),
            revision: self.ground.revision(),
        };
        let view = View {
            camera: self.view.camera,
            grid: self.view.grid,
            ..Default::default()
        };
        self.renderer.picture(gpu, world, &view, size)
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
        self.message.take_if(|message| message.until <= time);
        let (mut commands, mut actions) = (Vec::new(), Vec::new());
        let mut pointer = None;
        let mut viewport = egui::Rect::NOTHING;
        let mut output = self.ctx.run_ui(input, |ui| {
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
            }
        }
        self.sculpt(gpu, pointer);
        let dragging = self.ctx.input(|input| input.pointer.any_down());
        if self.ground.follow(gpu, self.document.scene(), dragging) {
            self.ctx.request_repaint();
        }

        let device = &gpu.device;
        let scale = output.pixels_per_point;
        let corner = |at: egui::Pos2| {
            uvec2((at.x * scale).round() as u32, (at.y * scale).round() as u32).min(size)
        };
        let (from, to) = (corner(viewport.min), corner(viewport.max));
        let shown = to.saturating_sub(from).max(UVec2::ONE);
        let drawn = (shown.as_vec2() * self.view.resolution).round().as_uvec2();
        self.view.drawn = drawn.max(UVec2::ONE);

        let mut encoder = device.create_command_encoder(&Default::default());
        let view = View {
            camera: self.view.camera,
            grid: self.view.grid,
            brush: brush::ring(&self.brush, pointer),
            clear_air: false,
            time: self.ctx.input(|input| input.time) as f32,
        };
        let world = World {
            scene: self.document.scene(),
            terrain: self.ground.shown(),
            heights: self.ground.heights(),
            pools: self.ground.pools(),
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

        let shapes = self.ctx.tessellate(output.shapes, scale);
        let screen = ScreenDescriptor {
            size_in_pixels: size.into(),
            pixels_per_point: scale,
        };
        for (id, changes) in &output.textures_delta.set {
            for change in changes {
                self.painter.update_texture(device, &gpu.queue, *id, change);
            }
        }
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
        }
    }
}

impl ui::Land for Ground {
    fn heights(&self) -> &HeightField {
        self.heights()
    }

    fn pool(&self, lake: Id) -> Option<&Pool> {
        self.pool(lake)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2};
    use studio_core::Sun;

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
    const MIDDLE: Pos2 = pos2(610.0, 352.0);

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
            let layers = &rig.studio.document.scene().layers;
            if rig.studio.ground.finished(layers).is_some() {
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
