//! Rivers and waterfalls: their list on the left, and the properties of the
//! selected one.

use egui::{Align, Layout, Margin, TextEdit, Ui};
use studio_core::Command;

use super::layers::{list_row, setting_slider};
use super::{Workbench, empty, title};
use crate::brush::Tool;

pub fn list(ui: &mut Ui, bench: &mut Workbench<'_>) {
    let tool = &mut bench.brush.tool;
    ui.horizontal(|ui| {
        title(ui, "Rivers and waterfalls");
    });
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            for (wanted, label, help) in [
                (
                    Tool::Waterfall,
                    "Waterfall",
                    "Click where its lip should be. It falls downhill, and a river runs on from its pool",
                ),
                (
                    Tool::River,
                    "River",
                    "Click where it rises. It finds its way down to the sea",
                ),
            ] {
                let held = *tool == Some(wanted);
                if ui.selectable_label(held, label).on_hover_text(help).clicked() {
                    *tool = (!held).then_some(wanted);
                }
            }
        });
    });
    let scene = bench.scene;
    if scene.rivers.is_empty() && scene.waterfalls.is_empty() {
        empty(ui, "None yet.");
        return;
    }
    ui.spacing_mut().item_spacing.y = 2.0;
    let rows = scene
        .waterfalls
        .iter()
        .map(|it| (it.id, &it.name, "Waterfall"));
    let rows = rows.chain(scene.rivers.iter().map(|it| (it.id, &it.name, "River")));
    for (id, name, note) in rows {
        let selected = *bench.selected == Some(id);
        if list_row(ui, name, note, None, selected).clicked() {
            *bench.selected = Some(id);
        }
    }
}

/// Everything that can be changed about the selected river or waterfall.
pub fn properties(ui: &mut Ui, bench: &mut Workbench<'_>) {
    let Some(id) = *bench.selected else { return };
    let name_field = |ui: &mut Ui, name: &mut String| {
        ui.add(
            TextEdit::singleline(name)
                .desired_width(f32::INFINITY)
                .char_limit(60)
                .margin(Margin::symmetric(6, 4)),
        );
        ui.add_space(4.0);
    };
    if let Some(river) = bench.scene.river(id) {
        let mut changed = river.clone();
        name_field(ui, &mut changed.name);
        let course = river.course();
        let (first, last) = (
            river.points[0].height,
            river.points[river.points.len() - 1].height,
        );
        empty(
            ui,
            &format!(
                "{:.2} km, falling from {first:.0} m to {last:.0} m.",
                course.length / 1000.0
            ),
        );
        for setting in changed.settings() {
            setting_slider(ui, setting);
        }
        ui.add_space(10.0);
        if ui.button("Delete").clicked() {
            bench.commands.push(Command::RemoveRiver(id));
        } else if changed != *river {
            bench.commands.push(Command::SetRiver(changed));
        }
        ui.add_space(16.0);
    } else if let Some(fall) = bench.scene.waterfall(id) {
        let mut changed = fall.clone();
        name_field(ui, &mut changed.name);
        for setting in changed.settings() {
            setting_slider(ui, setting);
        }
        ui.add_space(10.0);
        if ui.button("Delete").clicked() {
            bench.commands.push(Command::RemoveWaterfall(id));
        } else if changed != *fall {
            bench.commands.push(Command::SetWaterfall(changed));
        }
        ui.add_space(16.0);
    }
}
