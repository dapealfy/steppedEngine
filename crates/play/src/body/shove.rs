//! How he pushes somebody off a scooter who rides it: both hands on them, a short swing back, and
//! then all his weight behind it. In the end he stands there with one hand on its handle.

use glam::{Mat4, Quat, Vec3, Vec4, vec3};

use super::Body;
use super::ride::{HIPS, TWISTS, hold};
use crate::car::Car;
use crate::door::{Shove, ease};
use crate::math::turn_between;

impl Body {
    pub(super) fn boxing_pose(&self, pose:&mut studio_assets::people::Posture) {
        let b=self.boxing;
        let Some(upper)=self.upper.as_ref().filter(|_|b.guard>0.0 || b.flinch>0.0 || b.evade>0.0) else {return};
        let chest=upper.spine[2];
        let twist=(b.reach[1]-b.reach[0])*0.44;
        pose.turns[chest] *= Quat::from_euler(glam::EulerRot::YXZ, twist, 0.13*b.guard - 0.37*b.flinch + 0.3*b.evade, 0.27*b.evade);
        let placed=self.rig.standing(pose);
        let mut far=pose.clone();
        for side in 0..2 {
            let left=[1.0,-1.0][side];
            let arm=upper.arms[side];
            let shoulder=placed[arm[0]].place;
            let guard=vec3(left*0.15,shoulder.y+0.06+0.12*b.block,0.31);
            let target=guard.lerp(vec3(left*0.03,shoulder.y+0.06,0.85),b.reach[side]);
            upper.lay(&mut far,&placed,arm,target,vec3(left*0.48,-1.0,-0.18),(Quat::IDENTITY,0.0));
            for bone in arm {
                pose.turns[bone]=pose.turns[bone].slerp(far.turns[bone],b.guard).normalize();
            }
        }
    }

    /// He stands beside a scooter that is drawn at `now`, and has got so far with that. It goes on
    /// as [`Body::rider`] begins.
    pub(crate) fn shoves(&self, car: &Car, now: Mat4, shove: &Shove, standing: Mat4) -> Option<(Mat4, Vec<[Vec4; 2]>)> {
        let upper = self.upper.as_ref()?;
        let &Shove { time, grips, outside, side } = shove;
        let ankle = upper.rest(self.feet[0].leg()[2]).place.y;
        let handle = hold(car, ankle, now, now)?.wrists;
        // The foot and the hand towards its handlebars.
        let front = usize::from(side < 0.0);
        let there_and_back = |[a, b]: [f32; 2], [c, d]: [f32; 2]| ease(a, b, time) * (1.0 - ease(c, d, time));
        let turns = there_and_back([0.0, 0.28], [0.90, 1.26]);
        let braces = there_and_back([0.08, 0.44], [0.90, 1.24]);
        let swings = there_and_back([0.10, 0.40], [0.46, 0.64]);
        let pushes = there_and_back([0.46, 0.78], [0.88, 1.18]);
        let holds = there_and_back([0.06, 0.34], [Shove::LETS_GO + 0.02, Shove::LETS_GO + 0.20]);
        let toward = Vec3::NEG_X * side;
        let yaw = -side * (0.55 + 0.95 * turns);
        let turn = Quat::from_rotation_y(yaw);

        let mut ankles = [Vec3::ZERO; 2];
        let mut soles = [Quat::IDENTITY; 2];
        for foot in 0..2 {
            let left = [1.0, -1.0][foot];
            let plant = outside + Quat::from_rotation_y(-0.55 * side) * vec3(0.11 * left, ankle, 0.0);
            // Right beside them, one foot a step back and the other one towards the scooter.
            let steps = if foot == front { vec3(-0.05 * side, 0.0, -0.05) } else { vec3(0.27 * side, 0.0, -0.22) };
            ankles[foot] = plant + steps * braces + Vec3::Y * 0.05 * 4.0 * braces * (1.0 - braces);
            soles[foot] = Quat::from_rotation_y(-side * (0.55 + 0.72 * braces) + 0.14 * left);
        }
        let mut hips = 0.5 * (ankles[0] + ankles[1]) + toward * (0.17 * pushes - 0.05 * swings);
        hips.y = outside.y + HIPS - 0.03 - 0.04 * braces - 0.05 * pushes;
        let bow = 0.44 * pushes + 0.08 * holds - 0.12 * swings;
        let leans = |angle: f32| turn * Quat::from_rotation_x(angle);
        // His chest faces what he holds on to, the shoulder of the hand on their arm comes along
        // with that, and in the end he is turned to the handle.
        let faces = grips.map_or(0.0, |[a, b]| {
            let way = 0.5 * (a + b) - hips;
            turn_between(yaw, way.x.atan2(way.z)).clamp(-0.6, 0.6)
        });
        let twist = faces * holds - side * (0.20 * pushes + TWISTS * ease(0.86, 1.20, time));
        let chest = turn * Quat::from_rotation_y(twist);
        let leans = [leans(0.4 * bow), chest * Quat::from_rotation_x(bow), leans(0.03 + 0.35 * bow)];
        // Each wrist a little before what the hand lies on.
        let mut placed = self.standing(&self.bowed(upper, hips, leans));
        let hands = [0, 1].map(|part| {
            let grip = grips.map(|it| it[usize::from(part == front)]);
            let shoulder = placed[upper.arms[part][0]].place;
            grip.map_or((shoulder, 0.0), |it| (it - toward * 0.075 - Vec3::Y * 0.055, holds))
        });
        hips += (self.follows(upper, &placed, hands) * vec3(1.0, 0.3, 1.0)).clamp_length_max(0.24);
        let mut pose = self.bowed(upper, hips, leans);
        placed = self.standing(&pose);
        for part in 0..2 {
            let left = [1.0, -1.0][part];
            let knee = turn * vec3((0.15 + 0.15 * braces) * left, 0.3, 1.0);
            upper.reach(&mut pose, &placed, self.feet[part].leg(), ankles[part], knee, Some(soles[part]));
            let arm = upper.arms[part];
            let shoulder = placed[arm[0]].place;
            let hangs = shoulder + chest * vec3(0.10 * left, -0.44, 0.10 + 0.25 * bow);
            let (grip, holds) = hands[part];
            let mut hand = hangs.lerp(grip, holds);
            if part == front {
                hand = hand.lerp(handle[part], ease(0.92, 1.24, time));
            }
            let lies = self.palm(part, toward * 0.45 + Vec3::Y, toward);
            upper.lay(&mut pose, &placed, arm, hand, chest * vec3(0.75 * left, -0.8, -0.5), (lies, holds));
        }
        Some(self.finished(pose, now, standing, ease(0.0, 0.32, time)))
    }
}
