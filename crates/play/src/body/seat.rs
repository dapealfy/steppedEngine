//! Place the driver relative to the actual wheel, sill, roof and moving door.
//! Limb targets are in the car's frame. Solve the joints before blending the
//! first reach with the last on-foot pose, so the limbs keep their lengths.

use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4, vec3};
use studio_assets::cars::Part;
use studio_assets::people::{Joint, Posture, Rig};

use super::Body;
use crate::car::Car;
use crate::crowd::{Seat, bent, seat_of};
use crate::damage::Hold;
use crate::door::{Boarding, Haul, ease};
use crate::math::turn_between;

pub(super) struct UpperBody {
    rest: Vec<Joint>,
    pub(super) spine: [usize; 5],
    pub(super) arms: [[usize; 3]; 2],
    pub(super) knuckles: [Option<usize>; 2],
}

impl UpperBody {
    pub fn new(rig: &Rig, rest: &[Joint]) -> Option<Self> {
        let arm = |side: &str| {
            Some([rig.bone(&format!("{side}Arm"))?, rig.bone(&format!("{side}ForeArm"))?, rig.bone(&format!("{side}Hand"))?])
        };
        Some(Self {
            rest: rest.to_vec(),
            spine: [rig.bone("Spine")?, rig.bone("Spine1")?, rig.bone("Spine2")?, rig.bone("Neck")?, rig.bone("Head")?],
            arms: [arm("Left")?, arm("Right")?],
            knuckles: [rig.bone("LeftHandMiddle1"), rig.bone("RightHandMiddle1")],
        })
    }

    pub(super) fn rest(&self, bone: usize) -> Joint {
        self.rest[bone]
    }

    /// Bend a leg or arm toward a target. The wrist follows the forearm. The
    /// ankle instead follows the floor and the pedals.
    pub(super) fn reach(&self, pose: &mut Posture, placed: &[Joint], limb: [usize; 3], target: Vec3, pole: Vec3, foot: Option<Quat>) {
        let [_, _, second] = self.bend(pose, placed, limb, target, pole, |_, second| [second, second]);
        if let Some(foot) = foot {
            let [_, b, c] = limb;
            pose.turns[c] = (second * self.rest[b].turn).inverse() * foot * self.rest[c].turn;
        }
    }

    /// The same for a hand that lies on something and is turned like `turn`, as far as
    /// `share` says. The forearm takes on most of how the hand is turned around it.
    pub(super) fn lay(&self, pose: &mut Posture, placed: &[Joint], limb: [usize; 3], target: Vec3, pole: Vec3, (turn, share): (Quat, f32)) {
        self.bend(pose, placed, limb, target, pole, |lower, second| {
            let hand = second.slerp(turn, share);
            let off = second.inverse() * hand;
            let twist = turn_between(0.0, 2.0 * off.xyz().dot(lower).atan2(off.w)).clamp(-1.7, 1.7);
            [second * Quat::from_axis_angle(lower, 0.65 * twist), hand]
        });
    }

    /// Bends an arm or a leg, whose forearm or shin and whose hand or foot are turned as `turns`
    /// says, which knows the direction of the former at rest and how the straight way there has
    /// turned it. Returns how all three have turned since they were at rest.
    fn bend(
        &self,
        pose: &mut Posture,
        placed: &[Joint],
        limb: [usize; 3],
        target: Vec3,
        pole: Vec3,
        turns: impl Fn(Vec3, Quat) -> [Quat; 2],
    ) -> [Quat; 3] {
        let [a, b, c] = limb;
        let root = placed[a].place;
        let upper = self.rest[b].place - self.rest[a].place;
        let lower = self.rest[c].place - self.rest[b].place;
        let (joint, end) = bent(root, target, [upper.length(), lower.length()], pole);
        let swing = |v: Vec3, to: Vec3| Quat::from_rotation_arc(v.normalize(), to.normalize());
        let parent = placed[a].turn * pose.turns[a].inverse();
        let first = swing(upper, joint - root);
        let [second, third] = turns(lower.normalize(), swing(lower, end - joint));
        pose.turns[a] = parent.inverse() * first * self.rest[a].turn;
        pose.turns[b] = (first * self.rest[a].turn).inverse() * second * self.rest[b].turn;
        pose.turns[c] = (second * self.rest[b].turn).inverse() * third * self.rest[c].turn;
        [first, third, second]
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

/// So much room he needs above his hips beside a driver, so that his hair stays below the roof.
const ROOM: f32 = 0.885;
/// How high the hips of somebody are who stands at a door, with their legs almost straight.
const STANDING: f32 = 0.962;
/// So far their feet point to the car while they stand there, in radians.
const STANCE: f32 = 0.62;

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
    /// How high the door's handles are.
    handles: f32,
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
        };
        let doorway = door.map(|(it, haul)| {
            let moved = |part: usize| (car.damage.states[part].hold != Hold::Off).then(|| it.panel(car, part, phase));
            Doorway { side: it.side, outside: it.outside, panel: it.part.map(|part| (&car.damage.parts[part], moved(part))), haul }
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
        let sit = ease(0.39, 0.72, phase);
        let turn = ease(0.20, 0.48, phase);
        let duck = ease(0.33, 0.55, phase) * (1.0 - ease(0.58, 0.78, phase));
        let reach = ease(0.01, 0.135, phase) * (1.0 - ease(0.22, 0.38, phase));
        let pull = ease(0.66, 0.78, phase) * (1.0 - ease(0.92, 1.0, phase));
        let haul = door.and_then(|it| it.haul);
        let [holds, dives, drags, throws] = haul.map_or([0.0; 4], |it| [it.holds, it.dives, it.drags, it.throws]);
        let faces = -side * (0.9 * (1.0 - turn) - 0.38 * duck - 0.20 * pull + 0.60 * holds * (1.0 - throws) - 0.75 * throws);
        let yaw = Quat::from_rotation_y(faces);
        let (seated, lies) = (sitting.hips, sitting.lies);
        let [turned, looks] = [sitting.chest, sitting.head].map(|it| Quat::IDENTITY.slerp(it, ease(0.60, 1.0, phase)));
        let lean = 0.10 + 0.30 * reach + 0.63 * duck - (0.21 + lies) * sit + 0.42 * dives - 0.12 * drags;
        let chest = yaw * turned * Quat::from_rotation_x(lean) * Quat::from_rotation_z(-side * 0.18 * pull);
        let pelvis = yaw * Quat::from_rotation_x(0.18 * duck - (0.28 + lies) * sit + 0.16 * dives - 0.10 * drags);
        let head = yaw * looks * Quat::from_rotation_x(0.21 * reach + 0.33 * duck + 0.025 + 0.22 * dives.max(throws));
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
            let mut foot = plant.lerp(cushion + sitting.ankles[i], step);
            // Follow a curved path over the sill, with the trailing shoe
            // clear of the door before it starts to close.
            let lift = 4.0 * step * (1.0 - step);
            foot.y += lift * (0.18 + (sill - plant.y).max(0.0) * 0.75);
            foot.z += 0.20 * shift * (1.0 - step);
            foot.y += 0.055 * 4.0 * shift * (1.0 - shift);
            let back = haul.map_or(0.0, |it| it.back[usize::from(outer)]);
            foot += vec3(0.0, 0.07 * 4.0 * back * (1.0 - back), -0.32 * back);
            let foot_turn = points * Quat::from_rotation_y(left * (0.12 + 0.32 * lift)) * Quat::from_rotation_x(-sitting.toes * step);
            let knee = points * vec3(left * (0.15 + lift * 0.48), 0.72, 1.0);
            upper.reach(&mut pose, &placed, leg, foot, knee, Some(foot_turn));

            let arm = upper.arms[i];
            let shoulder = placed[arm[0]].place;
            let ready = shoulder + twist * yaw * vec3(0.09 * left, -0.42 + 0.16 * duck, 0.10 + 0.17 * duck);
            let steers = ease(if outer { 0.71 } else { 0.42 }, if outer { 0.99 } else { 0.68 }, phase);
            let mut hand = ready.lerp(sitting.hands[i].0 + cushion, steers);
            let mut held = sitting.hands[i].1.map(|turn| (turn, steers));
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
                held = Some(over(held, (Quat::from_mat4(&moved) * self.palm(i, fingers, palm), grips)));
            }
            // One hand on their shoulder, and the one closer to their knees around their arm.
            if let Some(Haul { grips: Some(grips), .. }) = haul
                && holds > 0.0
            {
                let grip = grips[usize::from(outer)];
                let way = (grip - shoulder).normalize_or(Vec3::Z);
                hand = hand.lerp(grip - way * 0.09 + Vec3::Y * 0.035, holds);
                held = Some(over(held, (self.palm(i, way - Vec3::Y * 0.3, Vec3::NEG_Y), holds)));
            }
            let pole = twist * yaw * vec3(0.65 * left, -0.9, -0.65);
            match held {
                Some(turned) => upper.lay(&mut pose, &placed, arm, hand, pole, turned),
                None => upper.reach(&mut pose, &placed, arm, hand, pole, None),
            }
        }
        Some(self.finished(pose, now, standing, ease(0.0, 0.14, phase)))
    }

    /// Somebody who stands still, but with their hips there, and with their hips, their chest
    /// and their head turned like this.
    pub(super) fn bowed(&self, upper: &UpperBody, hips: Vec3, [pelvis, chest, head]: [Quat; 3]) -> Posture {
        let mut pose = self.moves().at(self.idle_take, 0.0);
        pose.hips = hips;
        pose.turns[0] = pelvis * upper.rest[0].turn;
        let mut parent = pelvis * upper.rest[0].turn;
        for (bone, facing) in
            upper.spine.into_iter().zip([pelvis.slerp(chest, 0.45), pelvis.slerp(chest, 0.8), chest, chest.slerp(head, 0.5), head])
        {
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
        // Keep the renderer's culling bounds around him as he crosses the sill.
        let origin = pose.hips - Vec3::Y * 0.94;
        pose.hips -= origin;
        let bones = self.rig.standing(&pose).into_iter().zip(&self.back).map(|(it, back)| it.after(*back).dual()).collect();
        (now * Mat4::from_translation(origin), bones)
    }
}

/// How a hand is turned that already is turned like the first one, as far as that says, and on
/// top of that like the second one.
fn over(first: Option<(Quat, f32)>, (turn, share): (Quat, f32)) -> (Quat, f32) {
    let Some((other, own)) = first else { return (turn, share) };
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
    use super::*;
    use crate::car::tests::{Faults, makes, thrown};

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
}
