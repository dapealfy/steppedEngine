//! The window: events, the surface, and deciding when to draw.

use std::error::Error;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::ViewportId;
use glam::uvec2;
use studio_core::Gpu;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Theme, Window, WindowId};

use crate::cli::{Flight, World};
use crate::perf::{Bench, Frame};
use crate::studio::Studio;

/// Full frame rate continues this long after the last input.
const LINGER: Duration = Duration::from_millis(500);
/// An idle window is still redrawn this often, to keep the readout current.
const IDLE: Duration = Duration::from_secs(1);
/// Not an sRGB format: egui blends in gamma space, and the renderer encodes its own output.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;

pub fn run(flight: Option<Flight>) -> Result<(), Box<dyn Error>> {
    let event_loop = EventLoop::new()?;
    let mut shell = Shell {
        gpu: Gpu::open()?,
        main: None,
        bench: flight.map(|flight| Bench::new(flight.length)),
        flight,
        failure: None,
    };
    event_loop.run_app(&mut shell)?;
    shell.failure.map_or(Ok(()), Err)
}

struct Shell {
    gpu: Gpu,
    main: Option<MainWindow>,
    bench: Option<Bench>,
    flight: Option<Flight>,
    failure: Option<Box<dyn Error>>,
}

struct MainWindow {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    input: egui_winit::State,
    studio: Studio,
    /// `None` after a pause, so that the pause does not count as a slow frame.
    last_frame: Option<Instant>,
    last_resize: Option<Instant>,
    awake_until: Instant,
    next_tick: Instant,
}

impl ApplicationHandler for Shell {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.main.is_none() {
            match MainWindow::open(&self.gpu, event_loop, self.flight) {
                Ok(main) => self.main = Some(main),
                Err(error) => self.fail(event_loop, error),
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(main) = &mut self.main else { return };
        let response = main.input.on_window_event(&main.window, &event);
        if is_activity(&event, response.repaint) {
            main.wake();
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Occluded(false) => main.wake(),
            WindowEvent::Resized(size) => {
                main.resize(&self.gpu, size);
                // Draw at once, or the old picture is stretched to the new size.
                self.draw(event_loop);
            }
            WindowEvent::RedrawRequested => self.draw(event_loop),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(main) = &self.main else { return };
        let now = Instant::now();
        if now < main.awake_until || now >= main.next_tick {
            main.window.request_redraw();
            event_loop.set_control_flow(ControlFlow::Wait);
        } else {
            event_loop.set_control_flow(ControlFlow::WaitUntil(main.next_tick));
        }
    }
}

/// Whether an event is a reason to draw at full rate. egui-winit also wants a
/// repaint after every redraw, which would keep the window awake for ever.
fn is_activity(event: &WindowEvent, wants_repaint: bool) -> bool {
    wants_repaint && !matches!(event, WindowEvent::RedrawRequested)
}

impl Shell {
    fn draw(&mut self, event_loop: &ActiveEventLoop) {
        let Some(main) = &mut self.main else { return };
        match main.draw(&self.gpu) {
            Ok(Some(frame)) => {
                if let Some(bench) = &mut self.bench {
                    main.studio.tour(bench.seconds());
                    main.wake();
                    let (window, scene) = (&main.config, main.studio.view.drawn);
                    let setting = || {
                        format!(
                            "window {}x{}, scene {}x{}",
                            window.width, window.height, scene.x, scene.y
                        )
                    };
                    if bench.add(frame, setting) {
                        event_loop.exit();
                    }
                }
            }
            Ok(None) => {}
            Err(error) => self.fail(event_loop, error),
        }
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: Box<dyn Error>) {
        self.failure = Some(error);
        event_loop.exit();
    }
}

impl MainWindow {
    fn open(
        gpu: &Gpu,
        event_loop: &ActiveEventLoop,
        flight: Option<Flight>,
    ) -> Result<Self, Box<dyn Error>> {
        let attributes = Window::default_attributes()
            .with_title("Terrain Studio")
            .with_inner_size(LogicalSize::new(1280.0, 800.0))
            .with_min_inner_size(LogicalSize::new(900.0, 560.0))
            .with_theme(Some(Theme::Dark));
        let window = Arc::new(event_loop.create_window(attributes)?);
        let surface = gpu.instance.create_surface(window.clone())?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&gpu.adapter, size.width.max(1), size.height.max(1))
            .ok_or("this GPU can't draw to a window")?;
        config.format = FORMAT;
        config.color_space = wgpu::SurfaceColorSpace::Srgb;
        surface.configure(&gpu.device, &config);

        let world = flight.map_or(World::Island, |flight| flight.world);
        let mut studio = Studio::new(gpu, FORMAT, world.scene());
        if let Some(flight) = flight {
            studio.view.resolution = flight.resolution;
        }
        let input = egui_winit::State::new(
            studio.context().clone(),
            ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            Some(gpu.device.limits().max_texture_dimension_2d as usize),
        );
        let now = Instant::now();
        Ok(Self {
            window,
            surface,
            config,
            input,
            studio,
            last_frame: None,
            last_resize: None,
            awake_until: now + LINGER,
            next_tick: now,
        })
    }

    fn wake(&mut self) {
        self.awake_until = Instant::now() + LINGER;
    }

    fn resize(&mut self, gpu: &Gpu, size: PhysicalSize<u32>) {
        self.config.width = size.width.max(1);
        self.config.height = size.height.max(1);
        self.surface.configure(&gpu.device, &self.config);
        self.present_with_window(true);
        self.last_resize = Some(Instant::now());
        self.wake();
    }

    /// While an edge of the window is dragged, the picture and the window have
    /// to change together, or the interface wobbles.
    fn present_with_window(&self, together: bool) {
        // SAFETY: the layer is only borrowed to set one property.
        if let Some(surface) = unsafe { self.surface.as_hal::<wgpu::hal::api::Metal>() } {
            surface
                .render_layer()
                .lock()
                .setPresentsWithTransaction(together);
        }
    }

    /// Draws a frame, unless the window can't show one right now.
    fn draw(&mut self, gpu: &Gpu) -> Result<Option<Frame>, Box<dyn Error>> {
        use wgpu::CurrentSurfaceTexture as Current;

        self.next_tick = Instant::now() + IDLE;
        if self
            .last_resize
            .take_if(|at| at.elapsed() > LINGER / 2)
            .is_some()
        {
            self.present_with_window(false);
        }
        let texture = match self.surface.get_current_texture() {
            Current::Success(texture) | Current::Suboptimal(texture) => texture,
            unavailable => {
                match unavailable {
                    Current::Outdated => self.surface.configure(&gpu.device, &self.config),
                    Current::Lost => {
                        self.surface = gpu.instance.create_surface(self.window.clone())?;
                        self.surface.configure(&gpu.device, &self.config);
                    }
                    // Hidden behind other windows, most likely. Try again at the next tick.
                    _ => {}
                }
                self.last_frame = None;
                self.awake_until = Instant::now();
                return Ok(None);
            }
        };

        let now = Instant::now();
        let interval = self
            .last_frame
            .replace(now)
            .map(|last| (now - last).as_secs_f32());
        let input = self.input.take_egui_input(&self.window);
        let target = texture.texture.create_view(&Default::default());
        let size = uvec2(self.config.width, self.config.height);
        let output = self.studio.frame(gpu, input, &target, size, interval);
        self.window.pre_present_notify();
        gpu.queue.present(texture);
        self.input
            .handle_platform_output(&self.window, output.platform);

        if output.repaint_after.is_zero() {
            self.wake();
        } else if let Some(soon) = now.checked_add(output.repaint_after) {
            self.next_tick = self.next_tick.min(soon);
        }
        if Instant::now() >= self.awake_until {
            self.last_frame = None;
        }
        Ok(Some(output.cost))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawing_does_not_keep_the_window_awake() {
        assert!(!is_activity(&WindowEvent::RedrawRequested, true));
        assert!(is_activity(&WindowEvent::Focused(true), true));
        assert!(!is_activity(&WindowEvent::Focused(true), false));
    }
}
