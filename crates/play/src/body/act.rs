//! The player's character in a recorded motion of the story, instead of on his own feet.

use glam::{Mat4, Quat, Vec3, Vec4, vec3};
use studio_assets::people::{Joint, Posture};

use super::Body;
use crate::crowd::{Looks, look_at};

/// So close to the middle of his head a hand is held to it, and so far away it is not, in metres.
const AT_FACE: (f32, f32) = (0.24, 0.32);

/// How he is drawn in it.
pub(crate) struct Acted {
    /// From his own frame into the world, and how every bone has moved since it was at rest.
    pub now: Mat4,
    pub bones: Vec<[Vec4; 2]>,
}

impl Body {
    /// Every bone of a posture in the world, whose own frame is `now`.
    fn joints(&self, pose: &Posture, now: Mat4) -> Vec<Joint> {
        let (_, turn, place) = now.to_scale_rotation_translation();
        let frame = Joint { turn, place };
        self.rig.standing(pose).into_iter().map(|it| frame.after(it)).collect()
    }

    /// Every bone as he stands or walks, whose own frame is `standing`.
    pub(crate) fn walks(&self, standing: Mat4) -> Vec<Joint> {
        let (_, turn, place) = standing.to_scale_rotation_translation();
        let frame = Joint { turn, place };
        self.shown[1].iter().map(|it| frame.after(*it)).collect()
    }

    /// Turns his head in a posture to something in the world, or back if there is nothing to
    /// look at. `looks` is how far it is turned already.
    pub(crate) fn gazes(&self, pose: &mut Posture, now: Mat4, target: Option<Vec3>, looks: &mut Looks, seconds: f32) {
        let Some(upper) = &self.upper else { return };
        let [_, _, chest, neck, head] = upper.spine;
        let placed = self.rig.standing(pose);
        let target = target.map(|it| now.inverse().transform_point3(it));
        look_at(&mut pose.turns, &placed, [chest, neck, head], target, looks, seconds);
        if !looks.are_aside() {
            return;
        }
        // A hand that he holds to his face goes along with it.
        let turned = self.rig.standing(pose);
        let ears = placed[head].place + placed[head].turn * upper.rest(head).turn.inverse() * vec3(0.0, 0.085, 0.02);
        for limb in upper.arms {
            let [shoulder, elbow, hand] = limb;
            let close = ((AT_FACE.1 - placed[hand].place.distance(ears)) / (AT_FACE.1 - AT_FACE.0)).clamp(0.0, 1.0);
            if close > 0.0 {
                let goes = turned[head].after(placed[head].inverse()).after(placed[hand]);
                let place = placed[hand].place.lerp(goes.place, close);
                let turn = placed[hand].turn.slerp(goes.turn, close) * upper.rest(hand).turn.inverse();
                let pole = placed[elbow].place - 0.5 * (placed[shoulder].place + placed[hand].place);
                upper.lay(pose, &turned, limb, place, pole, (turn, 1.0));
            }
        }
    }

    /// Where all his bones are in the world as he is drawn, which is known only from how far
    /// they have moved since they were at rest.
    pub(crate) fn joints_of(&self, (now, bones): &(Mat4, Vec<[Vec4; 2]>)) -> Vec<Joint> {
        let Some(upper) = &self.upper else { return Vec::new() };
        let (_, turn, place) = now.to_scale_rotation_translation();
        let frame = Joint { turn, place };
        let moved = bones.iter().enumerate().map(|(bone, [real, dual])| {
            let shift = 2.0 * (real.w * dual.truncate() - dual.w * real.truncate() + real.truncate().cross(dual.truncate()));
            frame.after(Joint { turn: Quat::from_vec4(*real), place: shift }).after(upper.rest(bone))
        });
        moved.collect()
    }

    /// Holds him like that in the frame `now`. Until `blend` is 1, something is left of how
    /// he was on his feet, where his frame was `standing`.
    pub(crate) fn acts(&self, pose: Posture, now: Mat4, standing: Mat4, blend: f32) -> Acted {
        let (now, bones) = self.finished(pose, now, standing, blend);
        Acted { now, bones }
    }

    /// Where his bones are in the world while he is held like that.
    pub(crate) fn placed(&self, pose: &Posture, now: Mat4) -> Vec<Joint> {
        self.joints(pose, now)
    }

    /// The bones that others ask for by name, such as `Head` and `RightHand`.
    pub(crate) fn bone(&self, name: &str) -> Option<usize> {
        self.rig.bone(name)
    }

    /// How deep one of his elbows is inside his own chest, if his bones are there.
    #[cfg(test)]
    pub(crate) fn elbow_inside(&self, joints: &[Joint]) -> f32 {
        let at = |name: &str| joints[self.rig.bone(name).unwrap()].place;
        elbow_inside(["LeftArm", "RightArm"].map(at), ["LeftForeArm", "RightForeArm"].map(at), at("Hips"))
    }

    #[cfg(test)]
    pub(crate) fn name_of(&self, bone: usize) -> &str {
        &self.rig.bones[bone].name
    }

    /// The middle of a phone in his left hand (0) or in his right one (1), with its screen
    /// along z and its upper end along y. `joints` are his bones in the world.
    pub(crate) fn grip(&self, joints: &[Joint], side: usize) -> Option<Mat4> {
        let hand = self.upper.as_ref()?.arms[side][2];
        let ((middle, turn), bone) = (self.phone_at_rest(side)?, joints.get(hand)?);
        // How the hand has turned since it was at rest.
        let turned = bone.turn * self.upper.as_ref()?.rest(hand).turn.inverse();
        Some(Mat4::from_rotation_translation(turned * turn, bone.place + turned * middle))
    }

    /// Where the middle of that phone is from the wrist, and how it lies there, while that hand
    /// is at rest.
    pub(super) fn phone_at_rest(&self, side: usize) -> Option<(Vec3, Quat)> {
        let upper = self.upper.as_ref()?;
        let (hand, knuckles) = (upper.arms[side][2], upper.knuckles[side]?);
        let thumb = self.rig.bone(["LeftHandThumb1", "RightHandThumb1"][side])?;
        let [wrist, knuckle, thumb] = [hand, knuckles, thumb].map(|it| upper.rest(it).place);
        // Towards the tips of the fingers, towards the thumb, and out of the palm.
        let fingers = (knuckle - wrist).normalize();
        let across = thumb - wrist;
        let across = (across - fingers * across.dot(fingers)).normalize();
        let out = if side == 0 { fingers.cross(across) } else { across.cross(fingers) };
        let up = fingers * 0.81 + across * 0.58;
        let middle = knuckle + fingers * 0.006 + across * 0.010 + out * 0.027;
        Some((middle - wrist, Quat::from_mat3(&glam::Mat3::from_cols(up.cross(out), up, out))))
    }

    /// Between his eyes.
    pub(crate) fn eyes(&self, joints: &[Joint]) -> Option<Vec3> {
        let head = self.upper.as_ref()?.spine[4];
        let rest = self.upper.as_ref()?.rest(head);
        let bone = joints.get(head)?;
        Some(bone.place + bone.turn * (rest.turn.inverse() * vec3(0.0, 0.085, 0.09)))
    }
}

/// How deep one of the elbows of somebody is inside their own chest, in metres. Below zero they are
/// both outside.
#[cfg(test)]
pub(crate) fn elbow_inside([left, right]: [Vec3; 2], elbows: [Vec3; 2], hips: Vec3) -> f32 {
    let middle = 0.5 * (left + right);
    let up = (middle - hips).normalize();
    let out = (left - right).reject_from(up).normalize();
    let size = left.distance(right) / 0.36;
    let deep = |elbow: Vec3| {
        let it = elbow - middle;
        let place = vec3(it.dot(out), it.dot(up) + 0.25 * size, it.dot(out.cross(up)));
        (vec3(0.15, 0.25, 0.12) * size - place.abs()).min_element()
    };
    deep(elbows[0]).max(deep(elbows[1]))
}
