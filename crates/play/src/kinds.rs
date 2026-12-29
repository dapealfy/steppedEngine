//! The makes of cars, and of a scooter and boats: how large each of them is, what it
//! weighs and how it drives. All of their names are invented.
//!
//! Everything counts in a car's own frame: z ahead, y up and x to the left, from
//! the middle of its body.

mod drives;
mod relief;

use std::sync::Arc;

use glam::{Vec3, vec3};
use studio_assets::cars::{Class, Model, NOTHING, Part, Role};
use studio_assets::garage::Size;

use crate::stand_in::STAND_IN;
pub use drives::Hull;
pub use relief::{Relief, SLIM, WIDE};
use drives::{DRIVES, HULLS};

/// How far the springs are pressed together under the weight of a car at rest,
/// counted from where the wheels hang down to their middles, in metres.
pub const SETTLED: f32 = 0.209;

#[derive(Clone)]
pub struct Kind {
    pub name: &'static str,
    pub class: Class,
    /// Kilograms.
    pub mass: f32,
    /// The middle of its mass.
    pub balance: Vec3,
    /// Half the size of its body below the windows, and of the cabin above it.
    pub body: Vec3,
    pub cabin: Vec3,
    pub cabin_at: Vec3,
    /// The middles of its wheels while it stands, front left first, and how large
    /// the largest of them is.
    pub wheels: [Vec3; 4],
    pub wheel_radius: f32,
    pub wheel_width: f32,
    /// The power of its engine in watts, the most that it can push in newtons, and
    /// how much of that goes to the front wheels, from 0 to 1.
    pub power: f32,
    pub push: f32,
    pub front: f32,
    /// How fast it gets, in metres a second.
    pub top: f32,
    /// How well its tyres hold on asphalt, front and back, in parts of its weight.
    /// The back holds a little better, so that a bend taken too fast leads outwards
    /// and not into a spin.
    pub grip: [f32; 2],
    /// How much of the way that the push of its tyres would tip it in bends it does.
    pub lean: f32,
    /// How far ahead of its middle the engine sits, as a part of half its length.
    pub engine: f32,
    /// How many of them there are in the streets, compared to the others.
    pub often: f32,
    /// Its colours in sRGB, as they are common on the island.
    pub paints: &'static [[u8; 3]],
    /// Where whoever rides a scooter or a boat has their hips, and the middle between
    /// their feet.
    pub seat: [Vec3; 2],
    /// The same for somebody who sits behind whoever rides a scooter.
    pub behind: [Vec3; 2],
    /// A place on the axis that the fork of a scooter turns around, and the end of the
    /// tiller of a boat that has one.
    pub fork: Vec3,
    /// How it lies in the water, if it is a boat.
    pub hull: Option<&'static Hull>,
    /// Only the police has it: it is neither for sale nor parked anywhere, and nobody else
    /// drives one.
    pub police: bool,
}

/// A small hatchback with front-wheel drive, made of plain boxes. It stands in for all
/// others as long as their models are missing.
pub static HATCH: Kind = Kind {
    name: "Stand-in",
    class: Class::Car,
    mass: 1100.0,
    balance: vec3(0.0, -0.14, 0.12),
    body: vec3(0.82, 0.28, 1.84),
    cabin: vec3(0.7, 0.3, 0.95),
    cabin_at: vec3(0.0, 0.56, -0.3),
    wheels: axles([1.22, -1.22], 0.73, -SETTLED),
    wheel_radius: 0.29,
    wheel_width: 0.19,
    power: 66_000.0,
    push: 4_200.0,
    front: 1.0,
    top: 44.0,
    grip: [1.65, 1.8],
    lean: 0.8,
    engine: 0.7,
    often: 1.0,
    paints: &[[168, 26, 32], [232, 232, 228], [150, 154, 160], [30, 32, 36], [28, 70, 138], [206, 150, 40]],
    seat: [Vec3::ZERO; 2],
    behind: [Vec3::ZERO; 2],
    fork: Vec3::ZERO,
    hull: None,
    police: false,
};

/// A kind of car together with what it looks like.
#[derive(Clone)]
pub struct Make {
    pub kind: &'static Kind,
    /// Which model it is, in the order in which the renderer has them.
    pub model: usize,
    pub parts: Arc<[Part]>,
    /// What one can stand on of it.
    pub relief: Arc<Relief>,
}

impl Make {
    pub fn stand_in() -> Self {
        Self { kind: &HATCH, model: 0, parts: STAND_IN.parts.clone().into(), relief: Relief::of(&STAND_IN, false).into() }
    }

    /// How far its nose is ahead of its middle.
    pub fn kind_length(&self) -> f32 {
        self.kind.body.z
    }

    /// The cars of the library, in the order in which it has them.
    pub fn all(cars: &[(Model, Size)]) -> Vec<Self> {
        // Each of them has a great many triangles, so all are looked at at once.
        let reliefs: Vec<Arc<Relief>> = std::thread::scope(|scope| {
            let all: Vec<_> = cars.iter().map(|(model, size)| scope.spawn(move || Arc::new(Relief::of(model, Kind::of(&model.name, size).class == Class::Boat)))).collect();
            all.into_iter().map(|it| it.join().unwrap_or_default()).collect()
        });
        let make = |(number, (model, size)): (usize, &(Model, Size))| Self {
            kind: Kind::of(&model.name, size),
            model: number,
            parts: {
                // Frameless glass can sit entirely above its door (Jalak).
                let mut parts = model.parts.clone();
                for pane in parts.iter_mut().filter(|it| it.role == Role::Pane && it.on == NOTHING) {
                    let at = pane.middle();
                    if let Some(door) = model.parts.iter().position(|it| {
                        it.role == Role::Door && (it.middle().x - at.x).abs() < 0.20
                            && (it.low.z..it.high.z).contains(&at.z) && (pane.low.y - it.high.y).abs() < 0.12
                    }) {
                        pane.on = door as u8;
                    }
                }
                parts.into()
            },
            relief: reliefs[number].clone(),
        };
        cars.iter().enumerate().map(make).collect()
    }
}

/// Two axles this far ahead of the middle, with wheels this far to each side.
const fn axles(ahead: [f32; 2], aside: f32, height: f32) -> [Vec3; 4] {
    [
        vec3(aside, height, ahead[0]),
        vec3(-aside, height, ahead[0]),
        vec3(aside, height, ahead[1]),
        vec3(-aside, height, ahead[1]),
    ]
}

impl Kind {
    /// A scooter like this one, but with a stronger engine and better tyres, for races. There are none in the streets.
    pub(crate) fn tuned(&self) -> &'static Self {
        let name = "Suryaka Lebah Sport";
        Box::leak(Box::new(Self { name, mass: 0.95 * self.mass, power: 16_000.0, push: 1_050.0, top: 33.0, grip: [1.42, 1.58], often: 0.0, ..self.clone() }))
    }

    /// A car of this name and size.
    fn of(name: &str, size: &Size) -> &'static Self {
        let drive = DRIVES.iter().find(|it| it.name == name).unwrap_or(&DRIVES[0]);
        let [front, .., back] = size.wheels.map(|it| it.z);
        // Its tyres hold better than real ones, which would tip over a car this tall.
        let tips = size.wheels[0].x / (drive.high * drive.grip[1]);
        let mut kind = Self {
            name: drive.name,
            class: size.class,
            mass: drive.mass,
            // A little more of it weighs on the front wheels.
            balance: vec3(0.0, drive.high, 0.5 * (front + back) + 0.04 * (front - back)),
            body: size.body,
            cabin: size.cabin,
            cabin_at: size.cabin_at,
            wheels: size.wheels,
            wheel_radius: size.wheel_radius,
            wheel_width: size.wheel_width,
            power: drive.power,
            push: drive.push,
            front: drive.front,
            top: drive.top,
            grip: drive.grip,
            // A scooter is held upright, and only drawn as if it leant.
            lean: if size.class == Class::Car { LEANS * tips - ROLLS } else { 0.0 },
            engine: drive.engine,
            often: drive.often,
            paints: drive.paints,
            seat: size.seat,
            behind: BEHIND.map(|it| size.seat[0] + it),
            fork: size.fork,
            hull: HULLS.iter().find(|it| it.name == drive.name).filter(|_| size.class == Class::Boat),
            police: drive.police,
        };
        kind.balance.y -= kind.ride();
        if size.class == Class::Aircraft {
            // It hangs from its rotor and never tips over, wherever its parts weigh how much.
            kind.balance = vec3(0.0, 0.05, 0.0);
        }
        // There are only a few of them, and they are needed as long as the app runs.
        Box::leak(Box::new(kind))
    }

    /// Between the axles.
    pub fn wheelbase(&self) -> f32 {
        self.wheels[0].z - self.wheels[2].z
    }

    /// Where its wheels hang from the body.
    pub fn hangs(&self) -> [Vec3; 4] {
        self.wheels.map(|it| it + Vec3::Y * SETTLED)
    }

    /// From the middle of the body down to the road, once it has settled.
    pub fn ride(&self) -> f32 {
        self.wheel_radius - self.wheels[0].y.max(self.wheels[2].y)
    }

    /// How large one of its wheels is.
    pub fn radius(&self, wheel: usize) -> f32 {
        self.ride() + self.wheels[wheel].y
    }

    /// How high its roof is above the middle of its body.
    pub fn roof(&self) -> f32 {
        self.cabin_at.y + self.cabin.y
    }

    /// How high one has to look over it from behind, above the middle of its body: over
    /// its roof, or over the head of whoever rides it.
    pub fn crown(&self) -> f32 {
        let [hips, feet] = self.seat;
        let head = if hips.y - feet.y > STANDS { hips.y + 0.78 } else { hips.y + 0.88 };
        if self.class == Class::Car { self.roof() } else { self.roof().max(head) }
    }

    /// How hard it is to turn around each of its axes, as if it were a box.
    pub fn inertia(&self) -> Vec3 {
        let size = vec3(2.0 * self.body.x, self.body.y + self.roof() * 0.72, 2.0 * self.body.z);
        let square = size * size;
        // Floats far out at its sides, with what holds them, are what makes it slow to roll.
        let float = self.hull.and_then(|it| it.float).map_or(0.0, |(at, _)| 2.0 * FLOATS * at.x * at.x);
        self.mass / 12.0 * vec3(square.y + square.z, square.x + square.z, square.x + square.y) + self.mass * float * vec3(0.0, 1.0, 1.0)
    }

    /// How well the front tyres hold at a speed. In narrow streets they hold better than
    /// they should, so that it takes no brakes to turn into the next lane.
    pub fn front_grip(&self, speed: f32) -> f32 {
        let slow = 1.0 - ((speed.abs() - NIMBLE[0]) / (NIMBLE[1] - NIMBLE[0])).clamp(0.0, 1.0);
        self.grip[0] * (1.0 + 0.3 * slow)
    }

    /// How far the front wheels turn at most at a speed: as far as the tightest bend
    /// that the tyres can hold there, and a little further.
    pub fn lock(&self, speed: f32) -> f32 {
        let tightest = self.wheelbase() * self.front_grip(speed) * 9.81 / (speed * speed).max(0.1);
        (tightest.atan() + SLIP / speed.abs().max(1.0)).min(LOCK)
    }
}

/// From the hips of whoever rides a scooter to those of somebody behind them, and to the
/// middle between the feet of the latter.
const BEHIND: [Vec3; 2] = [vec3(0.0, 0.055, -0.33), vec3(0.0, -0.40, -0.12)];
/// How much of a boat's mass is in each of its floats.
const FLOATS: f32 = 0.09;
/// How close a car comes to tipping over in the tightest bend that its tyres hold.
const LEANS: f32 = 0.72;
/// How much of the way to it Rapier's own vehicle goes.
const ROLLS: f32 = 0.1;

/// Whoever has their hips this far above their feet stands, in metres.
pub const STANDS: f32 = 0.75;

/// How far front wheels turn at most.
pub const LOCK: f32 = 0.68;
/// Up to the first of these speeds the front tyres hold best, from the second on only
/// as well as they should, in metres a second.
const NIMBLE: [f32; 2] = [9.0, 20.0];
/// Tyres only push aside while they slip a little: this fast when they push the
/// hardest, in metres a second. So far the wheels turn further than the bend asks for.
const SLIP: f32 = 1.1;
