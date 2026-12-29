//! The window: events, the surface, and deciding when to draw.

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::ViewportId;
use glam::uvec2;
use rfd::{AsyncFileDialog, AsyncMessageDialog, MessageButtons, MessageDialogResult, MessageLevel};
use studio_core::{Gpu, Scene};
use studio_mcp::{App, Call, Reply, Server, oneshot};
use studio_play::story::Part;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::platform::macos::WindowExtMacOS;
use winit::window::{CursorGrabMode, Theme, Window, WindowId};

use crate::cli::Flight;
use crate::files::{self, Answer, FileAction, Files, Next, Question};
use crate::macos::{self, Awake};
use crate::perf::{Bench, Frame};
use crate::studio::{Setup, Studio};
use crate::tools::{self, Desk};

/// Full frame rate continues this long after the last input.
const LINGER: Duration = Duration::from_millis(500);
/// An idle window is still redrawn this often, to keep the readout current.
const IDLE: Duration = Duration::from_secs(1);
/// Not an sRGB format: egui blends in gamma space, and the renderer encodes its own output.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;

/// What reaches the window from elsewhere.
enum Message {
    /// The user has answered a question.
    Answer(Answer),
    /// macOS wants the app to quit, but there are unsaved changes.
    Quit,
    /// An AI asks for something, and waits for the reply.
    Call(Box<Call>, oneshot::Sender<Reply>),
}

pub fn run(project: Option<PathBuf>, flight: Option<Flight>, play: bool, story: Option<String>) -> Result<(), Box<dyn Error>> {
    let event_loop = EventLoop::with_user_event().build()?;
    let (files, scene, message) = match &flight {
        // A measurement shows what it is told to, and leaves no traces.
        Some(flight) => {
            let scene = flight.world.scene()?;
            (Files::new(&scene), scene, None)
        }
        None => {
            let support = studio_mcp::support_folder();
            if let Some(folder) = &support {
                // Without its folder the app still works, only less safely.
                let _ = std::fs::create_dir_all(folder);
            }
            Files::start(support, project, Scene::island())
        }
    };
    let mut shell = Shell {
        gpu: Gpu::open()?,
        proxy: event_loop.create_proxy(),
        files,
        start: Some((scene, message)),
        main: None,
        control: None,
        asking: false,
        bench: flight.as_ref().map(|flight| Bench::new(flight.length)),
        play: play || flight.as_ref().is_some_and(|it| !it.drive.is_empty()),
        story: story.as_deref().and_then(Part::named),
        flight,
        failure: None,
    };
    event_loop.run_app(&mut shell)?;
    shell.failure.map_or(Ok(()), Err)
}

struct Shell {
    gpu: Gpu,
    proxy: EventLoopProxy<Message>,
    files: Files,
    /// What the window shows first, and tells the user.
    start: Option<(Scene, Option<String>)>,
    main: Option<MainWindow>,
    /// Lets an AI work in the app.
    control: Option<(Server, Awake)>,
    /// Whether the user has a question to answer.
    asking: bool,
    bench: Option<Bench>,
    /// Play as soon as the window is open.
    play: bool,
    /// Play the story from this part on.
    story: Option<Part>,
    flight: Option<Flight>,
    failure: Option<Box<dyn Error>>,
}

struct MainWindow {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    input: egui_winit::State,
    studio: Studio,
    /// What the title bar says, and whether it marks the project as changed.
    title: (String, bool),
    /// `None` after a pause, so that the pause does not count as a slow frame.
    last_frame: Option<Instant>,
    last_resize: Option<Instant>,
    awake_until: Instant,
    next_tick: Instant,
}

/// What a frame cost, and what the user wants done with files.
type Drawn = (Frame, Vec<FileAction>);

impl ApplicationHandler<Message> for Shell {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Some((scene, message)) = self.start.take() else {
            return;
        };
        match MainWindow::open(&self.gpu, event_loop, scene, self.flight.as_ref()) {
            Ok(mut main) => {
                if let Some(message) = message {
                    main.studio.tell(message);
                }
                self.main = Some(main);
            }
            Err(error) => return self.fail(event_loop, error),
        }
        let proxy = self.proxy.clone();
        macos::guard_quitting(move || {
            // Without the event loop there is nothing left to quit.
            let _ = proxy.send_event(Message::Quit);
        });
        if self.bench.is_none() {
            self.start_server();
        }
        if std::mem::take(&mut self.play) {
            let drive = self.flight.as_ref().map(|it| it.drive.clone()).unwrap_or_default();
            let Some(main) = &mut self.main else { return };
            if let Err(problem) = main.studio.start_play(&self.gpu, &drive, false) {
                if drive.is_empty() {
                    main.studio.tell(problem);
                } else {
                    return self.fail(event_loop, problem.into());
                }
            }
        }
        if let (Some(part), Some(main)) = (self.story.take(), &mut self.main)
            && let Err(problem) = main.studio.start_story(&self.gpu, part)
        {
            main.studio.tell(problem);
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        // Raw motion, which goes on while the pointer is caught for Play.
        if let (Some(main), DeviceEvent::MouseMotion { delta }) = (&mut self.main, event) {
            main.studio.mouse_moved(glam::vec2(delta.0 as f32, delta.1 as f32));
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, message: Message) {
        match message {
            Message::Answer(answer) => {
                self.asking = false;
                let Some(main) = &mut self.main else { return };
                main.wake();
                let next = self.files.answer(&self.gpu, &mut main.studio, answer);
                self.go_on(event_loop, next);
            }
            Message::Quit => self.act(event_loop, FileAction::Quit),
            Message::Call(call, reply) => {
                let Some(main) = &mut self.main else { return };
                main.studio.mention(tools::news(&call));
                let mut desk = Desk {
                    gpu: &self.gpu,
                    studio: &mut main.studio,
                    files: &mut self.files,
                    asking: self.asking,
                };
                // If nobody waits for it any more, it is done all the same.
                match *call {
                    // This takes a while, so the reply comes later.
                    Call::ImportAsset(wanted) => desk.import(&wanted, reply),
                    call => drop(reply.send(desk.answer(call))),
                }
                main.wake();
                self.follow_files();
            }
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.files.finish();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(main) = &mut self.main else { return };
        let response = main.input.on_window_event(&main.window, &event);
        if is_activity(&event, response.repaint) {
            main.wake();
        }
        match event {
            WindowEvent::CloseRequested => self.act(event_loop, FileAction::Quit),
            WindowEvent::Occluded(false) => main.wake(),
            // Another app gets the pointer back while it is in front.
            WindowEvent::Focused(focused) if main.studio.playing.is_some() => {
                catch_pointer(&main.window, focused && main.studio.wants_pointer_lock());
            }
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
        let Some(main) = &mut self.main else { return };
        // Models are finished even while the window is hidden.
        if main.studio.finish_imports(&self.gpu) {
            main.wake();
        }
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
    /// Lets MCP clients in. Their calls are carried out here, on the main
    /// thread, whether the window is visible or not.
    fn start_server(&mut self) {
        let Some(folder) = studio_mcp::support_folder() else {
            return;
        };
        let proxy = self.proxy.clone();
        let app: App = Arc::new(move |call| {
            let (sender, receiver) = oneshot::channel();
            // If the app has quit, the dropped sender tells the client.
            let _ = proxy.send_event(Message::Call(Box::new(call), sender));
            receiver
        });
        let Some(main) = &mut self.main else { return };
        match Server::start(&folder, app) {
            Ok(server) => {
                main.studio.setup = macos::bridge().map(|bridge| Setup::new(&bridge));
                self.control = Some((server, macos::stay_awake()));
            }
            Err(error) => main.studio.tell(format!("No AI can connect: {error}")),
        }
    }

    fn act(&mut self, event_loop: &ActiveEventLoop, action: FileAction) {
        // One question at a time.
        if self.asking {
            return;
        }
        let Some(main) = &mut self.main else { return };
        let next = self.files.act(&self.gpu, &mut main.studio, action);
        self.go_on(event_loop, next);
    }

    fn go_on(&mut self, event_loop: &ActiveEventLoop, next: Next) {
        match next {
            Next::Nothing => {}
            Next::Quit => event_loop.exit(),
            Next::Ask(question) => self.ask(question),
        }
    }

    /// Shows a question as a sheet on the window. The app goes on meanwhile, and
    /// the answer comes back as a message.
    fn ask(&mut self, question: Question) {
        let Some(main) = &self.main else { return };
        self.asking = true;
        let window = &main.window;
        let files = || {
            let mut dialog = AsyncFileDialog::new().set_parent(window);
            if let Some(folder) = files::projects_folder().filter(|it| it.is_dir()) {
                dialog = dialog.set_directory(folder);
            }
            dialog
        };
        let proxy = self.proxy.clone();
        let reply = move |answer: std::pin::Pin<Box<dyn Future<Output = Answer> + Send>>| {
            std::thread::spawn(move || {
                let answer = pollster::block_on(answer);
                // Nobody needs the answer once the app has quit.
                let _ = proxy.send_event(Message::Answer(answer));
            });
        };
        match question {
            Question::Unsaved(action) => {
                const SAVE: &str = "Save";
                const DISCARD: &str = "Don't Save";
                let buttons = [SAVE, DISCARD, "Cancel"].map(String::from);
                let [save, discard, cancel] = buttons;
                let choice = AsyncMessageDialog::new()
                    .set_parent(window)
                    .set_level(MessageLevel::Warning)
                    .set_title(format!("Save the changes to “{}”?", self.files.name()))
                    .set_description("Your changes will be lost if you don't save them.")
                    .set_buttons(MessageButtons::YesNoCancelCustom(save, discard, cancel))
                    .show();
                reply(Box::pin(async move {
                    match choice.await {
                        MessageDialogResult::Custom(label) if label == SAVE => Answer::Save(action),
                        MessageDialogResult::Custom(label) if label == DISCARD => {
                            Answer::Discard(action)
                        }
                        _ => Answer::NeverMind,
                    }
                }));
            }
            Question::SaveWhere(then) => {
                if let Some(folder) = files::projects_folder() {
                    // If it can't be made, the dialog starts somewhere else.
                    let _ = std::fs::create_dir_all(folder);
                }
                let name = match self.files.folder() {
                    Some(_) => self.files.name(),
                    None => "My world".into(),
                };
                let place = files().set_file_name(name).save_file();
                reply(Box::pin(async move {
                    let place = place.await;
                    place.map_or(Answer::NeverMind, |place| {
                        Answer::SaveTo(place.path().into(), then)
                    })
                }));
            }
            Question::OpenWhich => {
                let folder = files().set_title("Choose a project folder").pick_folder();
                reply(Box::pin(async move {
                    let folder = folder.await;
                    folder.map_or(Answer::NeverMind, |it| Answer::Open(it.path().into()))
                }));
            }
            Question::ImportModelWhich => {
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
                let file = AsyncFileDialog::new()
                    .set_parent(window)
                    .add_filter("Heightmaps", &["png", "raw", "r16"])
                    .pick_file();
                reply(Box::pin(async move {
                    let file = file.await;
                    file.map_or(Answer::NeverMind, |it| Answer::Import(it.path().into()))
                }));
            }
        }
    }

    /// Keeps the title bar, the safety copy and the question before quitting up to date.
    fn follow_files(&mut self) {
        let Some(main) = &mut self.main else { return };
        let scene = main.studio.scene();
        self.files.keep_safe(scene);
        let title = (self.files.name(), self.files.is_modified(scene));
        if title != main.title {
            main.window.set_title(&title.0);
            main.window.set_document_edited(title.1);
            macos::set_unsaved(title.1);
            main.title = title;
        }
    }

    fn draw(&mut self, event_loop: &ActiveEventLoop) {
        let Some(main) = &mut self.main else { return };
        let drawn = main.draw(&self.gpu);
        if self.bench.is_none() {
            self.follow_files();
        }
        match drawn {
            Ok(Some((frame, actions))) => {
                for action in actions {
                    self.act(event_loop, action);
                }
                if let (Some(bench), Some(main)) = (&mut self.bench, &mut self.main) {
                    let driving = main.studio.playing.is_some();
                    if !driving {
                        main.studio.tour(bench.seconds());
                    }
                    main.wake();
                    let (window, scene) = (&main.config, main.studio.view.drawn);
                    let setting = || {
                        format!(
                            "window {}x{}, scene {}x{}",
                            window.width, window.height, scene.x, scene.y
                        )
                    };
                    let report = main.studio.playing.as_ref().and_then(|it| it.arrived());
                    if bench.add(frame, setting) || report.is_some() {
                        if let Some(report) = report {
                            bench.finish();
                            println!("{report}");
                        }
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
        scene: Scene,
        flight: Option<&Flight>,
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

        let mut studio = Studio::new(gpu, FORMAT, scene);
        // Nobody listens to a measurement.
        studio.loud = flight.is_none_or(|it| !it.drive.is_empty());
        studio.load_library(gpu);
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
            title: Default::default(),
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
    fn draw(&mut self, gpu: &Gpu) -> Result<Option<Drawn>, Box<dyn Error>> {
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
        let mut output = self.studio.frame(gpu, input, &target, size, interval);
        if let Some(catch) = output.catch {
            catch_pointer(&self.window, catch);
        }
        // Whenever egui changes the shape of the pointer, it also shows it again, as when the large
        // map closes. So while Play has caught it, it has no shape at all.
        if self.window.has_focus() && self.studio.wants_pointer_lock() {
            output.platform.cursor_icon = egui::CursorIcon::None;
        }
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
        Ok(Some((output.cost, output.files)))
    }
}

/// Catches the pointer for Play, so that the mouse turns the view without
/// leaving the window, or lets it go again.
fn catch_pointer(window: &Window, catch: bool) {
    if catch {
        // A click goes to whatever is below the pointer, so that has to be within the window.
        let size = window.inner_size();
        let _ = window.set_cursor_position(PhysicalPosition::new(size.width / 2, size.height / 2));
    }
    let mode = if catch { CursorGrabMode::Locked } else { CursorGrabMode::None };
    // Where it can't be locked, it can at least be kept in the window.
    if window.set_cursor_grab(mode).is_err() && catch {
        let _ = window.set_cursor_grab(CursorGrabMode::Confined);
    }
    window.set_cursor_visible(!catch);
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
