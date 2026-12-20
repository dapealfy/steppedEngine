use std::time::{Duration, Instant};

use egui_wgpu::ScreenDescriptor;
use glam::{UVec2, uvec2};
use studio_core::{Command, CommandError, Document, Gpu, HeightField, LayerId, Scene, Terrain};
use studio_render::{GpuTimer, Renderer, View, World};

use crate::navigate::{self, ViewState};
use crate::perf::{Frame, Meter};
use crate::ui::{self, Action, Workbench};

/// Height samples along each side of a draft. Few enough to follow a slider.
const DRAFT_RESOLUTION: u32 = 1025;
/// How many layers of a full terrain are built in one frame. More would finish
/// sooner, but the window would stutter meanwhile.
const STEPS_PER_FRAME: usize = 1;
/// Typing the same value again within this many seconds continues the last change.
const PAUSE: f64 = 0.8;

/// The whole app except its window. The window and `--screenshot --ui` both
/// draw with [`Studio::frame`], so a checked screenshot is what the window shows.
pub struct Studio {
    document: Document,
    terrain: Terrain,
    /// Stands in for the terrain while something is dragged, and until the full
    /// terrain is built.
    draft: Terrain,
    /// Follows the terrain a frame or two behind while it changes.
    heights: HeightField,
    pub view: ViewState,
    selected: Option<LayerId>,
    /// The latest change made in the interface, and when.
    last_change: Option<(Command, f64)>,
    meter: Meter,
    renderer: Renderer,
    timer: Option<GpuTimer>,
    ctx: egui::Context,
    painter: egui_wgpu::Renderer,
}

pub struct FrameOutput {
    pub platform: egui::PlatformOutput,
    /// How long the picture stays right if nothing happens.
    pub repaint_after: Duration,
    pub cost: Frame,
}

impl Studio {
    pub fn new(gpu: &Gpu, output_format: wgpu::TextureFormat, scene: Scene) -> Self {
        let ctx = egui::Context::default();
        ui::set_style(&ctx);
        let mut terrain = Terrain::new(gpu, scene.size, scene.resolution());
        terrain.build(gpu, &scene.layers);
        let heights = terrain.heights_now(gpu);
        Self {
            view: ViewState::new(&heights, scene.sea),
            selected: None,
            last_change: None,
            meter: Meter::default(),
            renderer: Renderer::new(gpu, output_format),
            draft: Terrain::new(gpu, scene.size, DRAFT_RESOLUTION),
            terrain,
            heights,
            document: Document::new(scene),
            timer: GpuTimer::new(gpu),
            ctx,
            painter: egui_wgpu::Renderer::new(&gpu.device, output_format, Default::default()),
        }
    }

    /// Leaves the current scene for another one.
    pub fn open(&mut self, gpu: &Gpu, scene: Scene) {
        if scene.size != self.terrain.size() {
            self.terrain = Terrain::new(gpu, scene.size, scene.resolution());
            self.draft = Terrain::new(gpu, scene.size, DRAFT_RESOLUTION);
        }
        self.terrain.build(gpu, &scene.layers);
        self.heights = self.terrain.heights_now(gpu);
        self.view
            .show_world(&self.heights, scene.sea, navigate::SOUTH_EAST);
        self.document = Document::new(scene);
        self.selected = None;
        self.last_change = None;
    }

    pub fn context(&self) -> &egui::Context {
        &self.ctx
    }

    pub fn scene(&self) -> &Scene {
        self.document.scene()
    }

    pub fn heights(&self) -> &HeightField {
        &self.heights
    }

    /// Changes the scene. A layer that this adds is selected.
    pub fn apply(&mut self, command: Command) -> Result<(), CommandError> {
        let adds = matches!(command, Command::AddLayer { .. });
        let outcome = self.document.apply(command)?;
        if adds {
            self.selected = outcome.layer;
        }
        Ok(())
    }

    /// Applies a change from the interface. Everything that one drag or one burst
    /// of typing does to a value becomes a single step to undo.
    fn change(&mut self, command: Command) {
        let (now, held_since) = self
            .ctx
            .input(|input| (input.time, input.pointer.press_start_time()));
        let goes_on = self.last_change.as_ref().is_some_and(|(last, at)| {
            let same_gesture = match held_since {
                Some(since) => *at >= since,
                None => now - at < PAUSE,
            };
            same_gesture && command.continues(last)
        });
        self.last_change = Some((command.clone(), now));
        let result = if goes_on {
            self.document.amend(command).map(drop)
        } else {
            self.apply(command)
        };
        if let Err(error) = result {
            eprintln!("refused: {error}");
        }
    }

    fn act(&mut self, gpu: &Gpu, action: Action) {
        match action {
            Action::Undo => drop(self.document.undo()),
            Action::Redo => drop(self.document.redo()),
            Action::New(scene) => self.open(gpu, scene),
        }
        self.last_change = None;
        // The selected layer may be gone.
        self.selected = self
            .selected
            .filter(|&id| self.document.scene().layer(id).is_some());
    }

    /// Brings the ground up to date with the layers. Returns whether a draft
    /// stands in for it.
    fn update_terrain(&mut self, gpu: &Gpu) -> bool {
        let layers = &self.document.scene().layers;
        // While something is dragged the full terrain would be out of date
        // before it is finished.
        if !self.ctx.input(|input| input.pointer.any_down()) {
            self.terrain.build_some(gpu, layers, STEPS_PER_FRAME);
        }
        let drafting = !self.terrain.shows(layers);
        if drafting {
            self.draft.build(gpu, layers);
        }
        let (shown, other) = if drafting {
            (&mut self.draft, &mut self.terrain)
        } else {
            (&mut self.terrain, &mut self.draft)
        };
        // Heights still on their way from the other one would turn up much later.
        if other.heights_pending() {
            other.take_heights(gpu);
        }
        if drafting || shown.heights_pending() {
            self.ctx.request_repaint();
        }
        if let Some(heights) = shown.take_heights(gpu) {
            self.heights = heights;
        }
        drafting
    }

    /// Moves the camera along the path that measurements use.
    pub fn tour(&mut self, seconds: f32) {
        self.view.tour(&self.heights, seconds);
    }

    /// Draws the scene alone, without the interface.
    pub fn picture(&mut self, gpu: &Gpu, size: UVec2) -> Vec<u8> {
        let world = World {
            scene: self.document.scene(),
            terrain: &self.terrain,
            heights: &self.heights,
        };
        let view = View {
            camera: self.view.camera,
            grid: self.view.grid,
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

        let (mut commands, mut actions) = (Vec::new(), Vec::new());
        let mut viewport = egui::Rect::NOTHING;
        let mut output = self.ctx.run_ui(input, |ui| {
            let mut bench = Workbench {
                document: &self.document,
                scene: self.document.scene(),
                heights: &self.heights,
                view: &mut self.view,
                selected: &mut self.selected,
                reading: self.meter.reading(),
                commands: &mut commands,
                actions: &mut actions,
            };
            viewport = ui::show(ui, &mut bench);
        });
        for command in commands {
            self.change(command);
        }
        for action in actions {
            self.act(gpu, action);
        }
        let drafting = self.update_terrain(gpu);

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
        };
        let world = World {
            scene: self.document.scene(),
            terrain: if drafting { &self.draft } else { &self.terrain },
            heights: &self.heights,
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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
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
                    vec2(SIZE.x as f32, SIZE.y as f32),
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
        let before = rig.studio.heights.range();
        let layer = rig.studio.document.scene().layers[1].id;
        rig.studio.apply(Command::RemoveLayer(layer)).unwrap();
        let mut frames = 0;
        while !(rig
            .studio
            .terrain
            .shows(&rig.studio.document.scene().layers)
            && !rig.studio.terrain.heights_pending())
        {
            rig.frame(vec![]);
            frames += 1;
            assert!(frames < 2000, "the terrain is never finished");
        }
        rig.frame(vec![]);
        let after = rig.studio.heights.range();
        assert!(after.1 < before.1 - 50.0, "the summit is gone: {after:?}");
        assert_eq!(rig.studio.heights.heights().len(), 2049 * 2049);
    }

    #[test]
    fn another_world_replaces_everything() {
        let mut rig = Rig::new(Scene::valley());
        rig.studio.selected = Some(rig.studio.document.scene().layers[0].id);
        rig.studio.act(&rig.gpu, Action::New(Scene::new(4096.0)));
        rig.frame(vec![]);
        assert_eq!(rig.studio.heights.size(), 4096.0);
        assert_eq!(rig.studio.heights.range(), (0.0, 0.0));
        assert_eq!(rig.studio.selected, None);
        assert_eq!(rig.studio.document.can_undo(), None);
    }
}
