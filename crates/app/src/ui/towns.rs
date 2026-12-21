//! Towns and single buildings: their list on the left, the properties of the
//! selected one, and handles in the view that move, widen and turn it.

use egui::{
    Align, ComboBox, CursorIcon, Layout, Margin, PointerButton, Pos2, Response, Shape, Stroke,
    TextEdit, Ui, Color32,
};
use glam::{Vec2, vec2, vec3};
use studio_core::{BuildingKind, Command};

use super::handles::Lens;
use super::layers::{list_row, setting_slider};
use super::{Workbench, empty, numbers, row, title};
use crate::brush::Tool;

pub fn list(ui: &mut Ui, bench: &mut Workbench<'_>) {
    let tool = &mut bench.brush.tool;
    ui.horizontal(|ui| {
        title(ui, "Towns");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            for (wanted, label, help) in [
                (
                    Tool::Building,
                    "Building",
                    "Click where a single building should stand. It faces the closest road",
                ),
                (
                    Tool::Town,
                    "Town",
                    "Click into the middle of some streets. Houses will line them, with poles and cables",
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
    if scene.towns.is_empty() && scene.buildings.is_empty() {
        empty(ui, "None yet.");
        return;
    }
    ui.spacing_mut().item_spacing.y = 2.0;
    for town in &scene.towns {
        let selected = *bench.selected == Some(town.id);
        let note = match bench.houses.get(&town.id) {
            Some(count) => count.to_string(),
            None => String::new(),
        };
        let response = list_row(ui, &town.name, &note, Some(town.visible), selected);
        if response.clicked() {
            *bench.selected = Some(town.id);
        }
    }
    for building in &scene.buildings {
        let selected = *bench.selected == Some(building.id);
        if list_row(ui, &building.name, building.kind.label(), None, selected).clicked() {
            *bench.selected = Some(building.id);
        }
    }
}

/// Everything that can be changed about the selected town or building.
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
    if let Some(town) = bench.scene.town(id) {
        let mut changed = town.clone();
        name_field(ui, &mut changed.name);
        match bench.houses.get(&id) {
            Some(count) => empty(ui, &format!("{count} buildings along its streets and gangs. A path leads to every one.")),
            None => empty(ui, "Nothing is built here. Houses need streets, lanes or a main road."),
        }
        for setting in changed.settings() {
            setting_slider(ui, setting);
        }
        row(ui, "Middle", |ui| {
            let place = &mut changed.centre;
            numbers(ui, [(&mut place.x, "East"), (&mut place.y, "South")]);
        });
        row(ui, "Shown", |ui| {
            ui.checkbox(&mut changed.visible, "");
        });
        ui.add_space(10.0);
        let mut delete = false;
        ui.horizontal(|ui| {
            if ui
                .button("Build it anew")
                .on_hover_text("Other houses along the same streets")
                .clicked()
            {
                changed.seed = changed.seed.wrapping_add(1);
            }
            delete = ui.button("Delete").clicked();
        });
        if delete {
            bench.commands.push(Command::RemoveTown(id));
        } else if changed != *town {
            bench.commands.push(Command::SetTown(changed));
        }
        ui.add_space(16.0);
    } else if let Some(building) = bench.scene.building(id) {
        let mut changed = building.clone();
        name_field(ui, &mut changed.name);
        row(ui, "Kind", |ui| {
            kinds(ui, "kind of building", &mut changed.kind);
        });
        if changed.kind != building.kind {
            let size = changed.kind.size();
            (changed.width, changed.depth) = (size.x, size.y);
        }
        for setting in changed.settings() {
            setting_slider(ui, setting);
        }
        row(ui, "Middle", |ui| {
            let place = &mut changed.place;
            numbers(ui, [(&mut place.x, "East"), (&mut place.y, "South")]);
        });
        ui.add_space(10.0);
        let mut delete = false;
        ui.horizontal(|ui| {
            if ui
                .button("Another look")
                .on_hover_text("Another building of the same kind")
                .clicked()
            {
                changed.seed = changed.seed.wrapping_add(1);
            }
            delete = ui.button("Delete").clicked();
        });
        if delete {
            bench.commands.push(Command::RemoveBuilding(id));
        } else if changed != *building {
            bench.commands.push(Command::SetBuilding(changed));
        }
        ui.add_space(16.0);
    }
}

/// A menu with every kind of building.
pub fn kinds(ui: &mut Ui, name: &str, kind: &mut BuildingKind) {
    ComboBox::from_id_salt(name)
        .selected_text(kind.label())
        .width(ui.available_width())
        .height(340.0)
        .show_ui(ui, |ui| {
            for it in BuildingKind::ALL {
                ui.selectable_value(kind, it, it.label());
            }
        });
}

/// Handles of the selected town or building: the first moves it, the second one
/// changes how far a town reaches, or turns a building. Returns whether the
/// pointer is busy with them.
pub fn handles(ui: &Ui, viewport: &Response, bench: &mut Workbench<'_>) -> bool {
    const REACH: f32 = 11.0;
    let id = bench.selected.filter(|_| bench.brush.tool.is_none());
    let town = id.and_then(|id| bench.scene.town(id));
    let building = id.and_then(|id| bench.scene.building(id));
    // Its middle, and the place of its second handle.
    let (middle, other) = match (town, building) {
        (Some(town), _) => (town.centre, town.centre + vec2(town.radius, 0.0)),
        (_, Some(it)) => (it.place, it.place - it.inward() * (0.5 * it.depth + 4.0)),
        _ => {
            bench.brush.town_handle = None;
            return false;
        }
    };
    let heights = bench.ground.heights();
    let half = 0.5 * heights.size();
    let lens = Lens {
        camera: &bench.view.camera,
        rect: viewport.rect,
    };
    let stand = |at: Vec2| {
        let at = at.clamp(Vec2::splat(-half), Vec2::splat(half));
        vec3(at.x, heights.height(at.x, at.y).max(bench.scene.sea.unwrap_or(f32::MIN)) + 0.5, at.y)
    };
    let points: [Option<Pos2>; 2] = [middle, other].map(|at| lens.on_screen(stand(at)));
    let pointer = ui.input(|input| input.pointer.latest_pos());
    let pointer = pointer.filter(|at| viewport.rect.contains(*at));
    let nearest = pointer.and_then(|at| {
        let near = |it: &Option<Pos2>| it.is_some_and(|it| it.distance(at) < REACH);
        points.iter().position(near)
    });
    if viewport.drag_started_by(PointerButton::Primary) {
        bench.brush.town_handle = nearest;
    }
    if !viewport.dragged_by(PointerButton::Primary) {
        bench.brush.town_handle = None;
    }
    let held = bench.brush.town_handle;
    if let (Some(handle), Some(at)) = (held, pointer)
        && let Some(place) = bench.view.place_under(at, viewport.rect, heights, bench.scene.sea)
    {
        let place = vec2(place.x, place.z).clamp(Vec2::splat(-half), Vec2::splat(half));
        let command = match (town, building) {
            (Some(town), _) => {
                let mut changed = town.clone();
                if handle == 0 {
                    changed.centre = place;
                } else {
                    changed.radius = place.distance(town.centre).clamp(30.0, 3000.0);
                }
                (changed != *town).then_some(Command::SetTown(changed))
            }
            (_, Some(it)) => {
                let mut changed = it.clone();
                if handle == 0 {
                    changed.place = place;
                } else {
                    let way = place - it.place;
                    if way.length() > 1.0 {
                        changed.facing = way.x.atan2(-way.y).to_degrees().rem_euclid(360.0);
                    }
                }
                (changed != *it).then_some(Command::SetBuilding(changed))
            }
            _ => None,
        };
        bench.commands.extend(command);
    }

    // The outline on the ground: a circle, or the land of the building.
    let outline: Vec<Vec2> = match (town, building) {
        (Some(town), _) => (0..=72)
            .map(|step| Vec2::from_angle(step as f32 / 72.0 * std::f32::consts::TAU))
            .map(|way| town.centre + way * town.radius)
            .collect(),
        (_, Some(it)) => {
            let into = it.inward();
            let right = vec2(-into.y, into.x);
            [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5), (-0.5, -0.5)]
                .map(|(x, z)| it.place + right * it.width * x + into * it.depth * z)
                .to_vec()
        }
        _ => Vec::new(),
    };
    let painter = ui.painter_at(viewport.rect);
    let line: Vec<Option<Pos2>> = outline.iter().map(|&at| lens.on_screen(stand(at))).collect();
    for part in line.split(Option::is_none) {
        let part: Vec<Pos2> = part.iter().flatten().copied().collect();
        if part.len() > 1 {
            painter.add(Shape::line(part.clone(), Stroke::new(4.0, Color32::from_black_alpha(90))));
            painter.add(Shape::line(part, Stroke::new(1.5, Color32::from_rgb(0xff, 0xc8, 0x57))));
        }
    }
    for (index, at) in points.iter().enumerate() {
        let Some(at) = *at else { continue };
        let lit = Some(index) == held.or(nearest);
        let fill = if lit {
            Color32::from_rgb(0xff, 0xc8, 0x57)
        } else {
            Color32::from_rgb(0xe8, 0xea, 0xec)
        };
        painter.circle(at, 6.0, fill, Stroke::new(1.5, Color32::from_black_alpha(140)));
    }
    let busy = held.is_some() || nearest.is_some();
    if busy {
        ui.ctx().set_cursor_icon(if held.is_some() {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Grab
        });
    }
    busy
}
