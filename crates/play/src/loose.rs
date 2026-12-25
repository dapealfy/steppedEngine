//! Parts that have come off cars. They tumble, lie around for a while and are gone.

use glam::{Mat4, Quat, Vec3};
use rapier3d::prelude::*;
use studio_assets::cars::{CarPose, Dents, PartPose, Role};

use crate::car::Car;
use crate::crash::Motion;
use crate::land::{Surroundings, kind};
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

/// So many lie around at most, for so many seconds each.
const MOST: usize = 24;
const LASTS: f32 = 45.0;
/// A jolt of so many metres a second is a hit.
const HITS: f32 = 0.9;

pub struct Loose {
    key: u32,
    body: RigidBodyHandle,
    model: usize,
    paint: [u8; 3],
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
        let dents = car.damage.dents.clone();
        let middle = it.middle() + dents.at(it.middle()).truncate();
        let (_, swung, shifted) = car.damage.moved(part).to_scale_rotation_translation();
        let (place, turn) = car.now;
        let now = (place + turn * (shifted + swung * middle), turn * swung);
        let half = (0.5 * (it.high - it.low)).max(Vec3::splat(0.02));
        let mass = match it.role {
            Role::Door => 24.0,
            Role::Bonnet | Role::Boot | Role::Flap => 14.0,
            Role::FrontBumper | Role::BackBumper => 7.0,
            _ => 1.2,
        };
        // Away from the car, and a little into the air.
        let out = turn * (middle * Vec3::new(1.0, 0.0, 1.0)).normalize_or(Vec3::Y);
        let velocity = 0.75 * moves.at(now.0) + out * 1.3 + Vec3::Y * 1.6;
        let spin = turn * Vec3::new(1.7, 2.3, if middle.x > 0.0 { -2.6 } else { 2.6 });
        let body = RigidBodyBuilder::dynamic()
            .pose(pose(now.0, now.1))
            .linvel(to_physics(velocity))
            .angvel(to_physics(spin))
            .angular_damping(0.6)
            .linear_damping(0.05);
        let collider = ColliderBuilder::cuboid(half.x, half.y, half.z)
            .mass(mass)
            .friction(0.6)
            .restitution(0.25)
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
            part,
            parts: car.damage.parts.len(),
            dents,
            middle: it.middle(),
            before: now,
            now,
            left: LASTS,
            mass,
            plastic: matches!(it.role, Role::FrontBumper | Role::BackBumper | Role::Mirror),
            velocity,
            rest: 0.0,
        });
        if self.lies.len() > MOST {
            let old = self.lies.remove(0);
            around.world.remove_body(old.body);
        }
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
            }
        };
        self.lies.iter().map(pose).collect()
    }
}
