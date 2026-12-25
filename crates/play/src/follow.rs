//! The cameras of Play: over the shoulder of somebody on foot, turned by the
//! mouse, and close behind a car. That one stays calm while somebody corrects the steering
//! or changes lanes, and swings around behind the car once it really turns. It leans with
//! the road on hills and pulls back a little with speed. Both stay out of walls and the
//! ground, and the one behind a car rises over others that it would go through.

use glam::{Quat, Vec2, Vec3};
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::prelude::*;

use crate::door::ease;
use crate::kinds::Kind;
use crate::land::{FURNITURE, Surroundings};
use crate::math::{heading_of, smoothing, to_physics, turn_between};

/// How the camera looks, as the studio's camera counts: a heading clockwise
/// from north and an angle above the horizon, both in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub eye: Vec3,
    pub heading: f32,
    pub pitch: f32,
    /// Vertical field of view.
    pub fov: f32,
}

const WALKING_FOV: f32 = 0.96;
/// Behind a car that stands.
const DRIVING_FOV: f32 = 0.96;
/// How far the camera is behind the back of a car that stands, for each metre that
/// the car is tall, so that it fills the picture down to the lower edge, and how far
/// at least, in metres.
const BEHIND: (f32, f32) = (1.73, 2.6);
/// For every metre that something is taller than a van, the camera stays so much further
/// back, or it would look over the lower end of a truck.
const TALL: (f32, f32) = (1.85, 0.4);
/// And for every metre that something is lower than a family car, it looks higher by this.
const LOW: (f32, f32) = (1.42, 0.9);
/// How much further back the camera is at full speed, in metres, and how much wider it
/// looks. Only a little, so that the car stays large.
const AT_SPEED: (f32, f32) = (0.4, 0.05);
/// From this speed on the camera pulls back no further, in metres a second.
const FULL_SPEED: f32 = 30.0;
/// How the camera looks from behind a car to a place a little below its roof. It ends
/// up above the roof, so that one sees the road past it.
const CHASE_PITCH: f32 = -0.125;
/// The steepest hill that the camera leans with, as metres of height for each metre.
const STEEPEST: f32 = 0.25;
/// As long as a car goes less than this away from where the camera looks, the camera stays
/// as it is, and the same for a car that dives as it brakes, both in radians.
const CALM: f32 = 0.20;
const NODS: f32 = 0.03;
/// Whoever turns slower than this goes straight on, in radians a second, and has done with
/// a turn after so many seconds of that.
const STRAIGHT: f32 = 0.06;
const DONE: f32 = 0.35;
/// So many seconds the camera takes to come back behind the car after a turn.
const BACK: f32 = 0.9;
/// The further the car has turned beyond what is calm, the faster the camera follows: this
/// far beyond it, in radians, twice as fast as far beyond in so many seconds.
const BEYOND: f32 = 0.36;
/// It never swings around faster than this, in radians a second, and needs so many seconds
/// to get going.
const FASTEST: f32 = 3.2;
const SOFTLY: f32 = 0.10;
/// The lowest and highest the camera may look.
const PITCH: (f32, f32) = (-1.25, 1.0);
/// How far the camera keeps from walls, in metres.
const MARGIN: f32 = 0.22;
/// It looks so far past the right of somebody's head, in metres. Where a wall leaves less room
/// for that, it looks over their shoulder from up to so much higher.
const SHOULDER: f32 = 0.38;
const OVER: f32 = 0.20;
/// With a wall behind them it comes so close at most. Closer than that to the middle of their
/// head they are not drawn, or one would look into it.
const CLOSEST: f32 = 0.12;
const WITHIN: f32 = 0.33;
/// Behind somebody who has fallen it looks down by so much, stays so far away, and needs so many
/// seconds to follow them.
const FALLEN: (f32, f32, f32) = (-0.27, 3.5, 0.10);
/// Out of somebody's own eyes, a little wider than from behind them. On the way there it goes past
/// the right side of their head: at first forwards, until that share of it, and from this one on to
/// the middle. They are out of the picture from half of it on.
const OWN_FOV: f32 = 1.05;
const FORWARDS: f32 = 0.85;
const INWARDS: f32 = 0.35;
/// So many seconds it takes from there to where it is otherwise, and back.
const CHANGES: f32 = 0.6;
/// From a seat one looks so much higher than the camera behind the vehicle does, in radians.
const SEATED: f32 = 0.10;

/// What the camera follows.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Subject {
    Walker,
    Car,
    Fallen,
}

pub struct Follow {
    /// Where the player turns the camera: its heading and pitch.
    pub aim: Vec2,
    view: View,
    /// Seconds since the mouse last turned the camera behind a car.
    since_look: f32,
    /// The heading that the camera behind a car has settled on, how fast it swings around
    /// right now, whether it does so because the car has turned, and for how many seconds
    /// that has gone straight on.
    chase: f32,
    turns: f32,
    swings: bool,
    straight: f32,
    /// How much of the way back speed pulls it, from 0 to 1.
    pull: f32,
    /// How steeply the car behind which the camera is goes uphill, in radians, as far
    /// as the camera has followed.
    climb: f32,
    /// How far the camera has had to come closer than it wanted, and how far to the right of
    /// somebody's head there has been room for it.
    closer: f32,
    beside: f32,
    /// It is in their head.
    within: bool,
    /// Where they were in the last frame.
    walker: Vec3,
    /// How far it has gone up over another car.
    over: f32,
    /// What it has followed so far, and how the view before the last change differs from this
    /// one: its place, its heading, pitch and field of view, and how much of that is left.
    subject: Subject,
    apart: (Vec3, Vec3),
    left: f32,
    /// Where it looks at somebody who falls.
    fallen: Vec3,
}

impl Follow {
    pub fn new(heading: f32) -> Self {
        Self {
            aim: Vec2::new(heading, -0.18),
            view: View { eye: Vec3::ZERO, heading, pitch: -0.18, fov: WALKING_FOV },
            since_look: 10.0,
            chase: heading,
            turns: 0.0,
            swings: false,
            straight: 0.0,
            pull: 0.0,
            climb: 0.0,
            closer: 0.0,
            beside: SHOULDER,
            within: false,
            walker: Vec3::ZERO,
            over: 0.0,
            subject: Subject::Walker,
            apart: (Vec3::ZERO, Vec3::ZERO),
            left: 0.0,
            fallen: Vec3::ZERO,
        }
    }

    pub fn view(&self) -> View {
        self.view
    }

    /// Lifts the camera out of the water.
    pub fn stay_above(&mut self, height: f32) {
        self.view.eye.y = self.view.eye.y.max(height);
    }

    /// Turns the aim with the mouse or a stick, in radians right and up.
    pub fn turn(&mut self, look: Vec2) {
        self.aim.x = (self.aim.x + look.x).rem_euclid(std::f32::consts::TAU);
        self.aim.y = (self.aim.y + look.y).clamp(PITCH.0, PITCH.1);
        if look != Vec2::ZERO {
            self.since_look = 0.0;
        }
    }

    /// Goes from behind somebody to between their own eyes: so far, from 0 to 1.
    pub fn lean_in(&mut self, eyes: Vec3, share: f32) {
        let (along, aside) = (ease(0.0, FORWARDS, share), ease(INWARDS, 1.0, share));
        let forward = look_way(self.view.heading, self.view.pitch);
        let off = self.view.eye - eyes;
        let back = forward * off.dot(forward);
        self.view.eye = eyes + back * (1.0 - along) + (off - back) * (1.0 - aside);
        self.view.fov += (OWN_FOV - self.view.fov) * along;
        self.within |= share > 0.5;
    }

    /// Goes from behind a vehicle to between the eyes of whoever sits in it or on it: so far, from
    /// 0 to 1. They look where it points, `ahead`, unless the player looks around. Comes after
    /// `driving`.
    pub fn sit_in(&mut self, eyes: Vec3, ahead: f32, share: f32) {
        let share = ease(0.0, 1.0, share);
        let free = (2.0 - self.since_look).clamp(0.0, 1.0);
        self.view.eye = self.view.eye.lerp(eyes, share);
        self.view.heading += turn_between(self.view.heading, ahead) * share * (1.0 - free);
        self.view.pitch += SEATED * share;
        self.view.fov += (OWN_FOV - self.view.fov) * share;
        self.within = share > 0.5;
    }

    /// Whether the camera is so close to whoever it follows that nobody should see them.
    pub fn is_within(&self) -> bool {
        self.within && self.subject != Subject::Fallen
    }

    /// Over the shoulder of somebody whose soles are at `feet`.
    pub fn walking(&mut self, around: &Surroundings, feet: Vec3, seconds: f32) {
        let (heading, pitch) = (self.aim.x, self.aim.y);
        let forward = look_way(heading, pitch);
        let right = Vec3::new(heading.cos(), 0.0, heading.sin());
        // Below the head and to the right of it, so that the person stands to the left, but not in
        // the wall beside them.
        let head = feet + Vec3::Y * 1.48;
        let room = room_for(around, head, right, SHOULDER, 0.0, None);
        // Whoever has just been brought there is looked at from the right place at once.
        let anew = self.subject != Subject::Walker || self.walker.distance(feet) > 1.0;
        let soon = if anew { 1.0 } else { smoothing(seconds, if room < self.beside { 0.05 } else { 0.3 }) };
        self.beside += (room - self.beside) * soon;
        self.walker = feet;
        let pivot = head + right * self.beside + Vec3::Y * OVER * (1.0 - self.beside / SHOULDER);
        let wanted = 3.06 - 0.9 * pitch.min(0.0).abs().min(1.0);
        let reach = room_for(around, pivot, -forward, wanted, CLOSEST, None);
        // Pulled in at once, let out slowly, so that it never sees through a wall.
        self.closer = if reach < wanted - self.closer {
            wanted - reach
        } else {
            self.closer + ((wanted - reach) - self.closer) * smoothing(seconds, 0.3)
        };
        let distance = (wanted - self.closer).max(CLOSEST);
        let view = View { eye: pivot - forward * distance, heading, pitch, fov: WALKING_FOV };
        self.within = view.eye.distance(feet + Vec3::Y * 1.62) < WITHIN;
        self.show(around, Subject::Walker, view, pivot, seconds);
        self.settle(heading);
    }

    /// Behind somebody who has been thrown off what they rode, and whose hips are there.
    pub fn falling(&mut self, around: &Surroundings, hips: Vec3, seconds: f32) {
        if self.subject != Subject::Fallen {
            self.fallen = hips;
            self.aim.y = FALLEN.0;
        }
        self.fallen += (hips - self.fallen) * smoothing(seconds, FALLEN.2);
        let (heading, pitch) = (self.aim.x, self.aim.y);
        let back = -look_way(heading, pitch);
        let pivot = self.fallen + Vec3::Y * 0.6;
        let eye = pivot + back * clear(around, pivot, back, FALLEN.1, None);
        self.show(around, Subject::Fallen, View { eye, heading, pitch, fov: WALKING_FOV }, pivot, seconds);
        self.settle(heading);
        self.closer = 0.0;
    }

    /// Looks from there from now on, at something close to `pivot`. Where somebody falls or gets
    /// up again, the camera glides from one place to the other.
    fn show(&mut self, around: &Surroundings, subject: Subject, view: View, pivot: Vec3, seconds: f32) {
        if subject != self.subject {
            let old = self.view;
            let glides = [subject, self.subject].contains(&Subject::Fallen);
            self.left = if glides { 1.0 } else { 0.0 };
            self.apart = (old.eye - view.eye, Vec3::new(turn_between(view.heading, old.heading), old.pitch - view.pitch, old.fov - view.fov));
            self.subject = subject;
        }
        self.view = view;
        self.left = (self.left - seconds / CHANGES).max(0.0);
        if self.left > 0.0 {
            let share = ease(0.0, 1.0, self.left);
            let to = view.eye + self.apart.0 * share - pivot;
            let far = to.length().max(0.3);
            let turned = self.apart.1 * share;
            self.view = View {
                eye: pivot + to / far * clear(around, pivot, to, far, None),
                heading: view.heading + turned.x,
                pitch: view.pitch + turned.y,
                fov: view.fov + turned.z,
            };
        }
    }

    /// Behind somebody who goes that way.
    fn settle(&mut self, heading: f32) {
        (self.chase, self.turns, self.swings, self.straight) = (heading, 0.0, false, 0.0);
    }

    /// Lets the camera behind a car go on for a moment. The car goes towards `going` at
    /// `speed`, turns at `yaw` radians a second and points uphill by `climb` radians.
    fn swing(&mut self, (going, speed, yaw): (f32, f32, f32), climb: f32, seconds: f32) {
        self.straight = if yaw.abs() < STRAIGHT { self.straight + seconds } else { 0.0 };
        let off = turn_between(self.chase, going);
        let beyond = (off.abs() - CALM).max(0.0);
        self.swings = beyond > 0.0 || self.swings && off.abs() > 0.02;
        let back = if self.swings || self.straight > DONE { off / BACK } else { 0.0 };
        let along = beyond / BEYOND * (1.0 + beyond / BEYOND) * off.signum();
        // Nobody wants the view to whirl around while they park.
        let brisk = 0.4 + 0.6 * ease(0.0, 8.0, speed);
        let wanted = ((back + along) * brisk).clamp(-FASTEST, FASTEST);
        self.turns += (wanted - self.turns) * smoothing(seconds, SOFTLY);
        self.chase += self.turns * seconds;
        let nods = climb - self.climb;
        self.climb += (nods - nods.clamp(-NODS, NODS)) * smoothing(seconds, 0.35) + nods.clamp(-NODS, NODS) * smoothing(seconds, 1.6);
    }

    /// Orbit to the open side so the roof doesn't hide the player as the
    /// camera pulls out. Join the walking and driving views at their actual
    /// distances, without cutting across the interior.
    pub fn boarding(&mut self, around: &Surroundings, at: Vec3, heading: f32, side: f32, phase: f32) {
        let weight = ease(0.0, 0.43, phase) * (1.0 - ease(0.53, 1.0, phase));
        let view = self.view;
        let yaw = view.heading + turn_between(view.heading, heading + side * 0.88) * weight;
        let pitch = view.pitch + (-0.22 - view.pitch) * weight;
        let distance = (at - view.eye).length();
        let pivot = (view.eye + look_way(view.heading, view.pitch) * distance).lerp(at, weight);
        let back = -look_way(yaw, pitch);
        let wanted = distance + (3.15 - distance) * weight;
        let reach = clear(around, pivot, back, wanted, None);
        self.view = View {
            eye: pivot + back * reach,
            heading: yaw,
            pitch,
            fov: view.fov + (0.80 - view.fov) * weight,
        };
    }

    /// Change camera modes while both views coincide at the door.
    pub fn face(&mut self, heading: f32) {
        self.aim = Vec2::new(heading, -0.18);
        self.since_look = 10.0;
        self.settle(heading);
        self.closer = 0.0;
    }

    /// Behind a car whose body stands at `place`, turned by `turn`, moving at
    /// `velocity`, and turning at `yaw` radians a second, clockwise seen from above.
    pub fn driving(
        &mut self,
        around: &Surroundings,
        (kind, body): (&Kind, RigidBodyHandle),
        (place, turn): (Vec3, Quat),
        velocity: Vec3,
        yaw: f32,
        seconds: f32,
    ) {
        self.since_look += seconds;
        self.within = false;
        let ahead = turn * Vec3::Z;
        let speed = Vec2::new(velocity.x, velocity.z).length();
        // Moving, the camera follows the way that its back wheels go, which is where it points
        // unless it slides; standing, where it points.
        let back = turn * Vec3::Z * kind.wheels[2].z;
        let level = Vec2::new(velocity.x - yaw * back.z, velocity.z + yaw * back.x);
        let going = if speed > 3.0 && velocity.dot(ahead) > 0.0 {
            heading_of(Vec3::new(level.x, 0.0, level.y))
        } else {
            heading_of(ahead)
        };
        // This close, the roof would hide the road downhill if the camera stayed level.
        let climb = ahead.y.clamp(-STEEPEST, STEEPEST).asin();
        let moments = (seconds * 60.0).ceil().max(1.0);
        for _ in 0..moments as usize {
            self.swing((going, speed, yaw), climb, seconds / moments);
        }
        self.pull += ((speed / FULL_SPEED).min(1.0) - self.pull) * smoothing(seconds, 0.6);

        // The mouse looks around for a while, then the camera comes back behind.
        let free = (2.0 - self.since_look).clamp(0.0, 1.0);
        let behind = Vec2::new(self.chase, CHASE_PITCH + self.climb);
        if free == 0.0 {
            self.aim = behind;
        }
        let heading = behind.x + turn_between(behind.x, self.aim.x) * free;
        let pitch = behind.y + (self.aim.y - behind.y) * free;
        // Behind the car and a little above its roof, looking past it at the road.
        let target = place + Vec3::Y * (kind.crown() - 0.2);
        let back = -look_way(heading, pitch);
        let tall = kind.ride() + kind.crown();
        let gap = (BEHIND.0 * tall).max(BEHIND.1) + TALL.1 * (tall - TALL.0).max(0.0) + AT_SPEED.0 * self.pull;
        let eye = target + back * clear(around, target, back, kind.body.z + gap, Some(body));
        let over = over_cars(around, eye, velocity, body);
        self.over += (over - self.over) * smoothing(seconds, if over > self.over { 0.07 } else { 0.45 });
        let eye = if self.over > 0.01 { eye + Vec3::Y * clear(around, eye, Vec3::Y, self.over, Some(body)).min(self.over) } else { eye };
        // Low cars would leave a wide strip of road below them.
        let low = LOW.1 * (LOW.0 - tall).clamp(0.0, 0.4);
        let toward = target - Vec3::Y * (0.42 - low) + look_way(heading, self.climb) * 5.0 - eye;
        let view = View {
            eye,
            heading: heading_of(toward),
            pitch: toward.y.atan2(Vec2::new(toward.x, toward.z).length()),
            fov: DRIVING_FOV + AT_SPEED.1 * self.pull,
        };
        self.show(around, Subject::Car, view, target, seconds);
    }
}

pub(crate) fn look_way(heading: f32, pitch: f32) -> Vec3 {
    let (sin_h, cos_h) = heading.sin_cos();
    let (sin_p, cos_p) = pitch.sin_cos();
    Vec3::new(sin_h * cos_p, sin_p, -cos_h * cos_p)
}

/// How far up the camera has to go so that it is not inside another car, now or in a moment.
fn over_cars(around: &Surroundings, eye: Vec3, velocity: Vec3, own: RigidBodyHandle) -> f32 {
    /// Over a truck, in metres.
    const HIGHEST: f32 = 2.6;
    let cars = InteractionGroups::new(Group::ALL, Group::GROUP_3, InteractionTestMode::And);
    let filter = QueryFilter::exclude_fixed().groups(cars).exclude_rigid_body(own);
    let queries = around.world.query_pipeline_with_filter(filter);
    let options = ShapeCastOptions { max_time_of_impact: HIGHEST, ..ShapeCastOptions::default() };
    let below = |soon: f32| {
        let start = Pose::from_translation(to_physics(eye + velocity * soon + Vec3::Y * HIGHEST));
        let hit = queries.cast_shape(&start, to_physics(Vec3::NEG_Y), &Ball::new(0.3), options);
        hit.map_or(0.0, |(_, hit)| HIGHEST - hit.time_of_impact + 0.05)
    };
    [0.0, 0.12, 0.25].map(below).into_iter().fold(0.0, f32::max)
}

/// How far a ball of the camera's size can go from `from` along `way`, up to `wanted`.
pub(crate) fn clear(around: &Surroundings, from: Vec3, way: Vec3, wanted: f32, skip: Option<RigidBodyHandle>) -> f32 {
    room_for(around, from, way, wanted, 0.3, skip)
}

/// The same, and at least `least`.
fn room_for(around: &Surroundings, from: Vec3, way: Vec3, wanted: f32, least: f32, skip: Option<RigidBodyHandle>) -> f32 {
    let big = InteractionGroups::new(Group::ALL, !FURNITURE, InteractionTestMode::And);
    let mut filter = QueryFilter::only_fixed().exclude_sensors().groups(big);
    if let Some(body) = skip {
        filter = filter.exclude_rigid_body(body);
    }
    let queries = around.world.query_pipeline_with_filter(filter);
    let ball = Ball::new(MARGIN);
    let options = ShapeCastOptions {
        max_time_of_impact: wanted,
        stop_at_penetration: false,
        ..ShapeCastOptions::default()
    };
    let start = Pose::from_translation(to_physics(from));
    match queries.cast_shape(&start, to_physics(way.normalize_or(Vec3::Y)), &ball, options) {
        Some((_, hit)) => (hit.time_of_impact - 0.05).clamp(least, wanted),
        None => wanted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::car::tests::{makes, thrown};
    use crate::car::{Car, Pedals};
    use crate::math::from_physics;

    /// What the camera behind a car did while somebody drove, in degrees and seconds.
    #[derive(Clone, Copy, Debug, Default)]
    struct Shot {
        /// The most that the car was turned, and how fast it turned at most.
        swung: f32,
        whirled: f32,
        /// The same of the camera.
        moved: f32,
        fastest: f32,
        /// How much faster it got in a step.
        jerk: f32,
        /// How far the car went past the middle of the picture at most, and in the end, and
        /// for how long after the turn that was more than three degrees.
        apart: f32,
        left: f32,
        comes: f32,
        /// How far it looked up and down.
        nods: f32,
    }

    /// Films somebody who sets out at a speed in kilometres an hour.
    fn film(make: &crate::Make, speed: f32, seconds: f32, pedals: &dyn Fn(f32) -> Pedals) -> Shot {
        let (mut around, mut car) = thrown(make, speed);
        let mut camera = Follow::new(car.heading());
        let shoot = |camera: &mut Follow, around: &Surroundings, car: &Car, seconds: f32| {
            let body = &around.world.bodies[car.body];
            camera.driving(around, (car.kind, car.body), car.now, from_physics(body.linvel()), -body.angvel().y, seconds);
            camera.view()
        };
        shoot(&mut camera, &around, &car, 10.0);
        let mut shot = Shot::default();
        let (mut last, mut heading, mut rate) = (camera.view(), car.heading(), 0.0);
        let [mut turned, mut followed] = [0.0_f32; 2];
        let mut nods = [f32::MAX, f32::MIN];
        for step in 0..(seconds * crate::RATE) as usize {
            car.drive(&mut around, pedals(step as f32 * crate::STEP), crate::STEP);
            around.world.step();
            car.settle(&around);
            let view = shoot(&mut camera, &around, &car, crate::STEP);
            let turns = turn_between(heading, car.heading()).to_degrees();
            let by = turn_between(last.heading, view.heading).to_degrees();
            (turned, followed) = (turned + turns, followed + by);
            (shot.swung, shot.moved) = (shot.swung.max(turned.abs()), shot.moved.max(followed.abs()));
            shot.whirled = shot.whirled.max((turns * crate::RATE).abs());
            shot.fastest = shot.fastest.max((by * crate::RATE).abs());
            shot.jerk = shot.jerk.max((by * crate::RATE - rate).abs());
            shot.left = turn_between(view.heading, car.heading()).to_degrees();
            shot.apart = shot.apart.max(shot.left.abs());
            let still = (turns * crate::RATE).abs() < 8.0;
            shot.comes += if still && shot.left.abs() > 3.0 { crate::STEP } else { 0.0 };
            nods = [nods[0].min(view.pitch), nods[1].max(view.pitch)];
            (last, heading, rate) = (view, car.heading(), by * crate::RATE);
        }
        shot.nods = (nods[1] - nods[0]).to_degrees();
        shot
    }

    /// What it is called, how fast it is, and what the pedals and the wheel do at which second.
    type Drive<'a> = (&'a str, f32, &'a dyn Fn(f32) -> Pedals);

    #[test]
    fn in_a_small_room_the_camera_stays_inside_wherever_one_stands_and_looks() {
        use std::sync::Arc;

        use glam::{vec2, vec3};
        use studio_core::{HeightField, Network, Swell};
        use studio_town::Settled;

        use crate::land::{Land, Obstacle};
        use crate::{Controls, Play, STEP, Start};

        let land = Land {
            heights: Arc::new(HeightField::level(1024.0, 513)),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: None,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let mut play = Play::new(land, Start::Looking { eye: vec3(0.0, 1.7, 5.67), forward: vec3(0.0, -0.3, -1.0) });
        // Its walls are as thin as those of the smallest houses.
        let (wide, deep, thick) = (1.1, 1.6, 0.07);
        let wall = |x: f32, z: f32, half: Vec3| Obstacle::Stone { middle: vec3(x, 1.4, z), half, turn: Quat::IDENTITY };
        play.set_plants(Vec2::ZERO, &[
            wall(wide + thick, 0.0, vec3(thick, 1.4, 2.0)),
            wall(-wide - thick, 0.0, vec3(thick, 1.4, 2.0)),
            wall(0.0, deep + thick, vec3(1.5, 1.4, thick)),
            wall(0.0, -deep - thick, vec3(1.5, 1.4, thick)),
        ]);
        for _ in 0..200 {
            play.update(STEP, &Controls::default());
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        for (x, z) in [(0.0, 0.0), (0.8, 1.3), (-0.8, 1.3), (0.8, -0.4), (-0.8, -1.3)] {
            play.put_down(vec2(x, z), 0.0);
            // All around, a little faster than somebody turns who looks for something.
            for step in 0..260 {
                play.update(STEP, &Controls { look: vec2(0.03, if step % 80 < 40 { -0.02 } else { 0.02 }), ..Controls::default() });
                let eye = play.view().eye;
                assert!(eye.x.abs() < wide - 0.05 && eye.z.abs() < deep - 0.05, "from {x}, {z} it looks from {eye}, step {step}");
            }
        }
    }

    #[test]
    fn the_chase_camera_stays_calm_until_the_car_really_turns() {
        let make = makes().into_iter().next().expect("the car that stands in");
        let steers = |steer: f32| Pedals { throttle: 0.35, steer, ..Pedals::default() };
        let weaves = |by: f32| move |time: f32| steers(by * (std::f32::consts::TAU * 0.8 * time).cos());
        let lane = |time: f32| steers(if time < 0.45 { 0.25 } else if time < 0.9 { -0.25 } else { 0.0 });
        let corner = |by: f32, long: f32| move |time: f32| steers(if time < long { by } else { 0.0 });
        let stamps = |time: f32| Pedals { throttle: f32::from(time > 1.4), brake: f32::from(time < 0.8), ..Pedals::default() };

        let calm: [Drive; 5] = [
            ("small corrections", 50.0, &weaves(0.12)),
            ("weaving", 50.0, &weaves(0.3)),
            ("another lane", 50.0, &lane),
            ("another lane, fast", 90.0, &lane),
            ("braking hard", 60.0, &stamps),
        ];
        for (what, speed, pedals) in calm {
            let shot = film(&make, speed, 3.0, pedals);
            println!("{what}: {shot:.1?}");
            assert!(shot.moved < 1.5 && shot.nods < 0.8, "the camera follows {what}: {shot:.1?}");
        }
        let turns: [Drive; 3] =
            [("a corner", 32.0, &corner(0.35, 2.0)), ("a tight corner", 25.0, &corner(1.0, 1.4)), ("a wide bend", 70.0, &corner(0.1, 4.0))];
        for (what, speed, pedals) in turns {
            let shot = film(&make, speed, 7.0, pedals);
            println!("{what}: {shot:.1?}");
            // One sees how the car turns, and then the camera comes around, never faster.
            assert!((9.0..32.0).contains(&shot.apart) && shot.left.abs() < 2.0, "{what}: {shot:.1?}");
            assert!(shot.fastest < 1.15 * shot.whirled.max(12.0) && shot.jerk < 12.0, "{what}: {shot:.1?}");
        }
    }
}
