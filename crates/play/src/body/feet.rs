//! Lets both feet stand on what is really below them, and stay there until they lift.
//! The moves bring feet that stand still, but he also turns and goes a little otherwise
//! than in them, and the ground is seldom level.

use glam::{Quat, Vec3, vec3};
use studio_assets::people::{Joint, Rig};

use super::Carried;
use super::fade::Rest;
use crate::STEP;
use crate::limits::{Limits, leg_turned};
use crate::math::{smoothing, turn_between};

/// How far up or down a foot may reach, in metres.
const REACH: f32 = 0.38;
/// Where the sole touches the ground, ahead of the ankle. Matches capture.py.
const HEEL: f32 = -0.055;
pub(super) const BALL: f32 = 0.148;
/// A foot that would have to stay further away than this from where the move has it, in
/// metres and radians, takes a small step there.
const AWAY: f32 = 0.19;
const TWIST: f32 = 0.7;
/// How high it lifts for that, and how near it has to come to stand again.
const STEP_HIGH: f32 = 0.045;
const THERE: f32 = 0.015;
/// How much further a heel may lift for the leg to be long enough, and how steeply a shoe stands on its
/// toes at most, in radians. Whoever would have to lift it by more than so much for a leg behind him
/// takes that foot off the ground instead.
const HEEL_UP: f32 = 0.6;
const ON_TOES: f32 = 1.15;
const LEAVES: f32 = 0.22;
/// How long a leg may get, as a share of thigh and shin together: with the knee bent by 9 degrees.
const STRAIGHT: f32 = 0.9969;
/// So much lower than in the recordings he carries his hips, in metres: the user found his legs too
/// stiff, and asked for knees that "bend a little". Now they bend by 14 degrees and more while he
/// stands, where they were as good as locked, and by 24 instead of 20 under his weight as he walks.
/// With three times as much he sits.
const RELAXES: f32 = 0.005;
/// Seconds until a lifted foot is half back where the move has it, over the ground and in height.
const BACK: f32 = 0.07;
const RISES: f32 = 0.05;
/// Somebody lifts a foot over what it will reach in so many seconds, up to so far ahead.
const FORESEES: f32 = 0.12;
const FARTHEST: f32 = 0.45;
/// So much air below a shoe is enough to get it over the ground, in metres. What it swings higher than
/// that is taken off what the ground rises by, and so much higher it does not lie on its slope at all.
const CLEARS: f32 = 0.06;
const FREE: f32 = 0.30;

pub struct Foot {
    thigh: usize,
    shin: usize,
    foot: usize,
    toes: usize,
    /// How high the ankle is above the sole.
    high: f32,
    /// What the thigh hangs on, how thigh and shin go at rest, and how both and the foot are turned.
    hips: Option<usize>,
    bones: [Vec3; 2],
    leg_rest: [Quat; 2],
    rest: Quat,
    /// Where the ball stands, in the world, and which way the foot points there, as an
    /// angle to the left of south.
    stands: Option<(Vec3, f32)>,
    /// It couldn't stay, and is on its way to where the move has it.
    steps: bool,
    /// The leg behind him was too short, so it left the ground before the move lifts it.
    left: bool,
    /// Keep the extra room for a turn until this shoe leaves the ground.
    pivoting: bool,
    /// How high it is lifted for that.
    lifted: f32,
    /// How far its heel is up for a leg that is too short, in radians.
    rolled: f32,
    /// How much of his weight it carries, from 0 in the air to 1 soon after it has come down.
    firm: f32,
    /// How much higher its sole is than the move has it, to lie on the ground.
    raised: f32,
    /// How far it is from where the move has it, and how far it is turned to the left.
    shift: Rest,
    twist: f32,
    /// How far the ground below it is above the soles, and how steep it is. How high these soles were in
    /// the step before, and that ground itself.
    ground: f32,
    slope: f32,
    level: Option<(f32, f32)>,
    /// Where its ankle was in the step before, in the world.
    was: Vec3,
}

/// Where a foot shall be, in the world: its ankle, how it has turned since it was at rest,
/// its ball, and how far its toes are up from the ground, in radians.
#[derive(Clone, Copy)]
struct Goal {
    ankle: Vec3,
    turn: Quat,
    ball: Vec3,
    up: f32,
}

#[derive(Default)]
pub struct Stance {
    /// How far the hips have gone down for the lower foot, for legs that are too short, and for knees
    /// that are not locked.
    sunk: f32,
    short: f32,
    relaxed: f32,
    /// Recent changes of heading. A trailing shoe follows the path already
    /// travelled, while the foot reaching forward leads the turn.
    trail: f32,
    lead: f32,
}

impl Foot {
    pub fn new(rig: &Rig, side: &str) -> Option<Self> {
        let bone = |name: &str| rig.bone(&format!("{side}{name}"));
        let foot = bone("Foot")?;
        let (thigh, shin) = (bone("UpLeg")?, bone("Leg")?);
        let all = rig.at_rest();
        let rest = all[foot];
        Some(Self {
            thigh,
            shin,
            foot,
            toes: bone("ToeBase")?,
            high: rest.place.y,
            hips: rig.bones[thigh].parent,
            bones: [all[shin].place - all[thigh].place, rest.place - all[shin].place],
            leg_rest: [all[thigh].turn, all[shin].turn],
            rest: rest.turn,
            stands: None,
            steps: false,
            left: false,
            pivoting: false,
            lifted: 0.0,
            rolled: 0.0,
            firm: 0.0,
            raised: 0.0,
            shift: Rest::default(),
            twist: 0.0,
            ground: 0.0,
            slope: 0.0,
            level: None,
            was: Vec3::ZERO,
        })
    }

    /// The joint where his toes begin.
    pub fn ball(&self) -> usize {
        self.toes
    }

    pub fn leg(&self) -> [usize; 3] {
        [self.thigh, self.shin, self.foot]
    }

    /// Forgets where it stood, as after getting out of a car.
    pub fn lift(&mut self) {
        (self.stands, self.steps, self.left, self.lifted) = (None, false, false, 0.0);
        (self.pivoting, self.rolled, self.raised) = (false, 0.0, 0.0);
        (self.shift, self.twist, self.ground, self.slope, self.level) = (Rest::default(), 0.0, 0.0, 0.0, None);
    }

    /// What it stands on has taken it along.
    pub(super) fn goes_with(&mut self, by: &Carried) {
        if let Some((at, yaw)) = &mut self.stands {
            (*at, *yaw) = (by.place(*at).with_y(0.0), *yaw + by.turned);
        }
        (self.shift.off, self.shift.speed) = (by.way(self.shift.off), by.way(self.shift.speed));
        self.was = by.place(self.was);
        let up = by.to.y - by.from.y;
        self.level = self.level.map(|(soles, ground)| (soles + up, ground + up));
    }

    /// Takes a small step to where the move has it now, instead of staying where it stands.
    pub(super) fn steps_over(&mut self) {
        (self.stands, self.steps) = (None, true);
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
        self.left &= down;
        let down = down && !self.left;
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
        let lift = if self.steps || self.left { (0.4 * self.shift.off.length()).min(STEP_HIGH) } else { 0.0 };
        self.lifted += (lift - self.lifted) * smoothing(STEP, 0.03);
        let twist = Quat::from_rotation_y(self.twist);
        let stays = ball + self.shift.off + Vec3::Y * self.lifted;
        Goal { ankle: stays + twist * (ankle - ball), turn: twist * turn, ball: stays, up: ahead.y.clamp(0.0, 1.0).asin() }
    }

    /// Finds the ground below it.
    fn feel(&mut self, goal: &Goal, feet: Vec3, ground: &impl Fn(Vec3) -> Option<f32>, flies: bool) {
        // Of a runner whose heel comes up behind him a shoe points down and back.
        let ahead = (goal.turn * Vec3::X).cross(Vec3::Y).normalize_or(Vec3::Z);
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
        let goes = (goal.ankle - self.was).with_y(0.0);
        self.was = goal.ankle;
        // It follows a slope at once, wherever he himself is by now, and otherwise he would put it down
        // above a hill or in it. A kerb takes it a moment.
        let level = (!flies).then_some((feet.y, feet.y + height));
        if let (Some((soles, before)), Some((_, now))) = (self.level, level) {
            let rose = now - before;
            self.ground += soles - feet.y + if rose.abs() < 1.2 * goes.length() + 0.002 { rose } else { 0.0 };
        }
        self.level = level;
        if self.stands.is_none() && !flies {
            // What is ahead of it and higher than that slope will be there, it lifts over early.
            let reach = (goes / STEP * FORESEES).clamp_length_max(FARTHEST);
            let (own, rises) = (height, slope.tan());
            for share in [0.5, 1.0] {
                let there = own + rises * (BALL + share * reach.dot(ahead));
                height = height.max(own + below(reach * share + ahead * BALL).map_or(0.0, |it| it - there));
            }
        }
        let quick = smoothing(STEP, 0.045);
        self.ground += (height.clamp(-REACH, REACH) - self.ground) * quick;
        self.slope += (slope - self.slope) * quick;
    }
}

/// Bends the legs of somebody whose soles are at `feet` and who is turned by `level`, so
/// that their feet stand on the ground. `down` says which of them do so in the move, and
/// how far each turns there, and `far` how long his steps are, of those in the move.
pub fn stand(
    (both, stance): (&mut [Foot; 2], &mut Stance),
    placed: &mut [Joint],
    (feet, level): (Vec3, Quat),
    (down, swivels, steering): ([bool; 2], [f32; 2], f32),
    ground: impl Fn(Vec3) -> Option<f32>,
    flies: bool,
    (limits, far): (&Limits, f32),
) {
    stance.trail = (stance.trail - steering).clamp(-0.75, 0.75) * (1.0 - smoothing(STEP, 0.19));
    stance.lead += (steering * 2.5 - stance.lead) * smoothing(STEP, 0.045);
    let (mut index, mut lowest) = (0, f32::MAX);
    let goals = both.each_mut().map(|foot| {
        // Bend toward the new path without swinging the rear leg backwards
        // around the pelvis. Leave the source joints intact for the knee solve.
        let mut ankle = placed[foot.foot];
        let hip = placed[foot.thigh].place;
        let reach = (ankle.place - hip) * vec3(1.0, 1.0, far);
        let ahead = ((reach.z + 0.20) / 0.34).clamp(0.0, 1.0);
        let turn = stance.trail * (1.0 - ahead) + stance.lead * ahead;
        ankle.place = hip + Quat::from_rotation_y(turn) * reach;
        ankle.turn = Quat::from_rotation_y(stance.lead) * ankle.turn;
        // During a cut, pivot on the supporting shoe instead of forcing it
        // to lift just because the unmodified stride has rotated away.
        let mut goal = foot.goal(ankle, (feet, level), down[index], swivels[index], steering);
        index += 1;
        foot.feel(&goal, feet, &ground, flies);
        foot.raised *= 1.0 - smoothing(STEP, RISES);
        let mut swings = 0.0;
        if !flies {
            // Blending a long stride into a stop can put a shoe below the
            // recorded floor. Keep the lower end of the sole on this side of
            // the floor before tilting the whole shoe to the terrain. A shoe that
            // lifts leaves the floor softly, not all at once.
            let sole = |along| (goal.ankle + goal.turn * vec3(0.0, -foot.high, along)).y;
            let gap = sole(HEEL).min(sole(BALL)) - feet.y;
            foot.raised = if foot.stands.is_some() { -gap } else { foot.raised.max(-gap) };
            goal.ankle.y += foot.raised;
            goal.ball.y += foot.raised;
            swings = (gap + foot.raised - CLEARS).max(0.0);
        }
        // Uphill the toes point up, which is a turn against the one around x. A shoe that swings
        // high above the ground does not go up with it as well: the heel of somebody who runs up a
        // steep hill would come up beside his hip.
        let across = goal.turn * Vec3::X;
        let tilt = -foot.slope * (1.0 - swings / FREE).max(0.0);
        let tilt = Quat::from_axis_angle(vec3(across.x, 0.0, across.z).normalize_or(Vec3::X), tilt);
        let up = Vec3::Y * (foot.ground - foot.ground.clamp(0.0, swings));
        lowest = lowest.min(foot.ground + swings);
        // The heel and the ball stay on the slope, however high they are above it.
        let base = vec3(goal.ankle.x, feet.y, goal.ankle.z);
        let onto = |it: Vec3| base + up + tilt * (it - base);
        goal = Goal { ankle: onto(goal.ankle), turn: tilt * goal.turn, ball: onto(goal.ball), ..goal };
        Goal { ankle: level.conjugate() * (goal.ankle - feet), turn: level.conjugate() * goal.turn, ball: level.conjugate() * (goal.ball - feet), ..goal }
    });
    let lowest = if flies { 0.0 } else { lowest };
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
        let reach = STRAIGHT * (thigh + shin);
        let lifts = if goal.ball.z < hip.z { 0.05 } else { 0.0 };
        short = short.max(hip.y - goal.ankle.y - lifts - (reach * reach - across * across).max(0.2).sqrt());
    }
    let relaxed = if flies { 0.0 } else { RELAXES };
    stance.relaxed += (relaxed - stance.relaxed) * smoothing(STEP, 0.1);
    let short = if flies { 0.0 } else { (short - stance.relaxed).clamp(0.0, 0.25) };
    stance.short += (short - stance.short) * smoothing(STEP, if short > stance.short { 0.03 } else { 0.1 });
    for joint in placed.iter_mut() {
        joint.place.y += stance.sunk - stance.short - stance.relaxed;
    }
    for (foot, goal) in both.iter_mut().zip(goals) {
        let long = long(foot, placed);
        bend(foot, placed, goal, long, limits);
    }
}

/// Bends one leg, so that its foot is where it shall be, as far as its joints go.
fn bend(foot: &mut Foot, placed: &mut [Joint], goal: Goal, (thigh, shin): (f32, f32), limits: &Limits) {
    let hip = placed[foot.thigh].place;
    let ankle = placed[foot.foot].place;
    let farthest = STRAIGHT * (thigh + shin);
    let (mut target, mut turn) = (goal.ankle, goal.turn);
    let across = goal.turn * Vec3::X;
    let lifted = |more: f32| {
        let lift = Quat::from_axis_angle(across, more);
        (goal.ball + lift * (goal.ankle - goal.ball), lift * goal.turn)
    };
    // Only a planted shoe rolls around the ball. In mid-swing that
    // correction would whip the toe around when the leg straightens.
    let mut rolled = 0.0;
    if foot.stands.is_some() && target.distance(hip) > farthest {
        let on_toes = -(goal.turn * Vec3::Z).y.clamp(-1.0, 1.0).asin();
        let (mut low, mut high) = (0.0, HEEL_UP.min((ON_TOES - on_toes).max(0.0)));
        for _ in 0..8 {
            let half = 0.5 * (low + high);
            if lifted(half).0.distance(hip) > farthest { low = half } else { high = half }
        }
        foot.left = high > LEAVES && goal.ball.z < hip.z - 0.15;
        if lifted(high).0.distance(hip) < target.distance(hip) {
            rolled = high;
        }
    }
    // Once the shoe lifts, a heel that was up for that comes down within some moments, not in one.
    foot.rolled = if foot.stands.is_some() { rolled } else { foot.rolled * (1.0 - smoothing(STEP, 0.04)) };
    if foot.rolled > 1e-3 {
        (target, turn) = lifted(foot.rolled);
    }
    // With its knee bent as far as that goes a leg is still so long.
    let folded = limits.bends(foot.shin).to_radians().cos();
    let nearest = (thigh * thigh + shin * shin + 2.0 * thigh * shin * folded).sqrt();
    let was = (ankle - hip).normalize_or(Vec3::NEG_Y);
    // A leg that swings over ground that falls away stretches for it softly, and does not snap straight.
    foot.firm += (if foot.stands.is_some() { 1.0 } else { 0.0 } - foot.firm) * smoothing(STEP, 0.03);
    let (own, firm) = (ankle.distance(hip), foot.firm);
    let room = (farthest - own).max(1e-3);
    let stretched = |far: f32| if far > own { far.min(farthest) * firm + (own + room * (1.0 - (-(far - own) / room).exp())) * (1.0 - firm) } else { far };
    let [thigh_rest, shin_rest] = foot.leg_rest;
    let axis = placed[foot.thigh].turn * thigh_rest.conjugate() * Vec3::X;
    let hips = foot.hips.map_or(Quat::IDENTITY, |it| placed[it].turn);
    // Which way it goes to an ankle, how long it is then, and where its knee points: to where the axis
    // that it has lets it bend, and never the other way, as it might seem for a moment while one move
    // goes over to another.
    let there = |at: Vec3| {
        let long = stretched(at.distance(hip)).clamp(nearest, farthest);
        let way = (at - hip).normalize_or(was);
        (way, long, Quat::from_rotation_arc(was, way) * was.cross(axis).normalize_or(Vec3::Z))
    };
    let turns = |(way, long, points): (Vec3, f32, Vec3), sole: Quat| {
        let along = (thigh * thigh - shin * shin + long * long) / (2.0 * long);
        let bent = way * along + points * (thigh * thigh - along * along).max(0.0).sqrt();
        let upper = leg_turned(foot.bones[0], bent, way, points) * thigh_rest;
        let lower = leg_turned(foot.bones[1], way * long - bent, way, points) * shin_rest;
        [(foot.thigh, hips.conjugate() * upper), (foot.shin, upper.conjugate() * lower), (foot.foot, lower.conjugate() * sole * foot.rest)]
    };
    let sole = [HEEL, BALL].map(|along| vec3(0.0, -foot.high, along));
    (target, turn) = limits.heel(foot.foot, (target, turn), (sole, goal.up), |at, sole| turns(there(at), sole)[2].1);
    let (way, long, points) = there(target);
    let points = limits.steered(points, way, |points| turns((way, long, points), turn));
    let [upper, lower, sole] = turns((way, long, points), turn).map(|(bone, turn)| limits.held(bone, turn));
    let was = placed[foot.foot];
    placed[foot.thigh].turn = hips * upper;
    let shin = Joint { turn: placed[foot.thigh].turn * lower, place: hip + placed[foot.thigh].turn * thigh_rest.conjugate() * foot.bones[0] };
    let now = Joint { turn: shin.turn * sole, place: shin.place + shin.turn * shin_rest.conjugate() * foot.bones[1] };
    placed[foot.shin] = shin;
    // The toes lie as they did against the ground, however far the heel lifts for a short leg. When all of
    // the shoe comes down they do so with it.
    let toes = now.after(was.inverse().after(placed[foot.toes]));
    let heel = now.turn * foot.rest.conjugate() * goal.turn.conjugate();
    let lifts = heel.angle_between(Quat::IDENTITY);
    let heel = Quat::IDENTITY.slerp(heel, (lifts - goal.up).max(0.0) / lifts.max(1e-4));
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
        let mut foot = Foot::new(&rig, "Left").unwrap();
        for knee in [-0.03, 0.0, 0.03] {
            for (up, along) in [(0.12, 0.0), (0.2, 0.35), (0.25, -0.2)] {
                let mut placed = rig.at_rest();
                placed[1].place.z += knee;
                let ankle = vec3(0.1, up, along);
                bend(&mut foot, &mut placed, Goal { ankle, turn: Quat::IDENTITY, ball: ankle + vec3(0.0, -0.1, BALL), up: 0.0 }, (0.45, 0.45), &Limits::of(&rig));
                let [hip, bent, end] = [0, 1, 2].map(|bone| placed[bone].place);
                // Its heel comes up a little where the shin leans too far over it.
                assert!(end.distance(ankle) < if along < 0.0 { 0.02 } else { 0.01 }, "the foot is at {end}, not {ankle}");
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
