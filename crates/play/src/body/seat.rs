//! Place the driver relative to the actual wheel, sill, roof and moving door.
//! Limb targets are in the car's frame. Solve the joints before blending the
//! first reach with the last on-foot pose, so the limbs keep their lengths.

use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4, vec3};
use studio_assets::cars::Part;
use studio_assets::people::moves::Kind;
use studio_assets::people::{Joint, Posture, Rig};

use super::Body;
use super::feet::BALL;
use crate::car::Car;
use crate::crowd::{Seat, bent, elbow, seat_of};
use crate::damage::Hold;
use crate::door::{Boarding, Haul, ease};
use crate::limits::{Limits, arm_turned, leg_turned, within};
use crate::math::turn_between;

pub(super) struct UpperBody {
    rest: Vec<Joint>,
    pub(super) limits: Limits,
    /// The axis of each elbow, and what makes the lower arm bend around that alone.
    elbows: [(Vec3, Quat); 2],
    pub(super) spine: [usize; 5],
    collars: [usize; 2],
    pub(super) arms: [[usize; 3]; 2],
    pub(super) knuckles: [Option<usize>; 2],
    /// Where each wrist is from its shoulder while he stands there, and how that hand has turned
    /// since it was at rest.
    loose: [(Vec3, Quat); 2],
}

impl UpperBody {
    pub fn new(rig: &Rig, rest: &[Joint]) -> Option<Self> {
        let arm = |side: &str| {
            Some([rig.bone(&format!("{side}Arm"))?, rig.bone(&format!("{side}ForeArm"))?, rig.bone(&format!("{side}Hand"))?])
        };
        let arms = [arm("Left")?, arm("Right")?];
        let stands = rig.moves.takes.iter().position(|it| it.kind == Kind::Stand).map(|take| rig.standing(&rig.moves.at(take, 0.0)));
        let loose = arms.map(|[shoulder, _, wrist]| match &stands {
            Some(placed) => (placed[wrist].place - placed[shoulder].place, placed[wrist].turn * rest[wrist].turn.inverse()),
            None => (vec3(0.0, -0.5, 0.05), Quat::IDENTITY),
        });
        Some(Self {
            rest: rest.to_vec(),
            limits: Limits::of(rig),
            collars: [rig.bone("LeftShoulder")?, rig.bone("RightShoulder")?],
            elbows: arms.map(|arm| elbow(arm.map(|it| rest[it].place))),
            spine: [rig.bone("Spine")?, rig.bone("Spine1")?, rig.bone("Spine2")?, rig.bone("Neck")?, rig.bone("Head")?],
            arms,
            knuckles: [rig.bone("LeftHandMiddle1"), rig.bone("RightHandMiddle1")],
            loose,
        })
    }

    /// Where a wrist hangs below its shoulder, which is there, and how that hand is turned, for
    /// somebody who faces as `yaw` says: as while he stands, however far he bends down.
    pub(super) fn hangs(&self, side: usize, shoulder: Vec3, yaw: Quat) -> (Vec3, Quat) {
        let (below, turn) = self.loose[side];
        (shoulder + yaw * below, yaw * turn)
    }

    pub(super) fn rest(&self, bone: usize) -> Joint {
        self.rest[bone]
    }

    /// Brings a shoulder along for a hand that reaches for something further away than its arm is long.
    /// Returns where all bones are then.
    pub(super) fn shrugs(&self, pose: &mut Posture, placed: &[Joint], arm: usize, target: Vec3) -> Vec<Joint> {
        let (collar, [a, b, c]) = (self.collars[arm], self.arms[arm]);
        let mut placed = placed.to_vec();
        let (goes, long) = (target - placed[a].place, placed[a].place - placed[collar].place);
        let lacks = goes.length() - 0.985 * (self.rest[a].place.distance(self.rest[b].place) + self.rest[b].place.distance(self.rest[c].place));
        let axis = long.cross(goes.normalize_or_zero());
        if lacks > 0.0 && axis.length() > 0.01 {
            let shrugs = Quat::from_axis_angle(axis.normalize(), (lacks / axis.length()).min(SHRUGS));
            let before = placed[collar].turn * pose.turns[collar].inverse();
            pose.turns[collar] = self.limits.held(collar, before.inverse() * shrugs * placed[collar].turn);
            let moved = before * pose.turns[collar] * placed[collar].turn.inverse();
            placed[a] = Joint { turn: moved * placed[a].turn, place: placed[collar].place + moved * long };
            placed[collar].turn = moved * placed[collar].turn;
        }
        placed
    }

    /// Bend a leg or arm toward a target. The wrist follows the forearm. The
    /// ankle instead follows the floor and the pedals.
    pub(super) fn reach(&self, pose: &mut Posture, placed: &[Joint], limb: [usize; 3], target: Vec3, pole: Vec3, foot: Option<Quat>) {
        let Some(foot) = foot else { return self.bend(pose, placed, limb, target, pole, |straight| straight) };
        let [hip, knee, ankle] = limb.map(|it| self.rest[it].place);
        let shin = |at: Vec3| {
            let (joint, tip) = bent(placed[limb[0]].place, at, [hip.distance(knee), knee.distance(ankle)], pole);
            leg_turned(ankle - knee, tip - joint, tip - placed[limb[0]].place, pole) * self.rest[limb[1]].turn
        };
        let ball = vec3(0.0, -ankle.y, BALL);
        let (target, foot) = self.limits.heel(limb[2], (target, foot), ([ball; 2], 0.0), |at, foot| shin(at).inverse() * foot * self.rest[limb[2]].turn);
        self.bend(pose, placed, limb, target, pole, |_| foot);
    }

    /// The same for a hand that lies on something and is turned like `turn`, as far as
    /// `share` says.
    pub(super) fn lay(&self, pose: &mut Posture, placed: &[Joint], limb: [usize; 3], target: Vec3, pole: Vec3, (turn, share): (Quat, f32)) {
        self.bend(pose, placed, limb, target, pole, |straight| straight.slerp(turn, share));
    }

    /// How far the hips of somebody who stands like `placed` have to tip back for his thighs, in
    /// radians, if each ankle shall be there and each knee points there: a thigh swings no further up
    /// than to the belly, and the back bends for the rest.
    pub(super) fn tips(&self, placed: &[Joint], legs: [([usize; 3], Vec3, Vec3); 2]) -> f32 {
        let back = legs.map(|([a, b, c], ankle, pole)| {
            let [hip, knee, end] = [a, b, c].map(|it| self.rest[it].place);
            let (joint, tip) = bent(placed[a].place, ankle, [hip.distance(knee), knee.distance(end)], pole);
            let thigh = leg_turned(knee - hip, joint - placed[a].place, tip - placed[a].place, pole) * self.rest[a].turn;
            self.limits.tips(a, placed[0].turn.inverse() * thigh)
        });
        back[0].max(back[1])
    }

    /// Bends an arm or a leg around the axis that its elbow or its knee has, as far as its joints
    /// go. `end` says how the hand or the foot has turned since it was at rest, and knows how the
    /// straight way there turns the forearm or the shin.
    fn bend(&self, pose: &mut Posture, placed: &[Joint], limb: [usize; 3], target: Vec3, pole: Vec3, end: impl Fn(Quat) -> Quat) {
        let [a, b, c] = limb;
        let upper = self.rest[b].place - self.rest[a].place;
        let lower = self.rest[c].place - self.rest[b].place;
        let (root, parent) = (placed[a].place, placed[a].turn * pose.turns[a].inverse());
        let arm = self.arms.iter().position(|it| *it == limb);
        let turns = |pole: Vec3| {
            let (joint, tip) = bent(root, target, [upper.length(), lower.length()], pole);
            let (first, straight) = (joint - root, tip - joint);
            let third = end(Quat::from_rotation_arc(lower.normalize(), straight.normalize()));
            let [first, second] = if let Some(arm) = arm {
                let [first, folded] = arm_turned([upper, lower], self.elbows[arm], [first, straight], pole);
                // The forearm takes on most of how the hand is turned around it.
                let off = (first * folded).inverse() * third;
                let twist = within(turn_between(0.0, 2.0 * off.xyz().dot(lower.normalize()).atan2(off.w)), 1.7);
                [first, first * folded * Quat::from_axis_angle(lower.normalize(), 0.65 * twist)]
            } else {
                [(upper, first), (lower, straight)].map(|(rest, now)| leg_turned(rest, now, tip - root, pole))
            };
            [
                (a, parent.inverse() * first * self.rest[a].turn),
                (b, (first * self.rest[a].turn).inverse() * second * self.rest[b].turn),
                (c, (second * self.rest[b].turn).inverse() * third * self.rest[c].turn),
            ]
        };
        for (bone, turn) in turns(self.limits.steered(pole, target - root, turns)) {
            pose.turns[bone] = self.limits.held(bone, turn);
        }
    }
}

/// The door by which somebody gets into a car or out of it.
pub(crate) struct Doorway<'a> {
    /// On which side it is: 1 for the left one.
    pub side: f32,
    /// Where they stand beside it, in the car's frame.
    pub outside: Vec3,
    /// Its panel, and how that has moved since it was shut, if it is still there.
    pub panel: Option<(&'a Part, Option<Mat4>)>,
    /// He drags somebody out through it first.
    pub haul: Option<Haul>,
    /// He gets in through it, not out.
    pub enters: bool,
}

/// Where somebody looks while others drive, and how bends and brakes move them.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Riding {
    /// How far to the left and up they look, in radians.
    pub looks: Vec2,
    /// How far they are swayed ahead and to the left, in radians.
    pub sways: Vec2,
}

impl Riding {
    fn sway(&self) -> Quat {
        Quat::from_rotation_x(self.sways.x) * Quat::from_rotation_z(-self.sways.y)
    }

    /// The head goes along with less than half of what the chest does.
    fn head(&self) -> Quat {
        Quat::IDENTITY.slerp(self.sway(), 0.4) * Quat::from_rotation_y(self.looks.x) * Quat::from_rotation_x(-self.looks.y)
    }
}

/// So far a shoulder comes along with a hand that reaches for something, in radians.
const SHRUGS: f32 = 0.42;
/// How high the handles of the doors of a helicopter are above the middle of its body.
const HANDLES: f32 = -0.23;
/// So much room he needs above his hips beside a driver, so that his hair stays below the roof.
const ROOM: f32 = 0.885;
/// How high the hips of somebody are who stands at a door, with their legs almost straight.
const STANDING: f32 = 0.962;
/// So far their feet point to the car while they stand there, in radians.
const STANCE: f32 = 0.62;
/// So much closer to the car the foot that goes in last steps before he sits down, in metres.
const CLOSER: f32 = 0.30;
/// His hips go first. His chest follows them so much of the way later, and his head so much:
/// all of him at the same moment is a doll that is put into the seat.
const FOLLOWS: [f32; 2] = [0.022, 0.05];

/// How he is bent at a moment of the way in or out.
struct Bent {
    sit: f32,
    turn: f32,
    duck: f32,
    reach: f32,
    pull: f32,
    faces: f32,
    yaw: Quat,
    pelvis: Quat,
    chest: Quat,
    head: Quat,
}

/// How somebody sits in a car, one of two sides first where there are two: the left one. All
/// but the hips are counted from the hips.
struct Sitting {
    /// 1 on the left side of the car.
    side: f32,
    hips: Vec3,
    /// How far they lean back more than usual, in radians.
    lies: f32,
    ankles: [Vec3; 2],
    toes: f32,
    hands: [(Vec3, Option<Quat>); 2],
    /// How their chest and their head are turned on top of that.
    chest: Quat,
    head: Quat,
    /// How high the door's handles are, and the roof.
    handles: f32,
    roof: f32,
}

impl Body {
    pub(crate) fn driver(
        &self,
        car: &Car,
        now: Mat4,
        riding: &Riding,
        door: Option<(&Boarding, Option<Haul>)>,
        phase: f32,
        standing: Mat4,
    ) -> Option<(Mat4, Vec<[Vec4; 2]>)> {
        let seat = seat_of(car.key, car.kind, &car.damage, now, car.wheels()[0].2)?;
        let (seated, lies) = seat.hips(0.86, 0.39);
        let [below, ahead, toes] = seat.pedals(seated.y, [0.21, 0.66, 0.39], self.leg_bones()?);
        let sitting = Sitting {
            side: -1.0,
            hips: seated,
            lies,
            ankles: [1.0, -1.0].map(|left| vec3(left * 0.115, -below, ahead - seat.crushed)),
            toes,
            hands: [1.0, -1.0].map(|left| (rim(&seat, left) - seated, None)),
            chest: riding.sway() * Quat::from_rotation_y(0.16 * riding.looks.x),
            head: riding.head(),
            handles: car.kind.body.y - 0.065,
            roof: seat.roof,
        };
        let doorway = door.map(|(it, haul)| {
            let moved = |part: usize| (car.damage.states[part].hold != Hold::Off).then(|| it.panel(car, part, phase));
            Doorway { side: it.side, outside: it.outside, panel: it.part.map(|part| (&car.damage.parts[part], moved(part))), haul, enters: it.enters() }
        });
        self.within(now, &sitting, doorway.as_ref(), phase, standing)
    }

    /// Whoever flies a helicopter: the stick between his knees in his right hand, the lever beside his seat
    /// in the left one, and his feet on the pedals.
    pub(crate) fn pilot(
        &self,
        car: &Car,
        now: Mat4,
        riding: &Riding,
        door: Option<&Boarding>,
        phase: f32,
        standing: Mat4,
    ) -> Option<(Mat4, Vec<[Vec4; 2]>)> {
        let [seated, feet] = car.kind.seat;
        let [stick, lever] = car.held()?;
        let seat = Seat { key: car.key, now, wheel: stick, axis: Vec3::Z, radius: 0.0, roof: car.kind.cabin_at.y - car.kind.cabin.y, floor: feet.y, turned: 0.0, crushed: 0.0 };
        let [below, ahead, toes] = seat.pedals(seated.y, [0.21, 0.66, 0.39], self.leg_bones()?);
        // Which way the fingers point from the wrist, and what the palm faces: the lever from above, and
        // the stick from its right side.
        let holds = [(lever, vec3(-0.50, -0.30, 0.80), vec3(-0.40, -0.90, -0.10)), (stick, vec3(0.30, 0.10, 0.95), vec3(0.95, 0.0, -0.30))];
        let hands = [0, 1].map(|index| {
            let (grip, points, faces) = holds[index];
            let (points, faces) = (points.normalize(), faces.normalize());
            (grip - points * 0.085 - faces * 0.035 - seated, Some(self.palm(index, points, faces)))
        });
        let sitting = Sitting {
            side: -1.0,
            hips: seated,
            lies: 0.0,
            ankles: [1.0, -1.0].map(|left| vec3(left * 0.125, -below, ahead)),
            toes,
            hands,
            // He bends a little after the stick as he pushes it ahead.
            chest: riding.sway() * Quat::from_rotation_x(0.10 * car.flight.stick.y.max(0.0)) * Quat::from_rotation_y(0.16 * riding.looks.x),
            head: riding.head(),
            handles: HANDLES,
            roof: seat.roof,
        };
        let doorway = door.map(|it| {
            let moved = |part: usize| (car.damage.states[part].hold != Hold::Off).then(|| it.panel(car, part, phase));
            Doorway { side: it.side, outside: it.outside, panel: it.part.map(|part| (&car.damage.parts[part], moved(part))), haul: None, enters: it.enters() }
        });
        self.within(now, &sitting, doorway.as_ref(), phase, standing)
    }

    /// Beside whoever drives a car, with their hands in their lap. `seat` is that at the wheel.
    pub(crate) fn passenger(
        &self,
        (seat, handles): (&Seat, f32),
        riding: &Riding,
        doorway: Option<&Doorway<'_>>,
        phase: f32,
        standing: Mat4,
    ) -> Option<(Mat4, Vec<[Vec4; 2]>)> {
        let (seated, lies) = seat.hips(ROOM, 0.41);
        let bones = self.leg_bones()?;
        let [below, ahead, toes] = seat.pedals(seated.y, [0.25, 0.60, 0.16], bones);
        let ankles = [1.0, -1.0].map(|left| vec3(left * 0.135, -below, ahead));
        // The hands lie on the thighs, a little behind the knees.
        let hands = [0, 1].map(|index| {
            let left = [1.0, -1.0][index];
            let hip = vec3(0.09 * left, 0.0, 0.0);
            let (knee, _) = bent(hip, ankles[index], bones, vec3(left * 0.15, 0.72, 1.0));
            let thigh = (knee - hip).normalize_or(Vec3::Z);
            let above = (Vec3::Y - thigh * thigh.y).normalize_or(Vec3::Y);
            let at = hip.lerp(knee, if index == 0 { 0.60 } else { 0.52 }) + above * 0.105 - Vec3::X * left * 0.01;
            (at, Some(self.palm(index, thigh - Vec3::X * left * 0.35 - above * 0.12, -above)))
        });
        let sitting = Sitting {
            side: 1.0,
            hips: seated.with_x(-seated.x),
            lies,
            ankles,
            toes,
            hands,
            chest: riding.sway() * Quat::from_rotation_y(0.22 * riding.looks.x),
            head: riding.head(),
            handles,
            roof: seat.roof,
        };
        self.within(seat.now, &sitting, doorway, phase, standing)
    }

    /// From the bone of the head into the world, for somebody who is drawn like that.
    pub(crate) fn head(&self, (now, bones): &(Mat4, Vec<[Vec4; 2]>)) -> Option<Mat4> {
        let upper = self.upper.as_ref()?;
        let head = upper.spine[4];
        let [real, dual] = *bones.get(head)?;
        // They are dual quaternions, which say how far a bone has moved since it was at rest.
        let shift = 2.0 * (real.w * dual.truncate() - dual.w * real.truncate() + real.truncate().cross(dual.truncate()));
        let turn = Quat::from_vec4(real);
        Some(*now * Mat4::from_rotation_translation(turn, turn * upper.rest[head].place + shift))
    }

    /// How long their thighs and their shins are.
    pub(super) fn leg_bones(&self) -> Option<[f32; 2]> {
        let upper = self.upper.as_ref()?;
        let [thigh, knee, ankle] = self.feet[0].leg().map(|it| upper.rest[it].place);
        Some([thigh.distance(knee), knee.distance(ankle)])
    }

    /// How one of their hands is turned whose fingers point there and whose palm faces that way.
    pub(super) fn palm(&self, side: usize, points: Vec3, faces: Vec3) -> Quat {
        let Some((upper, knuckle)) = self.upper.as_ref().and_then(|it| Some((it, it.knuckles[side]?))) else { return Quat::IDENTITY };
        let fingers = (upper.rest[knuckle].place - upper.rest[upper.arms[side][2]].place).normalize_or(Vec3::NEG_Y);
        // At rest the palms face the ground if the arms are stretched out, and the thighs if
        // they hang down.
        let rest = vec3([-1.0, 1.0][side], -1.0, 0.0);
        let basis = |along: Vec3, palm: Vec3| {
            let along = along.normalize_or(Vec3::Z);
            let palm = (palm - along * palm.dot(along)).normalize_or(Vec3::NEG_Y);
            Mat3::from_cols(along, palm, along.cross(palm))
        };
        Quat::from_mat3(&(basis(points, faces) * basis(fingers, rest).transpose()))
    }

    /// Somebody who sits in a car, or is on the way in or out.
    fn within(&self, now: Mat4, sitting: &Sitting, door: Option<&Doorway<'_>>, phase: f32, standing: Mat4) -> Option<(Mat4, Vec<[Vec4; 2]>)> {
        let upper = self.upper.as_ref()?;
        let side = door.map_or(sitting.side, |it| it.side);
        let outside = door.map_or(Vec3::ZERO, |it| it.outside);
        let haul = door.and_then(|it| it.haul);
        let [holds, dives, drags, throws] = haul.map_or([0.0; 4], |it| [it.holds, it.dives, it.drags, it.throws]);
        let (seated, lies) = (sitting.hips, sitting.lies);
        // He ducks only as far as the roof asks for: halfway in, his head has to be below it.
        let crown = outside.y + STANDING + 0.3 * (sitting.hips.y - outside.y - STANDING) + ROOM;
        let ducks = ((crown - sitting.roof + 0.06) / 0.36).clamp(0.45, 1.0);
        let bent = |phase: f32| {
            let sit = ease(0.39, 0.72, phase);
            let turn = ease(0.20, 0.48, phase);
            let duck = ducks * ease(0.33, 0.55, phase) * (1.0 - ease(0.58, 0.78, phase));
            let reach = ease(0.01, 0.135, phase) * (1.0 - ease(0.22, 0.38, phase));
            let pull = ease(0.66, 0.78, phase) * (1.0 - ease(0.92, 1.0, phase));
            let faces = -side * (0.9 * (1.0 - turn) - 0.38 * duck - 0.20 * pull + 0.60 * holds * (1.0 - throws) - 0.75 * throws);
            let yaw = Quat::from_rotation_y(faces);
            let [turned, looks] = [sitting.chest, sitting.head].map(|it| Quat::IDENTITY.slerp(it, ease(0.60, 1.0, phase)));
            let lean = 0.10 + 0.30 * reach + 0.63 * duck - (0.21 + lies) * sit + 0.42 * dives - 0.12 * drags;
            Bent {
                sit,
                turn,
                duck,
                reach,
                pull,
                faces,
                yaw,
                pelvis: yaw * Quat::from_rotation_x(0.18 * duck - (0.28 + lies) * sit + 0.16 * dives - 0.10 * drags),
                chest: yaw * turned * Quat::from_rotation_x(lean) * Quat::from_rotation_z(-side * 0.18 * pull),
                head: yaw * looks * Quat::from_rotation_x(0.21 * reach + 0.33 * duck + 0.025 + 0.22 * dives.max(throws)),
            }
        };
        // On the way out the way goes backwards, and what follows is ahead on it.
        let later = |by: f32| if door.is_some_and(|it| it.enters) { (phase - by).max(0.0) } else { (phase + by).min(1.0) };
        let Bent { sit, turn, duck, reach, pull, faces, yaw, pelvis, .. } = bent(phase);
        let (chest, head) = (bent(later(FOLLOWS[0])).chest, bent(later(FOLLOWS[1])).head);
        // Take a short step forward behind the open panel, duck below the
        // roof rail, and settle back into the seat.
        let standing_hips = outside + vec3(0.0, STANDING - 0.035 * reach, 0.32 * turn);
        // When the driver's door is blocked, sit on the near seat first and
        // move across the bench after drawing the trailing foot inside.
        let across = if seated.x * side < 0.0 { ease(0.80, 1.0, phase) } else { 1.0 };
        let cushion = seated.with_x(-seated.x).lerp(seated, across);
        let mut hips = standing_hips.lerp(cushion, sit);
        hips.y -= 0.13 * duck;
        hips.x += side * (0.085 * pull - 0.085 * reach);
        // In to whoever sits there, and back with them past the door.
        hips += vec3(side * (0.10 * drags - 0.14 * dives), -0.07 * dives - 0.06 * drags, 0.10 * dives - 0.30 * drags);
        // His chest faces whomever he drags out, so that none of his arms goes through it.
        let toward = |hips: Vec3| match haul {
            Some(Haul { grips: Some([a, b]), .. }) => {
                let way = 0.5 * (a + b) - hips - chest * Vec3::Y * 0.36;
                Quat::from_rotation_y(turn_between(faces, way.x.atan2(way.z)).clamp(-0.6, 0.6) * holds)
            }
            _ => Quat::IDENTITY,
        };
        let mut twist = toward(hips);
        let mut pose = self.bowed(upper, hips, [pelvis, twist * chest, head]);
        let mut placed = self.rig.standing(&pose);
        if let Some(Haul { grips: Some(grips), .. }) = haul
            && holds > 0.0
        {
            // He goes with them before his arms are too short.
            let hands = [1.0, -1.0].map(|left| (grips[usize::from(left == side)] + Vec3::Y * 0.035, holds));
            let goes = self.follows(upper, &placed, hands);
            hips += (goes * vec3(1.0, 0.4, 1.0)).clamp_length_max(0.30);
            twist = toward(hips);
            pose = self.bowed(upper, hips, [pelvis, twist * chest, head]);
            placed = self.rig.standing(&pose);
        }
        let sill = door.and_then(|it| it.panel).map_or(0.0, |it| it.0.low.y);
        // Where he stood on the road before, and will stand after, seen from the car.
        let from = now.inverse() * standing;
        let mut legs = [(Vec3::ZERO, Vec3::ZERO, Quat::IDENTITY); 2];
        for (i, left) in [1.0, -1.0].into_iter().enumerate() {
            let outer = left == side;
            let step = if outer { ease(0.57, 0.81, phase) } else { ease(0.34, 0.61, phase) };
            let shift = if outer { ease(0.20, 0.38, phase) } else { 0.0 };
            // On the road their feet and knees point to the car, and inside ahead.
            let toward = |share: f32| Quat::from_rotation_y(-side * STANCE * (1.0 - share));
            let points = toward(step.max(0.7 * shift));
            let leg = self.feet[i].leg();
            let ankle = upper.rest[leg[2]].place.y;
            let plant = outside + toward(0.0) * vec3(0.115 * left, ankle, if outer { 0.04 } else { -0.03 });
            // Each foot gets there from where it stood with a step of its own, the one next
            // to the car first, and none of them slides or turns on the road.
            let comes = if outer { ease(0.06, 0.14, phase) } else { ease(0.0, 0.085, phase) };
            let stood = self.shown[1][leg[2]];
            let plant = from.transform_point3(stood.place).lerp(plant, comes) + Vec3::Y * 0.05 * 4.0 * comes * (1.0 - comes);
            let mut foot = plant.lerp(cushion + sitting.ankles[i], step);
            // Follow a curved path over the sill, with the trailing shoe
            // clear of the door before it starts to close.
            let lift = 4.0 * step * (1.0 - step);
            foot.y += lift * (0.14 + (sill - plant.y).max(0.0) * 0.75);
            // That one steps up to the sill first, so that it has not far to go once he sits.
            foot += vec3(-side * CLOSER, 0.0, 0.20) * shift * (1.0 - step);
            foot.y += 0.055 * 4.0 * shift * (1.0 - shift);
            let back = haul.map_or(0.0, |it| it.back[usize::from(outer)]);
            foot += vec3(0.0, 0.07 * 4.0 * back * (1.0 - back), -0.32 * back);
            let foot_turn = points * Quat::from_rotation_y(left * (0.12 + 0.32 * lift)) * Quat::from_rotation_x(-sitting.toes * step);
            let stood = Quat::from_mat4(&from) * stood.turn * upper.rest[leg[2]].turn.inverse();
            let foot_turn = stood.slerp(foot_turn, comes);
            let knee = points * vec3(left * (0.15 + lift * 0.48), 0.72, 1.0);
            upper.reach(&mut pose, &placed, leg, foot, knee, Some(foot_turn));
            legs[i] = (foot, knee, foot_turn);

            let arm = upper.arms[i];
            let shoulder = placed[arm[0]].place;
            // An arm that has nothing to do hangs down, and comes a little ahead while he ducks.
            let (hangs, loose) = upper.hangs(i, shoulder, twist * yaw);
            let ready = hangs + twist * yaw * vec3(0.0, 0.10 * duck, 0.14 * duck);
            let steers = ease(if outer { 0.71 } else { 0.42 }, if outer { 0.99 } else { 0.68 }, phase);
            let mut hand = ready.lerp(sitting.hands[i].0 + cushion, steers);
            let mut held = (loose, 1.0 - steers);
            if let Some(turn) = sitting.hands[i].1 {
                held = over(held, (turn, steers));
            }
            let mut busy = steers;
            if outer
                && let Some((panel, Some(moved))) = door.and_then(|it| it.panel)
            {
                let edge = if side < 0.0 { panel.low.x } else { panel.high.x };
                let height = sitting.handles;
                let lets_go = haul.map_or(0.0, |it| it.lets_go);
                let grasp = ease(0.01, 0.14, phase) * (1.0 - ease(0.33, 0.51, phase)) * (1.0 - lets_go);
                // Where the wrist is, which way the fingers point from there, and what the palm
                // faces: around the handle first, and then flat on the inside of the door.
                let [wrist, fingers, palm] = if phase < 0.6 {
                    [vec3(edge + side * 0.055, height - 0.075, panel.low.z + 0.185), vec3(-0.80 * side, 0.45, 0.40), vec3(0.35 * side, 0.90, 0.25)]
                } else {
                    [vec3(edge - side * 0.205, height - 0.03, panel.high.z - 0.46), vec3(0.16 * side, 0.02, 1.0), vec3(side, 0.0, -0.15)]
                };
                let grips = grasp.max(pull);
                hand = hand.lerp(moved.transform_point3(wrist), grips);
                held = over(held, (Quat::from_mat4(&moved) * self.palm(i, fingers, palm), grips));
                busy = busy.max(grips);
            }
            // One hand on their shoulder, and the one closer to their knees around their arm.
            if let Some(Haul { grips: Some(grips), .. }) = haul
                && holds > 0.0
            {
                let grip = grips[usize::from(outer)];
                let way = (grip - shoulder).normalize_or(Vec3::Z);
                hand = hand.lerp(grip - way * 0.09 + Vec3::Y * 0.035, holds);
                held = over(held, (self.palm(i, way - Vec3::Y * 0.3, Vec3::NEG_Y), holds));
                busy = busy.max(holds);
            }
            // The elbow of an arm that hangs points back, that of one that holds on to something
            // out and down.
            let pole = twist * yaw * vec3(0.25 * left, -0.35, -1.0).lerp(vec3(0.65 * left, -0.9, -0.65), busy);
            upper.lay(&mut pose, &placed, arm, hand, pole, held);
        }
        let blend = ease(0.0, 0.14, phase);
        if blend < 1.0 {
            // The rest of him comes from how he stood, and his feet go where they were just told.
            self.blend(&mut pose, now, standing, blend);
            let placed = self.rig.standing(&pose);
            for (i, (foot, knee, turn)) in legs.into_iter().enumerate() {
                upper.reach(&mut pose, &placed, self.feet[i].leg(), foot, knee, Some(turn));
            }
        }
        self.limits.hold(&mut pose.turns);
        Some(self.drawn(pose, now))
    }

    /// Somebody who stands still, but with their hips there, and with their hips, their chest
    /// and their head turned like this.
    pub(super) fn bowed(&self, upper: &UpperBody, hips: Vec3, [pelvis, chest, head]: [Quat; 3]) -> Posture {
        let mut pose = self.moves().at(self.idle_take, 0.0);
        pose.hips = hips;
        pose.turns[0] = pelvis * upper.rest[0].turn;
        let mut parent = pelvis * upper.rest[0].turn;
        // The lower back does most of it, until it has to bend so far that every part does the same.
        let even = ((pelvis.angle_between(chest) - 0.9) / 0.6).clamp(0.0, 1.0);
        let shares = [0.45 - 0.117 * even, 0.8 - 0.133 * even].map(|it| pelvis.slerp(chest, it));
        for (bone, facing) in upper.spine.into_iter().zip([shares[0], shares[1], chest, chest.slerp(head, 0.5), head]) {
            let turn = facing * upper.rest[bone].turn;
            pose.turns[bone] = parent.inverse() * turn;
            parent = turn;
        }
        pose
    }

    /// How far somebody whose bones are placed like that has to go along with their hands. Each of
    /// them holds on to a place, as far as its share says, which may be further away than its arm
    /// is long.
    pub(super) fn follows(&self, upper: &UpperBody, placed: &[Joint], hands: [(Vec3, f32); 2]) -> Vec3 {
        let mut goes = Vec3::ZERO;
        for _ in 0..3 {
            for (&[shoulder, elbow, wrist], (place, holds)) in upper.arms.iter().zip(hands) {
                let bones = [shoulder, elbow, wrist].map(|it| upper.rest[it].place);
                let long = 0.97 * (bones[0].distance(bones[1]) + bones[1].distance(bones[2]));
                let way = place - placed[shoulder].place - goes;
                goes += way * (1.0 - long / way.length().max(long)) * holds;
            }
        }
        goes
    }

    /// Every bone of a posture.
    pub(super) fn standing(&self, pose: &Posture) -> Vec<Joint> {
        self.rig.standing(pose)
    }

    /// A posture in the frame `now` for the renderer. Until `blend` is 1, it still comes from
    /// the last one on foot, which was drawn at `standing`.
    pub(super) fn finished(&self, mut pose: Posture, now: Mat4, standing: Mat4, blend: f32) -> (Mat4, Vec<[Vec4; 2]>) {
        self.blend(&mut pose, now, standing, blend);
        self.limits.hold(&mut pose.turns);
        self.drawn(pose, now)
    }

    /// Lets a posture in the frame `now` come from the last one on foot, which was drawn at
    /// `standing`, until `blend` is 1.
    pub(super) fn blend(&self, pose: &mut Posture, now: Mat4, standing: Mat4, blend: f32) {
        if blend < 1.0 {
            let from = now.inverse() * standing;
            let placed = &self.shown[1];
            pose.hips = from.transform_point3(placed[0].place).lerp(pose.hips, blend);
            for (i, turn) in pose.turns.iter_mut().enumerate() {
                let old = match self.rig.bones[i].parent {
                    Some(parent) => placed[parent].turn.inverse() * placed[i].turn,
                    None => Quat::from_mat4(&from) * placed[i].turn,
                };
                *turn = old.slerp(*turn, blend);
            }
        }
    }

    /// A posture in the frame `now`, as the renderer wants it.
    pub(super) fn drawn(&self, mut pose: Posture, now: Mat4) -> (Mat4, Vec<[Vec4; 2]>) {
        // Keep the renderer's culling bounds around him as he crosses the sill.
        let origin = pose.hips - Vec3::Y * 0.94;
        pose.hips -= origin;
        let bones = self.rig.standing(&pose).into_iter().zip(&self.back).map(|(it, back)| it.after(*back).dual()).collect();
        (now * Mat4::from_translation(origin), bones)
    }
}

/// How a hand is turned that already is turned like the first one, as far as that says, and on
/// top of that like the second one.
fn over((other, own): (Quat, f32), (turn, share): (Quat, f32)) -> (Quat, f32) {
    let both = own + share - own * share;
    if both > 0.0 { (other.slerp(turn, share / both), both) } else { (turn, 0.0) }
}

pub(super) fn rim(seat: &Seat, left: f32) -> Vec3 {
    let axis = seat.axis.normalize_or(Vec3::Z);
    let up = (Vec3::Y - axis * axis.y).normalize_or(Vec3::Y);
    let turn = Quat::from_axis_angle(axis, seat.turned.clamp(-0.75, 0.75));
    let radial = turn * (Vec3::X * left * 0.866 + up * 0.5);
    seat.wheel + radial * seat.radius - 0.065 * Vec3::Z
}

#[cfg(test)]
mod tests {
    use glam::vec2;
    use studio_assets::cars::Class;

    use super::*;
    use crate::car::tests::{Faults, all, makes, thrown};

    #[test]
    fn the_player_fits_into_every_car() {
        let Ok(people) = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")) else { return };
        let body = Body::new(0, people[0].rig.clone()).unwrap();
        let upper = body.upper.as_ref().unwrap();
        let mut faults = Faults::default();
        for make in makes() {
            let (_, car) = thrown(&make, 0.0);
            let name = make.kind.name;
            let Some((now, bones)) = body.driver(&car, Mat4::IDENTITY, &Riding::default(), None, 1.0, Mat4::IDENTITY) else { continue };
            // Where something is that lies there while he stands, by the bone that moves it.
            let place = |bone: usize, at: Vec3| {
                let [real, dual] = bones[bone];
                let shift = 2.0 * (real.w * dual.truncate() - dual.w * real.truncate() + real.truncate().cross(dual.truncate()));
                now.transform_point3(Quat::from_vec4(real) * at + shift)
            };
            let feet = body.feet.each_ref().map(|it| it.leg()[2]);
            let soles = feet.iter().flat_map(|&it| [-0.07, 0.0, 0.13].map(|z| place(it, (upper.rest(it).place + Vec3::Z * z).with_y(0.0)).y));
            let floor = if car.kind.seat[1] == Vec3::ZERO { -car.kind.body.y } else { car.kind.seat[1].y };
            let sole = soles.fold(f32::MAX, f32::min) - floor;
            let head = upper.spine[4];
            let crown = place(head, upper.rest(head).place + Vec3::Y * 0.2).y - car.kind.roof();
            let wrists = [1.0, -1.0].iter().zip(upper.arms).map(|(&left, arm)| {
                let seat = seat_of(0, car.kind, &car.damage, now, 0.0).unwrap();
                place(arm[2], upper.rest(arm[2]).place).distance(rim(&seat, left))
            });
            let off = wrists.fold(0.0, f32::max);
            println!("{name}: soles {sole:.2} m above the floor, crown {crown:.2} m above the roof, hands {off:.2} m off the wheel");
            faults.unless(sole > -0.03, || format!("{name}: a sole {sole:.2} m above the floor"));
            faults.unless(crown < 0.05, || format!("{name}: his head {crown:.2} m above the roof"));
            faults.unless(off < 0.04, || format!("{name}: a hand {off:.2} m off the wheel"));
        }
    }

    #[test]
    fn whoever_flies_sits_below_the_roof_and_holds_stick_and_lever() {
        let Ok(people) = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")) else { return };
        let body = Body::new(0, people[0].rig.clone()).unwrap();
        let upper = body.upper.as_ref().unwrap();
        let mut faults = Faults::default();
        for make in all(&[Class::Aircraft]).into_iter().filter(|it| !it.kind.police) {
            let (_, mut car) = thrown(&make, 0.0);
            let name = make.kind.name;
            // On the ground, climbing with the stick ahead, and to both sides.
            for (stick, lever) in [(Vec2::ZERO, 0.0), (vec2(0.0, 1.0), 1.0), (vec2(1.0, 0.0), 0.35), (vec2(-1.0, -1.0), 0.35)] {
                (car.flight.stick, car.flight.lever) = (stick, lever);
                let Some((now, bones)) = body.pilot(&car, Mat4::IDENTITY, &Riding::default(), None, 1.0, Mat4::IDENTITY) else {
                    faults.unless(false, || format!("nobody flies {name}"));
                    continue;
                };
                let place = |bone: usize, at: Vec3| {
                    let [real, dual] = bones[bone];
                    let shift = 2.0 * (real.w * dual.truncate() - dual.w * real.truncate() + real.truncate().cross(dual.truncate()));
                    now.transform_point3(Quat::from_vec4(real) * at + shift)
                };
                let feet = body.feet.each_ref().map(|it| it.leg()[2]);
                let soles = feet.iter().flat_map(|&it| [-0.07, 0.0, 0.13].map(|z| place(it, (upper.rest(it).place + Vec3::Z * z).with_y(0.0))));
                let soles: Vec<Vec3> = soles.collect();
                let sole = soles.iter().map(|it| it.y).fold(f32::MAX, f32::min) - car.kind.seat[1].y;
                let ahead = soles.iter().map(|it| it.z).fold(f32::MIN, f32::max);
                let head = upper.spine[4];
                let crown = place(head, upper.rest(head).place + Vec3::Y * 0.2);
                let held = car.held().unwrap();
                let wrists = [0, 1].map(|it| place(upper.arms[it][2], upper.rest(upper.arms[it][2]).place));
                // The left hand holds the lever, the right one the stick.
                let off = [wrists[0].distance(held[1]), wrists[1].distance(held[0])];
                println!("{name}, stick {stick:.1}, lever {lever}: hips {:.2}, soles {sole:.2} m above the floor up to {ahead:.2} ahead, crown at {crown:.2}, wrists {off:.2?} m from what they hold, at {wrists:.2?}", place(0, upper.rest(0).place));
                faults.unless((-0.03..0.10).contains(&sole), || format!("{name}: a sole {sole:.2} m above the floor"));
                faults.unless(crown.y < car.kind.body.y - 0.04, || format!("{name}: his head is at {crown}"));
                faults.unless(off.iter().all(|it| *it < 0.13), || format!("{name}: his hands are {off:?} m from what they hold"));
            }
        }
    }
}
