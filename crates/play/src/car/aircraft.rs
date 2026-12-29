//! A helicopter. Its rotor carries it along its own up, so it goes where it leans, as a real one
//! does. But the player only says where he wants to go and whether up or down: it leans by itself
//! as far as that takes, comes to a stop once no key is pressed, and then stays there in the air.
//!
//! Its rotor takes some seconds to turn fast enough to carry it, and runs down once nobody holds its
//! stick any more. The blades break against walls, though not at the first touch, and without them
//! it falls. With a dead engine it sinks, but no faster than one survives.

use glam::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::prelude::*;
use studio_assets::cars::{NOTHING, Part, PartPose, Role};

use super::{Car, Pedals};
use crate::damage::{Hold, News};
use crate::door::ease;
use crate::kinds::Kind;
use crate::land::{Surroundings, kind};
use crate::math::{approach, from_physics, from_pose, smoothing, to_physics};
use crate::water::{self, Splasher, Spray, Stuff};

const GRAVITY: f32 = 9.81;
/// Turns of its rotor a second, and how many times faster the one at its tail turns.
pub const ROTOR: f32 = 6.4;
pub const TAIL: f32 = 5.3;
/// Seconds until its rotor is as fast as it gets, and until it stands still again.
const SPINS_UP: f32 = 4.4;
const RUNS_DOWN: f32 = 11.0;
/// Between these shares of its full speed it begins to carry the helicopter.
const CARRIES: [f32; 2] = [0.74, 0.97];
/// Between these ones its blades blur into a disc.
const BLURS: [f32; 2] = [0.26, 0.60];
/// How fast it climbs and sinks at most, in metres a second. Above the ground it sinks slower and
/// slower: this fast right before its skids touch, and so much faster for every metre.
const CLIMBS: f32 = 9.5;
const SINKS: f32 = 9.0;
const TOUCHES: (f32, f32) = (1.3, 0.62);
/// How fast it goes backwards, in metres a second.
const BACKWARDS: f32 = 12.0;
/// How hard it speeds up, how hard it stops by itself, and how hard if somebody wants that, all in
/// metres a second squared. And how hard at most it is pushed into a bend.
const SPEEDS_UP: f32 = 5.8;
const STOPS: [f32; 2] = [5.8, 8.6];
const BENDS: f32 = 10.5;
/// How hard the air holds it back at full speed, in the same.
const DRAG: f32 = 1.5;
/// How fast it turns on the spot at most, in radians a second.
const TURNS: f32 = 1.05;
/// How fast it leans over at most, in radians a second, and how firmly it goes there, in every second.
const LEANS: (f32, f32) = (1.35, 3.6);
/// It never leans further than this, in radians.
const FURTHEST: f32 = 0.86;
/// The most that its rotor can carry, compared to its weight.
const STRONG: f32 = 2.1;
/// With its engine dead it sinks this fast, and this fast if somebody pulls up the lever.
const GLIDES: [f32; 2] = [8.2, 5.2];
/// From the middle of its body to its hub, and how far its blades reach from there.
const HUB: Vec3 = vec3(0.0, 1.70, 0.0);
const REACH: f32 = 5.0;
/// Seconds that its blades last that hit something with their tips, and close to the hub.
const LASTS: [f32; 2] = [1.8, 0.45];
/// How far its skids are from its middle to each side, and where they begin and end.
const SKIDS: (f32, [f32; 2]) = (1.02, [-1.32, 2.12]);
/// How high above the highest place of the island it gets, and how close to the end of the world, in metres.
const HIGHEST: f32 = 260.0;
const EDGE: f32 = 240.0;
/// How far its stick leans and its lever goes up, in radians.
const STICK: f32 = 0.15;
const LEVER: f32 = 0.36;
/// Something that stops it by so many metres a second at once is the end of it: while somebody flies
/// it, and once nobody does.
const SHATTERS: [f32; 2] = [33.0, 13.0];
/// What stops it by less than that harms it, and its engine: from so many metres a second on, and all of
/// it if it is so many more.
const HARMS: [(f32, f32); 2] = [(6.0, 30.0), (5.0, 28.0)];
/// Blades never outlive a jolt like that, in the same. And whatever it flies into throws it back, but only
/// so much of that goes up.
const SNAPS: f32 = 11.0;
const THROWN: f32 = 0.2;
/// Closer to the ground than so many metres its rotor throws up dust there, so many clouds of it in
/// every second, or more drops from water.
const BLOWS: (f32, [f32; 2]) = (9.0, [13.0, 70.0]);

/// How it flies.
#[derive(Clone, Copy, Debug, Default)]
pub struct Flight {
    /// How fast its rotor turns, from 0 for not at all to 1, and how far it has turned, in radians.
    pub spins: f32,
    pub turned: f32,
    /// How much of its weight the rotor carries as far as whoever flies it wants that, from 0 to 1.
    pub carries: f32,
    /// How far the stick leans, to the right and ahead, and how far the lever is up, from -1 to 1.
    pub stick: Vec2,
    pub lever: f32,
    /// How far its skids are above whatever is below them, in metres, and whether they stand on it.
    pub high: f32,
    pub stands: bool,
    /// How hard its blades have hit something in the last step, from 0 to 1.
    pub hits: f32,
    /// How high it can get, once it has looked.
    ceiling: Option<f32>,
    /// It has been in the air since it was put here.
    pub flown: bool,
    /// How much the last step has changed its speed, in metres a second, and whether something has hit it
    /// so hard that nothing is left of it.
    pub hard: f32,
    pub shatters: bool,
    /// Drops and dust that its rotor still has to throw, less than one.
    owed: f32,
}

impl Flight {
    /// How much of its weight its rotor could carry at this speed.
    fn lifts(&self) -> f32 {
        ease(CARRIES[0], CARRIES[1], self.spins)
    }
}

/// What others bump into: its body, what stands on that, its tail with the fin, and its skids.
pub fn shape_of(kind: &Kind) -> SharedShape {
    let half = kind.body;
    // From its nose to where the tail begins: how wide and where its lower and its upper side are.
    let rings = [(3.02, 0.26, -0.62, -0.18), (2.45, 0.60, -0.78, 0.22), (1.30, 0.83, -0.82, 0.76), (-0.20, 0.84, -0.80, 0.82), (-1.50, 0.62, -0.52, 0.82), (-2.75, 0.30, 0.10, 0.80)];
    let points: Vec<Vector> = (rings.iter())
        .flat_map(|&(z, wide, low, high)| {
            // Its edges are round.
            let (middle, tall) = (0.5 * (low + high), 0.5 * (high - low));
            [(1.0, 0.45), (0.62, 1.0)].into_iter().flat_map(move |(x, y)| {
                [[x, y], [-x, y], [x, -y], [-x, -y]].map(|[x, y]| Vector::new(x * wide, middle + y * tall, z))
            })
        })
        .map(|it| Vector::new(it.x * half.x / 0.84, it.y * half.y / 0.825, it.z * half.z / 3.05))
        .collect();
    let at = |place: Vec3| Pose::from_translation(to_physics(place));
    let (aside, [back, front]) = SKIDS;
    let round = 0.05;
    let skid = SharedShape::capsule_z(0.5 * (front - back) - round, round);
    let mut parts = vec![
        (at(kind.cabin_at), SharedShape::round_cuboid(kind.cabin.x - 0.08, kind.cabin.y - 0.08, kind.cabin.z - 0.08, 0.08)),
        (at(vec3(0.0, 0.62, -4.05)), SharedShape::capsule_z(1.45, 0.20)),
        (at(vec3(0.0, 0.74, -6.05)), SharedShape::cuboid(0.09, 0.95, 0.62)),
        (at(vec3(0.0, 0.70, -4.65)), SharedShape::cuboid(1.28, 0.05, 0.22)),
    ];
    parts.extend([-1.0, 1.0].map(|side| (at(vec3(side * aside, round - kind.ride(), 0.5 * (front + back))), skid.clone())));
    parts.extend(SharedShape::convex_hull(&points).map(|it| (Pose::IDENTITY, it)));
    SharedShape::compound(parts)
}

impl Car {
    /// One step of the physics in the air, before the world moves on.
    pub(super) fn fly(&mut self, around: &mut Surroundings, pedals: Pedals, dt: f32) {
        let kind = self.kind;
        let land = around.land.clone();
        let ceiling = *self.flight.ceiling.get_or_insert_with(|| land.heights.range().1.max(0.0) + HIGHEST);
        let Some(body) = around.world.bodies.get(self.body) else { return };
        let (place, turn) = from_pose(body.position());
        let (velocity, spin) = (from_physics(body.linvel()), from_physics(body.angvel()));
        let up = turn * Vec3::Y;
        self.speed = velocity.dot(turn * Vec3::Z);
        let (stands, high) = self.feels(around, (place, turn));
        self.strikes(around, (place, turn), dt);

        let whole = !self.damage.has_lost_rotor();
        let drowned = self.soaked.share() > 0.30;
        if drowned {
            // Water in the engine is the end of it.
            self.damage.engine = 0.0;
        }
        let power = self.damage.pulls(dt);
        let runs = power > 0.0 && whole;
        // Without its engine the air that flows up through it keeps the rotor turning.
        let glides = !runs && whole && !drowned && !stands && pedals.flies;
        let goal = f32::from(runs && pedals.flies).max(if glides { 0.90 } else { 0.0 });
        let slower = if drowned || !whole { 0.12 } else { 1.0 };
        let flight = &mut self.flight;
        flight.spins = approach(flight.spins, goal, dt / if goal > flight.spins { SPINS_UP } else { RUNS_DOWN * slower });
        (flight.stands, flight.high) = (stands, high);
        flight.flown |= high > 1.0;

        // On the ground every key that says where to go lets it rise a little first.
        let flies = pedals.flies && whole;
        let ahead = if flies { pedals.throttle - pedals.brake } else { 0.0 };
        let steer = if flies { pedals.steer } else { 0.0 };
        let asked = if flies { pedals.lift } else { 0.0 };
        let lift = if asked == 0.0 && high < 1.6 && (ahead.abs() > 0.15 || steer.abs() > 0.3) { 0.30 } else { asked };
        let rests = stands && lift <= 0.0;
        let wants = if !flies { 0.0 } else { f32::from(!rests) };
        flight.carries = approach(flight.carries, wants, dt / if wants > flight.carries { 0.55 } else { 0.9 });
        // What whoever sits in it does with their hands.
        let hands = smoothing(dt, 0.12);
        flight.stick += (vec2(steer, ahead) - flight.stick) * hands;
        flight.lever += (if flies { lift + 0.35 * flight.carries } else { 0.0 } - flight.lever) * hands;

        // Where it goes over the ground: ahead of its nose, and to its right.
        let nose = (turn * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
        let right = nose.cross(Vec3::Y);
        let own = vec2(velocity.dot(right), velocity.dot(nose));
        let wish = if ahead >= 0.0 { ahead * kind.top } else { ahead * BACKWARDS };
        let pushes = if ahead * own.y < -0.5 { STOPS[1] } else if ahead.abs() > 0.05 { SPEEDS_UP } else { STOPS[0] };
        let fast = velocity.with_y(0.0).length();
        // Fast ones turn in wide bends, and lean into them.
        let turns = TURNS.min(0.92 * BENDS / fast.max(1.0)) * steer;
        let push = vec2(
            (fast.copysign(own.y) * turns - 1.5 * own.x).clamp(-BENDS, BENDS),
            (1.1 * (wish - own.y)).clamp(-pushes, pushes),
        );
        let level = velocity.with_y(0.0);
        let drag = level * (DRAG * fast / (kind.top * kind.top));
        let mut push = right * push.x + nose * push.y + drag;
        // Wind out there takes it back to the island.
        let limit = 0.5 * land.heights.size() - EDGE;
        let beyond = vec3((place.x.abs() - limit).max(0.0) * -place.x.signum(), 0.0, (place.z.abs() - limit).max(0.0) * -place.z.signum());
        if beyond != Vec3::ZERO {
            let home = beyond.normalize();
            let leaves = (-velocity.dot(home)).max(0.0);
            push += home * (0.05 * beyond.length() + 0.8 * leaves).min(1.4 * BENDS);
        }

        // How fast it climbs or sinks. It comes down softly however long somebody holds that key.
        let lowest = SINKS.min(TOUCHES.0 + TOUCHES.1 * high.max(0.0));
        let top = (0.5 * (ceiling - place.y)).clamp(-4.0, CLIMBS);
        let climbs = if lift > 0.0 { (lift * CLIMBS).min(top) } else { (lift * lowest).min(top) };
        let climbs = if runs { climbs } else { climbs.min(-GLIDES[usize::from(asked > 0.0)]) };
        let rises = (2.2 * (climbs - velocity.y)).clamp(-6.5, 6.5);

        // Its rotor pushes along its own up. That points where all of this adds up to.
        let holds = flight.lifts() * flight.carries;
        let mut goal = push + Vec3::Y * GRAVITY;
        let most = FURTHEST.tan() * goal.y;
        let aside = goal.with_y(0.0).clamp_length_max(most);
        goal = aside.with_y(goal.y).normalize_or(Vec3::Y);
        // Nobody holds the stick: it leans over to one side and turns around itself, more and more.
        let lost = !pedals.flies && high > 1.2 && flight.flown;
        let mut yaws = -turns;
        if lost {
            let side = if self.key % 2 == 0 { 1.0 } else { -1.0 };
            goal = (Vec3::Y + right * 0.45 * side + nose * 0.22).normalize();
            yaws = 0.8 * side;
        }
        let strength = (GRAVITY + rises) / up.y.max(0.55) * holds;
        let strongest = STRONG * GRAVITY * if runs { 0.62 + 0.38 * power } else { 0.64 };
        let strength = if lost { 0.52 * GRAVITY * flight.lifts() } else { strength.clamp(0.0, strongest) };
        // It swings around its rotor as a bell does, but never for long.
        let grip = if lost { 0.5 * flight.lifts() } else { holds };
        let error = up.cross(goal);
        let angle = up.dot(goal).clamp(-1.0, 1.0).acos();
        let wants = error.normalize_or_zero() * (LEANS.1 * angle).min(LEANS.0) + Vec3::Y * yaws;
        let change = (wants - spin) * smoothing(dt, 0.13) * grip;
        let change = change.clamp_length_max(9.0 * dt);

        self.steering = steer;
        (self.reverse, self.braking) = (false, false);
        let Some(body) = around.world.bodies.get_mut(self.body) else { return };
        let force = up * strength - drag * (1.0 - 0.5 * f32::from(stands));
        body.apply_impulse(to_physics(force * kind.mass * dt), true);
        let inertia = kind.inertia();
        body.apply_torque_impulse(to_physics(turn * (inertia * (turn.inverse() * change))), true);
        // Its skids do not creep over the ground while nobody wants to go anywhere.
        if rests && flight.carries < 0.2 && fast < 0.5 && velocity.y.abs() < 0.3 {
            let slides = velocity.with_y(0.0);
            body.apply_impulse(to_physics(-slides * smoothing(dt, 0.08) * kind.mass), true);
        }
    }

    /// Whether its skids stand on something, and how far they are above whatever is below, if that is
    /// closer than 60 m.
    fn feels(&self, around: &Surroundings, (place, turn): (Vec3, Quat)) -> (bool, f32) {
        /// Rays begin so far above the lower side of the skids.
        const ABOVE: f32 = 0.30;
        let firm = |_: ColliderHandle, it: &Collider| ![kind::LOOSE, kind::PEOPLE].contains(&it.user_data);
        let filter = QueryFilter::default().exclude_rigid_body(self.body).exclude_sensors().predicate(&firm);
        let ray = |from: Vec3, way: Vec3, most: f32| {
            let ray = Ray::new(to_physics(place + turn * from), to_physics(way));
            around.world.query_pipeline_with_filter(filter).cast_ray(&ray, most, true).map(|it| it.1)
        };
        let (aside, [back, front]) = SKIDS;
        let low = ABOVE - self.kind.ride();
        let ends = [(-aside, back + 0.2), (aside, back + 0.2), (-aside, front - 0.5), (aside, front - 0.5)];
        let touch = ends.iter().filter(|(x, z)| ray(vec3(*x, low, *z), turn * Vec3::NEG_Y, ABOVE + 0.09).is_some()).count();
        let below = ray(vec3(0.0, low, 0.2), Vec3::NEG_Y, 60.0).map_or(60.0, |it| it - ABOVE);
        // It lands on water as on the ground, once.
        let water = around.land.water_around(place).map_or(60.0, |level| place.y - self.kind.ride() - level);
        (touch >= 2 && (turn * Vec3::Y).y > 0.6, below.min(water).clamp(-1.0, 60.0))
    }

    /// Its blades hit whatever is closer to its hub than they are long. That pushes it away, throws
    /// sparks, and breaks them after a while.
    fn strikes(&mut self, around: &mut Surroundings, (place, turn): (Vec3, Quat), dt: f32) {
        let spins = self.flight.spins;
        self.flight.turned = (self.flight.turned + std::f32::consts::TAU * ROTOR * spins * dt) % (std::f32::consts::TAU * 1000.0);
        self.flight.hits = 0.0;
        if spins < 0.2 || self.damage.has_lost_rotor() {
            return;
        }
        let firm = |_: ColliderHandle, it: &Collider| ![kind::LOOSE, kind::PEOPLE].contains(&it.user_data);
        let filter = QueryFilter::default().exclude_rigid_body(self.body).exclude_sensors().predicate(&firm);
        let hub = place + turn * HUB;
        // Those of its four blades, which turn on from step to step, and halfway between them.
        let mut worst: Option<(f32, Vec3)> = None;
        for blade in 0..8 {
            let angle = self.flight.turned + std::f32::consts::TAU * blade as f32 / 8.0;
            let way = vec3(angle.sin(), 0.0, angle.cos());
            let from = hub + turn * (way * 0.5);
            let ray = Ray::new(to_physics(from), to_physics(turn * way));
            let Some((_, far)) = around.world.query_pipeline_with_filter(filter).cast_ray(&ray, REACH - 0.5, true) else { continue };
            let deep = 1.0 - (far + 0.5) / REACH;
            if worst.is_none_or(|it| deep > it.0) {
                worst = Some((deep, way));
            }
        }
        let Some((deep, way)) = worst else { return };
        self.flight.hits = (0.35 + deep) * spins;
        let lasts = LASTS[0] + (LASTS[1] - LASTS[0]) * (1.6 * deep).min(1.0);
        self.damage.rotor += spins * dt / lasts;
        self.damage.engine = (self.damage.engine - 0.10 * spins * dt / lasts).max(0.02);
        let at = HUB + way * REACH * (1.0 - deep);
        self.damage.news.push(News::Scrape { at, hard: (0.45 + deep) * spins, slides: 22.0 * spins });
        if self.damage.rotor >= 1.0 {
            self.damage.loses_rotor();
            self.damage.news.push(News::Crash { at, speed: 9.0 });
        }
        let Some(body) = around.world.bodies.get_mut(self.body) else { return };
        // Away from there, and no faster than somebody walks.
        let away = -(turn * way).with_y(0.0).normalize_or(Vec3::X);
        let goes = from_physics(body.linvel()).dot(away);
        let push = ((3.2 - goes) * 0.22).clamp(0.0, 0.9) * spins;
        body.apply_impulse(to_physics(away * push * self.kind.mass), true);
    }

    /// After the crashes of a step, before which it flew like that: a hard one is the end of it at once, and
    /// one that nobody flies any more breaks up more easily. It is not as firm as a car.
    pub(crate) fn takes_crash(&mut self, around: &mut Surroundings, before: Vec3) {
        let Some(body) = around.world.bodies.get_mut(self.body) else { return };
        let after = from_physics(body.linvel());
        let jolt = after.distance(before);
        self.flight.hard = jolt;
        let rises = after.y - before.y.max(0.0);
        if jolt > HARMS[0].0 && before.y > -3.0 && rises > 0.0 {
            body.set_linvel(to_physics(after - Vec3::Y * rises * (1.0 - THROWN)), true);
        }
        if jolt > SNAPS && !self.damage.has_lost_rotor() {
            self.damage.loses_rotor();
        }
        self.flight.shatters |= jolt > SHATTERS[usize::from(!self.ridden)];
        let [harm, engine] = HARMS.map(|(from, all)| ((jolt - from) / all).max(0.0));
        self.damage.harm += harm;
        self.damage.engine = (self.damage.engine - engine).max(0.0);
    }

    /// The air below its rotor throws up dust from the ground and drops from the water, in a ring
    /// around it.
    pub(super) fn blows_down(&mut self, around: &Surroundings, splasher: &mut Splasher, (time, dt): (f32, f32)) {
        let (high, blows) = (self.flight.high, self.flight.spins * (0.25 + 0.75 * self.flight.carries));
        if blows < 0.3 || high > BLOWS.0 {
            return;
        }
        let close = 1.0 - ease(0.3 * BLOWS.0, BLOWS.0, high);
        let place = self.now.0;
        let water = water::surface(&around.land, place, time);
        let wet = around.wetness > 0.25;
        let many = if water.is_some() { BLOWS.1[1] } else if wet { 0.0 } else { BLOWS.1[0] };
        self.flight.owed += many * close * blows * dt;
        while self.flight.owed >= 1.0 {
            self.flight.owed -= 1.0;
            let angle = splasher.between(0.0, std::f32::consts::TAU);
            let (out, far) = (vec3(angle.sin(), 0.0, angle.cos()), splasher.between(2.6, 6.4));
            let at = place + out * far;
            let fast = blows * splasher.between(4.5, 9.0);
            let spray = match water::surface(&around.land, at, time) {
                Some(level) => Spray {
                    stuff: Stuff::Water,
                    place: at.with_y(level + 0.04),
                    velocity: out * fast + Vec3::Y * splasher.between(0.5, 1.9),
                    size: splasher.between(0.10, 0.30),
                    lasts: splasher.between(0.5, 1.1),
                    level,
                    fine: splasher.between(0.7, 1.0),
                },
                None => Spray {
                    stuff: Stuff::Dust,
                    place: at.with_y(place.y - self.kind.ride() - high + 0.15),
                    velocity: out * 0.7 * fast + Vec3::Y * splasher.between(0.2, 1.0),
                    size: splasher.between(0.30, 0.75),
                    lasts: splasher.between(0.6, 1.5),
                    level: f32::MIN,
                    fine: 0.0,
                },
            };
            splasher.thrown.push(spray);
        }
    }

    /// How much it shades the ground below it.
    pub(super) fn shades_below(&self) -> f32 {
        1.0 - ease(0.1, 3.5, self.flight.high)
    }

    /// Where its parts are, compared to the new one: the blades of its rotors, until they blur into a
    /// disc, the stick and the lever, and what has been bent or lost.
    pub(super) fn parts_in_flight(&self) -> Vec<Option<PartPose>> {
        let flight = &self.flight;
        let blurs = ease(BLURS[0], BLURS[1], flight.spins);
        let part = |(index, part): (usize, &Part)| {
            let state = &self.damage.states[index];
            if state.hold == Hold::Off {
                return None;
            }
            let about = |turn: Quat, pivot: Vec3| Mat4::from_translation(pivot) * Mat4::from_quat(turn) * Mat4::from_translation(-pivot);
            let mut broken = state.broken;
            let moved = match part.role {
                Role::Rotor => {
                    let blades = part.on == NOTHING;
                    if if blades { blurs >= 1.0 } else { blurs <= 0.0 } {
                        return None;
                    }
                    if !blades {
                        // The less of a disc there is yet, the fainter.
                        broken = 1.0 - blurs;
                    }
                    let faster = if part.axis.y.abs() > 0.5 { 1.0 } else { TAIL };
                    about(Quat::from_axis_angle(part.axis, faster * flight.turned), part.middle())
                }
                // Its foot is where its axis says.
                Role::SteeringWheel => about(self.stick(), part.axis),
                Role::Motor => about(Quat::from_rotation_x(-LEVER * flight.lever.clamp(0.0, 1.0)), part.axis),
                _ => self.damage.moved(index),
            };
            Some(PartPose { moved, broken, fold: 0.0 })
        };
        self.damage.parts.iter().enumerate().map(part).collect()
    }

    /// How its stick leans.
    fn stick(&self) -> Quat {
        let at = self.flight.stick;
        Quat::from_rotation_x(STICK * at.y) * Quat::from_rotation_z(STICK * at.x)
    }

    /// Where whoever flies it holds its stick and its lever, in its own frame.
    pub fn held(&self) -> Option<[Vec3; 2]> {
        let foot = self.damage.parts.iter().find(|it| it.role == Role::SteeringWheel)?;
        let lever = self.damage.parts.iter().find(|it| it.role == Role::Motor)?;
        let top = vec3(foot.axis.x, foot.high.y - 0.075, foot.high.z.min(foot.axis.z + 0.02));
        // The grip is the end of the lever, ahead of where it turns.
        let grip = vec3(lever.middle().x, lever.high.y - 0.03, lever.high.z - 0.07);
        let up = Quat::from_rotation_x(-LEVER * self.flight.lever.clamp(0.0, 1.0));
        Some([foot.axis + self.stick() * (top - foot.axis), lever.axis + up * (grip - lever.axis)])
    }

    /// It is in the air, or about to be, or on its way down.
    pub fn is_airborne(&self) -> bool {
        !self.flight.stands && self.flight.high > 0.5
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use studio_assets::cars::Class;
    use studio_core::{HeightField, Network, Swell};
    use studio_town::Settled;

    use super::*;
    use crate::car::tests::{Faults, all};
    use crate::crash::{self, Motion};
    use crate::land::{Land, firm};
    use crate::math::pose;
    use crate::{Make, RATE, STEP};

    /// A level world of 4 km, with ground around its middle. Below `sea` there is water.
    fn wide(sea: Option<f32>) -> Surroundings {
        let land = Land {
            heights: Arc::new(HeightField::level(4096.0, 257)),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let mut around = Surroundings::new(Arc::new(land));
        for (x, z) in (-2..2).flat_map(|x| (-2..2).map(move |z| (x as f32, z as f32))) {
            around.ground_now(vec3(x * 128.0 + 64.0, 0.0, z * 128.0 + 64.0));
        }
        around.world.step();
        around
    }

    /// One of them that stands there.
    fn stands(make: &Make) -> (Surroundings, Car) {
        let mut around = wide(None);
        let mut car = Car::new(&mut around, make, Vec3::ZERO, 0.0, [200, 0, 0]);
        goes(&mut around, &mut car, Pedals::default(), 1.0, |_, _| ());
        (around, car)
    }

    /// One that somebody flies there, so high and so fast ahead, to the north.
    fn aloft(make: &Make, high: f32, speed: f32) -> (Surroundings, Car) {
        let (mut around, mut car) = stands(make);
        goes(&mut around, &mut car, flies(), 6.0, |_, _| ());
        around.world.bodies[car.body].set_position(pose(vec3(0.0, high + make.kind.ride(), 0.0), car.now.1), true);
        car.flight.flown = true;
        goes(&mut around, &mut car, flies(), 1.5, |_, _| ());
        around.world.bodies[car.body].set_linvel(to_physics(car.now.1 * Vec3::Z * speed), true);
        (around, car)
    }

    /// A wall in its way that begins so many metres to the north.
    fn wall(around: &mut Surroundings, away: f32) {
        around.world.insert_collider(ColliderBuilder::cuboid(40.0, 40.0, 2.0).translation(Vector::new(0.0, 40.0, -away - 2.0)).user_data(kind::HOUSES).collision_groups(firm()).build(), None);
        around.world.step();
    }

    /// Flies it like that for a while, with all that a crash does to it. `each` looks at it after every step.
    fn goes(around: &mut Surroundings, car: &mut Car, pedals: Pedals, seconds: f32, mut each: impl FnMut(&Car, Vec3)) {
        let mut cars = [std::mem::replace(car, Car::new(around, &Make::stand_in(), vec3(90.0, 0.0, 90.0), 0.0, [0; 3]))];
        let mut splasher = Splasher::default();
        for _ in 0..(seconds * RATE) as usize {
            cars[0].ridden = pedals.flies;
            cars[0].drive(around, pedals, STEP);
            let before = [Motion::of(around, cars[0].body)];
            around.world.step();
            crash::crash(around, &mut cars, &before);
            cars[0].settle(around);
            cars[0].shake(around, &before[0], STEP);
            cars[0].damage.news.clear();
            cars[0].swim(around, pedals, &mut splasher, (0.0, STEP));
            let velocity = around.world.bodies.get(cars[0].body).map_or(Vec3::ZERO, |it| from_physics(it.linvel()));
            each(&cars[0], velocity);
        }
        let [flown] = cars;
        let stand_in = std::mem::replace(car, flown);
        around.world.remove_body(stand_in.body);
    }

    fn flies() -> Pedals {
        Pedals { flies: true, ..Pedals::default() }
    }

    /// How far it leans from upright, in degrees.
    fn leans(car: &Car) -> f32 {
        (car.now.1 * Vec3::Y).y.clamp(-1.0, 1.0).acos().to_degrees()
    }

    #[test]
    fn a_helicopter_takes_off_flies_where_one_wants_and_lands_without_a_scratch() {
        let mut faults = Faults::default();
        for make in all(&[Class::Aircraft]) {
            let name = make.kind.name;
            let (mut around, mut car) = stands(&make);
            println!("{name}: stands at {:.2}, its skids {:.3} m above the ground, leans {:.2} degrees", car.now.0, car.flight.high, leans(&car));
            faults.unless(car.flight.stands && car.flight.high.abs() < 0.06 && leans(&car) < 0.5, || format!("{name} does not stand: {:?}", car.flight));

            // Up, until it is as high as a house.
            let (mut clock, mut left) = (0.0, f32::MAX);
            goes(&mut around, &mut car, Pedals { lift: 1.0, ..flies() }, 9.0, |car, _| {
                clock += STEP;
                if car.flight.high > 0.3 {
                    left = left.min(clock);
                }
            });
            println!("  up: leaves the ground after {left:.1} s, after 9 s it is {:.1} m high, spins {:.2}, leans {:.1}", car.flight.high, car.flight.spins, leans(&car));
            faults.unless((2.5..6.0).contains(&left) && car.flight.high > 14.0, || format!("{name} does not take off"));

            // Nothing pressed: it stays where it is.
            goes(&mut around, &mut car, flies(), 3.0, |_, _| ());
            let there = car.now.0;
            goes(&mut around, &mut car, flies(), 6.0, |_, _| ());
            println!("  hovers: moves {:.2} m in 6 s, leans {:.2}", car.now.0.distance(there), leans(&car));
            faults.unless(car.now.0.distance(there) < 1.0, || format!("{name} does not stay where it is"));

            // Ahead as fast as it gets, and how long that takes.
            let (from, mut clock, mut half, mut most, mut low) = (car.now.0, 0.0, 0.0, 0.0_f32, f32::MAX);
            let top = make.kind.top;
            goes(&mut around, &mut car, Pedals { throttle: 1.0, ..flies() }, 12.0, |car, velocity| {
                clock += STEP;
                if velocity.with_y(0.0).length() < 0.5 * top {
                    half = clock;
                }
                most = most.max(leans(car));
                low = low.min(car.now.0.y);
            });
            println!("  ahead: {:.1} m/s of {top} after 12 s, half of it after {half:.1} s, leans {most:.0} at most and {:.0} now, sinks {:.1} m", car.speed, leans(&car), from.y - low);
            faults.unless(car.speed > 0.85 * top && (2.0..7.0).contains(&half) && from.y - low < 2.5, || format!("{name} does not fly ahead as it should"));

            // It stops by itself.
            let (from, mut clock, mut stops) = (car.now.0, 0.0, 0.0);
            goes(&mut around, &mut car, flies(), 16.0, |_, velocity| {
                clock += STEP;
                if velocity.length() > 1.0 {
                    stops = clock;
                }
            });
            println!("  stops within {:.0} m and {stops:.1} s, rises {:.1} m", car.now.0.distance(from), car.now.0.y - from.y);
            faults.unless(stops < 14.0 && (car.now.0.y - from.y).abs() < 4.0, || format!("{name} does not stop"));

            // Around on the spot, and back.
            let heading = car.heading();
            goes(&mut around, &mut car, Pedals { steer: 1.0, ..flies() }, 1.5, |_, _| ());
            let turned = crate::math::turn_between(heading, car.heading()).to_degrees();
            println!("  turns {turned:.0} degrees to the right in 1.5 s, leans {:.1}", leans(&car));
            faults.unless((50.0..110.0).contains(&turned), || format!("{name} turns {turned} degrees"));
            goes(&mut around, &mut car, Pedals { brake: 1.0, ..flies() }, 5.0, |_, _| ());
            println!("  back: {:.1} m/s, leans {:.0}", car.speed, leans(&car));
            faults.unless((-14.0..-9.0).contains(&car.speed), || format!("{name} goes back at {} m/s", car.speed));
            goes(&mut around, &mut car, flies(), 5.0, |_, _| ());

            // Down with the key held until it stands there. It has come far.
            for (x, z) in [(-64.0, -64.0), (64.0, -64.0), (-64.0, 64.0), (64.0, 64.0)] {
                around.ground_now(car.now.0 + vec3(x, 0.0, z));
            }
            let (mut clock, mut down, mut hard) = (0.0, 0.0, 0.0_f32);
            goes(&mut around, &mut car, Pedals { lift: -1.0, ..flies() }, 18.0, |car, velocity| {
                clock += STEP;
                if !car.flight.stands {
                    (down, hard) = (clock, velocity.y);
                }
            });
            let damage = &car.damage;
            println!("  down after {down:.1} s, touches at {hard:.2} m/s, leans {:.2}, engine {:.2}, dents {:.3}", leans(&car), damage.engine, damage.crushed[0].max(damage.crushed[1]));
            faults.unless(car.flight.stands && damage.engine >= 1.0 && !damage.has_lost_rotor(), || format!("{name} does not land well: {:?}", car.flight));
            goes(&mut around, &mut car, Pedals::default(), 12.0, |_, _| ());
            println!("  left alone: spins {:.2}, stands {}", car.flight.spins, car.flight.stands);
            faults.unless(car.flight.spins == 0.0 && car.flight.stands, || format!("the rotor of {name} does not run down"));
        }
    }

    #[test]
    fn a_helicopter_that_crashes_breaks_as_much_as_it_should() {
        let mut faults = Faults::default();
        for make in all(&[Class::Aircraft]) {
            let name = make.kind.name;
            let ahead = Pedals { throttle: 1.0, ..flies() };
            // How it ends: whether it is lost at once, its engine, how much of its blades is left, and how high it is.
            let tell = |what: &str, car: &Car| {
                let it = &car.damage;
                println!("  {what}: shatters {}, engine {:.2}, blades {:.2}, {:.1} m high, leans {:.0}", car.flight.shatters, it.engine, 1.0 - it.rotor.min(1.0), car.flight.high, leans(car));
            };
            println!("{name}");

            // At full speed into a rock.
            let (mut around, mut car) = aloft(&make, 20.0, 45.0);
            wall(&mut around, 60.0);
            goes(&mut around, &mut car, ahead, 3.0, |_, _| ());
            tell("at 45 m/s into a wall", &car);
            faults.unless(car.flight.shatters, || format!("{name} survives a wall at full speed"));

            // Slowly up to a wall, as somebody does who lands beside a house: the blades touch it, and push it away.
            let (mut around, mut car) = aloft(&make, 12.0, 0.0);
            wall(&mut around, 14.0);
            let (mut clock, mut first, mut breaks) = (0.0, 0.0, 0.0);
            goes(&mut around, &mut car, Pedals { throttle: 0.10, ..flies() }, 14.0, |car, _| {
                clock += STEP;
                if car.flight.hits > 0.0 && first == 0.0 {
                    first = clock;
                }
                if car.damage.has_lost_rotor() && breaks == 0.0 {
                    breaks = clock;
                }
            });
            tell("slowly into a wall for as long as it takes", &car);
            println!("    touches it after {first:.1} s, the blades break after {breaks:.1} s");
            faults.unless(first > 0.0 && (breaks == 0.0 || breaks > first + 0.8), || format!("the blades of {name} break at the first touch"));

            // Fast into one, but not so fast that nothing is left: it falls down from there, and burns.
            let (mut around, mut car) = aloft(&make, 20.0, 26.0);
            wall(&mut around, 40.0);
            let mut most = 0.0_f32;
            goes(&mut around, &mut car, ahead, 7.0, |car, _| {
                if car.damage.has_lost_rotor() {
                    most = most.max(car.flight.high);
                }
            });
            tell("at 28 m/s into a wall", &car);
            println!("    rises to {most:.1} m, harm {:.2}", car.damage.harm);
            faults.unless(!car.flight.shatters && most < 23.0 && car.flight.high < 2.0 && car.damage.harm > 0.5, || format!("{name} does not fall down from a wall"));

            // Without blades it falls down.
            let (mut around, mut car) = aloft(&make, 9.0, 0.0);
            car.damage.loses_rotor();
            goes(&mut around, &mut car, flies(), 5.0, |_, _| ());
            tell("9 m down without its blades", &car);
            faults.unless(!car.flight.shatters && car.damage.engine < 0.9 && car.flight.high < 1.0, || format!("{name} falls 9 m and nothing happens, or too much"));

            // Nobody holds the stick any more.
            let (mut around, mut car) = aloft(&make, 45.0, 20.0);
            let mut clock = 0.0;
            goes(&mut around, &mut car, Pedals::default(), 12.0, |car, _| {
                if !car.flight.shatters {
                    clock += STEP;
                }
            });
            tell("alone from 45 m", &car);
            println!("    hits the ground after {clock:.1} s");
            faults.unless(car.flight.shatters && clock > 2.0, || format!("{name} does not crash without anybody in it"));

            // Its engine dies: whoever flies it gets down alive.
            for (what, lift) in [("engine dead, no key", 0.0), ("engine dead, lever up", 1.0)] {
                let (mut around, mut car) = aloft(&make, 40.0, 20.0);
                car.damage.engine = 0.0;
                let (mut most, mut clock) = (0.0_f32, 0.0);
                goes(&mut around, &mut car, Pedals { lift, ..flies() }, 14.0, |car, velocity| {
                    if car.flight.high > 1.0 {
                        clock += STEP;
                    }
                    if car.flight.high < 1.0 && most == 0.0 {
                        most = velocity.y;
                    }
                });
                tell(what, &car);
                println!("    down after {clock:.1} s at {most:.1} m/s");
                faults.unless(!car.flight.shatters && leans(&car) < 30.0 && most > -10.0, || format!("{name}: {what}: does not get down"));
            }

            // A hard landing with the key held from high up is still a landing.
            let (mut around, mut car) = aloft(&make, 30.0, 25.0);
            goes(&mut around, &mut car, Pedals { lift: -1.0, ..flies() }, 14.0, |_, _| ());
            tell("down from 30 m at 25 m/s", &car);
            faults.unless(car.flight.stands && car.damage.engine > 0.9 && !car.damage.has_lost_rotor(), || format!("{name} does not land out of the way"));
        }
    }
}
