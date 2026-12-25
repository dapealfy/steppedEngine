//! Lets both feet stand on what is really below them, and stay there until they lift.
//! The moves bring feet that stand still, but he also turns and goes a little otherwise
//! than in them, and the ground is seldom level.

use glam::{Quat, Vec3, vec3};
use studio_assets::people::{Joint, Rig};

use super::fade::Rest;
use crate::STEP;
use crate::math::{smoothing, turn_between};

/// How far up or down a foot may reach, in metres.
const REACH: f32 = 0.38;
/// Where the sole touches the ground, ahead of the ankle. Matches capture.py.
const HEEL: f32 = -0.055;
const BALL: f32 = 0.148;
/// A foot that would have to stay further away than this from where the move has it, in
/// metres and radians, takes a small step there.
const AWAY: f32 = 0.19;
const TWIST: f32 = 0.7;
/// How high it lifts for that, and how near it has to come to stand again.
const STEP_HIGH: f32 = 0.045;
const THERE: f32 = 0.015;
/// How much further a heel may lift for the leg to be long enough, in radians.
const HEEL_UP: f32 = 0.6;
/// Seconds until a lifted foot is half back where the move has it.
const BACK: f32 = 0.07;
/// Somebody lifts a foot over what it will reach in so many seconds, up to so far ahead.
const FORESEES: f32 = 0.12;
const FARTHEST: f32 = 0.45;

pub struct Foot {
    thigh: usize,
    shin: usize,
    foot: usize,
    toes: usize,
    /// How high the ankle is above the sole.
    high: f32,
    /// How the foot and the thigh are turned at rest.
    rest: Quat,
    thigh_rest: Quat,
    /// Where the ball stands, in the world, and which way the foot points there, as an
    /// angle to the left of south.
    stands: Option<(Vec3, f32)>,
    /// It couldn't stay, and is on its way to where the move has it.
    steps: bool,
    /// Keep the extra room for a turn until this shoe leaves the ground.
    pivoting: bool,
    /// How high it is lifted for that.
    lifted: f32,
    /// How far it is from where the move has it, and how far it is turned to the left.
    shift: Rest,
    twist: f32,
    /// How far the ground below it is above the soles, and how steep it is.
    ground: f32,
    slope: f32,
    /// Where its ankle was in the step before, in the world.
    was: Vec3,
}

/// Where a foot shall be, in the world: its ankle, how it has turned since it was at rest,
/// and its ball.
#[derive(Clone, Copy)]
struct Goal {
    ankle: Vec3,
    turn: Quat,
    ball: Vec3,
}

#[derive(Default)]
pub struct Stance {
    /// How far the hips have gone down for the lower foot, and for legs that are too short.
    sunk: f32,
    short: f32,
    /// Recent changes of heading. A trailing shoe follows the path already
    /// travelled, while the foot reaching forward leads the turn.
    trail: f32,
    lead: f32,
}

impl Foot {
    pub fn new(rig: &Rig, side: &str) -> Option<Self> {
        let bone = |name: &str| rig.bone(&format!("{side}{name}"));
        let foot = bone("Foot")?;
        let thigh = bone("UpLeg")?;
        let all = rig.at_rest();
        let rest = all[foot];
        Some(Self {
            thigh,
            shin: bone("Leg")?,
            foot,
            toes: bone("ToeBase")?,
            high: rest.place.y,
            rest: rest.turn,
            thigh_rest: all[thigh].turn,
            stands: None,
            steps: false,
            pivoting: false,
            lifted: 0.0,
            shift: Rest::default(),
            twist: 0.0,
            ground: 0.0,
            slope: 0.0,
            was: Vec3::ZERO,
        })
    }

    pub fn leg(&self) -> [usize; 3] {
        [self.thigh, self.shin, self.foot]
    }

    /// Forgets where it stood, as after getting out of a car.
    pub fn lift(&mut self) {
        (self.stands, self.steps, self.lifted) = (None, false, 0.0);
        self.pivoting = false;
        (self.shift, self.twist, self.ground, self.slope) = (Rest::default(), 0.0, 0.0, 0.0);
    }

    /// Whether it stands, takes a small step or is in the air, for finding faults.
    pub fn tell(&self) -> &'static str {
        match (self.stands, self.steps) {
            (Some(_), _) => "|",
            (None, true) => "~",
            (None, false) => ".",
        }
    }

    /// Which way a foot of somebody points, in their own frame.
    pub fn points(&self, placed: &[Joint]) -> Vec3 {
        placed[self.foot].turn * self.rest.conjugate() * Vec3::Z
    }

    /// Where the move has it, or where it stands already. `swivels` is how far it turns to
    /// the left in the move while it stands.
    fn goal(&mut self, joint: Joint, (feet, level): (Vec3, Quat), down: bool, swivels: f32, steering: f32) -> Goal {
        let ankle = feet + level * joint.place;
        let turn = level * joint.turn * self.rest.conjugate();
        let ahead = turn * Vec3::Z;
        let points = ahead.x.atan2(ahead.z);
        let flat = Quat::from_rotation_y(points);
        let at = |along: f32| ankle + turn * vec3(0.0, -self.high, along);
        // It comes down on the heel, and lifts from the ball.
        let ball = if ahead.y > 0.0 { at(HEEL) + flat * vec3(0.0, 0.0, BALL - HEEL) } else { at(BALL) };
        let level = |it: Vec3| vec3(it.x, 0.0, it.z);
        self.pivoting = down && (self.pivoting || steering.abs() > 0.005);
        let room = if self.pivoting { 2.0 * AWAY } else { AWAY };
        let swivels = swivels + 0.55 * steering;
        self.steps &= down && self.shift.off.length() > THERE;
        self.stands = (down && !self.steps)
            .then(|| self.stands.map_or((level(ball + self.shift.off), points + self.twist), |(at, yaw)| {
                // With the toes still up, swivel around the heel. Only after the
                // sole rolls down does the ball become the fixed pivot.
                let toe = |yaw| Quat::from_rotation_y(yaw) * Vec3::Z * (BALL - HEEL);
                let step = if ahead.y > 0.0 { toe(yaw + swivels) - toe(yaw) } else { Vec3::ZERO };
                (at + step, yaw + swivels)
            }))
            .filter(|it| it.0.distance(level(ball)) < room && turn_between(points, it.1).abs() < TWIST);
        self.steps |= down && self.stands.is_none();
        match self.stands {
            Some((stands, way)) => {
                let off = stands - level(ball);
                self.shift = Rest { off, speed: ((off - self.shift.off) / STEP).clamp_length_max(1.5) };
                self.twist = turn_between(points, way);
            }
            None => {
                self.shift.fade(BACK);
                self.twist *= 1.0 - smoothing(STEP, 0.09);
            }
        }
        let lift = if self.steps { (0.4 * self.shift.off.length()).min(STEP_HIGH) } else { 0.0 };
        self.lifted += (lift - self.lifted) * smoothing(STEP, 0.03);
        let twist = Quat::from_rotation_y(self.twist);
        let stays = ball + self.shift.off + Vec3::Y * self.lifted;
        Goal { ankle: stays + twist * (ankle - ball), turn: twist * turn, ball: stays }
    }

    /// Finds the ground below it.
    fn feel(&mut self, goal: &Goal, feet: Vec3, ground: &impl Fn(Vec3) -> Option<f32>, flies: bool) {
        let ahead = goal.turn * Vec3::Z;
        let ahead = vec3(ahead.x, 0.0, ahead.z).normalize_or(Vec3::Z);
        let level = vec3(goal.ankle.x, feet.y, goal.ankle.z);
        let below = |away: Vec3| ground(level + away).map(|it| it - feet.y).filter(|it| it.abs() < REACH + 0.1);
        let (mut height, slope) = match (below(ahead * HEEL), below(ahead * BALL)) {
            _ if flies => (0.0, 0.0),
            (Some(heel), Some(ball)) => {
                let middle = below(ahead * 0.5 * (HEEL + BALL)).unwrap_or(heel);
                let slope = ((ball - heel) / (BALL - HEEL)).atan();
                // Across the edge of a step the foot stays level, on the upper one.
                if slope.abs() > 0.8 || (middle - 0.5 * (heel + ball)).abs() > 0.25 * (ball - heel).abs() + 0.01 {
                    (heel.max(ball), 0.0)
                } else {
                    (heel + (ball - heel) * -HEEL / (BALL - HEEL), slope)
                }
            }
            (Some(one), None) | (None, Some(one)) => (one, 0.0),
            (None, None) => (0.0, 0.0),
        };
        let goes = (goal.ankle - self.was) / STEP;
        self.was = goal.ankle;
        if self.stands.is_none() && !flies {
            let goes = (vec3(goes.x, 0.0, goes.z) * FORESEES).clamp_length_max(FARTHEST);
            for share in [0.5, 1.0] {
                height = height.max(below(goes * share + ahead * BALL).unwrap_or(height));
            }
        }
        let quick = smoothing(STEP, 0.045);
        self.ground += (height.clamp(-REACH, REACH) - self.ground) * quick;
        self.slope += (slope - self.slope) * quick;
    }
}

/// Bends the legs of somebody whose soles are at `feet` and who is turned by `level`, so
/// that their feet stand on the ground. `down` says which of them do so in the move, and
/// how far each turns there.
pub fn stand(
    (both, stance): (&mut [Foot; 2], &mut Stance),
    placed: &mut [Joint],
    (feet, level): (Vec3, Quat),
    (down, swivels, steering): ([bool; 2], [f32; 2], f32),
    ground: impl Fn(Vec3) -> Option<f32>,
    flies: bool,
) {
    stance.trail = (stance.trail - steering).clamp(-0.75, 0.75) * (1.0 - smoothing(STEP, 0.19));
    stance.lead += (steering * 2.5 - stance.lead) * smoothing(STEP, 0.045);
    let mut index = 0;
    let goals = both.each_mut().map(|foot| {
        // Bend toward the new path without swinging the rear leg backwards
        // around the pelvis. Leave the source joints intact for the knee solve.
        let mut ankle = placed[foot.foot];
        let hip = placed[foot.thigh].place;
        let reach = ankle.place - hip;
        let ahead = ((reach.z + 0.20) / 0.34).clamp(0.0, 1.0);
        let turn = stance.trail * (1.0 - ahead) + stance.lead * ahead;
        ankle.place = hip + Quat::from_rotation_y(turn) * reach;
        ankle.turn = Quat::from_rotation_y(stance.lead) * ankle.turn;
        // During a cut, pivot on the supporting shoe instead of forcing it
        // to lift just because the unmodified stride has rotated away.
        let mut goal = foot.goal(ankle, (feet, level), down[index], swivels[index], steering);
        index += 1;
        foot.feel(&goal, feet, &ground, flies);
        if !flies {
            // Blending a long stride into a stop can put a shoe below the
            // recorded floor. Keep the lower end of the sole on this side of
            // the floor before tilting the whole shoe to the terrain.
            let sole = |along| (goal.ankle + goal.turn * vec3(0.0, -foot.high, along)).y;
            let gap = sole(HEEL).min(sole(BALL)) - feet.y;
            let correction = if foot.stands.is_some() { -gap } else { (-gap).max(0.0) };
            goal.ankle.y += correction;
            goal.ball.y += correction;
        }
        // Uphill the toes point up, which is a turn against the one around x.
        let across = goal.turn * Vec3::X;
        let tilt = Quat::from_axis_angle(vec3(across.x, 0.0, across.z).normalize_or(Vec3::X), -foot.slope);
        let up = Vec3::Y * foot.ground;
        // The heel and the ball stay on the slope, however high they are above it.
        let base = vec3(goal.ankle.x, feet.y, goal.ankle.z);
        let onto = |it: Vec3| base + up + tilt * (it - base);
        goal = Goal { ankle: onto(goal.ankle), turn: tilt * goal.turn, ball: onto(goal.ball) };
        Goal { ankle: level.conjugate() * (goal.ankle - feet), turn: level.conjugate() * goal.turn, ball: level.conjugate() * (goal.ball - feet) }
    });
    let lowest = if flies { 0.0 } else { both[0].ground.min(both[1].ground) };
    stance.sunk += (lowest - stance.sunk) * smoothing(STEP, 0.06);
    let long = |foot: &Foot, placed: &[Joint]| {
        let (hip, knee, ankle) = (placed[foot.thigh].place, placed[foot.shin].place, placed[foot.foot].place);
        (hip.distance(knee), knee.distance(ankle))
    };
    // Whoever puts a foot far away, or lower than the other one, goes down for it.
    let mut short = 0.0_f32;
    for (foot, goal) in both.iter().zip(&goals) {
        let (hip, (thigh, shin)) = (placed[foot.thigh].place + Vec3::Y * stance.sunk, long(foot, placed));
        let across = vec3(hip.x - goal.ankle.x, 0.0, hip.z - goal.ankle.z).length();
        let reach = 0.995 * (thigh + shin);
        let lifts = if goal.ball.z < hip.z { 0.05 } else { 0.0 };
        short = short.max(hip.y - goal.ankle.y - lifts - (reach * reach - across * across).max(0.2).sqrt());
    }
    let short = if flies { 0.0 } else { short.clamp(0.0, 0.25) };
    stance.short += (short - stance.short) * smoothing(STEP, if short > stance.short { 0.03 } else { 0.1 });
    for joint in placed.iter_mut() {
        joint.place.y += stance.sunk - stance.short;
    }
    for (foot, goal) in both.iter().zip(goals) {
        bend(foot, placed, goal, long(foot, placed));
    }
}

/// Bends one leg, so that its foot is where it shall be.
fn bend(foot: &Foot, placed: &mut [Joint], goal: Goal, (thigh, shin): (f32, f32)) {
    let hip = placed[foot.thigh].place;
    let (knee, ankle) = (placed[foot.shin].place, placed[foot.foot].place);
    let farthest = thigh + shin - 0.002;
    let (mut target, mut turn) = (goal.ankle, goal.turn);
    if foot.stands.is_some() && target.distance(hip) > farthest {
        // Only a planted shoe rolls around the ball. In mid-swing that
        // correction would whip the toe around when the leg straightens.
        let across = goal.turn * Vec3::X;
        let lifted = |more: f32| {
            let lift = Quat::from_axis_angle(across, more);
            (goal.ball + lift * (goal.ankle - goal.ball), lift * goal.turn)
        };
        let (mut low, mut high) = (0.0, HEEL_UP);
        for _ in 0..8 {
            let half = 0.5 * (low + high);
            if lifted(half).0.distance(hip) > farthest { low = half } else { high = half }
        }
        if lifted(high).0.distance(hip) < target.distance(hip) {
            (target, turn) = lifted(high);
        }
    }
    target = hip + (target - hip).clamp_length_max(farthest);
    let Some(way) = (target - hip).try_normalize() else { return };
    let away = target.distance(hip).max((thigh - shin).abs() + 0.01);
    // A knee bends to where its thigh points ahead, and never the other way, as it might
    // seem for a moment while one move goes over to another.
    let was = (ankle - hip).normalize_or(Vec3::NEG_Y);
    let ahead = placed[foot.thigh].turn * foot.thigh_rest.conjugate() * Vec3::Z;
    let pole = Quat::from_rotation_arc(was, way) * (ahead - was * ahead.dot(was)).normalize_or(Vec3::Z);
    let along = (thigh * thigh - shin * shin + away * away) / (2.0 * away);
    let bent = hip + way * along + pole * (thigh * thigh - along * along).max(0.0).sqrt();
    let turned = |from: Vec3, to: Vec3| Quat::from_rotation_arc(from.normalize(), to.normalize());
    placed[foot.thigh].turn = turned(knee - hip, bent - hip) * placed[foot.thigh].turn;
    placed[foot.shin] = Joint { turn: turned(ankle - knee, target - bent) * placed[foot.shin].turn, place: bent };
    let was = placed[foot.foot];
    let now = Joint { turn: turn * foot.rest, place: target };
    // The toes lie as they did against the ground, however far the heel lifts for a short leg.
    let toes = now.after(was.inverse().after(placed[foot.toes]));
    let heel = turn * goal.turn.conjugate();
    placed[foot.toes] = Joint { turn: heel.conjugate() * toes.turn, place: toes.place };
    placed[foot.foot] = now;
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_assets::people::Bone;
    use studio_assets::people::moves::Moves;

    /// A leg of 90 cm that hangs down straight, with a foot at its end.
    fn leg() -> Rig {
        let bone = |name: &str, parent, place| Bone { name: name.into(), parent, rest: Joint { turn: Quat::IDENTITY, place } };
        let bones = vec![
            bone("LeftUpLeg", None, vec3(0.1, 1.0, 0.0)),
            bone("LeftLeg", Some(0), vec3(0.0, -0.45, 0.0)),
            bone("LeftFoot", Some(1), vec3(0.0, -0.45, 0.0)),
            bone("LeftToeBase", Some(2), vec3(0.0, -0.07, 0.148)),
        ];
        Rig { bones, moves: Moves::default() }
    }

    #[test]
    fn a_knee_bends_ahead_however_the_leg_was_before() {
        let rig = leg();
        let foot = Foot::new(&rig, "Left").unwrap();
        for knee in [-0.03, 0.0, 0.03] {
            for (up, along) in [(0.12, 0.0), (0.2, 0.35), (0.25, -0.2)] {
                let mut placed = rig.at_rest();
                placed[1].place.z += knee;
                let ankle = vec3(0.1, up, along);
                bend(&foot, &mut placed, Goal { ankle, turn: Quat::IDENTITY, ball: ankle + vec3(0.0, -0.1, BALL) }, (0.45, 0.45));
                let [hip, bent, end] = [0, 1, 2].map(|bone| placed[bone].place);
                assert!(end.distance(ankle) < 0.01, "the foot is at {end}, not {ankle}");
                assert!((hip.distance(bent) - 0.45).abs() < 1e-3 && (bent.distance(end) - 0.45).abs() < 1e-3);
                let straight = hip.lerp(end, 0.5);
                assert!(bent.z > straight.z - 1e-3 && (bent.x - 0.1).abs() < 1e-3, "the knee is at {bent}");
            }
        }
    }

    #[test]
    fn a_foot_stays_until_it_lifts() {
        let rig = leg();
        let mut foot = Foot::new(&rig, "Left").unwrap();
        let joint = rig.at_rest()[2];
        let at = |along: f32| (vec3(0.0, 0.0, along), Quat::IDENTITY);
        let first = foot.goal(joint, at(0.0), true, 0.0, 0.0);
        // The body goes on, but not the foot.
        let then = foot.goal(joint, at(0.1), true, 0.0, 0.0);
        assert!(then.ball.distance(first.ball) < 1e-5 && foot.tell() == "|");
        // Too far, and it takes a step.
        foot.goal(joint, at(0.4), true, 0.0, 0.0);
        assert_eq!(foot.tell(), "~");
        for _ in 0..60 {
            foot.goal(joint, at(0.4), true, 0.0, 0.0);
        }
        assert_eq!(foot.tell(), "|");
        let there = foot.goal(joint, at(0.4), true, 0.0, 0.0);
        assert!((there.ball.z - first.ball.z - 0.4).abs() < 0.02, "{} after {}", there.ball, first.ball);
    }
}
