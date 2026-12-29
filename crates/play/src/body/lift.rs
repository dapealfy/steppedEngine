//! How he picks up a scooter that lies on the road: down to it with his knees and his back, one
//! hand at its handle and the other one below its seat, and up again with a few steps towards
//! it while it turns onto its wheels.

use glam::{Mat4, Quat, Vec3, Vec4, vec3};

use super::Body;
use super::ride::{HIPS, TWISTS, hold, step};
use crate::car::Car;
use crate::door::{Heave, ease};

/// So far he bends his knees, in metres, and his back, in radians.
const CROUCHES: f32 = 0.40;
const BOWS: f32 = 1.06;
/// What his hands still lack to get down to it, his back makes up for, up to so many radians, and
/// then his knees, but his hips stay so high above the road: lower than that his legs do not fold.
const STOOPS: f32 = 1.82;
const LOWEST: f32 = 0.43;
/// How far his shoulders come down for each radian that he stoops further, in metres.
const LEVER: f32 = 0.40;

impl Body {
    /// He heaves a scooter onto its wheels that is drawn at `now`, and has got so far with it.
    /// In the end he stands beside it with one hand on its handle, as [`Body::rider`] begins.
    pub(crate) fn heaves(&self, car: &Car, now: Mat4, heave: &Heave, standing: Mat4) -> Option<(Mat4, Vec<[Vec4; 2]>)> {
        let upper = self.upper.as_ref()?;
        let &Heave { time, frame, from, outside, side } = heave;
        let ankle = upper.rest(self.feet[0].leg()[2]).place.y;
        let wrists = hold(car, ankle, now, now)?.wrists;
        let seat = car.kind.seat[0];
        // From the frame of the scooter into the one in which it will stand.
        let into = frame.inverse() * now;
        let (_, tips, _) = into.to_scale_rotation_translation();
        // The foot and the hand towards its handlebars.
        let front = usize::from(side < 0.0);

        let crouch = ease(0.04, 0.50, time) * (1.0 - ease(0.74, 1.40, time));
        let bows = ease(0.04, 0.48, time) * (1.0 - ease(0.88, 1.60, time));
        let bow = BOWS * bows;
        let turn = Quat::from_rotation_y(heave.facing());
        let mut ankles = [Vec3::ZERO; 2];
        let mut soles = [Quat::IDENTITY; 2];
        for foot in 0..2 {
            let left = [1.0, -1.0][foot];
            let (first, second) = if foot == front { (ease(0.80, 1.06, time), ease(1.40, 1.66, time)) } else { (ease(1.08, 1.38, time), 0.0) };
            let there = if foot == front { 0.55 * first + 0.45 * second } else { first };
            let lift = 0.28 * (first * (1.0 - first) + second * (1.0 - second));
            let plant = |place: Vec3, yaw: f32, apart: f32| place + Quat::from_rotation_y(yaw) * vec3(apart * left, ankle, 0.0);
            ankles[foot] = step(plant(from, -1.45 * side, 0.17), plant(outside, -0.55 * side, 0.11), there, 0.0) + Vec3::Y * lift;
            soles[foot] = Quat::from_rotation_y(-side * (1.45 - 0.90 * there) + 0.14 * left);
        }
        // Over the feet, and behind them as long as he is down.
        let ground = from.lerp(outside, heave.walks()).y;
        let mut hips = (0.5 * (ankles[0] + ankles[1]) - turn * Vec3::Z * 0.10 * crouch).with_y(ground + HIPS - 0.03 - CROUCHES * crouch);
        let chest = turn * Quat::from_rotation_y(-side * TWISTS * ease(1.10, 1.75, time));
        let knees = [1.0, -1.0].map(|left| turn * vec3((0.15 + 0.08 * crouch) * left, 0.3, 1.0));
        let leans = |bow: f32, back: f32| {
            let leans = |angle: f32| turn * Quat::from_rotation_x(angle);
            [leans(0.50 * bow - back), chest * Quat::from_rotation_x(bow), leans(0.03 + 0.62 * bow)]
        };
        // His hips lean as far as his thighs let them, and his back does the rest.
        let leans = |bow: f32, hips: Vec3| {
            let mut back = 0.0;
            for _ in 0..2 {
                let placed = self.standing(&self.bowed(upper, hips, leans(bow, back)));
                back += upper.tips(&placed, [0, 1].map(|foot| (self.feet[foot].leg(), ankles[foot], knees[foot])));
            }
            leans(bow, back)
        };
        // Where each wrist holds on to it, which way the fingers point there and what the palm
        // faces, and how much it does so by now.
        let holds = [0, 1].map(|part| {
            let (grip, holds, [fingers, palm]) = if part == front {
                (wrists[part] + vec3(-0.015 * side, 0.02, 0.0), ease(0.12, 0.52, time), [vec3(-0.2 * side, -0.7, 0.7), vec3(0.0, -0.7, -0.7)])
            } else {
                let below = vec3(0.17 * side, seat.y - 0.09, seat.z - 0.20);
                (below, ease(0.18, 0.56, time) * (1.0 - ease(1.58, 1.92, time)), [vec3(-side, 0.15, 0.1), vec3(0.0, 1.0, 0.0)])
            };
            let mut grip = into.transform_point3(grip);
            // The knuckles do not go into the road.
            grip.y = grip.y.max(ground + 0.075);
            (grip, holds, self.palm(part, tips * fingers, tips * palm))
        });
        let reaches = holds.map(|(grip, holds, _)| (grip, holds));
        // Down to it as far as it takes his hands to get there: with his back first.
        let mut bow = bow;
        for _ in 0..3 {
            let placed = self.standing(&self.bowed(upper, hips, leans(bow, hips)));
            let lacks = (-self.follows(upper, &placed, reaches).y).max(0.0);
            bow = (bow + lacks / LEVER).min(STOOPS * bows);
        }
        let mut placed = self.standing(&self.bowed(upper, hips, leans(bow, hips)));
        let goes = self.follows(upper, &placed, reaches);
        hips += (goes * vec3(0.9, 1.0, 0.9)).clamp_length_max(0.34);
        hips.y = hips.y.max(ground + LOWEST);
        let mut pose = self.bowed(upper, hips, leans(bow, hips));
        placed = self.standing(&pose);
        for part in 0..2 {
            let left = [1.0, -1.0][part];
            upper.reach(&mut pose, &placed, self.feet[part].leg(), ankles[part], knees[part], Some(soles[part]));
            let arm = upper.arms[part];
            let shoulder = placed[arm[0]].place;
            let hangs = shoulder + chest * vec3(0.10 * left, -0.44, 0.10 + 0.25 * bow);
            let (grip, holds, lies) = holds[part];
            let lets_go = 1.0 - ease(1.45, 1.90, time);
            // The hand below its seat comes from above while it lies there, and turns its palm up
            // only as the seat comes up.
            let turns = if part == front { 1.0 } else { ease(0.35, 0.85, (tips * Vec3::Y).y) };
            let hand = hangs.lerp(grip, holds);
            let placed = upper.shrugs(&mut pose, &placed, part, hand);
            upper.lay(&mut pose, &placed, arm, hand, chest * vec3(0.55 * left, -0.9, -0.6), (lies, holds * lets_go * turns));
        }
        Some(self.finished(pose, frame, standing, ease(0.0, 0.24, time)))
    }
}
