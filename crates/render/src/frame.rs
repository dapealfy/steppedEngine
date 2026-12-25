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
    steps: Option<Steps>,
    /// Where the camera and what it may go along with were a frame ago, and whether it did.
    company: Option<(Vec3, Vec3)>,
    goes_along: bool,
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
        company: Option<Vec3>,
    ) -> ([Cascade; CASCADES], [bool; CASCADES]) {
        let room = if patient { ROOM } else { 1.0 };
        let steps = Steps::of(range, focus, self.steps);
        self.steps = Some(steps);
        let anchors = [self.anchor(camera.eye, company), still(camera.eye)];
        let mut all = laid(camera, aspect, sun, steps, anchors, room);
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

    /// The same after somebody else has drawn into the maps.
    pub fn anew(self) -> Self {
        Self { kept: Default::default(), ..self }
    }

    /// What the texels of the shadow maps keep still on: the car that the camera goes along with, or
    /// else the ground. A car would otherwise run through them, and the edges of all the shadows on it
    /// would flicker.
    fn anchor(&mut self, eye: Vec3, company: Option<Vec3>) -> Vec3 {
        if let Some((before, now)) = self.company.zip(company) {
            let (own, its) = (eye - before.0, now - before.1);
            if its.length() > 0.01 {
                self.goes_along = own.distance(its) < 0.5 * its.length();
            }
        }
        self.company = company.map(|it| (eye, it));
        company.filter(|_| self.goes_along).unwrap_or_else(|| still(eye))
    }
}

/// How wide a map has to be at least around a place: half of it, in metres. The GPU knows places two
/// kilometres from the middle of the island to a quarter of a millimetre. Through a long lens, or
/// for a face up close, a texel would be hardly wider: then everything jumps from one to the next,
/// and shade trembles. It only changes in steps, as everything does that moves the texels.
fn least(place: Vec3) -> f32 {
    let furthest = place.abs().max_element().max(1.0);
    ((furthest.log2() * 2.0).ceil() * 0.5).exp2() / 700.0
}

/// Somewhere close to the camera that stays there while it moves. As the sun goes on, everything
/// turns around this place, and what is far from it slides over the texels.
fn still(eye: Vec3) -> Vec3 {
    (eye / 64.0).round() * 64.0
}

/// The distances that shadow maps are fitted to. They only change in coarse steps, and not back at
/// once, because each change moves the edges of all shadows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steps {
    near: f32,
    far: f32,
    /// How far the map reaches that what a lens is focused on has for itself.
    close: Option<f32>,
}

impl Steps {
    fn of((nearest, furthest): (f32, f32), focus: Option<f32>, before: Option<Self>) -> Self {
        // Half a doubling, and so much more before one of them is taken back.
        const ONE: f32 = std::f32::consts::SQRT_2;
        const MORE: f32 = 1.1;
        let below = |metres: f32, kept: Option<f32>| {
            kept.filter(|it| (*it..*it * ONE * MORE).contains(&metres)).unwrap_or_else(|| ((metres.log2() * 2.0).floor() * 0.5).exp2())
        };
        let above = |metres: f32, kept: Option<f32>| {
            kept.filter(|it| (*it / ONE / MORE..=*it).contains(&metres)).unwrap_or_else(|| ((metres.log2() * 2.0).ceil() * 0.5).exp2())
        };
        let close = focus.map(|it| above(1.5 * it.max(NEAR), before.and_then(|it| it.close))).filter(|it| *it < CLOSE);
        let near = close.unwrap_or_else(|| below(nearest.max(1.0), before.filter(|it| it.close.is_none()).map(|it| it.near)));
        Self { near, far: above(furthest.max(near * 1.1), before.map(|it| it.far)), close }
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
#[cfg(test)]
pub fn cascades(
    camera: &Camera,
    aspect: f32,
    sun: Vec3,
    range: (f32, f32),
    focus: Option<f32>,
    room: f32,
) -> [Cascade; CASCADES] {
    laid(camera, aspect, sun, Steps::of(range, focus, None), [still(camera.eye); 2], room)
}

/// `anchors` is what the texels of the finest maps keep still on, and those of the patient ones.
fn laid(camera: &Camera, aspect: f32, sun: Vec3, Steps { near, far, close }: Steps, anchors: [Vec3; 2], room: f32) -> [Cascade; CASCADES] {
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
        let radius = radius.max(least(camera.eye));
        start = end;

        // Moving in whole texels keeps the edges of shadows still. It takes more digits than the
        // GPU has: kilometres from the middle of the island they are a part of a millimetre apart.
        let texel = 2.0 * f64::from(radius) / f64::from(SHADOW_SIZE);
        let centre = camera.eye + camera.forward() * ahead;
        let whole = |axis: usize| {
            let along = turn.row(axis).truncate().as_dvec3();
            let fixed = along.dot(anchors[usize::from(index >= PATIENT)].as_dvec3());
            fixed + ((along.dot(centre.as_dvec3()) - fixed) / texel).round() * texel
        };
        let (x, y) = (whole(0), whole(1));
        let deep = turn.transform_point3(centre).z;
        let projection = rh::proj::directx::orthographic(
            -radius,
            radius,
            -radius,
            radius,
            -deep - radius - Cascade::BEHIND,
            -deep + radius,
        );
        let mut matrix = projection * turn;
        matrix.w_axis.x = (-x / f64::from(radius)) as f32;
        matrix.w_axis.y = (-y / f64::from(radius)) as f32;
        Cascade {
            matrix,
            texel: texel as f32,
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
            let (all, drawn) = turns.next((&camera, ASPECT), sun, (3.0, 2000.0), None, true, None);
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
        let mut next = |camera: &Camera, sun, patient| turns.next((camera, ASPECT), sun, (3.0, 2000.0), None, patient, None).1;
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

    /// Where a place is within its texel, in the first shadow map.
    fn within(map: &Cascade, place: Vec3) -> glam::Vec2 {
        let at = map.matrix.project_point3(place).truncate() * (SHADOW_SIZE as f32 / 2.0);
        at - at.round()
    }

    /// Between two places within a texel, the short way round.
    fn slides(from: glam::Vec2, to: glam::Vec2) -> f32 {
        let by = to - from;
        (by - by.round()).abs().max_element()
    }

    #[test]
    fn shadows_keep_still_on_the_car_that_the_camera_goes_along_with() {
        // The sun sinks during the ride, as it does in the prologue.
        let sun = |frame: usize| studio_core::Sun { azimuth: 286.0 - 0.001 * frame as f32, elevation: 4.8 - 0.0008 * frame as f32 }.direction();
        let begin = vec3(-900.0, 6.0, 1700.0);
        let car = |frame: usize| begin + vec3(-0.21, 0.004, -0.46) * frame as f32;
        let most = |company: bool, moves: bool| {
            let (mut turns, mut before, mut most) = (Turns::default(), None, 0.0_f32);
            for frame in 0..240 {
                let place = car(frame);
                let mut camera = Camera { eye: if moves { place } else { begin } + vec3(0.4, 1.3, 2.1), ..camera() };
                camera.fov = 0.32;
                // The ground is not quite level.
                let nearest = 2.0 + 0.05 * (0.3 * frame as f32).sin();
                let maps = turns.next((&camera, 2.39), sun(frame), (nearest, 2000.0), Some(0.9), true, company.then_some(place)).0;
                let now = within(&maps[0], if moves { place } else { begin } + vec3(0.3, 1.0, 0.2));
                if let Some(before) = before.replace(now).filter(|_| frame > 2) {
                    most = most.max(slides(before, now));
                }
            }
            most
        };
        // As the GPU computes it. Less than a quarter of a texel is lost in the soft edges.
        assert!(most(true, true) < 0.25, "{} of a texel from frame to frame", most(true, true));
        assert!(most(false, true) > 0.3, "without that it flickers");
        // Beside the road it is the ground that does not move.
        assert!(most(true, false) < 0.25, "{} of a texel beside the road", most(true, false));
    }

    #[test]
    fn shadow_maps_do_not_change_back_and_forth() {
        let mut steps = None;
        let mut changes = 0;
        for frame in 0..200 {
            let wave = 1.0 + 0.04 * (0.7 * frame as f32).sin();
            let next = Steps::of((2.0 * wave, 2048.0 * wave), Some(0.9428 * wave), steps);
            changes += usize::from(steps.is_some_and(|it| it != next));
            steps = Some(next);
        }
        assert!(changes <= 2, "{changes} changes");
    }
}
