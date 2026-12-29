//! How far the joints of a person go: the one place that knows it, for the player as well as for
//! everybody in the streets.
//!
//! A joint is told by three angles, as a doctor would measure them on somebody who stands
//! upright with hanging arms: how far the bone swings `ahead`, how far it swings `aside`, away from
//! the middle of the body, and how far it is twisted around itself, its front turning outwards.
//! All of them are 0 for a bone that goes straight on from the one before, and for a foot that
//! stands flat below its shin. They are counted from the middle of what the joint can do, so that
//! none of them ever leaps while it does no more than that.

use std::f32::consts::PI;

use glam::{Mat3, Quat, Vec3, vec3};
use studio_assets::people::{Joint, Rig};

use crate::crowd::{ARM, FINGERS, FOOT, FOREARM, HAND, HEAD, HIPS, NECK, SHIN, SHOULDER, SPINE, SPINE1, SPINE2, THIGH, TOES};
use crate::math::turn_between;

/// A kind of joint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// No joint, but how the hips of somebody lean who is on their feet.
    Stance,
    /// One of the three parts that the back has.
    Back,
    Neck,
    Head,
    Collar,
    Shoulder,
    Elbow,
    Wrist,
    Hip,
    Knee,
    Ankle,
    Toes,
}

/// How far a kind of joint goes, from one angle to another, in degrees.
struct Range {
    kind: Kind,
    ahead: [f32; 2],
    aside: [f32; 2],
    twist: [f32; 2],
}

const fn range(kind: Kind, ahead: [f32; 2], aside: [f32; 2], twist: [f32; 2]) -> Range {
    Range { kind, ahead, aside, twist }
}

/// All of them, for somebody who is not trained and whom something forces: what doctors measure when
/// they move a joint for somebody. A hip goes up to the chest with a bent knee and 28 degrees back,
/// a knee bends one way only, and a back turns by 54 degrees in its three parts together. An elbow does
/// so, too; but the recordings tell its bend and the turning of the upper arm mixed up, and whoever
/// swings an arm back seems to bend it by 17 degrees the other way and by 31 to the side.
const RANGES: [Range; 12] = [
    range(Kind::Stance, [-18.0, 42.0], [-18.0, 18.0], [-50.0, 50.0]),
    range(Kind::Back, [-14.0, 30.0], [-15.0, 15.0], [-18.0, 18.0]),
    range(Kind::Neck, [-35.0, 35.0], [-25.0, 25.0], [-42.0, 42.0]),
    range(Kind::Head, [-35.0, 35.0], [-25.0, 25.0], [-48.0, 48.0]),
    range(Kind::Collar, [-30.0, 30.0], [-15.0, 45.0], [-30.0, 30.0]),
    range(Kind::Shoulder, [-55.0, 180.0], [-50.0, 130.0], [-90.0, 90.0]),
    range(Kind::Elbow, [-20.0, 158.0], [-35.0, 45.0], [-95.0, 95.0]),
    range(Kind::Wrist, [-35.0, 35.0], [-80.0, 80.0], [-40.0, 40.0]),
    range(Kind::Hip, [-28.0, 134.0], [-32.0, 58.0], [-48.0, 48.0]),
    range(Kind::Knee, [-5.0, 155.0], [-8.0, 8.0], [-30.0, 30.0]),
    range(Kind::Ankle, [-66.0, 42.0], [-25.0, 25.0], [-32.0, 32.0]),
    range(Kind::Toes, [-45.0, 70.0], [-12.0, 12.0], [-12.0, 12.0]),
];

/// So much further than that a joint can be forced, in degrees: it resists more and more.
pub const GIVES: f32 = 6.0;
/// Within so many radians of the far side, from where it could as well have come from the other
/// end, a joint that is forced goes back to its middle: so it never leaps from one end to the other.
const HALFWAY: f32 = 0.7;

/// One joint of somebody.
#[derive(Clone, Debug)]
struct Own {
    kind: Kind,
    /// 1 on the left and for what is in the middle, -1 on the right.
    side: f32,
    /// How the bone before it and its own are turned at rest.
    before: Quat,
    rest: Quat,
    /// From the axes of somebody who stands into those in which the bone before goes straight down.
    frame: Quat,
    /// From how the bone goes at rest to the middle of all that it can do, and which way it goes there.
    base: Quat,
    middle: Vec3,
    /// The axes around which it swings ahead and aside from there.
    axes: [Vec3; 2],
    /// 1 if a turn around the way that the bone goes is one outwards, and -1 if it is one inwards.
    outwards: f32,
    least: [f32; 3],
    most: [f32; 3],
}

/// The joints of somebody, by their bones.
#[derive(Clone, Debug)]
pub struct Limits {
    own: Vec<Option<Own>>,
    stance: Own,
}

/// Which way a bone goes that is told as 0, and the axes around which one of the left side swings
/// ahead and aside from there. A knee bends the other way.
fn axes_of(kind: Kind) -> [Vec3; 3] {
    match kind {
        Kind::Stance | Kind::Back | Kind::Neck | Kind::Head => [Vec3::Y, Vec3::X, Vec3::NEG_Z],
        Kind::Ankle | Kind::Toes => [Vec3::Z, Vec3::NEG_X, Vec3::Y],
        Kind::Collar => [Vec3::X, Vec3::NEG_Y, Vec3::Z],
        Kind::Knee => [Vec3::NEG_Y, Vec3::X, Vec3::Z],
        Kind::Shoulder | Kind::Elbow | Kind::Wrist | Kind::Hip => [Vec3::NEG_Y, Vec3::NEG_X, Vec3::Z],
    }
}

/// What is right as if it was left, and the other way round.
fn mirrored(it: Quat) -> Quat {
    Quat::from_xyzw(it.x, -it.y, -it.z, it.w)
}

/// Lets something go from the one to the other, and resist beyond that. `middle` is between them.
fn resists(it: f32, [low, high]: [f32; 2]) -> f32 {
    let gives = GIVES.to_radians();
    let over = |by: f32| gives * (1.0 - (-by / gives).exp());
    if it > high {
        high + over(it - high)
    } else if it < low {
        low - over(low - it)
    } else {
        it
    }
}

impl Own {
    /// `from` is how the bone before it goes and `along` how its own one does, both at rest.
    fn new(kind: Kind, side: f32, turns: [Quat; 2], ways: [Vec3; 2]) -> Self {
        let range = RANGES.iter().find(|it| it.kind == kind).expect("every kind of joint has a range");
        Self::with((kind, [range.ahead, range.aside, range.twist].map(|it| it.map(f32::to_radians))), side, turns, ways)
    }

    fn with((kind, ranges): (Kind, [[f32; 2]; 3]), side: f32, [before, rest]: [Quat; 2], [from, along]: [Vec3; 2]) -> Self {
        let left = |it: Vec3| if side < 0.0 { vec3(-it.x, it.y, it.z) } else { it }.normalize();
        let [zero, first, second] = axes_of(kind);
        let along = match kind {
            // The joints of a back and a neck do not lie above each other, and nobody is told how
            // collar bones and toes lie.
            Kind::Stance | Kind::Back | Kind::Neck | Kind::Head | Kind::Collar | Kind::Toes => zero,
            // A foot is flat at rest.
            Kind::Ankle => left(along.with_y(0.0)),
            _ => left(along),
        };
        // Knees, elbows, wrists and ankles are measured from the bone before them.
        let frame = match kind {
            Kind::Knee | Kind::Elbow | Kind::Wrist | Kind::Ankle => Quat::from_rotation_arc(Vec3::NEG_Y, left(from)),
            _ => Quat::IDENTITY,
        };
        let [ahead, aside, _] = ranges.map(|[low, high]| 0.5 * (low + high));
        let middle = Quat::from_axis_angle(first, ahead) * Quat::from_axis_angle(second, aside) * zero;
        let first = (first - middle * first.dot(middle)).normalize();
        let second = (second - middle * second.dot(middle) - first * second.dot(first)).normalize();
        Self {
            kind,
            side,
            before,
            rest,
            frame,
            base: Quat::from_rotation_arc(frame.inverse() * along, middle),
            middle,
            axes: [first, second],
            outwards: if zero == Vec3::NEG_Y { -1.0 } else { 1.0 },
            least: ranges.map(|it| it[0]),
            most: ranges.map(|it| it[1]),
        }
    }

    /// How far it is turned from its middle, as if it was a left one of somebody who stands, if it
    /// has turned like this against the bone before it since they stood at rest.
    fn off(&self, moved: Quat) -> Quat {
        let it = if self.side < 0.0 { mirrored(moved) } else { moved };
        let it = self.frame.inverse() * it * self.frame * self.base.inverse();
        if it.w < 0.0 { -it } else { it }
    }

    /// The other way round.
    fn back(&self, off: Quat) -> Quat {
        let it = self.frame * off * self.base * self.frame.inverse();
        if self.side < 0.0 { mirrored(it) } else { it }
    }

    fn moved(&self, turn: Quat) -> Quat {
        self.before * turn * self.rest.inverse()
    }

    fn at_middle(&self, part: usize) -> f32 {
        0.5 * (self.least[part] + self.most[part])
    }

    /// The three angles for something that is so far from its middle, in radians.
    fn angles(&self, off: Quat) -> [f32; 3] {
        // First a twist around the way that it goes there, then a swing away from it.
        let twist = 2.0 * off.xyz().dot(self.middle).atan2(off.w);
        let swing = off * Quat::from_axis_angle(self.middle, twist).inverse();
        let swing = (if swing.w < 0.0 { -swing } else { swing }).to_scaled_axis();
        let twist = self.outwards * turn_between(0.0, twist);
        [self.at_middle(0) + swing.dot(self.axes[0]), self.at_middle(1) + swing.dot(self.axes[1]), twist]
    }

    /// The other way round.
    fn at(&self, [ahead, aside, twist]: [f32; 3]) -> Quat {
        let swing = self.axes[0] * (ahead - self.at_middle(0)) + self.axes[1] * (aside - self.at_middle(1));
        Quat::from_scaled_axis(swing) * Quat::from_axis_angle(self.middle, self.outwards * twist)
    }

    /// How far its swing has got to the edge of what it can do, which is at 1: as far ahead as it goes
    /// a bone does not swing quite as far aside.
    fn swung(&self, angles: [f32; 3]) -> f32 {
        let share = |part: usize| 2.0 * (angles[part] - self.at_middle(part)) / (self.most[part] - self.least[part]);
        (share(0).powi(4) + share(1).powi(4)).sqrt().sqrt()
    }

    fn is_within(&self, angles: [f32; 3]) -> bool {
        self.swung(angles) <= 1.0 && (self.least[2]..=self.most[2]).contains(&angles[2])
    }

    /// As far as they go.
    fn held(&self, angles: [f32; 3]) -> [f32; 3] {
        let away = |part: usize| angles[part] - self.at_middle(part);
        let keeps = |far: f32| ((PI - far) / HALFWAY).clamp(0.0, 1.0);
        // Of a bone that has swung to the far side nobody can tell how it is twisted.
        let swings = keeps(away(0).hypot(away(1)));
        let mut held = [0, 1, 2].map(|part| resists(angles[part], [self.least[part], self.most[part]]));
        let round = (1.0 / self.swung(held)).clamp(0.0, 1.0);
        for (part, keeps) in [swings * round, swings * round, swings * keeps(away(2).abs())].into_iter().enumerate() {
            held[part] = self.at_middle(part) + (held[part] - self.at_middle(part)) * keeps;
        }
        held
    }

    /// The same for how the bone is turned against the one before.
    fn hold(&self, turn: Quat) -> Quat {
        let angles = self.angles(self.off(self.moved(turn)));
        if self.is_within(angles) { turn } else { self.turned(self.held(angles)) }
    }

    /// How the bone is turned against the one before for these angles.
    fn turned(&self, angles: [f32; 3]) -> Quat {
        (self.before.inverse() * self.back(self.at(angles)) * self.rest).normalize()
    }
}

/// What the bones of a skeleton are called that have a joint at their beginning, on the left
/// side, with what comes after them.
const NAMES: [(&str, Kind, &str); 13] = [
    ("Spine", Kind::Back, "Spine1"),
    ("Spine1", Kind::Back, "Spine2"),
    ("Spine2", Kind::Back, "Neck"),
    ("Neck", Kind::Neck, "Head"),
    ("Head", Kind::Head, ""),
    ("LeftShoulder", Kind::Collar, "LeftArm"),
    ("LeftArm", Kind::Shoulder, "LeftForeArm"),
    ("LeftForeArm", Kind::Elbow, "LeftHand"),
    ("LeftHand", Kind::Wrist, "LeftHandMiddle1"),
    ("LeftUpLeg", Kind::Hip, "LeftLeg"),
    ("LeftLeg", Kind::Knee, "LeftFoot"),
    ("LeftFoot", Kind::Ankle, "LeftToeBase"),
    ("LeftToeBase", Kind::Toes, ""),
];

impl Limits {
    /// Those of the player.
    pub fn of(rig: &Rig) -> Self {
        let rest = rig.at_rest();
        let mut own: Vec<Option<Own>> = rig.bones.iter().map(|_| None).collect();
        for (side, left) in [("Left", 1.0), ("Right", -1.0)] {
            for (name, kind, next) in NAMES.into_iter().filter(|it| left > 0.0 || it.0.starts_with("Left")) {
                let bone = |name: &str| rig.bone(&name.replace("Left", side));
                let Some((index, parent)) = bone(name).and_then(|it| Some((it, rig.bones[it].parent?))) else { continue };
                let goes = |from: usize, to: usize| rest[to].place - rest[from].place;
                let along = bone(next).map_or(Vec3::NEG_Y, |it| goes(index, it));
                own[index] = Some(Own::new(kind, left, [rest[parent].turn, rest[index].turn], [goes(parent, index), along]));
            }
        }
        let hips = rest.first().map_or(Quat::IDENTITY, |it| it.turn);
        Self { own, stance: Own::new(Kind::Stance, 1.0, [Quat::IDENTITY, hips], [Vec3::Y; 2]) }
    }

    /// Those of somebody in the streets, whose bones are at these places while they stand relaxed.
    pub(crate) fn crowd(at: &[Vec3]) -> Self {
        let mut own: Vec<Option<Own>> = at.iter().map(|_| None).collect();
        let mut add = |kind: Kind, left: f32, [parent, index]: [usize; 2], next: Option<usize>| {
            let along = next.map_or(Vec3::NEG_Y, |it| at[it] - at[index]);
            own[index] = Some(Own::new(kind, left, [Quat::IDENTITY; 2], [at[index] - at[parent], along]));
        };
        for (bone, kind) in [(SPINE, Kind::Back), (SPINE1, Kind::Back), (SPINE2, Kind::Back), (NECK, Kind::Neck), (HEAD, Kind::Head)] {
            add(kind, 1.0, [bone - 1, bone], None);
        }
        for (left, (arm, leg)) in [1.0, -1.0].into_iter().zip(SHOULDER.into_iter().zip(THIGH)) {
            add(Kind::Collar, left, [SPINE2, arm], None);
            for (kind, part, next) in [(Kind::Shoulder, ARM, FOREARM), (Kind::Elbow, FOREARM, HAND), (Kind::Wrist, HAND, FINGERS)] {
                add(kind, left, [arm + part - 1, arm + part], Some(arm + next));
            }
            add(Kind::Hip, left, [HIPS, leg], Some(leg + SHIN));
            add(Kind::Knee, left, [leg, leg + SHIN], Some(leg + FOOT));
            add(Kind::Ankle, left, [leg + SHIN, leg + FOOT], Some(leg + TOES));
            add(Kind::Toes, left, [leg + FOOT, leg + TOES], None);
        }
        Self { own, stance: Own::new(Kind::Stance, 1.0, [Quat::IDENTITY; 2], [Vec3::Y; 2]) }
    }

    /// The same for somebody who has sat on the ground with crossed legs since they were a child: their thighs swing further
    /// apart, and turn much further outwards.
    pub(crate) fn supple(mut self, at: &[Vec3]) -> Self {
        const HIP: [[f32; 2]; 3] = [[-28.0, 134.0], [-32.0, 84.0], [-48.0, 118.0]];
        for (left, leg) in [1.0, -1.0].into_iter().zip(THIGH) {
            let ways = [at[leg] - at[HIPS], at[leg + SHIN] - at[leg]];
            self.own[leg] = Some(Own::with((Kind::Hip, HIP.map(|it| it.map(f32::to_radians))), left, [Quat::IDENTITY; 2], ways));
        }
        self
    }

    fn joint(&self, bone: usize) -> Option<&Own> {
        self.own.get(bone)?.as_ref()
    }

    /// The kind of joint at the beginning of a bone, and 1 on the left side, -1 on the right one.
    pub fn kind(&self, bone: usize) -> Option<(Kind, f32)> {
        self.joint(bone).map(|it| (it.kind, it.side))
    }

    /// How far it swings ahead and aside and how far it is twisted, in degrees, if its bone is
    /// turned like this against the one before.
    pub fn angles(&self, bone: usize, turn: Quat) -> Option<[f32; 3]> {
        self.joint(bone).map(|it| it.angles(it.off(it.moved(turn))).map(f32::to_degrees))
    }

    /// How a joint would rather have it that hangs limp and has been turned like this: from half of the
    /// way on between how somebody stands and as far as it goes, flesh holds it back.
    pub(crate) fn eased(&self, bone: usize, turn: Quat) -> Quat {
        let Some(it) = self.joint(bone) else { return turn };
        let angles = it.angles(it.off(it.moved(turn)));
        it.turned([0, 1, 2].map(|part| angles[part].clamp(0.5 * it.least[part], 0.5 * it.most[part])))
    }

    /// How far a knee or an elbow bends, in degrees.
    pub(crate) fn bends(&self, bone: usize) -> f32 {
        self.joint(bone).map_or(150.0, |it| it.most[0].to_degrees())
    }

    /// How far beyond its limits that is, in degrees, for each of the three.
    pub fn beyond(&self, bone: usize, turn: Quat) -> Option<[f32; 3]> {
        let it = self.joint(bone)?;
        let angles = it.angles(it.off(it.moved(turn)));
        let round = 1.0 - (1.0 / it.swung(angles)).min(1.0);
        let over = |part: usize| (it.least[part] - angles[part]).max(angles[part] - it.most[part]).max(0.0);
        // At an edge that is round, both parts of the swing go a little too far.
        let swung = |part: usize| over(part).max(round * (angles[part] - it.at_middle(part)).abs());
        Some([swung(0), swung(1), over(2)].map(f32::to_degrees))
    }

    /// The same joint for the physics, or several of them that follow each other as one: how it is
    /// turned as seen from the piece before it and from its own one, so that its first axis goes along
    /// the bone in the middle of all that it can do and both are the same there, and how far it turns
    /// around each of its axes, in radians. Everybody who has these bones stands upright at rest.
    pub(crate) fn hangs(&self, bones: &[usize]) -> Option<([Quat; 2], [[f32; 2]; 3])> {
        let first = self.joint(*bones.first()?)?;
        let mut ranges = [[0.0; 2]; 3];
        for it in bones.iter().filter_map(|it| self.joint(*it)) {
            (0..3).for_each(|part| ranges[part] = [ranges[part][0] + it.least[part], ranges[part][1] + it.most[part]]);
        }
        let all = Own::with((first.kind, ranges), first.side, [Quat::IDENTITY; 2], [Vec3::NEG_Y; 2]);
        let it = if bones.len() > 1 { &all } else { first };
        let axes = Mat3::from_cols(it.middle, it.axes[0], it.middle.cross(it.axes[0]));
        // What is right is the picture of what is left in a mirror, and its first axis goes the other way.
        let turned = |frame: Quat| {
            let it = Mat3::from_quat(frame) * axes;
            let seen = |axis: Vec3| vec3(-axis.x, axis.y, axis.z);
            Quat::from_mat3(&if first.side < 0.0 { Mat3::from_cols(-seen(it.x_axis), seen(it.y_axis), seen(it.z_axis)) } else { it })
        };
        let half = |part: usize| 0.5 * (it.most[part] - it.least[part]);
        let twist = [it.outwards * it.least[2], it.outwards * it.most[2]];
        let twist = [twist[0].min(twist[1]), twist[0].max(twist[1])];
        let frames = [turned(it.frame), turned(it.frame * it.base.inverse())];
        Some((frames, [twist, [-half(0), half(0)], [-half(1), half(1)]]))
    }

    /// Somebody in any way that their joints allow, always the same one for a number.
    #[cfg(test)]
    pub(crate) fn some_posture(&self, round: u32, mut from: crate::crowd::Posture) -> crate::crowd::Posture {
        let chance = |index: u32| ((round * 131 + index) as f32 * 12.9898).sin().mul_add(43758.547, 0.0).rem_euclid(1.0);
        for (bone, turn) in from.turns.iter_mut().enumerate() {
            let Some(it) = self.joint(bone) else { continue };
            let angles = [0, 1, 2].map(|part| it.least[part] + (it.most[part] - it.least[part]) * (0.04 + 0.92 * chance(3 * bone as u32 + part as u32)));
            // Where the edge is round they do not get into the corner.
            let round = (1.0 / it.swung(angles)).min(1.0);
            let angles = [0, 1, 2].map(|part| if part < 2 { it.at_middle(part) + (angles[part] - it.at_middle(part)) * round } else { angles[part] });
            *turn = it.back(it.at(angles));
        }
        from
    }

    /// How a bone is turned that shall be turned like this against the one before, as far as its
    /// joint goes.
    pub(crate) fn held(&self, bone: usize, turn: Quat) -> Quat {
        self.joint(bone).map_or(turn, |it| it.hold(turn))
    }

    /// How the hips of somebody are turned in their own frame who is on their feet, as far as anybody
    /// leans there without falling over.
    pub(crate) fn upright(&self, hips: Quat) -> Quat {
        self.stance.hold(hips)
    }

    /// The same for all bones of a posture.
    pub(crate) fn hold(&self, turns: &mut [Quat]) {
        for (bone, turn) in turns.iter_mut().enumerate() {
            *turn = self.held(bone, *turn);
        }
    }

    /// The same for bones that have their places already, of which each knows the one that it hangs
    /// on. The first one stays where it is, and whatever hangs on a joint that is held goes along.
    pub(crate) fn hold_placed(&self, rig: &Rig, placed: &mut [Joint]) {
        // Where each bone was before anything was held, as long as something is.
        let mut was: Vec<Joint> = Vec::new();
        for index in 0..placed.len() {
            let Some(parent) = rig.bones[index].parent else { continue };
            let own = was.get(parent).unwrap_or(&placed[parent]).inverse().after(*was.get(index).unwrap_or(&placed[index]));
            let turn = self.held(index, own.turn);
            if was.is_empty() && turn != own.turn {
                was = placed.to_vec();
            }
            if !was.is_empty() {
                placed[index] = placed[parent].after(Joint { turn, ..own });
            }
        }
    }

    /// How far hips have to tip back for a thigh that is turned like this against them, in radians: it
    /// swings no further ahead than it can, and a little less the further it is aside.
    pub(crate) fn tips(&self, bone: usize, turn: Quat) -> f32 {
        let Some(it) = self.joint(bone) else { return 0.0 };
        let angles = it.angles(it.off(it.moved(turn)));
        let half = |part: usize| 0.5 * (it.most[part] - it.least[part]);
        let aside = ((angles[1] - it.at_middle(1)) / half(1)).abs().min(0.95);
        (angles[0] - it.at_middle(0) - half(0) * (1.0 - aside.powi(4)).sqrt().sqrt()).max(0.0)
    }

    /// Where the ankle of a foot is and how the foot is turned that stands `at` a place, turned like
    /// that since it was at rest. If the shin leans further over it than the ankle bends, as in a deep
    /// squat, toes that are `up` so far come down first, around the `back` of the shoe, and then its heel
    /// comes up, around the `ball`, both as seen from the ankle at rest. `bent` tells how the bone of the
    /// foot is turned against the shin then.
    pub(crate) fn heel(&self, bone: usize, (mut at, mut turn): (Vec3, Quat), ([back, ball], mut up): ([Vec3; 2], f32), bent: impl Fn(Vec3, Quat) -> Quat) -> (Vec3, Quat) {
        let Some(it) = self.joint(bone) else { return (at, turn) };
        for _ in 0..4 {
            let over = 0.8 * (it.angles(it.off(it.moved(bent(at, turn))))[0] - it.most[0]);
            if over <= 0.0 {
                break;
            }
            let lowers = over.min(up);
            up -= lowers;
            for (by, stands) in [(lowers, back), (over - lowers, ball)] {
                let there = at + turn * stands;
                turn = Quat::from_axis_angle(turn * Vec3::X, by) * turn;
                at = there - turn * stands;
            }
        }
        (at, turn)
    }

    /// `share` of the way from one turn of a bone to another one, joint by joint: on that way nothing
    /// ever goes further than at its two ends, which the shortest way in space does not know.
    pub(crate) fn between(&self, bone: usize, [from, to]: [Quat; 2], share: f32) -> Quat {
        let Some(it) = self.joint(bone) else { return from.slerp(to, share) };
        let [a, b] = [from, to].map(|turn| it.angles(it.off(it.moved(turn))));
        let angles = [0, 1, 2].map(|part| a[part] + (b[part] - a[part]) * share);
        it.turned(angles)
    }

    /// Where a knee or an elbow points that shall point there, as far as the joints of its limb allow
    /// that. Both ends of the limb stay where they are, `way` from each other, and it goes around
    /// between them. `turns` tells how the bones of the limb are turned if it points somewhere. A knee
    /// goes around for a hip that is twisted too far and for a foot that points too far aside.
    pub(crate) fn steered(&self, points: Vec3, way: Vec3, turns: impl Fn(Vec3) -> [(usize, Quat); 3]) -> Vec3 {
        const TRIES: usize = 6;
        /// To find out what turning a little does, and no more than that at once, in radians.
        const LITTLE: f32 = 0.02;
        const MOST: f32 = 0.7;
        let axis = way.normalize_or(Vec3::NEG_Y);
        let there = |by: f32| Quat::from_axis_angle(axis, by) * points;
        let angles = |by: f32| turns(there(by)).map(|(bone, turn)| self.joint(bone).map(|it| (it, it.angles(it.off(it.moved(turn))))));
        let over = |(own, angles): &(&Own, [f32; 3])| {
            let counts = match own.kind {
                Kind::Shoulder => [true; 3],
                Kind::Hip => [false, true, true],
                Kind::Ankle => [false, true, false],
                _ => [false; 3],
            };
            [0, 1, 2].map(|part| if counts[part] { angles[part] - angles[part].clamp(own.least[part], own.most[part]) } else { 0.0 })
        };
        let mut by = 0.0;
        for _ in 0..TRIES {
            let now = angles(by);
            if now.iter().flatten().all(|it| over(it) == [0.0; 3]) {
                break;
            }
            let (mut pull, mut stiff) = (0.0, 0.05);
            for (now, next) in now.into_iter().flatten().zip(angles(by + LITTLE).into_iter().flatten()) {
                for (part, over) in over(&now).into_iter().enumerate().filter(|it| it.1 != 0.0) {
                    let goes = turn_between(now.1[part], next.1[part]) / LITTLE;
                    (pull, stiff) = (pull + goes * over, stiff + goes * goes);
                }
            }
            by -= (pull / stiff).clamp(-MOST, MOST);
        }
        there(by)
    }
}

/// No forearm and no hand turns further than that. Halfway round it could as well turn the other way:
/// there it doesn't turn at all, so that it never leaps from one side to the other.
pub(crate) fn within(turn: f32, most: f32) -> f32 {
    const NEAR: f32 = 0.9;
    turn.clamp(-most, most) * ((PI - turn.abs()) / NEAR).clamp(0.0, 1.0)
}

/// How the thigh or the shin of a leg has turned since somebody stood at rest, where it went along
/// `rest`. It goes along `now`, the ankle lies `way` from the hip, and the knee points `ahead`: around
/// the one axis that a knee has. The front of a thigh is no measure for that: once the heel is close
/// to the seat it looks away from where the knee points.
pub(crate) fn leg_turned(rest: Vec3, now: Vec3, way: Vec3, ahead: Vec3) -> Quat {
    let hinged = |bone: Vec3, way: Vec3, ahead: Vec3| {
        let (up, way) = (-bone.normalize_or(Vec3::NEG_Y), way.normalize_or(Vec3::NEG_Y));
        let across = (ahead - way * ahead.dot(way)).normalize_or(Vec3::Z).cross(way);
        let across = (across - up * across.dot(up)).normalize_or(Vec3::X);
        Quat::from_mat3(&Mat3::from_cols(across, up, across.cross(up)))
    };
    hinged(now, way, ahead) * hinged(rest, rest, Vec3::Z).inverse()
}

/// How the upper arm has turned since somebody stood at rest, and how far the lower one is folded
/// against it. The arm went along `rest` then, with its elbow around `hinge` and what makes the lower
/// one bend around that alone, and goes along `now`, with its elbow pointing `out`.
pub(crate) fn arm_turned(rest: [Vec3; 2], (hinge, straight): (Vec3, Quat), now: [Vec3; 2], out: Vec3) -> [Quat; 2] {
    let way = (now[0] + now[1]).normalize_or(Vec3::NEG_Y);
    let [upper, lower] = now.map(|it| it.normalize_or(Vec3::NEG_Y));
    let rest = rest.map(Vec3::normalize);
    // The elbow bends around its hinge, away from where it points.
    let axis = (out - way * out.dot(way)).normalize_or(Vec3::Z).cross(way);
    let axis = (axis - upper * axis.dot(upper)).normalize_or(Vec3::NEG_X);
    let basis = |along: Vec3, axis: Vec3| Mat3::from_cols(along, axis, along.cross(axis));
    let turned = Quat::from_mat3(&(basis(upper, axis) * basis(rest[0], hinge).transpose()));
    let angle = upper.cross(lower).dot(axis).atan2(upper.dot(lower)).max(0.0);
    // The arms of the models are bent a little already.
    let usual = straight * rest[1];
    let usual = rest[0].cross(usual).dot(hinge).atan2(rest[0].dot(usual));
    [turned, Quat::from_axis_angle(hinge, angle - usual) * straight]
}

/// How every bone is turned against the one before, from how each has moved in somebody's frame
/// since they stood at rest.
pub fn turns_of(parents: &[Option<usize>], rest: &[Joint], moved: &[Joint]) -> Vec<Quat> {
    let placed: Vec<Quat> = moved.iter().zip(rest).map(|(now, rest)| now.turn * rest.turn).collect();
    placed.iter().zip(parents).map(|(own, parent)| parent.map_or(*own, |it| placed[it].inverse() * *own).normalize()).collect()
}

#[cfg(test)]
mod tests;
