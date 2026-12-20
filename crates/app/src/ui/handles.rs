//! Handles on the selected object. Its middle moves it over the ground, the
//! arrow lifts it, the ring turns it, and the square changes its size.

use egui::{Color32, CursorIcon, PointerButton, Pos2, Rect, Response, Shape, Stroke, Ui, pos2};
use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::{Command, Id, Object};
use studio_render::Camera;

use super::Workbench;

/// How large the handles are, in points.
pub(super) const RING: f32 = 64.0;
pub(super) const ARROW: f32 = 84.0;
pub(super) const SQUARE: f32 = 92.0;

const PLAIN: Color32 = Color32::from_rgb(0xe8, 0xea, 0xec);
const HELD: Color32 = Color32::from_rgb(0xff, 0xc8, 0x57);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Middle,
    Arrow,
    Ring,
    Square,
}

/// A handle that is being dragged.
#[derive(Clone, Copy, Debug)]
pub struct Held {
    object: Id,
    part: Part,
    /// From where the ground was taken hold of to the middle of the object.
    offset: Vec2,
    /// For the ring the angle of the pointer, in degrees, and for the square its
    /// distance from the middle, in points. The object's size then.
    from: f32,
    scale: f32,
}

/// Turns places in the world into places on the screen and back.
pub(super) struct Lens<'a> {
    pub camera: &'a Camera,
    pub rect: Rect,
}

impl Lens<'_> {
    fn half_height(&self) -> f32 {
        (self.camera.fov * 0.5).tan()
    }

    pub fn on_screen(&self, place: Vec3) -> Option<Pos2> {
        let offset = place - self.camera.eye;
        let ahead = offset.dot(self.camera.forward());
        if ahead < 0.2 {
            return None;
        }
        let scale = 0.5 * self.rect.height() / (ahead * self.half_height());
        let right = offset.dot(self.camera.right()) * scale;
        let up = offset.dot(self.camera.up()) * scale;
        Some(self.rect.center() + egui::vec2(right, -up))
    }

    /// How many metres a point of the screen covers at a place.
    pub fn metres(&self, place: Vec3) -> f32 {
        let ahead = (place - self.camera.eye)
            .dot(self.camera.forward())
            .max(0.2);
        ahead * self.half_height() / (0.5 * self.rect.height())
    }

    fn ray(&self, at: Pos2) -> Vec3 {
        let offset = at - self.rect.center();
        let screen = vec2(offset.x, -offset.y) * 2.0 / vec2(self.rect.width(), self.rect.height());
        self.camera.ray(screen, self.rect.aspect_ratio())
    }

    /// Where a point of the screen meets a level plane.
    fn on_plane(&self, at: Pos2, height: f32) -> Option<Vec3> {
        let ray = self.ray(at);
        let ahead = (height - self.camera.eye.y) / ray.y;
        (ahead.is_finite() && ahead > 0.0).then(|| self.camera.eye + ray * ahead)
    }
}

/// The compass bearing from one place to another, in degrees.
fn bearing(from: Vec3, to: Vec3) -> f32 {
    (to.x - from.x).atan2(from.z - to.z).to_degrees()
}

/// Shows the handles and lets them be dragged. Returns whether the pointer is
/// busy with them, so that it should leave the view alone.
pub fn show(ui: &Ui, viewport: &Response, bench: &mut Workbench<'_>) -> bool {
    let selected = bench.selected.and_then(|id| bench.scene.object(id));
    let Some(object) = selected.filter(|_| bench.brush.tool.is_none()) else {
        bench.brush.held = None;
        return false;
    };
    let heights = bench.ground.heights();
    let ground = heights.height(object.place.x, object.place.y);
    let middle = vec3(object.place.x, ground + object.above, object.place.y);
    let lens = Lens {
        camera: &bench.view.camera,
        rect: viewport.rect,
    };
    let Some(centre) = lens.on_screen(middle) else {
        return false;
    };
    let metres = lens.metres(middle);
    let around = |share: f32| {
        let (sin, cos) = (share * std::f32::consts::TAU).sin_cos();
        lens.on_screen(middle + vec3(sin, 0.0, -cos) * RING * metres)
    };
    let ring: Option<Vec<Pos2>> = (0..=48).map(|step| around(step as f32 / 48.0)).collect();
    let tip = lens.on_screen(middle + Vec3::Y * ARROW * metres);
    let square = pos2(centre.x + SQUARE, centre.y);

    let pointer = ui.input(|input| input.pointer.latest_pos());
    let pointer = pointer.filter(|at| viewport.rect.contains(*at));
    let near = |at: Pos2, reach: f32| pointer.is_some_and(|it| it.distance(at) < reach);
    let on_ring = ring.iter().flatten().any(|&at| near(at, 8.0));
    let hovered = if near(centre, 14.0) {
        Some(Part::Middle)
    } else if tip.is_some_and(|tip| near(tip, 13.0)) {
        Some(Part::Arrow)
    } else if near(square, 12.0) {
        Some(Part::Square)
    } else {
        on_ring.then_some(Part::Ring)
    };

    if viewport.drag_started_by(PointerButton::Primary)
        && let (Some(part), Some(at)) = (hovered, pointer)
    {
        let place = bench.view.place_under(at, viewport.rect, heights, None);
        let offset = place.map_or(Vec2::ZERO, |it| object.place - vec2(it.x, it.z));
        let from = match part {
            Part::Ring => lens
                .on_plane(at, middle.y)
                .map_or(0.0, |it| bearing(middle, it)),
            _ => at.distance(centre).max(1.0),
        };
        bench.brush.held = Some(Held {
            object: object.id,
            part,
            offset,
            from,
            scale: object.scale,
        });
    }
    if !viewport.dragged_by(PointerButton::Primary) {
        bench.brush.held = None;
    }
    let held = bench.brush.held.filter(|held| held.object == object.id);
    if let (Some(held), Some(at)) = (held, pointer) {
        let mut changed = object.clone();
        match held.part {
            Part::Middle => {
                let place = bench.view.place_under(at, viewport.rect, heights, None);
                if let Some(place) = place {
                    let half = 0.5 * heights.size();
                    let place = vec2(place.x, place.z) + held.offset;
                    changed.place = place.clamp(Vec2::splat(-half), Vec2::splat(half));
                }
            }
            Part::Arrow => {
                let above = changed.above - viewport.drag_delta().y * metres;
                changed.above = above.clamp(-1000.0, 4000.0);
            }
            Part::Ring => {
                if let Some(place) = lens.on_plane(at, middle.y) {
                    let now = bearing(middle, place);
                    let turned = object.turn.y + now - held.from;
                    changed.turn.y = (turned + 180.0).rem_euclid(360.0) - 180.0;
                    if let Some(held) = &mut bench.brush.held {
                        held.from = now;
                    }
                }
            }
            Part::Square => {
                let scale = held.scale * at.distance(centre).max(1.0) / held.from;
                changed.scale = scale.clamp(*Object::SCALES.start(), *Object::SCALES.end());
            }
        }
        if changed != *object {
            bench.commands.push(Command::SetObject(changed));
        }
    }

    let active = held.map(|held| held.part).or(hovered);
    let ink = |part| if active == Some(part) { HELD } else { PLAIN };
    let painter = ui.painter_at(viewport.rect);
    let dark = Stroke::new(4.0, Color32::from_black_alpha(90));
    if let Some(ring) = ring {
        painter.add(Shape::line(ring.clone(), dark));
        painter.add(Shape::line(ring, Stroke::new(2.0, ink(Part::Ring))));
    }
    if let Some(tip) = tip {
        painter.line_segment([centre, tip], dark);
        painter.line_segment([centre, tip], Stroke::new(2.0, ink(Part::Arrow)));
        let up = (tip - centre).normalized();
        let side = egui::vec2(-up.y, up.x) * 6.0;
        let head = vec![tip + up * 9.0, tip + side, tip - side];
        painter.add(Shape::convex_polygon(head, ink(Part::Arrow), Stroke::NONE));
    }
    painter.line_segment(
        [centre, square],
        Stroke::new(1.0, PLAIN.gamma_multiply(0.5)),
    );
    let shape = Rect::from_center_size(square, egui::vec2(11.0, 11.0));
    painter.rect_filled(shape, 2.0, ink(Part::Square));
    painter.circle_filled(centre, 8.0, Color32::from_black_alpha(90));
    painter.circle_filled(centre, 6.0, ink(Part::Middle));
    if active.is_some() {
        let icon = if held.is_some() {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Grab
        };
        ui.ctx().set_cursor_icon(icon);
    }
    active.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_on_screen_lead_back_to_the_world() {
        let camera = Camera::looking_at(vec3(30.0, 40.0, 80.0), vec3(5.0, 2.0, -10.0));
        let rect = Rect::from_min_size(pos2(200.0, 40.0), egui::vec2(900.0, 600.0));
        let lens = Lens {
            camera: &camera,
            rect,
        };
        let place = vec3(12.0, 2.0, -4.0);
        let at = lens.on_screen(place).unwrap();
        assert!(rect.contains(at));
        let back = lens.on_plane(at, 2.0).unwrap();
        assert!(back.abs_diff_eq(place, 1e-2), "{back}");
        assert_eq!(lens.on_screen(camera.eye - camera.forward()), None);
    }

    #[test]
    fn bearings_follow_the_compass() {
        let around = |x: f32, z: f32| bearing(Vec3::ZERO, vec3(x, 0.0, z));
        assert_eq!((around(0.0, -1.0), around(1.0, 0.0)), (0.0, 90.0));
    }
}
