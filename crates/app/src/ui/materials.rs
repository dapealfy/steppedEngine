//! The list of materials on the left, and the properties of the selected one.

use egui::{Align, Button, ComboBox, CursorIcon, Layout, Margin, Stroke, TextEdit, Ui};
use studio_core::{Command, Id, Look, MaskBy, Material, Scene};

use super::layers::{eye_area, list_row, mask, setting_slider};
use super::{ACCENT, Workbench, empty, title};
use crate::brush::Tool;

/// The materials with the topmost first, the way they lie on each other.
pub fn list(ui: &mut Ui, bench: &mut Workbench<'_>) {
    let materials = &bench.scene.materials;
    ui.horizontal(|ui| {
        title(ui, "Materials");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let room = materials.len() < Scene::MAX_MATERIALS;
            ui.add_enabled_ui(room, |ui| {
                ui.menu_button("Add", |ui| {
                    for look in Look::ALL {
                        if ui.button(look.label()).clicked() {
                            let mut changed = materials.clone();
                            changed.push(Material::new(look));
                            bench.commands.push(Command::SetMaterials(changed));
                            ui.close();
                        }
                    }
                })
                .response
                .on_disabled_hover_text(format!(
                    "A scene holds {} materials, as many as Unity's terrain draws well",
                    Scene::MAX_MATERIALS
                ));
            });
        });
    });
    if materials.is_empty() {
        empty(ui, "Nothing yet. Add a material to cover the ground.");
        return;
    }
    ui.spacing_mut().item_spacing.y = 2.0;
    let mut rows = Vec::new();
    for (index, material) in materials.iter().enumerate().rev() {
        let look = material.look.label();
        let note = if material.name == look { "" } else { look };
        let selected = *bench.selected == Some(material.id);
        let row = list_row(ui, &material.name, note, Some(material.visible), selected);
        if row.clicked() {
            let on_eye = row
                .interact_pointer_pos()
                .is_some_and(|at| eye_area(row.rect).contains(at));
            if on_eye {
                let mut changed = material.clone();
                changed.visible = !changed.visible;
                bench.commands.push(Command::SetMaterial(changed));
            } else {
                *bench.selected = Some(material.id);
            }
        }
        row.context_menu(|ui| {
            if ui.button("Delete").clicked() {
                let mut changed = materials.clone();
                changed.remove(index);
                bench.commands.push(Command::SetMaterials(changed));
                ui.close();
            }
        });
        rows.push((material.id, row));
    }
    if let Some(order) = reorder(ui, &rows, materials) {
        bench.commands.push(Command::SetMaterials(order));
    }
}

/// Lets a row be dragged to another place, and shows where it would land.
/// Returns the materials in their new order, from the bottom up.
fn reorder(ui: &Ui, rows: &[(Id, egui::Response)], materials: &[Material]) -> Option<Vec<Material>> {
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
    // Rows count from the top, the materials from the bottom.
    let above = if gap > from { gap - 1 } else { gap };
    let mut order = materials.to_vec();
    let index = order.iter().position(|material| material.id == *id)?;
    let moved = order.remove(index);
    order.insert(rows.len() - 1 - above, moved);
    Some(order)
}

/// Everything that can be changed about the selected material.
pub fn properties(ui: &mut Ui, bench: &mut Workbench<'_>) {
    let scene = bench.scene;
    let Some(material) = bench.selected.and_then(|id| scene.material(id)) else {
        return;
    };
    let mut changed = material.clone();
    ui.add(
        TextEdit::singleline(&mut changed.name)
            .desired_width(f32::INFINITY)
            .char_limit(60)
            .margin(Margin::symmetric(6, 4)),
    );
    ui.add_space(4.0);
    ComboBox::from_label("Look")
        .selected_text(changed.look.label())
        .show_ui(ui, |ui| {
            for look in Look::ALL {
                ui.selectable_value(&mut changed.look, look, look.label());
            }
        });
    for setting in changed.settings() {
        setting_slider(ui, setting);
    }
    ui.add_space(8.0);
    let lowest = scene.materials.iter().find(|it| it.visible).map(|it| it.id);
    if lowest == Some(material.id) {
        empty(ui, "The lowest material covers whatever the others leave free.");
    } else {
        mask(ui, "Where it lies", &MaskBy::FOR_MATERIALS, &mut changed.rules, &mut bench.brush.tool);
    }

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        title(ui, "Painted");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let blank = changed.paint.painted().is_none();
            if ui.add_enabled(!blank, Button::new("Clear")).clicked() {
                changed.paint = Default::default();
            }
            let tool = &mut bench.brush.tool;
            let held = *tool == Some(Tool::Mask);
            let paint = ui
                .selectable_label(held, "Paint")
                .on_hover_text("Paint it on top of everything, whatever its rules say. Hold Option to rub paint out.");
            if paint.clicked() {
                *tool = (!held).then_some(Tool::Mask);
            }
        });
    });
    if changed.paint.painted().is_none() {
        empty(ui, "Nothing painted.");
    }
    ui.add_space(10.0);
    if ui.button("Delete").clicked() {
        let mut rest = scene.materials.clone();
        rest.retain(|it| it.id != material.id);
        bench.commands.push(Command::SetMaterials(rest));
        return;
    }
    if changed != *material {
        // Paint that was cleared has to be cleared on purpose, not kept.
        if changed.paint.side() == 0 {
            changed.paint = std::sync::Arc::new(studio_core::Raster::new(scene.resolution() as usize));
        }
        bench.commands.push(Command::SetMaterial(changed));
    }
    ui.add_space(16.0);
}
