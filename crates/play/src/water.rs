//! Cars and people in water. It carries what floats, holds back what moves
//! through it and takes it along where it flows. In return they push it aside
//! and throw it into the air. What that looks like is the renderer's matter.

use glam::{Quat, Vec2, Vec3, vec2, vec3};
use studio_core::right_of;

use crate::car::Car;
use crate::kinds::Kind;
use crate::land::{Land, Surroundings};
use crate::math::{from_physics, from_pose, to_physics, way_of};
use crate::person::Person;

/// Kilograms per cubic metre.
const DENSITY: f32 = 1000.0;
const GRAVITY: f32 = 9.81;
/// How much of the hull keeps water out, and of the cabin. A car floats low.
const TIGHT: [f32; 2] = [0.55, 0.40];
/// How water resists: something blunt to its front, its side and from below.
const RESISTS: Vec3 = vec3(1.2, 1.0, 0.9);
/// How fast its movements die down while it floats, in every second: over the
/// water and up and down.
const CALMS: Vec2 = vec2(0.25, 1.6);
/// What the wheels push while nothing is below them, in newtons.
const PADDLE: f32 = 520.0;
/// The parts of a car that water carries: eight of its hull and two of its cabin.
const CELLS: usize = 10;

/// Something in the water, seen from above: a box whose lower side may lean.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dip {
    /// The same number for the same body in every frame.
    pub key: u32,
    pub middle: Vec2,
    /// Along its length, one metre long.
    pub way: Vec2,
    /// Half its length and width.
    pub half: Vec2,
    /// How deep its middle reaches below the surface, in metres.
    pub depth: f32,
    /// How much deeper it gets with every metre along its length and to its right.
    pub lean: Vec2,
    /// Its own height, which is the most that can be in the water.
    pub most: f32,
    /// How white the water is that it leaves behind once it is fast, from 0 to 1.
    pub churns: f32,
}

/// What flies through the air.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stuff {
    #[default]
    Water,
    Smoke,
    /// Splinters.
    Glass,
    Sparks,
    Dust,
}

/// A handful of drops in the air, or of something else.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spray {
    pub stuff: Stuff,
    /// Where it leaves the water, and how fast, in metres a second.
    pub place: Vec3,
    pub velocity: Vec3,
    /// About as wide as this, in metres.
    pub size: f32,
    /// Seconds until it is gone.
    pub lasts: f32,
    /// How high the water stands there.
    pub level: f32,
    /// From 0 for lumps of water to 1 for mist that hangs in the air. Smoke is white at
    /// 0 and black at 1.
    pub fine: f32,
}

/// What is to be seen of all this in a frame.
#[derive(Clone, Debug, Default)]
pub struct Wet {
    /// Where the player is, how deep the water is there, and which way it flows.
    pub around: Vec2,
    pub bed: f32,
    pub current: Vec2,
    pub dips: Vec<Dip>,
    /// Thrown since the frame before.
    pub sprays: Vec<Spray>,
}

/// How much of each part of a car was under water at the last step.
#[derive(Clone, Copy, Debug, Default)]
pub struct Soaked {
    parts: [f32; CELLS],
    /// Drops that are still to be thrown, less than one.
    owed: f32,
}

impl Soaked {
    /// From 0 on dry land to 1 below the surface.
    pub fn share(&self) -> f32 {
        self.parts.iter().sum::<f32>() / CELLS as f32
    }
}

/// Throws drops, each a little differently.
#[derive(Clone, Debug, Default)]
pub struct Splasher {
    luck: u32,
    pub thrown: Vec<Spray>,
}

impl Splasher {
    /// How many handfuls of water are in the air since the frame before, without what is
    /// torn too fine to be heard.
    pub fn drops(&self) -> usize {
        self.thrown.iter().filter(|it| it.stuff == Stuff::Water && it.fine == 0.0).count()
    }

    /// A number from 0 to 1.
    pub fn luck(&mut self) -> f32 {
        self.luck = self.luck.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((self.luck >> 8) & 0xff_ffff) as f32 / 16_777_216.0
    }

    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.luck()
    }

    pub fn throw(&mut self, place: Vec3, velocity: Vec3, size: f32, level: f32) {
        // More than this at once would only hide each other.
        if self.thrown.len() > 1200 {
            return;
        }
        let up = velocity.y.max(0.0);
        let arc = (up + (up * up + 2.0 * GRAVITY * (place.y - level).max(0.0)).sqrt()) / GRAVITY;
        let spray = Spray { stuff: Stuff::Water, place, velocity, size, lasts: (arc + 0.25).clamp(0.3, 2.6), level, fine: 0.0 };
        self.thrown.push(spray);
        // Some of it is torn so fine that it stays in the air for a while.
        if velocity.length() > 2.5 && self.luck() < 0.16 {
            let lasts = self.between(0.9, 2.0);
            self.thrown.push(Spray { size: 2.6 * size + 0.12, lasts, velocity: 0.8 * velocity, fine: 1.0, ..spray });
        }
    }

    /// Water that a fast hull tears into fine drops. They are gone soon.
    pub fn tear(&mut self, place: Vec3, velocity: Vec3, size: f32, level: f32) {
        if self.thrown.len() > 1200 {
            return;
        }
        let (fine, lasts) = (self.between(0.12, 0.62), self.between(0.32, 0.72));
        self.thrown.push(Spray { stuff: Stuff::Water, place, velocity, size, lasts, level, fine });
    }
}

/// How high the water stands around a place, with the waves of the sea at a time.
pub fn surface(land: &Land, place: Vec3, time: f32) -> Option<f32> {
    let level = land.water_around(place)?;
    if land.sea != Some(level) {
        return Some(level);
    }
    let at = vec2(place.x, place.z);
    Some(level + land.swell.height(at, level - land.ground(at), time))
}

/// The middle and half the size of each part of a car, in its own frame.
fn cells(kind: &Kind) -> [(Vec3, Vec3); CELLS] {
    let (body, cabin) = (kind.body, kind.cabin);
    std::array::from_fn(|index| {
        if index < 8 {
            let (side, row) = (index % 2, index / 2);
            let half = vec3(0.5 * body.x, body.y, 0.25 * body.z);
            (vec3((side as f32 - 0.5) * body.x, 0.0, (row as f32 - 1.5) * 0.5 * body.z), half)
        } else {
            let half = vec3(cabin.x, cabin.y, 0.5 * cabin.z);
            (kind.cabin_at + Vec3::Z * ((index as f32 - 8.5) * cabin.z), half)
        }
    })
}

/// How far a box reaches up and down from its middle.
fn reach(turn: Quat, half: Vec3) -> f32 {
    let up = turn.inverse() * Vec3::Y;
    up.abs().dot(half)
}

/// What the water does to a car in a step of the physics, and what the car
/// throws into the air. `push` is what its driver asks of the engine, from -1 to
/// 1, and `steering` turns the front wheels, in radians around the car's up.
pub fn swim(
    around: &mut Surroundings,
    car: &Car,
    (push, steering): (f32, f32),
    soaked: &mut Soaked,
    splasher: &mut Splasher,
    (time, dt): (f32, f32),
) {
    let land = around.land.clone();
    let kind = car.kind;
    let Some(body) = around.world.bodies.get_mut(car.body) else { return };
    let (place, turn) = from_pose(body.position());
    let before = std::mem::take(&mut soaked.parts);
    // Nothing floats or splashes far away from all water.
    let flat = vec2(place.x, place.z);
    let ahead = turn * Vec3::Z;
    let nose = ahead * (kind.body.z + 0.3);
    if [place, place + nose, place - nose].iter().all(|&at| land.water_around(at).is_none()) {
        return;
    }
    let current = land.current(flat);
    let flow = vec3(current.x, 0.0, current.y);
    let speed = from_physics(body.linvel()) - flow;

    let mut impulses = Vec::with_capacity(CELLS + 5);
    let mut levels = [f32::MIN; CELLS];
    for (index, (middle, half)) in cells(kind).into_iter().enumerate() {
        let at = place + turn * middle;
        let Some(level) = surface(&land, at, time) else { continue };
        levels[index] = level;
        let reach = reach(turn, half);
        let share = ((level - at.y + reach) / (2.0 * reach)).clamp(0.0, 1.0);
        if share == 0.0 {
            continue;
        }
        soaked.parts[index] = share;
        let hull = index < 8;
        let volume = 8.0 * half.x * half.y * half.z * share;
        let lift = DENSITY * GRAVITY * volume * TIGHT[usize::from(!hull)];
        // What lies in the water is carried in the middle of what is wet of it.
        let wet = at - Vec3::Y * (reach * (1.0 - share));
        // The water in front of each side has to get out of the way.
        let velocity = from_physics(body.velocity_at_point(to_physics(at))) - flow;
        let own = turn.inverse() * velocity;
        let sides = vec3(half.y * half.z, half.x * half.z, half.x * half.y) * 4.0;
        // Of parts behind each other only the first one meets it.
        let first = if hull { vec3(0.5, 1.0, 0.25) } else { vec3(1.0, 1.0, 0.5) };
        let mass = kind.mass / CELLS as f32;
        let holds = 0.5 * DENSITY * RESISTS * sides * first * share * own.abs() / mass
            + vec3(CALMS.x, CALMS.y, CALMS.x) * share;
        // As a share of its speed that is gone after this step, never more than all of it.
        let gone = holds * dt / (Vec3::ONE + holds * dt);
        impulses.push((Vec3::Y * lift * dt - turn * (own * gone) * mass, wet));
    }
    // Wheels wade through it, and paddle where they have nothing to stand on.
    let deep = soaked.parts[..8].iter().sum::<f32>() / 8.0;
    let contact = car.contact();
    for (index, hang) in kind.hangs().into_iter().enumerate() {
        let bottom = place + turn * (hang - Vec3::Y * (contact[index].1 + kind.radius(index)));
        let Some(level) = surface(&land, bottom, time) else { continue };
        let depth = (level - bottom.y).clamp(0.0, 2.0 * kind.wheel_radius);
        if depth == 0.0 {
            continue;
        }
        let front = index < 2;
        let share = if front { 1.0 } else { 0.4 };
        let holds = 0.5 * DENSITY * 0.7 * kind.wheel_width * depth.min(0.25) * share * speed.length() / (0.25 * kind.mass);
        let gone = holds * dt / (1.0 + holds * dt);
        impulses.push((-speed * gone * 0.25 * kind.mass, bottom + Vec3::Y * 0.5 * depth));
        if front && !contact[index].0 && deep > 0.2 {
            let way = turn * (Quat::from_rotation_y(steering) * Vec3::Z);
            impulses.push((way * (0.5 * PADDLE * push * dt), bottom + Vec3::Y * kind.wheel_radius));
        }
    }
    for (impulse, at) in &impulses {
        body.apply_impulse_at_point(to_physics(*impulse), to_physics(*at), true);
    }

    // Drops. Where the belly of the car comes down on the water, all around it.
    for (index, (middle, _)) in cells(kind).into_iter().enumerate().take(8) {
        let share = soaked.parts[index];
        let fresh = before[index] < 0.02 && share > 0.0 && share < 0.95;
        let at = place + turn * middle;
        let falls = -from_physics(body.velocity_at_point(to_physics(at))).y;
        if !fresh || falls < 0.9 {
            continue;
        }
        let out = turn * vec3(middle.x.signum() * 0.9, 0.0, middle.z / kind.body.z).normalize_or(Vec3::X);
        let out = vec3(out.x, 0.0, out.z).normalize_or(Vec3::X);
        for _ in 0..(2.0 * falls * falls).clamp(3.0, 30.0) as usize {
            let along = turn * vec3(0.0, 0.0, splasher.between(-0.5, 0.5));
            let edge = turn * vec3(middle.x.signum() * 0.5 * kind.body.x, 0.0, 0.0);
            let from = Vec3 { y: levels[index], ..at + along + edge };
            let velocity = out * (falls * splasher.between(0.25, 1.0))
                + Vec3::Y * (falls * splasher.between(0.35, 1.25)).min(9.0)
                + along * falls * 0.5
                + speed * vec3(0.45, 0.0, 0.45);
            let size = splasher.between(0.18, 0.46);
            splasher.throw(from, velocity, size, levels[index]);
        }
    }
    // Where one of its sides meets the water, along that side.
    let own = turn.inverse() * speed;
    let mut throws: Vec<(f32, Vec3, Vec3, Vec3)> = Vec::new();
    for (way, meets, length) in [
        (Vec3::Z, own.z, kind.body.x),
        (Vec3::NEG_Z, -own.z, kind.body.x),
        (Vec3::X, own.x, kind.body.z),
        (Vec3::NEG_X, -own.x, kind.body.z),
    ] {
        let side = cells(kind).into_iter().zip(soaked.parts).take(8).filter(|((middle, _), _)| middle.dot(way) > 0.3);
        let (sum, count) = side.fold((0.0, 0.0), |(sum, count), (_, share)| (sum + share, count + 1.0));
        let wet: f32 = sum / count;
        if meets > 1.2 && wet > 0.0 {
            let rate = 5.0 * meets * meets * wet.min(0.6) * 2.0 * length;
            throws.push((rate.min(280.0), way, way * way.abs().dot(kind.body), Vec3::Y.cross(way) * length));
        }
    }
    let total: f32 = throws.iter().map(|it| it.0).sum();
    soaked.owed += total * dt;
    while soaked.owed >= 1.0 {
        soaked.owed -= 1.0;
        let mut pick = splasher.luck() * total;
        let Some(&(_, way, face, along)) = throws.iter().find(|it| {
            pick -= it.0;
            pick <= 0.0
        }) else {
            break;
        };
        let aside = splasher.between(-1.0, 1.0);
        let at = place + turn * (face + along * aside);
        let Some(level) = surface(&land, at, time) else { continue };
        let meets = own.dot(way);
        let out = turn * along.normalize_or_zero() * aside.signum();
        let velocity = speed * splasher.between(0.35, 0.95)
            + out * (meets * splasher.between(0.10, 0.60) * aside.abs().max(0.3))
            + Vec3::Y * (meets * splasher.between(0.12, 0.62)).min(7.5);
        let size = splasher.between(0.15, 0.38);
        splasher.throw(Vec3 { y: level + 0.02, ..at }, Vec3 { y: velocity.y.max(0.5), ..velocity }, size, level);
    }
    // And beside the wheels, which throw it up in sheets.
    if deep > 0.35 {
        return;
    }
    let fast = own.z.abs();
    for (index, hang) in kind.hangs().into_iter().enumerate() {
        let bottom = place + turn * (hang - Vec3::Y * (contact[index].1 + kind.radius(index)));
        let Some(level) = surface(&land, bottom, time) else { continue };
        let depth = level - bottom.y;
        if !contact[index].0 || !(0.006..0.5).contains(&depth) || fast < 0.8 {
            continue;
        }
        let mut count = 9.0 * fast * (depth / 0.07).min(1.0) * dt + splasher.luck();
        while count >= 1.0 {
            count -= 1.0;
            let outside = hang.x.signum() * if splasher.luck() < 0.75 { 1.0 } else { -1.0 };
            let side = turn * (Vec3::X * outside);
            let from = bottom + side * (0.6 * kind.wheel_width) + ahead * splasher.between(-0.25, 0.2);
            let velocity = speed * splasher.between(0.25, 0.80)
                + side * (fast * splasher.between(0.12, 0.48))
                + Vec3::Y * (fast * splasher.between(0.08, 0.36)).clamp(0.4, 5.0);
            // Fast wheels throw it further apart.
            let size = splasher.between(0.08, 0.22) * (0.7 + 0.07 * fast).min(2.2);
            splasher.throw(Vec3 { y: level + 0.01, ..from }, velocity, size, level);
        }
    }
}

/// Drops from the feet of somebody who walks, runs or falls into water. `before`
/// is how the legs stood at the step before, and how fast they fell.
pub fn paddle(land: &Land, person: &Person, before: (f32, Vec3, bool), splasher: &mut Splasher, time: f32) {
    let Some(level) = surface(land, person.feet, time) else { return };
    let depth = level - person.feet.y;
    if depth < 0.008 {
        return;
    }
    let ahead = way_of(person.facing);
    let side = vec3(-ahead.z, 0.0, ahead.x);
    let (stride, velocity, stood) = before;
    let drops = |splasher: &mut Splasher, at: Vec3, count: usize, force: f32| {
        for _ in 0..count {
            let way = Quat::from_rotation_y(splasher.between(0.0, std::f32::consts::TAU)) * Vec3::X;
            let velocity = way * (force * splasher.between(0.2, 0.7))
                + ahead * (person.pace * splasher.between(0.1, 0.7))
                + Vec3::Y * (force * splasher.between(0.4, 1.1)).clamp(0.5, 5.0);
            let size = splasher.between(0.05, 0.12) * (0.7 + 0.12 * force);
            splasher.throw(Vec3 { y: level + 0.01, ..at + way * 0.08 }, velocity, size, level);
        }
    };
    let fell = -velocity.y;
    if !stood && person.grounded && fell > 1.5 {
        drops(splasher, person.feet, (9.0 * fell) as usize, 0.55 * fell);
    }
    if person.grounded && person.pace > 0.4 {
        for (aside, phase) in [(0.095, 0.0), (-0.095, std::f32::consts::PI)] {
            // It comes down where the leg has swung ahead as far as it goes.
            let down = (stride + phase).cos() > 0.0 && (person.stride + phase).cos() <= 0.0;
            if down {
                // In deep water the feet stay below.
                let shallow = 1.0 - ((depth - 0.25) / 0.5).clamp(0.0, 0.85);
                let count = (5.0 + 5.5 * person.pace) * shallow;
                let at = person.feet + side * aside + ahead * (0.12 + 0.05 * person.pace);
                drops(splasher, at, count as usize, 0.5 + 0.42 * person.pace);
            }
        }
    }
}

/// A box in the water, as the waves feel it.
pub fn dip(key: u32, land: &Land, (middle, turn): (Vec3, Quat), half: Vec3, time: f32) -> Option<Dip> {
    let flat = |it: Vec3| vec2(it.x, it.z);
    let level = surface(land, middle, time)?;
    let (left, up, ahead) = (turn * Vec3::X, turn * Vec3::Y, turn * Vec3::Z);
    let way = flat(ahead).normalize_or(Vec2::Y);
    let right = right_of(way);
    let wide = |axis: Vec2| {
        half.x * flat(left).dot(axis).abs() + half.y * flat(up).dot(axis).abs() + half.z * flat(ahead).dot(axis).abs()
    };
    let steep = |axis: Vec3| (-axis.y / flat(axis).length().max(0.3)).clamp(-1.0, 1.0);
    let reach = reach(turn, half);
    let thick = (2.0 * half.y / up.y.abs().max(0.2)).min(2.0 * reach);
    let depth = level - (middle.y - 0.5 * thick);
    if depth <= 0.0 && level < middle.y - reach {
        return None;
    }
    // Far below the surface, nobody notices it.
    let sunk = (level - (middle.y + reach)).max(0.0);
    let shown = (-sunk / 0.25).exp();
    (shown > 0.02).then_some(Dip {
        key,
        middle: flat(middle),
        way,
        half: vec2(wide(way), wide(right)),
        depth: depth.min(thick) * shown,
        lean: vec2(steep(ahead), steep(-left)) * shown,
        most: thick * shown,
        churns: 0.0,
    })
}

/// What a car does to the water where it is drawn, with the middles of its wheels
/// in its own frame.
pub fn dips_of_car(first: u32, land: &Land, kind: &Kind, (place, turn): (Vec3, Quat), wheels: [Vec3; 4], time: f32) -> Vec<Dip> {
    if let Some(boat) = kind.hull {
        // Its keel is deeper than the rest of it, and its bow is narrow.
        let half = kind.body * vec3(0.8, 0.9, 0.9);
        let hull = dip(first, land, (place - turn * (kind.body - half) * Vec3::Z, turn), half, time);
        let hull = hull.map(|it| Dip { churns: 0.92, ..it });
        let floats = boat.float.into_iter().flat_map(|(at, long)| [1.0, -1.0].map(|side| (vec3(side * at.x, at.y + 0.09, at.z), long)));
        let floats = floats.zip(first + 1..).filter_map(|((at, long), key)| dip(key, land, (place + turn * at, turn), vec3(0.09, 0.09, long), time)).map(|it| Dip { churns: 0.3, ..it });
        return hull.into_iter().chain(floats).collect();
    }
    let hull = dip(first, land, (place, turn), kind.body, time);
    let cabin = dip(first + 1, land, (place + turn * kind.cabin_at, turn), kind.cabin, time);
    let mut dips: Vec<Dip> = hull.into_iter().chain(cabin).collect();
    // Below the hull they make no waves of their own.
    if hull.is_none_or(|it| it.depth < 0.12) {
        let half = vec3(0.5 * kind.wheel_width, kind.wheel_radius, 0.75 * kind.wheel_radius);
        let turning = wheels.into_iter().zip(first + 2..);
        dips.extend(turning.filter_map(|(at, key)| dip(key, land, (place + turn * at, turn), half, time)));
    }
    dips
}

/// What somebody standing or walking in water does to it, where they are drawn.
pub fn dips_of_person(land: &Land, (feet, facing): (Vec3, f32), person: &Person, time: f32) -> Vec<Dip> {
    let ahead = way_of(facing);
    let side = vec3(-ahead.z, 0.0, ahead.x);
    let turn = Quat::from_rotation_y(std::f32::consts::PI - facing);
    let moving = (person.pace / 1.2).clamp(0.0, 1.0);
    let running = ((person.pace - 2.4) / 2.0).clamp(0.0, 1.0);
    let swing = moving * (0.42 + 0.28 * running);
    let mut dips = Vec::new();
    for (key, aside, phase) in [(1, 0.095, 0.0), (2, -0.095, std::f32::consts::PI)] {
        let phase = person.stride + phase;
        // As in `figure::person`: the leg swings, and its foot is lifted on the way ahead.
        let lift = (0.05 * moving + 0.30 * swing) * phase.cos().max(0.0);
        let shin = feet + side * aside + ahead * (0.62 * (swing * phase.sin()).sin()) + Vec3::Y * lift;
        dips.extend(dip(key, land, (shin + Vec3::Y * 0.45, turn), vec3(0.065, 0.45, 0.075), time));
    }
    let hips = feet + Vec3::Y * 1.18;
    dips.extend(dip(3, land, (hips, turn), vec3(0.20, 0.28, 0.13), time));
    dips
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use studio_core::{HeightField, Network, Swell};
    use studio_town::Settled;

    use super::*;
    use crate::car::Pedals;
    use crate::kinds::{HATCH, Make};
    use crate::{RATE, STEP};

    /// A level world of 1 km with water of a depth on it.
    fn flooded(depth: f32) -> Surroundings {
        let land = Land {
            heights: Arc::new(HeightField::level(1024.0, 513)),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: Some(depth),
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

    /// Drives for a while, and returns how many drops flew.
    fn run(around: &mut Surroundings, car: &mut Car, pedals: Pedals, seconds: f32) -> usize {
        let mut splasher = Splasher::default();
        for step in 0..(seconds * RATE) as usize {
            car.drive(around, pedals, STEP);
            car.swim(around, pedals, &mut splasher, (step as f32 * STEP, STEP));
            around.world.step();
            car.settle(around);
        }
        splasher.thrown.len()
    }

    #[test]
    fn a_car_floats_low_and_paddles_slowly() {
        let mut around = flooded(3.0);
        // Dropped from a metre above the water.
        let mut car = Car::new(&mut around, &Make::stand_in(), vec3(0.0, 4.0 - HATCH.ride(), 0.0), 0.0, [200, 0, 0]);
        let drops = run(&mut around, &mut car, Pedals::default(), 6.0);
        let (place, turn) = car.now;
        let above = place.y - 3.0;
        println!("floats {above:.2} m above the water, level {:.3}, {drops} drops", (turn * Vec3::Y).y);
        assert!((-0.25..0.15).contains(&above), "its middle lies {above} m above the water");
        assert!((turn * Vec3::Y).y > 0.97, "it floats level");
        assert!(drops > 30, "it threw only {drops} drops");
        run(&mut around, &mut car, Pedals { throttle: 1.0, ..Pedals::default() }, 8.0);
        println!("paddles at {:.2} m/s", car.speed);
        assert!((0.5..2.5).contains(&car.speed), "it paddles at {} m/s", car.speed);
    }

    #[test]
    fn water_stops_a_fast_car() {
        // Up to the doors, and dry.
        let speeds = [0.35, -1.0].map(|depth: f32| {
            let mut around = flooded(depth);
            let mut car = Car::new(&mut around, &Make::stand_in(), Vec3::ZERO, 0.0, [200, 0, 0]);
            run(&mut around, &mut car, Pedals::default(), 1.0);
            run(&mut around, &mut car, Pedals { throttle: 1.0, ..Pedals::default() }, 6.0);
            println!("{:.1} m/s in {depth} m of water, wheels {:?}", car.speed, car.contact());
            car.speed
        });
        assert!(speeds[0] < 0.6 * speeds[1] && speeds[0] > 1.5, "{speeds:?}");
    }

    /// What reaches deeper on one side has to say so.
    #[test]
    fn a_car_dips_with_its_nose() {
        let around = flooded(3.0);
        let down = Quat::from_rotation_x(0.2);
        let dips = dips_of_car(10, &around.land, &HATCH, (vec3(0.0, 3.0, 0.0), down), HATCH.wheels, 0.0);
        let hull = dips[0];
        println!("{hull:?}");
        assert!((hull.depth - HATCH.body.y).abs() < 0.05);
        assert!(hull.lean.x > 0.15 && hull.lean.y.abs() < 1e-3);
        assert!(hull.way.abs_diff_eq(Vec2::Y, 1e-5));
        // In the air it does nothing.
        assert!(dips_of_car(10, &around.land, &HATCH, (vec3(0.0, 5.0, 0.0), down), HATCH.wheels, 0.0).is_empty());
    }
}
