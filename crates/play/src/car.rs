//! Cars to drive: Rapier's ray-cast vehicle, with suspension, brakes, a
//! handbrake, a reverse gear and steering that turns as far as the tyres can
//! hold at each speed. What sets one make apart from another is in kinds.rs. A
//! scooter drives like a car, a boat in its own way, and a helicopter flies.
//!
//! The car counts in its own frame: z ahead, y up and x to the left.

mod aircraft;
mod boat;
mod scooter;

use std::f32::consts::PI;
use std::sync::Arc;

use glam::{EulerRot, Mat4, Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::control::{DynamicRayCastVehicleController, WheelTuning};
use rapier3d::prelude::*;
use studio_assets::cars::{Class, Part, PartPose, Role};

use crate::crash::Motion;
use crate::damage::{Damage, Hold};
use crate::fire::{FLAT, Fire};
use crate::kinds::{Kind, LOCK, Make, Relief, SETTLED};
use crate::land::{Surroundings, kind};
use crate::math::{approach, from_physics, from_pose, pose, smoothing, to_physics};
use crate::rolling::{Rolling, Tread};
use crate::water::{self, Soaked, Splasher};

pub use aircraft::{Flight, ROTOR, TAIL};
pub use boat::HELM;
pub use scooter::{ROLLS, leaning, turned};

/// How far springs reach down with nothing on them, in metres.
const SUSPENSION: f32 = 0.3;
/// How stiff they are, for every kilogram of the car. Pressed together further than
/// `FIRM` metres they get up to twice as stiff, before they end at `ENDS`.
const SPRINGS: f32 = 27.0;
const FIRM: f32 = 0.12;
const ENDS: f32 = 0.2;
/// Backwards every car pushes less, and stays slow.
pub(crate) const REVERSE_PUSH: f32 = 0.57;
const TOP_REVERSE: f32 = 7.0;
/// Of the brakes, front and back, and of the handbrake on each back wheel, in
/// newtons for every kilogram of the car.
const BRAKE: [f32; 2] = [2.64, 1.55];
const HANDBRAKE: f32 = 3.2;
/// Of each wheel while they are all held fast.
const HOLDS: f32 = 2.1;
/// Of the air, and of the tyres rolling.
const DRAG: f32 = 0.38;
const ROLLING: f32 = 160.0;
/// Of a bent wheel in its arch, at most, for every kilogram of the car.
const RUBS: f32 = 0.35;
/// How well the back tyres hold with the handbrake on.
const SLIDING: f32 = 0.9;
/// Tyres give way to the side a little before they hold, more so at speed.
const SOFT: f32 = 0.45;
/// From where on less is added to the lean of a car in a bend, and where that ends, as
/// sines of the angle.
const MOST_LEAN: [f32; 2] = [0.09, 0.15];
/// How much of what a turned front wheel takes from the speed the throttle gives back.
const PULLS: f32 = 0.5;
/// How fast a spin that nobody asked for dies down, in every second.
const STEADIES: f32 = 3.0;
/// A wheel is drawn higher by this at most while it climbs over somebody, in metres. The
/// arch above it has no more room.
const CLIMBS: f32 = 0.12;
/// Whatever is parked and slower than this, in metres a second, stays where it is, unless
/// something moves it so many metres. It is back there after so many seconds.
const CREEPS: f32 = 0.12;
const STAYS: f32 = 0.05;
const STEADY: f32 = 0.25;
/// Once it goes no faster than this, in metres a second, whatever has rolled on without a driver
/// is held again, and so many metres away from whoever left it: beyond that there is soon no ground.
const ROLLS_OUT: f32 = 0.7;
const ROLLS_TO: f32 = 110.0;
/// How much further the steering wheel turns than the wheels. Real ones turn further
/// than any key could turn them in time.
pub const GEARED: f32 = 4.5;

/// What the driver does, each from 0 to 1, and the steering from -1 for left to 1 for right.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pedals {
    pub throttle: f32,
    pub brake: f32,
    pub steer: f32,
    pub handbrake: bool,
    /// All four wheels are held fast, whichever way something pushes the car: its driver
    /// stands on the brake, or it is parked in gear.
    pub holds: bool,
    /// Steering that follows a stick at once, or keys that turn the wheel bit by bit.
    pub smooth_steering: bool,
    /// Whether somebody flies it, if it is a helicopter, and whether they want it to rise, which is
    /// 1, or to sink, which is -1.
    pub flies: bool,
    pub lift: f32,
}

impl Pedals {
    /// Of a car that stands, and has to stay where it is.
    pub fn held() -> Self {
        Self { handbrake: true, holds: true, ..Self::default() }
    }
}

pub struct Car {
    /// The same number for the same car, for as long as it is there.
    pub key: u32,
    pub kind: &'static Kind,
    pub body: RigidBodyHandle,
    pub collider: ColliderHandle,
    /// Which model it is, in the order in which the renderer has them.
    pub model: usize,
    pub damage: Damage,
    /// Whether it burns, and how far that has got.
    pub fire: Fire,
    /// Litres in its tank.
    pub fuel: f32,
    /// How far its shape is pushed in at the front and at the back.
    crushed: [f32; 2],
    vehicle: DynamicRayCastVehicleController,
    pub paint: [u8; 3],
    /// Where the body is, at the last two steps.
    pub before: (Vec3, Quat),
    pub now: (Vec3, Quat),
    /// How far the steering wheel is turned, from -1 to 1.
    steering: f32,
    reverse: bool,
    /// The brake is down.
    braking: bool,
    /// How long the car has stood still with the brake down.
    waiting: f32,
    /// Where it has been parked, as long as it stands there.
    parked: Option<Vec3>,
    /// Metres a second ahead, negative backwards.
    pub speed: f32,
    /// How much of it is under water.
    pub soaked: Soaked,
    /// How much it shades the ground below: less and less once it takes off.
    pub shades: f32,
    /// Rapier works out the mass of a new body in its first step. Until then
    /// a wheel that touches would divide by nothing.
    fresh: bool,
    /// The wheels have felt the ground.
    stood: bool,
    /// How far each wheel is lifted by somebody whom it rolls over, in metres.
    pub(crate) climbs: [f32; 4],
    /// Somebody is on it, who holds a scooter upright and keeps a boat from lying at anchor.
    pub(crate) ridden: bool,
    /// Nobody gets into it, and how bright its lamps are while nobody drives it.
    pub(crate) locked: bool,
    pub(crate) lit: f32,
    /// How far a scooter leans to the right at the last two steps, in radians.
    pub(crate) leans: [f32; 2],
    /// For how many seconds more it falls over, to its right if that is above zero and to its
    /// left if it is below.
    falls: f32,
    /// Somebody has held a scooter in their hands in the last step.
    in_hands: bool,
    /// Whoever drove it has jumped out, and nobody holds its wheels for so many seconds more.
    pub(crate) rolls: f32,
    /// How high the water stood where it carries a boat, at the last step.
    levels: [Option<f32>; boat::COLUMNS],
    /// How a helicopter flies.
    pub flight: Flight,
    /// What one can stand on of it, and whether the player does.
    pub(crate) relief: Arc<Relief>,
    pub(crate) carries_him: bool,
}

/// How a car moves that was on its way before the physics took it over.
#[derive(Clone, Copy, Debug)]
pub struct Going {
    pub place: Vec3,
    pub turn: Quat,
    pub velocity: Vec3,
    pub spin: Vec3,
    /// How far its wheels have rolled, and how far the front ones are steered.
    pub rolled: f32,
    pub steered: f32,
    /// How far a scooter leans to the right, in radians.
    pub leans: f32,
}

impl Car {
    /// Puts a car on the ground at `place`, facing `heading`.
    pub fn new(around: &mut Surroundings, make: &Make, place: Vec3, heading: f32, paint: [u8; 3]) -> Self {
        let kind = make.kind;
        let turn = Quat::from_rotation_y(PI - heading);
        let middle = place + Vec3::Y * (kind.ride() + 0.1);
        let body = RigidBodyBuilder::dynamic()
            .pose(pose(middle, turn))
            .additional_mass_properties(MassProperties::new(
                to_physics(kind.balance),
                kind.mass,
                to_physics(kind.inertia()),
            ))
            .angular_damping(0.4)
            .ccd_enabled(true)
            .can_sleep(false);
        // Crumpled metal springs back a little. Boats slide onto a beach.
        let boat = kind.class == Class::Boat;
        let collider = ColliderBuilder::new(shape_of(kind, [0.0; 2]))
            .density(0.0)
            .friction(if boat { 0.16 } else if kind.class == Class::Aircraft { 0.55 } else { 0.4 })
            // What has fallen off it does not touch it again.
            .collision_groups(InteractionGroups::new(Group::GROUP_3, Group::ALL, InteractionTestMode::And))
            .restitution(0.12)
            .restitution_combine_rule(CoefficientCombineRule::Max);
        let (body, collider) = around.world.insert(body, collider);
        around.world.insert_collider(hull_of(kind), Some(body));
        if let Some(floats) = boat::floats_of(kind) {
            around.world.insert_collider(floats, Some(body));
        }

        let mut vehicle = DynamicRayCastVehicleController::new(body);
        vehicle.index_up_axis = 1;
        vehicle.index_forward_axis = 2;
        let tuning = WheelTuning {
            suspension_stiffness: SPRINGS,
            suspension_compression: 2.3,
            suspension_damping: 2.9,
            max_suspension_travel: ENDS,
            side_friction_stiffness: 1.0,
            friction_slip: kind.grip[0],
            max_suspension_force: 20.0 * kind.mass,
        };
        for (index, hang) in kind.hangs().into_iter().enumerate() {
            vehicle.add_wheel(
                to_physics(hang),
                Vector::new(0.0, -1.0, 0.0),
                Vector::new(-1.0, 0.0, 0.0),
                SUSPENSION,
                kind.radius(index),
                &tuning,
            );
        }
        let now = (middle, turn);
        Self {
            key: 0,
            kind,
            body,
            collider,
            model: make.model,
            damage: Damage::none(kind, make.parts.clone()),
            fire: Fire::default(),
            fuel: crate::service::found(kind),
            crushed: [0.0; 2],
            vehicle,
            paint,
            before: now,
            now,
            steering: 0.0,
            reverse: false,
            braking: false,
            waiting: 0.0,
            parked: None,
            speed: 0.0,
            soaked: Soaked::default(),
            shades: 1.0,
            fresh: true,
            stood: false,
            climbs: [0.0; 4],
            ridden: false,
            locked: false,
            lit: 0.0,
            leans: [0.0; 2],
            falls: 0.0,
            in_hands: false,
            rolls: 0.0,
            levels: [None; boat::COLUMNS],
            flight: Flight::default(),
            relief: make.relief.clone(),
            carries_him: false,
        }
    }

    /// A car that is on its way already, right before the world moves on.
    pub fn going(around: &mut Surroundings, make: &Make, it: Going, paint: [u8; 3], damage: Damage) -> Self {
        let mut car = Self::new(around, make, it.place, 0.0, paint);
        car.now = (it.place, it.turn);
        car.before = car.now;
        car.damage = damage;
        car.speed = it.velocity.dot(it.turn * Vec3::Z);
        car.steering = (-it.steered / LOCK).clamp(-1.0, 1.0);
        car.leans = [it.leans; 2];
        // Whoever rides one of the traffic has it upright from the first moment on.
        (car.ridden, car.fresh) = (make.kind.class == Class::Scooter, false);
        if let Some(body) = around.world.bodies.get_mut(car.body) {
            body.set_position(pose(it.place, it.turn), true);
            body.set_linvel(to_physics(it.velocity), true);
            body.set_angvel(to_physics(it.spin), true);
        }
        for (index, wheel) in car.vehicle.wheels_mut().iter_mut().enumerate() {
            wheel.rotation = it.rolled;
            wheel.steering = if index < 2 { it.steered } else { 0.0 };
        }
        car.fit_shape(around);
        car
    }

    /// What happens to its pedals while nobody drives it: it is held fast, but not before one that
    /// somebody has jumped out of has rolled out, or is so far `away` from him that the ground soon
    /// ends there.
    pub fn left_alone(&mut self, away: f32, dt: f32) -> Pedals {
        let rolls = self.speed.abs() > ROLLS_OUT && away < ROLLS_TO;
        self.rolls = if rolls { (self.rolls - dt).max(0.0) } else { 0.0 };
        if self.rolls > 0.0 { Pedals::default() } else { Pedals::held() }
    }

    /// How others see it who have to mind it.
    pub fn rolling(&self, around: &Surroundings) -> Rolling {
        let (velocity, spin) = (around.world.bodies.get(self.body))
            .map_or((Vec3::ZERO, 0.0), |it| (from_physics(it.linvel()), it.angvel().y));
        let (place, turn) = self.now;
        let ahead = turn * Vec3::Z;
        Rolling {
            key: self.key,
            place: vec2(place.x, place.z),
            level: place.y - self.kind.ride(),
            velocity: vec2(velocity.x, velocity.z),
            ahead: vec2(ahead.x, ahead.z).normalize_or(Vec2::Y),
            half: vec2(self.kind.body.x, self.kind.body.z),
            // Clockwise seen from above is the negative way around up.
            turns: -spin,
            minds: false,
        }
    }

    /// What the water does to it in a step of the physics, after [`Car::drive`].
    pub fn swim(&mut self, around: &mut Surroundings, pedals: Pedals, splasher: &mut Splasher, clock: (f32, f32)) {
        if self.kind.class == Class::Boat {
            return self.sail(around, pedals, splasher, clock);
        }
        if self.kind.class == Class::Aircraft {
            self.blows_down(around, splasher, clock);
        }
        let push = if self.kind.class == Class::Aircraft {
            0.0
        } else if self.reverse {
            -0.6 * pedals.brake
        } else {
            pedals.throttle
        };
        let steering = -self.steering * LOCK;
        let mut soaked = self.soaked;
        water::swim(around, self, (push, steering), &mut soaked, splasher, clock);
        self.soaked = soaked;
    }

    /// One step of the physics, before the world moves on.
    pub fn drive(&mut self, around: &mut Surroundings, pedals: Pedals, dt: f32) {
        if std::mem::take(&mut self.fresh) {
            return;
        }
        if self.kind.class == Class::Boat {
            return self.steer_boat(around, pedals, dt);
        }
        if self.kind.class == Class::Aircraft {
            return self.fly(around, pedals, dt);
        }
        let world = &mut around.world;
        let body = &world.bodies[self.body];
        let (place, turn) = from_pose(body.position());
        let wet = if around.wetness > 0.0 && around.land.roads.tunnel_at(place).is_none() {
            around.wetness
        } else { 0.0 };
        let ahead = turn * Vec3::Z;
        let velocity = from_physics(body.linvel());
        self.speed = velocity.dot(ahead);
        let speed = self.speed;

        // The brake held at a standstill finds the reverse gear, the throttle the first.
        if speed.abs() < 0.6 && pedals.brake > 0.5 && pedals.throttle < 0.1 {
            self.waiting += dt;
            if self.waiting > 0.3 {
                self.reverse = true;
            }
        } else {
            self.waiting = 0.0;
        }
        if pedals.throttle > 0.1 && speed > -0.6 {
            self.reverse = false;
        }
        let (go, stop) = if self.reverse {
            (pedals.brake, pedals.throttle)
        } else {
            (pedals.throttle, pedals.brake)
        };
        self.braking = stop > 0.05 || pedals.handbrake;
        let kind = self.kind;
        let push = if self.reverse {
            if -speed < TOP_REVERSE { -REVERSE_PUSH * kind.push * go } else { 0.0 }
        } else if speed < kind.top {
            (kind.power / speed.abs().max(1.0)).min(kind.push) * go
        } else {
            0.0
        };
        let push = push * self.damage.pulls(dt);

        if pedals.smooth_steering {
            self.steering = pedals.steer;
        } else {
            // Keys turn the wheel bit by bit, and let it come back faster.
            let rate = if pedals.steer * self.steering < 0.0 || pedals.steer == 0.0 { 6.5 } else { 3.6 };
            self.steering = approach(self.steering, pedals.steer, rate * dt);
        }
        // Where the back slides to, to the right. Against a slide the wheels turn as
        // much further as it takes to catch it.
        let back = body.velocity_at_point(to_physics(place + ahead * kind.wheels[2].z));
        let back = turn.inverse() * from_physics(back);
        let slides = if back.z > 3.0 { (-back.x).atan2(back.z) } else { 0.0 };
        let further = (slides * self.steering.signum()).max(0.0);
        let lock = (kind.lock(speed) + further).min(LOCK);
        // Right is the negative way around the car's up.
        let steering = -self.steering * lock;

        let bent = self.damage.bent;
        let flat = if self.fire.is_burnt() { FLAT } else { 0.0 };
        let hangs = kind.hangs();
        for (index, wheel) in self.vehicle.wheels_mut().iter_mut().enumerate() {
            let front = index < 2;
            // Without a wheel it lies on what held that.
            wheel.radius = if self.damage.lost[index] { 0.45 * kind.radius(index) } else { kind.radius(index) - flat };
            wheel.steering = if front { steering } else { 0.0 } + bent[index].steers;
            wheel.chassis_connection_point_cs = to_physics(hangs[index] + bent[index].shift);
            let pressed = SUSPENSION - wheel.raycast_info().suspension_length;
            wheel.suspension_stiffness = SPRINGS * (1.0 + ((pressed - FIRM) / (ENDS - FIRM)).clamp(0.0, 1.0));
            wheel.engine_force = 0.5 * push * if front { kind.front } else { 1.0 - kind.front };
            let brake = BRAKE[usize::from(!front)] * kind.mass * stop;
            let hand = if !front && pedals.handbrake { HANDBRAKE * kind.mass } else { 0.0 };
            let hold = if pedals.holds { HOLDS * kind.mass } else { 0.0 };
            // Rolling tyres and the engine slow a car down that nobody drives.
            let coasting = if go < 0.05 { 0.2 * kind.mass } else { 0.0 };
            wheel.brake = (brake + hand + coasting).max(hold) * dt;
            wheel.friction_slip = match front {
                true => kind.front_grip(speed),
                false if pedals.handbrake && !pedals.holds => SLIDING,
                false => kind.grip[1],
            };
            wheel.friction_slip *= 1.0 - 0.18 * wet;
            wheel.side_friction_stiffness = 1.0 - (1.0 - SOFT) * ((speed.abs() - 3.0) / 8.0).clamp(0.0, 1.0);
            if wheel.engine_force != 0.0 && wheel.brake > coasting * dt {
                wheel.engine_force = 0.0;
            }
        }

        // The air holds it back, and wheels that rub in their arches.
        let rubs = RUBS * kind.mass * bent.iter().map(|it| it.drags).sum::<f32>();
        let resist = -velocity * (DRAG * velocity.length() + (ROLLING + rubs) / velocity.length().max(1.0));
        if let Some(body) = world.bodies.get_mut(self.body) {
            body.apply_impulse(to_physics(resist * dt), true);
        }

        // Wheels roll over what has fallen off cars as if it weren't there, and over people.
        let firm = |_: ColliderHandle, it: &Collider| ![kind::LOOSE, kind::PEOPLE].contains(&it.user_data);
        let filter = QueryFilter::default().exclude_rigid_body(self.body).exclude_sensors().predicate(&firm);
        let queries = world.broad_phase.as_query_pipeline_mut(
            world.narrow_phase.query_dispatcher(),
            &mut world.bodies,
            &mut world.colliders,
            filter,
        );
        self.vehicle.update_vehicle(dt, queries);
        self.stood = true;

        // Rapier pushes sideways almost at the height of the middle of mass, so
        // that nothing tips over. Most of the lean in bends is added back here.
        let wheels = self.vehicle.wheels();
        let Some(body) = world.bodies.get_mut(self.body) else { return };
        let middle = body.center_of_mass();
        let up = turn * Vec3::Y;
        let (mut lean, mut scrub, mut ground) = (0.0, 0.0, Vec3::ZERO);
        for wheel in wheels.iter().filter(|it| it.raycast_info().is_in_contact) {
            let below = to_physics(up).dot(middle - wheel.raycast_info().contact_point_ws);
            lean += wheel.side_impulse * below;
            // Wheels that are turned far hold the car back as well.
            scrub -= (wheel.axle() * wheel.side_impulse).dot(to_physics(ahead));
            ground += from_physics(wheel.raycast_info().contact_normal_ws);
        }
        // Once it leans far, nothing pushes it any further. Only kerbs, slopes and
        // crashes can tip it over. Tyres that push to the right let its left side sink.
        let leans = (turn * Vec3::X).dot(ground.normalize_or(Vec3::Y));
        let more = if lean * leans < 0.0 { 1.0 - ((leans.abs() - MOST_LEAN[0]) / (MOST_LEAN[1] - MOST_LEAN[0])).clamp(0.0, 1.0) } else { 1.0 };
        body.apply_torque_impulse(to_physics(-ahead * lean * kind.lean * more), true);
        if !self.reverse {
            body.apply_impulse(to_physics(ahead * scrub.max(0.0) * go * PULLS), true);
        }
        // Once it turns faster than the front wheels ask for, it is held back a
        // little, so that a slide can be caught.
        let grounded = wheels.iter().filter(|it| it.raycast_info().is_in_contact).count() as f32 / 4.0;
        let yaw = from_physics(body.angvel()).dot(up);
        let asked = (speed * steering.tan() / kind.wheelbase()).abs();
        let most = asked.min(kind.grip[1] * 9.81 / speed.abs().max(3.0));
        let over = yaw.abs() - most;
        if over > 0.0 && !pedals.handbrake && velocity.length() > 3.0 {
            let turned = yaw.signum() * over * (1.0 - (-STEADIES * dt).exp()) * grounded;
            body.apply_torque_impulse(to_physics(-up * turned * kind.inertia().y), true);
        }
        // On a hill the brakes alone let it creep down bit by bit.
        let stands = pedals.handbrake && go < 0.05 && velocity.length() < CREEPS && grounded > 0.6 && up.y > 0.8;
        self.parked = self.parked.filter(|it| stands && it.distance(place) < STAYS).or(stands.then_some(place));
        if let Some(home) = self.parked {
            let back = (home - place).with_y(0.0) / STEADY;
            let falls = body.linvel().y;
            body.set_linvel(to_physics(back.with_y(falls)), true);
        }
        // Whoever rides a scooter keeps it upright, as long as it has not fallen over.
        let roll = (turn * Vec3::X).y;
        if kind.class == Class::Scooter && self.ridden && up.y > 0.4 {
            let swings = from_physics(body.angvel()).dot(ahead);
            let holds = scooter::UPRIGHT[0] * roll + scooter::UPRIGHT[1] * swings;
            body.apply_torque_impulse(to_physics(-ahead * holds * kind.inertia().z * dt), true);
            self.falls = 0.0;
        } else if self.falls != 0.0 {
            // Its left side goes up around where it points, and it falls to its right.
            let goal = if up.y > scooter::TOPPLES.1 { scooter::TOPPLES.0 * self.falls.signum() } else { 0.0 };
            let lacks = goal - from_physics(body.angvel()).dot(ahead);
            body.apply_torque_impulse(to_physics(ahead * lacks * smoothing(dt, 0.05) * kind.inertia().z), true);
            self.falls = approach(self.falls, 0.0, dt);
        }
    }

    /// Shortens the shape that others bump into, once an end of it is crushed.
    pub fn fit_shape(&mut self, around: &mut Surroundings) {
        let crushed = self.damage.crushed;
        let apart = (crushed[0] - self.crushed[0]).abs().max((crushed[1] - self.crushed[1]).abs());
        if apart > 0.02 && let Some(collider) = around.world.colliders.get_mut(self.collider) {
            self.crushed = crushed;
            collider.set_shape(shape_of(self.kind, crushed));
        }
    }

    /// After the world has moved on.
    pub fn settle(&mut self, around: &Surroundings) {
        self.before = self.now;
        if let Some(body) = around.world.bodies.get(self.body) {
            self.now = from_pose(body.position());
            let yaw = body.angvel().y;
            if self.kind.class == Class::Scooter {
                self.lean(yaw, crate::STEP);
            }
        }
        let stands = match self.kind.class {
            Class::Aircraft => self.shades_below(),
            _ => self.contact().iter().filter(|it| it.0).count() as f32 / 4.0,
        };
        self.shades = approach(self.shades, stands, 0.12);
    }

    /// Lets what hangs loose on it swing, after [`Car::settle`]. `before` is how the
    /// car moved before the last step.
    pub fn shake(&mut self, around: &Surroundings, before: &Motion, dt: f32) {
        let Some(body) = around.world.bodies.get(self.body) else { return };
        let into_car = self.now.1.inverse();
        let velocity = from_physics(body.linvel());
        let jolt = ((velocity - before.velocity) / dt).clamp_length_max(90.0);
        let pull = into_car * (Vec3::NEG_Y * 9.81 - jolt);
        self.damage.swing((into_car * velocity).z, pull, dt);
    }

    /// Where the body is drawn, between the last two steps.
    pub fn shown(&self, share: f32) -> (Vec3, Quat) {
        let ((a, p), (b, q)) = (self.before, self.now);
        (a.lerp(b, share), p.slerp(q, share).normalize())
    }

    /// Each wheel in the car's frame: its middle, how far it has rolled, and how far it is steered.
    /// A scooter has both of them on each axle in its middle, and a boat has none, but it
    /// steers as well. For a helicopter they are the ends of its skids.
    pub fn wheels(&self) -> [(Vec3, f32, f32); 4] {
        if self.kind.class == Class::Aircraft {
            return self.kind.wheels.map(|it| (it, 0.0, 0.0));
        }
        if self.kind.class == Class::Boat {
            return std::array::from_fn(|index| (self.kind.wheels[index], 0.0, if index < 2 { -self.steering * HELM } else { 0.0 }));
        }
        let wheels = self.vehicle.wheels();
        let own = std::array::from_fn(|index| {
            let wheel = &wheels[index];
            let length = if self.stood { wheel.raycast_info().suspension_length } else { SETTLED };
            let climbs = self.climbs[index].min(CLIMBS);
            (self.kind.wheels[index] + Vec3::Y * (SETTLED - length + climbs), wheel.rotation, wheel.steering)
        });
        if self.kind.class == Class::Scooter {
            return [0, 0, 2, 2].map(|it: usize| (0.5 * (own[it].0 + own[it + 1].0), own[it].1, own[it].2));
        }
        own
    }

    /// Its wheels as somebody feels them who lies on the road.
    pub fn treads(&self, around: &Surroundings) -> [Tread; 4] {
        let (place, turn) = self.now;
        let wheels = self.wheels();
        std::array::from_fn(|index| {
            let (middle, _, steered) = wheels[index];
            let middle = place + turn * (middle - Vec3::Y * self.climbs[index].min(CLIMBS));
            let own = turn * Quat::from_rotation_y(steered);
            let velocity = around.world.bodies.get(self.body).map_or(Vec3::ZERO, |it| from_physics(it.velocity_at_point(to_physics(middle))));
            Tread { middle, ahead: own * Vec3::Z, axle: own * Vec3::X, radius: self.kind.radius(index), half: 0.5 * self.kind.wheel_width, velocity }
        })
    }

    /// Lets its wheels climb over somebody by so many metres. The springs push the body of
    /// the car up as they do on a kerb. Says for each whether it has just begun to climb.
    pub fn climb(&mut self, around: &mut Surroundings, lifts: [f32; 4]) -> [bool; 4] {
        let begun = std::array::from_fn(|index| lifts[index] > 0.04 && self.climbs[index] <= 0.04);
        self.climbs = lifts;
        let (hangs, (place, turn)) = (self.kind.hangs(), self.now);
        let Some(body) = around.world.bodies.get_mut(self.body) else { return begun };
        let up = turn * Vec3::Y;
        for (hang, lift) in hangs.into_iter().zip(lifts).filter(|it| it.1 > 0.0) {
            let at = to_physics(place + turn * hang);
            // Less once it is on its way up, so that nobody takes off.
            let rises = from_physics(body.velocity_at_point(at)).dot(up);
            let push = 1.5 * SPRINGS * self.kind.mass * lift.min(0.24) * (1.0 - rises / 1.8).clamp(0.0, 1.0);
            body.apply_impulse_at_point(to_physics(up * push * crate::STEP), at, true);
        }
        begun
    }

    /// Where each part is, compared to the new car. Those that have fallen off are not
    /// there.
    pub fn parts(&self) -> Vec<Option<PartPose>> {
        if self.kind.class == Class::Aircraft {
            return self.parts_in_flight();
        }
        parts_of(self.kind, &self.damage, self.wheels())
    }

    /// How many wheels touch something, and the hardest jolt of a suspension in
    /// this step, in metres.
    pub fn contact(&self) -> [(bool, f32); 4] {
        if self.kind.class == Class::Aircraft {
            return [(self.flight.stands, SETTLED); 4];
        }
        let wheels = self.vehicle.wheels();
        std::array::from_fn(|index| {
            let info = wheels[index].raycast_info();
            (info.is_in_contact, info.suspension_length)
        })
    }

    /// The colliders that the wheels stand on.
    pub fn grounds(&self) -> [Option<ColliderHandle>; 4] {
        let wheels = self.vehicle.wheels();
        std::array::from_fn(|index| wheels[index].raycast_info().ground_object)
    }

    /// How bright its lamps are: ahead, behind, for going backwards, at the corners.
    /// Those ahead only shine once it gets dark.
    pub fn lamps(&self, driven: bool) -> [f32; 4] {
        let on = |it: bool| f32::from(it && driven);
        [on(true).max(self.lit), on(self.braking).max(0.25 * self.lit), on(self.reverse), 0.0]
    }

    pub fn in_reverse(&self) -> bool {
        self.reverse
    }

    /// Where a driver gets in and out: beside the right front door, since
    /// traffic keeps left.
    pub fn door(&self) -> Vec3 {
        let (place, turn) = self.now;
        // A helicopter has skids beside its body.
        let place = if self.kind.class == Class::Aircraft { place - turn * Vec3::X * 0.12 } else { place };
        place + turn * vec3(-self.kind.body.x - 0.53, 0.05 - self.kind.ride(), 0.25)
    }

    pub fn heading(&self) -> f32 {
        let (_, turn) = self.now;
        crate::math::heading_of(turn * Vec3::Z)
    }
}

/// Where each part of a car is whose wheels stand like this, compared to the new car.
pub fn parts_of(kind: &Kind, damage: &Damage, wheels: [(Vec3, f32, f32); 4]) -> Vec<Option<PartPose>> {
    // The fork of a scooter turns with its handlebars and all that is on them.
    let steers = 0.5 * (wheels[0].2 + wheels[1].2);
    let fork = (kind.class == Class::Scooter).then(|| turned(kind, damage, steers));
    let on_fork = |part: &Part| damage.parts.get(usize::from(part.on)).is_some_and(|it| it.role == Role::SteeringWheel);
    let part = |(index, part): (usize, &Part)| {
        let state = &damage.states[index];
        let moved = match part.role {
            Role::Wheel(which) => {
                let which = usize::from(which).min(3);
                let (middle, rolled, steered) = wheels[which];
                let bent = damage.bent[which];
                if let Some(fork) = fork {
                    let turn = Quat::from_rotation_y(bent.steers) * Quat::from_rotation_z(-bent.leans) * Quat::from_rotation_x(rolled);
                    let home = Mat4::from_translation(-kind.wheels[which].with_x(0.0));
                    let own = Mat4::from_rotation_translation(turn, middle + bent.shift.with_x(0.0)) * home;
                    let moved = if which < 2 { fork * own } else { own };
                    return (state.hold != Hold::Off).then_some(PartPose { moved, broken: state.broken, fold: 0.0 });
                }
                // A bent rim wobbles as it turns.
                let turn = Quat::from_euler(EulerRot::YZX, steered, -bent.leans, rolled)
                    * Quat::from_rotation_z(0.3 * bent.leans);
                Mat4::from_rotation_translation(turn, middle + bent.shift) * Mat4::from_translation(-kind.wheels[which])
            }
            // The motor of a boat pushes its stern to the other side.
            Role::Motor => {
                let turn = Mat4::from_rotation_y(-steers);
                Mat4::from_translation(part.axis) * turn * Mat4::from_translation(-part.axis)
            }
            Role::SteeringWheel if let Some(fork) = fork => fork,
            _ if let Some(fork) = fork && on_fork(part) => fork * damage.moved(index),
            Role::SteeringWheel => {
                // Its axis points ahead, so that to the right is the positive way around it.
                let steered = 0.5 * (wheels[0].2 + wheels[1].2 - damage.bent[0].steers - damage.bent[1].steers);
                let middle = part.middle();
                let turn = Quat::from_axis_angle(part.axis, -GEARED * steered);
                let there = middle + damage.at(middle).truncate();
                Mat4::from_rotation_translation(turn, there) * Mat4::from_translation(-there)
            }
            _ => damage.moved(index),
        };
        let pose = PartPose { moved, broken: state.broken, fold: damage.fold(index) };
        (state.hold != Hold::Off).then_some(pose)
    };
    damage.parts.iter().enumerate().map(part).collect()
}

/// What people hit whom a car runs into. Its bonnet and its windscreen slope, so that
/// they roll over it, and it begins as high above the road as the floor of a car, so that
/// it catches whoever does not lie flat. The engine is not aware of their weight.
pub fn hull_of(kind: &Kind) -> ColliderBuilder {
    let (body, cabin, at) = (kind.body, kind.cabin, kind.cabin_at);
    let low = (0.20 - kind.ride()).max(-body.y - 0.12).min(0.0);
    let roof = kind.roof();
    // Where the windscreen begins on the bonnet, and where the roof does.
    let foot = (at.z + cabin.z + 0.22).min(body.z - 0.12);
    let brow = (at.z + cabin.z - 0.38).max(at.z);
    let extrude = |outline: &[(f32, f32)], wide: f32, narrow: f32| {
        let top = outline.iter().map(|it| it.0).fold(f32::MIN, f32::max);
        let points: Vec<Vector> = (outline.iter())
            .flat_map(|&(y, z)| {
                let x = if y > top - 0.05 { narrow } else { wide };
                [Vector::new(x, y, z), Vector::new(-x, y, z)]
            })
            .collect();
        SharedShape::convex_hull(&points)
    };
    let lower = [
        (low, body.z - 0.10),
        (low + 0.10, body.z),
        (0.25 * body.y, body.z),
        (0.62 * body.y, body.z - 0.09),
        (body.y, foot),
        (body.y, -body.z + 0.12),
        (0.3 * body.y, -body.z),
        (low, -body.z + 0.05),
    ];
    let upper = [
        (body.y - 0.05, foot),
        (roof - 0.03, brow),
        (roof - 0.03, at.z - cabin.z + 0.20),
        (body.y - 0.05, at.z - cabin.z - 0.04),
    ];
    let parts = [extrude(&lower, body.x - 0.02, body.x - 0.06), extrude(&upper, cabin.x, cabin.x - 0.12)];
    let shape = SharedShape::compound(parts.into_iter().flatten().map(|it| (Pose::IDENTITY, it)).collect());
    ColliderBuilder::new(shape)
        .density(0.0)
        .friction(0.25)
        .friction_combine_rule(CoefficientCombineRule::Min)
        .user_data(kind::PEOPLE)
        .collision_groups(InteractionGroups::new(Group::GROUP_5, Group::GROUP_4, InteractionTestMode::And))
}

/// The body and the cabin as two boxes with round edges, the body shorter by what
/// was crushed of it in front and behind. A boat has a keel and a bow, and a helicopter
/// a tail and skids.
pub fn shape_of(kind: &Kind, [front, back]: [f32; 2]) -> SharedShape {
    match kind.class {
        Class::Boat => return boat::shape_of(kind),
        Class::Aircraft => return aircraft::shape_of(kind),
        _ => {}
    }
    let part = |at: Vec3, half: Vec3, round: f32| {
        let box_ = SharedShape::round_cuboid(half.x - round, half.y - round, half.z - round, round);
        (Pose::from_translation(to_physics(at)), box_)
    };
    let body = kind.body - Vec3::Z * (0.5 * (front + back));
    SharedShape::compound(vec![part(Vec3::Z * (0.5 * (back - front)), body, 0.08), part(kind.cabin_at, kind.cabin, 0.06)])
}

#[cfg(test)]
pub mod tests {
    use std::sync::Arc;

    use glam::Vec3;
    use studio_core::{HeightField, Network, Swell};
    use studio_town::Settled;

    use super::*;
    use crate::kinds::HATCH;
    use crate::land::{Land, Surroundings};

    /// A level world of 1 km with nothing on it.
    pub fn flat() -> Surroundings {
        let land = Land {
            heights: Arc::new(HeightField::level(1024.0, 513)),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: None,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let mut around = Surroundings::new(Arc::new(land));
        for corner in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            around.ground_now(Vec3::new(corner.0, 0.0, corner.1));
        }
        around.world.step();
        around
    }

    pub fn run(around: &mut Surroundings, car: &mut Car, pedals: Pedals, seconds: f32) {
        for _ in 0..(seconds * crate::RATE) as usize {
            car.drive(around, pedals, crate::STEP);
            around.world.step();
            car.settle(around);
        }
    }

    #[test]
    fn the_chase_camera_keeps_every_car_large_and_sees_over_its_roof() {
        let mut faults = Faults::default();
        for make in makes() {
            let (mut around, kind) = (flat(), make.kind);
            let car = Car::new(&mut around, &make, Vec3::ZERO, 0.0, [200, 0, 0]);
            let mut camera = crate::follow::Follow::new(0.0);
            let [standing, fast] = [0.0, 40.0].map(|speed| {
                camera.driving(&around, (kind, car.body), car.now, Vec3::NEG_Z * speed, 0.0, 10.0);
                let view = camera.view();
                // Where a place of the car is in a picture of 16 to 9, from -1 to 1 both ways.
                let (sin, cos) = view.pitch.sin_cos();
                let seen = |at: Vec3| {
                    let to = car.now.0 + car.now.1 * at - view.eye;
                    let half = (0.5 * view.fov).tan() * (to.y * sin - to.z * cos);
                    vec2(to.x * 9.0 / 16.0, to.y * cos + to.z * sin) / half
                };
                let bumper = seen(vec3(kind.body.x, 0.33 - kind.ride(), -kind.body.z));
                let roof = seen(vec3(0.0, kind.roof(), kind.cabin_at.z + kind.cabin.z));
                println!("{} at {speed} m/s: bumper at {bumper:.2}, roof at {roof:.2}", kind.name);
                // Those of low cars are further up, or their width would fill the picture.
                let low = kind.ride() + kind.roof() < 1.4;
                let least = if low { -0.52 } else { -0.6 };
                faults.unless((-1.0..least).contains(&bumper.y), || format!("the bumper of {} is at {bumper}", kind.name));
                faults.unless(roof.y < 0.1, || format!("the roof of {} hides the road, up to {roof}", kind.name));
                (bumper.x.abs(), bumper.y, if low { -0.64 } else { -0.75 })
            });
            faults.unless((0.2..0.41).contains(&standing.0), || format!("{} fills {} of the picture", kind.name, standing.0));
            faults.unless(standing.1 < standing.2, || format!("the bumper of {} is only at {}, far from the lower edge", kind.name, standing.1));
            let smaller = fast.0 / standing.0;
            faults.unless((0.78..0.95).contains(&smaller), || format!("speed makes {} {smaller} as large", kind.name));
        }
    }

    #[test]
    fn the_chase_camera_leans_with_the_road_on_hills() {
        let mut around = flat();
        let car = Car::new(&mut around, &Make::stand_in(), Vec3::ZERO, 0.0, [200, 0, 0]);
        let mut camera = crate::follow::Follow::new(0.0);
        let [level, up, down] = [0.0, 0.1, -0.1].map(|climb: f32| {
            let (place, turn) = car.now;
            let turn = turn * Quat::from_rotation_x(-climb);
            assert!(((turn * Vec3::Z).y.asin() - climb).abs() < 1e-3);
            camera.driving(&around, (&HATCH, car.body), (place, turn), Vec3::ZERO, 0.0, 10.0);
            camera.view()
        });
        assert!((up.pitch - level.pitch - 0.1).abs() < 0.01 && (down.pitch - level.pitch + 0.1).abs() < 0.01);
        // As high above the road as on level ground.
        let behind = level.eye.z - car.now.0.z;
        assert!((up.eye.y - level.eye.y + 0.1 * behind).abs() < 0.05, "{} up, {} level", up.eye.y, level.eye.y);
        assert!((down.eye.y - level.eye.y - 0.1 * behind).abs() < 0.05, "{} down, {} level", down.eye.y, level.eye.y);
    }

    /// What is wrong with any of many cars, to tell all of it at once in the end.
    #[derive(Default)]
    pub struct Faults(Vec<String>);

    impl Faults {
        pub fn unless(&mut self, good: bool, what: impl FnOnce() -> String) {
            if !good {
                self.0.push(what());
            }
        }
    }

    impl Drop for Faults {
        fn drop(&mut self) {
            assert!(self.0.is_empty() || std::thread::panicking(), "{} faults:\n  {}", self.0.len(), self.0.join("\n  "));
        }
    }

    /// The car that stands in, and those of the library, if it is there. `PLAY_MAKES=Knapp,Vind`
    /// leaves out all others, which saves time while one of them is worked on.
    pub fn makes() -> Vec<Make> {
        all(&[Class::Car])
    }

    pub fn boats() -> Vec<Make> {
        all(&[Class::Boat])
    }

    /// All that somebody can ride of these classes.
    pub fn all(classes: &[Class]) -> Vec<Make> {
        let path = studio_assets::library_folder().join(studio_assets::garage::FILE);
        let cars = studio_assets::garage::Garage::open(&path).and_then(|mut it| it.cars());
        let mut makes = vec![Make::stand_in()];
        makes.extend(Make::all(&cars.unwrap_or_default()));
        makes.retain(|it| classes.contains(&it.kind.class));
        if let Ok(only) = std::env::var("PLAY_MAKES") {
            makes.retain(|it| only.split(',').any(|name| it.kind.name.ends_with(name)));
        }
        makes
    }

    /// A car on level ground that goes this fast, in kilometres an hour.
    pub fn thrown(make: &Make, speed: f32) -> (Surroundings, Car) {
        let mut around = flat();
        for (x, z) in (-4..4).flat_map(|x| (-4..4).map(move |z| (x as f32, z as f32))) {
            around.ground_now(vec3(x * 128.0 + 64.0, 0.0, z * 128.0 + 64.0));
        }
        around.world.step();
        let mut car = Car::new(&mut around, make, vec3(-150.0, 0.0, 150.0), 0.8, [200, 0, 0]);
        run(&mut around, &mut car, Pedals::default(), 1.0);
        let ahead = car.now.1 * Vec3::Z;
        around.world.bodies[car.body].set_linvel(to_physics(ahead * speed / 3.6), true);
        run(&mut around, &mut car, Pedals { throttle: 0.3, ..Pedals::default() }, 0.3);
        (around, car)
    }

    /// What a car did in a while: how far it turned to the right, and the most that
    /// it leant and that its back slid to the side, all in degrees.
    fn watched(around: &mut Surroundings, car: &mut Car, pedals: &dyn Fn(f32) -> Pedals, seconds: f32) -> [f32; 3] {
        let [mut turned, mut leant, mut slid] = [0.0_f32; 3];
        for step in 0..(seconds * crate::RATE) as usize {
            let before = car.heading();
            run(around, car, pedals(step as f32 * crate::STEP), 1.01 * crate::STEP);
            turned += crate::math::turn_between(before, car.heading());
            let back = car.now.0 + car.now.1 * car.kind.wheels[2].with_x(0.0);
            let own = around.world.bodies[car.body].velocity_at_point(to_physics(back));
            let own = car.now.1.inverse() * from_physics(own);
            if own.length() > 3.0 {
                slid = slid.max(own.x.atan2(own.z).abs());
            }
            leant = leant.max((car.now.1 * Vec3::Y).y.acos());
        }
        [turned, leant, slid].map(f32::to_degrees)
    }

    #[test]
    fn cars_turn_tightly_without_spinning_or_tipping_over() {
        let mut faults = Faults::default();
        let steer = Pedals { steer: 1.0, ..Pedals::default() };
        // Kilometres an hour, and the widest bend in metres that is still a joy, or for
        // something as long as a truck, what one expects of it.
        let bends = [(20.0, 5.0), (35.0, 8.0), (50.0, 15.0), (80.0, 40.0), (110.0, 74.0)];
        for (make, (speed, widest)) in makes().iter().flat_map(|it| bends.map(move |bend| (it, bend))) {
            let name = make.kind.name;
            let widest = widest * (make.kind.wheelbase() / 2.75).max(1.0);
            let (mut around, mut car) = thrown(make, speed);
            let hold = move |_: f32| Pedals { throttle: 0.6, ..steer };
            watched(&mut around, &mut car, &hold, 0.8);
            let before = car.now.0;
            let [turned, leant, slid] = watched(&mut around, &mut car, &hold, 0.7);
            let radius = before.distance(car.now.0) / (2.0 * (0.5 * turned.to_radians()).sin());
            let now = 3.6 * car.speed;
            println!("{name} at {speed} km/h, now {now:.0}: {radius:.1} m, leans {leant:.1}°, slides {slid:.1}°");
            faults.unless(turned > 0.0 && radius < widest, || format!("{name}: {radius} m at {speed} km/h"));
            faults.unless(leant < 8.0 && slid < 14.0, || format!("{name} at {speed} km/h leans {leant}° and slides {slid}°"));
        }
        // Whatever the driver does in a fast bend, it stays on its wheels and ahead.
        let zigzag = |time: f32| if ((time / 0.8) as usize).is_multiple_of(2) { 1.0 } else { -1.0 };
        let panic: [(f32, &dyn Fn(f32) -> Pedals); 4] = [
            (80.0, &|_| Pedals { brake: 1.0, ..steer }),
            (100.0, &|_| steer),
            (80.0, &|_| Pedals { throttle: 1.0, ..steer }),
            (120.0, &|time| Pedals { throttle: 0.6, steer: zigzag(time), ..steer }),
        ];
        for (make, (index, (speed, pedals))) in makes().iter().flat_map(|it| panic.into_iter().enumerate().map(move |case| (it, case))) {
            let (mut around, mut car) = thrown(make, speed);
            let [_, leant, slid] = watched(&mut around, &mut car, pedals, 4.0);
            println!("{} in case {index}: leans {leant:.1}°, slides {slid:.1}°", make.kind.name);
            faults.unless(leant < 12.0 && slid < 25.0, || format!("{} in case {index}: leans {leant}°, slides {slid}°", make.kind.name));
        }
    }

    #[test]
    fn the_handbrake_turns_a_car_around_and_a_slide_can_be_caught() {
        let mut faults = Faults::default();
        let slide = Pedals { handbrake: true, steer: 1.0, ..Pedals::default() };
        for make in makes() {
            let name = make.kind.name;
            let (mut around, mut car) = thrown(&make, 45.0);
            let [turned, leant, _] = watched(&mut around, &mut car, &|_| slide, 3.0);
            let (mut around, mut car) = thrown(&make, 70.0);
            watched(&mut around, &mut car, &|_| slide, 0.7);
            let catch = |time: f32| Pedals { throttle: 0.7, steer: if time < 0.8 { -1.0 } else { 0.0 }, ..Pedals::default() };
            watched(&mut around, &mut car, &catch, 2.5);
            let own = car.now.1.inverse() * from_physics(around.world.bodies[car.body].linvel());
            let up = (car.now.1 * Vec3::Y).y;
            println!("{name} turned by {turned:.0}°, leant {leant:.1}°, then went {own:.1}, up {up:.2}");
            faults.unless(up > 0.9, || format!("{name} does not stand on its wheels any longer"));
            faults.unless((60.0..190.0).contains(&turned) && leant < 12.0, || format!("{name} turned by {turned}°, leant {leant}°"));
            faults.unless(own.z > 4.0 && own.x.abs() < 0.2 * own.z, || format!("{name} still slides: {own}"));
        }
    }

    #[test]
    fn a_car_settles_on_its_wheels_and_drives_ahead() {
        let mut faults = Faults::default();
        for make in makes() {
            let name = make.kind.name;
            let mut around = flat();
            let mut car = Car::new(&mut around, &make, Vec3::ZERO, 0.0, [200, 0, 0]);
            run(&mut around, &mut car, Pedals::default(), 2.0);
            let (place, turn) = car.now;
            println!("{name} settled at {place:.3}, wheels {:.3?}", car.contact().map(|it| it.1));
            faults.unless(car.contact().iter().all(|it| it.0), || format!("not all wheels of {name} touch the ground"));
            faults.unless((place.y - make.kind.ride()).abs() < 0.03, || format!("the body of {name} rides {} above the ground", place.y));
            faults.unless((turn * Vec3::Y).y > 0.999, || format!("{name} does not stand level"));

            let throttle = Pedals { throttle: 1.0, ..Pedals::default() };
            run(&mut around, &mut car, throttle, 5.0);
            let (place, _) = car.now;
            println!("    after five seconds at {place:.1}, {:.1} m/s", car.speed);
            // Heading north is towards negative z.
            faults.unless(place.z < -20.0 && place.x.abs() < 1.0, || format!("{name} does not drive straight ahead: {place}"));
            faults.unless((10.0..33.0).contains(&car.speed), || format!("{name} goes {} m/s after five seconds", car.speed));
        }
    }
}
