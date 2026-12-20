use std::time::{Duration, Instant};

use egui_wgpu::ScreenDescriptor;
use glam::{UVec2, uvec2};
use studio_core::{Command, CommandError, Document, Gpu, HeightField, LayerId, Scene, Terrain};
use studio_render::{GpuTimer, Renderer, View, World};

use crate::navigate::ViewState;
use crate::perf::{Frame, Meter};
use crate::ui::{self, Workbench};

/// Height samples along each side of the world.
const RESOLUTION: u32 = 2049;
/// The same for drafts, which take a quarter of the time.
const DRAFT_RESOLUTION: u32 = 1025;

/// The whole app except its window. The window and `--screenshot --ui` both
/// draw with [`Studio::frame`], so a checked screenshot is what the window shows.
pub struct Studio {
    document: Document,
    terrain: Terrain,
    /// Stands in for the terrain while something is being dragged, so that the
    /// ground follows the pointer.
    draft: Terrain,
    /// Follows the terrain a frame or two behind while it changes.
    heights: HeightField,
    pub view: ViewState,
    selected: Option<LayerId>,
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
    pub fn new(gpu: &Gpu, output_format: wgpu::TextureFormat) -> Self {
        let ctx = egui::Context::default();
        ui::set_style(&ctx);
        let document = Document::new(Scene::example());
        let scene = document.scene();
        let mut terrain = Terrain::new(gpu, scene.size, RESOLUTION);
        terrain.build(gpu, &scene.layers);
        let draft = Terrain::new(gpu, scene.size, DRAFT_RESOLUTION);
        let heights = terrain.heights_now(gpu);
        Self {
            document,
            view: ViewState::new(&heights),
            selected: None,
            meter: Meter::default(),
            renderer: Renderer::new(gpu, output_format),
            draft,
            terrain,
            heights,
            timer: GpuTimer::new(gpu),
            ctx,
            painter: egui_wgpu::Renderer::new(&gpu.device, output_format, Default::default()),
        }
    }

    pub fn context(&self) -> &egui::Context {
        &self.ctx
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

    /// Brings the ground up to date with the layers. Returns whether that is
    /// only a draft for now.
    fn update_terrain(&mut self, gpu: &Gpu) -> bool {
        let layers = &self.document.scene().layers;
        let dragging = self.ctx.input(|input| input.pointer.any_down());
        let drafting = dragging && !self.terrain.shows(layers);
        let (shown, other) = if drafting {
            (&mut self.draft, &mut self.terrain)
        } else {
            (&mut self.terrain, &mut self.draft)
        };
        // Heights still on their way from the other one would turn up much later.
        if other.heights_pending() {
            other.take_heights(gpu);
        }
        shown.build(gpu, layers);
        if shown.heights_pending() {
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

        let mut commands = Vec::new();
        let mut viewport = egui::Rect::NOTHING;
        let mut output = self.ctx.run_ui(input, |ui| {
            let mut bench = Workbench {
                scene: self.document.scene(),
                heights: &self.heights,
                view: &mut self.view,
                selected: &mut self.selected,
                reading: self.meter.reading(),
                commands: &mut commands,
            };
            viewport = ui::show(ui, &mut bench);
        });
        for command in commands {
            if let Err(error) = self.apply(command) {
                eprintln!("refused: {error}");
            }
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
