//! Parts that have come off cars. They tumble, lie around for a while and are gone.

use std::f32::consts::FRAC_PI_2;

use glam::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::prelude::*;
use studio_assets::cars::{CarPose, Dents, PartPose, Role};

use crate::car::Car;
use crate::crash::Motion;
use crate::fire::Flame;
use crate::land::{Surroundings, is_litter, kind};
use crate::math::{from_physics, from_pose, pose, to_physics};

/// A part that has just hit something.
#[derive(Clone, Copy, Debug)]
pub struct Landed {
    pub at: Vec3,
    /// By how many metres a second that changed its way.
    pub hard: f32,
    pub mass: f32,
    pub plastic: bool,
}

/// So many lie around at most, for so many seconds each: enough for a row of cars that explode.
const MOST: usize = 42;
const LASTS: f32 = 45.0;
/// A jolt of so many metres a second is a hit.
const HITS: f32 = 0.9;
/// Whoever walks kicks aside whatever is so close to the middle between their feet, up to so high above their soles, in
/// metres, if they go so fast at least, in metres a second. It goes so many times as fast as they do then, but no faster than
/// this, half as fast if it weighs so many kilograms, and leaves the ground with this part of it.
const KICKS: (f32, f32, f32) = (0.32, 0.25, 0.3);
const FLIES: (f32, f32) = (1.3, 4.5);
const HEAVY: f32 = 12.0;
const HOPS: f32 = 0.35;

pub struct Loose {
    key: u32,
    body: RigidBodyHandle,
    model: usize,
    paint: [u8; 3],
    burnt: f32,
    /// Which part of the car it was, and how many there are.
    part: usize,
    parts: usize,
    /// How it was bent when it came off.
    dents: Dents,
    /// Its middle in the car's frame.
    middle: Vec3,
    before: (Vec3, Quat),
    now: (Vec3, Quat),
    left: f32,
    mass: f32,
    plastic: bool,
    velocity: Vec3,
    /// Seconds since it last hit something.
    rest: f32,
    /// For so many seconds it burns.
    burns: f32,
    half: Vec3,
}

/// Nothing that lies around stops whoever walks there: they kick it aside, whose soles are there and who go that fast.
pub(crate) fn kick(around: &mut Surroundings, feet: Vec3, velocity: Vec2) {
    let (wide, high, slowest) = KICKS;
    let speed = velocity.length();
    if speed < slowest {
        return;
    }
    let way = velocity / speed;
    let lies = |_: ColliderHandle, it: &Collider| is_litter(it);
    let queries = around.world.query_pipeline_with_filter(QueryFilter::only_dynamic().predicate(&lies));
    let (place, legs) = (Pose::from_translation(to_physics(feet + Vec3::Y * 0.5 * high)), Cylinder::new(0.5 * high, wide));
    let kicked = queries.intersect_shape(place, &legs).filter_map(|(_, it)| {
        let closest = from_physics(it.shape().project_point(it.position(), to_physics(feet + Vec3::Y * 0.05), true).point);
        let away = vec2(closest.x - feet.x, closest.z - feet.z);
        // What they have passed stays where it is.
        (away.dot(way) > -0.05).then_some((it.parent()?, (way + 0.6 * away.normalize_or_zero()).normalize_or(way)))
    });
    for (body, out) in kicked.collect::<Vec<_>>() {
        let Some(body) = around.world.bodies.get_mut(body) else { continue };
        let (goes, wanted) = (from_physics(body.linvel()), (FLIES.0 * speed).min(FLIES.1) / (1.0 + body.mass() / HEAVY));
        let faster = wanted - vec2(goes.x, goes.z).dot(out);
        if faster > 0.0 {
            body.set_linvel(to_physics(goes + vec3(out.x, HOPS, out.y) * faster), true);
        }
    }
}

/// All that lies around.
#[derive(Default)]
pub struct Litter {
    lies: Vec<Loose>,
    count: u32,
    /// What has hit something in the last step.
    pub landed: Vec<Landed>,
}

impl Litter {
    /// Lets a part of a car fall, which moved like this before it came off.
    pub fn drop(&mut self, around: &mut Surroundings, car: &Car, part: usize, moves: &Motion) {
        let it = car.damage.parts[part];
        let middle = it.middle() + car.damage.dents.at(it.middle()).truncate();
        let (place, turn) = car.now;
        // Away from the car, and a little into the air.
        let out = turn * (middle * Vec3::new(1.0, 0.0, 1.0)).normalize_or(Vec3::Y);
        let velocity = 0.75 * moves.at(place + turn * middle) + out * 1.3 + Vec3::Y * 1.6;
        let spin = turn * Vec3::new(1.7, 2.3, if middle.x > 0.0 { -2.6 } else { 2.6 });
        self.fling(around, car, part, (velocity, spin));
    }

    /// The same with a speed of its own, in metres a second, and turning like that.
    pub fn fling(&mut self, around: &mut Surroundings, car: &Car, part: usize, (velocity, spin): (Vec3, Vec3)) {
        let it = car.damage.parts[part];
        let dents = car.damage.dents.clone();
        let middle = it.middle() + dents.at(it.middle()).truncate();
        let (_, swung, shifted) = car.damage.moved(part).to_scale_rotation_translation();
        let (place, turn) = car.now;
        let now = (place + turn * (shifted + swung * middle), turn * swung);
        let half = (0.5 * (it.high - it.low)).max(Vec3::splat(0.02));
        let rolls = matches!(it.role, Role::Wheel(_));
        let mass = match it.role {
            Role::Door => 24.0,
            Role::Bonnet | Role::Boot | Role::Flap => 14.0,
            Role::FrontBumper | Role::BackBumper => 7.0,
            Role::Wheel(_) => 17.0,
            Role::Rotor => 60.0,
            _ => 1.2,
        };
        let body = RigidBodyBuilder::dynamic()
            .pose(pose(now.0, now.1))
            .linvel(to_physics(velocity))
            .angvel(to_physics(spin))
            .angular_damping(if rolls { 0.25 } else { 0.6 })
            .linear_damping(0.05);
        let collider = if rolls {
            // It lies on its side as the physics makes it.
            ColliderBuilder::cylinder(half.x, half.y).rotation(Vector::new(0.0, 0.0, FRAC_PI_2))
        } else if it.role == Role::Rotor {
            // There is much air between the blades of a helicopter.
            ColliderBuilder::cuboid(0.4 * half.x, half.y.max(0.05), 0.4 * half.z)
        } else {
            ColliderBuilder::cuboid(half.x, half.y, half.z)
        };
        let collider = collider
            .mass(mass)
            .friction(if rolls { 0.9 } else { 0.6 })
            .restitution(if rolls { 0.45 } else { 0.25 })
            .user_data(kind::LOOSE)
            // It begins inside the car, so cars don't push it.
            .collision_groups(InteractionGroups::new(Group::GROUP_2, !Group::GROUP_3, InteractionTestMode::And));
        let (body, _) = around.world.insert(body, collider);
        self.count += 1;
        self.lies.push(Loose {
            // Cars count from 1.
            key: 0x1000_0000 + self.count,
            body,
            model: car.model,
            paint: car.paint,
            burnt: car.fire.burnt()[0],
            part,
            parts: car.damage.parts.len(),
            dents,
            middle: it.middle(),
            before: now,
            now,
            left: LASTS,
            mass,
            plastic: matches!(it.role, Role::FrontBumper | Role::BackBumper | Role::Mirror | Role::Wheel(_)),
            velocity,
            rest: 0.0,
            burns: 0.0,
            half,
        });
        if self.lies.len() > MOST {
            let old = self.lies.remove(0);
            around.world.remove_body(old.body);
        }
    }

    /// Whatever has come off last burns for so many seconds.
    pub fn light(&mut self, seconds: f32) {
        self.lies.iter_mut().rev().take(1).for_each(|it| it.burns = seconds);
    }

    /// The flames on them, between the last two steps.
    pub fn flames(&self, share: f32) -> impl Iterator<Item = Flame> {
        self.lies.iter().filter(|it| it.burns > 0.0).map(move |it| {
            let high = 0.30 * (it.burns / 1.5).min(1.0) * (0.5 + it.half.max_element()).min(1.0);
            let place = it.before.0.lerp(it.now.0, share);
            let (along, across) = (it.now.1 * Vec3::Z * 0.7 * it.half.z, it.now.1 * Vec3::X * 0.7 * it.half.x);
            // Each has a number of its own, far from those of the cars.
            let key = 0x0080_0000 + 4 * (it.key & 0xf_ffff);
            Flame { key, place, along, across, velocity: it.velocity, high, smoke: 0.35 * high, dark: 1.0, tall: 0.0, loud: 0.0 }
        })
    }

    /// After the world has moved on.
    pub fn settle(&mut self, around: &mut Surroundings, dt: f32) {
        self.landed.clear();
        for it in &mut self.lies {
            it.before = it.now;
            it.rest += dt;
            if let Some(body) = around.world.bodies.get(it.body) {
                it.now = from_pose(body.position());
                let velocity = from_physics(body.linvel());
                let hard = (velocity - it.velocity + Vec3::Y * 9.81 * dt).length();
                it.velocity = velocity;
                if hard > HITS && it.rest > 0.09 {
                    it.rest = 0.0;
                    self.landed.push(Landed { at: it.now.0, hard, mass: it.mass, plastic: it.plastic });
                }
            }
            it.left -= dt;
            it.burns -= dt;
            // Whatever fell through the world is no longer needed.
            if it.now.0.y < around.land.ground(glam::vec2(it.now.0.x, it.now.0.z)) - 20.0 {
                it.left = 0.0;
            }
        }
        let gone = self.lies.extract_if(.., |it| it.left <= 0.0);
        for it in gone {
            around.world.remove_body(it.body);
        }
    }

    /// How they are drawn, between the last two steps. `drawn` tells where each of
    /// them was in the frame before.
    pub fn poses(&self, share: f32, drawn: &mut dyn FnMut(u32, Mat4) -> Mat4) -> Vec<CarPose> {
        let pose = |it: &Loose| {
            let ((a, p), (b, q)) = (it.before, it.now);
            let place = Mat4::from_rotation_translation(p.slerp(q, share).normalize(), a.lerp(b, share));
            let bent = it.middle + it.dents.at(it.middle).truncate();
            let now = place * Mat4::from_translation(-bent);
            let mut parts = vec![None; it.parts];
            parts[it.part] = Some(PartPose { moved: Mat4::IDENTITY, broken: 0.0, fold: 0.0 });
            CarPose {
                key: it.key,
                model: it.model,
                paint: it.paint,
                now,
                before: drawn(it.key, now),
                parts,
                dents: it.dents.clone(),
                lamps: [0.0; 4],
                shades: 0.0,
                clear: 0.0,
                burnt: Vec2::new(it.burnt, 0.0),
                siren: 0.0,
            }
        };
        self.lies.iter().map(pose).collect()
    }
}
