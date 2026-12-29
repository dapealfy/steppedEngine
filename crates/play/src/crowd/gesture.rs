//! What people in the street do with their arms and heads while they stand or walk:
//! look at a phone, talk, listen, rest a hand on the hip or put their hair right.

use glam::{Quat, Vec2, Vec3, vec2};

use super::bones::*;

/// How an arm is held, in radians away from an arm that hangs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arm {
    /// The upper arm: raised to the front, to the side, and turned inwards.
    pub ahead: f32,
    pub out: f32,
    pub twist: f32,
    pub elbow: f32,
    /// The lower arm turned inwards, with the palm to the ground in the end.
    pub roll: f32,
    /// The hand and the fingers bent towards the palm.
    pub wrist: f32,
    pub curl: f32,
}

impl Arm {
    /// `share` of the way to another one.
    pub fn toward(self, other: &Self, share: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * share;
        Self {
            ahead: mix(self.ahead, other.ahead),
            out: mix(self.out, other.out),
            twist: mix(self.twist, other.twist),
            elbow: mix(self.elbow, other.elbow),
            roll: mix(self.roll, other.roll),
            wrist: mix(self.wrist, other.wrist),
            curl: mix(self.curl, other.curl),
        }
    }

    /// How the left arm (0) or the right one (1) is held whose upper and lower part go there and whose fingers
    /// do, and whose palm looks there, all as seen from the collar bone: away from an arm that hangs straight
    /// down with its palm at the thigh. An arm that is straight does not tell where its elbow points.
    pub fn seen(side: usize, [upper, lower, fingers]: [Vec3; 3], palm: Vec3) -> Self {
        let left = SIDES[side];
        let [upper, lower] = [upper, lower].map(|it| it.normalize_or(Vec3::NEG_Y));
        let (down, hinge) = (Vec3::NEG_Y, Vec3::NEG_X);
        // First to the side, then ahead, and only then around itself.
        let out = (left * upper.x).clamp(-1.0, 1.0).asin();
        let ahead = upper.z.atan2(-upper.y);
        let raised = Quat::from_rotation_x(-ahead) * Quat::from_rotation_z(left * out);
        let folds = upper.cross(lower);
        let twist = if folds.length() > 0.1 { around(down, hinge, raised.inverse() * folds) } else { 0.0 };
        let raised = raised * Quat::from_axis_angle(down, twist);
        let elbow = around(hinge, down, raised.inverse() * lower);
        let bent = raised * Quat::from_axis_angle(hinge, elbow);
        let roll = around(down, Vec3::NEG_X * left, bent.inverse() * palm);
        let rolled = bent * Quat::from_axis_angle(down, roll);
        let wrist = around(Vec3::new(0.0, 0.0, -left), down, rolled.inverse() * fingers);
        Self { ahead, out, twist: left * twist, elbow, roll: left * roll, wrist, curl: 0.0 }
    }

    /// The same with so much of another one on top.
    pub fn plus(self, other: &Self, much: f32) -> Self {
        Self {
            ahead: self.ahead + much * other.ahead,
            out: self.out + much * other.out,
            twist: self.twist + much * other.twist,
            elbow: self.elbow + much * other.elbow,
            roll: self.roll + much * other.roll,
            wrist: self.wrist + much * other.wrist,
            curl: self.curl + much * other.curl,
        }
    }

    /// Turns the bones of the left arm (0) or the right one (1) like this.
    pub fn pose(&self, bones: &Bones, side: usize, turns: &mut [Quat]) {
        let (first, left) = (SHOULDER[side], SIDES[side]);
        let [arm, fore, hand] = [ARM, FOREARM, HAND].map(|it| bones.at[first + it]);
        let (upper, lower) = ((fore - arm).normalize(), (hand - fore).normalize());
        // The palms of hanging hands face the thighs.
        let palm = Vec3::new(0.0, 0.0, -left);
        let hanging = bones.arms[side];
        turns[first + ARM] = Quat::from_rotation_x(-self.ahead)
            * Quat::from_rotation_z(left * (self.out - hanging.lowered))
            * Quat::from_axis_angle(upper, left * self.twist);
        let roll = Quat::from_axis_angle(lower, 0.5 * left * self.roll);
        turns[first + FOREARM] = Quat::from_axis_angle(hanging.hinge, self.elbow) * hanging.straight * roll;
        turns[first + HAND] = roll * Quat::from_axis_angle(palm, self.wrist);
        turns[first + FINGERS] = Quat::from_axis_angle(palm, 0.85 * self.curl);
        turns[first + TIPS] = Quat::from_axis_angle(palm, self.curl);
    }
}

/// The angle by which something is turned around an axis that leads from one way to another one.
fn around(axis: Vec3, from: Vec3, to: Vec3) -> f32 {
    let flat = |it: Vec3| it - axis * it.dot(axis);
    let (from, to) = (flat(from), flat(to));
    axis.dot(from.cross(to)).atan2(from.dot(to))
}

/// What somebody does on top of walking or standing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gesture {
    /// How both arms are held, and how far they do that instead of hanging or swinging.
    pub arms: [(Arm, f32); 2],
    /// Where the head looks, on top of what it looks at: to the left, and up.
    pub gaze: Vec2,
    /// How far the chest turns to the left and bends forwards, and the head tilts.
    pub turn: f32,
    pub bend: f32,
    pub tilt: f32,
    /// How far the right hand is tipped towards its little finger, for a stick in it to point ahead.
    pub tips: f32,
    /// How far both hands are around a pistol in front of their eyes, which points where they look.
    pub aims: f32,
    /// How far they go down in their knees, in metres.
    pub knees: f32,
    /// In which hand there is a phone, if in any.
    pub phone: Option<usize>,
}

impl Gesture {
    /// `share` of the way to another one.
    pub fn toward(&self, other: &Self, share: f32) -> Self {
        let share = share.clamp(0.0, 1.0);
        let share = share * share * (3.0 - 2.0 * share);
        let mix = |a: f32, b: f32| a + (b - a) * share;
        let arms = [0, 1].map(|side| {
            let ((from, own), (to, theirs)) = (self.arms[side], other.arms[side]);
            let much = mix(own, theirs);
            // An arm that only hangs so far has no say in how the other one is held.
            (from.toward(&to, if much > 1e-4 { theirs * share / much } else { 1.0 }), much)
        });
        Self {
            arms,
            gaze: self.gaze.lerp(other.gaze, share),
            turn: mix(self.turn, other.turn),
            bend: mix(self.bend, other.bend),
            tilt: mix(self.tilt, other.tilt),
            tips: mix(self.tips, other.tips),
            aims: mix(self.aims, other.aims),
            knees: mix(self.knees, other.knees),
            phone: if share > 0.5 { other.phone } else { self.phone },
        }
    }
}

/// What people may be doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Doing {
    #[default]
    Nothing,
    /// Looks around.
    Around,
    Phone,
    Talk,
    Listen,
    /// A hand on the hip.
    Hip,
    /// Puts the hair right with one hand.
    Hair,
    /// Looks at the watch.
    Watch,
    Fold,
    /// Holds a phone to the ear, and talks.
    Call,
    /// Holds a phone up in front of the face to film what happens.
    Film,
    /// Greets somebody with a raised hand.
    Wave,
    /// Turns both palms up: what is that supposed to mean?
    Shrug,
    /// Lets somebody have it: points at them, and throws the arms up.
    Scold,
    /// Shakes a fist at somebody who is far away.
    Fist,
    /// Both hands go to the head.
    Shock,
    /// Bends over somebody who lies on the ground.
    Tend,
    /// Out of breath, with both hands on the knees.
    Pant,
    /// Holds something out to somebody, or takes it from them.
    Give,
    /// Tears a door open, and drags whoever sits there out of it.
    Pulls,
    /// Aims a pistol with both hands, until somebody tells them to do something else.
    Aims,
    /// Holds up the left palm, with the right hand at the holster: stop!
    Halts,
    /// Works with both hands at the wrists of somebody who stands in front of them.
    Cuffs,
    /// Strikes once with what is in the right hand, down from beside the head.
    Swings,
}

/// A phone held in front of the chest, a little below the chin.
const PHONE: Arm = Arm { ahead: 0.30, out: 0.0, twist: 0.38, elbow: 1.39, roll: -1.24, wrist: 0.09, curl: 0.75 };
const HIP: Arm = Arm { ahead: -0.42, out: 0.60, twist: 1.12, elbow: 1.22, roll: 0.55, wrist: -0.50, curl: 0.25 };
/// A hand on the hair, at the temple and behind the ear.
const HAIR: [Arm; 2] = [
    Arm { ahead: 1.70, out: 0.26, twist: 0.40, elbow: 1.87, roll: -0.08, wrist: -0.45, curl: 0.15 },
    Arm { ahead: 1.92, out: 0.50, twist: 0.39, elbow: 2.12, roll: -0.12, wrist: -0.50, curl: 0.18 },
];
const WATCH: Arm = Arm { ahead: 0.62, out: 0.05, twist: 0.85, elbow: 1.45, roll: 0.35, wrist: 0.05, curl: 0.60 };
const OPEN: Arm = Arm { ahead: 0.32, out: 0.02, twist: 0.10, elbow: 1.35, roll: -0.65, wrist: -0.10, curl: 0.30 };
/// Arms folded, the left one below.
const FOLDED: [Arm; 2] = [
    Arm { ahead: 0.34, out: 0.0, twist: 1.14, elbow: 1.38, roll: 0.35, wrist: 0.15, curl: 0.35 },
    Arm { ahead: 0.50, out: 0.02, twist: 1.14, elbow: 1.44, roll: 0.35, wrist: 0.25, curl: 0.40 },
];

/// A phone at the ear.
const CALL: Arm = Arm { ahead: 1.18, out: 0.0, twist: 0.34, elbow: 2.17, roll: 0.16, wrist: -0.34, curl: 0.85 };
/// A phone in front of the eyes, at half an arm's length.
const FILM: Arm = Arm { ahead: 1.34, out: -0.02, twist: 0.49, elbow: 0.72, roll: -1.25, wrist: 0.26, curl: 0.70 };
const WAVE: Arm = Arm { ahead: 0.75, out: 0.72, twist: -0.55, elbow: 2.02, roll: 0.75, wrist: -0.10, curl: 0.08 };
const SHRUG: Arm = Arm { ahead: 0.30, out: 0.30, twist: -0.42, elbow: 1.42, roll: -1.35, wrist: -0.30, curl: 0.16 };
const POINT: Arm = Arm { ahead: 1.28, out: 0.10, twist: 0.10, elbow: 0.42, roll: 0.70, wrist: -0.05, curl: 0.60 };
const FIST: Arm = Arm { ahead: 1.30, out: 0.62, twist: -0.15, elbow: 1.62, roll: 0.10, wrist: 0.05, curl: 1.55 };
/// A hand flat on the side of the head.
const HEAD_HELD: Arm = Arm { ahead: 1.86, out: 0.54, twist: 0.45, elbow: 1.92, roll: -0.18, wrist: -0.50, curl: 0.10 };
const TEND: Arm = Arm { ahead: 1.05, out: 0.12, twist: 0.12, elbow: 0.38, roll: 0.70, wrist: -0.20, curl: 0.28 };
const KNEES: Arm = Arm { ahead: 0.98, out: 0.20, twist: 0.16, elbow: 0.30, roll: 0.80, wrist: -0.55, curl: 0.55 };

/// A hand held out to somebody, at the height of the belly.
const GIVES: Arm = Arm { ahead: 0.86, out: 0.02, twist: 0.10, elbow: 0.62, roll: -0.45, wrist: -0.05, curl: 0.95 };

/// Both hands on somebody who sits in a car: from the handle of its door to their collar.
const HANDLE: Arm = Arm { ahead: 0.92, out: 0.10, twist: 0.10, elbow: 0.55, roll: 0.10, wrist: -0.05, curl: 1.30 };
const COLLAR: Arm = Arm { ahead: 1.32, out: 0.05, twist: 0.12, elbow: 0.30, roll: 0.15, wrist: 0.0, curl: 1.25 };
/// Both hands in front of the eyes, about where they meet around a pistol.
const AIMED: [Arm; 2] = [
    Arm { ahead: 1.80, out: -0.03, twist: 1.30, elbow: 0.21, roll: -1.42, wrist: -0.16, curl: 1.10 },
    Arm { ahead: 1.72, out: -0.36, twist: 0.08, elbow: 0.03, roll: -0.12, wrist: -0.39, curl: 1.32 },
];
/// A palm that stops somebody, and a hand on the holster.
const STOP: Arm = Arm { ahead: 1.05, out: -0.03, twist: 0.28, elbow: 0.63, roll: 1.11, wrist: -1.27, curl: 0.10 };
const HOLSTER: Arm = Arm { ahead: -0.80, out: 0.22, twist: 0.05, elbow: 1.22, roll: 0.20, wrist: 0.05, curl: 0.70 };
/// Both hands in front of the belly, a little apart.
const CUFFED: [Arm; 2] = [
    Arm { ahead: 0.48, out: 0.07, twist: 0.57, elbow: 1.07, roll: -0.49, wrist: -0.50, curl: 0.95 },
    Arm { ahead: 0.48, out: -0.09, twist: 0.43, elbow: 0.91, roll: -0.27, wrist: -0.38, curl: 1.05 },
];
/// A fist beside the head with a baton behind it, where that comes down, and the arm that
/// keeps the balance.
const RAISED: Arm = Arm { ahead: 1.55, out: 0.42, twist: -0.10, elbow: 1.95, roll: 0.0, wrist: 0.0, curl: 1.45 };
const STRUCK: Arm = Arm { ahead: 0.80, out: -0.12, twist: 0.25, elbow: 0.22, roll: 0.10, wrist: 0.05, curl: 1.45 };
const GUARDS: Arm = Arm { ahead: 0.55, out: 0.10, twist: 0.45, elbow: 1.45, roll: 0.30, wrist: 0.0, curl: 1.10 };

/// Hands in front of the chest, with the palms to whatever comes.
const BRACE: Arm = Arm { ahead: 0.92, out: 0.10, twist: 0.30, elbow: 1.55, roll: 1.35, wrist: -0.45, curl: 0.22 };

impl Gesture {
    /// Somebody who sees a car come and does not get away, `since` seconds after they saw
    /// it, and for so many more.
    pub fn brace(since: f32, left: f32, luck: f32) -> Self {
        let much = (since / 0.20).min(left / 0.4).clamp(0.0, 1.0);
        let much = much * much * (3.0 - 2.0 * much);
        // One hand is a little higher than the other.
        let higher = usize::from(luck > 0.5);
        let mut arms = [(BRACE, much); 2];
        arms[higher].0.ahead += 0.28;
        arms[1 - higher].0.elbow -= 0.14;
        Self { arms, turn: 0.10 * SIDES[higher] * much, bend: -0.06 * much, ..Self::default() }
    }
}

/// A phone comes out of a pocket: it is there once the hand is some of the way up.
fn held(much: f32, side: usize) -> Option<usize> {
    (much > 0.30).then_some(side)
}

/// How long one does a thing, and what it looks like as time goes by.
impl Doing {
    /// Seconds from beginning to end, for somebody with this luck from 0 to 1.
    pub fn lasts(self, luck: f32) -> f32 {
        match self {
            Self::Nothing => 3.0 + 5.0 * luck,
            Self::Around => 3.5 + 3.0 * luck,
            Self::Phone => 9.0 + 14.0 * luck,
            Self::Talk => 4.0 + 5.0 * luck,
            Self::Listen => 4.0 + 5.0 * luck,
            Self::Hip => 6.0 + 7.0 * luck,
            Self::Hair => 2.6 + 0.8 * luck,
            Self::Watch => 2.6,
            Self::Fold => 8.0 + 9.0 * luck,
            Self::Call => 11.0 + 8.0 * luck,
            Self::Film => 9.0 + 9.0 * luck,
            Self::Wave => 1.8 + 0.5 * luck,
            Self::Shrug => 2.4 + 1.0 * luck,
            Self::Scold => 4.0 + 3.0 * luck,
            Self::Fist => 2.6 + 1.2 * luck,
            Self::Shock => 2.6 + 1.8 * luck,
            Self::Tend => 7.0 + 5.0 * luck,
            Self::Pant => 3.5 + 1.5 * luck,
            Self::Give => 1.9,
            Self::Pulls => 2.4,
            Self::Aims => f32::MAX,
            Self::Halts => 3.0 + 1.5 * luck,
            // As long as an arrest takes.
            Self::Cuffs => 7.0,
            Self::Swings => 1.05,
        }
    }

    /// Whether their lips move meanwhile.
    pub fn talks(self) -> bool {
        matches!(self, Self::Talk | Self::Call)
    }

    /// Whether they go on with it as they walk. The rest is for those who stand.
    pub fn while_walking(self) -> bool {
        !matches!(self, Self::Tend | Self::Pant | Self::Give | Self::Pulls | Self::Cuffs | Self::Fold | Self::Hip | Self::Shrug | Self::Film)
    }

    /// `time` seconds after it began, by somebody with this luck.
    pub fn at(self, time: f32, luck: f32) -> Gesture {
        let fades = |quick: f32| {
            let share = (time / quick).min((self.lasts(luck) - time) / quick).clamp(0.0, 1.0);
            share * share * (3.0 - 2.0 * share)
        };
        let wave = |speed: f32, seed: f32| (time * speed + seed + luck * 20.0).sin();
        // Most people use the right hand.
        let side = usize::from(luck > 0.18);
        let mut it = Gesture::default();
        match self {
            Self::Nothing => {}
            Self::Around => {
                // Looks one way, waits, and looks the other way.
                let much = fades(0.7);
                let turn = if luck > 0.5 { 1.0 } else { -1.0 };
                let half = 0.5 * self.lasts(luck);
                let across = ((time - half) / 0.45).clamp(-1.0, 1.0);
                it.gaze = vec2(-turn * across * 0.75, 0.04) * much;
                it.turn = it.gaze.x * 0.25;
            }
            Self::Phone => {
                let much = fades(0.8);
                let mut arm = PHONE;
                arm.elbow += 0.05 * wave(0.7, 0.0);
                arm.curl += 0.05 * wave(5.1, 1.0).max(0.0);
                it.arms[side] = (arm, much);
                // The other hand comes and types from time to time.
                let types = (wave(0.41, 2.0) * 3.0).clamp(0.0, 1.0);
                let mut other = PHONE;
                (other.twist, other.elbow) = (other.twist + 0.36, other.elbow + 0.06 + 0.03 * wave(9.0, 0.0));
                (other.roll, other.curl) = (0.30, 0.45);
                it.arms[1 - side] = (other, much * types * f32::from(luck > 0.55));
                let left = SIDES[side];
                it.gaze = vec2(0.10 * left, -0.52 + 0.05 * wave(0.33, 3.0)) * much;
                it.bend = 0.06 * much;
                it.phone = held(much, side);
            }
            Self::Talk => {
                let much = fades(0.5);
                for (own, seed) in [(side, 0.0), (1 - side, 2.4)] {
                    let mut arm = OPEN;
                    let beat = wave(3.4 + 1.3 * luck, seed) * 0.6 + wave(5.7, seed * 2.0) * 0.4;
                    arm.elbow += 0.26 * beat;
                    arm.ahead += 0.12 * wave(2.3, seed + 1.0);
                    arm.twist += 0.22 * wave(1.9, seed + 4.0);
                    arm.roll += 0.30 * wave(2.7, seed);
                    arm.curl += 0.20 * wave(4.1, seed + 2.0);
                    let joins = if own == side { 1.0 } else { (wave(0.8, 5.0) * 2.0 + 0.6).clamp(0.0, 1.0) };
                    it.arms[own] = (arm, much * joins);
                }
                it.gaze = vec2(0.07 * wave(1.1, 0.0), 0.05 * wave(2.9, 1.0)) * much;
                it.tilt = 0.06 * wave(0.9, 2.0) * much;
            }
            Self::Listen => {
                // Nods now and then.
                let much = fades(0.5);
                let nods = (wave(0.6, 0.0) * 4.0 - 1.5).clamp(0.0, 1.0);
                it.gaze.y = 0.10 * nods * wave(6.8, 0.0) * much;
                it.tilt = 0.07 * wave(0.4, 1.0) * much;
            }
            Self::Hip => it.arms[side] = (HIP, fades(0.7)),
            Self::Hair => {
                let much = fades(0.75);
                // From the temple over the ear to the back.
                let share = (1.5 * time / self.lasts(luck) - 0.25).clamp(0.0, 1.0);
                it.arms[side] = (HAIR[0].toward(&HAIR[1], share * share * (3.0 - 2.0 * share)), much);
                it.tilt = 0.12 * SIDES[side] * much;
                it.gaze.y = -0.10 * much;
            }
            Self::Watch => {
                let much = fades(0.6);
                // It is worn on the other wrist.
                it.arms[1 - side] = (WATCH, much);
                it.gaze = vec2(0.22 * SIDES[1 - side], -0.50) * much;
            }
            Self::Fold => {
                let much = fades(0.9);
                it.arms = [(FOLDED[0], much), (FOLDED[1], much)];
            }
            Self::Call => {
                let much = fades(0.7);
                let mut arm = CALL;
                arm.elbow += 0.03 * wave(0.9, 0.0);
                it.arms[side] = (arm, much);
                // The other hand talks along, although nobody sees it on the other end.
                let mut other = OPEN;
                other.elbow += 0.20 * wave(3.1, 2.0);
                other.twist += 0.15 * wave(1.7, 4.0);
                it.arms[1 - side] = (other, much * (wave(0.55, 1.0) * 2.0).clamp(0.0, 1.0));
                it.tilt = -0.09 * SIDES[side] * much;
                it.gaze = vec2(0.30 * wave(0.45, 0.0), -0.08 + 0.05 * wave(0.7, 2.0)) * much;
                it.phone = held(much, side);
            }
            Self::Film => {
                let much = fades(0.6);
                let mut arm = FILM;
                arm.elbow += 0.02 * wave(1.1, 0.0);
                let mut other = FILM;
                (other.twist, other.elbow) = (other.twist + 0.10, other.elbow + 0.05);
                it.arms[side] = (arm, much);
                it.arms[1 - side] = (other, much * f32::from(luck > 0.45));
                it.bend = -0.03 * much;
                it.phone = held(much, side);
            }
            Self::Wave => {
                let much = fades(0.35);
                let mut arm = WAVE;
                arm.twist += 0.30 * (time * 9.5).sin();
                arm.roll += 0.12 * (time * 9.5 + 0.6).sin();
                it.arms[side] = (arm, much);
                it.gaze.y = 0.06 * much * (time * 4.0).sin().max(0.0);
            }
            Self::Shrug => {
                let much = fades(0.35);
                let mut arm = SHRUG;
                arm.elbow += 0.10 * wave(2.1, 0.0);
                it.arms = [(arm, much), (arm, much)];
                it.tilt = 0.12 * (if luck > 0.5 { 1.0 } else { -1.0 }) * much;
                it.bend = 0.05 * much;
            }
            Self::Scold => {
                let much = fades(0.3);
                // Points at them with every word, and then throws up both arms.
                let throws = (wave(1.15, 0.0) * 3.0 + 0.6).clamp(0.0, 1.0);
                let beat = (time * 8.2 + luck * 5.0).sin();
                let mut points = POINT;
                points.ahead += 0.13 * beat;
                points.elbow += 0.22 * beat.max(0.0);
                let mut thrown = SHRUG;
                (thrown.ahead, thrown.out, thrown.elbow) = (0.62 + 0.10 * beat, 0.62, 1.30 - 0.18 * beat);
                it.arms[side] = (points.toward(&thrown, throws), much);
                let mut other = HIP;
                other.elbow += 0.04 * beat;
                it.arms[1 - side] = (other.toward(&thrown, throws), much);
                it.bend = 0.13 * much * (1.0 - 0.8 * throws) + 0.03 * beat * much;
                it.gaze.y = 0.04 * beat * much;
                it.tilt = 0.05 * wave(1.9, 3.0) * much;
            }
            Self::Fist => {
                let much = fades(0.3);
                let mut arm = FIST;
                arm.elbow += 0.26 * (time * 13.0).sin();
                arm.ahead += 0.09 * (time * 13.0 + 0.8).sin();
                it.arms[side] = (arm, much);
                it.bend = 0.08 * much;
            }
            Self::Shock => {
                let much = fades(0.28);
                let mut arm = HEAD_HELD;
                arm.elbow += 0.03 * wave(3.0, 0.0);
                it.arms = [(arm, much), (arm, much)];
                it.bend = -0.05 * much;
            }
            Self::Tend => {
                let much = fades(0.7);
                for (own, seed) in [(side, 0.0), (1 - side, 2.0)] {
                    let mut arm = TEND;
                    arm.ahead += 0.10 * wave(1.3, seed);
                    arm.elbow += 0.16 * wave(1.7, seed + 1.0);
                    it.arms[own] = (arm, much);
                }
                it.bend = (0.62 + 0.05 * wave(0.8, 0.0)) * much;
                it.gaze = vec2(0.10 * wave(0.7, 1.0), -0.35) * much;
            }
            Self::Pant => {
                let much = fades(0.6);
                let breath = (time * 7.0).sin();
                it.arms = [(KNEES, much), (KNEES, much)];
                it.bend = (0.66 + 0.04 * breath) * much;
                it.gaze.y = (0.18 + 0.03 * breath) * much;
            }
            Self::Give => {
                it.arms[1] = (GIVES, fades(0.7));
                it.bend = 0.07 * fades(0.7);
            }
            Self::Pulls => {
                // First the door, and then they lean in, get hold of them, and tear at them.
                let much = fades(0.2);
                let step = |from: f32, to: f32| {
                    let share = ((time - from) / (to - from)).clamp(0.0, 1.0);
                    share * share * (3.0 - 2.0 * share)
                };
                let (opens, leans, tears) = (step(0.15, 0.6), step(0.7, 1.05), step(1.25, 1.85));
                let mut near = HANDLE;
                near.elbow += 0.95 * opens * (1.0 - leans);
                let mut hold = COLLAR;
                hold.elbow += 1.15 * tears + 0.10 * (time * 17.0).sin() * leans * (1.0 - tears);
                hold.ahead -= 0.35 * tears;
                it.arms = [(near.toward(&hold, leans), much), (hold, much * leans)];
                it.bend = (0.12 + 0.50 * leans - 0.72 * tears) * much;
                it.gaze.y = -0.25 * leans * much;
            }
            Self::Aims => {
                let much = fades(0.30);
                it.arms = AIMED.map(|arm| (arm, much));
                it.aims = much;
                it.knees = 0.045 * much;
                it.bend = 0.10 * much;
                it.tilt = -0.05 * much;
            }
            Self::Halts => {
                let much = fades(0.28);
                let mut palm = STOP;
                // It pushes a little with every word.
                palm.elbow -= 0.10 * wave(5.2, 0.0).max(0.0);
                it.arms = [(palm, much), (HOLSTER, much)];
                it.turn = -0.10 * much;
                it.knees = 0.020 * much;
            }
            Self::Cuffs => {
                let much = fades(0.45);
                let [mut left, mut right] = CUFFED;
                // One wrist after the other, and then each of them is pressed shut.
                left.elbow += 0.10 * wave(3.1, 0.0);
                left.twist += 0.10 * wave(2.3, 1.0);
                right.elbow += 0.14 * wave(3.7, 2.0);
                right.twist += 0.12 * wave(2.9, 0.5);
                right.roll += 0.35 * wave(3.7, 3.0);
                right.curl += 0.25 * wave(6.1, 0.0);
                it.arms = [(left, much), (right, much)];
                it.bend = 0.30 * much;
                it.gaze = vec2(0.06 * wave(1.9, 0.0), -0.42) * much;
                it.knees = 0.030 * much;
            }
            Self::Swings => {
                // Up in a third of a second, down in half of that, and back again.
                let share = |from: f32, to: f32| {
                    let it = ((time - from) / (to - from)).clamp(0.0, 1.0);
                    it * it * (3.0 - 2.0 * it)
                };
                let (up, down, back) = (share(0.0, 0.30), ((time - 0.36) / 0.13).clamp(0.0, 1.0).powi(2), share(0.62, 1.05));
                let much = up.min(1.0 - back);
                it.arms = [(GUARDS, 0.8 * much), (RAISED.toward(&STRUCK, down), much)];
                it.tips = 0.60 * down * much;
                it.turn = (-0.32 + 0.62 * down) * much;
                it.bend = (-0.05 + 0.30 * down) * much;
                it.knees = 0.050 * down * much;
            }
        }
        it
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::crowd::{Figure, Manner, Steering};
    use studio_assets::crowd::{Clothes, Look, Wardrobe, phone_in_hand};
    use studio_assets::people::Joint;

    fn wardrobe() -> Option<Wardrobe> {
        let library = std::env::var_os("LIBRARY").map_or_else(studio_assets::library_folder, std::path::PathBuf::from);
        studio_assets::crowd::wardrobe(&library.join(studio_assets::crowd::FILE)).ok()
    }

    /// Where all bones are when somebody holds an arm like this.
    fn holding(bones: &Bones, arm: &Arm, side: usize) -> Vec<Joint> {
        let mut posture = bones.relaxed();
        arm.pose(bones, side, &mut posture.turns);
        let lift = 0.05 * (arm.out + 0.2).max(0.0) + 0.10 * (arm.ahead - 0.9).max(0.0);
        posture.turns[SHOULDER[side]] = Quat::from_rotation_z(SIDES[side] * lift);
        let mut placed = Vec::new();
        bones.placed(&posture, &mut placed);
        placed
    }

    /// Where a phone is then, where its upper end points and where its screen looks.
    fn phone(look: &Look, bones: &Bones, arm: &Arm, side: usize) -> [Vec3; 3] {
        let held = phone_in_hand(&look.bones, side).expect("they have hands");
        let hand = holding(bones, arm, side)[held.bone];
        [hand.place + hand.turn * (held.middle - bones.at[held.bone]), hand.turn * held.up, hand.turn * held.out]
    }

    /// Somebody who looks south, so many seconds after they began to do something.
    fn does(look: (usize, &Look), doing: Doing, seconds: f32) -> Figure {
        const STEP: f32 = 1.0 / 60.0;
        let (steering, ground) = (Steering { heading: std::f32::consts::PI, ..Default::default() }, |_: Vec2| 0.0);
        let mut figure = Figure::new(look, Arc::new(Bones::new(look.1)), Clothes::default(), Manner::default(), &steering, ground);
        for step in 0..=(seconds / STEP) as usize {
            figure.follow(&steering, &doing.at(step as f32 * STEP, 0.5), ground, STEP);
        }
        figure
    }

    #[test]
    fn a_pistol_lies_in_both_hands_at_the_height_of_the_eyes() {
        let Some(wardrobe) = wardrobe() else { return };
        for look in wardrobe.looks(1).iter().enumerate().rev().step_by(5) {
            let (figure, head) = (does(look, Doing::Aims, 1.0), &wardrobe.heads[look.1.person]);
            let [left, right] = [0, 1].map(|side| figure.fist(side).expect("they have hands"));
            let apart = (left.w_axis - right.w_axis).length();
            assert!(apart < 0.045, "{}: their hands are {apart:.3} m apart", look.1.name);
            let (muzzle, points) = (right.transform_point3(studio_town::police::MUZZLE), -right.x_axis.truncate());
            assert!(points.z > 0.998, "{}: it points {points:.3?}", look.1.name);
            // They have gone down in their knees a little.
            let eyes = (0.5 * (head.eyes[0] + head.eyes[1])).y * look.1.size + look.1.lift;
            assert!((-0.11..0.0).contains(&(muzzle.y - eyes)) && muzzle.x.abs() < 0.09, "{}: it is at {muzzle:.3?}, their eyes at {eyes:.3}", look.1.name);
        }
    }

    #[test]
    fn a_baton_comes_down_ahead_from_behind_the_head() {
        let Some(wardrobe) = wardrobe() else { return };
        let end = Vec3::Y * studio_town::police::BATON[0];
        for look in wardrobe.looks(1).iter().enumerate().rev().take(3) {
            let [before, after] = [0.30, 0.52].map(|it| does(look, Doing::Swings, it).fist(1).expect("they have hands").transform_point3(end) / look.1.size);
            assert!(before.z < 0.0 && before.y > 1.1, "{}: it is at {before:.2?} first", look.1.name);
            assert!(after.z > 0.5 && (0.6..1.6).contains(&after.y), "{}: it is at {after:.2?} then", look.1.name);
        }
    }

    #[test]
    fn hands_lie_on_the_head_and_not_beside_it() {
        let Some(wardrobe) = wardrobe() else { return };
        for look in wardrobe.looks(1).iter().step_by(3) {
            let (bones, head) = (Bones::new(look), &wardrobe.heads[look.person]);
            let eyes = 0.5 * (head.eyes[0] + head.eyes[1]) * look.size + Vec3::Y * look.lift;
            for (side, left) in SIDES.into_iter().enumerate() {
                for (arm, back) in [(HEAD_HELD, 0.03..0.18), (HAIR[0], 0.00..0.14), (HAIR[1], 0.08..0.25)] {
                    let placed = holding(&bones, &arm, side);
                    // Half a head is some eight centimetres wide, and a finger one thick. Whoever is
                    // heavily built has their shoulders, and so their hands, a few millimetres further out.
                    for (joint, beside) in [(FINGERS, 0.08..0.135), (TIPS, 0.06..0.115)] {
                        let way = placed[SHOULDER[side] + joint].place - eyes;
                        let on = beside.contains(&(way.x * left)) && (-0.05..0.13).contains(&way.y) && back.contains(&-way.z);
                        assert!(on, "{}: a joint of the fingers is {way:.3?} from the eyes", look.name);
                    }
                }
            }
        }
    }

    #[test]
    fn a_phone_is_held_to_the_ear_or_in_front_of_the_eyes() {
        let Some(wardrobe) = wardrobe() else { return };
        for look in wardrobe.looks(1).iter().step_by(3) {
            let (bones, head) = (Bones::new(look), &wardrobe.heads[look.person]);
            let own = |at: Vec3| at * look.size + Vec3::Y * look.lift;
            let (eyes, mouth) = (own(0.5 * (head.eyes[0] + head.eyes[1])), own(head.mouth));
            for (side, left) in SIDES.into_iter().enumerate() {
                let ear = Vec3::new(left * 0.083, eyes.y - 0.03, eyes.z - 0.10);
                let [middle, up, out] = phone(look, &bones, &CALL, side);
                let between = 0.6 * ear + 0.4 * (mouth + Vec3::X * left * 0.075);
                assert!(middle.distance(between) < 0.09, "{}: the phone is {:.2?} off", look.name, middle - between);
                assert!(out.x * -left > 0.9 && up.dot(ear - mouth) > 0.0, "{}: it looks {out:.2?}", look.name);
                for (arm, near, far) in [(PHONE, 0.32, 0.50), (FILM, 0.25, 0.45)] {
                    let [middle, up, out] = phone(look, &bones, &arm, side);
                    let way = eyes - middle;
                    assert!((near..far).contains(&way.length()), "{}: it is {way:.2?} away", look.name);
                    assert!(out.dot(way.normalize()) > 0.88 && up.y > 0.5, "{}: it looks {out:.2?} instead of {way:.2?}", look.name);
                }
            }
        }
    }
}
