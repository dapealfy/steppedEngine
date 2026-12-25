//! The people in the mirrors of the night club. Mirrors show a picture of their room that
//! was taken when nobody was there (see club.wgsl). Whoever is there now is drawn a second
//! time on top of it, as seen by an eye that is as far behind the glass as the camera is
//! in front of it. Only the closest mirror shows them, and all that hang beside it.

use glam::{DMat4, DVec3, DVec4, Mat4, Vec2, Vec3, Vec4, vec2, vec4};
use studio_town::club::{Mirror, Part, ROOMS, Stand};

use crate::frame::{FrameUniforms, NEAR, Volume};

/// As many mirrors in one wall as light.wgsl has room for.
pub const PANES: usize = 3;
/// Whoever is further away than this does not see who is in a mirror, in metres.
const FURTHEST: f32 = 16.0;
/// What a mirror shows lies in front of its glass by this share of how far that is away,
/// so that one sees it.
const AHEAD: f64 = 0.002;
/// How much of their true depths things in a mirror keep. It has to be little, because
/// they must not cover what stands before the glass, but enough to tell an arm from the
/// chest behind it.
const DEEP: f64 = 0.05;
/// What is as far behind the glass as this lies right on it, in metres.
const BEHIND: f64 = 8.0;

/// How one sees people in a mirror.
pub struct Mirrored {
    /// Takes things to where the mirror shows them on the screen.
    view_projection: Mat4,
    /// The mirrored camera, and what mirrors it.
    eye: Vec3,
    turned: DMat4,
    /// What can be in the mirror at all.
    pub volume: Volume,
    /// The mirrors, in the axes of the club: which way they face, to the right and
    /// inwards, how far they are along that, and how many they are.
    pub wall: Vec4,
    /// The middle of each along the wall and upwards, and half of its size.
    pub panes: [Vec4; PANES],
}

impl Mirrored {
    /// For a camera in the world. `rooms` says which part of its picture shows each room.
    pub fn seen(mirrors: &[Mirror], stand: &Stand, eye: Vec3, view: &Mat4, rooms: &[Option<Part>; ROOMS]) -> Option<Self> {
        let (own, into) = (stand.own(eye), *view * stand.matrix());
        let shown = |it: &Mirror| -> Option<Part> { Part::around(&corners(it), &into)?.both(rooms[usize::from(it.room).min(ROOMS - 1)]?) };
        let near = |it: &&Mirror| it.faces.dot(own - it.middle) > 0.02 && it.middle.distance(own) < FURTHEST && shown(it).is_some();
        let first = mirrors.iter().filter(near).min_by(|a, b| a.middle.distance(own).total_cmp(&b.middle.distance(own)))?;
        let along = along(first.faces);
        let wall = first.faces.dot(first.middle);
        let beside = |it: &&Mirror| it.room == first.room && it.faces.dot(first.faces) > 0.999 && (first.faces.dot(it.middle) - wall).abs() < 0.01;
        let mut panes = [Vec4::ZERO; PANES];
        let mut part: Option<Part> = None;
        let mut count = 0;
        for (it, pane) in mirrors.iter().filter(beside).filter(|it| shown(it).is_some()).zip(&mut panes) {
            *pane = vec4(along.dot(it.middle), it.middle.y, 0.5 * it.wide, 0.5 * it.high);
            part = shown(it).map(|it| part.map_or(it, |before| before.either(it)));
            count += 1;
        }
        let part = part?;
        let normal = stand.right * first.faces.x + Vec3::Y * first.faces.y + stand.into * first.faces.z;
        let offset = normal.dot(stand.matrix().transform_point3(first.middle));
        let turned = reflection(normal, offset);
        Some(Self {
            view_projection: on_the_glass(&view.as_dmat4(), &turned, normal, offset).as_mat4(),
            eye: turned.transform_point3(eye.as_dvec3()).as_vec3(),
            turned,
            volume: Volume::new((only(part) * view.as_dmat4() * turned).as_mat4()),
            wall: vec4(first.faces.x, first.faces.z, wall, count as f32),
            panes,
        })
    }
}

impl Mirrored {
    /// What the mirrored camera of a frame is like.
    pub fn frame(&self, of: FrameUniforms) -> FrameUniforms {
        let way = |it: Vec3| self.turned.transform_vector3(it.as_dvec3()).as_vec3();
        FrameUniforms { view_projection: self.view_projection, eye: self.eye, right: way(of.right), up: way(of.up), forward: way(of.forward), ..of }
    }
}

/// Which way leads along a wall that faces there. Matches `in_a_mirror` in light.wgsl.
fn along(faces: Vec3) -> Vec3 {
    Vec3::new(faces.z, 0.0, -faces.x)
}

fn corners(it: &Mirror) -> [Vec3; 4] {
    let (across, up) = (0.5 * it.wide * along(it.faces), 0.5 * it.high * Vec3::Y);
    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| it.middle + across * x + up * y)
}

/// Swaps both sides of a plane.
fn reflection(normal: Vec3, offset: f32) -> DMat4 {
    let (n, c) = (normal.as_dvec3(), f64::from(offset));
    let turned = |axis: DVec3| (axis - 2.0 * n * n.dot(axis)).extend(0.0);
    DMat4::from_cols(turned(DVec3::X), turned(DVec3::Y), turned(DVec3::Z), (2.0 * c * n).extend(1.0))
}

/// Enlarges a part of the picture until it fills all of it.
fn only(part: Part) -> DMat4 {
    let (low, high): (Vec2, Vec2) = (part.low.max(vec2(-1.0, -1.0)), part.high.min(vec2(1.0, 1.0)));
    let (middle, half) = ((0.5 * (low + high)).as_dvec2(), (0.5 * (high - low)).max(vec2(1e-3, 1e-3)).as_dvec2());
    let (grows, shifts) = (1.0 / half, -middle / half);
    DMat4::from_cols(DVec4::new(grows.x, 0.0, 0.0, 0.0), DVec4::new(0.0, grows.y, 0.0, 0.0), DVec4::Z, DVec4::new(shifts.x, shifts.y, 0.0, 1.0))
}

/// The matrix of a camera for what it sees in a mirror. The depth of a place in the
/// picture is that of the glass there, and a little closer the closer the thing is.
fn on_the_glass(view: &DMat4, turned: &DMat4, normal: Vec3, offset: f32) -> DMat4 {
    // The plane of the glass as the screen has it: a x + b y + c z + d w = 0. That tells
    // the depth z of the glass wherever one looks.
    let plane = view.inverse().transpose() * normal.as_dvec3().extend(-f64::from(offset));
    let seen = *view * *turned;
    let [x, y, z, w] = [0, 1, 2, 3].map(|row| seen.row(row));
    let glass = (plane.x * x + plane.y * y + plane.w * w) / -plane.z;
    // The camera is as far in front of the glass as its mirrored eye is behind it.
    let away = -plane.z * f64::from(NEAR);
    let least = f64::from(NEAR) / (away.abs() + BEHIND);
    let depth = (1.0 + AHEAD) * glass + DEEP * (z - least * w);
    DMat4::from_cols(x, y, depth, w).transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Camera;
    use crate::frame::view_projection;
    use glam::vec3;

    fn mirror() -> (Mirror, Stand) {
        let stand = Stand { origin: vec3(-900.0, 9.7, 1465.0), right: vec3(0.352, 0.0, -0.936).normalize(), into: vec3(-0.936, 0.0, -0.352).normalize() };
        (Mirror { room: 6, middle: vec3(8.1, 2.05, 42.17), faces: Vec3::NEG_Z, wide: 1.1, high: 1.3 }, stand)
    }

    fn camera(stand: &Stand, eye: Vec3, target: Vec3) -> (Camera, Mat4) {
        let [eye, target] = [eye, target].map(|it| stand.matrix().transform_point3(it));
        let camera = Camera::looking_at(eye, target);
        (camera, view_projection(&camera, 1.5))
    }

    #[test]
    fn a_mirror_shows_what_is_in_front_of_it() {
        let (mirror, stand) = mirror();
        let (camera, view) = camera(&stand, vec3(9.4, 1.9, 39.0), vec3(8.1, 1.9, 42.0));
        let rooms = [Some(Part::ALL); ROOMS];
        let seen = Mirrored::seen(&[mirror], &stand, camera.eye, &view, &rooms).expect("one sees the mirror");
        assert_eq!(seen.wall.w, 1.0);
        let world = |own: Vec3| stand.matrix().transform_point3(own);
        // The nose of somebody half a metre away, as if it were half a metre behind.
        let nose = vec3(8.2, 1.7, 41.67);
        let behind = vec3(8.2, 1.7, 42.67);
        let [shown, real] = [seen.view_projection.project_point3(world(nose)), view.project_point3(world(behind))];
        assert!((shown.truncate() - real.truncate()).length() < 1e-3, "{shown} instead of {real}");
        // It covers the glass, and what is closer covers what is further away, but nothing
        // of it covers a tap that is 15 cm in front of the glass.
        let ray = (world(behind) - camera.eye).normalize();
        let normal = stand.right * mirror.faces.x + stand.into * mirror.faces.z;
        let far = normal.dot(world(mirror.middle) - camera.eye) / normal.dot(ray);
        let glass = view.project_point3(camera.eye + ray * far).z;
        let tap = view.project_point3(camera.eye + ray * (far - 0.15)).z;
        let further = |by: f32| world(nose) + (world(nose) - seen.eye).normalize() * by;
        let [ear, wall] = [0.10, 3.0].map(|it| seen.view_projection.project_point3(further(it)).z);
        assert!(tap > shown.z && shown.z > ear && ear > wall && wall > glass, "{tap} {} {ear} {wall} {glass}", shown.z);
        // Nobody sees people in a mirror from behind, or in one that is not in the picture.
        let from_behind = camera_of(&stand, vec3(8.0, 1.9, 45.0), vec3(8.1, 1.9, 42.0));
        assert!(Mirrored::seen(&[mirror], &stand, from_behind.0.eye, &from_behind.1, &rooms).is_none());
        let away = camera_of(&stand, vec3(9.4, 1.9, 39.0), vec3(9.4, 1.9, 30.0));
        assert!(Mirrored::seen(&[mirror], &stand, away.0.eye, &away.1, &rooms).is_none());
        // Whoever stands before the glass can be in it, but not somebody at the door.
        let around = |own: Vec3| {
            let at = world(own);
            seen.volume.touches(at - vec3(0.3, 0.9, 0.3), at + vec3(0.3, 0.9, 0.3))
        };
        assert!(around(vec3(8.1, 1.2, 41.3)));
        assert!(!around(vec3(12.8, 1.2, 38.0)));
    }

    fn camera_of(stand: &Stand, eye: Vec3, target: Vec3) -> (Camera, Mat4) {
        camera(stand, eye, target)
    }
}
