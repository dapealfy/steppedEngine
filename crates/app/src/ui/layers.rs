//! The list of layers on the left, and the properties of the selected one.

use egui::{
    Align, Align2, Button, ComboBox, CursorIcon, DragValue, FontId, Frame, Layout, Margin, Pos2,
    Rect, Response, RichText, Sense, Shape, Slider, Stroke, TextEdit, Ui, WidgetInfo, pos2, vec2,
};
use studio_core::{Blend, Command, Id, Layer, LayerKind, MaskBy, MaskRule, Scene, Setting, Unit};

use super::{
    ACCENT, CONTROL, QUIET, TEXT, Workbench, empty, numbers, percent_slider, row, slider, title,
};
use crate::brush::Tool;

const ROW_HEIGHT: f32 = 26.0;

/// The layers with the topmost first, the way they lie on each other.
pub fn list(ui: &mut Ui, bench: &mut Workbench<'_>) {
    ui.horizontal(|ui| {
        title(ui, "Layers");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.menu_button("Add", |ui| add_menu(ui, bench));
        });
    });
    let layers = &bench.scene.layers;
    if layers.is_empty() {
        empty(ui, "Level ground. Add a layer to shape it.");
        return;
    }

    ui.spacing_mut().item_spacing.y = 2.0;
    let mut rows = Vec::new();
    for layer in layers.iter().rev() {
        let kind = layer.kind.label();
        // The kind is only worth showing when the name doesn't say it.
        let note = if layer.name == kind { "" } else { kind };
        let selected = *bench.selected == Some(layer.id);
        let response = list_row(ui, &layer.name, note, Some(layer.visible), selected);
        if let Some(command) = act_on_row(&response, layer, bench.selected) {
            bench.commands.push(command);
        }
        rows.push((layer.id, response));
    }
    if let Some(command) = reorder(ui, &rows) {
        bench.commands.push(command);
    }
}

fn add_menu(ui: &mut Ui, bench: &mut Workbench<'_>) {
    for (index, kind) in LayerKind::examples().into_iter().enumerate() {
        // The island first, then noise, shapes and filters.
        if [1, 3, 8].contains(&index) {
            ui.separator();
        }
        if ui.button(kind.label()).clicked() {
            let mut layer = Layer::new(kind);
            // Two layers of one kind should not repeat each other.
            layer.seed = bench.scene.layers.len() as u32 + 1;
            let above = bench.selected.and_then(|id| position(bench.scene, id));
            bench.commands.push(Command::AddLayer {
                layer,
                position: above.map(|index| index + 1),
            });
            ui.close();
        }
    }
}

fn position(scene: &Scene, id: Id) -> Option<usize> {
    scene.layers.iter().position(|layer| layer.id == id)
}

/// A row with a name, and a quiet note on the right. `visible` gives it an eye.
pub fn list_row(
    ui: &mut Ui,
    name: &str,
    note: &str,
    visible: Option<bool>,
    selected: bool,
) -> Response {
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    response.widget_info(|| {
        WidgetInfo::selected(egui::accesskit::Role::ListItem, true, selected, name)
    });
    let painter = ui.painter_at(rect);
    let fill = if selected {
        Some(ACCENT)
    } else {
        response.hovered().then_some(CONTROL)
    };
    if let Some(fill) = fill {
        painter.rect_filled(rect, 5.0, fill);
    }
    let ink = match (selected, visible) {
        (true, _) => egui::Color32::WHITE,
        (false, Some(false)) => QUIET,
        (false, _) => TEXT,
    };
    let left = match visible {
        Some(visible) => {
            eye(&painter, eye_area(rect).center(), visible, ink);
            eye_area(rect).right()
        }
        None => rect.left() + 8.0,
    };
    let note = painter.text(
        rect.right_center() - vec2(8.0, 0.0),
        Align2::RIGHT_CENTER,
        note,
        FontId::proportional(11.0),
        if selected { ink } else { QUIET },
    );
    let name_area = Rect::from_min_max(pos2(left, rect.top()), pos2(note.left(), rect.bottom()));
    painter.with_clip_rect(name_area).text(
        name_area.left_center(),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(13.0),
        ink,
    );
    response
}

pub fn eye_area(row: Rect) -> Rect {
    Rect::from_min_size(row.min, vec2(28.0, row.height()))
}

/// An open eye for visible layers, a crossed-out one for hidden ones.
fn eye(painter: &egui::Painter, centre: Pos2, open: bool, ink: egui::Color32) {
    let stroke = Stroke::new(1.2, ink);
    painter.add(Shape::ellipse_stroke(centre, vec2(6.0, 3.8), stroke));
    if open {
        painter.circle_filled(centre, 1.9, ink);
    } else {
        painter.line_segment([centre + vec2(-5.0, 4.5), centre + vec2(5.0, -4.5)], stroke);
    }
}

fn act_on_row(row: &Response, layer: &Layer, selected: &mut Option<Id>) -> Option<Command> {
    let mut command = None;
    if row.clicked() {
        let on_eye = row
            .interact_pointer_pos()
            .is_some_and(|at| eye_area(row.rect).contains(at));
        if on_eye {
            let mut layer = layer.clone();
            layer.visible = !layer.visible;
            command = Some(Command::SetLayer(layer));
        } else {
            *selected = Some(layer.id);
        }
    }
    row.context_menu(|ui| {
        if let Some(chosen) = manage_buttons(ui, layer) {
            command = Some(chosen);
            ui.close();
        }
    });
    command
}

fn manage_buttons(ui: &mut Ui, layer: &Layer) -> Option<Command> {
    if ui.button("Duplicate").clicked() {
        return Some(Command::AddLayer {
            layer: layer.clone(),
            position: None,
        });
    }
    ui.button("Delete")
        .clicked()
        .then_some(Command::RemoveLayer(layer.id))
}

/// Lets a row be dragged to another place, and shows where it would land.
fn reorder(ui: &Ui, rows: &[(Id, Response)]) -> Option<Command> {
    let (from, (id, row)) = rows
        .iter()
        .enumerate()
        .find(|(_, (_, row))| row.dragged() || row.drag_stopped())?;
    let pointer = ui.input(|input| input.pointer.latest_pos())?;
    let gap = rows
        .iter()
        .filter(|(_, row)| pointer.y > row.rect.center().y)
        .count();
    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    let y = match rows.get(gap) {
        Some((_, below)) => below.rect.top() - 1.0,
        None => rows[rows.len() - 1].1.rect.bottom() + 1.0,
    };
    ui.painter()
        .hline(row.rect.x_range(), y, Stroke::new(2.0, ACCENT));
    if !row.drag_stopped() || gap == from || gap == from + 1 {
        return None;
    }
    // Rows count from the top, positions from the bottom, and the layer itself
    // is taken out before it is put back.
    let above = if gap > from { gap - 1 } else { gap };
    Some(Command::MoveLayer {
        id: *id,
        position: rows.len() - 1 - above,
    })
}

/// Everything that can be changed about the selected layer.
pub fn properties(ui: &mut Ui, bench: &mut Workbench<'_>) {
    let Some(layer) = bench.selected.and_then(|id| bench.scene.layer(id)) else {
        return;
    };
    let mut changed = layer.clone();
    ui.add(
        TextEdit::singleline(&mut changed.name)
            .desired_width(f32::INFINITY)
            .char_limit(60)
            .margin(Margin::symmetric(6, 4)),
    );
    ui.add_space(4.0);

    percent_slider(ui, "Strength", &mut changed.strength, 0.0..=1.0)
        .on_hover_text("How much of this layer is used");
    if changed.kind.blends() {
        row(ui, "Blend", |ui| {
            ComboBox::from_id_salt("blend")
                .selected_text(changed.blend.label())
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for blend in Blend::ALL {
                        ui.selectable_value(&mut changed.blend, blend, blend.label())
                            .on_hover_text(match blend {
                                Blend::Add => "Adds its height to the ground below",
                                Blend::Highest => {
                                    "Pulls the ground up to its own height, never down"
                                }
                                Blend::Lowest => {
                                    "Pulls the ground down to its own height, never up"
                                }
                                Blend::Level => "Pulls the ground to its own height",
                            });
                    }
                });
        });
    }
    let noisy = changed.mask.iter().any(|rule| rule.by == MaskBy::Noise);
    if changed.kind.is_random() || noisy {
        row(ui, "Seed", |ui| {
            ui.add(DragValue::new(&mut changed.seed).speed(0.1));
            if ui
                .button("New")
                .on_hover_text("Try another random form")
                .clicked()
            {
                // Any odd multiplier visits every number before repeating one.
                changed.seed = changed
                    .seed
                    .wrapping_mul(1_664_525)
                    .wrapping_add(1_013_904_223);
                changed.seed %= 100_000;
            }
        });
    }
    for (name, point) in changed.kind.points() {
        row(ui, name, |ui| {
            numbers(ui, [(&mut point.x, "East"), (&mut point.y, "South")]);
        });
    }
    for setting in changed.kind.settings() {
        setting_slider(ui, setting);
    }

    ui.add_space(10.0);
    let before = changed.mask.len();
    mask(
        ui,
        "Mask",
        &MaskBy::FOR_LAYERS,
        &mut changed.mask,
        &mut bench.brush.tool,
    );
    if changed.mask.len() > before && changed.mask[before].by == MaskBy::Painted {
        // Nothing is painted yet, so that comes next.
        bench.brush.tool = Some(Tool::Mask);
    }

    ui.add_space(10.0);
    ui.horizontal(|ui| bench.commands.extend(manage_buttons(ui, layer)));
    if changed != *layer {
        bench.commands.push(Command::SetLayer(changed));
    }
    ui.add_space(16.0);
}

/// The rules that decide where something applies, of the kinds given.
pub fn mask(
    ui: &mut Ui,
    heading: &str,
    kinds: &[MaskBy],
    rules: &mut Vec<MaskRule>,
    tool: &mut Option<Tool>,
) {
    ui.horizontal(|ui| {
        title(ui, heading);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let room = rules.len() < Layer::MAX_RULES;
            ui.add_enabled_ui(room, |ui| {
                ui.menu_button("Add rule", |ui| {
                    let painted = rules.iter().any(|rule| rule.by == MaskBy::Painted);
                    for &by in kinds {
                        // A layer has room for one painting.
                        let free = by != MaskBy::Painted || !painted;
                        if ui.add_enabled(free, Button::new(by.label())).clicked() {
                            rules.push(MaskRule::new(by));
                            ui.close();
                        }
                    }
                });
            });
        });
    });
    if rules.is_empty() {
        empty(ui, "Applies everywhere.");
    }
    let mut removed = None;
    for (index, rule) in rules.iter_mut().enumerate() {
        ui.push_id(index, |ui| {
            Frame::new()
                .stroke(Stroke::new(1.0, CONTROL))
                .corner_radius(5.0)
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(rule.by.label()).color(TEXT));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("Remove").clicked() {
                                removed = Some(index);
                            }
                            ui.toggle_value(&mut rule.invert, "Invert")
                                .on_hover_text("Apply everywhere else instead");
                        });
                    });
                    for setting in rule.settings() {
                        setting_slider(ui, setting);
                    }
                    if rule.by == MaskBy::Painted {
                        ui.horizontal(|ui| {
                            let held = *tool == Some(Tool::Mask);
                            let paint = ui
                                .selectable_label(held, "Paint")
                                .on_hover_text("Paint in the view where the layer applies");
                            if paint.clicked() {
                                *tool = (!held).then_some(Tool::Mask);
                            }
                            let blank = rule.map.painted().is_none();
                            if ui.add_enabled(!blank, Button::new("Clear")).clicked() {
                                rule.map = Default::default();
                            }
                            if blank {
                                empty(ui, "Nothing yet.");
                            }
                        });
                    }
                });
        });
    }
    if let Some(index) = removed
        && rules.remove(index).by == MaskBy::Painted
    {
        tool.take_if(|tool| *tool == Tool::Mask);
    }
}

/// A slider that suits a setting's unit and range.
pub fn setting_slider(ui: &mut Ui, setting: Setting<'_>) {
    let Setting {
        name,
        unit,
        limits,
        value,
        help,
    } = setting;
    let (low, high) = (*limits.start(), *limits.end());
    let response = match unit {
        Unit::Share => percent_slider(ui, name, value, limits),
        Unit::Degrees => slider(
            ui,
            name,
            Slider::new(value, limits).fixed_decimals(0).suffix("°"),
        ),
        Unit::None => slider(ui, name, Slider::new(value, limits).fixed_decimals(2)),
        Unit::PerHectare => {
            let decimals = if *value < 10.0 { 1 } else { 0 };
            let count = Slider::new(value, limits).logarithmic(true);
            slider(ui, name, count.fixed_decimals(decimals).suffix("/ha"))
        }
        Unit::Metres => {
            let decimals = if high > 100.0 && *value >= 10.0 { 0 } else { 1 };
            let metres = Slider::new(value, limits)
                // Where the range spans several sizes, small values need room too.
                .logarithmic(low > 0.0 && high / low >= 50.0)
                .fixed_decimals(decimals)
                .suffix(" m");
            slider(ui, name, metres)
        }
    };
    response.on_hover_text(help);
}
