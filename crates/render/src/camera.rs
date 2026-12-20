use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

/// A viewpoint that can be orbited or flown. Both use the same numbers, so
/// switching between them never moves the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub eye: Vec3,
    /// Compass heading in radians: 0 looks north (-Z), a quarter turn looks east (+X).
    pub heading: f32,
    /// Angle above the horizon in radians.
    pub pitch: f32,
    /// How far ahead the point is that the camera orbits.
    pub distance: f32,
    /// Vertical field of view in radians.
    pub fov: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            eye: Vec3::ZERO,
            heading: 0.0,
            pitch: 0.0,
            distance: Self::MIN_DISTANCE,
            fov: 45_f32.to_radians(),
        }
    }
}

impl Camera {
    pub const MIN_DISTANCE: f32 = 1.0;
    pub const MAX_DISTANCE: f32 = 20_000.0;

    pub fn looking_at(eye: Vec3, target: Vec3) -> Self {
        let mut camera = Self {
            eye,
            ..Default::default()
        };
        camera.look_at(target);
        camera
    }

    /// Turns to face `target` and makes it the point to orbit.
    pub fn look_at(&mut self, target: Vec3) {
        let offset = target - self.eye;
        let level = vec2(offset.x, offset.z).length();
        // Straight up or down, rounding errors would pick the heading, so keep the old one.
        if level > 1e-4 * offset.length() {
            self.heading = offset.x.atan2(-offset.z).rem_euclid(TAU);
        }
        self.pitch = offset.y.atan2(level);
        self.set_distance(offset.length());
    }

    /// Orbits a point this far ahead from now on. The view stays as it is.
    pub fn set_distance(&mut self, metres: f32) {
        self.distance = metres.clamp(Self::MIN_DISTANCE, Self::MAX_DISTANCE);
    }

    /// Backs away from `target`, without turning, until all `points` are in the picture.
    pub fn fit(&mut self, target: Vec3, points: &[Vec3], aspect: f32) {
        let half_height = (self.fov * 0.5).tan();
        let needed = points.iter().map(|&point| {
            let offset = point - target;
            let across = offset.dot(self.right()).abs() / aspect;
            let upward = offset.dot(self.up()).abs();
            across.max(upward) / half_height - offset.dot(self.forward())
        });
        // A little more, so that nothing touches the edge.
        self.set_distance(needed.fold(0.0, f32::max) * 1.04);
        self.eye = target - self.forward() * self.distance;
    }

    pub fn forward(&self) -> Vec3 {
        let (sin_h, cos_h) = self.heading.sin_cos();
        let (sin_p, cos_p) = self.pitch.sin_cos();
        vec3(sin_h * cos_p, sin_p, -cos_h * cos_p)
    }

    /// Always level, and well defined even when looking straight down.
    pub fn right(&self) -> Vec3 {
        let (sin_h, cos_h) = self.heading.sin_cos();
        vec3(cos_h, 0.0, sin_h)
    }

    pub fn up(&self) -> Vec3 {
        self.right().cross(self.forward())
    }

    /// The point the camera orbits.
    pub fn pivot(&self) -> Vec3 {
        self.eye + self.forward() * self.distance
    }

    /// Direction through a point on screen, from (-1, -1) bottom left to (1, 1) top right.
    /// Not normalised: its length along [`Camera::forward`] is 1.
    pub fn ray(&self, screen: Vec2, aspect: f32) -> Vec3 {
        let half_height = (self.fov * 0.5).tan();
        self.forward()
            + self.right() * (screen.x * half_height * aspect)
            + self.up() * (screen.y * half_height)
    }

    /// Looks around from the same spot. Angles are in radians, right and up.
    pub fn turn(&mut self, angles: Vec2) {
        self.heading = (self.heading + angles.x).rem_euclid(TAU);
        self.pitch = (self.pitch + angles.y).clamp(-FRAC_PI_2, FRAC_PI_2);
    }

    /// Circles the pivot, which stays in the centre of the view.
    pub fn orbit(&mut self, angles: Vec2) {
        let pivot = self.pivot();
        self.turn(angles);
        self.eye = pivot - self.forward() * self.distance;
    }

    /// Slides sideways so that the pivot follows a pointer that moved by
    /// `delta`, as a fraction of the view's height, right and down.
    pub fn pan(&mut self, delta: Vec2) {
        let height = 2.0 * self.distance * (self.fov * 0.5).tan();
        self.eye += (self.up() * delta.y - self.right() * delta.x) * height;
    }

    /// Scales the distance to `about`, which keeps its place on screen. Below 1 moves closer.
    pub fn zoom(&mut self, factor: f32, about: Vec3) {
        let before = self.distance;
        self.set_distance(before * factor);
        self.eye = about + (self.eye - about) * (self.distance / before);
    }

    /// Moves by metres to the right, straight up, and along the view.
    pub fn fly(&mut self, metres: Vec3) {
        self.eye += self.right() * metres.x + Vec3::Y * metres.y + self.forward() * metres.z;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ASPECT: f32 = 1.6;

    fn close(a: Vec3, b: Vec3) -> bool {
        a.abs_diff_eq(b, 1e-3 * (1.0 + a.length()))
    }

    /// Where a world point lands on screen, the inverse of [`Camera::ray`].
    fn on_screen(camera: &Camera, point: Vec3) -> Vec2 {
        let offset = point - camera.eye;
        let half_height = (camera.fov * 0.5).tan();
        let depth = offset.dot(camera.forward());
        vec2(
            offset.dot(camera.right()) / (depth * half_height * ASPECT),
            offset.dot(camera.up()) / (depth * half_height),
        )
    }

    #[test]
    fn facing_north_puts_east_on_the_right() {
        let camera = Camera::looking_at(Vec3::ZERO, Vec3::NEG_Z * 10.0);
        assert!(close(camera.forward(), Vec3::NEG_Z));
        assert!(close(camera.right(), Vec3::X));
        assert!(close(camera.up(), Vec3::Y));
    }

    #[test]
    fn looking_straight_down_puts_north_at_the_top() {
        let camera = Camera::looking_at(Vec3::Y * 100.0, Vec3::ZERO);
        assert!(close(camera.forward(), Vec3::NEG_Y));
        assert!(close(camera.right(), Vec3::X));
        assert!(close(camera.up(), Vec3::NEG_Z));
    }

    #[test]
    fn looking_straight_down_keeps_the_heading() {
        let mut camera = Camera::looking_at(Vec3::Y * 2662.4, Vec3::ZERO);
        for heading in [0.0, 1.0, 3.0] {
            camera.heading = heading;
            camera.look_at(camera.pivot());
            assert_eq!(camera.heading, heading);
        }
    }

    #[test]
    fn look_at_centres_the_target() {
        let target = vec3(-120.0, 35.0, 410.0);
        let camera = Camera::looking_at(vec3(300.0, 200.0, -50.0), target);
        assert!(close(camera.pivot(), target));
        assert!(on_screen(&camera, target).length() < 1e-3);
    }

    #[test]
    fn rays_reach_the_points_they_aim_at() {
        let camera = Camera::looking_at(vec3(300.0, 200.0, -50.0), Vec3::ZERO);
        let screen = vec2(0.6, -0.4);
        let point = camera.eye + camera.ray(screen, ASPECT) * 250.0;
        assert!(on_screen(&camera, point).abs_diff_eq(screen, 1e-4));
    }

    #[test]
    fn orbiting_keeps_the_pivot() {
        let mut camera = Camera::looking_at(vec3(300.0, 200.0, 400.0), vec3(10.0, 5.0, -20.0));
        let before = camera;
        camera.orbit(vec2(0.7, -0.3));
        assert!(close(camera.pivot(), before.pivot()));
        assert!(!close(camera.eye, before.eye));
    }

    #[test]
    fn orbiting_stops_overhead() {
        let mut camera = Camera::looking_at(vec3(0.0, 200.0, 400.0), Vec3::ZERO);
        camera.orbit(vec2(0.0, -10.0));
        assert!(close(camera.forward(), Vec3::NEG_Y));
        assert!(
            close(camera.up(), Vec3::NEG_Z),
            "the view must not flip over"
        );
    }

    #[test]
    fn panning_carries_the_pivot_with_the_pointer() {
        let mut camera = Camera::looking_at(vec3(300.0, 200.0, 400.0), Vec3::ZERO);
        camera.pan(vec2(0.25, 0.1));
        // A quarter of the height right and a tenth down; the screen spans 2 units.
        let expected = vec2(0.5 / ASPECT, -0.2);
        assert!(on_screen(&camera, Vec3::ZERO).abs_diff_eq(expected, 1e-4));
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        let mut camera = Camera::looking_at(vec3(300.0, 200.0, 400.0), Vec3::ZERO);
        let point = vec3(80.0, 0.0, 60.0);
        let before = on_screen(&camera, point);
        camera.zoom(0.5, point);
        assert!(on_screen(&camera, point).abs_diff_eq(before, 1e-4));
        camera.zoom(1e-9, point);
        assert_eq!(camera.distance, Camera::MIN_DISTANCE);
    }

    #[test]
    fn fitting_shows_every_point_and_wastes_no_space() {
        let corners = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
            .map(|(x, z)| vec3(x, 0.0, z) * 1024.0);
        for (heading, pitch) in [(5.9, -0.56), (0.0, -FRAC_PI_2), (2.0, -0.2)] {
            let mut camera = Camera {
                heading,
                pitch,
                ..Default::default()
            };
            camera.fit(Vec3::ZERO, &corners, ASPECT);
            assert!(close(camera.pivot(), Vec3::ZERO));
            let furthest_out = corners
                .map(|corner| on_screen(&camera, corner).abs().max_element())
                .into_iter()
                .fold(0.0, f32::max);
            assert!((0.85..1.0).contains(&furthest_out), "{furthest_out}");
        }
    }
}
