//! Moves the camera with the pointer, the trackpad and the keyboard.

use egui::{Event, Key, MouseWheelUnit, PointerButton, Pos2, Rect, Response, TouchPhase, Ui};
use glam::{UVec2, Vec2, Vec3, uvec2, vec2, vec3};
use studio_core::HeightField;
use studio_render::Camera;

const RADIANS_PER_POINT: f32 = 0.005;
/// The camera stays at least this far above the ground, in metres.
const CLEARANCE: f32 = 1.6;

/// Directions to look from, as a compass heading and an angle in degrees.
pub const SOUTH_EAST: (f32, f32) = (338.0, -32.0);
pub const ABOVE: (f32, f32) = (0.0, -90.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Orbit,
    Fly,
}

/// How the viewport shows the scene. It is not part of the project, so
/// changing it takes no command.
pub struct ViewState {
    pub camera: Camera,
    pub mode: Mode,
    /// Metres per second.
    pub fly_speed: f32,
    velocity: Vec3,
    pub grid: bool,
    /// Scene pixels per window pixel, along each side.
    pub resolution: f32,
    /// Size of the scene's image in the latest frame, in pixels.
    pub drawn: UVec2,
}

impl ViewState {
    pub fn new(heights: &HeightField, sea: Option<f32>) -> Self {
        let mut view = Self {
            camera: Camera::default(),
            mode: Mode::Orbit,
            fly_speed: 60.0,
            velocity: Vec3::ZERO,
            grid: false,
            resolution: 1.0,
            // About right for a new window; the first frame sets the real size.
            drawn: uvec2(1640, 1328),
        };
        view.show_world(heights, sea, SOUTH_EAST);
        view
    }

    /// Shows the whole world from one of the directions above, through the current lens.
    pub fn show_world(&mut self, heights: &HeightField, sea: Option<f32>, from: (f32, f32)) {
        let aspect = self.drawn.x as f32 / self.drawn.y as f32;
        self.camera = overview(heights, sea, from, self.camera.fov, aspect);
    }

    /// A steady flight in a circle, low over the ground, for measurements.
    pub fn tour(&mut self, heights: &HeightField, seconds: f32) {
        let angle = seconds * 0.05;
        let (sin, cos) = angle.sin_cos();
        let (x, z) = (cos * 0.28 * heights.size(), sin * 0.28 * heights.size());
        let eye = vec3(x, heights.height(x, z) + 30.0, z);
        // Smooths the bumps of the ground out of the flight.
        let y = self.camera.eye.y + (eye.y - self.camera.eye.y) * 0.02;
        let eye = if self.camera.eye.distance(eye) > 100.0 {
            eye
        } else {
            vec3(x, y.max(heights.height(x, z) + CLEARANCE), z)
        };
        let ahead = vec3(-sin - 0.5 * cos, -0.12, cos - 0.5 * sin);
        self.camera = Camera {
            fov: self.camera.fov,
            ..Camera::looking_at(eye, eye + ahead * 300.0)
        };
    }

    /// With a brush in hand the main button paints, so only the other ones move
    /// the camera then.
    pub fn navigate(
        &mut self,
        ui: &Ui,
        viewport: &Response,
        heights: &HeightField,
        brush_in_hand: bool,
    ) {
        // egui sometimes lays a frame out twice, but the camera must move only once.
        if ui.ctx().current_pass_index() > 0 {
            return;
        }
        if !(brush_in_hand && viewport.dragged_by(PointerButton::Primary)) {
            self.follow_drag(ui, viewport, heights);
        }
        self.follow_trackpad(ui, viewport, heights);
        self.follow_keys(ui);

        let lowest = lowest_eye(self.camera.eye, heights);
        if self.camera.eye.y < lowest {
            let pivot = self.camera.pivot();
            self.camera.eye.y = lowest;
            if self.mode == Mode::Orbit {
                self.camera.look_at(pivot);
            }
        }
    }

    fn follow_drag(&mut self, ui: &Ui, viewport: &Response, heights: &HeightField) {
        if viewport.drag_started() {
            self.aim_at_ground(heights);
        }
        let delta = viewport.drag_delta();
        if delta == egui::Vec2::ZERO {
            return;
        }
        let pan = ui.input(|input| input.modifiers.shift);
        if pan || viewport.dragged_by(PointerButton::Middle) {
            self.camera
                .pan(vec2(delta.x, delta.y) / viewport.rect.height());
        } else {
            self.swing(vec2(delta.x, delta.y));
        }
    }

    /// Two fingers turn the view, pinching zooms. A mouse wheel zooms.
    fn follow_trackpad(&mut self, ui: &Ui, viewport: &Response, heights: &HeightField) {
        let Some(pointer) = viewport.hover_pos() else {
            return;
        };
        let (events, pinch) = ui.input(|input| (input.events.clone(), input.zoom_delta()));
        for event in events {
            let Event::MouseWheel {
                unit,
                delta,
                phase,
                modifiers,
                ..
            } = event
            else {
                continue;
            };
            let delta = vec2(delta.x, delta.y);
            if modifiers.command {
                // egui has already turned this into a pinch.
            } else if unit != MouseWheelUnit::Point {
                self.zoom((-0.15 * delta.y).exp(), pointer, viewport.rect, heights);
            } else {
                if phase == TouchPhase::Start {
                    self.aim_at_ground(heights);
                }
                match self.mode {
                    _ if modifiers.shift => self.camera.pan(delta / viewport.rect.height()),
                    Mode::Orbit => self.swing(delta),
                    // The view follows the fingers, the way a page scrolls.
                    Mode::Fly => self.swing(-delta),
                }
            }
        }
        if pinch != 1.0 {
            self.zoom(1.0 / pinch, pointer, viewport.rect, heights);
        }
    }

    fn follow_keys(&mut self, ui: &Ui) {
        let listening = self.mode == Mode::Fly && !ui.ctx().egui_wants_keyboard_input();
        let (wish, dt) = ui.input(|input| {
            let axis =
                |plus, minus| f32::from(input.key_down(plus)) - f32::from(input.key_down(minus));
            let direction = vec3(
                axis(Key::D, Key::A),
                axis(Key::E, Key::Q),
                axis(Key::W, Key::S),
            );
            let hurry = if input.modifiers.shift { 4.0 } else { 1.0 };
            let moving = listening && !input.modifiers.command;
            let wish = direction.normalize_or_zero() * hurry * f32::from(moving);
            (wish * self.fly_speed, input.stable_dt.min(0.1))
        });
        // Ease in and out of motion over about a tenth of a second.
        self.velocity = self.velocity.lerp(wish, 1.0 - (-10.0 * dt).exp());
        if self.velocity.length() < 0.01 * self.fly_speed {
            self.velocity = Vec3::ZERO;
        } else {
            self.camera.fly(self.velocity * dt);
            ui.ctx().request_repaint();
        }
    }

    /// Turns the view with a pointer that moved by `points`, right and down.
    fn swing(&mut self, points: Vec2) {
        let angles = vec2(points.x, -points.y) * RADIANS_PER_POINT;
        match self.mode {
            Mode::Orbit => self.camera.orbit(angles),
            Mode::Fly => self.camera.turn(angles),
        }
    }

    /// Direction through a point of the viewport. It is one metre long ahead.
    fn ray(&self, pointer: Pos2, viewport: Rect) -> Vec3 {
        let offset = pointer - viewport.center();
        let screen = vec2(offset.x, -offset.y) * 2.0 / vec2(viewport.width(), viewport.height());
        self.camera.ray(screen, viewport.aspect_ratio())
    }

    /// The place in the world that a point of the viewport shows: on the
    /// ground, or on the sea above it.
    pub fn place_under(
        &self,
        pointer: Pos2,
        viewport: Rect,
        heights: &HeightField,
        sea: Option<f32>,
    ) -> Option<Vec3> {
        let eye = self.camera.eye;
        let ray = self.ray(pointer, viewport);
        let ground = heights.raycast(eye, ray, Camera::MAX_DISTANCE);
        let water = sea.and_then(|sea| {
            let ahead = (sea - eye.y) / ray.y;
            let at = eye + ray * ahead;
            let seen = ahead > 0.0 && eye.y > sea && heights.contains(at.x, at.z);
            seen.then_some(at)
        });
        match (ground, water) {
            (Some(ground), Some(water)) if water.distance(eye) < ground.distance(eye) => {
                Some(water)
            }
            (ground, water) => ground.or(water),
        }
    }

    fn zoom(&mut self, factor: f32, pointer: Pos2, viewport: Rect, heights: &HeightField) {
        self.aim_at_ground(heights);
        let ray = self.ray(pointer, viewport);
        let about = heights
            .raycast(self.camera.eye, ray, Camera::MAX_DISTANCE)
            .unwrap_or_else(|| self.camera.pivot());
        self.camera.zoom(factor, about);
    }

    /// Orbits the spot in the middle of the view from now on, if there is ground there.
    fn aim_at_ground(&mut self, heights: &HeightField) {
        let Camera { eye, .. } = self.camera;
        if let Some(point) = heights.raycast(eye, self.camera.forward(), Camera::MAX_DISTANCE) {
            self.camera.set_distance(point.distance(eye));
        }
    }
}

/// How low the camera may go where it is.
pub fn lowest_eye(eye: Vec3, heights: &HeightField) -> f32 {
    let ground = if heights.contains(eye.x, eye.z) {
        heights.height(eye.x, eye.z)
    } else {
        heights.range().0
    };
    ground + CLEARANCE
}

/// A camera that has the whole world in view, whatever the shape of the
/// picture. Where there is a sea, it only looks at the land.
pub fn overview(
    heights: &HeightField,
    sea: Option<f32>,
    (heading, pitch): (f32, f32),
    fov: f32,
    aspect: f32,
) -> Camera {
    let mut camera = Camera {
        heading: heading.to_radians(),
        pitch: pitch.to_radians(),
        fov,
        ..Default::default()
    };
    let (low, high) = match sea.and_then(|sea| land(heights, sea)) {
        Some(land) => land,
        None => {
            let half = heights.size() * 0.5;
            let floor = studio_render::floor(heights);
            let top = heights.range().1;
            (vec3(-half, floor, -half), vec3(half, top, half))
        }
    };
    let corners: Vec<Vec3> = (0..8)
        .map(|corner| {
            let pick = |bit, low, high| if corner >> bit & 1 == 0 { low } else { high };
            vec3(
                pick(0, low.x, high.x),
                pick(1, low.y, high.y),
                pick(2, low.z, high.z),
            )
        })
        .collect();
    camera.fit((low + high) * 0.5, &corners, aspect);
    camera
}

/// The box around everything that rises out of the sea.
fn land(heights: &HeightField, sea: f32) -> Option<(Vec3, Vec3)> {
    // Tiles of 128 metres are exact enough to aim a camera.
    let level = heights.coarsest().min(3);
    let side = 1 << (heights.coarsest() - level);
    let width = heights.size() / side as f32;
    let half = heights.size() * 0.5;
    (0..side * side)
        .filter_map(|tile| {
            let (x, z) = (tile % side, tile / side);
            let (_, top) = heights.bounds(level, x, z);
            let corner = vec3(x as f32 * width - half, sea, z as f32 * width - half);
            (top > sea).then(|| (corner, corner + vec3(width, top - sea, width)))
        })
        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}
