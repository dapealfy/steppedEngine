//! What grows by rules and what was placed by hand: the lists on the left, the
//! properties of the selected one, and the shelf of assets at the bottom.

use egui::{
    Align, Color32, DragValue, Image, Label, Layout, Margin, RichText, ScrollArea, Sense, Slider,
    Stroke, StrokeKind, TextEdit, Ui, vec2,
};
use studio_core::{BUILT_IN, Command, Group, Object, Planting, Scene, Share, find_built_in};

use super::layers::{list_row, mask, setting_slider};
use super::{
    ACCENT, Action, CONTROL, CONTROL_LIT, QUIET, Workbench, empty, numbers, row, slider, title,
};
use crate::brush::Tool;
use crate::files::FileAction;

/// More objects than this are not listed one by one.
const LISTED: usize = 200;

/// What people call an asset.
pub fn name_of(scene: &Scene, key: &str) -> String {
    let imported = scene.imports.iter().find(|import| import.key == key);
    match (find_built_in(key), imported) {
        (Some(asset), _) => asset.name.into(),
        (None, Some(import)) => import.name.clone(),
        (None, None) => key.into(),
    }
}

fn group_of(key: &str) -> Group {
    find_built_in(key).map_or(Group::Imported, |asset| asset.group)
}

/// Every asset of a group, with its key and its name.
fn assets(scene: &Scene, group: Group) -> Vec<(String, String)> {
    let built_in = BUILT_IN.iter().filter(|asset| asset.group == group);
    let built_in = built_in.map(|asset| (asset.key.into(), asset.name.into()));
    let imported = scene.imports.iter().filter(|_| group == Group::Imported);
    let imported = imported.map(|import| (import.key.clone(), import.name.clone()));
    built_in.chain(imported).collect()
}

/// A menu with all assets. Returns the one that was chosen.
fn asset_menu(ui: &mut Ui, scene: &Scene) -> Option<(String, String)> {
    let mut chosen = None;
    for group in Group::ALL {
        let assets = assets(scene, group);
        if assets.is_empty() {
            continue;
        }
        ui.menu_button(group.label(), |ui| {
            for (key, name) in assets {
                if ui.button(&name).clicked() {
                    chosen = Some((key, name));
                    ui.close();
                }
            }
        });
    }
    chosen
}

pub fn list(ui: &mut Ui, bench: &mut Workbench<'_>) {
    ui.horizontal(|ui| {
        title(ui, "Plants and rocks");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let room = bench.scene.plantings.len() < Scene::MAX_PLANTINGS;
            ui.add_enabled_ui(room, |ui| {
                ui.menu_button("Add", |ui| {
                    if let Some((key, name)) = asset_menu(ui, bench.scene) {
                        let seed = bench.scene.plantings.len() as u32 + 1;
                        let planting = Planting {
                            seed,
                            ..Planting::new(&key, &name)
                        };
                        bench.commands.push(Command::AddPlanting(planting));
                    }
                });
            });
        });
    });
    if bench.scene.plantings.is_empty() {
        empty(ui, "Nothing grows yet.");
    }
    ui.spacing_mut().item_spacing.y = 2.0;
    for planting in &bench.scene.plantings {
        let groups = planting.mix.iter().map(|it| group_of(&it.asset).label());
        let note = groups.reduce(|a, b| if a == b { a } else { "Mixed" });
        let selected = *bench.selected == Some(planting.id);
        let note = note.unwrap_or_default();
        let response = list_row(ui, &planting.name, note, Some(planting.visible), selected);
        if !response.clicked() {
            continue;
        }
        let at = response.interact_pointer_pos();
        if at.is_some_and(|at| at.x < response.rect.left() + 28.0) {
            bench.commands.push(Command::SetPlanting(Planting {
                visible: !planting.visible,
                ..planting.clone()
            }));
        } else {
            *bench.selected = Some(planting.id);
        }
    }
    if bench.scene.objects.is_empty() {
        return;
    }
    ui.add_space(14.0);
    title(ui, "Objects");
    for object in bench.scene.objects.iter().rev().take(LISTED) {
        let name = name_of(bench.scene, &object.asset);
        // The asset is only worth showing when the name doesn't say it.
        let note = if object.name == name { "" } else { &name };
        let selected = *bench.selected == Some(object.id);
        if list_row(ui, &object.name, note, None, selected).clicked() {
            *bench.selected = Some(object.id);
        }
    }
    let more = bench.scene.objects.len().saturating_sub(LISTED);
    if more > 0 {
        empty(ui, &format!("And {more} more. Click them in the view."));
    }
}

/// Everything that can be changed about the selected planting or object.
pub fn properties(ui: &mut Ui, bench: &mut Workbench<'_>) {
    let Some(id) = *bench.selected else { return };
    if let Some(planting) = bench.scene.planting(id) {
        planting_properties(ui, bench, planting.clone());
    } else if let Some(object) = bench.scene.object(id) {
        object_properties(ui, bench, object.clone());
    }
}

fn name_field(ui: &mut Ui, name: &mut String) {
    ui.add(
        TextEdit::singleline(name)
            .desired_width(f32::INFINITY)
            .char_limit(60)
            .margin(Margin::symmetric(6, 4)),
    );
    ui.add_space(4.0);
}

fn planting_properties(ui: &mut Ui, bench: &mut Workbench<'_>, before: Planting) {
    let mut changed = before.clone();
    name_field(ui, &mut changed.name);
    for setting in changed.settings() {
        setting_slider(ui, setting);
    }
    row(ui, "Seed", |ui| {
        ui.add(DragValue::new(&mut changed.seed).speed(0.1))
            .on_hover_text("Another number puts everything in other places");
    });

    ui.add_space(10.0);
    ui.horizontal(|ui| {
        title(ui, "What grows");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let room = changed.mix.len() < Planting::MAX_MIX;
            ui.add_enabled_ui(room, |ui| {
                ui.menu_button("Add", |ui| {
                    if let Some((asset, _)) = asset_menu(ui, bench.scene) {
                        changed.mix.push(Share { asset, share: 0.2 });
                    }
                });
            });
        });
    });
    let whole: f32 = changed.mix.iter().map(|it| it.share).sum();
    let several = changed.mix.len() > 1;
    let mut removed = None;
    for (index, part) in changed.mix.iter_mut().enumerate() {
        ui.push_id(index, |ui| {
            ui.horizontal(|ui| {
                let name = name_of(bench.scene, &part.asset);
                ui.add(Label::new(RichText::new(name).color(super::TEXT)).truncate());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if several && ui.button("Remove").clicked() {
                        removed = Some(index);
                    }
                    let mut percent = part.share / whole.max(1e-6) * 100.0;
                    let field = DragValue::new(&mut percent).range(0.0..=100.0).suffix("%");
                    let field = ui.add_enabled(several, field.fixed_decimals(0));
                    if field.on_hover_text("How much of all there is").changed() {
                        part.share = percent / 100.0 * whole;
                    }
                });
            });
        });
    }
    if let Some(index) = removed {
        changed.mix.remove(index);
    }

    ui.add_space(10.0);
    let rules = changed.mask.len();
    mask(
        ui,
        "Mask",
        &studio_core::MaskBy::FOR_PLANTS,
        &mut changed.mask,
        &mut bench.brush.tool,
    );
    if changed.mask.len() > rules && changed.mask[rules].by == studio_core::MaskBy::Painted {
        // Nothing is painted yet, so that comes next.
        bench.brush.tool = Some(Tool::Mask);
    }
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if ui.button("Duplicate").clicked() {
            bench.commands.push(Command::AddPlanting(before.clone()));
        }
        if ui.button("Delete").clicked() {
            bench.commands.push(Command::RemovePlanting(before.id));
        }
    });
    if changed != before && changed.mix.iter().any(|it| it.share > 0.0) {
        bench.commands.push(Command::SetPlanting(changed));
    }
    ui.add_space(16.0);
}

fn object_properties(ui: &mut Ui, bench: &mut Workbench<'_>, before: Object) {
    let mut changed = before.clone();
    name_field(ui, &mut changed.name);
    empty(ui, &name_of(bench.scene, &before.asset));
    row(ui, "Place", |ui| {
        let place = &mut changed.place;
        numbers(ui, [(&mut place.x, "East"), (&mut place.y, "South")]);
    });
    let metres = |value, limits| Slider::new(value, limits).fixed_decimals(1).suffix(" m");
    slider(ui, "Above", metres(&mut changed.above, -20.0..=50.0))
        .on_hover_text("Metres above the ground. It moves with the ground.");
    for (label, angle, help) in [
        ("Turn", 1, "Clockwise, seen from above"),
        ("Nod", 0, "Over to the south"),
        ("Roll", 2, "Over to the east"),
    ] {
        let mut degrees = changed.turn[angle];
        let angles = Slider::new(&mut degrees, -180.0..=180.0);
        slider(ui, label, angles.fixed_decimals(0).suffix("°")).on_hover_text(help);
        changed.turn[angle] = degrees;
    }
    let size = Slider::new(&mut changed.scale, 0.1..=10.0).logarithmic(true);
    slider(ui, "Size", size.fixed_decimals(2).suffix("×"));
    let forms = bench.forms(&before.asset);
    if forms > 1 {
        row(ui, "Form", |ui| {
            let mut form = changed.form % forms + 1;
            if ui.add(DragValue::new(&mut form).range(1..=forms)).changed() {
                changed.form = form - 1;
            }
            empty(ui, &format!("of {forms}"));
        });
    }
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if ui.button("Duplicate").clicked() {
            let place = before.place + glam::vec2(3.0, 3.0);
            let copy = Object {
                place,
                ..before.clone()
            };
            bench.commands.push(Command::AddObject(copy));
        }
        if ui.button("Delete").clicked() {
            bench.commands.push(Command::RemoveObject(before.id));
        }
    });
    if changed != before {
        bench.commands.push(Command::SetObject(changed));
    }
    ui.add_space(16.0);
}

/// Pictures of everything that can be placed.
pub fn shelf(ui: &mut Ui, bench: &mut Workbench<'_>) {
    // In a small window the row scrolls, or it would push the panel wider.
    let top = ScrollArea::horizontal().id_salt("groups");
    top.auto_shrink([false, true]).show(ui, |ui| {
        ui.horizontal(|ui| {
            title(ui, "Assets");
            ui.add_space(8.0);
            for group in Group::ALL {
                ui.selectable_value(&mut bench.brush.shelf, group, group.label());
            }
            ui.add_space(8.0);
            let import = ui.button("Import model…");
            if import.on_hover_text("glTF, GLB or OBJ").clicked() {
                bench.actions.push(Action::File(FileAction::ImportModel));
            }
        });
    });
    let group = bench.brush.shelf;
    let assets = assets(bench.scene, group);
    if assets.is_empty() {
        empty(ui, "Nothing imported yet.");
        return;
    }
    ScrollArea::horizontal().auto_shrink(false).show(ui, |ui| {
        ui.horizontal(|ui| {
            for (key, name) in assets {
                card(ui, bench, &key, &name);
            }
        });
    });
}

fn card(ui: &mut Ui, bench: &mut Workbench<'_>, key: &str, name: &str) {
    const CARD: egui::Vec2 = vec2(92.0, 92.0);
    let held = bench.brush.tool == Some(Tool::Place) && bench.brush.asset == key;
    let (rect, response) = ui.allocate_exact_size(CARD, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::accesskit::Role::ListItem, true, held, name)
    });
    let painter = ui.painter_at(rect);
    let fill = if response.hovered() {
        CONTROL_LIT
    } else {
        CONTROL
    };
    painter.rect_filled(rect, 6.0, fill);
    let picture = egui::Rect::from_min_size(rect.min + vec2(11.0, 2.0), vec2(70.0, 70.0));
    if let Some(texture) = bench.pictures.get(key) {
        Image::new(texture).paint_at(ui, picture);
    }
    ui.painter_at(rect).text(
        rect.center_bottom() - vec2(0.0, 9.0),
        egui::Align2::CENTER_CENTER,
        name,
        egui::FontId::proportional(11.0),
        if held { Color32::WHITE } else { QUIET },
    );
    if held {
        let stroke = Stroke::new(2.0, ACCENT);
        painter.rect_stroke(rect, 6.0, stroke, StrokeKind::Inside);
    }
    let response = response.on_hover_text("Click, then click in the view to place it");
    if response.clicked() {
        bench.brush.asset = key.into();
        bench.brush.tool = (!held).then_some(Tool::Place);
    }
    response.context_menu(|ui| {
        if ui.button("Grow by rules").clicked() {
            let planting = Planting::new(key, name);
            bench.commands.push(Command::AddPlanting(planting));
            ui.close();
        }
        let import = bench.scene.imports.iter().find(|import| import.key == key);
        if let Some(import) = import
            && ui.button("Remove from project").clicked()
        {
            bench.commands.push(Command::RemoveImport(import.id));
            ui.close();
        }
    });
}
