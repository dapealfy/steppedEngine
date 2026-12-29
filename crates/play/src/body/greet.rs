//! A greeting: his right hand goes up with its palm to whoever he greets, and he nods. The rest
//! of him goes on standing or walking as he did.

use glam::{Mat3, Quat, Vec3, vec3};
use studio_assets::people::{Joint, Posture};

use super::Body;

/// Where his wrist is when the hand is up, from that shoulder, in his own frame: its x is his
/// left. And where the elbow is then: down, and a little away from him.
const RAISED: Vec3 = vec3(-0.07, 0.03, 0.29);
const ELBOW: Vec3 = vec3(-0.45, -1.0, -0.25);
/// Which way the fingers and the palm point then.
const FINGERS: Vec3 = vec3(0.08, 0.97, 0.23);
const PALM: Vec3 = vec3(0.10, -0.23, 0.97);
/// How far the fingers open for it, and how far his head goes down for a nod, in radians.
const OPENS: f32 = 0.75;
const NODS: f32 = 0.24;

impl Body {
    /// Raises his right hand and nods, each as far as `hails` says.
    pub(super) fn hail(&self, pose: &mut Posture, placed: &[Joint]) {
        let Some(upper) = self.upper.as_ref() else { return };
        let (raised, nods) = self.hails;
        let parent = |bone: usize| self.rig.bones[bone].parent.map_or(Quat::IDENTITY, |it| placed[it].turn);
        if nods != 0.0 {
            let [_, _, _, neck, head] = upper.spine;
            // Around the line from ear to ear, wherever he looks.
            let ears = placed[head].turn * self.back[head].turn * Vec3::X;
            for (bone, share) in [(neck, 0.4), (head, 0.6)] {
                let down = Quat::from_axis_angle(ears, share * nods * NODS);
                pose.turns[bone] = parent(bone).inverse() * down * parent(bone) * pose.turns[bone];
            }
        }
        let arm = upper.arms[1];
        let (Some(knuckles), Some(thumb)) = (upper.knuckles[1], self.rig.bone("RightHandThumb1")) else { return };
        if raised <= 0.0 {
            return;
        }
        // How the hand lies at rest: towards the thumb, along the fingers, and out of the palm.
        let [wrist, knuckle, thumb] = [arm[2], knuckles, thumb].map(|it| upper.rest(it).place);
        let fingers = (knuckle - wrist).normalize();
        let across = (thumb - wrist).reject_from(fingers).normalize();
        let rest = Mat3::from_cols(across, fingers, across.cross(fingers));
        let (fingers, palm) = (FINGERS.normalize(), PALM.reject_from(FINGERS).normalize());
        let turn = Quat::from_mat3(&Mat3::from_cols(fingers.cross(palm), fingers, palm)) * Quat::from_mat3(&rest).inverse();
        let mut up = pose.clone();
        upper.lay(&mut up, placed, arm, placed[arm[0]].place + RAISED, ELBOW, (turn, 1.0));
        for bone in arm {
            pose.turns[bone] = pose.turns[bone].slerp(up.turns[bone], raised).normalize();
        }
        // An open hand, and no fist.
        let is_finger = |bone: &&usize| self.rig.bones[**bone].name.len() > "RightHand".len() && self.rig.bones[**bone].name.starts_with("RightHand");
        for &bone in self.holds.iter().filter(is_finger) {
            pose.turns[bone] = pose.turns[bone].slerp(self.rig.bones[bone].rest.turn, OPENS * raised).normalize();
        }
    }
}
