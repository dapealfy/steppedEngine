//! A weapon in his hands. He brings it up to where he aims and holds it there with both hands, whichever way his
//! legs go: his chest turns for that, and they go backwards if need be. A shot pushes him, he puts new rounds into
//! it, and he throws a grenade with his whole arm.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Mat3, Mat4, Quat, Vec2, Vec3, vec3};
use studio_assets::people::{Joint, Posture};

use super::rod::around;
use super::{Body, Doing, Follow, GOING, STANDING, Step, yaw_of};
use crate::STEP;
use crate::arms::{Arm, Class};
use crate::door::ease;
use crate::math::{approach, turn_between};
use crate::person::Person;

/// How far his legs turn away from where he aims at most, in radians: his chest makes up for that. If he goes
/// further back than the second of these he walks backwards, until it is less than the first.
const MOST: f32 = 1.02;
const BACKS: (f32, f32) = (1.50, 1.95);
/// How his feet stand while he aims: turned so far to the right, with a pistol and with a long gun. And his chest.
const STANDS: [f32; 2] = [-0.30, -0.62];
const CHESTS: [f32; 2] = [-0.10, -0.80];
/// How far he bends ahead for that, in radians, how much lower his hips are, and how much further ahead his left foot
/// stands than his right one: where both of them go, in metres. Each time with a pistol and with a long gun.
const BOWS: [f32; 2] = [0.07, 0.17];
const LOWER: [f32; 2] = [0.035, 0.055];
const APART: [[f32; 2]; 2] = [[0.10, 0.17], [-0.10, -0.16]];
/// Where his wrist is while a pistol hangs from it, compared to an arm that only hangs, and how much of his arm hangs
/// like that instead of swinging, as he walks and as he runs.
const HANGS: Vec3 = vec3(-0.015, 0.015, 0.05);
const CALMLY: [f32; 2] = [0.70, 0.30];
/// Seconds in which his feet go apart for that, and together again.
const BRACES: f32 = 0.34;
/// How fast his legs turn there: so much of the way in a second, and radians a second at most.
const TURNS: (f32, f32) = (8.0, 5.0);
/// How fast he gets there and stops, in metres a second each second.
const GETS_THERE: f32 = 9.0;
/// Seconds of his whole arm for a throw, and after which the grenade leaves his hand.
pub(crate) const THROWS: f32 = 0.86;
pub(crate) const LETS_GO: f32 = 0.40;

/// How he holds it, in his own frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Armed {
    pub arm: Arm,
    /// How far it is up, from 0 at his side to 1 where he aims.
    pub raised: f32,
    /// Where it points then: so far to his left and up, in radians.
    pub way: Vec2,
    /// How far the last shot still pushes it back, in metres, and its muzzle up, in radians.
    pub kicks: Vec2,
    /// How far he holds it in front of his chest instead, to load it, with its muzzle up and turned so that
    /// his left hand gets there.
    pub loads: f32,
    /// Where his left hand is instead of at the weapon: in the frame of that, or at his hip, and how far.
    pub left: Vec3,
    pub leaves: f32,
    pub hip: f32,
    /// Seconds since he has begun to throw, for a grenade.
    pub throws: Option<f32>,
}

/// Where his right fist holds it, seen from its middle, and how far that fist is tilted up from its barrel, in
/// radians.
fn grip(arm: Arm) -> (Vec3, f32) {
    match arm {
        Arm::Banteng => (vec3(0.0, -0.004, -0.262), 1.10),
        Arm::Nanas => (Vec3::ZERO, FRAC_PI_2),
        Arm::Kancil => (Vec3::ZERO, FRAC_PI_2 - 0.36),
        _ => (Vec3::ZERO, FRAC_PI_2 - 0.24),
    }
}

/// How that fist lies in the frame of the weapon, whose muzzle points along z and whose sights are up. The fist
/// itself runs along y past the thumb, and z points out of its palm.
pub(super) fn fist_on(arm: Arm) -> Mat4 {
    let (at, up) = grip(arm);
    let along = vec3(0.0, up.sin(), up.cos());
    Mat4::from_rotation_translation(Quat::from_mat3(&Mat3::from_cols(along.cross(Vec3::X), along, Vec3::X)), at)
}

/// How a weapon lies in his right fist.
fn in_fist(arm: Arm) -> Mat4 {
    fist_on(arm).inverse()
}

/// How his left fist lies on it while both hands hold it, in its frame.
pub(crate) fn left_on(arm: Arm) -> (Vec3, Quat) {
    match arm.class() {
        Class::Long => (vec3(0.003, -0.018, 0.185), around(vec3(0.0, 0.10, 1.0), vec3(-0.45, 0.90, 0.0))),
        _ => (vec3(0.022, -0.016, 0.014), around(vec3(0.0, 0.90, 0.42), vec3(-1.0, 0.0, -0.25))),
    }
}

impl Armed {
    /// He has it with him and does nothing with it.
    pub fn carried(arm: Arm) -> Self {
        Self { arm, raised: 0.0, way: Vec2::ZERO, kicks: Vec2::ZERO, loads: 0.0, left: left_on(arm).0, leaves: 0.0, hip: 0.0, throws: None }
    }

    /// He does more with it than to carry it.
    pub fn is_up(&self) -> bool {
        self.raised > 0.0 || self.throws.is_some()
    }

    /// What he looks at with it, in his own frame.
    pub fn looks(&self) -> Vec3 {
        let ahead = Quat::from_rotation_y(self.way.x) * Quat::from_rotation_x(-self.way.y) * Vec3::Z;
        Vec3::Y * 1.62 + 8.0 * ahead
    }
}

impl Body {
    /// Goes somewhere while he aims there: `aims` to the left of south. His legs go that way as far as his chest can
    /// make up for it, or back away.
    pub(super) fn stalk(&mut self, person: &Person, aims: f32, long: bool, wish: Vec2) -> Step {
        let yaw = yaw_of(person.facing);
        let pace = wish.length();
        let goes = pace > 0.2;
        let long = usize::from(long);
        let toward = turn_between(aims, wish.x.atan2(wish.y));
        // His back turns only so far from his hips to where his chest points.
        let chest = CHESTS[long];
        let within = |it: f32| chest + turn_between(chest, it).clamp(-MOST, MOST);
        self.backs = goes && turn_between(chest, toward).abs() > if self.backs { BACKS.0 } else { BACKS.1 };
        let legs = if !goes {
            STANDS[long]
        } else if self.backs {
            within(turn_between(PI, toward))
        } else {
            within(toward)
        };
        let off = turn_between(yaw, aims + legs);
        // While he stands his feet have to follow, one after the other.
        let most = if goes { TURNS.1 } else { 0.5 * TURNS.1 };
        let spin = if goes || off.abs() > 0.12 { (TURNS.0 * off).clamp(-most, most) } else { 0.0 };
        self.steering = Follow::default();
        self.bends = 0.0;
        self.lean.go(0.0, 0.10);
        let way = self.went.0 + (wish - self.went.0).clamp_length_max(GETS_THERE * STEP);
        if goes {
            let walks = self.doing == Doing::Going && self.index.cycle_speed(self.now.take).is_some();
            if !walks && let Some(take) = self.index.cycle(pace) {
                let look = self.index.look(self.moves(), self.now);
                let spot = self.index.in_step(self.moves(), take, &look);
                self.change(spot, GOING);
                self.doing = Doing::Going;
            }
            let own = self.index.cycle_speed(self.now.take).unwrap_or(pace);
            // Backwards one goes through the same stride the other way round.
            let side = if self.backs { -1.0 } else { 1.0 };
            self.stride.go(side * way.length() / own, 0.07);
        } else if self.doing != Doing::Standing {
            self.stand(STANDING);
            self.stride = Follow::default();
        }
        // Only now, so that a change goes on as fast as he moved before.
        self.fade.step();
        self.went_on = if self.doing == Doing::Going { self.stride.now } else { 1.0 };
        let take = &self.rig.moves.takes[self.now.take];
        let last = (take.moments.len() - 1) as f32;
        let time = self.now.time + self.went_on;
        self.now.time = if take.circle { time.rem_euclid(last) } else { time.clamp(0.0, last) };
        if self.doing == Doing::Standing && self.left() < 2.0 {
            self.stand(super::SHIFTING);
        }
        self.went = (way, spin);
        // Whatever he does next begins from here.
        (self.wished, self.news, self.tempo, self.hurry) = (wish, true, 1.0, 1.0);
        self.drift = Default::default();
        Step { way, turn: -spin, leaps: false }
    }

    /// Turns his chest to where he aims, and bends it a little up or down with that.
    pub(super) fn squares_up(&self, pose: &mut Posture, placed: &[Joint], it: &Armed) {
        let Some(upper) = self.upper.as_ref() else { return };
        let [first, low, chest, ..] = upper.spine;
        let looks = placed[chest].turn * upper.rest(chest).turn.inverse() * Vec3::Z;
        let long = usize::from(it.arm.class() == Class::Long);
        let (winds, throws) = thrown(it);
        let wanted = it.way.x + CHESTS[long] * (1.0 - it.loads) - 0.62 * winds + 0.55 * throws;
        let raised = it.raised.max(winds).max(throws);
        let by = raised * turn_between(looks.x.atan2(looks.z), wanted);
        let aside = Quat::from_rotation_y(it.way.x) * Vec3::X;
        let bows = raised * (BOWS[long] - 0.32 * it.way.y - 0.10 * winds + 0.26 * throws) - 1.6 * it.kicks.x;
        let moves = Quat::from_axis_angle(aside, bows / 3.0) * Quat::from_rotation_y(by / 3.0);
        for bone in [first, low, chest] {
            let parent = self.rig.bones[bone].parent.map_or(Quat::IDENTITY, |it| placed[it].turn);
            pose.turns[bone] = parent.inverse() * moves * parent * pose.turns[bone];
        }
    }

    /// How much lower his hips are for a weapon that he aims with, in metres. His feet go apart for that, one after the
    /// other, while he stands there.
    pub(super) fn braces(&mut self) -> f32 {
        let Some(it) = self.armed.filter(|it| it.is_up() && it.arm != Arm::Nanas) else {
            self.braced = approach(self.braced, 0.0, STEP / BRACES);
            return 0.0;
        };
        let before = self.braced;
        self.braced = approach(before, if self.doing == Doing::Standing { it.raised } else { 0.0 }, STEP / BRACES);
        for (foot, at) in [(0, 0.15), (1, 0.60)] {
            if (before < at) != (self.braced < at) {
                self.feet[foot].steps_over();
            }
        }
        let long = usize::from(it.arm.class() == Class::Long);
        ease(0.0, 1.0, it.raised) * LOWER[long]
    }

    /// Puts his left foot ahead to where he aims, and the right one back.
    pub(super) fn stands_apart(&self, placed: &mut [Joint]) {
        let share = ease(0.0, 1.0, self.braced);
        let Some(it) = self.armed.filter(|_| share > 0.0) else { return };
        let long = usize::from(it.arm.class() == Class::Long);
        let ahead = Quat::from_rotation_y(it.way.x) * Vec3::Z;
        for (foot, far) in self.feet.iter().zip(APART) {
            for bone in [foot.leg()[2], foot.ball()] {
                placed[bone].place += share * far[long] * ahead;
            }
        }
    }

    /// Brings his hands to the weapon, or the weapon to his hands, as he holds it right now. Returns how it lies then,
    /// seen from his chest, if that is not up to his right hand alone, and how much of that is so.
    pub(super) fn wields(&self, pose: &mut Posture, placed: &mut Vec<Joint>, it: &Armed) -> Option<(Joint, f32)> {
        let chest = self.upper.as_ref()?.spine[2];
        let weapon = match it.arm.class() {
            Class::Long => self.shoulders(pose, placed, it).map(|gun| (gun, 1.0)),
            Class::Pistol => self.takes_aim(pose, placed, it),
            Class::Grenade => {
                if it.is_up() {
                    self.throws(pose, placed, it);
                }
                None
            }
        };
        let weapon = weapon.map(|(it, share)| (placed[chest].inverse().after(it), share));
        *placed = self.rig.standing(pose);
        weapon
    }

    /// How a weapon lies in the frame of his right hand once all of him is where it shall be.
    pub(super) fn lies_in_hand(&self, placed: &[Joint], it: &Armed, weapon: Option<(Joint, f32)>) -> Option<Joint> {
        let upper = self.upper.as_ref()?;
        let (_, turn, place) = (self.fist(Some(placed), 1)? * in_fist(it.arm)).to_scale_rotation_translation();
        let gun = weapon.map_or(Joint { turn, place }, |(it, share)| {
            // A joint that goes no further turns his hand, but never what he aims with.
            let it = placed[upper.spine[2]].after(it);
            Joint { turn: turn.slerp(it.turn, share), place: place.lerp(it.place, share) }
        });
        Some(placed[upper.arms[1][2]].inverse().after(gun))
    }

    /// Where the weapon in his hands is while his bones are there. Without any, it is where it was after the last step,
    /// in his own frame.
    pub(crate) fn weapon(&self, joints: Option<&[Joint]>, share: f32) -> Option<Mat4> {
        let hand = self.upper.as_ref()?.arms[1][2];
        let now = self.lies[1]?;
        let before = self.lies[0].unwrap_or(now);
        let lies = Joint { turn: before.turn.slerp(now.turn, share), place: before.place.lerp(now.place, share) };
        Some(joints.unwrap_or(&self.shown[1]).get(hand)?.after(lies).matrix())
    }

    /// Lets a pistol hang calmly from his hand while he goes, and brings it and both of his hands to where he aims.
    fn takes_aim(&self, pose: &mut Posture, placed: &[Joint], it: &Armed) -> Option<(Joint, f32)> {
        let upper = self.upper.as_ref()?;
        let raised = ease(0.0, 1.0, it.raised);
        if raised < 1.0 {
            let arm = upper.arms[1];
            let (wrist, turn) = upper.hangs(1, placed[arm[0]].place, Quat::IDENTITY);
            let mut calm = pose.clone();
            upper.lay(&mut calm, placed, arm, wrist + HANGS, vec3(-0.45, -0.3, -1.0), (turn, 1.0));
            let share = (1.0 - raised) * (CALMLY[0] + (CALMLY[1] - CALMLY[0]) * self.run);
            for bone in arm {
                pose.turns[bone] = pose.turns[bone].slerp(calm.turns[bone], share).normalize();
            }
        }
        if raised <= 0.0 {
            return None;
        }
        let weapon = self.weapon_at(placed, it)?;
        let (_, lies, at) = (weapon * fist_on(it.arm)).to_scale_rotation_translation();
        self.clasp(pose, 1, (at, lies), raised);
        // His left hand waits for the right one.
        let held = left_on(it.arm);
        let (turn, place) = (weapon.to_scale_rotation_translation().1, |at: Vec3| weapon.transform_point3(at));
        let on = (place(held.0), turn * held.1);
        let off = (place(it.left).lerp(self.at_hip(), it.hip), on.1.slerp(self.at_belt(), it.hip));
        let there = (on.0.lerp(off.0, it.leaves), on.1.slerp(off.1, it.leaves));
        self.clasp(pose, 0, there, ease(0.35, 1.0, it.raised));
        Some((Joint { turn, place: place(Vec3::ZERO) }, raised))
    }

    /// Where a pistol is while he aims, in his own frame.
    fn weapon_at(&self, placed: &[Joint], it: &Armed) -> Option<Mat4> {
        let upper = self.upper.as_ref()?;
        let [left, right] = [0, 1].map(|side| placed[upper.arms[side][0]].place);
        let middle = 0.5 * (left + right);
        let aims = Quat::from_rotation_y(it.way.x) * Quat::from_rotation_x(-it.way.y - it.kicks.y);
        let (place, near) = (middle + aims * vec3(-0.012, 0.118, 0.500 - it.kicks.x), middle + aims * vec3(-0.075, -0.020, 0.335));
        let turn = aims * Quat::IDENTITY.slerp(Quat::from_rotation_x(-0.42) * Quat::from_rotation_z(-0.50), it.loads);
        Some(Mat4::from_rotation_translation(turn, place.lerp(near, it.loads)))
    }

    /// His belt at the left, where he has his rounds, and how his fist lies there.
    pub(super) fn at_hip(&self) -> Vec3 {
        vec3(0.185, 0.985, 0.075)
    }

    pub(super) fn at_belt(&self) -> Quat {
        around(vec3(0.35, 0.2, 1.0), vec3(-0.8, -0.5, 0.0))
    }

    /// A grenade is ready behind his ear with his other arm ahead of him, and then flies over his shoulder.
    fn throws(&self, pose: &mut Posture, placed: &[Joint], it: &Armed) {
        let Some(upper) = self.upper.as_ref() else { return };
        let [left, right] = [0, 1].map(|side| placed[upper.arms[side][0]].place);
        let (winds, throws) = thrown(it);
        let aims = Quat::from_rotation_y(it.way.x) * Quat::from_rotation_x(-0.5 * it.way.y);
        let share = it.throws.map_or(ease(0.0, 1.0, it.raised), |since| 1.0 - ease(LETS_GO + 0.16, THROWS, since));
        let ready = right + aims * vec3(-0.17, 0.10, -0.13 - 0.10 * winds);
        // Over his shoulder and ahead, and then down past his left hip.
        let over = right + aims * vec3(-0.05, 0.42, 0.24);
        let after = right + aims * vec3(0.20, -0.22, 0.42);
        let since = it.throws.unwrap_or(0.0);
        let (first, second) = (ease(0.20, LETS_GO + 0.02, since), ease(LETS_GO, LETS_GO + 0.24, since));
        let at = ready.lerp(over, first).lerp(after, second);
        let points = vec3(-0.15, 0.95, -0.30).lerp(vec3(0.0, 0.35, 0.95), first).lerp(vec3(0.2, -0.75, 0.6), second);
        self.clasp(pose, 1, (at, around(aims * points, aims * vec3(0.75, -0.1, 0.6 - 1.0 * second))), share);
        let ahead = left + aims * vec3(-0.02, 0.10, 0.46).lerp(vec3(0.10, -0.36, 0.10), throws);
        self.clasp(pose, 0, (ahead, around(aims * vec3(-0.6, 0.8, 0.1), aims * vec3(0.0, -0.25, 1.0))), share * (1.0 - 0.7 * throws));
    }
}

/// How far he has swung his arm back for a throw, and how far it has gone ahead since, from 0 to 1.
fn thrown(it: &Armed) -> (f32, f32) {
    if it.arm != Arm::Nanas {
        return (0.0, 0.0);
    }
    let since = it.throws.unwrap_or(0.0);
    let goes = ease(0.18, LETS_GO + 0.06, since);
    let winds = 0.55 * ease(0.0, 1.0, it.raised) + 0.45 * ease(0.0, 0.18, since);
    (winds * (1.0 - goes), goes * (1.0 - ease(LETS_GO + 0.16, THROWS, since)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_lies_in_his_fist_with_its_muzzle_ahead_and_its_sights_up() {
        for arm in Arm::ALL {
            // A fist that points ahead of him, as it does while he aims: its palm on the right of the weapon.
            let weapon = Mat4::from_rotation_translation(Quat::from_rotation_y(0.4), vec3(0.1, 1.5, 0.5));
            let fist = weapon * fist_on(arm);
            let again = fist * in_fist(arm);
            assert!(again.abs_diff_eq(weapon, 1e-5), "{arm:?}");
            let out = weapon.inverse().transform_vector3(fist.z_axis.truncate());
            assert!((out - Vec3::X).length() < 1e-5, "{arm:?}: the palm is on its right");
        }
        // Beside his leg a pistol points down.
        let hangs = Mat4::from_quat(around(Vec3::Z, Vec3::X));
        let muzzle = |arm: Arm| (hangs * in_fist(arm)).transform_vector3(Vec3::Z);
        assert!(muzzle(Arm::Cakar).y < -0.9 && muzzle(Arm::Kancil).y < -0.9);
    }

    #[test]
    fn a_throw_goes_back_and_then_ahead() {
        let it = |throws| Armed { raised: 1.0, throws, ..Armed::carried(Arm::Nanas) };
        assert!(thrown(&it(None)).0 > 0.5 && thrown(&it(None)).1 == 0.0);
        assert!(thrown(&it(Some(0.16))).0 > 0.9 && thrown(&it(Some(LETS_GO + 0.05))).1 > 0.9);
        let (winds, goes) = thrown(&it(Some(THROWS)));
        assert!(winds < 0.01 && goes < 0.01);
    }
}
