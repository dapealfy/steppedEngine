//! He claps his hands, wherever he sits or stands.

use std::f32::consts::TAU;

use glam::{Mat3, Quat, Vec3, vec3};
use studio_assets::people::Posture;

use super::Body;

/// So many times in a second.
const FAST: f32 = 3.5;
/// Where his left wrist is from the lower end of his neck while his palms meet, and so much further aside it is in between.
const WRIST: Vec3 = vec3(0.030, -0.200, 0.290);
const APART: f32 = 0.115;
/// Which way the fingers of that hand and its palm point, and where that elbow is.
const FINGERS: Vec3 = vec3(-0.22, 0.62, 0.75);
const PALM: Vec3 = vec3(-1.0, 0.0, -0.10);
const ELBOW: Vec3 = vec3(0.85, -0.52, -0.05);
/// So far his fingers are stretched out for it, from 0 to 1.
const FLAT: f32 = 0.7;

/// How a hand is turned whose fingers point there, and whose palm that way.
fn turned(fingers: Vec3, palm: Vec3) -> Quat {
    let fingers = fingers.normalize();
    let palm = palm.reject_from(fingers).normalize();
    Quat::from_mat3(&Mat3::from_cols(fingers.cross(palm), fingers, palm))
}

impl Body {
    /// Brings his hands to where they are at that time in seconds while he claps, as far as `share` says.
    pub(crate) fn claps(&self, pose: &mut Posture, time: f32, share: f32) {
        let Some(upper) = self.upper.as_ref().filter(|_| share > 0.0) else { return };
        let placed = self.rig.standing(pose);
        let neck = placed[upper.spine[3]].place;
        let apart = 0.5 - 0.5 * (TAU * FAST * time).cos();
        let mut far = pose.clone();
        for (side, left) in [1.0, -1.0].into_iter().enumerate() {
            let (arm, own) = (upper.arms[side], vec3(left, 1.0, 1.0));
            let (Some((_, holds)), Some(knuckle)) = (self.phone_at_rest(side), upper.knuckles[side]) else { return };
            // Whatever a hand holds lies on its palm.
            let rests = turned(upper.rest(knuckle).place - upper.rest(arm[2]).place, holds * Vec3::Z);
            let turn = turned(FINGERS * own, PALM * own) * rests.inverse();
            let wrist = neck + (WRIST + Vec3::X * APART * apart) * own;
            upper.lay(&mut far, &placed, arm, wrist, ELBOW * own, (turn, 1.0));
        }
        for bone in upper.arms.into_iter().flatten() {
            pose.turns[bone] = pose.turns[bone].slerp(far.turns[bone], share).normalize();
        }
        for (bone, it) in self.rig.bones.iter().enumerate() {
            let is_finger = ["LeftHand", "RightHand"].iter().any(|hand| it.name.len() > hand.len() && it.name.starts_with(hand));
            if is_finger {
                pose.turns[bone] = pose.turns[bone].slerp(it.rest.turn, FLAT * share).normalize();
            }
        }
    }
}
