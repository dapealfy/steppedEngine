//! Moves the camera with the pointer, the trackpad and the keyboard.

use egui::{Event, Key, MouseWheelUnit, PointerButton, Pos2, Rect, Response, TouchPhase, Ui};
use glam::{UVec2, Vec2, Vec3, uvec2, vec2, vec3};
use studio_render::Camera;

const RADIANS_PER_POINT: f32 = 0.005;
/// The camera stays at least this far above the ground, in metres.
const CLEARANCE: f32 = 1.0;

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
    pub fn new(world_size: f32) -> Self {
        let mut view = Self {
            camera: Camera::default(),
            mode: Mode::Orbit,
            fly_speed: 60.0,
            velocity: Vec3::ZERO,
            grid: true,
            resolution: 1.0,
            // About right for a new window; the first frame sets the real size.
            drawn: uvec2(1640, 1328),
        };
        view.show_world(world_size, SOUTH_EAST);
        view
    }

    /// Shows the whole world from one of the directions above, through the current lens.
    pub fn show_world(&mut self, world_size: f32, from: (f32, f32)) {
        let aspect = self.drawn.x as f32 / self.drawn.y as f32;
        self.camera = overview(world_size, from, self.camera.fov, aspect);
    }

    pub fn navigate(&mut self, ui: &Ui, viewport: &Response) {
        // egui sometimes lays a frame out twice, but the camera must move only once.
        if ui.ctx().current_pass_index() > 0 {
            return;
        }
        self.follow_drag(ui, viewport);
        self.follow_trackpad(ui, viewport);
        self.follow_keys(ui);

        if self.camera.eye.y < CLEARANCE {
            let pivot = self.camera.pivot();
            self.camera.eye.y = CLEARANCE;
            if self.mode == Mode::Orbit {
                self.camera.look_at(pivot);
            }
        }
    }

    fn follow_drag(&mut self, ui: &Ui, viewport: &Response) {
        if viewport.drag_started() {
            self.aim_at_ground();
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
    fn follow_trackpad(&mut self, ui: &Ui, viewport: &Response) {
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
                self.zoom((-0.15 * delta.y).exp(), pointer, viewport.rect);
            } else {
                if phase == TouchPhase::Start {
                    self.aim_at_ground();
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
            self.zoom(1.0 / pinch, pointer, viewport.rect);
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

    fn zoom(&mut self, factor: f32, pointer: Pos2, viewport: Rect) {
        self.aim_at_ground();
        let offset = pointer - viewport.center();
        let screen = vec2(offset.x, -offset.y) * 2.0 / vec2(viewport.width(), viewport.height());
        let ray = self.camera.ray(screen, viewport.aspect_ratio());
        let about = ground_ahead(self.camera.eye, ray).unwrap_or_else(|| self.camera.pivot());
        self.camera.zoom(factor, about);
    }

    /// Orbits the spot in the middle of the view from now on, if there is ground there.
    fn aim_at_ground(&mut self) {
        if let Some(point) = ground_ahead(self.camera.eye, self.camera.forward()) {
            self.camera.set_distance(point.distance(self.camera.eye));
        }
    }
}

/// Where a ray meets the ground, which is flat until there is terrain.
fn ground_ahead(eye: Vec3, ray: Vec3) -> Option<Vec3> {
    let reach = -eye.y / ray.y;
    (reach > 0.0 && reach * ray.length() < Camera::MAX_DISTANCE).then(|| eye + ray * reach)
}

/// A camera that has the whole world in view, whatever the shape of the picture.
pub fn overview(world_size: f32, (heading, pitch): (f32, f32), fov: f32, aspect: f32) -> Camera {
    let mut camera = Camera {
        heading: heading.to_radians(),
        pitch: pitch.to_radians(),
        fov,
        ..Default::default()
    };
    let corners = [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)]
        .map(|(x, z)| vec3(x, 0.0, z) * world_size);
    camera.fit(Vec3::ZERO, &corners, aspect);
    camera
}
