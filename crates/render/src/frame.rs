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
pub const NEAR: f32 = 0.1;
/// The first shadow map that need not be drawn in every frame of Play.
const PATIENT: usize = 2;
/// Those are so much wider than the view, and serve while it stays within them.
const ROOM: f32 = 1.05;
/// The first shadow map covers only what a lens is focused on if that is closer than this.
const CLOSE: f32 = 6.0;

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
    /// Points at what throws the shadows: the sun, or at night the moon.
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
    /// Cloud cover, skyEngine enabled, near plane in metres, number of the frame.
    pub clouds: Vec4,
    pub weather: Vec4,
    /// For each of the two pictures of all clouds: the place from which they look like
    /// that now, and how much of it is shown. See dome.rs.
    pub domes: [Vec4; 2],
    /// 1 for a picture that stands on its own, how wide it is for its height, 1 inside of
    /// the night club, and how much the lamps around outshine the stars, from 0 to 1.
    pub lens: Vec4,
    /// See heavens.rs: where the sun is and how far night has fallen, where the moon is and
    /// how much of its light there is, and what lamps do.
    pub day: Vec4,
    pub moon: Vec4,
    pub lamps: Vec4,
    /// The bank between rice fields that one can walk on: where it begins and where it ends,
    /// or nothing but zeros.
    pub bank: Vec4,
    /// The tail above the doors of Merak: the middle of it, and how much of it is lit.
    pub tail: Vec4,
    /// The hinge of the kitchen door behind Merak: where it is on the plan, and the sine and
    /// the cosine of how far the door has turned.
    pub hinge: Vec4,
    /// By how many stops a film makes the picture brighter than usual, how much of what the
    /// glass of cars mirrors its filter takes away, and how many times brighter those stops
    /// make it.
    pub film: Vec4,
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

    /// The view of a lamp, whose map is drawn as those of the sun are. Its texels are so wide
    /// where most of what it shines on stands.
    pub fn of_lamp(matrix: Mat4, texel: f32) -> Self {
        Self { matrix, texel, end: 0.0, _pad: [0.0; 2] }
    }

    /// Whether all of a view between two distances is inside, with a little to spare for
    /// soft edges.
    fn holds(&self, camera: &Camera, aspect: f32, (start, end): (f32, f32)) -> bool {
        let inside = |ahead: f32, corner: (f32, f32)| {
            let at = self.matrix.project_point3(camera.eye + camera.ray(corner.into(), aspect) * ahead);
            at.x.abs().max(at.y.abs()) < 0.995 && (0.0..1.0).contains(&at.z)
        };
        let corners = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];
        corners.into_iter().all(|corner| inside(start, corner) && inside(end, corner))
    }
}

/// Shadows far away hardly change from one frame to the next, so in Play the maps that
/// hold them take turns to be drawn.
#[derive(Default)]
pub struct Turns {
    /// What each map shows, and the sun of that.
    kept: [Option<(Cascade, Vec3)>; CASCADES],
    count: usize,
}

impl Turns {
    /// The shadow maps for a frame, and which of them it has to draw. The others stay as
    /// they are.
    pub fn next(
        &mut self,
        (camera, aspect): (&Camera, f32),
        sun: Vec3,
        range: (f32, f32),
        focus: Option<f32>,
        patient: bool,
    ) -> ([Cascade; CASCADES], [bool; CASCADES]) {
        let room = if patient { ROOM } else { 1.0 };
        let mut all = cascades(camera, aspect, sun, range, focus, room);
        let mut drawn = [true; CASCADES];
        self.count += 1;
        for index in PATIENT..CASCADES {
            let fresh = all[index];
            let waits = |(kept, its_sun): &(Cascade, Vec3)| {
                patient
                    && (self.count + index) % 2 == 1
                    // It may creep on by a part of a degree, but not jump.
                    && its_sun.distance_squared(sun) < 3e-5
                    && kept.end == fresh.end
                    // The view gets a little wider with speed, so this is never quite the same.
                    && (kept.texel / fresh.texel - 1.0).abs() < 0.04
                    && kept.holds(camera, aspect, (all[index - 1].end, fresh.end))
            };
            if let Some((kept, _)) = self.kept[index].filter(waits) {
                all[index] = kept;
                drawn[index] = false;
            } else {
                self.kept[index] = Some((fresh, sun));
            }
        }
        (all, drawn)
    }
}

pub fn view_projection(camera: &Camera, aspect: f32) -> Mat4 {
    // Reversed depth: 1 up close and 0 at infinity, which spreads precision evenly.
    rh::proj::directx::perspective_infinite_reverse(camera.fov, aspect, NEAR)
        * rh::view::look_to_mat4(camera.eye, camera.forward(), camera.up())
}

/// Splits the view between two distances ahead of the camera, and fits a
/// shadow map around each part. Parts near the camera get finer shadows, and what a lens
/// is focused on from close by, such as a face, gets a map for itself. The patient
/// maps are `room` times wider than they have to be.
pub fn cascades(
    camera: &Camera,
    aspect: f32,
    sun: Vec3,
    (nearest, furthest): (f32, f32),
    focus: Option<f32>,
    room: f32,
) -> [Cascade; CASCADES] {
    // Moving the camera changes the range all the time. Coarse steps keep the
    // shadow maps from changing with it, which would make shadows flicker.
    let step = |metres: f32, round: fn(f32) -> f32| (round(metres.log2() * 2.0) * 0.5).exp2();
    let close = focus.map(|it| step(1.5 * it.max(NEAR), f32::ceil)).filter(|it| *it < CLOSE);
    let near = close.unwrap_or_else(|| step(nearest.max(1.0), f32::floor));
    let far = step(furthest.max(near * 1.1), f32::ceil);
    // The rest of the maps share what is behind that.
    let first = usize::from(close.is_some());

    let spread = (camera.fov * 0.5).tan().powi(2) * (1.0 + aspect * aspect);
    let up = if sun.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
    let turn = rh::view::look_to_mat4(Vec3::ZERO, -sun, up);
    let mut start = if close.is_some() { NEAR } else { near };
    std::array::from_fn(|index| {
        let share = (index + 1 - first) as f32 / (CASCADES - first) as f32;
        let even = near + (far - near) * share;
        let by_ratio = near * (far / near).powf(share);
        // Mostly by ratio, so that even the shadows of leaves are sharp up close.
        let end = even + (by_ratio - even) * 0.98;

        // The smallest sphere around this part of the view. A sphere keeps its
        // size when the camera turns.
        let ahead = (0.5 * (start + end) * (1.0 + spread)).min(end);
        let radius = ((end - ahead).powi(2) + end * end * spread).sqrt();
        let radius = if index < PATIENT { radius } else { radius * room };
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
        let cascades = cascades(&camera, ASPECT, sun, (3.0, 2000.0), None, 1.0);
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

    /// Drives through a bend faster and faster, and looks at every frame.
    #[test]
    fn far_shadow_maps_take_turns_and_still_cover_the_view() {
        let sun = vec3(0.6, 0.5, 0.3).normalize();
        let mut turns = Turns::default();
        let mut camera = camera();
        let mut before = [true; CASCADES];
        for frame in 0..60 {
            let (all, drawn) = turns.next((&camera, ASPECT), sun, (3.0, 2000.0), None, true);
            assert!(drawn[..PATIENT].iter().all(|&it| it), "what is near is always drawn");
            for index in PATIENT..CASCADES {
                assert!(all[index].holds(&camera, ASPECT, (all[index - 1].end, all[index].end)), "{frame}: {index}");
                assert!(drawn[index] || before[index], "none waits twice in a row");
            }
            assert!(frame < 1 || drawn.iter().filter(|&&it| !it).count() == 1, "{frame}: one of them waits");
            before = drawn;
            camera.eye += camera.forward() * 0.8;
            camera.turn(glam::vec2(0.02, 0.002));
            camera.fov += 0.001;
        }
    }

    #[test]
    fn all_shadow_maps_are_drawn_when_the_view_or_the_sun_jumps() {
        let sun = vec3(0.6, 0.5, 0.3).normalize();
        let all = [true; CASCADES];
        let mut turns = Turns::default();
        let mut camera = camera();
        let mut next = |camera: &Camera, sun, patient| turns.next((camera, ASPECT), sun, (3.0, 2000.0), None, patient).1;
        assert_eq!(next(&camera, sun, true), all);
        assert_ne!(next(&camera, sun, true), all);
        for _ in 0..4 {
            camera.turn(glam::vec2(0.5, 0.0));
            assert_eq!(next(&camera, sun, true), all);
        }
        assert_ne!(next(&camera, sun, true), all);
        assert_eq!(next(&camera, vec3(0.5, 0.6, 0.3).normalize(), true), all);
        assert_eq!(next(&camera, sun, false), all, "the editor draws them all");
    }

    #[test]
    fn a_face_in_focus_gets_a_shadow_map_for_itself() {
        let sun = vec3(0.6, 0.5, 0.3).normalize();
        let camera = Camera { fov: 0.4, ..camera() };
        let maps = cascades(&camera, ASPECT, sun, (3.0, 2000.0), Some(0.9), 1.0);
        assert!(maps[0].texel < 0.002, "{} m", maps[0].texel);
        assert!(maps[0].holds(&camera, ASPECT, (0.6, 1.2)), "all of the head is on it");
        assert!(maps.is_sorted_by(|a, b| a.end < b.end) && maps[3].end >= 2000.0, "the others cover the rest");
        let [far, none] = [Some(30.0), None].map(|it| cascades(&camera, ASPECT, sun, (3.0, 2000.0), it, 1.0));
        assert_eq!(far.map(|it| it.end), none.map(|it| it.end), "from far away nothing changes");
    }

    #[test]
    fn shadow_maps_move_in_whole_texels() {
        let sun = vec3(0.6, 0.5, 0.3).normalize();
        let at = |camera: &Camera| cascades(camera, ASPECT, sun, (3.0, 2000.0), None, 1.0)[0];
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
