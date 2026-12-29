//! Somebody on foot: a capsule moved by Rapier's character controller. It steps
//! up kerbs and stairs, walks up slopes that are not too steep and slides down
//! the others, runs, jumps, wades, and swims where the water is deep. Where it
//! goes says the body of somebody from the library, or the simple figure's legs.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::control::{CharacterAutostep, CharacterLength, KinematicCharacterController};
use rapier3d::prelude::*;

use crate::body::{ALOFT, Carried, Step};
use crate::land::{Land, Surroundings, stops_people};
use crate::math::{approach, from_physics, heading_of, smoothing, to_physics, turn_between, way_of};

/// From the soles to the top of the head, in metres.
pub const HEIGHT: f32 = 1.75;
const RADIUS: f32 = 0.27;
/// Metres a second. Matches scripts/character/capture.py.
pub const WALK: f32 = 1.55;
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
/// Ground steeper than the first number, in metres up or down for each metre on, makes their steps
/// shorter, by so much for each metre more. A third of their pace is gone at 60 cm a metre, and nothing
/// on streets and paths.
const TOILS: (f32, f32) = (0.2, 0.83);
/// Ground that goes up or down by so many metres more than it did in the step before is a kerb or a
/// stair, and otherwise a slope.
const KERB: f32 = 0.012;
/// Water deeper than this is too deep to wade through.
pub const DEEP: f32 = 1.1;
/// How much of their speed is left where it is that deep.
const WADING: f32 = 0.34;
/// Water that reaches so far up somebody carries them, in metres from their soles: they swim.
/// Once something below their feet has lifted them out of it as far as the second number, they
/// stand again.
const SWIMS: (f32, f32) = (1.28, 1.12);
/// So far below its surface the soles of somebody are whom it carries: their chin lies on it.
pub const FLOATS: f32 = 1.42;
/// How it brings them there: so many metres a second faster each second for every metre that
/// they are off, and it takes so much of their speed up or down each second, and so much more
/// for every metre a second of it. Whoever falls in goes under, and comes up again.
const BUOYS: (f32, f32, f32) = (14.0, 5.0, 1.4);
/// Metres a second of a calm stroke and of a fast one, how fast somebody gets there, in metres
/// a second each second, and how fast they turn in the water, in radians a second.
pub const STROKES: (f32, f32) = (0.95, 1.85);
const WATER_GRIP: f32 = 2.6;
const WATER_TURNS: f32 = 2.4;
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
/// Whoever has fallen for so many seconds and is that far below the ground, in metres, has fallen through it. After the third
/// number nothing is going to stop them any more, wherever they are.
const LOST: (f32, f32, f32) = (4.0, 2.0, 15.0);

/// What somebody bumps into and stands on.
fn solid() -> QueryFilter<'static> {
    QueryFilter::default().exclude_sensors().predicate(&stops_people)
}

/// What somebody stands on that moves: how high its top is below or above a place, and what is left
/// there of a way over it for whoever gets over so much.
pub struct Footing<'a> {
    pub high: &'a dyn Fn(Vec3) -> Option<f32>,
    pub free: &'a dyn Fn(Vec3, Vec2, f32) -> Vec2,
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
    /// How far a slope has taken them up in the last step, and how steep the ground is that they go on, in
    /// metres up or down for each metre on.
    pub rises: f32,
    steep: f32,
    /// For how many seconds the feet have been off the ground. A jump counts at once.
    pub aloft: f32,
    /// How far below the soles the ground is while they are off it, and how fast they
    /// last came down on it.
    pub above: f32,
    pub hit: f32,
    /// The water carries them: they swim, and stand on nothing.
    pub swims: bool,
    /// They stand on a boat or on a car: whatever water there is, is below that.
    pub dry: bool,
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
            rises: 0.0,
            steep: 0.0,
            aloft: 0.0,
            above: 0.0,
            hit: 0.0,
            swims: false,
            dry: false,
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
        (self.rises, self.steep) = (0.0, 0.0);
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

    /// Whether there is room for somebody to stand there, on that body or on something else. Without
    /// it they would be stuck, and be brought back to where they were free.
    pub fn fits(around: &Surroundings, feet: Vec3, on: Option<RigidBodyHandle>) -> bool {
        let shape = Capsule::new_y(0.5 * HEIGHT - RADIUS, RADIUS);
        let place = Pose::from_translation(to_physics(feet + Vec3::Y * 0.5 * HEIGHT));
        let filter = on.map_or(solid(), |it| solid().exclude_rigid_body(it));
        let queries = around.world.query_pipeline_with_filter(filter);
        queries.intersect_shape(place, &shape).all(|(_, it)| {
            let touch = rapier3d::parry::query::contact(&place, &shape, it.position(), it.shape(), 0.0);
            touch.is_ok_and(|it| it.is_none_or(|it| it.dist > -0.3 * DEEP_IN))
        })
    }

    /// How high their soles are once they come to rest there, a little above or below that place.
    pub fn settles(around: &Surroundings, feet: Vec3) -> f32 {
        const UP: f32 = 0.12;
        let slim = Capsule::new_y(0.5 * HEIGHT - RADIUS + DEEP_IN, RADIUS - DEEP_IN);
        let place = Pose::from_translation(to_physics(feet + Vec3::Y * (0.5 * HEIGHT + UP)));
        let options = ShapeCastOptions { max_time_of_impact: 2.0 * UP, stop_at_penetration: false, ..Default::default() };
        let hit = around.world.query_pipeline_with_filter(solid()).cast_shape(&place, Vector::new(0.0, -1.0, 0.0), &slim, options);
        feet.y + hit.map_or(0.0, |(_, it)| UP - it.time_of_impact)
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
        1.0 - (1.0 - WADING) * (self.wet(land) / DEEP).clamp(0.0, 1.0)
    }

    /// How long their steps still are on ground as steep as here, of those on a street.
    pub fn toils(&self) -> f32 {
        1.0 - TOILS.1 * (self.steep - TOILS.0).clamp(0.0, 0.8)
    }

    /// Notices how steep the ground was in the last step.
    fn feels_the_slope(&mut self, dt: f32) {
        let gone = self.feet - self.before.0;
        self.rises = if self.grounded { gone.y.clamp(self.rises - KERB, self.rises + KERB) } else { 0.0 };
        let on = vec2(gone.x, gone.z).length();
        if on > 0.3 * dt {
            self.steep += ((self.rises / on).abs() - self.steep) * smoothing(dt, 0.2);
        }
    }

    /// How far up their body still water reaches, in metres from their soles.
    pub fn wet(&self, land: &Land) -> f32 {
        if self.dry {
            return 0.0;
        }
        land.water_around(self.feet).map_or(0.0, |level| (level - self.feet.y).max(0.0))
    }

    /// Whether the water carries them from now on. It does once it reaches their shoulders,
    /// until a beach, a ramp or steps have lifted them out of it up to their chest. A wave that breaks
    /// raises it by so many metres right now.
    pub fn bathes(&mut self, land: &Land, wave: f32) -> bool {
        let wet = self.wet(land);
        self.swims = wet > 0.0 && wet + wave > if self.swims { SWIMS.1 } else { SWIMS.0 };
        self.swims
    }

    /// One step of the physics for somebody whom the water carries. `wish` is the way to go,
    /// east and south, as long as the speed wanted on land; `level` is where its surface is
    /// right now, with its waves, and `flow` how fast the water itself goes.
    pub fn swim(&mut self, around: &Surroundings, wish: Vec2, (level, flow): (f32, Vec2), dt: f32) {
        self.before = (self.feet, self.facing);
        let stroke = if wish.length() > 0.5 * (WALK + RUN) { STROKES.1 } else { STROKES.0 };
        let wanted = wish.normalize_or_zero() * stroke * (wish.length() / WALK).min(1.0);
        self.speed_up(wanted + flow, WATER_GRIP, dt);
        let (off, speed) = (level - FLOATS - self.feet.y, self.velocity.y);
        // Behind a wave the water falls away faster than anybody falls.
        self.velocity.y += (BUOYS.0 * off - (BUOYS.1 + BUOYS.2 * speed.abs()) * speed).max(-GRAVITY) * dt;
        let over_ground = self.shift(around, false, dt);
        self.pace = approach(self.pace, (vec2(self.velocity.x, self.velocity.z) - flow).length().min(over_ground + flow.length()), 20.0 * dt);
        // Nobody falls who is carried.
        self.aloft = 0.0;
        if wanted.length() > 0.2 {
            let toward = heading_of(Vec3::new(wanted.x, 0.0, wanted.y));
            let turn = turn_between(self.facing, toward);
            self.facing = (self.facing + turn.clamp(-WATER_TURNS * dt, WATER_TURNS * dt)).rem_euclid(TAU);
        }
        self.keep_safe(&around.land, dt);
    }

    /// One step of the physics for the simple figure. `wish` is the way to go, as east
    /// and south, as long as the speed wanted.
    pub fn step(&mut self, around: &Surroundings, wish: Vec2, jump: bool, dt: f32) {
        self.before = (self.feet, self.facing);
        let wish = wish * self.wades(&around.land) * self.toils();
        self.speed_up(wish, if self.grounded { GRIP } else { AIR_GRIP }, dt);
        let over_ground = self.travel(around, jump, dt);
        self.feels_the_slope(dt);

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
        self.feels_the_slope(dt);
        self.pace = approach(self.pace, over_ground, 20.0 * dt);
        self.facing = (self.facing + step.turn * dt).rem_euclid(TAU);
        self.keep_safe(&around.land, dt);
        self.above = if self.grounded { 0.0 } else { self.room_below(around) };
    }

    /// They are above these, or in what is only a blunt shape for the physics: nothing of it stops
    /// them in the next step.
    pub fn stands_in(&mut self, those: &[ColliderHandle]) {
        self.within.clear();
        self.within.extend(those);
        self.squeezes = false;
    }

    /// How much higher than their soles something may be that they step onto.
    pub fn gets_over(&self) -> f32 {
        if self.grounded { STEP_UP } else { 0.10 }
    }

    /// One step on a car or a boat, whose top `footing` knows, for somebody who [`stands_in`](Self::stands_in)
    /// its shapes. How fast they go is counted from that. Returns whether they are still on it.
    pub fn go_aboard(&mut self, around: &Surroundings, step: Step, footing: &Footing, dt: f32) -> bool {
        self.before = (self.feet, self.facing);
        if self.grounded {
            (self.velocity.x, self.velocity.z) = (step.way.x, step.way.y);
        } else {
            self.speed_up(step.way, AIR_GRIP, dt);
        }
        let stood = self.grounded && !step.leaps;
        if self.grounded && step.leaps {
            (self.velocity.y, self.aloft) = (JUMP, 1.0);
        } else if !self.grounded {
            self.velocity.y -= GRAVITY * dt;
        } else {
            self.velocity.y = 0.0;
        }
        let most = self.gets_over();
        let free = (footing.free)(self.feet, vec2(self.velocity.x, self.velocity.z) * dt, most) / dt;
        (self.velocity.x, self.velocity.z) = (free.x, free.y);
        // Whatever is not part of it stops them as always.
        self.grounded = false;
        let (falls, aloft) = (self.velocity.y, self.aloft);
        let over_ground = self.shift(around, false, dt);
        let ashore = self.grounded;
        let high = (footing.high)(self.feet);
        let lands = high.is_some_and(|it| falls <= 0.0 && self.feet.y - it < if stood { STEP_UP } else { 0.005 });
        if let Some(high) = high.filter(|_| lands) {
            if !stood {
                self.hit = -falls;
            }
            self.feet.y = high;
            (self.velocity.y, self.grounded, self.aloft) = (0.0, true, 0.0);
        } else {
            (self.grounded, self.aloft) = (ashore, if ashore { 0.0 } else { aloft + dt });
        }
        self.feels_the_slope(dt);
        self.pace = approach(self.pace, over_ground, 20.0 * dt);
        self.facing = (self.facing + step.turn * dt).rem_euclid(TAU);
        self.above = high.filter(|_| !self.grounded).map_or(if self.grounded { 0.0 } else { self.room_below(around) }, |it| (self.feet.y - it).max(0.0));
        self.falling = 0.0;
        lands || high.is_some() && !ashore
    }

    /// What they stand on has taken them along.
    pub fn goes_with(&mut self, by: &Carried) {
        self.feet = by.place(self.feet);
        self.facing = (self.facing - by.turned).rem_euclid(TAU);
        self.velocity = by.way(self.velocity);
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
        let passes = |it: ColliderHandle, other: &Collider| stops_people(it, other) && !self.within.contains(&it);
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
        self.shift(around, true, dt)
    }

    /// Moves the capsule as fast as it goes now, as far as it gets, and says how fast it went
    /// over the ground. Whoever `stands` is held down on the ground that goes down below them.
    fn shift(&mut self, around: &Surroundings, stands: bool, dt: f32) -> f32 {
        let middle = self.feet + Vec3::Y * 0.5 * HEIGHT;
        let place = Pose::from_translation(to_physics(middle));
        let within = std::mem::take(&mut self.within);
        let passes = |it: ColliderHandle, other: &Collider| stops_people(it, other) && !within.contains(&it);
        let queries = around.world.query_pipeline_with_filter(QueryFilter::default().exclude_sensors().predicate(&passes));
        // The physics leads whoever goes uphill up along the slope, and that would cost them some of
        // their way.
        let uphill = if self.grounded && self.rises > 0.0 { self.steep } else { 0.0 };
        let wanted = self.velocity * vec3(1.0 + uphill * uphill, 1.0, 1.0 + uphill * uphill) * dt;
        let slim = Capsule::new_y(0.5 * HEIGHT - RADIUS + SLIMMER, RADIUS - SLIMMER);
        let controller = KinematicCharacterController { snap_to_ground: self.controller.snap_to_ground.filter(|_| stands), ..self.controller };
        let result = controller.move_shape(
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

    /// Back from a fall through the world.
    fn keep_safe(&mut self, land: &Land, dt: f32) {
        let depth = self.wet(land);
        self.falling = if self.velocity.y < -1.0 && !self.swims { self.falling + dt } else { 0.0 };
        // Off a high cliff one falls for as long as that and more.
        let below = || self.feet.y < land.ground(vec2(self.feet.x, self.feet.z)) - LOST.1;
        if self.falling > LOST.0 && (below() || self.falling > LOST.2) {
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
