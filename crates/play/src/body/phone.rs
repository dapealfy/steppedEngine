//! His phone in his right hand. That arm and his head do what he does with it, while the rest of
//! him goes on standing or walking as he did. And his left hand, which gives and takes things.

use glam::{Mat3, Quat, Vec3, vec3};
use studio_assets::people::{Joint, Posture, Rig};

use super::Body;

/// Where his elbow is when he stretches out his arm with it: down, and away from him.
const ELBOW: Vec3 = vec3(-0.55, -1.0, -0.10);
/// Where his left wrist is with a crate in both hands, in his own frame, and where that elbow is.
pub(crate) const LOAD: Vec3 = vec3(0.30, 0.98, 0.27);
const LOADED: Vec3 = vec3(0.8, -1.0, -0.45);
/// The same for handcuffs behind his back.
const CUFFS: Vec3 = vec3(0.055, 0.98, -0.21);
const CUFFED: Vec3 = vec3(1.0, 0.1, -0.55);

/// How he holds it.
pub(crate) struct Holding {
    /// How far his hand is up with it, from 0 to 1.
    pub share: f32,
    /// How far his arm swings with it instead, as it does while he runs. His fingers hold it all the same.
    pub swings: f32,
    /// He reads on it: a moment of a recorded motion.
    pub reads: Posture,
    /// He holds it there to take a picture of himself, in his own frame, and how far his arm is
    /// stretched out for that.
    pub films: Option<(Vec3, f32)>,
}

/// The bones that hold it: those of his right arm down to the fingers.
pub(super) fn bones_that_hold(rig: &Rig) -> Vec<usize> {
    let holds = |name: &str| name.starts_with("RightHand") || ["RightShoulder", "RightArm", "RightForeArm"].contains(&name);
    (0..rig.bones.len()).filter(|&it| holds(&rig.bones[it].name)).collect()
}

impl Body {
    /// His head does not go anywhere by itself while he takes a picture of himself.
    pub(super) fn keep_still(&self, pose: &mut Posture) {
        let Some(((_, share), upper)) = self.phone.as_ref().and_then(|it| it.films).zip(self.upper.as_ref()) else { return };
        let [_, _, chest, neck, head] = upper.spine;
        for (parent, bone) in [(chest, neck), (neck, head)] {
            let rest = upper.rest(parent).turn.inverse() * upper.rest(bone).turn;
            pose.turns[bone] = pose.turns[bone].slerp(rest, share).normalize();
        }
    }

    /// Brings his hand and his head to where he holds it.
    pub(super) fn hold_phone(&self, pose: &mut Posture) {
        let Some((it, upper)) = self.phone.as_ref().zip(self.upper.as_ref()) else { return };
        let turn = |pose: &mut Posture, bone: usize, to: Option<&Quat>, share: f32| {
            if let Some(&to) = to {
                pose.turns[bone] = pose.turns[bone].slerp(to, share).normalize();
            }
        };
        let stretched = it.films.map_or(0.0, |it| it.1);
        let reads = it.share * (1.0 - it.swings);
        for &bone in &self.holds {
            let is_finger = self.rig.bones[bone].name.len() > "RightHand".len() && self.rig.bones[bone].name.starts_with("RightHand");
            turn(pose, bone, it.reads.turns.get(bone), if is_finger { it.share } else { reads });
        }
        let [_, _, _, neck, head] = upper.spine;
        [neck, head].into_iter().for_each(|bone| turn(pose, bone, it.reads.turns.get(bone), reads * (1.0 - stretched)));
        let (Some((place, share)), Some((middle, own))) = (it.films.filter(|it| it.1 > 0.0), self.phone_at_rest(1)) else { return };
        // His shoulder has moved with the rest of that arm.
        let placed = &self.rig.standing(pose);
        // Held sideways, with its glass to his face.
        let eyes = placed[head].place + vec3(0.0, 0.085, 0.09);
        let out = (eyes - place).normalize_or(Vec3::NEG_Z);
        let up = (Vec3::X - out * out.x).normalize_or(Vec3::X);
        let hand = Quat::from_mat3(&Mat3::from_cols(up.cross(out), up, out)) * own.inverse();
        let mut far = pose.clone();
        upper.lay(&mut far, placed, upper.arms[1], place - hand * middle, ELBOW, (hand, 1.0));
        upper.arms[1].into_iter().for_each(|bone| turn(pose, bone, far.turns.get(bone), share * it.share));
    }

    /// Brings his left hand to that place, as far as it is stretched out.
    pub(super) fn reach_out(&self, pose: &mut Posture, placed: &[Joint], (place, share): (Vec3, f32)) {
        let Some((upper, (middle, _))) = self.upper.as_ref().zip(self.phone_at_rest(0)) else { return };
        let arm = upper.arms[0];
        // The wrist is as far behind that as the palm is long.
        let way = (place - placed[arm[0]].place).normalize_or(Vec3::Z);
        let mut far = pose.clone();
        upper.lay(&mut far, placed, arm, place - way * middle.length(), vec3(-ELBOW.x, ELBOW.y, ELBOW.z), (Quat::IDENTITY, 0.0));
        for bone in arm {
            pose.turns[bone] = pose.turns[bone].slerp(far.turns[bone], share).normalize();
        }
    }

    /// Both his hands hold something heavy in front of him, as far as he has lifted it, or are behind his
    /// back, as far as he has put them there.
    pub(super) fn carry(&self, pose: &mut Posture, placed: &[Joint]) {
        let Some(upper) = self.upper.as_ref() else { return };
        let (wrist, elbow, share) = if self.cuffed > 0.0 { (CUFFS, CUFFED, self.cuffed) } else { (LOAD, LOADED, self.carries) };
        let mut far = pose.clone();
        for (arm, left) in upper.arms.into_iter().zip([1.0, -1.0]) {
            let side = vec3(left, 1.0, 1.0);
            upper.lay(&mut far, placed, arm, wrist * side, elbow * side, (Quat::IDENTITY, 0.0));
        }
        for bone in upper.arms.into_iter().flatten() {
            pose.turns[bone] = pose.turns[bone].slerp(far.turns[bone], share).normalize();
        }
    }

    /// Between his eyes as he stands there at rest, in his own frame.
    pub(crate) fn eyes_at_rest(&self) -> Vec3 {
        self.upper.as_ref().map_or(vec3(0.0, 1.62, 0.09), |it| it.rest(it.spine[4]).place + vec3(0.0, 0.085, 0.09))
    }
}
