//! What a frame is drawn from: the numbers shaders need, the shadow cascades,
//! and which parts of the world are in view.

use bytemuck::{Pod, Zeroable};
use glam::camera::rh;
use glam::{DVec3, Mat4, Vec3, Vec4, vec3};

use crate::Camera;

/// Shadow maps that there are at most.
pub const CASCADES: usize = 6;
/// So many of them share the view where they are fitted to it, in the studio and in films. Play
/// uses all.
const FITTED: usize = 4;
/// Where the maps of Play end, in metres ahead of the camera. The last one takes in the rest of
/// the world. They are the same wherever somebody looks: while they were fitted to what was in
/// view, everything changed that they held as somebody turned from the open sea to the wall of a
/// house. Shrubs lost their shadows, houses threw those of a coarser model, and all edges jumped.
/// The first one takes in all of the car that the camera is behind, with texels of a centimetre.
const ENDS: [f32; CASCADES - 1] = [9.0, 30.0, 110.0, 650.0, 2600.0];
/// And they are wide enough for a lens whose picture reaches so far up for every metre ahead.
/// Walking, driving, aiming and looking around in a car all need less, so none of that moves the
/// edges of shadows.
const LENS: f32 = 0.585;
/// Each map gives way to the next one from this part of its reach on, so the next one begins
/// there. Matches `map_of` in light.wgsl.
const OVERLAP: f32 = 0.85;
/// Texels a side of each cascade's shadow map.
pub const SHADOW_SIZE: u32 = 2048;
/// Nothing nearer than this is drawn, in metres.
pub const NEAR: f32 = 0.1;
/// The first shadow map that need not be drawn in every frame of Play. In those before it cars
/// and people would run away from their own shadows.
const PATIENT: usize = 3;
/// So many maps of a film keep still on the car that the camera goes along with, and the others on
/// the ground. In Play all of that car is in the first one.
const ANCHORED: usize = 2;
/// The patient ones are so much wider than the view, and serve while it stays within them.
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
    /// Seconds, for whatever moves by itself.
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
    /// The wind, see wind.rs in studio-core: which way it blows, east and south, how many metres
    /// a second, and how many seconds have passed since the frame before.
    pub wind: Vec4,
    /// How far its gusts have come, east and south, and how far the clouds have.
    pub gone: Vec4,
}

/// One shadow map and the stretch of the view it covers.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Cascade {
    pub matrix: Mat4,
    pub texel: f32,
    pub end: f32,
    /// 1 for the last one that is used.
    last: f32,
    _pad: f32,
}

impl Cascade {
    /// Whatever stands this far towards the sun still throws its shadow, in metres.
    pub const BEHIND: f32 = 4000.0;
    /// A map that nobody looks at, and that nothing is fine enough for.
    const UNUSED: Self = Self { matrix: Mat4::ZERO, texel: 1e6, end: 0.0, last: 1.0, _pad: 0.0 };

    /// The view of a lamp, whose map is drawn as those of the sun are. Its texels are so wide
    /// where most of what it shines on stands.
    pub fn of_lamp(matrix: Mat4, texel: f32) -> Self {
        Self { matrix, texel, end: 0.0, last: 1.0, _pad: 0.0 }
    }

    /// So far ahead of the camera the next map begins to take over.
    pub fn gives_way(&self) -> f32 {
        OVERLAP * self.end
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

/// The shadow map that something is drawn into. How wide its texels are, in metres, decides how
/// finely: which of the maps it is says nothing about that, since they are not the same in Play
/// and in films.
#[derive(Clone, Copy, Debug)]
pub struct Map {
    pub index: u32,
    pub texel: f32,
}

impl Map {
    pub fn of(index: usize, cascade: &Cascade) -> Self {
        Self { index: index as u32, texel: cascade.texel }
    }
}

/// Shadows far away hardly change from one frame to the next, so in Play the maps that hold them
/// take turns to be drawn.
#[derive(Default)]
pub struct Turns {
    /// What each map shows, and the sun of that.
    kept: [Option<(Cascade, Vec3)>; CASCADES],
    count: usize,
    steps: Option<Steps>,
    /// Which way the rows and the columns of texels ran a frame ago, and where they lay on the ground.
    ground: Option<([DVec3; 2], [f64; 2])>,
    /// Where the camera and what it may go along with were a frame ago, and whether it did.
    company: Option<(Vec3, Vec3)>,
    goes_along: bool,
}

impl Turns {
    /// The shadow maps for a frame, and which of them it has to draw. The others stay as
    /// they are, or are not used. `range` is from the nearest to the furthest that the camera
    /// can see, or, while somebody `plays`, that anybody could from there. Only then may maps be
    /// `patient`.
    pub fn next(
        &mut self,
        (camera, aspect): (&Camera, f32),
        sun: Vec3,
        range: (f32, f32),
        focus: Option<f32>,
        (plays, patient): (bool, bool),
        company: Option<Vec3>,
    ) -> ([Cascade; CASCADES], [bool; CASCADES]) {
        let steps = if plays { Steps::playing(range.1, focus, camera.fov, self.steps) } else { Steps::of(range, focus, self.steps) };
        self.steps = Some(steps);
        let lines = self.lines(sides(&turned(sun)), camera.eye, company);
        let mut all = laid(camera, aspect, sun, steps, lines, if plays { ROOM } else { 1.0 });
        let mut drawn = std::array::from_fn(|index| index < steps.used());
        self.count += 1;
        for index in PATIENT..steps.used() {
            let fresh = all[index];
            let waits = |(kept, its_sun): &(Cascade, Vec3)| {
                plays
                    && patient
                    && (self.count + index) % 2 == 1
                    // It may creep on by a part of a degree, but not jump.
                    && its_sun.distance_squared(sun) < 3e-5
                    && kept.end == fresh.end
                    // The view gets a little wider with speed, so this is never quite the same.
                    && (kept.texel / fresh.texel - 1.0).abs() < 0.04
                    && kept.holds(camera, aspect, (OVERLAP * all[index - 1].end, fresh.end))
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

    /// Where the lines between the texels of the shadow maps lie, those of the finest ones and those of
    /// the others. They keep still on the ground, or the finest ones on the car that the camera goes along
    /// with: it would otherwise run through them, and the edges of all the shadows on it would flicker.
    ///
    /// The sun never rests in Play, and as it goes on they turn. On the ground they turn around the
    /// camera, wherever that is by then: the further something is from there, the further it slides over
    /// them, but the wider they are as well.
    fn lines(&mut self, sides: [DVec3; 2], eye: Vec3, company: Option<Vec3>) -> [[f64; 2]; 2] {
        if let Some((before, now)) = self.company.zip(company) {
            let (own, its) = (eye - before.0, now - before.1);
            if its.length() > 0.01 {
                self.goes_along = own.distance(its) < 0.5 * its.length();
            }
        }
        self.company = company.map(|it| (eye, it));
        let (before, lay) = self.ground.unwrap_or((sides, [0.0; 2]));
        let ground = [0, 1].map(|axis| lay[axis] + (sides[axis] - before[axis]).dot(eye.as_dvec3()));
        self.ground = Some((sides, ground));
        let car = company.filter(|_| self.goes_along).map(|it| sides.map(|side| side.dot(it.as_dvec3())));
        [car.unwrap_or(ground), ground]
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

/// Turns the world until one looks at it from the sun.
fn turned(sun: Vec3) -> Mat4 {
    let up = if sun.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
    rh::view::look_to_mat4(Vec3::ZERO, -sun, up)
}

/// Which way the rows and the columns of texels run then.
fn sides(turn: &Mat4) -> [DVec3; 2] {
    [0, 1].map(|axis| turn.row(axis).truncate().as_dvec3())
}

/// The distances that shadow maps are made for. They only change in coarse steps, and not back at
/// once, because each change moves the edges of all shadows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steps {
    near: f32,
    far: f32,
    /// How far the map reaches that what a lens is focused on has for itself.
    close: Option<f32>,
    /// In Play, how wide a lens the maps are made for: see [`LENS`].
    lens: Option<f32>,
}

/// Half a doubling, and so much more before a step is taken back.
const STEP: f32 = std::f32::consts::SQRT_2;
const MORE: f32 = 1.1;

/// The next step below or above a number, or the one that it had before if that still does.
fn below(it: f32, kept: Option<f32>) -> f32 {
    kept.filter(|kept| (*kept..*kept * STEP * MORE).contains(&it)).unwrap_or_else(|| ((it.log2() * 2.0).floor() * 0.5).exp2())
}

fn above(it: f32, kept: Option<f32>) -> f32 {
    kept.filter(|kept| (*kept / STEP / MORE..=*kept).contains(&it)).unwrap_or_else(|| ((it.log2() * 2.0).ceil() * 0.5).exp2())
}

impl Steps {
    /// Fitted to what is in view, from the nearest of it to the furthest.
    fn of((nearest, furthest): (f32, f32), focus: Option<f32>, before: Option<Self>) -> Self {
        let before = before.filter(|it| it.lens.is_none());
        let close = Self::close(focus, before);
        let near = close.unwrap_or_else(|| below(nearest.max(1.0), before.filter(|it| it.close.is_none()).map(|it| it.near)));
        Self { near, far: above(furthest.max(near * 1.1), before.map(|it| it.far)), close, lens: None }
    }

    /// As they always are while somebody plays, in a world that ends `furthest` from there.
    fn playing(furthest: f32, focus: Option<f32>, fov: f32, before: Option<Self>) -> Self {
        let before = before.filter(|it| it.lens.is_some());
        let wide = above((0.5 * fov).tan() / LENS, before.and_then(|it| it.lens).map(|it| it / LENS));
        let far = above(furthest.max(1.1 * ENDS[CASCADES - 2]), before.map(|it| it.far));
        Self { near: NEAR, far, close: Self::close(focus, before), lens: Some(wide * LENS) }
    }

    fn close(focus: Option<f32>, before: Option<Self>) -> Option<f32> {
        focus.map(|it| above(1.5 * it.max(NEAR), before.and_then(|it| it.close))).filter(|it| *it < CLOSE)
    }

    /// How many of the maps are used.
    fn used(&self) -> usize {
        if self.lens.is_some() { CASCADES } else { FITTED }
    }

    /// How far ahead of the camera a map reaches.
    fn end(&self, index: usize) -> f32 {
        if self.lens.is_some() {
            return self.close.filter(|_| index == 0).unwrap_or_else(|| ENDS.get(index).copied().unwrap_or(self.far));
        }
        // What a lens is focused on has the first one, and the others share what is behind that.
        let first = usize::from(self.close.is_some());
        let share = (index + 1 - first) as f32 / (FITTED - first) as f32;
        let even = self.near + (self.far - self.near) * share;
        let by_ratio = self.near * (self.far / self.near).powf(share);
        // Mostly by ratio, so that even the shadows of leaves are sharp up close.
        even + (by_ratio - even) * 0.98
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
/// maps are `room` times wider than they have to be, and those that nobody uses hold nothing.
#[cfg(test)]
pub fn cascades(
    camera: &Camera,
    aspect: f32,
    sun: Vec3,
    range: (f32, f32),
    focus: Option<f32>,
    room: f32,
) -> [Cascade; CASCADES] {
    laid(camera, aspect, sun, Steps::of(range, focus, None), [[0.0; 2]; 2], room)
}

/// `lines` is where the texels of the finest maps lie, and those of the others: see [`Turns::lines`].
fn laid(camera: &Camera, aspect: f32, sun: Vec3, steps: Steps, lines: [[f64; 2]; 2], room: f32) -> [Cascade; CASCADES] {
    let spread = steps.lens.unwrap_or_else(|| (camera.fov * 0.5).tan()).powi(2) * (1.0 + aspect * aspect);
    let turn = turned(sun);
    let sides = sides(&turn);
    let mut start = if steps.close.is_some() { NEAR } else { steps.near };
    let anchored = if steps.lens.is_some() { 1 } else { ANCHORED };
    std::array::from_fn(|index| {
        if index >= steps.used() {
            return Cascade::UNUSED;
        }
        let end = steps.end(index);

        // The smallest sphere around this part of the view. A sphere keeps its
        // size when the camera turns.
        let ahead = (0.5 * (start + end) * (1.0 + spread)).min(end);
        let radius = ((end - ahead).powi(2) + end * end * spread).sqrt();
        let radius = if index < PATIENT { radius } else { radius * room };
        let radius = radius.max(least(camera.eye));
        start = OVERLAP * end;

        // Moving in whole texels keeps the edges of shadows still. It takes more digits than the
        // GPU has: kilometres from the middle of the island they are a part of a millimetre apart.
        let texel = 2.0 * f64::from(radius) / f64::from(SHADOW_SIZE);
        let centre = camera.eye + camera.forward() * ahead;
        let whole = |axis: usize| {
            let line = lines[usize::from(index >= anchored)][axis];
            line + ((sides[axis].dot(centre.as_dvec3()) - line) / texel).round() * texel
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
            last: f32::from(index + 1 == steps.used()),
            _pad: 0.0,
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
pub(crate) mod tests {
    use glam::vec4;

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
        let fitted = cascades(&camera, ASPECT, sun, (3.0, 2000.0), None, 1.0);
        let playing = laid(&camera, ASPECT, sun, Steps::playing(6000.0, None, camera.fov, None), [[0.0; 2]; 2], ROOM);
        for (cascades, used, begins, ends) in [(fitted, FITTED, 3.0, 2000.0), (playing, CASCADES, NEAR, 6000.0)] {
            let mut start = begins;
            for (index, cascade) in cascades[..used].iter().enumerate() {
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
                // The next one has to be there where this one begins to give way to it.
                start = cascade.gives_way();
                assert_eq!(cascade.last, f32::from(index + 1 == used));
            }
            assert!(cascades[used - 1].end >= ends);
            assert!(cascades[0].texel < 0.1, "near shadows are sharp");
        }
    }

    /// Looking around, aiming and driving fast: no edge of a shadow may move for that, and nothing
    /// may lose its own.
    #[test]
    fn in_play_the_shadow_maps_stay_as_wide_wherever_somebody_looks() {
        let sun = vec3(0.6, 0.5, 0.3).normalize();
        let mut turns = Turns::default();
        let mut camera = camera();
        let mut first = None;
        for frame in 0..400 {
            let wave = (0.05 * frame as f32).sin();
            camera.turn(glam::vec2(0.03, 0.01 * wave));
            camera.fov = 0.925 + 0.125 * wave;
            let maps = turns.next((&camera, 1.6), sun, (1.0 + 30.0 * wave * wave, 6000.0), None, (true, true), None).0;
            let now = maps.map(|it| (it.texel, it.end));
            assert_eq!(*first.get_or_insert(now), now, "{frame}");
        }
    }

    /// Drives through a bend faster and faster, and looks at every frame.
    #[test]
    fn far_shadow_maps_take_turns_and_still_cover_the_view() {
        let sun = vec3(0.6, 0.5, 0.3).normalize();
        let mut turns = Turns::default();
        let mut camera = camera();
        let mut before = [true; CASCADES];
        for frame in 0..60 {
            let (all, drawn) = turns.next((&camera, ASPECT), sun, (3.0, 6000.0), None, (true, true), None);
            assert!(drawn[..PATIENT].iter().all(|&it| it), "what is near is always drawn");
            for index in PATIENT..CASCADES {
                assert!(all[index].holds(&camera, ASPECT, (all[index - 1].gives_way(), all[index].end)), "{frame}: {index}");
                assert!(drawn[index] || before[index], "none waits twice in a row");
            }
            let waiting = drawn.iter().filter(|it| !**it).count();
            assert!(frame < 1 || (1..=2).contains(&waiting), "{frame}: {waiting} of them wait");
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
        let mut next = |camera: &Camera, sun, mode| turns.next((camera, ASPECT), sun, (3.0, 6000.0), None, mode, None).1;
        let play = (true, true);
        assert_eq!(next(&camera, sun, play), all);
        assert_ne!(next(&camera, sun, play), all);
        for _ in 0..4 {
            camera.turn(glam::vec2(1.2, 0.0));
            assert_eq!(next(&camera, sun, play), all);
        }
        assert_ne!(next(&camera, sun, play), all);
        assert_eq!(next(&camera, vec3(0.5, 0.6, 0.3).normalize(), play), all);
        assert_eq!(next(&camera, sun, (true, false)), all, "a picture that stands on its own has them all");
        let fitted = std::array::from_fn(|index| index < FITTED);
        assert_eq!(next(&camera, sun, (false, true)), fitted, "the editor and films draw all that they use");
    }

    #[test]
    fn a_face_in_focus_gets_a_shadow_map_for_itself() {
        let sun = vec3(0.6, 0.5, 0.3).normalize();
        let camera = Camera { fov: 0.4, ..camera() };
        let maps = cascades(&camera, ASPECT, sun, (3.0, 2000.0), Some(0.9), 1.0);
        assert!(maps[0].texel < 0.002, "{} m", maps[0].texel);
        assert!(maps[0].holds(&camera, ASPECT, (0.6, 1.2)), "all of the head is on it");
        assert!(maps[..FITTED].is_sorted_by(|a, b| a.end < b.end) && maps[FITTED - 1].end >= 2000.0, "the others cover the rest");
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
        let most = |plays: bool, company: bool, moves: bool| {
            let (mut turns, mut before, mut most) = (Turns::default(), None, 0.0_f32);
            for frame in 0..240 {
                let place = car(frame);
                let mut camera = Camera { eye: if moves { place } else { begin } + vec3(0.4, 1.3, 2.1), ..camera() };
                camera.fov = 0.32;
                // The ground is not quite level.
                let nearest = 2.0 + 0.05 * (0.3 * frame as f32).sin();
                let maps = turns.next((&camera, 2.39), sun(frame), (nearest, 2000.0), Some(0.9), (plays, true), company.then_some(place)).0;
                let now = within(&maps[0], if moves { place } else { begin } + vec3(0.3, 1.0, 0.2));
                if let Some(before) = before.replace(now).filter(|_| frame > 2) {
                    most = most.max(slides(before, now));
                }
            }
            most
        };
        for plays in [false, true] {
            let most = |company, moves| most(plays, company, moves);
            // As the GPU computes it. Less than a quarter of a texel is lost in the soft edges.
            assert!(most(true, true) < 0.25, "{} of a texel from frame to frame", most(true, true));
            assert!(most(false, true) > 0.3, "without that it flickers");
            // Beside the road it is the ground that does not move.
            assert!(most(true, false) < 0.25, "{} of a texel beside the road", most(true, false));
        }
    }

    #[test]
    fn shadows_keep_still_on_the_ground_while_the_day_goes_by() {
        // In Play a minute takes two seconds. The sun moves the fastest where it rises, and the further it
        // gets between two frames the fewer of them there are.
        let sun = |frame: usize| {
            let seconds = frame as f32 / 25.0;
            studio_core::Sun { azimuth: 97.0 + 0.115 * seconds, elevation: 4.0 + 0.135 * seconds }.direction()
        };
        for walks in [vec3(0.05, 0.002, -0.03), Vec3::ZERO] {
            let (mut turns, mut before) = (Turns::default(), None::<[Cascade; CASCADES]>);
            let mut most = [0.0_f32; CASCADES];
            for frame in 0..500 {
                let camera = Camera { eye: vec3(-1470.0, 6.0, 1690.0) + walks * frame as f32, ..camera() };
                let maps = turns.next((&camera, 1.6), sun(frame), (NEAR, 6000.0), None, (true, true), None).0;
                for (index, before) in before.replace(maps).into_iter().flatten().enumerate() {
                    // As far away as a map reaches, on the ground.
                    let reach = 0.7 * maps[index].end;
                    let place = camera.eye + (camera.forward() * vec3(1.0, 0.0, 1.0)).normalize() * reach - Vec3::Y * 1.6;
                    most[index] = most[index].max(slides(within(&before, place), within(&maps[index], place)));
                }
            }
            // Less than a quarter of a texel is lost in the soft edges.
            assert!(most.iter().all(|it| *it < 0.25), "{most:?} of a texel from frame to frame");
        }
    }

    /// What a shader answers to each of these questions: `answer` in its source turns one into the other.
    pub(crate) fn answers(source: &str, uniforms: &FrameUniforms, questions: &[Vec4]) -> Vec<Vec4> {
        const ASK: &str = "
            @group(0) @binding(1) var<storage, read_write> asked: array<vec4f>;
            @compute @workgroup_size(64)
            fn ask(@builtin(global_invocation_id) id: vec3u) {
                if id.x < arrayLength(&asked) {
                    asked[id.x] = answer(asked[id.x]);
                }
            }";
        let gpu = studio_core::Gpu::open().expect("these tests need a GPU");
        use wgpu::BufferUsages as Usages;
        let size = size_of_val(questions) as u64;
        let buffer = |size, usage| {
            let usage = usage | Usages::COPY_DST;
            gpu.device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false })
        };
        let (frame, list) = (buffer(size_of::<FrameUniforms>() as u64, Usages::UNIFORM), buffer(size, Usages::STORAGE | Usages::COPY_SRC));
        let copy = buffer(size, Usages::MAP_READ);
        gpu.queue.write_buffer(&frame, 0, bytemuck::bytes_of(uniforms));
        gpu.queue.write_buffer(&list, 0, bytemuck::cast_slice(questions));
        let source = wgsl!("shaders/frame.wgsl") + source + ASK;
        let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(source.into()) });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let entries = [entry(0, wgpu::BufferBindingType::Uniform), entry(1, wgpu::BufferBindingType::Storage { read_only: false })];
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &entries });
        let groups = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipeline = gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: Some(&groups),
            module: &module,
            entry_point: Some("ask"),
            compilation_options: Default::default(),
            cache: None,
        });
        let entries = [(0, &frame), (1, &list)].map(|(binding, it)| wgpu::BindGroupEntry { binding, resource: it.as_entire_binding() });
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &layout, entries: &entries });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(questions.len().div_ceil(64) as u32, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&list, 0, &copy, 0, size);
        encoder.map_buffer_on_submit(&copy, wgpu::MapMode::Read, .., |result| result.unwrap());
        gpu.queue.submit([encoder.finish()]);
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        bytemuck::pod_collect_to_vec(&copy.get_mapped_range(..).unwrap())
    }

    /// Leaves ask the shader how the wind is where they are, and the sound of them asks studio-core.
    #[test]
    fn the_wind_of_the_shaders_is_that_of_the_game() {
        let wind = studio_core::Wind::at(4321.0, 0.4);
        let uniforms = FrameUniforms {
            wind: vec4(wind.way.x, wind.way.y, wind.speed, 0.0),
            gone: vec4(wind.gone.x, wind.gone.y, 0.0, 0.0),
            ..Zeroable::zeroed()
        };
        // All over the island.
        let places: Vec<Vec4> = (0..64).map(|it| vec4(137.0 * it as f32 - 4000.0, 0.0, 3000.0 - 61.0 * it as f32, 0.0)).collect();
        let source = wgsl!("shaders/wind.wgsl") + "fn answer(it: vec4f) -> vec4f { return vec4f(it.xyz, wind_at(it.xz)); }";
        for it in answers(&source, &uniforms, &places) {
            let here = wind.here(glam::vec2(it.x, it.z));
            assert!((it.w - here).abs() < 0.02 && here > 0.0, "{} m/s in the shader and {here} in the game", it.w);
        }
    }

    /// Flags, washing and poles of bamboo: whatever is held stays there, and cloth does not get longer.
    #[test]
    fn what_hangs_or_flies_stays_where_it_is_held() {
        // Asked for: how far it is from there in steps of 3 cm, how it is held, and how much sky it sees. It faces
        // north. Told: how far it has moved, how far it is from what holds it then, and how far that is down the wind.
        const ANSWER: &str = "
            fn answer(it: vec4f) -> vec4f {
                let holds = vec3f(1150.0, 5.0, -2240.0);
                let far = it.x * HELD_STEP;
                let flag = it.y == f32(FLIES);
                let there = holds + select(vec3f(0.0, -far, 0.0), vec3f(-far, 0.0, 0.0), flag);
                let now = hung(there, vec3f(0.0, 0.0, -1.0), it.z, vec2u(it.xy), true);
                let along = now.place - holds;
                return vec4f(distance(now.place, there), length(along), dot(along.xz, frame.wind.xy), length(now.normal));
            }";
        let [hangs, flies, bends] = [1.0, 2.0, 3.0];
        for time in [0.0, 5.0, 12.3, 23.0, 50.7] {
            let wind = studio_core::Wind::at(time, 0.0);
            let uniforms = FrameUniforms {
                time,
                wind: vec4(wind.way.x, wind.way.y, wind.speed, 0.0),
                gone: vec4(wind.gone.x, wind.gone.y, 0.0, 0.0),
                ..Zeroable::zeroed()
            };
            let ask = [
                vec4(0.0, hangs, 1.0, 0.0),
                vec4(0.0, flies, 1.0, 0.0),
                vec4(0.0, bends, 1.0, 0.0),
                vec4(34.0, hangs, -0.5, 0.0),
                vec4(34.0, hangs, 0.9, 0.0),
                vec4(40.0, flies, 0.9, 0.0),
            ];
            let source = wgsl!("shaders/wind.wgsl", "shaders/hung.wgsl") + ANSWER;
            let told = answers(&source, &uniforms, &ask);
            assert!(told[..4].iter().all(|it| it.x < 1e-3), "what is held, or in a room, moves after {time} s: {told:?}");
            assert!(told.iter().all(|it| (it.w - 1.0).abs() < 1e-3), "{told:?}");
            let [washing, flag] = [told[4], told[5]];
            assert!((0.005..0.5).contains(&washing.x) && (washing.y - 1.02).abs() < 0.08, "washing after {time} s: {washing}");
            assert!((flag.y - 1.2).abs() < 0.12 && flag.z > 0.0, "a flag after {time} s: {flag}");
        }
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
