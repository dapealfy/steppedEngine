//! Boats. Water carries them at many places along both of their sides, so that they rise
//! and lean with the waves. Once fast, they lift their bow and plane, and they lean into
//! bends. They never break: whatever they run into only stops them.

use glam::{Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::prelude::*;
use studio_assets::cars::Role;

use super::{Car, Pedals};
use crate::door::ease;
use crate::kinds::{Hull, Kind};
use crate::land::Surroundings;
use crate::math::{approach, from_physics, from_pose, to_physics};
use crate::water::{self, Splasher};

const GRAVITY: f32 = 9.81;
/// How far the motors turn at most, in radians.
pub const HELM: f32 = 0.38;
/// Water carries the hull at so many places on each side, and each float at so many.
const ROWS: usize = 5;
const FLOATS: usize = 3;
pub const COLUMNS: usize = 2 * (ROWS + FLOATS);
/// How much of its bobbing the water swallows, as a part of what it takes to stop it
/// without any swing.
const DAMPS: f32 = 0.42;
/// How fast it slows down that drifts, in every second: ahead, to the side, and ahead
/// while somebody holds it or it lies at anchor.
const DRIFTS: [f32; 3] = [0.14, 2.1, 1.1];
/// The same ahead while nobody steers it but somebody stands on it: it runs out softly, and he keeps
/// his feet.
const RUNS_OUT: f32 = 0.36;
/// Backwards it pushes less, and stays slow, in metres a second.
const BACKWARDS: f32 = 0.42;
const TOP_BACKWARDS: f32 = 3.4;
/// Nobody holds on in a tighter bend than this, in metres a second squared.
const TIGHTEST: f32 = 10.5;
/// A wave that breaks pushes a boat as hard as a slope so steep at most, in metres for each metre.
const STEEPEST: f32 = 0.6;

/// A place where water carries a boat, on its lower side in its own frame: how much for
/// every metre that it is deeper, and how high it is there.
struct Column {
    at: Vec3,
    stiff: f32,
    high: f32,
}

/// All of them, first those of the hull from its stern to its bow.
fn columns(kind: &Kind, hull: &Hull) -> Vec<Column> {
    let (half, weight) = (kind.body, kind.mass * GRAVITY);
    let stiff = weight / hull.draft / (2 * ROWS) as f32;
    let mut all = Vec::with_capacity(COLUMNS);
    for row in 0..ROWS {
        let z = (row as f32 - 0.5 * (ROWS - 1) as f32) * 0.42 * half.z;
        all.extend([1.0, -1.0].map(|side| Column { at: vec3(0.64 * half.x * side, -half.y, z), stiff, high: 2.0 * half.y }));
    }
    if let Some((at, long)) = hull.float {
        // One of them below the water carries this much of all the weight.
        let high = 0.17;
        let stiff = 0.32 * weight / high / FLOATS as f32;
        for step in 0..FLOATS {
            let z = (step as f32 - 0.5 * (FLOATS - 1) as f32) * 0.8 * long;
            all.extend([1.0, -1.0].map(|side| Column { at: vec3(at.x * side, at.y, z), stiff, high }));
        }
    }
    all
}

/// What others bump into: its hull with a bow, and what stands on that.
pub fn shape_of(kind: &Kind) -> SharedShape {
    let half = kind.body;
    let outline = [(1.0, 0.45), (0.5, 0.9), (-0.4, 1.0), (-1.0, 0.95)];
    let points: Vec<Vector> = (outline.iter())
        .flat_map(|&(z, x)| {
            // Its keel is narrower than its rim, and comes up towards the bow.
            let keel = if z > 0.9 { 0.1 } else { -0.96 };
            [(x, 0.96), (0.35 * x, keel)].into_iter().flat_map(move |(x, y)| [(x, y, z), (-x, y, z)])
        })
        .map(|(x, y, z)| Vector::new(x * half.x, y * half.y, z * half.z))
        .collect();
    let block = SharedShape::cuboid(kind.cabin.x, kind.cabin.y, kind.cabin.z);
    let mut parts = vec![(Pose::from_translation(to_physics(kind.cabin_at)), block)];
    parts.extend(SharedShape::convex_hull(&points).map(|it| (Pose::IDENTITY, it)));
    SharedShape::compound(parts)
}

/// The floats at its sides, if it has some. They bump into rocks and the shore, but whoever
/// wades to the boat gets past them.
pub fn floats_of(kind: &Kind) -> Option<ColliderBuilder> {
    let (at, long) = kind.hull?.float?;
    let float = SharedShape::capsule_z(long - 0.09, 0.09);
    let beside = |side: f32| (Pose::from_translation(Vector::new(at.x * side, at.y + 0.09, at.z)), float.clone());
    let floats = ColliderBuilder::new(SharedShape::compound(vec![beside(1.0), beside(-1.0)]))
        .density(0.0)
        .friction(0.16)
        .user_data(crate::land::kind::LOOSE)
        .collision_groups(InteractionGroups::new(Group::GROUP_3, Group::ALL, InteractionTestMode::And));
    Some(floats)
}

impl Car {
    /// What whoever steers a boat does in a step of the physics.
    pub(super) fn steer_boat(&mut self, around: &Surroundings, pedals: Pedals, dt: f32) {
        self.fresh = false;
        let Some(body) = around.world.bodies.get(self.body) else { return };
        let (_, turn) = from_pose(body.position());
        self.speed = from_physics(body.linvel()).dot(turn * Vec3::Z);
        if pedals.throttle > 0.1 {
            self.reverse = false;
        } else if pedals.brake > 0.1 && self.speed < 0.6 {
            self.reverse = true;
        }
        self.braking = pedals.brake > 0.05;
        if pedals.smooth_steering {
            self.steering = pedals.steer;
        } else {
            let rate = if pedals.steer * self.steering < 0.0 || pedals.steer == 0.0 { 4.5 } else { 2.6 };
            self.steering = approach(self.steering, pedals.steer, rate * dt);
        }
    }

    /// What the water and its motors do to a boat in a step of the physics.
    pub(super) fn sail(&mut self, around: &mut Surroundings, pedals: Pedals, splasher: &mut Splasher, (time, dt): (f32, f32)) {
        let kind = self.kind;
        let Some(hull) = kind.hull else { return };
        let land = around.land.clone();
        let Some(body) = around.world.bodies.get_mut(self.body) else { return };
        let (place, turn) = from_pose(body.position());
        let (left, up, ahead) = (turn * Vec3::X, turn * Vec3::Y, turn * Vec3::Z);
        let velocity = from_physics(body.linvel());
        // At anchor it stays where it is.
        let current = if self.ridden { water::carries(&land, place, time) } else { Vec2::ZERO };
        let own = turn.inverse() * (velocity - vec3(current.x, 0.0, current.y));
        let fast = own.z.max(0.0);

        // Its weight rests on the water wherever that is higher than its lower side.
        let columns = columns(kind, hull);
        let (mut wet, mut bites, mut rolls, mut pitches) = (0.0, 0.0, 0.0, 0.0);
        let mut impulses = Vec::with_capacity(columns.len());
        for (index, it) in columns.iter().enumerate() {
            let at = place + turn * it.at;
            let Some(level) = water::surface(&land, at, time) else { continue };
            // It moves up and down with the waves, and not against them.
            let last = self.levels[index].replace(level);
            let rises = (level - last.unwrap_or(level)) / dt;
            let deep = level - at.y;
            if deep <= 0.0 {
                continue;
            }
            let falls = rises - from_physics(body.velocity_at_point(to_physics(at))).y;
            let mass = it.stiff * hull.draft / GRAVITY;
            let damped = 2.0 * DAMPS * (it.stiff * mass).sqrt() * falls;
            let push = (it.stiff * deep.min(it.high) + damped * (deep / 0.08).min(1.0)).max(0.0);
            // It acts in the middle of what is wet.
            impulses.push((Vec3::Y * push * dt, at + up * 0.5 * deep.min(it.high)));
            rolls += it.stiff * it.at.x * it.at.x;
            pitches += it.stiff * it.at.z * it.at.z;
            if index < 2 * ROWS {
                wet += 0.5 / ROWS as f32;
                bites += if index < 4 { 0.25 } else { 0.0 };
            }
            // Where it comes down hard, it throws water to its side.
            if index < 2 * ROWS && falls > 1.7 && deep < 0.55 * kind.body.y {
                let out = left * it.at.x.signum();
                for _ in 0..(1.3 * falls) as usize {
                    let along = ahead * splasher.between(-0.2, 0.2) * kind.body.z;
                    let from = Vec3 { y: level + 0.03, ..at + out * 0.45 * kind.body.x + along };
                    let speed = out * (falls * splasher.between(0.5, 1.3)) + Vec3::Y * (falls * splasher.between(0.3, 0.9)) + 0.5 * velocity.with_y(0.0);
                    let size = splasher.between(0.12, 0.34);
                    splasher.throw(from, speed, size, level);
                }
            }
        }
        for (impulse, at) in &impulses {
            body.apply_impulse_at_point(to_physics(*impulse), to_physics(*at), true);
        }
        if wet == 0.0 {
            return;
        }

        // The motors only push while the stern is in the water.
        let throttle = if self.reverse { 0.0 } else { pedals.throttle };
        let back = if pedals.brake > 0.05 && own.z > -TOP_BACKWARDS { BACKWARDS * pedals.brake } else { 0.0 };
        let pushes = (kind.power / fast.max(1.0)).min(kind.push) * throttle - kind.push * back;
        let top = kind.top;
        // At its top speed the water holds it back just as hard as they push.
        let strongest = (kind.power / top).min(kind.push);
        let holds = ((strongest - DRIFTS[0] * kind.mass * top) / (top * top)).max(0.0);
        let level = ahead.with_y(0.0).normalize_or(Vec3::Z);
        let aside = left.with_y(0.0).normalize_or(Vec3::X);
        let drifts = match (pedals.handbrake, self.ridden, self.carries_him) {
            (false, false, true) => RUNS_OUT,
            (false, true, _) => DRIFTS[0],
            _ => DRIFTS[2],
        };
        let gone = |rate: f32| rate * dt / (1.0 + rate * dt);
        let slows = gone(drifts + holds * own.z.abs() / kind.mass) * wet;
        let slips = gone(DRIFTS[1] + 0.12 * fast) * wet;
        let push = level * (pushes * bites * dt - own.z * slows * kind.mass) - aside * own.x * slips * kind.mass;
        body.apply_impulse(to_physics(push), true);
        // It slides down a wave that breaks.
        if self.ridden
            && let Some((spot, depth)) = water::breaks(&land, place)
        {
            let slope = spot.slope(vec2(place.x, place.z), depth, time).clamp_length_max(STEEPEST);
            body.apply_impulse(to_physics(vec3(-slope.x, 0.0, -slope.y) * (kind.mass * GRAVITY * wet * dt)), true);
        }

        // Fast ones ride up on their own bow wave.
        let quick = own.z / 5.0;
        let planing = ease(0.30, 0.75, fast / top) * wet;
        body.apply_impulse(to_physics(Vec3::Y * hull.planes * planing * kind.mass * GRAVITY * dt), true);

        // Motors that are turned push its stern aside, even at a standstill.
        let steers = -self.steering * hull.turns.min(TIGHTEST / fast.max(1.0));
        let flows = quick.clamp(-0.6, 1.0);
        let thrust = 0.45 * (pushes / kind.push) * bites;
        let bends = if flows.abs() > thrust.abs() { flows } else { thrust };
        let (spin, inertia) = (from_physics(body.angvel()), kind.inertia());
        let yaw = inertia.y * (steers * bends - spin.dot(up)) * (1.0 - (-3.2 * dt).exp()) * wet;
        // It leans into bends, and lifts its bow the more, the harder it speeds up. What
        // keeps it upright is less than the water alone: its weight sits above that.
        let bank = hull.banks * (-spin.y / hull.turns).clamp(-1.0, 1.0) * quick.clamp(0.0, 1.0);
        let topples = kind.mass * GRAVITY * (kind.body.y + kind.balance.y - 0.5 * hull.draft).max(0.0);
        let upright = (rolls - topples).max(0.2 * rolls);
        let hump = quick.max(0.0);
        let bow = hull.rises * (0.55 * hump * (1.0 - hump).exp() * (0.4 + 0.6 * throttle) + 0.45 * hump.min(1.0));
        // Waves tilt it, but its weight and its length keep it from swinging for long.
        let calm = 1.0 - (-1.4 * dt).exp();
        let swings = left * spin.dot(left) * inertia.x + ahead * spin.dot(ahead) * inertia.z;
        let torque = up * yaw + ahead * upright * bank * dt - left * pitches * bow * dt - swings * calm * wet;
        body.apply_torque_impulse(to_physics(torque), true);

        self.spray(around, splasher, (place, turn), (fast, throttle * bites), (time, dt));
    }

    /// Where its propellers are, in its own frame: at the lower back end of each motor.
    pub fn propellers(&self) -> Vec<Vec3> {
        let motors = self.damage.parts.iter().filter(|it| it.role == Role::Motor);
        motors.map(|it| vec3(it.axis.x, it.low.y, it.low.z)).collect()
    }

    /// Two sheets of water beside a fast bow, and what its propeller stirs up.
    fn spray(
        &mut self,
        around: &Surroundings,
        splasher: &mut Splasher,
        (place, turn): (Vec3, Quat),
        (fast, stirs): (f32, f32),
        (time, dt): (f32, f32),
    ) {
        let (kind, land) = (self.kind, &around.land);
        let half = kind.body;
        let velocity = turn * Vec3::Z * fast;
        let sheets = (24.0 * (fast - 2.2)).clamp(0.0, 330.0) * (half.x / 1.3).sqrt();
        let count = |rate: f32, splasher: &mut Splasher| (rate * dt + splasher.luck()) as usize;
        for side in [1.0, -1.0] {
            // A planing hull meets the water further back. Most of it flies there.
            let from = 0.66 - 0.50 * (fast / kind.top).min(1.0);
            let bow = place + turn * vec3(side * half.x * 0.88, 0.0, half.z * from);
            if let Some(level) = water::surface(land, bow, time) {
                splasher.spread(water::bow_wave(self.key, side, (bow, level), (velocity, turn * Vec3::X * side, fast), time + dt));
            }
            for _ in 0..count(sheets, splasher) {
                let along = from - (from + 0.98) * splasher.luck().powi(2);
                let at = place + turn * vec3(side * half.x * splasher.between(0.74, 0.98), 0.0, half.z * along);
                let Some(level) = water::surface(land, at, time) else { continue };
                let out = turn * Vec3::X * side;
                let (wide, high) = ((0.28 * fast).min(4.0), (0.24 * fast).min(3.6));
                let speed = velocity * splasher.between(0.40, 0.85)
                    + out * (wide * splasher.between(0.35, 1.0))
                    + Vec3::Y * (high * splasher.luck().powf(1.5)).max(0.3);
                let size = splasher.between(0.16, 0.40);
                splasher.tear(Vec3 { y: level + 0.03, ..at }, speed, size, level);
            }
        }
        let motors = self.propellers();
        for _ in 0..count(70.0 * stirs, splasher) {
            let Some(motor) = motors.get((splasher.luck() * motors.len() as f32) as usize) else { break };
            let at = place + turn * vec3(motor.x + splasher.between(-0.16, 0.16), 0.0, motor.z - splasher.between(0.0, 0.35));
            let Some(level) = water::surface(land, at, time) else { continue };
            let back = 0.45 * velocity - turn * Vec3::Z * splasher.between(0.2, 1.4);
            let speed = back + turn * Vec3::X * splasher.between(-0.6, 0.6) + Vec3::Y * splasher.between(0.4, 1.6);
            let size = splasher.between(0.10, 0.26);
            splasher.tear(Vec3 { y: level + 0.02, ..at }, speed, size, level);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::Mat4;
    use studio_core::{HeightField, Network, Swell, Wave};
    use studio_town::Settled;

    use super::super::tests::{Faults, boats};
    use super::*;
    use crate::land::Land;
    use crate::{Make, STEP};

    /// A sea of 1 km without waves, this deep.
    fn sea(deep: f32) -> Surroundings {
        let land = Land {
            heights: Arc::new(HeightField::level(1024.0, 513)),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: Some(deep),
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let mut around = Surroundings::new(Arc::new(land));
        for (x, z) in (-4..4).flat_map(|x| (-4..4).map(move |z| (x as f32, z as f32))) {
            around.ground_now(vec3(x * 128.0 + 64.0, 0.0, z * 128.0 + 64.0));
        }
        around.world.step();
        around
    }

    fn launched(around: &mut Surroundings, make: &Make) -> Car {
        let keel = around.land.sea.unwrap() - make.kind.hull.unwrap().draft;
        let mut boat = Car::new(around, make, vec3(0.0, keel, 200.0), 0.0, [200; 3]);
        boat.ridden = true;
        boat
    }

    fn sails(around: &mut Surroundings, boat: &mut Car, pedals: Pedals, seconds: f32) {
        let mut splasher = Splasher::default();
        for step in 0..(seconds / STEP) as usize {
            boat.drive(around, pedals, STEP);
            boat.swim(around, pedals, &mut splasher, (step as f32 * STEP, STEP));
            around.world.step();
            boat.settle(around);
        }
    }

    #[test]
    fn propellers_are_behind_the_boat_and_below_it() {
        for make in boats() {
            let (kind, mut around) = (make.kind, sea(6.0));
            let propellers = launched(&mut around, &make).propellers();
            assert!((1..=2).contains(&propellers.len()), "{} has {propellers:?}", kind.name);
            for it in &propellers {
                assert!(it.z < -0.6 * kind.body.z && it.y < 0.0, "{}: {it}", kind.name);
            }
            let middle = propellers.iter().map(|it| it.x).sum::<f32>() / propellers.len() as f32;
            // Only the canoe has its motor beside it, on its right.
            let beside = kind.hull.is_some_and(|it| it.float.is_some());
            assert!(if beside { middle < -0.4 } else { middle.abs() < 0.1 }, "{}: {middle}", kind.name);
        }
    }

    #[test]
    fn boats_float_level_and_as_deep_as_they_should() {
        let mut faults = Faults::default();
        for make in boats() {
            let (kind, mut around) = (make.kind, sea(6.0));
            let mut boat = launched(&mut around, &make);
            sails(&mut around, &mut boat, Pedals::default(), 8.0);
            let (place, turn) = boat.now;
            let draft = 6.0 - (place.y - kind.ride());
            let up = (turn * Vec3::Y).y;
            println!("{} floats {draft:.2} m deep at {place:.2}, up {up:.4}", kind.name);
            faults.unless((draft - kind.hull.unwrap().draft).abs() < 0.09, || format!("{} floats {draft} m deep", kind.name));
            faults.unless(up > 0.998, || format!("{} lies on its side: {up}", kind.name));
            faults.unless(place.with_y(0.0).distance(vec3(0.0, 0.0, 200.0)) < 0.5, || format!("{} drifts to {place}", kind.name));
        }
    }

    #[test]
    fn boats_get_fast_turn_into_the_bend_and_stay_upright() {
        let mut faults = Faults::default();
        for make in boats() {
            let (kind, mut around) = (make.kind, sea(6.0));
            let mut boat = launched(&mut around, &make);
            sails(&mut around, &mut boat, Pedals::default(), 3.0);
            sails(&mut around, &mut boat, Pedals { throttle: 1.0, ..Pedals::default() }, 14.0);
            let (fast, up) = (boat.speed, (boat.now.1 * Vec3::Y).y);
            let bow = (boat.now.1 * Vec3::Z).y.asin().to_degrees();
            faults.unless((0.85..1.1).contains(&(fast / kind.top)), || format!("{} gets {fast} m/s fast", kind.name));
            faults.unless(up > 0.98 && (-1.0..8.0).contains(&bow), || format!("{} has its bow up by {bow}°", kind.name));
            let before = boat.heading();
            sails(&mut around, &mut boat, Pedals { throttle: 1.0, steer: 1.0, ..Pedals::default() }, 3.0);
            let turned = crate::math::turn_between(before, boat.heading()).to_degrees();
            let leans = (boat.now.1 * Vec3::X).y.asin().to_degrees();
            println!("{}: {fast:.1} m/s, bow {bow:.1}°, turns by {turned:.0}° in 3 s and leans {leans:.1}°", kind.name);
            faults.unless(turned > 40.0, || format!("{} only turns by {turned}°", kind.name));
            // To the right, with its left side up.
            faults.unless((-0.5..24.0).contains(&leans), || format!("{} leans by {leans}°", kind.name));
            sails(&mut around, &mut boat, Pedals { brake: 1.0, ..Pedals::default() }, 14.0);
            faults.unless((-4.5..-1.5).contains(&boat.speed), || format!("{} goes backwards at {} m/s", kind.name, boat.speed));
        }
    }

    #[test]
    fn a_boat_that_runs_into_something_stops_and_stays_whole() {
        let mut faults = Faults::default();
        for make in boats() {
            let (kind, mut around) = (make.kind, sea(6.0));
            let mut boat = launched(&mut around, &make);
            let wall = ColliderBuilder::cuboid(20.0, 12.0, 1.0).position(crate::math::pose(vec3(0.0, 6.0, 140.0), Quat::IDENTITY));
            around.world.insert_collider(wall.collision_groups(crate::land::firm()), None);
            let mut splasher = Splasher::default();
            let throttle = Pedals { throttle: 1.0, ..Pedals::default() };
            for step in 0..(10.0 / STEP) as usize {
                boat.drive(&mut around, throttle, STEP);
                boat.swim(&mut around, throttle, &mut splasher, (step as f32 * STEP, STEP));
                let before = [crate::crash::Motion::of(&around, boat.body)];
                around.world.step();
                crate::crash::crash(&mut around, std::slice::from_mut(&mut boat), &before);
                boat.settle(&around);
            }
            let bow = boat.now.0.z - kind.body.z;
            println!("{} stops at {bow:.2} m, up {:.2}", kind.name, (boat.now.1 * Vec3::Y).y);
            faults.unless(bow > 140.0 && boat.speed < 1.0, || format!("{} is at {bow}, {} m/s fast", kind.name, boat.speed));
            faults.unless((boat.now.1 * Vec3::Y).y > 0.8, || format!("{} turned over", kind.name));
            faults.unless(boat.damage.dents.version == 0, || format!("{} has dents", kind.name));
            let whole = boat.parts().iter().enumerate().all(|(index, it)| {
                let part = &boat.damage.parts[index];
                let turns = !matches!(part.role, studio_assets::cars::Role::Motor | studio_assets::cars::Role::SteeringWheel);
                it.is_some_and(|it| !turns || it.moved == Mat4::IDENTITY)
            });
            faults.unless(whole, || format!("{} lost a part", kind.name));
        }
    }

    #[test]
    fn a_boat_rises_and_falls_with_the_waves() {
        let mut faults = Faults::default();
        for make in boats() {
            // From ahead, from the side, and from between the two, lying still and driving.
            for (way, throttle) in [(0.0, 0.0), (90.0, 0.0), (45.0, 0.0), (130.0, 1.0), (60.0, 1.0_f32)] {
                rides_waves(&make, (way, throttle), &mut faults);
            }
        }
    }

    fn rides_waves(make: &Make, (way, throttle): (f32, f32), faults: &mut Faults) {
        let mut around = sea(12.0);
        // One of 24 m, as steep as they are off a beach.
        let turns = std::f32::consts::TAU / 24.0;
        let to = Vec2::from_angle(way.to_radians()).rotate(Vec2::Y) * turns;
        let wave = Wave { turns: to, height: vec2(0.35, 0.0), speed: (GRAVITY * turns).sqrt(), depths: [0.0, 1.0] };
        let calm = &around.land;
        around.land = Arc::new(Land {
            heights: calm.heights.clone(),
            roads: calm.roads.clone(),
            settled: calm.settled.clone(),
            pools: Vec::new(),
            swell: Swell { waves: vec![wave], coasts: false },
            ..**calm
        });
        let mut boat = launched(&mut around, make);
        let mut splasher = Splasher::default();
        let pedals = Pedals { throttle, ..Pedals::default() };
        let (mut apart, mut tips, mut spread) = (0.0_f32, 0.0_f32, (f32::MAX, f32::MIN));
        for step in 0..(20.0 / STEP) as usize {
            let clock = (step as f32 * STEP, STEP);
            boat.drive(&mut around, pedals, STEP);
            boat.swim(&mut around, pedals, &mut splasher, clock);
            around.world.step();
            boat.settle(&around);
            if step > 200 {
                let place = boat.now.0;
                let level = water::surface(&around.land, place, clock.0).unwrap();
                spread = (spread.0.min(level), spread.1.max(level));
                apart = apart.max((place.y - make.kind.ride() + make.kind.hull.unwrap().draft - level).abs());
                tips = tips.max((boat.now.1 * Vec3::Y).y.acos().to_degrees());
            }
        }
        let (name, high, place) = (make.kind.name, spread.1 - spread.0, boat.now.0);
        println!("{name}, {:.0} m/s: waves of {high:.2} m from {way:.0}°, never further off than {apart:.2} m, tips by {tips:.1}°", boat.speed);
        // Fast ones jump off the crests.
        faults.unless(apart < if throttle > 0.0 { 2.0 } else { 0.45 } * high, || format!("{name} is {apart} m off in waves of {high} m from {way}°"));
        faults.unless(tips < 24.0, || format!("{name} tips by {tips}° in waves from {way}°"));
        faults.unless(throttle > 0.0 || vec2(place.x, place.z).distance(vec2(0.0, 200.0)) < 6.0, || format!("{name} drifts to {place}"));
    }
}
