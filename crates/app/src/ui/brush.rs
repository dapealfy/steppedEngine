//! The brush's tools and settings.

use egui::{ComboBox, CursorIcon, Key, PointerButton, Response, Slider, Ui};
use studio_core::{Scene, Stamp};

use super::{Workbench, divider, empty, percent_slider, row, slider, title};
use crate::brush::{Brush, Pointer, Tool};

/// Buttons to take up a brush or put it away.
pub fn tools(ui: &mut Ui, brush: &mut Brush) {
    for tool in Tool::SCULPTING {
        let held = brush.tool == Some(tool);
        let button = ui
            .selectable_label(held, tool.label())
            .on_hover_text(match tool {
                Tool::Raise => "Lift the ground. Hold Option to lower it.",
                Tool::Lower => "Lower the ground. Hold Option to lift it.",
                Tool::Smooth => "Even out bumps",
                Tool::Flatten => "Make the ground as high as where you begin",
                Tool::Stamp => "Press a peak, a crater or another shape into the ground",
                _ => "",
            });
        if button.clicked() {
            brush.tool = (!held).then_some(tool);
        }
    }
    divider(ui);
}

pub fn shortcuts(ui: &Ui, brush: &mut Brush) {
    if brush.tool.is_none() || ui.ctx().egui_wants_keyboard_input() {
        return;
    }
    ui.input(|input| {
        // A road that is being laid ends first, and then the tool is put away.
        let laying = brush.laying.is_some();
        if input.key_pressed(Key::Enter) || (laying && input.key_pressed(Key::Escape)) {
            brush.laying = None;
        } else if input.key_pressed(Key::Escape) {
            brush.tool = None;
        }
        for (key, factor) in [(Key::OpenBracket, 1.0 / 1.2), (Key::CloseBracket, 1.2)] {
            if input.key_pressed(key) {
                brush.resize(factor);
            }
        }
    });
}

pub fn properties(ui: &mut Ui, brush: &mut Brush, scene: &Scene) {
    let Some(tool) = brush.tool else {
        return;
    };
    if tool == Tool::Place {
        title(ui, "Place");
        let name = super::plants::name_of(scene, &brush.asset);
        empty(
            ui,
            &format!("{name}: click in the view, as often as you like. Esc stops."),
        );
        ui.add_space(14.0);
        return;
    }
    if tool == Tool::Road {
        title(ui, "Road");
        row(ui, "Kind", |ui| {
            ComboBox::from_id_salt("kind of new road")
                .selected_text(brush.road.label())
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for kind in studio_core::RoadKind::ALL {
                        ui.selectable_value(&mut brush.road, kind, kind.label());
                    }
                });
        });
        ui.checkbox(&mut brush.finding, "Find a way over the land")
            .on_hover_text("Otherwise it runs straight from click to click, in a smooth curve");
        empty(
            ui,
            match brush.laying {
                None => "Click where it begins. A click on another road joins it.",
                Some(_) => "Click where it goes next. Enter or Esc ends it.",
            },
        );
        ui.add_space(14.0);
        return;
    }
    if tool == Tool::Town {
        title(ui, "Town");
        empty(
            ui,
            "Click into the middle of some streets. Houses, shops and a temple will line them, and narrow paths lead to more homes behind.",
        );
        ui.add_space(14.0);
        return;
    }
    if tool == Tool::Building {
        title(ui, "Building");
        row(ui, "Kind", |ui| {
            super::towns::kinds(ui, "kind of new building", &mut brush.building);
        });
        empty(
            ui,
            "Click where it should stand, as often as you like. It faces the closest road. Esc stops.",
        );
        ui.add_space(14.0);
        return;
    }
    if matches!(tool, Tool::River | Tool::Waterfall) {
        title(ui, tool.label());
        empty(
            ui,
            if tool == Tool::River {
                "Click where it rises. It finds its way down to the sea, a lake or another river."
            } else {
                "Click where its lip should be, on the edge of a slope. It falls downhill."
            },
        );
        ui.add_space(14.0);
        return;
    }
    if tool == Tool::Lake {
        title(ui, "Lake");
        empty(
            ui,
            "Click into a hollow. It fills up to just below its rim.",
        );
        ui.add_space(14.0);
        return;
    }
    title(ui, "Brush");
    slider(
        ui,
        "Radius",
        Slider::new(&mut brush.radius, Brush::SMALLEST..=Brush::LARGEST)
            .logarithmic(true)
            .fixed_decimals(0)
            .suffix(" m"),
    )
    .on_hover_text("From the middle to the rim. The keys [ and ] change it too.");
    if tool == Tool::Stamp {
        row(ui, "Shape", |ui| {
            ComboBox::from_id_salt("stamp")
                .selected_text(brush.stamp.label())
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for stamp in Stamp::ALL {
                        ui.selectable_value(&mut brush.stamp, stamp, stamp.label());
                    }
                });
        });
        slider(
            ui,
            "Height",
            Slider::new(&mut brush.height, 1.0..=1500.0)
                .logarithmic(true)
                .fixed_decimals(0)
                .suffix(" m"),
        );
        slider(
            ui,
            "Turn",
            Slider::new(&mut brush.turn, 0.0..=360.0)
                .fixed_decimals(0)
                .suffix("°"),
        )
        .on_hover_text("Clockwise, seen from above");
    } else {
        percent_slider(ui, "Strength", &mut brush.strength, 0.01..=1.0)
            .on_hover_text("How fast it works");
    }
    percent_slider(ui, "Softness", &mut brush.softness, 0.0..=1.0)
        .on_hover_text("How much of the radius it takes to fade out");
    empty(
        ui,
        match tool {
            Tool::Raise | Tool::Lower => "Hold Option to do the opposite, Shift to smooth.",
            Tool::Smooth => "Press longer to smooth more.",
            Tool::Flatten => "Hold Shift to smooth.",
            Tool::Stamp => "Press, and drag it into place. Hold Option to press it in upside down.",
            _ => "Paints where it applies. Hold Option to erase.",
        },
    );
    ui.add_space(14.0);
}

/// Where the brush points in the viewport, if there is one in hand.
pub fn point(ui: &Ui, viewport: &Response, bench: &Workbench<'_>) -> Option<Pointer> {
    bench.brush.tool?;
    let pressed = viewport.dragged_by(PointerButton::Primary);
    let at = if pressed {
        ui.input(|input| input.pointer.latest_pos())
    } else {
        viewport.hover_pos()
    };
    let at = at?;
    ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    let place = bench
        .view
        .place_under(at, viewport.rect, bench.ground.heights(), bench.scene.sea);
    let modifiers = ui.input(|input| input.modifiers);
    Some(Pointer {
        at: place.filter(|_| viewport.rect.contains(at)),
        pressed,
        reversed: modifiers.alt,
        smoothing: modifiers.shift,
    })
}
