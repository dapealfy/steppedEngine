//! What a frame is drawn from: the numbers shaders need, the shadow cascades,
//! and which parts of the world are in view.

use bytemuck::{Pod, Zeroable};
use glam::camera::rh;
use glam::{Mat4, Vec3, Vec4, vec3};

use crate::Camera;

pub const CASCADES: usize = 4;
/// Texels a side of each cascade's shadow map.
pub const SHADOW_SIZE: u32 = 2048;
/// Nothing nearer than this is drawn, in metres.
const NEAR: f32 = 0.1;

/// Matches `Frame` in frame.wgsl, where a `vec3f` starts on a multiple of 16 bytes.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct FrameUniforms {
    pub view_projection: Mat4,
    pub eye: Vec3,
    pub half_size: f32,
    pub right: Vec3,
    pub spacing: f32,
    pub up: Vec3,
    pub floor: f32,
    pub forward: Vec3,
    pub grid: f32,
    pub sun: Vec3,
    pub reach: f32,
    pub sea: f32,
    pub snow: f32,
    pub haze: f32,
    /// Seconds, for whatever moves in the wind.
    pub time: f32,
    /// Where a brush points: its place, its radius, and where it begins to fade.
    pub brush: Vec4,
    pub cascades: [Cascade; CASCADES],
    /// How much of the sky clouds cover, from 0 to 1. The others are unused.
    pub clouds: Vec4,
}

/// One shadow map and the stretch of the view it covers.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Cascade {
    pub matrix: Mat4,
    pub texel: f32,
    pub end: f32,
    _pad: [f32; 2],
}

impl Cascade {
    /// Whatever stands this far towards the sun still throws its shadow, in metres.
    pub const BEHIND: f32 = 4000.0;
}

pub fn view_projection(camera: &Camera, aspect: f32) -> Mat4 {
    // Reversed depth: 1 up close and 0 at infinity, which spreads precision evenly.
    rh::proj::directx::perspective_infinite_reverse(camera.fov, aspect, NEAR)
        * rh::view::look_to_mat4(camera.eye, camera.forward(), camera.up())
}

/// Splits the view between two distances ahead of the camera, and fits a
/// shadow map around each part. Parts near the camera get finer shadows.
pub fn cascades(
    camera: &Camera,
    aspect: f32,
    sun: Vec3,
    nearest: f32,
    furthest: f32,
) -> [Cascade; CASCADES] {
    // Moving the camera changes the range all the time. Coarse steps keep the
    // shadow maps from changing with it, which would make shadows flicker.
    let step = |metres: f32, round: fn(f32) -> f32| (round(metres.log2() * 2.0) * 0.5).exp2();
    let near = step(nearest.max(1.0), f32::floor);
    let far = step(furthest.max(near * 1.1), f32::ceil);

    let spread = (camera.fov * 0.5).tan().powi(2) * (1.0 + aspect * aspect);
    let up = if sun.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
    let turn = rh::view::look_to_mat4(Vec3::ZERO, -sun, up);
    let mut start = near;
    std::array::from_fn(|index| {
        let share = (index + 1) as f32 / CASCADES as f32;
        let even = near + (far - near) * share;
        let by_ratio = near * (far / near).powf(share);
        // Mostly by ratio, so that even the shadows of leaves are sharp up close.
        let end = even + (by_ratio - even) * 0.98;

        // The smallest sphere around this part of the view. A sphere keeps its
        // size when the camera turns.
        let ahead = (0.5 * (start + end) * (1.0 + spread)).min(end);
        let radius = ((end - ahead).powi(2) + end * end * spread).sqrt();
        start = end;

        // Moving in whole texels keeps the edges of shadows still.
        let texel = 2.0 * radius / SHADOW_SIZE as f32;
        let centre = turn.transform_point3(camera.eye + camera.forward() * ahead);
        let (x, y) = (
            (centre.x / texel).round() * texel,
            (centre.y / texel).round() * texel,
        );
        let projection = rh::proj::directx::orthographic(
            x - radius,
            x + radius,
            y - radius,
            y + radius,
            -centre.z - radius - Cascade::BEHIND,
            -centre.z + radius,
        );
        Cascade {
            matrix: projection * turn,
            texel,
            end,
            _pad: [0.0; 2],
        }
    })
}

/// The space a camera or a shadow map takes in.
pub struct Volume {
    /// Points inside are on the positive side of every plane.
    planes: Vec<Vec4>,
}

impl Volume {
    pub fn new(matrix: Mat4) -> Self {
        let [x, y, z, w] = [0, 1, 2, 3].map(|row| matrix.row(row));
        // The last is the near plane of a camera, whose depth is reversed, and
        // the far plane of a shadow map. Neither needs the plane opposite.
        Self {
            planes: vec![w + x, w - x, w + y, w - y, w - z],
        }
    }

    #[cfg(test)]
    pub fn everything() -> Self {
        Self { planes: vec![] }
    }

    /// Its sides, facing inwards. Multiplied with a place they give its distance.
    pub fn sides(&self) -> [Vec4; 5] {
        std::array::from_fn(|index| {
            let plane = self.planes.get(index).copied().unwrap_or(Vec4::W);
            plane / plane.truncate().length().max(1e-9)
        })
    }

    /// Whether a box may be partly inside. It errs on the side of yes.
    pub fn touches(&self, low: Vec3, high: Vec3) -> bool {
        self.planes.iter().all(|plane| {
            let furthest = vec3(
                if plane.x > 0.0 { high.x } else { low.x },
                if plane.y > 0.0 { high.y } else { low.y },
                if plane.z > 0.0 { high.z } else { low.z },
            );
            plane.dot(furthest.extend(1.0)) >= 0.0
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ASPECT: f32 = 1.5;

    fn camera() -> Camera {
        Camera::looking_at(vec3(100.0, 80.0, 300.0), vec3(0.0, 20.0, 0.0))
    }

    #[test]
    fn the_matrix_agrees_with_the_camera() {
        let camera = camera();
        let matrix = view_projection(&camera, ASPECT);
        let point = camera.eye + camera.ray(glam::vec2(0.5, -0.25), ASPECT) * 120.0;
        let clip = matrix.project_point3(point);
        assert!(clip.abs_diff_eq(vec3(0.5, -0.25, NEAR / 120.0), 1e-4));
    }

    #[test]
    fn a_volume_holds_what_is_in_view() {
        let camera = camera();
        let volume = Volume::new(view_projection(&camera, ASPECT));
        let around = |point: Vec3| volume.touches(point - 1.0, point + 1.0);
        assert!(around(camera.pivot()));
        assert!(around(camera.eye + camera.forward() * 9000.0));
        assert!(!around(camera.eye - camera.forward() * 10.0));
        assert!(!around(camera.eye + camera.right() * 200.0));
    }

    #[test]
    fn cascades_cover_the_view_without_gaps() {
        let camera = camera();
        let sun = vec3(0.6, 0.5, 0.3).normalize();
        let cascades = cascades(&camera, ASPECT, sun, 3.0, 2000.0);
        let mut start = 3.0;
        for (index, cascade) in cascades.iter().enumerate() {
            assert!(cascade.end > start);
            for ahead in [start, cascade.end] {
                for corner in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let point = camera.eye + camera.ray(corner.into(), ASPECT) * ahead;
                    let at = cascade.matrix.project_point3(point);
                    let inside = at.x.abs() < 1.01 && at.y.abs() < 1.01;
                    assert!(inside && (0.0..1.0).contains(&at.z), "{index}: {at}");
                    // Nearer to the sun means nearer in the shadow map.
                    let caster = cascade.matrix.project_point3(point + sun * 500.0);
                    assert!(caster.z < at.z && caster.z > 0.0);
                    assert!((caster.x - at.x).abs() < 1e-3);
                }
            }
            start = cascade.end;
        }
        assert!(start >= 2000.0);
        assert!(cascades[0].texel < 0.1, "near shadows are sharp");
    }

    #[test]
    fn shadow_maps_move_in_whole_texels() {
        let sun = vec3(0.6, 0.5, 0.3).normalize();
        let at = |camera: &Camera| cascades(camera, ASPECT, sun, 3.0, 2000.0)[0];
        let mut moved = camera();
        let before = at(&moved);
        moved.eye += vec3(0.37, 0.0, -0.21);
        let after = at(&moved);
        let point = vec3(95.0, 70.0, 280.0);
        let shift = after.matrix.project_point3(point) - before.matrix.project_point3(point);
        let texels = shift * (SHADOW_SIZE as f32 / 2.0);
        assert!((texels.x - texels.x.round()).abs() < 0.02, "{texels}");
        assert!((texels.y - texels.y.round()).abs() < 0.02, "{texels}");
    }
}
