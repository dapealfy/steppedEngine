//! A fishing rod in his hands. The right one holds it where the reel sits, and the left one lies on the
//! handle in front of that, turns the reel, or holds up what he has caught. The rest of him goes on
//! standing as he did. And his right hand alone, while he only carries something in it.

use glam::{Mat3, Mat4, Quat, Vec3, vec3};
use studio_assets::people::{Joint, Posture};
use studio_town::fish::{CRANK, TURNS};

use super::Body;
use crate::arms::Class;

/// Where his right elbow is with it: down, and a little away from him. The left one is its mirror image.
const ELBOW: Vec3 = vec3(-0.50, -1.0, -0.30);
/// From his right hand to his left one along the rod, in metres.
const AHEAD: f32 = 0.145;
/// How far the joints of a finger bend around something as thick as a handle, from the knuckle on, and
/// those of the thumb, in radians.
const CLOSES: [f32; 3] = [1.05, 1.25, 0.70];
const THUMB: f32 = 0.45;
/// How far his forefinger does while it lies on a trigger.
const ON_TRIGGER: [f32; 3] = [0.42, 0.85, 0.55];

/// How he holds it, in his own frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Angling {
    /// How far his left arm and his right one are at it, from 0 to 1.
    pub arms: [f32; 2],
    /// Where his right fist is, and which way the rod points from there.
    pub fist: Vec3,
    pub way: Vec3,
    /// How much of his left hand is at the handle of the reel, which has turned so far, in radians, and
    /// how much of it holds up a fish, and where. The rest of it lies on the rod.
    pub cranks: f32,
    pub turned: f32,
    pub raises: f32,
    pub prize: Vec3,
    /// How far his chest turns to the left and bows, in radians.
    pub twist: f32,
    pub bows: f32,
}

/// How he carries something in his right hand.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Grasp {
    /// How far his fingers are closed around it, from 0 to 1.
    pub closed: f32,
    /// How far that hand is at the bag at his hip, to take something out of it or put something in.
    pub reaches: f32,
    /// It is behind his shoulder instead, where his long gun hangs.
    pub over: bool,
    /// So much higher than it would hang he holds it, in metres.
    pub lifts: f32,
    /// How far something long in it points ahead of him, and not wherever his hand does.
    pub levels: f32,
}

/// Where his fist is at that bag, in his own frame, and which way something points that it takes out there.
const BAG: Vec3 = vec3(-0.27, 0.92, -0.08);
const POINTS: Vec3 = vec3(0.09, -0.43, 0.90);
/// Which way something long points while he carries it at his side.
const TRAILS: Vec3 = vec3(0.03, -0.20, 1.0);

/// How a hand is turned whose fist is closed around something that runs `along`, with the palm on the
/// side that `out` points away from.
pub(super) fn around(along: Vec3, out: Vec3) -> Quat {
    let along = along.normalize_or(Vec3::Y);
    let out = out.reject_from(along).normalize_or(along.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(along.cross(out), along, out))
}

impl Body {
    /// Towards the tips of the fingers of a hand at rest, towards its thumb, and out of its palm.
    fn hand_at_rest(&self, side: usize) -> Option<[Vec3; 3]> {
        let upper = self.upper.as_ref()?;
        let thumb = self.rig.bone(["LeftHandThumb1", "RightHandThumb1"][side])?;
        let [wrist, knuckle, thumb] = [upper.arms[side][2], upper.knuckles[side]?, thumb].map(|it| upper.rest(it).place);
        let fingers = (knuckle - wrist).normalize();
        let across = (thumb - wrist).reject_from(fingers).normalize();
        Some([fingers, across, if side == 0 { fingers.cross(across) } else { across.cross(fingers) }])
    }

    /// Where the middle of what a fist holds is from its wrist, and how that lies there, while the hand
    /// is at rest: y runs along it past the thumb, and z out of the palm.
    fn fist_at_rest(&self, side: usize) -> Option<(Vec3, Quat)> {
        let upper = self.upper.as_ref()?;
        let [fingers, across, out] = self.hand_at_rest(side)?;
        let long = upper.rest(upper.arms[side][2]).place.distance(upper.rest(upper.knuckles[side]?).place);
        // From the heel of the hand to the first joint of the forefinger.
        Some((0.86 * long * fingers + 0.026 * out, around(0.85 * across + 0.53 * fingers, out)))
    }

    /// The same where the bones are. Without any, it is where they were after the last step, in his own
    /// frame.
    pub(crate) fn fist(&self, joints: Option<&[Joint]>, side: usize) -> Option<Mat4> {
        let upper = self.upper.as_ref()?;
        let hand = upper.arms[side][2];
        let ((middle, lies), bone) = (self.fist_at_rest(side)?, joints.unwrap_or(&self.shown[1]).get(hand)?);
        let turned = bone.turn * upper.rest(hand).turn.inverse();
        Some(Mat4::from_rotation_translation(turned * lies, bone.place + turned * middle))
    }

    /// Where he would stand upright if his chest were where it is: for what hangs on his back.
    pub(crate) fn back(&self, joints: &[Joint]) -> Option<Mat4> {
        let upper = self.upper.as_ref()?;
        let chest = upper.spine[2];
        let (now, rest) = (joints.get(chest)?, upper.rest(chest));
        let turn = now.turn * rest.turn.inverse();
        Some(Mat4::from_rotation_translation(turn, now.place - turn * rest.place))
    }

    /// Brings his arms to where he holds the rod.
    pub(super) fn angle(&self, pose: &mut Posture, placed: &[Joint], it: &Angling) {
        let Some(upper) = self.upper.as_ref() else { return };
        let [_, low, chest, ..] = upper.spine;
        let moves = Quat::from_rotation_y(0.5 * it.twist) * Quat::from_rotation_x(0.5 * it.bows);
        for bone in [low, chest] {
            let parent = self.rig.bones[bone].parent.map_or(Quat::IDENTITY, |it| placed[it].turn);
            pose.turns[bone] = parent.inverse() * moves * parent * pose.turns[bone];
        }
        // Its reel hangs below it: the palm is on its right.
        self.clasp(pose, 1, (it.fist, around(it.way, Vec3::X)), it.arms[1]);
        let Some(rod) = self.fist(Some(&self.rig.standing(pose)), 1) else { return };
        let (_, lies, at) = rod.to_scale_rotation_translation();
        let [up, along, left] = [Vec3::X, Vec3::Y, Vec3::Z].map(|it| lies * it);
        let handle = (at + along * AHEAD, around(along, 0.6 * up - 0.8 * left));
        let knob = at - up * CRANK.x + left * CRANK.y + (along * it.turned.cos() + up * it.turned.sin()) * TURNS;
        let crank = (knob, around(vec3(0.1, 1.0, -0.2), vec3(-0.8, 0.0, -0.6)));
        let prize = (it.prize, around(vec3(0.15, 1.0, 0.10), vec3(-1.0, 0.0, -0.3)));
        let place = handle.0.lerp(crank.0, it.cranks).lerp(prize.0, it.raises);
        self.clasp(pose, 0, (place, handle.1.slerp(crank.1, it.cranks).slerp(prize.1, it.raises)), it.arms[0]);
    }

    /// Closes his right hand around what he carries, and brings it to his bag and back.
    pub(super) fn grasp(&self, pose: &mut Posture, placed: &[Joint]) {
        let Grasp { closed, reaches, over, lifts, levels } = self.grasps;
        if lifts.max(levels) > 1e-3
            && let Some(fist) = self.fist(Some(placed), 1)
        {
            let (_, lies, at) = fist.to_scale_rotation_translation();
            self.clasp(pose, 1, (at + Vec3::Y * lifts, lies.slerp(around(TRAILS, Vec3::X), levels)), 1.0);
        }
        let mut shut = pose.clone();
        self.closes(&mut shut, 1);
        for (now, there) in pose.turns.iter_mut().zip(&shut.turns) {
            *now = now.slerp(*there, closed).normalize();
        }
        match self.over_his_shoulder(placed).filter(|_| over) {
            Some((there, elbow)) => self.clasp_so(pose, 1, there, elbow, reaches),
            None => self.clasp(pose, 1, (BAG, around(POINTS, Vec3::X)), reaches),
        }
    }

    /// Brings one of his fists to something there that lies like that, as far as `share` says.
    pub(super) fn clasp(&self, pose: &mut Posture, side: usize, there: (Vec3, Quat), share: f32) {
        self.clasp_so(pose, side, there, ELBOW * vec3([-1.0, 1.0][side], 1.0, 1.0), share);
    }

    /// The same with its elbow that way.
    pub(super) fn clasp_so(&self, pose: &mut Posture, side: usize, (place, lies): (Vec3, Quat), elbow: Vec3, share: f32) {
        let Some((upper, own)) = self.upper.as_ref().zip(self.fist_at_rest(side)).filter(|_| share > 0.0) else { return };
        let turn = lies * own.1.inverse();
        let wrist = place - turn * own.0;
        let mut far = pose.clone();
        let placed = upper.shrugs(&mut far, &self.rig.standing(pose), side, wrist);
        upper.lay(&mut far, &placed, upper.arms[side], wrist, elbow, (turn, 1.0));
        self.closes(&mut far, side);
        for (now, there) in pose.turns.iter_mut().zip(&far.turns) {
            *now = now.slerp(*there, share).normalize();
        }
    }

    /// Closes a hand around something as thick as a handle.
    fn closes(&self, pose: &mut Posture, side: usize) {
        let Some((upper, [fingers, across, out])) = self.upper.as_ref().zip(self.hand_at_rest(side)) else { return };
        let bone = |finger: &str, joint: usize| self.rig.bone(&format!("{}Hand{finger}{joint}", ["Left", "Right"][side]));
        let mut bend = |bone: usize, by: Quat| {
            let parent = self.rig.bones[bone].parent.map_or(Quat::IDENTITY, |it| upper.rest(it).turn);
            pose.turns[bone] = parent.inverse() * by * upper.rest(bone).turn;
        };
        let shoots = side == 1 && self.armed.is_some_and(|it| it.arm.class() != Class::Grenade);
        for finger in ["Index", "Middle", "Ring", "Pinky"] {
            let closes = if shoots && finger == "Index" { ON_TRIGGER } else { CLOSES };
            for (joint, angle) in closes.into_iter().enumerate() {
                if let Some(bone) = bone(finger, joint + 1) {
                    bend(bone, Quat::from_axis_angle(fingers.cross(out), angle));
                }
            }
        }
        // The thumb comes around from the other side, and lies on the forefinger.
        let [Some(first), Some(second), Some(third)] = [1, 2, 3].map(|joint| bone("Thumb", joint)) else { return };
        let points = (upper.rest(second).place - upper.rest(first).place).normalize_or(across);
        let wanted = (0.62 * fingers + 0.18 * across + 0.76 * out).normalize();
        bend(first, Quat::from_rotation_arc(points, wanted));
        for it in [second, third] {
            bend(it, Quat::from_axis_angle(points.cross(fingers - across).normalize_or(out), THUMB));
        }
    }
}
