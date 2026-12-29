//! The player's own face. He blinks and talks like everybody else, but one sees him from so
//! close that his eyes have to look at something, that his lips have to form the words, and
//! that his face may never be quite still.

use glam::{Mat4, Quat, Vec2, Vec3, Vec4, vec2, vec3};
use studio_assets::crowd::Face;
use studio_assets::people::{Joint, PersonPose, Rig};

use crate::crowd::{Luck, Mien};
use crate::flutter::Flutter;
use crate::math::smoothing;

/// So many radians the eyes turn at most to each side, and up or down. What lies further away
/// they leave to the head.
const FURTHEST: Vec2 = vec2(0.60, 0.36);
/// Seconds in which the eyes get most of the way to the next thing. They jump.
const JUMPS: f32 = 0.016;
/// Between his eyes at rest, in his own frame.
const EYES: Vec3 = vec3(-0.002, 1.6355, 0.10);

/// What changes at odd moments, and goes softly to what comes next.
#[derive(Default)]
struct Drift {
    now: Vec2,
    toward: Vec2,
    /// Seconds until it changes.
    left: f32,
}

impl Drift {
    fn go_on(&mut self, seconds: f32, lag: f32, next: impl FnOnce() -> (Vec2, f32)) {
        self.left -= seconds;
        if self.left < 0.0 {
            (self.toward, self.left) = next();
        }
        self.now += (self.toward - self.now) * smoothing(seconds, lag);
    }
}

pub(crate) struct Expression {
    /// What he shows, and how loud he speaks.
    pub mien: Mien,
    /// What he looks at. Otherwise his eyes wander.
    pub watches: Option<Vec3>,
    /// He wears a helmet, below which his hair lies flat.
    pub hat: bool,
    /// How his lips are for the words that he says now. Otherwise they form sounds that are made up.
    pub says: Option<Vec2>,
    /// Between his eyes when he was drawn last, and how his head was turned.
    pub eyes: Option<(Vec3, Quat)>,
    /// How much soot of an explosion there is on him, from 0 to 1.
    pub soot: f32,
    pub flutter: Flutter,
    luck: Luck,
    head: usize,
    /// Which way his eyes rest, in the world, for how many seconds more, and where that is
    /// from the middle of what he watches.
    rests: Vec3,
    stays: f32,
    aside: Vec2,
    gaze: Vec2,
    /// Seconds since the frame before.
    passed: f32,
    /// Which way his lips are drawn for the sound that he makes, and how close to each other they
    /// come for it: at 1 they meet.
    lips: Drift,
    /// What his brows and the corners of his mouth do besides what he shows on purpose, and
    /// from 0 to 1 whether he has been speaking.
    stirs: Drift,
    speaking: f32,
}

impl Expression {
    pub fn new(rig: Option<&Rig>) -> Self {
        Self {
            mien: Mien::new(0.37),
            watches: None,
            hat: false,
            says: None,
            eyes: None,
            soot: 0.0,
            flutter: Flutter::new(rig),
            luck: Luck::new(7),
            head: rig.and_then(|it| it.bone("Head")).unwrap_or(0),
            rests: Vec3::ZERO,
            stays: 0.0,
            aside: Vec2::ZERO,
            gaze: Vec2::ZERO,
            passed: 0.0,
            lips: Drift::default(),
            stirs: Drift::default(),
            speaking: 0.0,
        }
    }

    pub fn go_on(&mut self, seconds: f32) {
        self.mien.go_on(seconds);
        self.flutter.go_on(seconds);
        self.passed = seconds;
        self.stays -= seconds;
        let (luck, speaks, says) = (&mut self.luck, self.mien.voice > 0.04, self.says);
        // The next sound: drawn apart as in "see", round as in "who", or neither. Now and then
        // one for which the lips meet, such as "m" or "b".
        if says.is_some() {
            self.lips.left = 0.0;
        }
        self.lips.go_on(seconds, if says.is_some() { 0.026 } else { 0.040 }, || {
            if says.is_some() || !speaks {
                return (says.unwrap_or_default(), 0.0);
            }
            let (close, shortest, longest) =
                if luck.chance(0.22) { (1.0, 0.06, 0.09) } else { (luck.between(0.0, 0.5), 0.09, 0.24) };
            (vec2(luck.between(-0.75, 0.75), close), luck.between(shortest, longest))
        });
        self.speaking += (f32::from(speaks) - self.speaking) * smoothing(seconds, 0.4);
        let speaking = self.speaking;
        self.stirs.go_on(seconds, 0.11, || {
            // Whoever speaks stresses words with the brows.
            let most = vec2(0.06, 0.04).lerp(vec2(0.32, 0.12), speaking);
            let way = vec2(luck.between(-0.35, 1.0), luck.between(-0.6, 1.0));
            (most * way, luck.between(1.2, 4.0) * (1.0 - 0.75 * speaking))
        });
    }

    /// What he shows on purpose and what he doesn't.
    fn face(&self) -> Face {
        let mut face = self.mien.face();
        // The jaw goes down little for what is said in a normal voice, and far for a shout.
        face.open *= (0.4 + 0.6 * face.open) * (1.0 - self.lips.now.y);
        // Nothing stirs in him while he sleeps, and little while he is upset.
        let stirs = self.stirs.now * (1.0 - self.mien.lids.clamp(0.0, 1.0)) * (1.0 - 0.7 * face.brows.abs().min(1.0));
        face.brows = (face.brows + stirs.x).clamp(-1.0, 1.0);
        face.smile = (face.smile + stirs.y).clamp(-1.0, 1.0);
        face
    }

    /// Him with this face, from what else there is to say about him in this frame.
    pub fn wear(&mut self, model: usize, [now, before]: [Mat4; 2], bones: Vec<[Vec4; 2]>) -> PersonPose {
        let head = bones.get(self.head).map_or(Joint::IDENTITY, |it| Joint::of(*it));
        let (turn, eyes) = (Quat::from_mat4(&now) * head.turn, now.transform_point3(head.place + head.turn * EYES));
        self.eyes = Some((eyes, turn));
        self.look(turn, eyes);
        // The soot of an explosion on his skin, and what else that has done to it.
        let (face, worn) = (self.face(), self.mien.worn.max(vec3(0.0, 0.6, 0.9) * self.soot));
        let cloth = self.flutter.drape(&now, &bones);
        PersonPose { model, now, before, bones, face, gaze: self.gaze, lips: self.lips.now.x, worn, hat: self.hat, dyed:false, unseen: false, cloth, clothes: Vec::new() }
    }

    /// Turns the eyes in a head that is turned like this, and has them there. While the head
    /// moves they stay on what they look at.
    fn look(&mut self, head: Quat, eyes: Vec3) {
        let seen = |way: Vec3| {
            let own = head.inverse() * way;
            vec2(own.x.atan2(own.z), own.y.atan2(own.x.hypot(own.z)))
        };
        let there = |at: Vec2| head * (Quat::from_rotation_y(at.x) * Quat::from_rotation_x(-at.y) * Vec3::Z);
        let watched = self.watches.map(|it| seen(it - eyes)).filter(|it| (*it / FURTHEST).abs().max_element() < 1.6);
        if self.stays < 0.0 || watched.is_none() && (seen(self.rests) / FURTHEST).length() > 0.55 {
            // Whoever watches somebody looks from one of their eyes to the other and to the mouth.
            let (wide, longest) = match watched {
                Some(_) => (vec2(0.030, 0.022), 1.3),
                None if self.luck.chance(0.25) => (vec2(0.28, 0.08), 1.6),
                None => (vec2(0.09, 0.035), 2.8),
            };
            self.aside = wide * vec2(self.luck.between(-1.0, 1.0), self.luck.between(-1.0, 0.7));
            self.rests = there(self.aside);
            self.stays = self.luck.between(0.35, longest);
        }
        let aim = watched.map_or_else(|| seen(self.rests), |it| it + self.aside);
        self.gaze += (aim.clamp(-FURTHEST, FURTHEST) - self.gaze) * smoothing(self.passed, JUMPS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    fn after(expression: &mut Expression, seconds: f32, now: Mat4) -> PersonPose {
        let mut pose = None;
        for _ in 0..(seconds * 60.0) as usize {
            expression.go_on(1.0 / 60.0);
            pose = Some(expression.wear(0, [now, now], vec![Joint::IDENTITY.dual()]));
        }
        pose.expect("some time passes")
    }

    #[test]
    fn eyes_find_what_he_watches() {
        let mut expression = Expression::new(None);
        // He looks west, and somebody taller stands there, a little towards the north.
        let now = Mat4::from_rotation_translation(Quat::from_rotation_y(-FRAC_PI_2), vec3(20.0, 3.0, 5.0));
        let eyes = now.transform_point3(EYES);
        expression.watches = Some(eyes + vec3(-1.0, 0.2, -0.3));
        let gaze = after(&mut expression, 2.0, now).gaze;
        assert!((gaze.x.abs() - 0.29).abs() < 0.05 && (gaze.y - 0.19).abs() < 0.05, "{gaze}");
        let (at, head) = expression.eyes.expect("he was drawn");
        assert!(at.abs_diff_eq(eyes, 1e-4), "{at} is not {eyes}");
        let to = head * Quat::from_rotation_y(gaze.x) * Vec3::Z;
        assert!(to.dot(vec3(-1.0, 0.0, -0.3).normalize()) > 0.995, "he looks to the wrong side: {to}");
        // Behind him there is nothing to be seen.
        expression.watches = Some(eyes + Vec3::X);
        let gaze = after(&mut expression, 2.0, now).gaze;
        assert!((gaze / FURTHEST).length() < 0.7, "{gaze}");
    }

    #[test]
    fn eyes_stay_on_their_place_while_the_head_turns() {
        let mut expression = Expression::new(None);
        after(&mut expression, 1.0, Mat4::IDENTITY);
        (expression.stays, expression.rests) = (9.0, Vec3::Z);
        after(&mut expression, 0.2, Mat4::IDENTITY);
        let gaze = after(&mut expression, 0.2, Mat4::from_rotation_y(0.2)).gaze;
        assert!((gaze.x + 0.2).abs() < 0.01, "{gaze}");
    }

    #[test]
    fn his_face_stirs_a_little_unless_he_sleeps() {
        let mut expression = Expression::new(None);
        let faces: Vec<Face> = (0..60).map(|_| after(&mut expression, 0.5, Mat4::IDENTITY).face).collect();
        let most = faces.iter().map(|it| it.brows.abs().max(it.smile.abs())).fold(0.0, f32::max);
        assert!((0.02..0.07).contains(&most), "{most}");
        expression.mien.lids = 1.0;
        let asleep = after(&mut expression, 2.0, Mat4::IDENTITY).face;
        assert!(asleep.shut > 0.99 && asleep.brows == 0.0 && asleep.smile == 0.0, "{asleep:?}");
    }

    #[test]
    fn lips_only_form_words_while_he_speaks() {
        let mut expression = Expression::new(None);
        assert_eq!(after(&mut expression, 3.0, Mat4::IDENTITY).lips, 0.0);
        expression.mien.voice = 0.5;
        let said: Vec<_> = (0..90).map(|_| after(&mut expression, 0.034, Mat4::IDENTITY)).collect();
        let most = said.iter().map(|it| it.lips.abs()).fold(0.0, f32::max);
        assert!(most > 0.2, "{most}");
        // They meet a few times in three seconds, and the mouth is open in between.
        let [met, open] = [0.0..0.12, 0.18..1.0].map(|it| said[5..].iter().filter(|now| it.contains(&now.face.open)).count());
        assert!((4..45).contains(&met) && open > 20, "together in {met} and open in {open} of 85 pictures");
        // Once it is known what he says they form that.
        let mut says = |lips: Vec2| {
            expression.says = Some(lips);
            let now = after(&mut expression, 0.1, Mat4::IDENTITY);
            (now.face.open, now.lips)
        };
        assert!(says(vec2(0.0, 1.0)).0 < 0.02, "for an m the mouth is shut");
        let (open, round) = says(vec2(0.5, 0.2));
        assert!(open > 0.2 && (round - 0.5).abs() < 0.05, "for an o it is open {open}, and round {round}");
    }
}
