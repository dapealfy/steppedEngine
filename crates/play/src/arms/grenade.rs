//! A grenade that he has thrown: it flies in a bow to where he aims, bounces and rolls as the physics has it, and
//! explodes a few seconds after it has left his hand. Whoever sees it lie there runs.

use glam::{Mat4, Quat, Vec3};
use rapier3d::prelude::*;
use studio_town::{Mesh, Prop};

use super::Arm;
use crate::land::kind;
use crate::math::{from_physics, from_pose, pose, to_physics};
use crate::{Play, STEP};

/// Seconds from his hand until it explodes, and how strong that is next to a car.
const FUSE: f32 = 3.4;
const STRONG: f32 = 0.55;
/// How far he throws at most, how fast it flies along the ground for that and leaves his hand at most, in metres and
/// metres a second, and for how many seconds it is in the air at least and at most.
const REACHES: f32 = 30.0;
const FLIES: f32 = 13.0;
const FASTEST: f32 = 19.0;
const TAKES: (f32, f32) = (0.45, 1.9);
/// How thick it is, in metres from its middle.
const ROUND: f32 = 0.032;
/// It is heard when it loses so many metres a second at once, and only once in so many seconds.
const RINGS: (f32, f32) = (1.2, 0.12);
/// From so close people see it lie there, in metres.
const SEEN: f32 = 9.0;

/// One that is on its way.
pub(crate) struct Grenade {
    body: RigidBodyHandle,
    left: f32,
    before: (Vec3, Quat),
    now: (Vec3, Quat),
    velocity: Vec3,
    quiet: f32,
    seen: bool,
    drawn: Option<Mat4>,
}

/// How fast it has to leave his hand to come down at a place.
fn thrown(from: Vec3, to: Vec3) -> Vec3 {
    let by = (to - from).clamp_length_max(REACHES);
    let time = (by.with_y(0.0).length() / FLIES).clamp(TAKES.0, TAKES.1);
    (by / time + Vec3::Y * 0.5 * 9.81 * time).clamp_length_max(FASTEST)
}

impl Play {
    /// It leaves his hand there, and flies to where he aims.
    pub(super) fn lets_fly(&mut self, hand: Vec3, target: Vec3) {
        if !self.pocket.arsenal.fires(Arm::Nanas) {
            return;
        }
        let mut wild = || self.splasher.between(-1.0, 1.0);
        let spin = Vec3::new(9.0 + 2.0 * wild(), 3.0 * wild(), 7.0 * wild());
        let velocity = thrown(hand, target) + 0.6 * self.person.velocity.with_y(0.0);
        let now = (hand, Quat::from_scaled_axis(0.2 * spin));
        let body = RigidBodyBuilder::dynamic()
            .pose(pose(now.0, now.1))
            .linvel(to_physics(velocity))
            .angvel(to_physics(spin))
            .angular_damping(1.6)
            .linear_damping(0.05)
            .ccd_enabled(true);
        // It is not quite round, so it does not roll for long.
        let collider = ColliderBuilder::round_cuboid(0.6 * ROUND, 0.8 * ROUND, 0.6 * ROUND, 0.4 * ROUND)
            .mass(0.4)
            .friction(0.9)
            .restitution(0.36)
            .user_data(kind::LOOSE)
            .collision_groups(InteractionGroups::new(Group::GROUP_2, Group::ALL, InteractionTestMode::And));
        let (body, _) = self.around.world.insert(body, collider);
        self.grenades.push(Grenade { body, left: FUSE, before: now, now, velocity, quiet: 0.0, seen: false, drawn: None });
    }

    /// After the physics has moved on: they fly on, and explode once their time is over.
    pub(crate) fn tend_grenades(&mut self) {
        for mut it in std::mem::take(&mut self.grenades) {
            let Some(body) = self.around.world.bodies.get_mut(it.body) else { continue };
            (it.before, it.now) = (it.now, from_pose(body.position()));
            let velocity = from_physics(body.linvel());
            let place = it.now.0;
            // In water it sinks.
            if self.around.land.water_around(place).is_some_and(|level| place.y < level) {
                body.set_linvel(to_physics((velocity * 0.90).with_y((velocity.y * 0.9).max(-0.9))), true);
            }
            let rings = (velocity - it.velocity + Vec3::Y * 9.81 * STEP).length();
            (it.velocity, it.left, it.quiet) = (velocity, it.left - STEP, it.quiet - STEP);
            if rings > RINGS.0 && it.quiet <= 0.0 {
                it.quiet = RINGS.1;
                self.hears_it_bounce(place, rings);
            }
            if it.left <= 0.0 {
                self.around.world.remove_body(it.body);
                let player = self.player();
                if let Some(streets) = &mut self.streets {
                    streets.sees_a_blast(&self.around, place, &player);
                }
                self.blow_up(place + Vec3::Y * 0.15, STRONG);
                if let Some(streets) = &mut self.streets {
                    streets.hears_shots(&self.around, place, place);
                }
                continue;
            }
            if !it.seen && it.left < FUSE - 0.9 && velocity.length() < 6.0 {
                it.seen = true;
                self.streets.iter_mut().for_each(|streets| streets.sees_a_grenade(&self.around, place, SEEN));
            }
            self.grenades.push(it);
        }
    }

    pub(crate) fn show_grenades(&mut self, mesh: &mut Mesh, share: f32) {
        for it in &mut self.grenades {
            let place = it.before.0.lerp(it.now.0, share);
            let now = Mat4::from_rotation_translation(it.before.1.slerp(it.now.1, share), place);
            mesh.prop(Prop::Nanas, now, it.drawn.replace(now).unwrap_or(now));
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::vec3;

    use super::*;

    /// Where it is after so many seconds in the air.
    fn after(from: Vec3, velocity: Vec3, seconds: f32) -> Vec3 {
        from + velocity * seconds - Vec3::Y * 0.5 * 9.81 * seconds * seconds
    }

    #[test]
    fn it_comes_down_where_he_aims() {
        let hand = vec3(0.0, 1.8, 0.0);
        for to in [vec3(6.0, 0.0, 2.0), vec3(-14.0, 0.0, 9.0), vec3(8.0, 4.0, 0.0), vec3(3.0, -5.0, 21.0)] {
            let velocity = thrown(hand, to);
            let time = ((to - hand).with_y(0.0).length() / FLIES).clamp(TAKES.0, TAKES.1);
            assert!(after(hand, velocity, time).distance(to) < 0.01, "{to}: {}", after(hand, velocity, time));
            assert!(velocity.length() < FASTEST);
        }
    }

    #[test]
    fn he_throws_no_further_than_he_can() {
        let hand = vec3(0.0, 1.8, 0.0);
        let velocity = thrown(hand, vec3(200.0, 0.0, 0.0));
        let lands = (1..400).map(|it| after(hand, velocity, 0.01 * it as f32)).find(|it| it.y < 0.0).unwrap();
        assert!((22.0..36.0).contains(&lands.x), "it lands {} m away", lands.x);
    }
}
