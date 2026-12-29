//! A long gun in both of his hands. It lies across him while he stands and walks, goes up in front of his chest as he
//! runs, and its butt lies in his shoulder as he aims. The gun comes first, and both of his hands hold on to it
//! wherever it is, so that it never floats beside one of them.

use glam::{Mat3, Quat, Vec3, vec3};
use studio_assets::people::{Joint, Posture};

use super::Body;
use super::armed::{Armed, fist_on, left_on};
use crate::arms::Arm;
use crate::door::ease;

/// Where his right hand holds it, and the middle of its butt, in its own frame.
const GRIP: Vec3 = vec3(0.0, -0.004, -0.262);
const BUTT: Vec3 = vec3(0.0, -0.040, -0.597);
/// Where his hand takes it when it hangs on his back.
const TAKES: Vec3 = vec3(0.0, 0.0, 0.160);
/// Where that butt lies as he aims, seen from the joint of his right shoulder, and how far a kick pushes it into that.
const SHOULDERS: Vec3 = vec3(0.045, 0.080, 0.070);
const GIVES: f32 = 0.4;
/// Which way his elbows go meanwhile, the left one first.
const AIMS: [Vec3; 2] = [vec3(0.35, -1.0, 0.0), vec3(-1.0, -0.7, -0.2)];
/// It turns with his chest, but only so much of that.
const GOES_ALONG: f32 = 0.75;
/// How far his head bends over to its stock, to the side and ahead, in radians.
const CHEEK: (f32, f32) = (0.42, 0.34);

/// Which way his elbows go as long as he does nothing with it: down beside him.
const BESIDE_HIM: [Vec3; 2] = [vec3(0.7, -0.8, -0.3), vec3(-0.8, -0.6, -0.5)];

/// How he has it in his hands: where his right hand is, how the gun lies there, and which way his elbows go, the left
/// one first.
#[derive(Clone, Copy, Debug)]
struct Hold {
    grip: Vec3,
    turn: Quat,
    elbows: [Vec3; 2],
}

impl Hold {
    /// Its muzzle points there and its sights look up that way, all in the frame of somebody who stands upright.
    fn new(grip: Vec3, muzzle: Vec3, sights: Vec3, elbows: [Vec3; 2]) -> Self {
        let along = muzzle.normalize();
        let up = sights.reject_from(along).normalize();
        Self { grip, turn: Quat::from_mat3(&Mat3::from_cols(up.cross(along), up, along)), elbows }
    }

    /// While he stands and walks: across his belly, down to the left.
    fn carries() -> Self {
        Self::new(vec3(-0.165, 1.055, 0.175), vec3(0.90, -0.20, 0.39), vec3(0.0, 0.93, 0.35), BESIDE_HIM)
    }

    /// While he runs: in front of his chest, its muzzle up beside his left shoulder.
    fn runs() -> Self {
        Self::new(vec3(-0.13, 1.08, 0.21), vec3(0.70, 0.62, 0.36), vec3(-0.5, 0.8, 0.3), BESIDE_HIM)
    }

    /// While he puts shells into it: its butt under his arm and its box turned to his left hand.
    fn loads() -> Self {
        Self::new(vec3(-0.13, 1.16, 0.24), vec3(0.45, 0.20, 0.87), vec3(-0.55, 0.83, 0.0), [vec3(0.6, -1.0, -0.2), BESIDE_HIM[1]])
    }

    /// On his back, as [`crate::figure::slung`] draws it.
    fn slung() -> Self {
        let turn = Self::new(Vec3::ZERO, vec3(-0.50, 0.91, 0.0), vec3(0.91, 0.50, 0.0), [Vec3::ZERO; 2]).turn;
        Self { grip: vec3(-0.075, 1.362, -0.214) + turn * GRIP, turn, elbows: [BESIDE_HIM[0], vec3(-0.6, 0.6, 0.5)] }
    }

    /// Beside his right shoulder, on the way from his back to the front of him.
    fn beside() -> Self {
        Self::new(vec3(-0.30, 1.12, 0.06), vec3(-0.05, 0.97, 0.22), vec3(0.0, 0.2, -1.0), [BESIDE_HIM[0], vec3(-0.8, 0.0, -0.5)])
    }

    fn toward(self, other: Self, share: f32) -> Self {
        let elbows = [0, 1].map(|side| self.elbows[side].lerp(other.elbows[side], share));
        Self { grip: self.grip.lerp(other.grip, share), turn: self.turn.slerp(other.turn, share), elbows }
    }

    /// The same for somebody who has moved like that since he stood upright.
    fn moved(self, by: Joint) -> Self {
        Self { grip: by.place + by.turn * self.grip, turn: by.turn * self.turn, elbows: self.elbows.map(|it| by.turn * it) }
    }

    fn gun(&self) -> Joint {
        Joint { turn: self.turn, place: self.grip - self.turn * GRIP }
    }
}

impl Body {
    /// How his chest has moved since he stood upright, though it turns only `share` as much as that.
    fn upright(&self, placed: &[Joint], share: f32) -> Option<Joint> {
        let upper = self.upper.as_ref()?;
        let chest = upper.spine[2];
        let (now, rest) = (placed[chest], upper.rest(chest));
        let turn = Quat::IDENTITY.slerp(now.turn * rest.turn.inverse(), share);
        Some(Joint { turn, place: now.place - turn * rest.place })
    }

    /// Where his right hand takes it from his back, over his shoulder: the place and how his fist lies there, and which
    /// way his elbow goes.
    pub(super) fn over_his_shoulder(&self, placed: &[Joint]) -> Option<((Vec3, Quat), Vec3)> {
        let hold = Hold::slung().moved(self.upright(placed, 1.0)?);
        let gun = hold.gun();
        let lies = fist_on(Arm::Banteng).to_scale_rotation_translation().1;
        Some(((gun.place + gun.turn * TAKES, gun.turn * lies), hold.elbows[1]))
    }

    /// Brings both of his hands to it, wherever it is by now, and his cheek to its stock as he aims. Returns how the
    /// gun lies there.
    pub(super) fn shoulders(&self, pose: &mut Posture, placed: &[Joint], it: &Armed) -> Option<Joint> {
        let upper = self.upper.as_ref()?;
        let raised = ease(0.0, 1.0, it.raised);
        let runs = ease(0.10, 0.80, self.run);
        let own = self.upright(placed, GOES_ALONG)?;
        let calm = Hold::carries().toward(Hold::runs(), runs).moved(own);
        let aims = Quat::from_rotation_y(it.way.x) * Quat::from_rotation_x(-it.way.y - it.kicks.y);
        let right = placed[upper.arms[1][0]].place;
        let butt = right + aims * (SHOULDERS - GIVES * it.kicks.x * Vec3::Z);
        let aimed = Hold { grip: butt + aims * (GRIP - BUTT), turn: aims, elbows: AIMS.map(|it| aims * it) };
        let hold = calm.toward(aimed.toward(Hold::loads().moved(own), it.loads), raised);
        // From his back past his shoulder to the front of him, or back there.
        let back = self.grasps.reaches;
        let (passes, hangs) = (ease(0.0, 0.55, back), ease(0.45, 1.0, back));
        let hold = hold.toward(Hold::beside().moved(own), passes).toward(Hold::slung().moved(self.upright(placed, 1.0)?), hangs);
        let gun = hold.gun();
        self.cheek_to_stock(pose, placed, aims, raised * (1.0 - it.loads));
        let lies = fist_on(it.arm).to_scale_rotation_translation().1;
        self.clasp_so(pose, 1, (gun.place + gun.turn * GRIP.lerp(TAKES, hangs), gun.turn * lies), hold.elbows[1], 1.0);
        // His left hand is at its front, or puts something into it, or takes that from his belt.
        let on = left_on(it.arm);
        let (at, lies) = (gun.place + gun.turn * on.0.lerp(it.left, it.leaves), gun.turn * on.1);
        let there = (at.lerp(self.at_hip(), it.hip), lies.slerp(self.at_belt(), it.hip));
        self.clasp_so(pose, 0, there, hold.elbows[0], 1.0 - ease(0.1, 0.7, back));
        Some(gun)
    }

    /// Bends his head over to where he looks along its barrel, as far as `share` says.
    fn cheek_to_stock(&self, pose: &mut Posture, placed: &[Joint], aims: Quat, share: f32) {
        let Some(upper) = self.upper.as_ref().filter(|_| share > 0.0) else { return };
        let [_, _, _, neck, head] = upper.spine;
        let rolls = Quat::from_axis_angle(aims * Vec3::Z, 0.5 * share * CHEEK.0);
        let bows = |by: f32| Quat::from_axis_angle(aims * Vec3::X, share * by);
        // His neck goes ahead, and his head stays level on it.
        for (bone, by) in [(neck, rolls * bows(CHEEK.1)), (head, rolls * bows(-CHEEK.1))] {
            let parent = self.rig.bones[bone].parent.map_or(Quat::IDENTITY, |it| placed[it].turn);
            pose.turns[bone] = parent.inverse() * by * parent * pose.turns[bone];
        }
    }
}
