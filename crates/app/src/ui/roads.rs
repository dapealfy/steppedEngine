//! The list of roads on the left, the properties of the selected one, and
//! handles on its points.

use egui::{
    Align, CollapsingHeader, Color32, ComboBox, CursorIcon, Layout, Margin, PointerButton, Pos2,
    Response, Slider, Stroke, TextEdit, Ui,
};
use glam::{Vec3, vec2, vec3};
use studio_core::{Command, Lines, Pavement, Road, RoadKind, Surface, Trees};

use super::layers::list_row;
use super::{Action, Workbench, empty, percent_slider, row, slider, title};
use crate::brush::Tool;

pub fn list(ui: &mut Ui, bench: &mut Workbench<'_>) {
    let tool = &mut bench.brush.tool;
    ui.horizontal(|ui| {
        title(ui, "Roads");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let held = *tool == Some(Tool::Road);
            let build = ui
                .selectable_label(held, "Build")
                .on_hover_text("Click where a road begins, then where it goes");
            if build.clicked() {
                *tool = (!held).then_some(Tool::Road);
            }
        });
    });
    let roads = &bench.scene.roads;
    if roads.is_empty() {
        empty(ui, "None yet.");
        return;
    }
    ui.spacing_mut().item_spacing.y = 2.0;
    let mut chosen = None;
    let mut row_of = |ui: &mut Ui, road: &Road| {
        let selected = *bench.selected == Some(road.id);
        if list_row(ui, &road.name, road.kind.label(), None, selected).clicked() {
            chosen = Some(road.id);
        }
    };
    let large = |road: &&Road| matches!(road.kind, RoadKind::Highway | RoadKind::Main);
    for road in roads.iter().filter(large) {
        row_of(ui, road);
    }
    let small: Vec<&Road> = roads.iter().filter(|road| !large(road)).collect();
    if !small.is_empty() {
        let open = small.iter().any(|road| *bench.selected == Some(road.id));
        CollapsingHeader::new(format!("Streets and lanes ({})", small.len()))
            .id_salt("streets")
            .open(open.then_some(true))
            .show(ui, |ui| {
                for road in small {
                    row_of(ui, road);
                }
            });
    }
    if chosen.is_some() {
        *bench.selected = chosen;
    }
}

/// Everything that can be changed about the selected road.
pub fn properties(ui: &mut Ui, bench: &mut Workbench<'_>) {
    let Some(road) = bench.selected.and_then(|id| bench.scene.road(id)) else {
        return;
    };
    let mut changed = road.clone();
    ui.add(
        TextEdit::singleline(&mut changed.name)
            .desired_width(f32::INFINITY)
            .char_limit(60)
            .margin(Margin::symmetric(6, 4)),
    );
    ui.add_space(4.0);
    let course = road.course();
    let bridges = road.points.iter().filter(|point| point.bridge).count();
    let mut about = format!(
        "{:.2} km, rising {:.1} m on 100 m at most.",
        course.length / 1000.0,
        course.steepest() * 100.0
    );
    if bridges > 0 {
        about.push_str(" Parts of it stand on pillars.");
    }
    empty(ui, &about);
    row(ui, "Kind", |ui| {
        ComboBox::from_id_salt("road kind")
            .selected_text(changed.kind.label())
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for kind in RoadKind::ALL {
                    ui.selectable_value(&mut changed.kind, kind, kind.label());
                }
            });
    });
    slider(
        ui,
        "Width",
        Slider::new(&mut changed.width, 2.5..=40.0)
            .fixed_decimals(1)
            .suffix(" m"),
    )
    .on_hover_text("From edge to edge");
    percent_slider(ui, "Wear", &mut changed.wear, 0.0..=1.0)
        .on_hover_text("Cracks, patches and holes");
    row(ui, "Lines", |ui| {
        ComboBox::from_id_salt("lines of a road")
            .selected_text(changed.lines.label())
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for lines in Lines::ALL {
                    ui.selectable_value(&mut changed.lines, lines, lines.label());
                }
            })
            .response
    })
    .on_hover_text("Poles with cables beside it. Telecom runs to every house");
    if changed.kind != RoadKind::Highway {
        let mut pavement = changed.pavement();
        row(ui, "Sidewalk", |ui| {
            ComboBox::from_id_salt("pavement of a road")
                .selected_text(pavement.label())
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for one in Pavement::ALL {
                        ui.selectable_value(&mut pavement, one, one.label());
                    }
                })
                .response
        })
        .on_hover_text("What people walk on beside it");
        if pavement != changed.pavement() {
            changed.pavement = Some(pavement);
        }
        row(ui, "Surface", |ui| {
            ComboBox::from_id_salt("surface of a road")
                .selected_text(changed.surface.label())
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for one in Surface::ALL {
                        ui.selectable_value(&mut changed.surface, one, one.label());
                    }
                })
                .response
        })
        .on_hover_text("What cars drive on");
        let mut trees = changed.trees();
        row(ui, "Trees", |ui| {
            ComboBox::from_id_salt("trees of a road")
                .selected_text(trees.label())
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for one in Trees::ALL {
                        ui.selectable_value(&mut trees, one, one.label());
                    }
                })
                .response
        })
        .on_hover_text("Rows of them on both sides");
        if trees != changed.trees() {
            changed.trees = Some(trees);
        }
    }
    if matches!(changed.kind, RoadKind::Main | RoadKind::Street) {
        slider(
            ui,
            "Planted middle",
            Slider::new(&mut changed.median, 0.0..=8.0)
                .fixed_decimals(1)
                .suffix(" m"),
        )
        .on_hover_text(
            "Hedges, small trees and lamps between the two directions, as long as a lane is left on both sides",
        );
    }
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if ui
            .button("Follow the ground")
            .on_hover_text("New heights for the road, to suit the ground as it is now")
            .clicked()
        {
            bench.actions.push(Action::FollowGround(road.id));
        }
        if ui.button("Delete").clicked() {
            bench.commands.push(Command::RemoveRoad(road.id));
        }
    });
    empty(ui, "Drag its points in the view to move them.");
    if changed != *road {
        bench.commands.push(Command::SetRoad(changed));
    }
    ui.add_space(16.0);
}

/// Shows the points of the selected road and lets them be dragged. Returns
/// whether the pointer is busy with them.
pub fn handles(ui: &Ui, viewport: &Response, bench: &mut Workbench<'_>) -> bool {
    const REACH: f32 = 9.0;
    let road = bench.selected.and_then(|id| bench.scene.road(id));
    let Some(road) = road.filter(|_| bench.brush.tool.is_none()) else {
        bench.brush.road_point = None;
        return false;
    };
    let camera = &bench.view.camera;
    let rect = viewport.rect;
    let half = (camera.fov * 0.5).tan();
    let on_screen = |place: Vec3| {
        let offset = place - camera.eye;
        let ahead = offset.dot(camera.forward());
        let scale = 0.5 * rect.height() / (ahead.max(0.2) * half);
        let at = rect.center()
            + egui::vec2(offset.dot(camera.right()), -offset.dot(camera.up())) * scale;
        (ahead > 0.5 && rect.contains(at)).then_some(at)
    };
    let points: Vec<Option<Pos2>> = road
        .points
        .iter()
        .map(|point| on_screen(vec3(point.place.x, point.height + 0.3, point.place.y)))
        .collect();
    let pointer = ui.input(|input| input.pointer.latest_pos());
    let pointer = pointer.filter(|at| rect.contains(*at));
    let nearest = pointer.and_then(|at| {
        let distances = points.iter().enumerate();
        let distances =
            distances.filter_map(|(index, it)| Some((index, it.as_ref()?.distance(at))));
        distances
            .filter(|(_, distance)| *distance < REACH)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(index, _)| index)
    });
    if viewport.drag_started_by(PointerButton::Primary) {
        bench.brush.road_point = nearest;
    }
    if !viewport.dragged_by(PointerButton::Primary) {
        bench.brush.road_point = None;
    }
    let held = bench.brush.road_point;
    if let (Some(index), Some(at)) = (held, pointer) {
        let heights = bench.ground.heights();
        let place = bench.view.place_under(at, rect, heights, None);
        if let Some(place) = place {
            let mut changed = road.clone();
            let after_bridge = index > 0 && changed.points[index - 1].bridge;
            let point = &mut changed.points[index];
            let half = glam::Vec2::splat(0.5 * heights.size());
            point.place = vec2(place.x, place.z).clamp(-half, half);
            // On a bridge it keeps its height, on the ground it follows it.
            if !point.bridge && !after_bridge {
                point.height = heights.height(point.place.x, point.place.y);
            }
            if changed != *road {
                bench.commands.push(Command::SetRoad(changed));
            }
        }
    }
    let painter = ui.painter_at(rect);
    for (index, at) in points.iter().enumerate() {
        let Some(at) = *at else { continue };
        let lit = Some(index) == held.or(nearest);
        let fill = if lit {
            Color32::from_rgb(0xff, 0xc8, 0x57)
        } else {
            Color32::from_rgb(0xe8, 0xea, 0xec)
        };
        painter.circle(
            at,
            4.5,
            fill,
            Stroke::new(1.5, Color32::from_black_alpha(140)),
        );
    }
    let busy = held.is_some() || nearest.is_some();
    if busy {
        let icon = if held.is_some() {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Grab
        };
        ui.ctx().set_cursor_icon(icon);
    }
    busy
}
