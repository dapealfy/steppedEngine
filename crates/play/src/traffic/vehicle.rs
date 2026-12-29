//! A car in traffic: where it is on its path, and how it sits on its wheels.

use glam::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::prelude::*;
use studio_assets::cars::{CarPose, Class};
use studio_core::right_of;

use super::driver::{Plan, Thing};
use super::{Roadbed, around_once};
use super::fright::Fright;
use super::guide::Guide;
use super::path::Path;
use crate::STEP;
use crate::car::{Car, Going, hull_of, leaning, parts_of, shape_of};
use crate::crowd::{Luck, Saddle, Seat, saddle_of, seat_of};
use crate::damage::Damage;
use crate::kinds::{Kind, Make};
use crate::land::Surroundings;
use crate::math::{approach, pose, smoothing};
use crate::rolling::Rolling;

/// How soon a foot is on the pedals: so many metres a second, every second, more in
/// every second.
const JERK: f32 = 7.0;
const STAMPS: f32 = 45.0;
/// The same for somebody with a passenger, who does not want to shake them.
const GENTLY: f32 = 3.6;
/// How far the body leans back for every metre a second that it gets faster every
/// second, and outwards in a bend, in radians, and how it swings back.
const PITCH: f32 = 0.0085;
const ROLL: f32 = 0.0075;
const SWINGS: f32 = 8.5;
const CALMS: f32 = 0.38;
/// How far a wheel moves up and down in its arch at most, in metres.
const TRAVEL: f32 = 0.07;
/// Whoever rides a scooter leans into a bend so many seconds before it gets there, and it
/// takes them so many to get over.
const FORESEES: f32 = 0.30;
const TILTS: f32 = 0.24;
/// Whoever has not got on for the first of these seconds makes do with less and less room for the
/// second, and leaves as much as usual again within the third, once they are past.
const SQUEEZES: [f32; 3] = [2.0, 3.0, 6.0];
/// Front wheels turn by no more than this, in radians, however tight the bend is.
const TURNED: f32 = 0.72;

/// What it means for a car that somebody has called it, or has got in.
#[derive(Default)]
pub struct Hired {
    /// The way to where it goes. Without one its driver goes where they like.
    pub guide: Option<Guide>,
    /// Where that way began: the road, whether it leads along it, and how far along.
    pub from: Option<(usize, bool, f32)>,
    /// It stands at the kerb and waits there.
    pub parks: bool,
    /// It wants to get away from the kerb, back into its lane.
    pub sets_off: bool,
}

pub struct Vehicle {
    pub key: u32,
    pub make: usize,
    pub kind: &'static Kind,
    pub paint: [u8; 3],
    pub damage: Damage,
    pub path: Path,
    /// Where its front wheels are on its path, in metres, and how fast it goes.
    pub at: f32,
    pub speed: f32,
    /// How fast it gets faster, and what the driver wants of that.
    pushes: f32,
    wants: f32,
    hard: bool,
    /// The middle between its back wheels, as high as the middle of the road is there.
    rear: Vec3,
    /// How high the road is below each of its wheels, front left first, how high the springs
    /// hold the body above each of them, less what that is at rest, and how fast that changes.
    road: [f32; 4],
    sprung: [f32; 4],
    rises: [f32; 4],
    /// How far it leans back and to the left, and how fast that changes.
    leans: Vec2,
    sways: Vec2,
    rolled: f32,
    steered: f32,
    before: (Vec3, Quat),
    now: (Vec3, Quat),
    pub luck: Luck,
    /// Seconds until the driver looks again.
    pub thinks: f32,
    /// How fast this driver likes to go, compared to others, and how many seconds they
    /// keep behind whoever is in front of them.
    pub haste: f32,
    pub apart: f32,
    /// Which way it turns next: 1 for right and -1 for left.
    blinks: f32,
    /// They wait before a junction, and whether that is because there is no room behind it.
    pub held: bool,
    pub full: bool,
    /// Who of the traffic keeps them from going on.
    pub whom: Option<u32>,
    /// From 0 to 1: how little room beside something will do for somebody who does not get on.
    squeezes: f32,
    /// How long it has stood still, and how long of that without a red light.
    pub stands: f32,
    pub waits: f32,
    clock: f32,
    why: &'static str,
    pub(super) body: Option<RigidBodyHandle>,
    /// How far it still stands from where its path wants it, after the physics had it.
    settles: (Vec3, Quat),
    /// Somebody has called it. Nobody else may take it then, and it does not vanish.
    pub hired: Option<Hired>,
    /// Its driver is afraid of something and wants to get away from there.
    pub fright: Option<Fright>,
    /// How far a scooter leans to the right in the last two steps, in radians.
    tilts: [f32; 2],
}

impl Vehicle {
    pub fn new(key: u32, make: usize, of: &Make, paint: [u8; 3], path: Path, mut luck: Luck) -> Self {
        let kind = of.kind;
        let at = kind.wheelbase() + 2.0;
        Self {
            key,
            make,
            kind,
            paint,
            damage: Damage::none(kind, of.parts.clone()),
            path,
            at,
            speed: 0.0,
            pushes: 0.0,
            wants: 0.0,
            hard: false,
            rear: Vec3::ZERO,
            road: [0.0; 4],
            sprung: [0.0; 4],
            rises: [0.0; 4],
            leans: Vec2::ZERO,
            sways: Vec2::ZERO,
            rolled: 0.0,
            steered: 0.0,
            before: (Vec3::ZERO, Quat::IDENTITY),
            now: (Vec3::ZERO, Quat::IDENTITY),
            thinks: luck.between(0.0, super::THINKS),
            haste: luck.between(0.82, 1.12),
            apart: luck.between(0.9, 1.6),
            blinks: 0.0,
            held: false,
            full: false,
            whom: None,
            squeezes: 0.0,
            stands: 0.0,
            waits: 0.0,
            clock: luck.between(0.0, 2.0),
            why: "",
            body: None,
            settles: (Vec3::ZERO, Quat::IDENTITY),
            hired: None,
            fright: None,
            tilts: [0.0; 2],
            luck,
        }
    }

    /// A car that the physics moves, as all the others see it: see own.rs.
    pub(super) fn of(car: &Car, make: &Make, path: Path, luck: Luck) -> Self {
        let mut it = Self { kind: car.kind, ..Self::new(car.key, 0, make, car.paint, path, luck) };
        it.is_at(car);
        it
    }

    /// It is where the physics has that car now, and as fast.
    pub(super) fn is_at(&mut self, car: &Car) {
        let (place, turn) = car.now;
        let front = place + turn * self.kind.wheels[0].with_x(0.0);
        self.at = self.path.nearest(vec2(front.x, front.z), self.at - 4.0, self.at + 8.0);
        (self.before, self.now) = (car.before, car.now);
        (self.speed, self.steered) = (car.speed.max(0.0), car.wheels()[0].2);
    }

    /// How much faster its driver wants to get, in metres a second, every second.
    pub(super) fn wants(&self) -> f32 {
        self.wants
    }

    /// What its lamps show at a time of its clock: two flashes in three seconds, on the side to which it turns.
    pub(super) fn blinks(&self, clock: f32) -> f32 {
        let flash = (clock * 1.45).fract() < 0.5;
        if self.blinks == 0.0 || !flash { 0.0 } else if self.blinks < 0.0 { 2.0 } else { 3.0 }
    }

    /// Stands at the kerb and waits for somebody.
    pub fn parks(&self) -> bool {
        self.hired.as_ref().is_some_and(|it| it.parks)
    }

    /// Goes on along another path, which begins somewhere else.
    pub fn put_on(&mut self, path: Path) {
        self.path = path;
        self.at = self.kind.wheelbase() + 2.0;
        (self.leans, self.sways) = (Vec2::ZERO, Vec2::ZERO);
        (self.pushes, self.wants, self.stands, self.waits, self.thinks) = (0.0, 0.0, 0.0, 0.0, 0.0);
        self.settles = (Vec3::ZERO, Quat::IDENTITY);
    }

    /// Gives it a body that nobody can push.
    pub fn harden(&mut self, around: &mut Surroundings) {
        let body = RigidBodyBuilder::kinematic_position_based().pose(pose(self.now.0, self.now.1));
        let collider = ColliderBuilder::new(shape_of(self.kind, self.damage.crushed))
            .friction(0.4)
            // The same as a car of its own.
            .collision_groups(InteractionGroups::new(Group::GROUP_3, Group::ALL, InteractionTestMode::And));
        let (body, _) = around.world.insert(body, collider);
        around.world.insert_collider(hull_of(self.kind), Some(body));
        self.body = Some(body);
    }

    /// Takes its body along to where it is now.
    pub fn carry(&self, around: &mut Surroundings) {
        if let Some(body) = self.body.and_then(|it| around.world.bodies.get_mut(it)) {
            body.set_next_kinematic_position(pose(self.now.0, self.now.1));
        }
    }

    /// How it moves, for the physics to go on with.
    pub fn going(&self) -> Going {
        let (place, turn) = self.now;
        let (axis, angle) = (turn * self.before.1.inverse()).normalize().to_axis_angle();
        let angle = if angle > std::f32::consts::PI { angle - std::f32::consts::TAU } else { angle };
        Going {
            place,
            turn,
            velocity: turn * Vec3::Z * self.speed,
            spin: (axis * angle / STEP).clamp_length_max(3.0),
            rolled: self.rolled,
            steered: self.steered,
            leans: self.tilts[1],
        }
    }

    /// Back on its path from where the physics has left it.
    pub fn resume(&mut self, around: &mut Surroundings, bed: &Roadbed<'_>, car: &Car) {
        let (place, turn) = car.now;
        let (front, rear) = (place + turn * self.kind.wheels[0].with_x(0.0), place + turn * self.kind.wheels[2].with_x(0.0));
        let ahead = turn * Vec3::Z;
        let ahead = vec2(ahead.x, ahead.z).normalize_or(Vec2::Y);
        self.at = self.path.nearest(vec2(front.x, front.z), self.at - 4.0, self.at + 6.0);
        self.speed = car.speed.max(0.0);
        let off = self.path.at(self.at).place.distance(vec2(front.x, front.z));
        self.path.join(self.at, vec2(front.x, front.z), ahead, 6.0 + 3.0 * off + 1.2 * self.speed);
        self.rear = vec3(rear.x, self.path.at(self.at - self.kind.wheelbase()).height, rear.z);
        self.feel(bed);
        self.rest();
        self.damage = car.damage.clone();
        let [front, ..] = car.wheels();
        (self.rolled, self.steered, self.tilts) = (front.1, front.2, car.leans);
        (self.leans, self.sways) = (Vec2::ZERO, Vec2::ZERO);
        (self.pushes, self.wants, self.stands, self.waits) = (0.0, 0.0, 0.0, 0.0);
        let front = self.front();
        self.path.gates.iter_mut().for_each(|it| it.going &= it.from < front);
        self.settles = (Vec3::ZERO, Quat::IDENTITY);
        let (there, own) = self.stand();
        self.settles = (place - there, turn * own.inverse());
        (self.before, self.now) = (car.before, car.now);
        self.thinks = 0.0;
        self.harden(around);
    }

    /// Puts it on its path, rolling.
    pub fn set_out(&mut self, bed: &Roadbed<'_>) {
        let (front, back) = (self.path.at(self.at), self.path.at(self.at - self.kind.wheelbase()));
        self.rear = vec3(back.place.x, back.height, back.place.y);
        self.feel(bed);
        self.go_at(front.most * self.haste * 0.9);
    }

    /// It has gone that fast for a while.
    pub fn go_at(&mut self, speed: f32) {
        self.speed = speed;
        self.tilts = [self.tilt(); 2];
        self.rest();
        self.now = self.stand();
        self.before = self.now;
    }

    /// Its springs are as they are on an even road that rises as this one does.
    fn rest(&mut self) {
        let [front_left, front_right, back_left, back_right] = self.road;
        let climbs = self.speed * 0.5 * (front_left + front_right - back_left - back_right) / self.kind.wheelbase();
        (self.sprung, self.rises) = (self.road, [climbs; 4]);
    }

    /// How far whoever rides a scooter wants it to lean to the right right now.
    fn tilt(&self) -> f32 {
        leaning(self.speed, self.path.bend(self.at + FORESEES * self.speed, 2.2) * self.speed)
    }

    /// From its front wheels to its front end, and to its back end.
    pub fn nose(&self) -> f32 {
        self.kind.body.z - self.kind.wheels[0].z
    }

    pub fn tail(&self) -> f32 {
        self.kind.body.z + self.kind.wheels[0].z
    }

    /// Where its front end is on its path.
    pub fn front(&self) -> f32 {
        self.at + self.nose()
    }

    /// The middle of its body.
    pub fn place(&self) -> Vec3 {
        self.now.0
    }

    /// Where that is and how it is turned, without the lean of a scooter.
    pub fn now(&self) -> (Vec3, Quat) {
        self.now
    }

    pub fn flat(&self) -> Vec2 {
        vec2(self.now.0.x, self.now.0.z)
    }

    pub fn ahead(&self) -> Vec2 {
        let way = self.now.1 * Vec3::Z;
        vec2(way.x, way.z).normalize_or(Vec2::Y)
    }

    /// Metres a second, and where to.
    pub fn velocity(&self) -> Vec3 {
        self.now.1 * Vec3::Z * self.speed
    }

    /// It does not get anywhere, or has nowhere to go.
    pub fn is_lost(&self) -> bool {
        self.waits > 14.0 || (self.path.ends && self.path.length() - self.at < 30.0)
    }

    pub fn let_go(&mut self) -> Option<RigidBodyHandle> {
        self.body.take()
    }

    /// Takes in what the driver has decided, `seconds` after the last time.
    pub fn heed(&mut self, plan: Plan, seconds: f32) {
        self.wants = plan.push;
        self.hard = plan.push < -4.0;
        self.why = plan.why;
        (self.held, self.full, self.whom) = (plan.held, plan.full, plan.whom);
        self.blinks = plan.blinks;
        if let Some(gate) = plan.goes.and_then(|it| self.path.gates.get_mut(it)) {
            gate.going = true;
        }
        if let Some(it) = plan.swerve {
            self.path.swerve(it.by, (it.from, it.to), (it.before, it.behind));
        }
        let still = self.speed < 0.3;
        self.stands = if still { self.stands + seconds } else { 0.0 };
        self.waits = if still && !plan.red { self.waits + seconds } else { 0.0 };
        if self.waits > SQUEEZES[0] {
            self.squeezes = (self.squeezes + seconds / SQUEEZES[1]).min(1.0);
        } else if !still {
            self.squeezes = (self.squeezes - seconds / SQUEEZES[2]).max(0.0);
        }
    }

    /// How much room it needs beside something that stands there, in metres, if `usual` is what it
    /// takes otherwise. Whoever does not get on for a while brushes past in the end.
    pub fn beside(&self, usual: f32) -> f32 {
        usual - self.squeezes * (usual + 0.25 * self.kind.body.x)
    }

    /// Moves on by a step of the physics.
    pub fn roll(&mut self, bed: &Roadbed<'_>, dt: f32) {
        self.before = self.now;
        self.clock += dt;
        let foot = if self.hard || self.flight().is_some() { STAMPS } else if self.hired.is_some() { GENTLY } else { JERK };
        self.pushes = approach(self.pushes, self.wants, foot * dt);
        let speed = self.speed;
        self.speed = (self.speed + self.pushes * dt).max(0.0);
        if self.speed == 0.0 {
            self.pushes = self.pushes.max(0.0);
        }
        self.at += self.speed * dt;
        let front = self.path.at(self.at);
        let place = vec3(front.place.x, front.height, front.place.y);
        // The back wheels follow the front ones.
        let base = self.kind.wheelbase();
        let way = (place - self.rear).normalize_or(Vec3::Z);
        let rear = place - way * base;
        let below = self.path.at(self.at - base).height;
        self.rear = vec3(rear.x, below, rear.z);
        let level = vec2(way.x, way.z).normalize_or(front.ahead);
        let turn = level.perp_dot(front.ahead).atan2(level.dot(front.ahead));
        self.steered = approach(self.steered, (-turn).clamp(-TURNED, TURNED), 1.6 * dt);
        self.rolled = around_once(self.rolled + self.speed * dt / self.kind.wheel_radius);
        // The body swings on its springs.
        let gains = (self.speed - speed) / dt;
        let bends = turn.sin() / base;
        // In a bend to the right its right side goes up.
        let scooter = self.kind.class == Class::Scooter;
        let goal = vec2(PITCH * gains, if scooter { 0.0 } else { -ROLL * (self.speed * self.speed * bends) });
        if scooter {
            self.tilts = [self.tilts[1], self.tilts[1] + (self.tilt() - self.tilts[1]) * smoothing(dt, TILTS)];
        }
        if let Some(hired) = &mut self.hired {
            hired.sets_off &= self.speed < 4.0;
        }
        let pull = (goal - self.leans) * SWINGS * SWINGS - self.sways * (2.0 * CALMS * SWINGS);
        self.sways += pull * dt;
        self.leans += self.sways * dt;
        let left = (-4.0 * dt).exp();
        self.settles = (self.settles.0 * left, Quat::IDENTITY.slerp(self.settles.1, left));
        // Each corner of the body follows its wheel, with a spring and a damper between them.
        let before = self.road;
        self.feel(bed);
        for (((sprung, rises), road), before) in self.sprung.iter_mut().zip(&mut self.rises).zip(self.road).zip(before) {
            let pull = SWINGS * SWINGS * (road - *sprung) + 2.0 * CALMS * SWINGS * ((road - before) / dt - *rises);
            *rises += pull * dt;
            *sprung = (*sprung + *rises * dt).clamp(road - TRAVEL, road + TRAVEL);
        }
        self.now = self.stand();
    }

    /// Finds out how high the road is below each of its wheels. That is not the height of its
    /// path, which runs as high as the middle of the road: the road falls off to its edges,
    /// takes on the surface of a larger one where they meet, and lies on a deck now and then.
    fn feel(&mut self, bed: &Roadbed<'_>) {
        let front = self.path.at(self.at);
        let rear = vec2(self.rear.x, self.rear.z);
        let left = -right_of((front.place - rear).normalize_or(front.ahead));
        // Both wheels of a scooter are in its middle.
        let apart = if self.kind.class == Class::Scooter { 0.0 } else { 1.0 };
        self.road = std::array::from_fn(|index| {
            let (axle, level) = if index < 2 { (front.place, front.height) } else { (rear, self.rear.y) };
            bed.at(axle + left * apart * self.kind.wheels[index].x, level)
        });
    }

    /// How much higher its springs hold the left side of the body than the right one, for every
    /// metre between its wheels.
    fn banks(&self) -> f32 {
        let wheels = &self.kind.wheels;
        let [front, back] = [0, 2].map(|it| (self.sprung[it] - self.sprung[it + 1]) / (wheels[it].x - wheels[it + 1].x).max(0.1));
        0.5 * (front + back)
    }

    /// Where its body is, from where its wheels stand.
    fn stand(&self) -> (Vec3, Quat) {
        let front = self.path.at(self.at);
        let [front_left, front_right, back_left, back_right] = self.sprung;
        let place = vec3(front.place.x, 0.5 * (front_left + front_right), front.place.y);
        let rear = self.rear.with_y(0.5 * (back_left + back_right));
        let ahead = (place - rear).normalize_or(Vec3::Z);
        // It leans as far to the side as the road below its wheels does.
        let level = Vec3::Y.cross(ahead).normalize_or(Vec3::X);
        let up = ahead.cross(level + Vec3::Y * self.banks()).normalize_or(Vec3::Y);
        let left = up.cross(ahead);
        let turn = Quat::from_mat3(&glam::Mat3::from_cols(left, up, ahead));
        let middle = rear - ahead * self.kind.wheels[2].z + up * self.kind.ride();
        // Leaning back is the negative way around its x, and its left side goes up around z.
        let leans = Quat::from_rotation_x(-self.leans.x) * Quat::from_rotation_z(self.leans.y);
        (middle + self.settles.0, (self.settles.1 * turn * leans).normalize())
    }

    /// Each wheel as `Car::wheels` has them. They stay on the road while the body leans, each
    /// of them where the road is uneven.
    pub fn wheels(&self) -> [(Vec3, f32, f32); 4] {
        let banks = self.banks();
        std::array::from_fn(|index| {
            let at = self.kind.wheels[index];
            let axle = 0.5 * (self.sprung[index & 2] + self.sprung[index | 1]);
            let lifted = self.road[index] - axle - banks * at.x;
            let at = if self.kind.class == Class::Scooter { at.with_x(0.0) } else { at };
            let raised = self.leans.x * at.z + self.leans.y * at.x;
            (at + Vec3::Y * (lifted - raised), self.rolled, if index < 2 { self.steered } else { 0.0 })
        })
    }

    pub fn rolling(&self) -> Rolling {
        let ahead = self.ahead();
        Rolling {
            key: self.key,
            place: self.flat(),
            level: self.now.0.y - self.kind.ride(),
            velocity: ahead * self.speed,
            ahead,
            half: vec2(self.kind.body.x, self.kind.body.z),
            turns: -self.steered.tan() * self.speed / self.kind.wheelbase(),
            minds: true,
        }
    }

    /// From its frame into the world, `share` of the way from the last step to this one.
    pub fn shown(&self, share: f32) -> Mat4 {
        let ((a, p), (b, q)) = (self.before, self.now);
        Mat4::from_rotation_translation(p.slerp(q, share).normalize(), a.lerp(b, share))
    }

    /// The same as it is drawn: a scooter leans around the line on which its wheels stand.
    pub fn drawn(&self, share: f32) -> Mat4 {
        if self.kind.class != Class::Scooter {
            return self.shown(share);
        }
        let lean = Quat::from_rotation_z(self.tilts[0] + (self.tilts[1] - self.tilts[0]) * share);
        let road = Vec3::NEG_Y * self.kind.ride();
        self.shown(share) * Mat4::from_rotation_translation(lean, road - lean * road)
    }

    /// How hard it speeds up right now, in metres a second, every second, and how far its
    /// front wheels are turned to the left.
    pub fn pushes(&self) -> f32 {
        self.pushes
    }

    pub fn steered(&self) -> f32 {
        self.steered
    }

    pub fn body(&self) -> Option<RigidBodyHandle> {
        self.body
    }

    /// The place at its wheel. A scooter has none.
    pub fn seat(&self, share: f32) -> Option<Seat> {
        seat_of(self.key, self.kind, &self.damage, self.shown(share), self.steered).filter(|_| self.kind.class == Class::Car)
    }

    /// The places on a scooter for whoever rides it, and for somebody behind them.
    pub fn saddle(&self, share: f32) -> Option<Saddle> {
        let frames = [self.drawn(share), self.shown(share)];
        saddle_of(self.key, self.kind, &self.damage, frames, self.steered, [self.speed, self.pushes], self.hired.is_some())
    }

    pub fn pose(&self, make: &Make, share: f32, drawn: &mut dyn FnMut(u32, Mat4) -> Mat4) -> CarPose {
        let now = self.drawn(share);
        let brakes = self.wants < -0.4 || self.speed < 0.05;
        let blinks = self.blinks(self.clock);
        CarPose {
            key: self.key,
            model: make.model,
            paint: self.paint,
            now,
            before: drawn(self.key, now),
            parts: parts_of(self.kind, &self.damage, self.wheels()),
            dents: self.damage.dents.clone(),
            lamps: [1.0, f32::from(brakes), 0.0, blinks],
            shades: 1.0,
            // One should see who drives, and who rides along.
            clear: f32::from(self.hired.is_some()),
            burnt: Vec2::ZERO,
            siren: 0.0,
        }
    }

    pub fn tell(&self) -> String {
        let (at, way) = (self.now.0, self.ahead());
        let heading = way.x.atan2(-way.y);
        let Self { key, speed, waits, wants, why, .. } = self;
        let half = self.kind.body;
        format!("{key},{:.2},{:.2},{:.2},{heading:.2},{speed:.2},{why},{waits:.1},{wants:.2},{:.2},{:.2}", at.x, at.y, at.z, half.x, half.z)
    }
}

impl From<&Vehicle> for Thing {
    fn from(it: &Vehicle) -> Self {
        let ahead = it.ahead();
        Self {
            place: it.flat(),
            level: it.now.0.y - it.kind.ride(),
            ahead,
            half: vec2(it.kind.body.x, it.kind.body.z),
            velocity: ahead * it.speed,
            rests: it.parks(),
            person: false,
            crosses: false,
            guest: false,
        }
    }
}
