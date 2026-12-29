//! The interface around the viewport. It only reads the scene: to change
//! something it hands back a command.

mod brush;
pub mod handles;
mod lakes;
mod layers;
mod materials;
mod plants;
mod roads;
mod towns;
mod water;

use std::collections::HashMap;
use std::sync::Arc;

use egui::{
    Align, Align2, Button, CentralPanel, Color32, Context, DragValue, FontData, FontDefinitions,
    FontFamily, FontId, Frame, Key, KeyboardShortcut, Label, Layout, Margin, Modifiers, Painter,
    Panel, PointerButton, Rect, Response, RichText, ScrollArea, Sense, Separator, Slider, Stroke,
    TextStyle, TextureHandle, Theme, Ui, vec2,
};
use glam::Vec3;
use studio_core::{Command, Document, HeightField, Id, Layer, LayerKind, Pool, Scene};
use studio_play::story::{CHAPTERS, Part};
use studio_render::Camera;

use crate::brush::{Brush, Pointer};
use crate::files::FileAction;
use crate::navigate::{self, Mode, ViewState};
use crate::perf::{FPS_FLOOR, MEMORY_LIMIT, MEMORY_NORMAL, Reading};
use crate::studio::Setup;

pub use plants::name_of;

const BAR: Color32 = Color32::from_rgb(0x2a, 0x2c, 0x2f);
const PANEL: Color32 = Color32::from_rgb(0x21, 0x22, 0x25);
const WELL: Color32 = Color32::from_rgb(0x15, 0x16, 0x18);
const CONTROL: Color32 = Color32::from_rgb(0x38, 0x3b, 0x3f);
const CONTROL_LIT: Color32 = Color32::from_rgb(0x46, 0x4a, 0x4f);
const TEXT: Color32 = Color32::from_rgb(0xdc, 0xde, 0xe1);
const QUIET: Color32 = Color32::from_rgb(0x9a, 0x9f, 0xa6);
const ACCENT: Color32 = Color32::from_rgb(0x2f, 0x7d, 0x6d);
const CAUTION: Color32 = Color32::from_rgb(0xe6, 0xb4, 0x50);
const ALARM: Color32 = Color32::from_rgb(0xf0, 0x7a, 0x6a);

const LABEL_WIDTH: f32 = 70.0;
/// Number fields have narrow sides, so that the longest numbers still fit.
/// One that doesn't would push its panel wider for good.
const NUMBER_PADDING: f32 = 4.0;

/// What everything is written with: TeX Gyre Heros, a free Helvetica, which is what Neue Haas
/// Grotesk has been called since 1960. Titles have a face of their own. crates/app/fonts has
/// their licences.
const PLAIN: &[u8] = include_bytes!("../../fonts/texgyreheros-regular.otf");
const BOLD: (&str, &[u8]) = ("bold", include_bytes!("../../fonts/texgyreheros-bold.otf"));
const POSTER: (&str, &[u8]) = ("poster", include_bytes!("../../fonts/Anton-Regular.ttf"));
/// The sign for money on Nirwana, which no font has: scripts/fonts/ruso.py makes it.
const SIGN: (&str, &[u8]) = ("sign", include_bytes!("../../fonts/ruso-regular.ttf"));
const BOLD_SIGN: (&str, &[u8]) = ("bold sign", include_bytes!("../../fonts/ruso-bold.ttf"));
/// The signs on the buttons of a controller: scripts/fonts/pad.py makes them.
const BUTTONS: (&str, &[u8]) = ("buttons", include_bytes!("../../fonts/pad.ttf"));

/// For whatever has to stand out of a text, and for titles.
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD.0.into()))
}

pub fn poster(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(POSTER.0.into()))
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    // egui's own stay behind them, for signs that they don't have.
    let others = fonts.families[&FontFamily::Proportional].clone();
    for ((name, file), sign, family) in [
        (("plain", PLAIN), SIGN, FontFamily::Proportional),
        (BOLD, BOLD_SIGN, FontFamily::Name(BOLD.0.into())),
        (POSTER, BOLD_SIGN, FontFamily::Name(POSTER.0.into())),
    ] {
        for (name, file) in [(name, file), sign, BUTTONS] {
            fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(file)));
        }
        fonts.families.insert(family, [name, sign.0, BUTTONS.0].map(String::from).into_iter().chain(others.clone()).collect());
    }
    fonts
}

pub fn set_style(ctx: &Context) {
    ctx.set_fonts(fonts());

    ctx.set_theme(Theme::Dark);
    ctx.style_mut_of(Theme::Dark, |style| {
        for (name, size) in [
            (TextStyle::Body, 13.0),
            (TextStyle::Button, 13.0),
            (TextStyle::Small, 11.0),
        ] {
            style.text_styles.insert(name, FontId::proportional(size));
        }
        style.spacing.item_spacing = vec2(8.0, 6.0);
        style.spacing.button_padding = vec2(9.0, 3.0);
        style.spacing.interact_size.y = 22.0;

        let visuals = &mut style.visuals;
        visuals.panel_fill = PANEL;
        visuals.window_fill = PANEL;
        visuals.extreme_bg_color = WELL;
        visuals.weak_text_color = Some(QUIET);
        visuals.selection.bg_fill = ACCENT;
        visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        visuals.slider_trailing_fill = true;
        let widgets = &mut visuals.widgets;
        widgets.noninteractive.bg_stroke = Stroke::new(1.0, WELL);
        widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        for (state, fill) in [
            (&mut widgets.inactive, CONTROL),
            (&mut widgets.hovered, CONTROL_LIT),
            (&mut widgets.active, CONTROL_LIT),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::NONE;
            state.fg_stroke = Stroke::new(1.0, TEXT);
            state.expansion = 0.0;
        }
    });
}

/// What the interface works with during one frame.
pub struct Workbench<'a> {
    pub document: &'a Document,
    pub scene: &'a Scene,
    pub ground: &'a dyn Land,
    pub view: &'a mut ViewState,
    pub selected: &'a mut Option<Id>,
    pub brush: &'a mut Brush,
    /// What the brush is told to do.
    pub pointer: &'a mut Option<Pointer>,
    pub reading: Reading,
    /// Something the user should know right now, and whether it is only news.
    pub message: Option<(&'a str, bool)>,
    pub setup: Option<&'a Setup>,
    /// A picture of every asset, and how many forms it has.
    pub pictures: &'a HashMap<String, TextureHandle>,
    pub counts: &'a HashMap<String, u32>,
    /// How many buildings each town has.
    pub houses: &'a HashMap<Id, u32>,
    /// Which way the user has clicked in the view, without a tool in hand.
    pub clicked: &'a mut Option<Vec3>,
    /// Changes to the scene that the user asked for.
    pub commands: &'a mut Vec<Command>,
    /// What else the user asked for.
    pub actions: &'a mut Vec<Action>,
}

impl Workbench<'_> {
    /// How many forms an asset has.
    pub fn forms(&self, asset: &str) -> u32 {
        self.counts.get(asset).copied().unwrap_or(1)
    }
}

/// What the interface needs to know about the ground.
pub trait Land {
    fn heights(&self) -> &HeightField;
    /// The water of a lake, unless it is dry.
    fn pool(&self, lake: Id) -> Option<&Pool>;
    /// How far the erosion that the terrain waits for has got, from 0 to 1.
    fn eroding(&self) -> Option<f32> {
        None
    }
}

/// Something that is not a change within the scene.
pub enum Action {
    Undo,
    Redo,
    File(FileAction),
    /// Gives a road new heights that suit the ground.
    FollowGround(Id),
    /// ▶ Play: walk and drive on the island where the camera looks.
    Play,
    /// The story, from this part on.
    Story(Part),
}

const OPEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
const SAVE_AS: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::S);
const UNDO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
const REDO: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Z);

/// Lays out the whole window and returns the part that shows the scene.
pub fn show(ui: &mut Ui, bench: &mut Workbench<'_>) -> Rect {
    let bar = Frame::new()
        .fill(BAR)
        .inner_margin(Margin::symmetric(12, 0));
    let panel = Frame::new().fill(PANEL).inner_margin(Margin::same(12));

    Panel::top("tools")
        .exact_size(40.0)
        .frame(bar)
        .show(ui, |ui| tools(ui, bench));
    Panel::bottom("status")
        .exact_size(26.0)
        .frame(bar)
        .show(ui, |ui| status(ui, bench));
    Panel::left("layers")
        .default_size(210.0)
        .size_range(170.0..=400.0)
        .frame(panel)
        .show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                layers::list(ui, bench);
                ui.add_space(14.0);
                materials::list(ui, bench);
                ui.add_space(14.0);
                lakes::list(ui, bench);
                ui.add_space(14.0);
                roads::list(ui, bench);
                ui.add_space(14.0);
                towns::list(ui, bench);
                ui.add_space(14.0);
                water::list(ui, bench);
                ui.add_space(14.0);
                plants::list(ui, bench);
            });
        });
    Panel::right("properties")
        .default_size(270.0)
        .size_range(270.0..=420.0)
        .frame(panel)
        .show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                brush::properties(ui, bench.brush, bench.scene);
                layers::properties(ui, bench);
                materials::properties(ui, bench);
                lakes::properties(ui, bench);
                roads::properties(ui, bench);
                towns::properties(ui, bench);
                water::properties(ui, bench);
                plants::properties(ui, bench);
                properties(ui, bench.scene, bench.view, bench.commands);
            });
        });
    Panel::bottom("assets")
        .default_size(150.0)
        .size_range(70.0..=360.0)
        .resizable(true)
        .frame(panel)
        .show(ui, |ui| plants::shelf(ui, bench));
    CentralPanel::no_frame()
        .show(ui, |ui| {
            let viewport = ui.allocate_rect(ui.max_rect(), Sense::drag());
            brush::shortcuts(ui, bench.brush);
            // A tool or a handle takes the main button, which otherwise moves the view.
            let on_handle = handles::show(ui, &viewport, bench)
                | roads::handles(ui, &viewport, bench)
                | towns::handles(ui, &viewport, bench);
            let brush_in_hand = bench.brush.tool.is_some() || on_handle;
            bench.view.navigate(
                ui,
                &viewport,
                bench.ground.heights(),
                bench.scene.sea,
                brush_in_hand,
            );
            *bench.pointer = brush::point(ui, &viewport, bench);
            if !brush_in_hand {
                *bench.clicked = click(ui, &viewport, bench.view);
            }
            axes(
                &ui.painter_at(viewport.rect),
                viewport.rect,
                &bench.view.camera,
            );
            viewport.rect
        })
        .inner
}

/// Which way a click went, if the pointer stayed where it was pressed.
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
    let from =
        from.or_else(|| at.map(|at| at - viewport.total_drag_delta().unwrap_or_default()))?;
    let at = at.filter(|at| at.distance(from) < STILL && viewport.rect.contains(*at))?;
    Some(view.ray(at, viewport.rect))
}

fn tools(ui: &mut Ui, bench: &mut Workbench<'_>) {
    let Workbench {
        document,
        scene,
        ground,
        view,
        brush,
        setup,
        actions,
        ..
    } = bench;
    ui.horizontal_centered(|ui| {
        ui.menu_button("File", |ui| file_menu(ui, actions));
        ui.menu_button("AI", |ui| ai_menu(ui, *setup));
        // The longer shortcut first, because egui takes it for the shorter one too.
        for (keys, action) in [
            (SAVE_AS, FileAction::SaveAs),
            (SAVE, FileAction::Save),
            (OPEN, FileAction::Open),
        ] {
            if ui.input_mut(|input| input.consume_shortcut(&keys)) {
                actions.push(Action::File(action));
            }
        }
        divider(ui);
        // Text fields have an undo of their own. Redo comes first, because egui
        // takes its keys for those of undo with a shift too many.
        let listening = !ui.ctx().egui_wants_keyboard_input();
        let [redo, undo] = [REDO, UNDO]
            .map(|keys| listening && ui.input_mut(|input| input.consume_shortcut(&keys)));
        for (label, shortcut, typed, step, action) in [
            ("Undo", UNDO, undo, document.can_undo(), Action::Undo),
            ("Redo", REDO, redo, document.can_redo(), Action::Redo),
        ] {
            let keys = ui.ctx().format_shortcut(&shortcut);
            let button = ui.add_enabled(step.is_some(), Button::new(label));
            let pressed = match step {
                Some(step) => button.on_hover_text(format!("{step} ({keys})")).clicked(),
                None => false,
            };
            if pressed || (typed && step.is_some()) {
                actions.push(action);
            }
        }
        divider(ui);
        ui.selectable_value(&mut view.mode, Mode::Orbit, "Orbit")
            .on_hover_text("Circle the spot in the middle of the view");
        ui.selectable_value(&mut view.mode, Mode::Fly, "Fly")
            .on_hover_text("Glide over the ground with W A S D, like in a city builder");
        divider(ui);
        brush::tools(ui, brush);
        if ui
            .button("Whole world")
            .on_hover_text("See everything from the south-east")
            .clicked()
        {
            view.show_world(ground.heights(), scene.sea, navigate::SOUTH_EAST);
        }
        if ui
            .button("From above")
            .on_hover_text("Look straight down, north at the top")
            .clicked()
        {
            view.show_world(ground.heights(), scene.sea, navigate::ABOVE);
        }
        divider(ui);
        ui.toggle_value(&mut view.grid, "Grid").on_hover_text(
            "Lines every 10 m, stronger every 100 m. Red runs east, blue runs south.",
        );
        divider(ui);
        if ui
            .button("▶ Play")
            .on_hover_text(format!("Walk and drive where the camera looks. Esc comes back.\n\n{KEYS}\n{}", codes()))
            .clicked()
        {
            actions.push(Action::Play);
        }
        story_menu(ui, actions);
    });
}

/// Nothing on the screen tells these while somebody plays.
const KEYS: &str = "W A S D: walk or drive   Shift: run   Space: jump, or the handbrake\n\
    Space at a wall, a car or a boat: climb it, also out of the water\n\
    F: get in or on, get out, jump out at speed, leave or take the helm, rent, sleep in a bed\n\
    E: fish at the sea, a river or a lake, sell the fish at a counter, and try things on in a clothes shop\n\
    Left mouse: punch   Hold right mouse near someone: R greet or defuse, F antagonize, E take lead, buy or sell,\n\
    Q guard, Space dodge\n\
    Tab: hold it for what you have with you, point with the mouse, E and Q for the next and the last thing there;\n\
    tap it to put away what is in your hand, or to take it again\n\
    With a weapon from there: hold right mouse to aim, left mouse shoots or throws, R reloads\n\
    V mask   C change clothes   H hair colour   G carry or put away shotgun\n\
    Hold H while driving a car or bike: horn
\
    R in a vehicle: the next radio station, or hold it and choose one with Q and E or the mouse\n\
    ↑: phone, arrows and Enter in it, hold ↓ to put it away   ↓: money   M: map\n\
    A controller works as well, one for the Xbox or for the PlayStation: hold its View or Create button in the game\n\
    to see what all the others do";

/// The same for cheat codes.
fn codes() -> String {
    format!("Ctrl Shift C: type a cheat code, then Enter\n{}", crate::play::cheat::codes())
}

/// Where to begin with the story: where one left it, at the beginning, or at any part.
fn story_menu(ui: &mut Ui, actions: &mut Vec<Action>) {
    let menu = ui.menu_button("Story", |ui| {
        let mut choose = |ui: &mut Ui, label: &str, part: Part| {
            if ui.button(label).clicked() {
                actions.push(Action::Story(part));
                ui.close();
            }
        };
        if let Some(part) = crate::play::story::reached().filter(|it| *it != Part::Gold) {
            choose(ui, &format!("Continue: {}", part.title()), part);
        }
        choose(ui, "From the beginning", Part::Gold);
        ui.separator();
        for (chapter, name) in CHAPTERS.into_iter().enumerate() {
            ui.menu_button(name, |ui| {
                for part in Part::all().filter(|it| it.chapter() == chapter) {
                    choose(ui, part.title(), part);
                }
            });
        }
    });
    menu.response.on_hover_text(format!("Rafael's story. Esc comes back.\n\n{KEYS}\n{}", codes()));
}

fn file_menu(ui: &mut Ui, actions: &mut Vec<Action>) {
    let mut choose = |ui: &mut Ui, label: &str, keys: Option<KeyboardShortcut>, action| {
        let mut button = Button::new(label);
        if let Some(keys) = keys {
            button = button.shortcut_text(ui.ctx().format_shortcut(&keys));
        }
        if ui.add(button).clicked() {
            actions.push(Action::File(action));
            ui.close();
        }
    };
    ui.menu_button("Export", |ui| {
        for kind in crate::export::Kind::ALL {
            choose(ui, kind.label(), None, FileAction::Export(kind));
        }
    });
    choose(ui, "Take a photo", None, FileAction::Photo);
    ui.separator();
    ui.menu_button("New", |ui| {
        let new = |scene| FileAction::New(Box::new(scene));
        for (label, scene) in [
            ("Nirwana Island, 8 km", Scene::island as fn() -> Scene),
            ("Tropical coast, 4 km", Scene::coast),
            ("Alpine valley, 2 km", Scene::valley),
        ] {
            choose(ui, label, None, new(scene()));
        }
        ui.separator();
        for size in Scene::SIZES {
            let label = format!("Level ground, {} km", size / 1024.0);
            choose(ui, &label, None, new(Scene::new(size)));
        }
    });
    choose(ui, "Open…", Some(OPEN), FileAction::Open);
    ui.separator();
    choose(ui, "Save", Some(SAVE), FileAction::Save);
    choose(ui, "Save as…", Some(SAVE_AS), FileAction::SaveAs);
    ui.separator();
    let import = FileAction::ImportHeightmap;
    choose(ui, "Import heightmap…", None, import);
    choose(ui, "Import model…", None, FileAction::ImportModel);
}

/// How to let an AI work in the app.
fn ai_menu(ui: &mut Ui, setup: Option<&Setup>) {
    ui.set_max_width(290.0);
    let Some(setup) = setup else {
        empty(ui, "No AI can connect right now.");
        return;
    };
    empty(
        ui,
        "An AI can build in this window while you watch. It connects over MCP, only from this Mac.",
    );
    ui.add_space(4.0);
    for (label, text) in [
        ("Copy command for Claude Code", &setup.command),
        ("Copy JSON for other clients", &setup.json),
    ] {
        if ui.button(label).clicked() {
            ui.ctx().copy_text(text.clone());
            ui.close();
        }
    }
}

fn properties(ui: &mut Ui, scene: &Scene, view: &mut ViewState, commands: &mut Vec<Command>) {
    title(ui, "Sun");
    let mut sun = scene.sun;
    let turned = slider(
        ui,
        "Direction",
        Slider::new(&mut sun.azimuth, 0.0..=360.0)
            .fixed_decimals(0)
            .suffix("°"),
    )
    .on_hover_text("Compass bearing: 0° is north, 90° is east");
    let raised = slider(
        ui,
        "Height",
        Slider::new(&mut sun.elevation, -90.0..=90.0)
            .fixed_decimals(0)
            .suffix("°"),
    )
    .on_hover_text("Angle above the horizon. Below 0° it is dusk, and then night");
    if turned.changed() || raised.changed() {
        commands.push(Command::SetSun(sun));
    }
    let mut clouds = scene.clouds;
    if percent_slider(ui, "Clouds", &mut clouds, 0.0..=1.0)
        .on_hover_text("How much of the sky they cover. Their shadows drift over the land.")
        .changed()
    {
        commands.push(Command::SetClouds(clouds));
    }

    ui.add_space(14.0);
    title(ui, "Sea");
    let mut sea = scene.sea;
    row(ui, "Present", |ui| {
        let mut present = sea.is_some();
        if ui.checkbox(&mut present, "").changed() {
            sea = present.then_some(0.0);
        }
    });
    if let Some(level) = &mut sea {
        slider(
            ui,
            "Level",
            Slider::new(level, -100.0..=500.0)
                .fixed_decimals(0)
                .suffix(" m"),
        )
        .on_hover_text("Height of the water");
    }
    if sea != scene.sea {
        commands.push(Command::SetSea(sea));
    }

    ui.add_space(14.0);
    title(ui, "Camera");
    row(ui, "Position", |ui| {
        let eye = &mut view.camera.eye;
        numbers(
            ui,
            [
                (&mut eye.x, "East"),
                (&mut eye.y, "Up"),
                (&mut eye.z, "South"),
            ],
        );
    });
    let mut degrees = view.camera.fov.to_degrees();
    if slider(
        ui,
        "Lens",
        Slider::new(&mut degrees, 15.0..=90.0)
            .fixed_decimals(0)
            .suffix("°"),
    )
    .on_hover_text("Vertical field of view")
    .changed()
    {
        view.camera.fov = degrees.to_radians();
    }
    percent_slider(ui, "Fly speed", &mut view.fly_speed, 0.25..=4.0)
        .on_hover_text("How fast W A S D move the view. High up it always moves faster.");

    ui.add_space(14.0);
    title(ui, "Viewport");
    let mut percent = view.resolution * 100.0;
    if slider(
        ui,
        "Resolution",
        Slider::new(&mut percent, 25.0..=100.0)
            .fixed_decimals(0)
            .suffix("%"),
    )
    .on_hover_text("Lower is faster. The scene is drawn smaller and scaled up.")
    .changed()
    {
        view.resolution = percent / 100.0;
    }
    row(ui, "Drawn at", |ui| {
        ui.label(format!("{} × {}", view.drawn.x, view.drawn.y));
    });
}

fn status(ui: &mut Ui, bench: &mut Workbench<'_>) {
    let reading = &bench.reading;
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let megabytes = reading.memory as f32 / 1e6;
        let memory = if megabytes < 1000.0 {
            format!("{megabytes:.0} MB")
        } else {
            format!("{:.2} GB", megabytes / 1000.0)
        };
        let color = match reading.memory {
            MEMORY_LIMIT.. => ALARM,
            MEMORY_NORMAL.. => CAUTION,
            _ => QUIET,
        };
        metric(ui, 56.0, memory, color)
            .on_hover_text("Memory used. The budget is 2.5 GB, never above 3.5 GB.");
        // An idle processor runs slowly, so frame times would mislead then.
        let busy = reading.fps.is_some();
        if let Some(gpu) = reading.gpu_ms.filter(|_| busy) {
            metric(ui, 72.0, format!("GPU {gpu:.1} ms"), QUIET)
                .on_hover_text("Time the graphics processor needs for a frame");
        }
        if let Some(cpu) = reading.cpu_ms.filter(|_| busy) {
            metric(ui, 72.0, format!("CPU {cpu:.1} ms"), QUIET)
                .on_hover_text("Time the processor needs for a frame");
        }
        let (rate, color) = match reading.fps {
            None => ("Idle".into(), QUIET),
            Some(fps) if fps < FPS_FLOOR => (format!("{fps:.0} fps"), CAUTION),
            Some(fps) => (format!("{fps:.0} fps"), TEXT),
        };
        metric(ui, 48.0, rate, color)
            .on_hover_text("Frames each second. Drawing pauses when nothing changes.");
        if let Some(done) = bench.ground.eroding() {
            divider(ui);
            let stop = ui
                .small_button("Stop")
                .on_hover_text("Turns erosion off. Turning it on again starts over.");
            if stop.clicked() {
                let eroding = |layer: &&Layer| layer.visible && matches!(layer.kind, LayerKind::Erosion(_));
                for layer in bench.scene.layers.iter().filter(eroding) {
                    let hidden = Layer {
                        visible: false,
                        ..layer.clone()
                    };
                    bench.commands.push(Command::SetLayer(hidden));
                }
            }
            metric(ui, 84.0, format!("Eroding {:.0}%", done * 100.0), TEXT)
                .on_hover_text("Water is wearing the ground down. The draft shows a quick version meanwhile.");
        }

        let hint = match (bench.brush.tool, bench.view.mode) {
            (Some(crate::brush::Tool::Place | crate::brush::Tool::Building), _) => "Click to place it, two fingers or the right button to look around, Esc to stop",
            (Some(_), _) => "Drag to paint, two fingers or the right button to look around, [ and ] for the size, Esc to stop",
            (None, Mode::Orbit) => "Drag or use two fingers to orbit, add Shift to pan, pinch to zoom",
            (None, Mode::Fly) => "W A S D to move, Q E to turn, R F to tilt, two fingers or Z X to zoom, drag to look around, Shift to hurry",
        };
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let (text, color) = match bench.message {
                None => (hint, QUIET),
                Some((news, true)) => (news, TEXT),
                Some((problem, false)) => (problem, CAUTION),
            };
            ui.add(Label::new(RichText::new(text).small().color(color)).truncate());
        });
    });
}

/// A figure with a fixed width, so its neighbours hold still while it changes.
fn metric(ui: &mut Ui, width: f32, text: String, color: Color32) -> Response {
    let size = vec2(width, ui.available_height());
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        ui.set_min_width(width);
        ui.label(RichText::new(text).small().color(color))
    })
    .inner
}

fn divider(ui: &mut Ui) {
    ui.add(Separator::default().vertical().shrink(11.0));
}

fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).variation(b"wght", 600.0));
    ui.add_space(2.0);
}

fn empty(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(QUIET));
}

/// A label with its control beside it, lined up with the rows around it.
fn row<R>(ui: &mut Ui, label: &str, control: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let size = vec2(LABEL_WIDTH, ui.spacing().interact_size.y);
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_width(LABEL_WIDTH);
            ui.label(RichText::new(label).color(QUIET));
        });
        control(ui)
    })
    .inner
}

/// Coordinates side by side, as wide as the row allows.
fn numbers<const N: usize>(ui: &mut Ui, values: [(&mut f32, &str); N]) {
    const GAP: f32 = 4.0;
    ui.spacing_mut().item_spacing.x = GAP;
    ui.spacing_mut().button_padding.x = NUMBER_PADDING;
    let width = ((ui.available_width() - (N - 1) as f32 * GAP) / N as f32).floor();
    for (value, axis) in values {
        ui.add_sized(
            [width, ui.spacing().interact_size.y],
            DragValue::new(value).speed(1.0).fixed_decimals(0),
        )
        .on_hover_text(format!("{axis}, in metres"));
    }
}

fn slider(ui: &mut Ui, label: &str, slider: Slider<'_>) -> Response {
    const VALUE_WIDTH: f32 = 58.0;
    row(ui, label, |ui| {
        ui.spacing_mut().interact_size.x = VALUE_WIDTH;
        ui.spacing_mut().button_padding.x = NUMBER_PADDING;
        ui.spacing_mut().slider_width =
            ui.available_width() - VALUE_WIDTH - ui.spacing().item_spacing.x;
        ui.add(slider)
    })
}

fn percent_slider(
    ui: &mut Ui,
    name: &str,
    value: &mut f32,
    limits: std::ops::RangeInclusive<f32>,
) -> Response {
    let mut percent = *value * 100.0;
    let range = limits.start() * 100.0..=limits.end() * 100.0;
    let response = slider(
        ui,
        name,
        Slider::new(&mut percent, range)
            .fixed_decimals(0)
            .suffix("%"),
    );
    if response.changed() {
        *value = (percent / 100.0).clamp(*limits.start(), *limits.end());
    }
    response
}

/// Shows which way the axes point, with north marked.
fn axes(painter: &Painter, viewport: Rect, camera: &Camera) {
    let centre = viewport.right_top() + vec2(-48.0, 48.0);
    painter.circle_filled(centre, 38.0, Color32::from_black_alpha(70));
    let mut arms = [
        (Vec3::X, "X", Color32::from_rgb(0xe8, 0x5d, 0x55)),
        (Vec3::Y, "Y", Color32::from_rgb(0x86, 0xc4, 0x5a)),
        (Vec3::Z, "Z", Color32::from_rgb(0x5b, 0x93, 0xe8)),
        (Vec3::NEG_Z, "N", Color32::from_rgb(0xe4, 0xe6, 0xe8)),
    ];
    // Far arms first, so that near ones cover them.
    let depth = |axis: Vec3| axis.dot(camera.forward());
    arms.sort_by(|a, b| depth(b.0).total_cmp(&depth(a.0)));
    for (axis, name, color) in arms {
        let tip = centre + vec2(axis.dot(camera.right()), -axis.dot(camera.up())) * 27.0;
        painter.line_segment([centre, tip], Stroke::new(2.0, color));
        painter.circle_filled(tip, 8.0, color);
        painter.text(
            tip,
            Align2::CENTER_CENTER,
            name,
            FontId::proportional(10.5),
            Color32::BLACK,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::Tool;
    use egui::accesskit::Role;
    use egui::{
        Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, RawInput,
        TouchPhase, Vec2, pos2,
    };
    use std::sync::LazyLock;
    use studio_core::{Object, Sun};

    impl Land for HeightField {
        fn heights(&self) -> &HeightField {
            self
        }

        fn pool(&self, _: Id) -> Option<&Pool> {
            None
        }
    }

    static LEVEL: LazyLock<HeightField> =
        LazyLock::new(|| HeightField::new(2048.0, 129, vec![0.0; 129 * 129]));

    /// The interface without a window or a GPU, driven by made-up input.
    struct Rig {
        ctx: Context,
        scene: Scene,
        view: ViewState,
        selected: Option<Id>,
        brush: Brush,
        pointer: Option<Pointer>,
        clicked: Option<Vec3>,
        time: f64,
        viewport: Rect,
        commands: Vec<Command>,
        actions: Vec<Action>,
        /// What is on screen: its role, its label and where it is, from top to bottom.
        widgets: Vec<(Role, String, Rect)>,
        /// What can only be read, and where that is.
        texts: Vec<(String, Rect)>,
    }

    impl Rig {
        fn new() -> Self {
            Self::with(Scene::default())
        }

        fn with(scene: Scene) -> Self {
            let ctx = Context::default();
            set_style(&ctx);
            ctx.enable_accesskit();
            let mut rig = Self {
                ctx,
                view: ViewState::new(&LEVEL, None),
                selected: None,
                brush: Brush::default(),
                pointer: None,
                clicked: None,
                scene,
                time: 0.0,
                viewport: Rect::NOTHING,
                commands: Vec::new(),
                actions: Vec::new(),
                widgets: Vec::new(),
                texts: Vec::new(),
            };
            // Panels only know their final size after they have been laid out once.
            rig.frame(vec![]);
            rig.frame(vec![]);
            rig
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.time += 1.0 / 60.0;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0))),
                time: Some(self.time),
                events,
                focused: true,
                ..Default::default()
            };
            let mut output = self.ctx.run_ui(input, |ui| {
                let mut bench = Workbench {
                    document: &Document::default(),
                    scene: &self.scene,
                    ground: &*LEVEL,
                    view: &mut self.view,
                    selected: &mut self.selected,
                    brush: &mut self.brush,
                    pointer: &mut self.pointer,
                    reading: Reading::default(),
                    message: None,
                    setup: None,
                    pictures: &HashMap::new(),
                    counts: &HashMap::new(),
                    houses: &HashMap::new(),
                    clicked: &mut self.clicked,
                    commands: &mut self.commands,
                    actions: &mut self.actions,
                };
                self.viewport = show(ui, &mut bench);
            });
            output.textures_delta.clear();
            let nodes = output.platform_output.accesskit_update.unwrap().nodes;
            let place = |node: &egui::accesskit::Node| {
                let b = node.bounds()?;
                Some(Rect::from_min_max(
                    pos2(b.x0 as f32, b.y0 as f32),
                    pos2(b.x1 as f32, b.y1 as f32),
                ))
            };
            self.widgets = nodes
                .iter()
                .filter_map(|(_, node)| {
                    Some((
                        node.role(),
                        node.label().unwrap_or_default().to_owned(),
                        place(node)?,
                    ))
                })
                .collect();
            self.texts = nodes
                .iter()
                .filter_map(|(_, node)| Some((node.value()?.to_owned(), place(node)?)))
                .collect();
            self.widgets
                .sort_by(|(.., a), (.., b)| a.top().total_cmp(&b.top()));
        }

        fn all(&self, role: Role) -> Vec<Rect> {
            let these = self.widgets.iter().filter(|(found, ..)| *found == role);
            these.map(|(.., rect)| *rect).collect()
        }

        fn find(&self, label: &str) -> Pos2 {
            let found = self.widgets.iter().find(|(_, text, _)| text == label);
            let (.., rect) = found.unwrap_or_else(|| panic!("nothing is called {label}"));
            rect.center()
        }

        fn click(&mut self, label: &str) {
            self.drag(self.find(label), Vec2::ZERO);
        }

        /// The names of the layers from top to bottom, once everything asked for is done.
        fn names_after_commands(&mut self) -> Vec<String> {
            let mut document = Document::new(self.scene.clone());
            for command in self.commands.drain(..) {
                document.apply(command).unwrap();
            }
            let layers = document.scene().layers.iter().rev();
            layers.map(|layer| layer.name.clone()).collect()
        }

        fn drag(&mut self, from: Pos2, by: Vec2) {
            let button = |pos, pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![Event::PointerMoved(from)]);
            self.frame(vec![button(from, true)]);
            self.frame(vec![Event::PointerMoved(from + by)]);
            self.frame(vec![button(from + by, false)]);
        }

        fn scroll(&mut self, unit: MouseWheelUnit, delta: Vec2) {
            let wheel = Event::MouseWheel {
                unit,
                delta,
                phase: TouchPhase::Move,
                source: MouseWheelSource::Unknown,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![Event::PointerMoved(self.viewport.center())]);
            self.frame(vec![wheel]);
        }
    }

    /// The ground in the middle of the view, which is what a camera orbits.
    fn in_the_middle(camera: &Camera) -> Vec3 {
        LEVEL
            .raycast(camera.eye, camera.forward(), Camera::MAX_DISTANCE)
            .unwrap()
    }

    #[test]
    fn the_keys_are_told_where_one_begins_to_play() {
        let mut rig = Rig::new();
        let rest = |rig: &mut Rig, label: &str| {
            let there = rig.find(label);
            rig.frame(vec![Event::PointerMoved(there)]);
            (0..90).for_each(|_| rig.frame(vec![]));
            rig.texts.iter().find(|(text, _)| text.contains(KEYS)).map(|(_, rect)| *rect)
        };
        for label in ["▶ Play", "Story"] {
            let told = rest(&mut rig, label).unwrap_or_else(|| panic!("{label} tells no keys"));
            assert!(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0)).contains_rect(told), "{label}: {told}");
        }
        // They do not cover what one can choose.
        rig.click("Story");
        rig.frame(vec![]);
        assert!(rest(&mut rig, "From the beginning").is_none());
    }

    #[test]
    fn long_numbers_do_not_push_the_panels_wider() {
        let mut rig = Rig::new();
        let before = rig.viewport;
        rig.view.camera.eye = glam::vec3(-20000.0, 20000.0, -20000.0);
        rig.view.fly_speed = 4.0;
        rig.scene.sun.azimuth = 360.0;
        for _ in 0..100 {
            rig.frame(vec![]);
        }
        assert_eq!(rig.viewport, before);
    }

    #[test]
    fn dragging_the_viewport_orbits() {
        let mut rig = Rig::new();
        let before = rig.view.camera;
        let held = in_the_middle(&before);
        rig.drag(rig.viewport.center(), vec2(100.0, 0.0));
        let after = rig.view.camera;
        assert!((after.heading - before.heading).abs() > 0.4);
        assert!(after.pivot().abs_diff_eq(held, 0.1));
    }

    #[test]
    fn dragging_a_panel_leaves_the_camera_alone() {
        let mut rig = Rig::new();
        let before = rig.view.camera;
        for panel in [pos2(80.0, 400.0), pos2(1150.0, 600.0), pos2(600.0, 750.0)] {
            assert!(!rig.viewport.contains(panel));
            rig.drag(panel, vec2(30.0, 10.0));
        }
        assert_eq!(rig.view.camera, before);
    }

    #[test]
    fn taking_hold_of_the_view_from_above_does_not_spin_it() {
        let mut rig = Rig::new();
        rig.view.show_world(&LEVEL, None, navigate::ABOVE);
        rig.drag(rig.viewport.center(), Vec2::ZERO);
        assert_eq!(rig.view.camera.heading, 0.0);
    }

    #[test]
    fn the_camera_never_goes_underground() {
        let mut rig = Rig::new();
        let held = in_the_middle(&rig.view.camera);
        rig.drag(rig.viewport.center(), vec2(0.0, -380.0));
        assert!(rig.view.camera.eye.y >= 1.0);
        // It still faces the ground that was in the middle of the view.
        assert!(rig.view.camera.pivot().distance(held) < 2.0);
    }

    #[test]
    fn two_fingers_orbit_and_a_wheel_zooms() {
        let mut rig = Rig::new();
        let before = rig.view.camera;
        rig.scroll(MouseWheelUnit::Point, vec2(60.0, 0.0));
        assert!((rig.view.camera.heading - before.heading).abs() > 0.2);
        assert!((rig.view.camera.distance - before.distance).abs() < 0.5);

        rig.scroll(MouseWheelUnit::Line, vec2(0.0, 2.0));
        assert!(rig.view.camera.distance < 0.8 * before.distance);
    }

    fn key(key: Key, pressed: bool) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    /// A rig that flies 100 m above level ground and looks north, half way down.
    fn flying() -> Rig {
        let mut rig = Rig::new();
        rig.view.mode = Mode::Fly;
        rig.view.camera =
            Camera::looking_at(glam::vec3(0.0, 100.0, 100.0), glam::vec3(0.0, 0.0, 0.0));
        rig
    }

    /// Holds a key down for a second, lets go of it and waits until all is still.
    fn hold(rig: &mut Rig, held: Key) {
        rig.frame(vec![key(held, true)]);
        (0..60).for_each(|_| rig.frame(vec![]));
        rig.frame(vec![key(held, false)]);
        (0..60).for_each(|_| rig.frame(vec![]));
    }

    #[test]
    fn keys_fly_only_in_fly_mode() {
        let mut rig = flying();
        rig.view.mode = Mode::Orbit;
        let before = rig.view.camera;
        hold(&mut rig, Key::W);
        assert_eq!(rig.view.camera, before);

        rig.view.mode = Mode::Fly;
        for (held, right, ahead) in [
            (Key::W, 0.0, 1.0),
            (Key::D, 1.0, 0.0),
            (Key::ArrowDown, 0.0, -1.0),
            (Key::ArrowLeft, -1.0, 0.0),
        ] {
            let before = rig.view.camera;
            hold(&mut rig, held);
            let moved = rig.view.camera.eye - before.eye;
            // Level, and as fast as the height of 100 m makes it.
            assert!(moved.y.abs() < 0.1, "{held:?}: {moved}");
            let expected = glam::vec3(right, 0.0, -ahead) * 75.0;
            assert!(moved.distance(expected) < 8.0, "{held:?}: {moved}");
            assert_eq!(rig.view.camera.heading, before.heading);
        }
        let stopped = rig.view.camera;
        rig.frame(vec![]);
        assert_eq!(rig.view.camera, stopped);
    }

    #[test]
    fn flying_is_faster_high_up() {
        let mut distances = [10.0, 400.0].map(|height| {
            let mut rig = flying();
            let camera = &mut rig.view.camera;
            *camera =
                Camera::looking_at(glam::vec3(0.0, height, height), glam::vec3(0.0, 0.0, 0.0));
            let before = camera.eye;
            hold(&mut rig, Key::W);
            rig.view.camera.eye.distance(before)
        });
        distances.sort_by(f32::total_cmp);
        assert!(distances[1] > 10.0 * distances[0], "{distances:?}");
    }

    #[test]
    fn flying_turns_tilts_and_zooms_around_the_middle_of_the_view() {
        for (held, turns, tilts, nearer) in [
            (Key::E, 1.0, 0.0, 0.0),
            (Key::Q, -1.0, 0.0, 0.0),
            (Key::F, 0.0, -1.0, 0.0),
            (Key::Z, 0.0, 0.0, 1.0),
            (Key::X, 0.0, 0.0, -1.0),
        ] {
            let mut rig = flying();
            let before = rig.view.camera;
            let held_place = in_the_middle(&before);
            hold(&mut rig, held);
            let after = rig.view.camera;
            let turned = (after.heading - before.heading + std::f32::consts::PI)
                .rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            let sign = |value: f32| {
                if value.abs() < 0.05 {
                    0.0
                } else {
                    value.signum()
                }
            };
            let zoomed = before.eye.distance(held_place) - after.eye.distance(held_place);
            let done = [turned, after.pitch - before.pitch, zoomed * 0.01].map(sign);
            assert_eq!(done, [turns, tilts, nearer], "{held:?}");
            assert!(in_the_middle(&after).distance(held_place) < 1.0, "{held:?}");
        }
    }

    #[test]
    fn two_fingers_zoom_while_flying() {
        let mut rig = flying();
        let before = rig.view.camera;
        rig.scroll(MouseWheelUnit::Point, vec2(0.0, 60.0));
        let after = rig.view.camera;
        assert!(after.eye.y < 0.8 * before.eye.y, "{}", after.eye);
        assert_eq!(after.heading, before.heading);
    }

    #[test]
    fn a_brush_paints_instead_of_turning_the_view() {
        let mut rig = Rig::new();
        rig.click("Raise");
        assert_eq!(rig.brush.tool, Some(Tool::Raise));
        let camera = rig.view.camera;
        let middle = rig.viewport.center();
        rig.frame(vec![Event::PointerMoved(middle)]);
        let pointer = rig.pointer.unwrap();
        let held = in_the_middle(&camera);
        assert!(!pointer.pressed && pointer.at.unwrap().distance(held) < 0.1);

        let button = |button, pressed| Event::PointerButton {
            pos: middle,
            button,
            pressed,
            modifiers: Modifiers::ALT,
        };
        rig.frame(vec![
            Event::ModifiersChanged(Modifiers::ALT),
            button(PointerButton::Primary, true),
        ]);
        rig.frame(vec![Event::PointerMoved(middle + vec2(80.0, 0.0))]);
        let pointer = rig.pointer.unwrap();
        assert!(pointer.pressed && pointer.reversed);
        assert!(pointer.at.unwrap().distance(held) > 50.0);
        assert_eq!(rig.view.camera, camera, "the view holds still");
        rig.frame(vec![
            button(PointerButton::Primary, false),
            Event::ModifiersChanged(Modifiers::NONE),
        ]);
        assert!(!rig.pointer.unwrap().pressed);

        // The other button still turns the view.
        rig.frame(vec![button(PointerButton::Secondary, true)]);
        rig.frame(vec![Event::PointerMoved(middle)]);
        assert!(!rig.pointer.unwrap().pressed);
        rig.frame(vec![button(PointerButton::Secondary, false)]);
        assert_ne!(rig.view.camera, camera);

        let escape = Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        rig.frame(vec![escape]);
        assert_eq!(rig.brush.tool, None);
        rig.frame(vec![]);
        assert!(rig.pointer.is_none());
    }

    #[test]
    fn a_painted_rule_puts_the_brush_in_hand() {
        let mut rig = Rig::with(Scene::valley());
        rig.click("Summit");
        rig.frame(vec![]);
        rig.click("Add rule");
        rig.frame(vec![]);
        rig.click("Painted");
        let Some(Command::SetLayer(layer)) = rig.commands.pop() else {
            panic!("the menu asked for nothing");
        };
        assert_eq!(layer.mask.len(), 1);
        assert_eq!(rig.brush.tool, Some(Tool::Mask));
    }

    #[test]
    fn handles_move_lift_turn_and_resize_an_object() {
        let id = Id(7);
        let mut scene = Scene::default();
        scene.objects.push(Object {
            id,
            name: "Gate".into(),
            asset: "boulder".into(),
            form: 0,
            place: glam::Vec2::ZERO,
            above: 0.0,
            turn: Vec3::ZERO,
            scale: 1.0,
        });
        let mut rig = Rig::with(scene);
        rig.selected = Some(id);
        rig.frame(vec![]);
        let camera = rig.view.camera;
        let lens = handles::Lens {
            camera: &camera,
            rect: rig.viewport,
        };
        let metres = lens.metres(Vec3::ZERO);
        let centre = lens.on_screen(Vec3::ZERO).unwrap();
        let tip = lens.on_screen(Vec3::Y * handles::ARROW * metres).unwrap();
        let north = lens.on_screen(-Vec3::Z * handles::RING * metres).unwrap();
        let east = lens.on_screen(Vec3::X * handles::RING * metres).unwrap();
        let square = centre + vec2(handles::SQUARE, 0.0);
        let mut drag = |from: Pos2, by: Vec2| {
            rig.drag(from, by);
            let commands: Vec<Command> = rig.commands.drain(..).collect();
            let [Command::SetObject(object)] = &commands[..] else {
                panic!("one change expected, not {commands:?}");
            };
            assert_eq!(rig.view.camera, camera, "a handle leaves the view alone");
            object.clone()
        };
        let moved = drag(centre, east - centre);
        assert!(moved.place.x > 40.0 * metres, "{}", moved.place);
        assert!(moved.place.y.abs() < 0.1 * moved.place.x);
        let lifted = drag(tip, vec2(0.0, -30.0));
        assert!((lifted.above - 30.0 * metres).abs() < metres);
        let turned = drag(north, east - north);
        assert!((turned.turn.y - 90.0).abs() < 2.0, "{}", turned.turn);
        let larger = drag(square, vec2(handles::SQUARE, 0.0));
        assert!((larger.scale - 2.0).abs() < 0.02, "{}", larger.scale);
        // Beside the handles a drag still turns the view.
        rig.drag(centre + vec2(-200.0, 120.0), vec2(50.0, 0.0));
        assert!(rig.commands.is_empty() && rig.view.camera != camera);
    }

    #[test]
    fn plants_are_added_from_the_menu_and_assets_taken_from_the_shelf() {
        let mut rig = Rig::new();
        rig.click("Coconut palm");
        assert_eq!(rig.brush.tool, Some(Tool::Place));
        assert_eq!(rig.brush.asset, "coconut_palm");
        rig.click("Rocks");
        rig.click("Boulder");
        assert_eq!(rig.brush.asset, "boulder");
        rig.click("Boulder");
        assert_eq!(rig.brush.tool, None, "a second click puts it away");
        rig.click("Import model…");
        assert!(matches!(
            rig.actions[..],
            [Action::File(FileAction::ImportModel)]
        ));
        assert!(rig.commands.is_empty());
    }

    #[test]
    fn the_sun_slider_asks_for_a_command() {
        let mut rig = Rig::new();
        let slider = rig.all(Role::Slider)[0];
        rig.drag(slider.left_center() + vec2(4.0, 0.0), vec2(30.0, 0.0));
        // The scene is only read here, so it can't have changed yet.
        assert_eq!(rig.scene, Scene::default());
        let Some(Command::SetSun(Sun { azimuth, elevation })) = rig.commands.last() else {
            panic!("the slider asked for nothing");
        };
        assert!((1.0..359.0).contains(azimuth) && *azimuth != rig.scene.sun.azimuth);
        assert_eq!(*elevation, rig.scene.sun.elevation);
    }

    /// The valley without its erosion: four layers are enough to move rows about.
    fn four_layers() -> Scene {
        let mut scene = Scene::valley();
        scene
            .layers
            .retain(|layer| !matches!(layer.kind, LayerKind::Erosion(_)));
        scene
    }

    #[test]
    fn a_layer_is_selected_by_its_row_and_hidden_by_its_eye() {
        let mut rig = Rig::with(four_layers());
        rig.click("Summit");
        let summit = rig.scene.layer(rig.selected.unwrap()).unwrap().clone();
        assert_eq!(summit.name, "Summit");
        assert!(rig.commands.is_empty(), "selecting changes nothing");

        let row = rig.all(Role::ListItem)[0];
        rig.drag(row.left_center() + vec2(14.0, 0.0), Vec2::ZERO);
        let Some(Command::SetLayer(hidden)) = rig.commands.pop() else {
            panic!("the eye asked for nothing");
        };
        assert_eq!((hidden.name.as_str(), hidden.visible), ("Foothills", false));
        assert_eq!(rig.selected, Some(summit.id), "the selection stays");
    }

    #[test]
    fn rows_can_be_dragged_into_another_order() {
        let mut rig = Rig::with(four_layers());
        let mut move_row = |row: usize, down: f32| {
            let grip = rig.all(Role::ListItem)[row].center();
            rig.drag(grip, vec2(0.0, down * 28.0));
            rig.names_after_commands()
        };
        assert_eq!(move_row(0, 0.2), ["Foothills", "Valley", "Summit", "Range"]);
        assert_eq!(move_row(0, 1.2), ["Valley", "Foothills", "Summit", "Range"]);
        assert_eq!(move_row(0, 9.0), ["Valley", "Summit", "Range", "Foothills"]);
        assert_eq!(
            move_row(3, -9.0),
            ["Range", "Foothills", "Valley", "Summit"]
        );
        assert_eq!(
            move_row(2, -1.2),
            ["Foothills", "Summit", "Valley", "Range"]
        );
    }

    #[test]
    fn the_menu_adds_a_layer_above_the_selected_one() {
        let mut rig = Rig::with(four_layers());
        rig.click("Summit");
        rig.click("Add");
        rig.frame(vec![]);
        rig.click("Crater");
        let names = rig.names_after_commands();
        assert_eq!(names, ["Foothills", "Valley", "Crater", "Summit", "Range"]);
    }

    #[test]
    fn the_sea_can_be_added_and_taken_away() {
        let mut rig = Rig::new();
        let tick = rig.all(Role::CheckBox)[0].center();
        rig.drag(tick, Vec2::ZERO);
        assert_eq!(rig.commands.pop(), Some(Command::SetSea(Some(0.0))));
        rig.scene.sea = Some(25.0);
        rig.drag(tick, Vec2::ZERO);
        assert_eq!(rig.commands.pop(), Some(Command::SetSea(None)));
    }

    #[test]
    fn new_worlds_come_from_the_menu() {
        let mut rig = Rig::new();
        rig.click("File");
        rig.frame(vec![]);
        // A menu within a menu opens by itself.
        rig.frame(vec![Event::PointerMoved(rig.find("New"))]);
        (0..30).for_each(|_| rig.frame(vec![]));
        rig.click("Level ground, 4 km");
        let Some(Action::File(action)) = rig.actions.pop() else {
            panic!("the menu asked for nothing");
        };
        assert_eq!(action, FileAction::New(Box::new(Scene::new(4096.0))));
    }

    #[test]
    fn shortcuts_save_and_open() {
        let mut rig = Rig::new();
        let shifted = Modifiers::COMMAND | Modifiers::SHIFT;
        for (key, modifiers, expected) in [
            (Key::S, Modifiers::COMMAND, FileAction::Save),
            (Key::S, shifted, FileAction::SaveAs),
            (Key::O, Modifiers::COMMAND, FileAction::Open),
        ] {
            rig.frame(vec![
                Event::ModifiersChanged(modifiers),
                Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                },
            ]);
            let asked: Vec<_> = rig.actions.drain(..).collect();
            let [Action::File(action)] = asked.as_slice() else {
                panic!("{expected:?} was not asked for once");
            };
            assert_eq!(*action, expected);
        }
    }

    #[test]
    fn a_setting_changes_only_its_layer() {
        let mut rig = Rig::with(Scene::valley());
        rig.click("Summit");
        rig.frame(vec![]);
        let strength = rig.all(Role::Slider)[0];
        rig.drag(strength.right_center() - vec2(4.0, 0.0), vec2(-40.0, 0.0));
        let Some(Command::SetLayer(layer)) = rig.commands.pop() else {
            panic!("the slider asked for nothing");
        };
        assert!((0.2..0.9).contains(&layer.strength), "{}", layer.strength);
        let before = rig.scene.layer(layer.id).unwrap().clone();
        let strength = before.strength;
        assert_eq!(studio_core::Layer { strength, ..layer }, before);
    }
}
