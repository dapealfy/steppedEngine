//! The list of lakes on the left, and the properties of the selected one.

use egui::{Align, Layout, Margin, Slider, TextEdit, Ui};
use studio_core::Command;

use super::layers::list_row;
use super::{Workbench, empty, numbers, row, slider, title};
use crate::brush::Tool;

pub fn list(ui: &mut Ui, bench: &mut Workbench<'_>) {
    let tool = &mut bench.brush.tool;
    ui.horizontal(|ui| {
        title(ui, "Lakes");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let held = *tool == Some(Tool::Lake);
            let add = ui
                .selectable_label(held, "Fill")
                .on_hover_text("Click into a hollow of the ground to fill it with water");
            if add.clicked() {
                *tool = (!held).then_some(Tool::Lake);
            }
        });
    });
    if bench.scene.lakes.is_empty() {
        empty(ui, "None yet.");
    }
    ui.spacing_mut().item_spacing.y = 2.0;
    for lake in &bench.scene.lakes {
        let note = match bench.ground.pool(lake.id) {
            Some(pool) => format!("{:.0} m", pool.surface),
            None => "dry".into(),
        };
        let selected = *bench.selected == Some(lake.id);
        let response = list_row(ui, &lake.name, &note, None, selected);
        if response.clicked() {
            *bench.selected = Some(lake.id);
        }
    }
}

/// Everything that can be changed about the selected lake.
pub fn properties(ui: &mut Ui, bench: &mut Workbench<'_>) {
    let Some(lake) = bench.selected.and_then(|id| bench.scene.lake(id)) else {
        return;
    };
    let mut changed = lake.clone();
    ui.add(
        TextEdit::singleline(&mut changed.name)
            .desired_width(f32::INFINITY)
            .char_limit(60)
            .margin(Margin::symmetric(6, 4)),
    );
    ui.add_space(4.0);
    let limits = match bench.ground.pool(lake.id) {
        Some(pool) => {
            let hectares = pool.extent / 10_000.0;
            let decimals = if hectares < 10.0 { 1 } else { 0 };
            empty(
                ui,
                &format!(
                    "{hectares:.decimals$} hectares, up to {:.0} m deep.",
                    pool.depth
                ),
            );
            pool.surface - pool.depth..=pool.brim
        }
        None => {
            empty(ui, "Dry. It needs a hollow in the ground below its level.");
            -100.0..=2000.0
        }
    };
    slider(
        ui,
        "Level",
        Slider::new(&mut changed.level, limits)
            .fixed_decimals(1)
            .suffix(" m"),
    )
    .on_hover_text("Height of the water, up to where it would run over");
    row(ui, "Place", |ui| {
        let place = &mut changed.place;
        numbers(ui, [(&mut place.x, "East"), (&mut place.y, "South")]);
    });
    ui.add_space(10.0);
    if ui.button("Delete").clicked() {
        bench.commands.push(Command::RemoveLake(lake.id));
    } else if changed != *lake {
        bench.commands.push(Command::SetLake(changed));
    }
    ui.add_space(16.0);
}
