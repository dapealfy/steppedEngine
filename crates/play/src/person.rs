//! Somebody on foot: a capsule moved by Rapier's character controller. It steps
//! up kerbs and stairs, walks up slopes that are not too steep and slides down
//! the others, runs, jumps, and is put back on the shore from deep water. Where it
//! goes says the body of somebody from the library, or the simple figure's legs.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::control::{CharacterAutostep, CharacterLength, KinematicCharacterController};
use rapier3d::prelude::*;

use crate::body::{ALOFT, Step};
use crate::land::{Land, Surroundings, kind};
use crate::math::{approach, from_physics, heading_of, to_physics, turn_between, way_of};

/// From the soles to the top of the head, in metres.
pub const HEIGHT: f32 = 1.75;
const RADIUS: f32 = 0.27;
/// Metres a second. Matches scripts/character/capture.py.
pub const WALK: f32 = 1.45;
pub const RUN: f32 = 4.8;
/// Upwards, so that the soles lift about half a metre.
pub const JUMP: f32 = 3.15;
/// Metres in two steps of the simple figure, walking and running.
const WALK_STRIDE: f32 = 1.6;
const RUN_STRIDE: f32 = 3.2;
const GRAVITY: f32 = 9.81;
/// The highest step taken without a jump.
const STEP_UP: f32 = 0.35;
/// Steeper than this, nobody walks up.
const STEEPEST: f32 = 45.0;
/// Water deeper than this puts the person back on the shore.
pub const DEEP: f32 = 1.1;
/// How much of their speed is left where it is that deep.
const WADING: f32 = 0.34;
/// How fast the simple figure speeds up and turns, on the ground and in the air, where
/// nobody can steer much.
const GRIP: f32 = 14.0;
const AIR_GRIP: f32 = 2.5;
const TURNING: f32 = 9.0;
/// How far the legs are through their swing in the middle of a leap, in radians.
const LEAP: f32 = 0.115 * TAU;

/// How much of a walk and of a run there is in going at a pace. Slower than a walk,
/// steps get shorter as well as fewer.
pub fn gait(pace: f32) -> (f32, f32) {
    let walks = if pace < 0.05 { 0.0 } else { (pace / WALK).sqrt().min(1.0) };
    let share = ((pace - 2.0) / 2.2).clamp(0.0, 1.0);
    (walks, share * share * (3.0 - 2.0 * share))
}

/// So much away from everything somebody keeps, and what is at most so close touches them.
const KEEPS: f32 = 0.02;
const TOUCHES: f32 = 0.03;
/// Closer than this to a car or a scooter they stand in it, and in a wall so deep.
const WITHIN: f32 = 0.005;
const DEEP_IN: f32 = 0.03;
/// So much slimmer they get between two things that touch them from both sides.
const SLIMMER: f32 = 0.045;
/// The ways around a corner that they try, in radians aside of the one that is blocked.
const ASIDE: [f32; 6] = [0.3, -0.3, 0.6, -0.6, 0.95, -0.95];
/// How fast they are pushed out of it, in metres a second, and after how many seconds they are
/// back where they were free if it is a wall.
const PUSHED: f32 = 0.7;
const HELD: f32 = 0.6;
/// What is further away than this is not where they come from.
const CLOSE_BY: f32 = 4.0;

/// What somebody bumps into and stands on. The limbs of those who have been knocked down
/// are only there for the ground and cars.
fn firm(_: ColliderHandle, it: &Collider) -> bool {
    it.user_data != kind::PEOPLE
}

fn solid() -> QueryFilter<'static> {
    QueryFilter::default().exclude_sensors().predicate(&firm)
}

pub struct Person {
    /// Where the soles are, and which way the person faces, as a heading.
    pub feet: Vec3,
    pub facing: f32,
    /// Where they were at the step before, for drawing in between.
    pub before: (Vec3, f32),
    pub velocity: Vec3,
    pub grounded: bool,
    /// How far the legs are through their swing, in radians, and how fast the
    /// person goes over the ground.
    pub stride: f32,
    pub pace: f32,
    /// For how many seconds the feet have been off the ground. A jump counts at once.
    pub aloft: f32,
    /// How far below the soles the ground is while they are off it, and how fast they
    /// last came down on it.
    pub above: f32,
    pub hit: f32,
    /// The last place on dry ground, and how long the fall has lasted.
    safe: Vec3,
    falling: f32,
    /// Cars and scooters that they stand in, because these have rolled there or they were put
    /// there: they don't hold anybody.
    within: Vec<ColliderHandle>,
    /// They squeeze through between two things.
    squeezes: bool,
    /// The last place where they stood in nothing, and for how long they have stood in a wall.
    free: Vec3,
    held: f32,
    controller: KinematicCharacterController,
    shape: SharedShape,
}

impl Person {
    pub fn new(feet: Vec3, facing: f32) -> Self {
        let controller = KinematicCharacterController {
            up: Vector::Y,
            offset: CharacterLength::Absolute(KEEPS),
            slide: true,
            autostep: Some(CharacterAutostep {
                max_height: CharacterLength::Absolute(STEP_UP),
                min_width: CharacterLength::Absolute(0.15),
                include_dynamic_bodies: false,
            }),
            max_slope_climb_angle: STEEPEST.to_radians(),
            min_slope_slide_angle: (STEEPEST + 2.0).to_radians(),
            snap_to_ground: Some(CharacterLength::Absolute(0.3)),
            normal_nudge_factor: 1.0e-4,
        };
        Self {
            feet,
            facing,
            before: (feet, facing),
            velocity: Vec3::ZERO,
            grounded: false,
            stride: 0.0,
            pace: 0.0,
            aloft: 0.0,
            above: 0.0,
            hit: 0.0,
            safe: feet,
            falling: 0.0,
            within: Vec::new(),
            squeezes: false,
            free: feet,
            held: 0.0,
            controller,
            shape: SharedShape::capsule_y(0.5 * HEIGHT - RADIUS, RADIUS),
        }
    }

    /// Stands somewhere else, as after leaving a car.
    pub fn put(&mut self, feet: Vec3, facing: f32) {
        self.feet = feet;
        self.facing = facing;
        self.before = (feet, facing);
        self.velocity = Vec3::ZERO;
        self.falling = 0.0;
    }

    /// Turns them on the spot, at once.
    pub fn face(&mut self, heading: f32) {
        (self.facing, self.before.1) = (heading, heading);
    }

    /// Something takes them along: their feet are here now. Whoever falls after that comes back
    /// to this place, and not to where they got on.
    pub fn carry(&mut self, feet: Vec3, facing: f32, velocity: Vec3) {
        self.before = (self.feet, self.facing);
        (self.feet, self.facing, self.velocity) = (feet, facing, velocity);
        (self.grounded, self.pace) = (true, 0.0);
        self.safe = feet;
    }

    /// Finds out what they stand in, before each step. Without that nobody would come out again:
    /// a shape that touches another one on two sides can't be moved at all. Returns how that
    /// pushes them out, in metres a second.
    pub fn gets_free(&mut self, around: &Surroundings, dt: f32) -> Vec2 {
        self.within.clear();
        let shape = Capsule::new_y(0.5 * HEIGHT - RADIUS, RADIUS + TOUCHES);
        let place = Pose::from_translation(to_physics(self.feet + Vec3::Y * 0.5 * HEIGHT));
        let queries = around.world.query_pipeline_with_filter(solid());
        let (mut push, mut walls) = (Vec2::ZERO, false);
        // Which way everything is that touches them from the side.
        let mut sides: Vec<Vec2> = Vec::new();
        for (handle, it) in queries.intersect_shape(place, &shape) {
            let Ok(Some(touch)) = rapier3d::parry::query::contact(&place, &shape, it.position(), it.shape(), 0.0) else { continue };
            let (far, normal) = (touch.dist + TOUCHES, from_physics(touch.normal1));
            let side = vec2(normal.x, normal.z);
            if side.length() > 0.7 {
                sides.push(side.normalize());
            }
            let moves = it.parent().and_then(|it| around.world.bodies.get(it)).is_some_and(|it| it.is_dynamic());
            if !moves {
                walls |= far < -DEEP_IN;
            } else if far < WITHIN {
                self.within.push(handle);
                let middle = from_physics(it.position().translation);
                let away = vec2(self.feet.x - middle.x, self.feet.z - middle.z);
                push += if side.length() > 0.1 { -side.normalize() } else { away.normalize_or_zero() };
            }
        }
        self.squeezes = sides.iter().enumerate().any(|(index, a)| sides[..index].iter().any(|b| a.dot(*b) < 0.0));
        if !walls {
            self.held = 0.0;
            if self.within.is_empty() && self.grounded {
                self.free = self.feet;
            }
        } else {
            self.held += dt;
            if self.held > HELD {
                self.held = 0.0;
                if let Some(out) = self.way_out(around) {
                    self.put(out, self.facing);
                }
            }
        }
        push.clamp_length_max(1.0) * PUSHED
    }

    /// Where they stand in nothing, close by: the last such place, unless something has taken them
    /// along since then, and otherwise the closest one around them.
    fn way_out(&self, around: &Surroundings) -> Option<Vec3> {
        if (0.05..CLOSE_BY).contains(&self.free.distance(self.feet)) {
            return Some(self.free);
        }
        let shape = Capsule::new_y(0.5 * HEIGHT - RADIUS, RADIUS);
        let queries = around.world.query_pipeline_with_filter(solid());
        let ways = [0.2, 0.4, 0.7, 1.1, 1.6].into_iter().flat_map(|away| (0..8).map(move |it| (away, 0.125 * TAU * it as f32)));
        ways.map(|(away, aside)| self.feet + way_of(self.facing + aside) * away).find_map(|at| {
            let ray = Ray::new(to_physics(at + Vec3::Y * 0.5), Vector::new(0.0, -1.0, 0.0));
            let (_, down) = around.world.cast_ray(&ray, 1.0, true, solid())?;
            let feet = at + Vec3::Y * (0.5 - down + 0.03);
            let place = Pose::from_translation(to_physics(feet + Vec3::Y * 0.5 * HEIGHT));
            queries.intersect_shape(place, &shape).next().is_none().then_some(feet)
        })
    }

    /// How much of their pace is left to them in the water, which holds the legs back.
    pub fn wades(&self, land: &Land) -> f32 {
        let depth = land.water_around(self.feet).map_or(0.0, |level| level - self.feet.y);
        1.0 - (1.0 - WADING) * (depth / DEEP).clamp(0.0, 1.0)
    }

    /// One step of the physics for the simple figure. `wish` is the way to go, as east
    /// and south, as long as the speed wanted.
    pub fn step(&mut self, around: &Surroundings, wish: Vec2, jump: bool, dt: f32) {
        self.before = (self.feet, self.facing);
        let wish = wish * self.wades(&around.land);
        self.speed_up(wish, if self.grounded { GRIP } else { AIR_GRIP }, dt);
        let over_ground = self.travel(around, jump, dt);

        self.pace = approach(self.pace, over_ground.min(RUN * 1.2), 20.0 * dt);
        let (walks, runs) = gait(self.pace);
        let metres = (WALK_STRIDE * walks + (RUN_STRIDE - WALK_STRIDE) * runs).max(0.4);
        let mut swung = self.pace * dt / metres * TAU;
        if self.aloft > ALOFT {
            // In the air the legs wait where they are widest apart, until one can land.
            let wide = (LEAP - self.stride).rem_euclid(PI);
            swung = swung.min(wide);
        }
        self.stride = (self.stride + swung).rem_euclid(TAU * 64.0);
        if wish.length() > 0.2 {
            let toward = heading_of(Vec3::new(wish.x, 0.0, wish.y));
            let turn = turn_between(self.facing, toward);
            self.facing = (self.facing + turn.clamp(-TURNING * dt, TURNING * dt)).rem_euclid(TAU);
        }

        self.keep_safe(&around.land, dt);
    }

    /// One step of the physics for somebody whose body says how they move. Others in the
    /// street push them as well, by `push` metres a second.
    pub fn go(&mut self, around: &Surroundings, step: Step, push: Vec2, dt: f32) {
        self.before = (self.feet, self.facing);
        if self.grounded {
            let way = step.way + push;
            (self.velocity.x, self.velocity.z) = (way.x, way.y);
        } else {
            self.speed_up(step.way, AIR_GRIP, dt);
        }
        let over_ground = self.travel(around, step.leaps, dt);
        self.pace = approach(self.pace, over_ground, 20.0 * dt);
        self.facing = (self.facing + step.turn * dt).rem_euclid(TAU);
        self.keep_safe(&around.land, dt);
        self.above = if self.grounded { 0.0 } else { self.room_below(around) };
    }

    /// What is left of a way to go when nothing may stand in it: along a wall, or none.
    pub fn free_way(&self, around: &Surroundings, wish: Vec2) -> Vec2 {
        const REACH: f32 = 0.35;
        let speed = wish.length();
        if speed < 0.1 {
            return wish;
        }
        // From above the highest step up to the head.
        let radius = RADIUS - 0.03;
        let (low, high) = (STEP_UP + 0.08, HEIGHT - 0.05);
        let body = Capsule::new_y(0.5 * (high - low) - radius, radius);
        let place = Pose::from_translation(to_physics(self.feet + Vec3::Y * 0.5 * (low + high)));
        let passes = |it: ColliderHandle, other: &Collider| firm(it, other) && !self.within.contains(&it);
        let queries = around.world.query_pipeline_with_filter(QueryFilter::default().exclude_sensors().predicate(&passes));
        let blocked = |way: Vec2| {
            let options = ShapeCastOptions { max_time_of_impact: REACH, stop_at_penetration: false, ..Default::default() };
            let (_, hit) = queries.cast_shape(&place, to_physics(vec3(way.x, 0.0, way.y)), &body, options)?;
            let wall = from_physics(hit.normal1);
            Some(vec2(wall.x, wall.z).normalize_or_zero())
        };
        let way = wish / speed;
        let Some(wall) = blocked(way) else { return wish };
        let along = way - wall * way.dot(wall).min(0.0);
        // Straight against it nobody goes on.
        if along.length() < 0.45 {
            return Vec2::ZERO;
        }
        if blocked(along.normalize()).is_none_or(|it| it.dot(along) > -0.1) {
            return along.normalize() * speed;
        }
        // Out of a corner there may be another way.
        let around_it = ASIDE.iter().map(|it| Vec2::from_angle(*it).rotate(way));
        around_it.into_iter().find(|it| blocked(*it).is_none()).map_or(Vec2::ZERO, |it| 0.8 * speed * it)
    }

    /// How far below the soles there is something to land on.
    fn room_below(&self, around: &Surroundings) -> f32 {
        let ray = Ray::new(to_physics(self.feet + Vec3::Y * 0.3), Vector::new(0.0, -1.0, 0.0));
        let below = around.world.cast_ray(&ray, 40.0, true, solid());
        below.map_or(40.0, |(_, away)| away - 0.3)
    }

    fn speed_up(&mut self, wish: Vec2, grip: f32, dt: f32) {
        let level = vec2(self.velocity.x, self.velocity.z);
        let level = level + (wish - level).clamp_length_max(grip * dt);
        (self.velocity.x, self.velocity.z) = (level.x, level.y);
    }

    /// Moves the capsule as far as it gets, and says how fast it went over the ground.
    fn travel(&mut self, around: &Surroundings, jump: bool, dt: f32) -> f32 {
        if self.grounded && jump {
            self.velocity.y = JUMP;
            self.grounded = false;
            self.aloft = 1.0;
        }
        if self.grounded {
            self.velocity.y = self.velocity.y.max(0.0);
        } else {
            self.velocity.y -= GRAVITY * dt;
        }

        let middle = self.feet + Vec3::Y * 0.5 * HEIGHT;
        let place = Pose::from_translation(to_physics(middle));
        let within = std::mem::take(&mut self.within);
        let passes = |it: ColliderHandle, other: &Collider| firm(it, other) && !within.contains(&it);
        let queries = around.world.query_pipeline_with_filter(QueryFilter::default().exclude_sensors().predicate(&passes));
        let wanted = self.velocity * dt;
        let slim = Capsule::new_y(0.5 * HEIGHT - RADIUS + SLIMMER, RADIUS - SLIMMER);
        let result = self.controller.move_shape(
            dt,
            &queries,
            if self.squeezes { &slim } else { &*self.shape },
            &place,
            to_physics(wanted),
            |_| {},
        );
        let moved = from_physics(result.translation);
        self.feet += moved;
        // Blocked from above.
        if self.velocity.y > 0.0 && moved.y < 0.5 * wanted.y {
            self.velocity.y = 0.0;
        }
        // Whoever has just jumped is still close to the ground.
        self.grounded = result.grounded && self.velocity.y <= 0.0;
        if self.grounded && self.velocity.y < 0.0 {
            self.hit = -self.velocity.y;
            self.velocity.y = 0.0;
        }
        self.aloft = if self.grounded { 0.0 } else { self.aloft + dt };
        vec2(moved.x, moved.z).length() / dt
    }

    /// Out of deep water, and back from a fall through the world.
    fn keep_safe(&mut self, land: &Land, dt: f32) {
        let depth = land.water_around(self.feet).map_or(0.0, |level| level - self.feet.y);
        if depth > DEEP {
            let safe = self.safe;
            self.put(safe, self.facing);
            return;
        }
        self.falling = if self.velocity.y < -1.0 { self.falling + dt } else { 0.0 };
        if self.falling > 4.0 {
            let safe = self.safe;
            self.put(safe, self.facing);
            return;
        }
        if self.grounded && depth < 0.2 {
            self.safe = self.feet;
        }
    }

    /// Where the person is drawn, between the last two steps.
    pub fn shown(&self, share: f32) -> (Vec3, f32) {
        let (feet, facing) = self.before;
        let turn = turn_between(facing, self.facing);
        (feet.lerp(self.feet, share), facing + turn * share)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walking_turns_into_running_with_the_pace() {
        assert_eq!(gait(0.0), (0.0, 0.0));
        assert_eq!(gait(WALK), (1.0, 0.0));
        assert_eq!(gait(RUN), (1.0, 1.0));
        let mut before = (0.0, 0.0);
        for step in 0..60 {
            let now = gait(step as f32 * 0.1);
            assert!(now.0 >= before.0 && now.1 >= before.1, "{now:?} after {before:?}");
            before = now;
        }
    }
}
