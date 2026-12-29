//! Somebody on a scooter or in a boat, and how they get on and off. Neither has a door: they
//! step across, one foot after the other. Places are in metres in the frame of what they ride.

use glam::{Mat4, Quat, Vec3, Vec4, vec3};
use studio_assets::cars::{Class, Role};

use super::Body;
use super::seat::{Riding, rim};
use crate::car::{Car, ROLLS, turned};
use crate::crowd::{Saddle, seat_of};
use crate::door::{Boarding, ease};
use crate::kinds::STANDS;

/// How high the hips of somebody are who stands.
pub(super) const HIPS: f32 = 0.948;
/// From the handle of a scooter back to the wrist that holds it.
const WRIST: Vec3 = vec3(0.0, 0.035, -0.085);

/// Whoever stands beside a scooter with the closer hand on its handle turns the chest so much
/// further towards it than the hips, in radians. Otherwise that arm would go through the body.
pub(crate) const TWISTS: f32 = 0.6;

/// How somebody rides, the left one of two first.
pub(super) struct Hold {
    hips: Vec3,
    /// How far their hips and their chest lean ahead, in radians.
    leans: [f32; 2],
    /// Which way is up for them.
    upright: Quat,
    ankles: [Vec3; 2],
    /// Which way their knees point.
    knees: [Vec3; 2],
    pub(super) wrists: [Vec3; 2],
}

/// Between two places, on a way that goes up and down again on top of that.
pub(super) fn step(from: Vec3, to: Vec3, share: f32, lift: f32) -> Vec3 {
    from.lerp(to, share) + Vec3::Y * 4.0 * share * (1.0 - share) * lift
}

/// How somebody holds on to it, whose ankles are so high above their soles. `now` is where it
/// is drawn, and `level` where a scooter would be that does not lean.
pub(super) fn hold(car: &Car, ankle: f32, now: Mat4, level: Mat4) -> Option<Hold> {
    let kind = car.kind;
    let [seat, floor] = kind.seat;
    let steered = car.wheels()[0].2;
    // They lean less than what they are on.
    let up = now.inverse().transform_vector3(Vec3::Y);
    let upright = |share: f32| Quat::from_rotation_arc(Vec3::Y, Vec3::Y.lerp(up, share).normalize_or(Vec3::Y));
    let fast = (car.speed / kind.top).clamp(0.0, 1.0);
    if kind.class == Class::Scooter {
        let bars = car.damage.parts.iter().find(|it| it.role == Role::SteeringWheel)?;
        let fork = turned(kind, &car.damage, steered);
        let wrists = [1.0, -1.0].map(|left| fork.transform_point3(vec3(left * (bars.high.x - 0.065), kind.fork.y + 0.02, kind.fork.z - 0.04) + WRIST));
        // At a standstill one foot is on the road.
        let rolls = ease(ROLLS[0], ROLLS[1], car.speed.abs());
        let road = (now.inverse() * level).transform_point3(vec3(0.34, ankle - kind.ride(), floor.z - 0.10));
        let ankles = [1.0, -1.0].map(|left| floor + vec3(left * 0.105, ankle, 0.0));
        return Some(Hold {
            hips: seat,
            leans: [0.02, 0.13 + 0.12 * fast],
            upright: upright(0.35),
            ankles: [step(road, ankles[0], rolls, 0.05), ankles[1]],
            knees: [vec3(0.55 - 0.2 * rolls, 0.15 + 0.6 * rolls, 1.0), vec3(-0.35, 0.75, 1.0)],
            wrists,
        });
    }
    let stands = seat.y - floor.y > STANDS;
    let sways = upright(if stands { 0.75 } else { 0.5 });
    let hips = if stands { floor + sways * (seat - floor) - Vec3::Y * 0.03 * fast } else { seat };
    let wide = if stands { 0.17 } else { 0.14 };
    let motor = car.damage.parts.iter().find(|it| it.role == Role::Motor);
    let wrists = match (kind.fork != Vec3::ZERO, motor) {
        // One hand on the tiller, the other one on a knee.
        (true, Some(motor)) => {
            let grip = motor.axis + Quat::from_rotation_y(-steered) * (kind.fork - motor.axis);
            let own = vec3(-kind.fork.x.signum() * 0.17, 0.10, 0.36) + hips;
            let grip = grip + vec3(0.0, 0.03, -0.07);
            if kind.fork.x > 0.0 { [grip, own] } else { [own, grip] }
        }
        _ => {
            let seat = seat_of(car.key, kind, &car.damage, now, steered)?;
            [rim(&seat, 1.0), rim(&seat, -1.0)]
        }
    };
    Some(Hold {
        hips,
        leans: if stands { [0.03, 0.12 + 0.08 * fast] } else { [-0.10, 0.06 + 0.06 * fast] },
        upright: sways,
        // Whoever stands has one foot a little ahead of the other.
        ankles: [1.0, -1.0].map(|left| floor + vec3(left * wide, ankle, if stands { left * 0.09 } else { 0.0 })),
        knees: [1.0, -1.0].map(|left| vec3(0.2 * left, if stands { 0.1 } else { 0.7 }, 1.0)),
        wrists,
    })
}

impl Body {
    /// Somebody on a scooter or in a boat that is drawn at `now`. `level` is the same without
    /// the lean of a scooter, and `phase` goes from 0 on foot to 1 for whoever rides it.
    pub(crate) fn rider(
        &self,
        car: &Car,
        [now, level]: [Mat4; 2],
        boarding: Option<&Boarding>,
        phase: f32,
        standing: Mat4,
    ) -> Option<(Mat4, Vec<[Vec4; 2]>)> {
        let upper = self.upper.as_ref()?;
        let ankle = upper.rest(self.feet[0].leg()[2]).place.y;
        let goal = hold(car, ankle, now, level)?;
        let scooter = car.kind.class == Class::Scooter;
        let outside = boarding.map_or(Vec3::ZERO, |it| it.outside);
        let side = boarding.map_or(1.0, |it| it.side);
        // Whoever has just picked it up already stands there with a hand on its handle.
        let holds_it = boarding.is_some_and(|it| it.holds_it());
        // Once across, whoever gets on looks ahead.
        let toward = goal.hips - outside;
        let facing = if scooter { -0.55 * side } else { toward.x.atan2(toward.z) };
        // The foot that is further away from it goes first on a scooter, over its floor.
        let first = usize::from(side > 0.0);
        let (mut ankles, mut early) = ([Vec3::ZERO; 2], [0.0; 2]);
        let hips;
        let aside = Quat::from_rotation_y(facing);
        let plant = |foot: usize| outside + aside * vec3([0.11, -0.11][foot], 0.0, 0.0) + Vec3::Y * ankle;
        let bow;
        let yaw;
        let mut twist = 0.0;
        if scooter {
            let [over, after] = [ease(0.16, 0.58, phase), ease(0.62, 0.94, phase)];
            ankles[first] = step(plant(first), goal.ankles[first], over, 0.30);
            ankles[1 - first] = step(plant(1 - first), goal.ankles[1 - first], after, 0.07);
            let (go, sink) = (ease(0.26, 0.70, phase), ease(0.48, 0.90, phase));
            let high = outside.y + HIPS - 0.03;
            hips = outside.lerp(goal.hips, go).with_y(high + (goal.hips.y - high) * sink);
            early[1 - first] = if holds_it { 1.0 } else { ease(0.04, 0.24, phase) };
            early[first] = ease(0.22, 0.48, phase);
            bow = 0.30 * 4.0 * go * (1.0 - go);
            yaw = facing * (1.0 - ease(0.34, 0.70, phase));
            twist = -side * TWISTS * early[1 - first] * (1.0 - ease(0.30, 0.62, phase));
        } else if boarding.is_some_and(|it| it.deck) {
            // Up from the helm and a step to where he stands on the deck, or back.
            let sits = goal.hips.y - car.kind.seat[1].y < STANDS;
            let way = |foot: usize, share: f32| {
                let (from, to) = (plant(foot), goal.ankles[foot]);
                step(from, to, share, (0.3 * from.distance(to)).min(0.13))
            };
            ankles[first] = way(first, ease(0.14, 0.58, phase));
            ankles[1 - first] = way(1 - first, ease(0.50, 0.92, phase));
            let sink = ease(if sits { 0.36 } else { 0.12 }, 0.96, phase);
            let high = outside.y + HIPS;
            hips = outside.lerp(goal.hips, ease(0.10, 0.84, phase)).with_y(high + (goal.hips.y - high) * sink);
            early = [ease(0.52, 0.94, phase); 2];
            bow = if sits { 0.42 } else { 0.05 } * 4.0 * sink * (1.0 - sink);
            yaw = 0.0;
        } else {
            // Onto the rim, over it with the other foot, and then down.
            let rim = car.kind.body.y;
            let end = goal.ankles;
            let middle = plant(first).lerp(end[first], 0.5).with_y(rim + ankle);
            let [onto, across, down] = [ease(0.10, 0.36, phase), ease(0.34, 0.66, phase), ease(0.64, 0.88, phase)];
            ankles[first] = if down > 0.0 { step(middle, end[first], down, 0.10) } else { step(plant(first), middle, onto, 0.12) };
            let above = (rim + ankle + 0.10 - 0.5 * (plant(1 - first).y + end[1 - first].y)).max(0.12);
            ankles[1 - first] = step(plant(1 - first), end[1 - first], across, above);
            let share = 0.25 * (onto + down) + 0.5 * across;
            let highs = [outside.y + HIPS, (rim + 0.82).max(goal.hips.y), goal.hips.y];
            let half = (2.0 * share).min(1.0);
            let rest = (2.0 * share - 1.0).max(0.0);
            hips = outside.lerp(goal.hips, share).with_y(highs[0] + (highs[1] - highs[0]) * half + (highs[2] - highs[1]) * rest);
            early = [ease(0.62, 0.94, phase); 2];
            bow = 0.42 * 4.0 * share * (1.0 - share);
            yaw = facing * (1.0 - ease(0.52, 0.86, phase));
        }
        let turn = Quat::from_rotation_y(yaw);
        let sits = ease(0.45, 0.95, phase);
        let upright = Quat::IDENTITY.slerp(goal.upright, sits);
        let leans = goal.leans.map(|it| it * sits);
        let twist = Quat::from_rotation_y(twist);
        let pelvis = turn * upright * Quat::from_rotation_x(leans[0] + 0.4 * bow);
        let chest = turn * twist * upright * Quat::from_rotation_x(leans[1] + bow);
        let head = turn * upright * Quat::from_rotation_x(0.03 + 0.5 * bow);
        let mut pose = self.bowed(upper, hips, [pelvis, chest, head]);
        let placed = self.standing(&pose);
        for foot in 0..2 {
            let left = [1.0, -1.0][foot];
            let ready = turn * vec3(0.15 * left, 0.3, 1.0);
            let knee = ready.lerp(goal.knees[foot], sits);
            let sole = turn * Quat::from_rotation_y(0.14 * left);
            upper.reach(&mut pose, &placed, self.feet[foot].leg(), ankles[foot], knee, Some(sole));
            let arm = upper.arms[foot];
            let shoulder = placed[arm[0]].place;
            let hangs = shoulder + turn * twist * vec3(0.10 * left, -0.44, 0.10 + 0.25 * bow);
            let hand = hangs.lerp(goal.wrists[foot], early[foot]);
            upper.reach(&mut pose, &placed, arm, hand, turn * twist * vec3(0.55 * left, -0.9, -0.6), None);
        }
        let blends = if boarding.is_some_and(|it| it.deck) { 0.36 } else { 0.14 };
        Some(self.finished(pose, now, standing, if holds_it { 1.0 } else { ease(0.0, blends, phase) }))
    }

    /// Somebody behind whoever rides a scooter, or on the way there: over the seat with the leg
    /// that is further away, then down, then up with the other foot. `outside` is where they
    /// stand beside it.
    pub(crate) fn pillion(
        &self,
        saddle: &Saddle,
        riding: &Riding,
        outside: Option<Vec3>,
        phase: f32,
        standing: Mat4,
    ) -> Option<(Mat4, Vec<[Vec4; 2]>)> {
        let upper = self.upper.as_ref()?;
        let ankle = upper.rest(self.feet[0].leg()[2]).place.y;
        let [ahead, own] = saddle.hips;
        let outside = outside.unwrap_or(vec3(0.5, -saddle.ride, own.z));
        let side = if outside.x < 0.0 { -1.0 } else { 1.0 };
        // The foot next to the scooter goes last.
        let far = usize::from(side > 0.0);
        let upright = saddle.upright(0.45);
        let Riding { looks, sways } = *riding;

        let over = ease(0.13, 0.60, phase);
        let sink = ease(0.50, 0.84, phase);
        let last = ease(0.70, 0.95, phase);
        let sits = ease(0.55, 0.95, phase);
        let high = outside.y + HIPS;
        let across = outside.lerp(own, ease(0.20, 0.66, phase));
        let hips = across.with_y(high + 0.03 * 4.0 * over * (1.0 - over) + (own.y - high) * sink);
        let bow = 4.0 * over * (1.0 - over) * (1.0 - 0.4 * sink);

        let sways = Quat::from_rotation_x(sways.x) * Quat::from_rotation_z(-sways.y);
        let turned = |share: f32| Quat::IDENTITY.slerp(Quat::from_rotation_y(looks.x), share * sits);
        let own_up = Quat::IDENTITY.slerp(upright, sits);
        // While one leg is in the air, the body leans the other way.
        let tilts = Quat::from_rotation_z(-side * 0.20 * bow);
        let pelvis = own_up * tilts * Quat::from_rotation_x(0.10 * bow - 0.10 * sits);
        let chest = own_up * tilts * Quat::IDENTITY.slerp(sways, sits) * turned(0.24) * Quat::from_rotation_x(0.34 * bow + 0.04 * sits);
        let head = own_up * Quat::IDENTITY.slerp(sways, 0.4 * sits) * turned(1.0) * Quat::from_rotation_x(0.22 * bow + (0.03 - looks.y) * sits);
        let mut pose = self.bowed(upper, hips, [pelvis, chest, head]);
        let placed = self.standing(&pose);

        let plant = |foot: usize| outside + vec3([0.10, -0.10][foot], ankle, 0.0);
        let pegs = saddle.pegs.map(|it| it + Vec3::Y * ankle);
        // Around behind the seat, above its end.
        let way = [
            plant(far),
            vec3(0.55 * outside.x, own.y - 0.18, own.z - 0.34),
            vec3(-0.04 * side, own.y + 0.20, own.z - 0.36),
            vec3(-0.36 * side, own.y - 0.10, own.z - 0.10),
            pegs[far],
        ];
        for foot in 0..2 {
            let left = [1.0, -1.0][foot];
            let (at, knee) = if foot == far {
                let knee = vec3(0.35 * left, 0.35, 1.0).lerp(vec3(1.1 * left, 0.25, 0.75), bow);
                (along(&way, over), knee)
            } else {
                (step(plant(foot), pegs[foot], last, 0.09), vec3(0.45 * left, 0.40, 1.0))
            };
            let lifted = if foot == far { bow } else { 0.5 * last * (1.0 - last) };
            let sole = Quat::from_rotation_y(left * (0.14 + 0.12 * sits)) * Quat::from_rotation_x(0.75 * lifted);
            upper.reach(&mut pose, &placed, self.feet[foot].leg(), at, knee, Some(sole));

            let arm = upper.arms[foot];
            let shoulder = placed[arm[0]].place;
            let hangs = shoulder + vec3(0.10 * left, -0.44, 0.12);
            // On the sides of whoever sits ahead of them, just above the hips.
            let holds = ahead + upright * vec3(0.185 * left, 0.17, -0.075);
            let lies = self.palm(foot, vec3(-0.20 * left, 0.12, 1.0), vec3(-left, -0.15, 0.0));
            let near = ahead + upright * vec3(0.17 * side, 0.50, -0.10);
            let (hand, share) = if foot == far {
                // First on their shoulder.
                let rests = hangs.lerp(near, ease(0.02, 0.20, phase));
                (rests.lerp(holds, ease(0.74, 0.96, phase)), ease(0.74, 0.96, phase))
            } else {
                (hangs.lerp(holds, ease(0.66, 0.92, phase)), ease(0.66, 0.92, phase))
            };
            upper.lay(&mut pose, &placed, arm, hand, vec3(0.75 * left, -0.8, -0.45), (lies, share));
        }
        Some(self.finished(pose, saddle.now, standing, ease(0.0, 0.12, phase)))
    }
}

/// On a round way through places, `share` of it.
fn along(places: &[Vec3], share: f32) -> Vec3 {
    let last = places.len() - 1;
    let at = (share * last as f32).clamp(0.0, last as f32);
    let index = (at as usize).min(last - 1);
    let t = at - index as f32;
    let [a, b, c, d] = [index.saturating_sub(1), index, index + 1, (index + 2).min(last)].map(|it| places[it]);
    let (t2, t3) = (t * t, t * t * t);
    0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (3.0 * b - a - 3.0 * c + d) * t3)
}
