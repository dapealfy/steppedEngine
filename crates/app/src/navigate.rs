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
    /// Glides over the ground with the keys of city builders.
    Fly,
}

/// How the viewport shows the scene. It is not part of the project, so
/// changing it takes no command.
pub struct ViewState {
    pub camera: Camera,
    pub mode: Mode,
    /// How fast the keys move the view, as a multiple of the usual speed.
    pub fly_speed: f32,
    /// What the keys do right now, from -1 to 1: right, ahead, turn, tilt and
    /// zoom. It follows them softly.
    motion: [f32; 5],
    /// Metres that the view still has to rise to follow the ground.
    rise: f32,
    pub grid: bool,
    /// Scene pixels per window pixel, along each side.
    pub resolution: f32,
    /// Size of the scene's image in the latest frame, in pixels.
    pub drawn: UVec2,
    /// Size of the viewport in the latest frame, in pixels. Frames are blended
    /// at this size, which is how a smaller image gets sharp again.
    pub shown: UVec2,
}

impl ViewState {
    pub fn new(heights: &HeightField, sea: Option<f32>) -> Self {
        let mut view = Self {
            camera: Camera::default(),
            mode: Mode::Orbit,
            fly_speed: 1.0,
            motion: [0.0; 5],
            rise: 0.0,
            grid: false,
            // Blended frames make up for the pixels that are not drawn.
            resolution: 0.7,
            // About right for a new window; the first frame sets the real size.
            drawn: uvec2(1640, 1328),
            shown: uvec2(1640, 1328),
        };
        view.show_world(heights, sea, SOUTH_EAST);
        view
    }

    /// Shows the whole world from one of the directions above, through the current lens.
    pub fn show_world(&mut self, heights: &HeightField, sea: Option<f32>, from: (f32, f32)) {
        let aspect = self.drawn.x as f32 / self.drawn.y as f32;
        self.camera = overview(heights, sea, from, self.camera.fov, aspect);
        self.rise = 0.0;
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
        sea: Option<f32>,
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
        self.follow_keys(ui, heights, sea);

        let mut lowest = lowest_eye(self.camera.eye, heights);
        if let (Mode::Fly, Some(sea)) = (self.mode, sea) {
            lowest = lowest.max(sea + CLEARANCE);
        }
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

    /// Two fingers turn the view, or zoom while flying. Pinching and a mouse
    /// wheel always zoom.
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
                    Mode::Fly => {
                        let factor = (-0.006 * delta.y).exp();
                        self.zoom(factor, pointer, viewport.rect, heights);
                    }
                }
            }
        }
        if pinch != 1.0 {
            self.zoom(1.0 / pinch, pointer, viewport.rect, heights);
        }
    }

    /// W A S D and the arrows glide over the ground, Q and E turn, R and F tilt,
    /// Z and X zoom.
    fn follow_keys(&mut self, ui: &Ui, heights: &HeightField, sea: Option<f32>) {
        /// Radians in a second.
        const TURN: f32 = 1.4;
        let listening = self.mode == Mode::Fly && !ui.ctx().egui_wants_keyboard_input();
        let (wish, dt) = ui.input(|input| {
            let held = |keys: &[Key]| f32::from(keys.iter().any(|&key| input.key_down(key)));
            let axis = |plus: &[Key], minus: &[Key]| held(plus) - held(minus);
            let hurry = if input.modifiers.shift { 3.0 } else { 1.0 };
            let glide = vec2(
                axis(&[Key::D, Key::ArrowRight], &[Key::A, Key::ArrowLeft]),
                axis(&[Key::W, Key::ArrowUp], &[Key::S, Key::ArrowDown]),
            );
            let glide = glide.normalize_or_zero() * hurry;
            let wish = [
                glide.x,
                glide.y,
                axis(&[Key::E], &[Key::Q]),
                axis(&[Key::R], &[Key::F]),
                axis(&[Key::Z], &[Key::X]),
            ];
            let moving = listening && !input.modifiers.command;
            (
                if moving { wish } else { [0.0; 5] },
                input.stable_dt.min(0.1),
            )
        });
        let still = [0.0; 5];
        if wish != still && self.motion == still {
            self.aim_at_ground(heights);
        }
        // Ease in and out of motion over about a tenth of a second.
        for (now, wish) in self.motion.iter_mut().zip(wish) {
            *now += (wish - *now) * (1.0 - (-10.0 * dt).exp());
            if wish == 0.0 && now.abs() < 0.01 {
                *now = 0.0;
            }
        }
        let moves = self.motion != still;
        if moves {
            let [right, ahead, turn, tilt, nearer] = self.motion;
            let eye = self.camera.eye;
            let ground = lowest_eye(eye, heights).max(sea.unwrap_or(f32::MIN));
            // What is further away has to pass faster to look as fast.
            let speed = self.fly_speed * (5.0 + 0.7 * (eye.y - ground).max(0.0));
            self.glide(vec2(right, ahead) * speed * dt, heights, sea);
            self.camera.orbit(vec2(turn, tilt) * TURN * dt);
            self.camera
                .zoom((-1.5 * nearer * dt).exp(), self.camera.pivot());
        }
        self.follow_ground(dt);
        if moves || self.rise != 0.0 {
            ui.ctx().request_repaint();
        }
    }

    /// Moves level over the ground, by metres to the right and ahead. The middle
    /// of the view never leaves the world.
    fn glide(&mut self, metres: Vec2, heights: &HeightField, sea: Option<f32>) {
        let (sin, cos) = self.camera.heading.sin_cos();
        let pivot = self.camera.pivot();
        let from = vec2(pivot.x, pivot.z);
        let to = from + vec2(cos, sin) * metres.x + vec2(sin, -cos) * metres.y;
        let edge = (0.5 * heights.size()).max(from.abs().max_element());
        let to = to.clamp(Vec2::splat(-edge), Vec2::splat(edge));
        let level = |at: Vec2| heights.height(at.x, at.y).max(sea.unwrap_or(f32::MIN));
        self.camera.eye += vec3(to.x - from.x, 0.0, to.y - from.y);
        self.rise += level(to) - level(from);
    }

    /// Lets the view rise and sink with the ground in its middle, softly enough
    /// to pass over bumps.
    fn follow_ground(&mut self, dt: f32) {
        let part = if self.mode == Mode::Orbit {
            0.0
        } else if self.rise.abs() < 0.02 {
            self.rise
        } else {
            self.rise * (1.0 - (-6.0 * dt).exp())
        };
        self.camera.eye.y += part;
        self.rise = if self.mode == Mode::Orbit {
            0.0
        } else {
            self.rise - part
        };
    }

    /// Turns the view with a pointer that moved by `points`, right and down.
    fn swing(&mut self, points: Vec2) {
        self.camera
            .orbit(vec2(points.x, -points.y) * RADIANS_PER_POINT);
    }

    /// Direction through a point of the viewport. It is one metre long ahead.
    pub fn ray(&self, pointer: Pos2, viewport: Rect) -> Vec3 {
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

    /// Turns around the spot in the middle of the view from now on, if there is
    /// ground there.
    fn aim_at_ground(&mut self, heights: &HeightField) {
        let Camera { eye, .. } = self.camera;
        let ground = heights.raycast(eye, self.camera.forward(), Camera::MAX_DISTANCE);
        let ahead = ground.map(|point| point.distance(eye));
        match self.mode {
            Mode::Orbit => {
                if let Some(ahead) = ahead {
                    self.camera.set_distance(ahead);
                }
            }
            // Low over the ground, the middle of the view may be a mountain far
            // away, or the sky. Nobody wants to be flung around that.
            Mode::Fly => {
                let above = eye.y - lowest_eye(eye, heights);
                let most = 10.0 + 6.0 * above.max(0.0);
                self.camera.set_distance(ahead.unwrap_or(most).min(most));
            }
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

/// The same for a camera set by hand: in a tunnel it may go as low as a car.
pub fn lowest_eye_among(eye: Vec3, heights: &HeightField, roads: &studio_core::Network) -> f32 {
    roads.tunnel_at(eye).map_or_else(|| lowest_eye(eye, heights), |road| road + 1.0)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Ground that rises to the east, one metre for every eight.
    fn incline() -> HeightField {
        let side = 257;
        let heights = (0..side * side).map(|index| (index % side) as f32);
        HeightField::new(2048.0, side, heights.collect())
    }

    #[test]
    fn gliding_keeps_the_height_above_the_ground() {
        let ground = incline();
        let mut view = ViewState::new(&ground, None);
        view.mode = Mode::Fly;
        view.camera = Camera::looking_at(vec3(-400.0, 260.0, 0.0), vec3(-200.0, 103.0, 0.0));
        view.aim_at_ground(&ground);
        let before = view.camera;
        // It looks east, which is uphill.
        for _ in 0..200 {
            view.glide(vec2(0.0, 2.0), &ground, None);
            view.follow_ground(1.0 / 60.0);
        }
        (0..300).for_each(|_| view.follow_ground(1.0 / 60.0));
        let moved = view.camera.eye - before.eye;
        assert!(moved.abs_diff_eq(vec3(400.0, 50.0, 0.0), 0.5), "{moved}");
        assert_eq!(view.rise, 0.0);
        assert_eq!(
            (view.camera.heading, view.camera.pitch),
            (before.heading, before.pitch)
        );
        // At the edge of the world it goes no further.
        view.glide(vec2(0.0, 90_000.0), &ground, None);
        assert!((view.camera.pivot().x - 1024.0).abs() < 0.5);
    }

    #[test]
    fn low_over_the_ground_the_view_turns_around_something_near() {
        let ground = incline();
        let mut view = ViewState::new(&ground, None);
        let eye = vec3(-900.0, ground.height(-900.0, 0.0) + 2.0, 0.0);
        for target in [vec3(900.0, 250.0, 0.0), vec3(-900.0, 900.0, 900.0)] {
            view.camera = Camera::looking_at(eye, target);
            view.mode = Mode::Fly;
            view.aim_at_ground(&ground);
            assert!(view.camera.distance < 20.0, "{}", view.camera.distance);
        }
    }
}
