use std::time::{Duration, Instant};

use egui_wgpu::ScreenDescriptor;
use glam::{UVec2, uvec2};
use studio_core::{Document, Scene};
use studio_render::{Gpu, GpuTimer, Renderer, View};

use crate::navigate::ViewState;
use crate::perf::{Frame, Meter};
use crate::ui;

/// The whole app except its window. The window and `--screenshot --ui` both
/// draw with [`Studio::frame`], so a checked screenshot is what the window shows.
pub struct Studio {
    document: Document,
    pub view: ViewState,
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
        let document = Document::default();
        let view = ViewState::new(document.scene().size);
        Self {
            document,
            view,
            meter: Meter::default(),
            renderer: Renderer::new(gpu, output_format),
            timer: GpuTimer::new(gpu),
            ctx,
            painter: egui_wgpu::Renderer::new(&gpu.device, output_format, Default::default()),
        }
    }

    pub fn context(&self) -> &egui::Context {
        &self.ctx
    }

    pub fn scene(&self) -> &Scene {
        self.document.scene()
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
        let reading = self.meter.reading();
        let mut output = self.ctx.run_ui(input, |ui| {
            let scene = self.document.scene();
            viewport = ui::show(ui, scene, &mut self.view, &reading, &mut commands);
        });
        for command in commands {
            if let Err(error) = self.document.apply(command) {
                eprintln!("refused: {error}");
            }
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
        };
        self.renderer.draw(
            gpu,
            &mut encoder,
            self.document.scene(),
            &view,
            self.view.drawn,
            self.timer.as_ref().map(GpuTimer::first_pass),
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
