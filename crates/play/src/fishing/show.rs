//! What one sees of it: the rod in his hands and how it bends, the line, the float, and what he has
//! caught.

use std::f32::consts::PI;

use glam::{Mat3, Mat4, Quat, Vec3, Vec3Swizzles, vec3};
use studio_town::Mesh;
use studio_town::fish::{self, DRAWN, PUSHED, REEL, Rod};

use super::{Caught, Doing, Fishing, SHOWS, STOWS};
use crate::math::way_of;
use crate::water::{self, Dip};
use crate::{Mover, Play};

const COLOUR: [u8; 3] = [166, 30, 28];
/// The line is drawn so thick at least, in metres, and so much for every metre between it and whoever
/// looks at it. It would be thinner than anybody can see otherwise.
const THICK: (f32, f32) = (0.0011, 0.00072);
/// So is the float: so many times as large for every metre, between its own size and so many times that.
const LARGE: (f32, f32) = (0.13, 3.2);
/// The number of the float among all that is in the water.
const FLOAT: u32 = 0x3fff_fff0;

/// A rod that something bends: where his hand is at it, where it points there, and how far its end is
/// pulled aside.
struct Bent {
    at: Vec3,
    along: Vec3,
    bend: Vec3,
}

impl Bent {
    /// A place on it, so many metres from its butt.
    fn place(&self, metres: f32) -> Vec3 {
        let long = DRAWN - REEL;
        let far = ((metres - REEL) / long).max(0.0);
        // It doesn't get any longer.
        let less = 0.6 * self.bend.length_squared() / long * far.powi(3);
        self.at + self.along * (metres - REEL - less) + self.bend * far.powf(2.3)
    }
}

impl Caught {
    /// Where it is while it hangs from there by its mouth, with one side to `out`.
    pub(crate) fn hung(&self, mouth: Vec3, up: Vec3, out: Vec3) -> Mat4 {
        let (size, scale) = (self.fish().prop.size(), self.fish().size(self.kilos));
        let turn = Mat3::from_cols(out.cross(up), out, up);
        let nose = scale * vec3(0.0, 0.5 * size.y, 0.5 * size.z - 0.012);
        Mat4::from_scale_rotation_translation(Vec3::splat(scale), Quat::from_mat3(&turn), mouth - turn * nose)
    }
}

/// Draws the rod as short as it gets, in a fist that carries it.
pub(crate) fn pushed_together(mesh: &mut Mesh, fist: &Mat4) {
    let [up, along, left, at] = [fist.x_axis, fist.y_axis, fist.z_axis, fist.w_axis].map(|it| it.truncate());
    fish::rod(mesh, &Rod { spine: &|it| at + along * (it - REEL), below: -up, left, long: PUSHED, turned: 0.0, colour: COLOUR });
}

impl Fishing {
    /// How it is bent in a fist like that, while its line goes to the float.
    fn bent(&self, fist: &Mat4, float: Vec3) -> Bent {
        let [up, along, at] = [fist.x_axis, fist.y_axis, fist.w_axis].map(|it| it.truncate());
        let pulls = (float - at - along * (DRAWN - REEL)).reject_from(along).normalize_or_zero();
        Bent { at, along, bend: self.pull.now * pulls + self.whip.now * up - 0.02 * Vec3::Y.reject_from(along) }
    }

    /// Where its end is after the last step.
    pub(super) fn tip(&self, play: &Play) -> Vec3 {
        let (feet, facing) = (play.person.feet, play.person.facing);
        let fist = play.body.as_ref().and_then(|it| Some(it.frame(feet, facing) * it.fist(None, 1)?));
        fist.map_or(feet + way_of(facing) * 1.9 + Vec3::Y * 2.3, |it| self.bent(&it, self.float[1]).place(self.long))
    }

    /// Draws it, while his left fist and his right one are there.
    pub(crate) fn build(&mut self, play: &Play, fists: [Option<Mat4>; 2], mesh: &mut Mesh, movers: &mut Vec<Mover>) {
        let Some(fist) = fists[1].filter(|_| self.out) else {
            self.drawn = [None; 2];
            return;
        };
        let (share, eye) = (play.share(), play.view().eye);
        let mut float = self.float[0].lerp(self.float[1], share);
        let rod = self.bent(&fist, float);
        let [up, left] = [fist.x_axis, fist.z_axis].map(|it| it.truncate());
        let mut own = Mesh::default();
        fish::rod(&mut own, &Rod { spine: &|it| rod.place(it), below: -up, left, long: self.long, turned: self.turned, colour: COLOUR });
        Mover::show(&own, fist, &mut self.drawn[0], mesh, movers);
        if self.long < DRAWN {
            self.drawn[1] = None;
            return;
        }
        let tip = rod.place(DRAWN);
        let caught = match self.doing {
            Doing::Lifts(it) => Some((it, self.lands)),
            Doing::Shows(it) if self.since < SHOWS - 0.4 * STOWS => Some((it, fists[0].map_or(self.lands, |it| it.w_axis.truncate()))),
            _ => None,
        };
        let thread = |mesh: &mut Mesh, from: Vec3, to: Vec3, sags: f32| {
            let places: Vec<Vec3> = (0..=16).map(|it| it as f32 / 16.0).map(|it| from.lerp(to, it) - Vec3::Y * 4.0 * sags * it * (1.0 - it)).collect();
            fish::line(mesh, &places, [from, to].map(|it| THICK.0.max(THICK.1 * it.distance(eye))));
        };
        if let Some((caught, mouth)) = caught {
            float = mouth + (tip - mouth).normalize_or(Vec3::Y) * 0.42;
            thread(mesh, float, mouth, 0.0);
            let now = self.hangs(caught, mouth, float, play.person.shown(share).1);
            mesh.prop(caught.fish().prop, now, now);
        }
        let swims = matches!(self.doing, Doing::Waits | Doing::Bites | Doing::Reels(_));
        // While nothing pulls at it, it hangs through.
        let sags = if self.doing == Doing::Waits { 0.05 * tip.distance(float) * (1.0 - 12.0 * self.pull.now).clamp(0.2, 1.0) } else { 0.0 };
        let points = if swims { Vec3::Y + 0.25 * (tip - float).normalize_or(Vec3::Y) } else { tip - float };
        let size = (LARGE.0 * float.distance(eye)).clamp(1.0, LARGE.1);
        let stands = Mat4::from_scale_rotation_translation(Vec3::splat(size), Quat::from_rotation_arc(Vec3::Y, points.normalize_or(Vec3::Y)), float);
        thread(mesh, tip, stands.transform_point3(Vec3::Y * 0.14), sags);
        let mut own = Mesh::default();
        fish::float(&mut own);
        let mut there = Mesh::default();
        there.put(&own, stands);
        Mover::show(&there, stands, &mut self.drawn[1], mesh, movers);
    }

    /// A fish that hangs by its mouth from there, with one side to where he faces. It isn't dead yet.
    fn hangs(&self, caught: Caught, mouth: Vec3, from: Vec3, facing: f32) -> Mat4 {
        let lifts = matches!(self.doing, Doing::Lifts(_));
        let tired = if lifts { 1.0 } else { (-0.9 * self.since).exp() };
        let beats = tired * (15.0 * self.since).sin();
        let up = (if lifts { from - mouth } else { Vec3::Y }).normalize_or(Vec3::Y);
        let up = Quat::from_axis_angle(way_of(facing), 0.22 * beats) * up;
        let out = (Quat::from_axis_angle(up, 0.5 * tired * (11.0 * self.since + 0.5 * PI).cos()) * way_of(facing)).reject_from(up).normalize_or(Vec3::Z);
        caught.hung(mouth, up, out)
    }

    /// What the float does to the water.
    pub(crate) fn dip(&self, play: &Play) -> Option<Dip> {
        let swims = matches!(self.doing, Doing::Waits | Doing::Bites | Doing::Reels(_));
        let place = self.float[0].lerp(self.float[1], play.share());
        let near = place.xz().distance(play.person.feet.xz()) < 30.0;
        water::dip(FLOAT, &play.around.land, (place, Quat::IDENTITY), vec3(0.05, 0.058, 0.05), play.time).filter(|_| swims && near)
    }
}
