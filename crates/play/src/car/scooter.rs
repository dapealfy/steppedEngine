//! A scooter. For the physics it has four wheels, so that it never falls over by itself.
//! What one sees of it leans into bends, and onto its stand once nobody rides it.

use glam::{Mat4, Quat, Vec3};
use studio_assets::cars::Role;

use super::Car;
use crate::damage::Damage;
use crate::door::ease;
use crate::kinds::Kind;
use crate::land::Surroundings;
use crate::math::{pose, smoothing, to_physics};

/// How far it leans at most in a bend, and how much of the lean that would balance it there.
/// Bends are tighter here than anybody would ride them, and nobody lies down on the road for
/// them: they sit almost upright.
const MOST: f32 = 0.21;
const BALANCED: f32 = 0.5;
/// How far it leans onto the foot of whoever stops on it, and onto its stand, in radians.
const FOOT: f32 = 0.055;
const STAND: f32 = 0.15;
/// How long it takes to lean over, in seconds.
const TIPS: f32 = 0.17;
/// Faster than this the feet of whoever rides it are on its floor, in metres a second.
pub const ROLLS: [f32; 2] = [0.6, 1.9];
/// Whoever rides it holds it upright this firmly, and so does what they do about its
/// swinging, in every second.
pub const UPRIGHT: [f32; 2] = [34.0, 5.0];
/// Once somebody has been thrown off, it falls over at so many radians a second until its up
/// points no higher than that. There it stays. If something holds it up for longer than so many
/// seconds, it leans there.
const FALLS: f32 = 5.0;
pub const TOPPLES: (f32, f32) = (3.2, 0.35);

impl Car {
    /// How far a scooter leans after a step of the physics in which it turned to the left at
    /// `yaw` radians a second. To the right is positive.
    pub(super) fn lean(&mut self, yaw: f32, dt: f32) {
        let roll = (self.now.1 * Vec3::X).y.clamp(-1.0, 1.0).asin();
        let goal = if self.ridden { leaning(self.speed, -yaw) } else { -STAND };
        // Its four wheels lean with the road, but it does not. Once it is pushed over, it lies.
        let stands = if std::mem::take(&mut self.in_hands) { 0.0 } else { 1.0 - ease(0.5, 0.9, roll.abs()) };
        self.leans[0] = self.leans[1];
        self.leans[1] += ((goal - roll) * stands - self.leans[1]) * smoothing(dt, TIPS);
    }

    /// Nobody holds it any more, so that it falls over to the side to which it leans already.
    /// That is 1 for its left one.
    pub fn topple(&mut self) -> f32 {
        self.falls = if self.leans[1] - (self.now.1 * Vec3::X).y < 0.0 { FALLS } else { -FALLS };
        -self.falls.signum()
    }

    /// The same, but something pushes it over to its left, or else to its right.
    pub fn topple_to(&mut self, left: bool) {
        self.falls = if left { -FALLS } else { FALLS };
    }

    /// Somebody holds it in their hands there, and turned like that.
    pub fn hold_at(&mut self, around: &mut Surroundings, now: (Vec3, Quat)) {
        if let Some(body) = around.world.bodies.get_mut(self.body) {
            body.set_position(pose(now.0, now.1), true);
            body.set_linvel(to_physics(Vec3::ZERO), true);
            body.set_angvel(to_physics(Vec3::ZERO), true);
        }
        (self.now, self.falls, self.in_hands) = (now, 0.0, true);
    }

    /// Where it is drawn between the last two steps: a scooter leans around the line on which
    /// its wheels stand.
    pub fn drawn(&self, share: f32) -> (Vec3, Quat) {
        let (place, turn) = self.shown(share);
        let lean = Quat::from_rotation_z(self.leans[0] + (self.leans[1] - self.leans[0]) * share);
        let road = Vec3::NEG_Y * self.kind.ride();
        (place + turn * (road - lean * road), turn * lean)
    }
}

/// How far to the right whoever rides one leans with it, who turns to the right at `yaw`
/// radians a second: into the bend, and onto one foot once it stands.
pub fn leaning(speed: f32, yaw: f32) -> f32 {
    let bend = MOST * (BALANCED * (speed * yaw / 9.81).atan() / MOST).tanh();
    let rolls = ease(ROLLS[0], ROLLS[1], speed.abs());
    bend * rolls - FOOT * (1.0 - rolls)
}

/// Turns its handlebars, its fork and what is on them to the left by so many radians.
pub fn turned(kind: &Kind, damage: &Damage, steered: f32) -> Mat4 {
    let axis = damage.parts.iter().find(|it| it.role == Role::SteeringWheel).map_or(Vec3::NEG_Y, |it| it.axis);
    Mat4::from_translation(kind.fork) * Mat4::from_quat(Quat::from_axis_angle(axis, -steered)) * Mat4::from_translation(-kind.fork)
}

#[cfg(test)]
mod tests {
    use studio_assets::cars::Class;

    use super::super::tests::{Faults, all, flat, run};
    use super::*;
    use crate::car::Pedals;

    /// How far it leans to the right as it is drawn, in degrees.
    fn leans(it: &Car) -> f32 {
        (it.drawn(1.0).1 * Vec3::X).y.asin().to_degrees()
    }

    #[test]
    fn it_leans_into_bends_and_onto_its_stand() {
        let Some(make) = all(&[Class::Scooter]).into_iter().next() else { return };
        let mut faults = Faults::default();
        let mut around = flat();
        let mut it = Car::new(&mut around, &make, Vec3::ZERO, 0.0, [200; 3]);
        run(&mut around, &mut it, Pedals { handbrake: true, ..Pedals::default() }, 2.0);
        let parked = leans(&it);
        faults.unless((-11.0..-6.0).contains(&parked), || format!("parked it leans by {parked}°"));
        let wheel = it.now.0.y + it.wheels()[0].0.y - make.kind.wheel_radius;
        faults.unless(wheel.abs() < 0.03, || format!("its front wheel is {wheel} m above the road"));
        it.ridden = true;
        run(&mut around, &mut it, Pedals { throttle: 1.0, ..Pedals::default() }, 4.0);
        let (fast, straight) = (it.speed, leans(&it));
        faults.unless(fast > 11.0, || format!("after 4 s it only goes {fast} m/s"));
        faults.unless(straight.abs() < 1.5, || format!("straight ahead it leans by {straight}°"));
        for (steer, way) in [(1.0, "right"), (-1.0, "left")] {
            let from = it.heading();
            run(&mut around, &mut it, Pedals { throttle: 0.5, steer, ..Pedals::default() }, 1.2);
            let turned = crate::math::turn_between(from, it.heading()).to_degrees() * steer;
            let (leant, body) = (leans(&it) * steer, (it.now.1 * Vec3::X).y.asin().to_degrees());
            println!("to the {way}: {turned:.0}° in 1.2 s at {:.1} m/s, leans by {leant:.0}°, its body by {body:.1}°", it.speed);
            faults.unless(turned > 40.0, || format!("to the {way} it only turns by {turned}°"));
            faults.unless((6.0..13.0).contains(&leant), || format!("to the {way} it leans by {leant}°"));
            faults.unless(body.abs() < 8.0, || format!("its body tips by {body}°"));
        }
        run(&mut around, &mut it, Pedals { throttle: 1.0, ..Pedals::default() }, 1.0);
        let bars = it.parts().into_iter().zip(it.damage.parts.iter()).find(|it| it.1.role == Role::SteeringWheel);
        faults.unless(bars.is_some_and(|it| it.0.is_some()), || "it has lost its handlebars".into());
        run(&mut around, &mut it, Pedals { brake: 1.0, ..Pedals::default() }, 4.0);
        let stops = leans(&it);
        faults.unless(it.speed < 0.5 && (-6.0..0.0).contains(&stops), || format!("it stops at {} m/s, leaning by {stops}°", it.speed));
    }
}
