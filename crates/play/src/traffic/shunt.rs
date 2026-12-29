//! How a car gets into its lane from wherever it stands, if that is not simply ahead of it: out of a parking space, around a
//! post, or round in a lane that is too narrow for that in one go. The way is looked for in strides, forwards and backwards,
//! with the wheels straight or turned, and always on from where it looks best so far (Dolgov and others 2008, hybrid A*).

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::f32::consts::TAU;

use glam::{Mat3, Quat, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use rapier3d::prelude::*;
use studio_core::right_of;

use super::{Roadbed, Walking};
use crate::car::{Car, Pedals, REVERSE_PUSH};
use crate::kinds::{Kind, LOCK};
use crate::land::{Surroundings, kind};
use crate::math::{pose, to_physics, turn_between};
use crate::rolling::Rolling;

/// How long a stride is, in metres, how far the wheels are turned in it, from -1 for left to 1 for right, and how much of
/// what they could do at most that is.
const STRIDE: f32 = 1.0;
const BENDS: [f32; 5] = [-1.0, -0.5, 0.0, 0.5, 1.0];
const TURNED: f32 = 0.92;
/// A metre backwards is as bad as so many forwards, and to change from one to the other as so many metres.
const BACKWARDS: f32 = 1.5;
const CHANGES: f32 = 3.0;
/// To stand almost where it has stood before does not help: so close together, in metres, and in so many parts of a full
/// turn.
const CELL: f32 = 0.7;
const FACES: f32 = 24.0;
/// It looks on from so many places at most, and from so many in each step of the physics. How much more the metres that are
/// left count than those behind it: whoever is eager finds a way sooner, which does not have to be the best one.
const MOST: usize = 6000;
const AT_ONCE: usize = 60;
const EAGER: f32 = 1.35;
/// It is in its lane once it is so close to the middle of that, in metres, and turned away from it by no more than that, in
/// radians.
const THERE: (f32, f32) = (0.55, 0.22);
/// So much room is left around it, in metres: usually, and in the first strides, for whatever it touches already.
const SPARE: [f32; 2] = [0.22, -0.06];
const FIRST: u8 = 2;
/// What is lower than the first one goes under the car, in metres, and what is higher than the second one is above it.
const HIGH: [f32; 2] = [0.36, 1.30];
/// So many metres up or down in one metre are too steep, and in deeper water than that it does not go. Any of them gets over
/// something that is so high, like a kerb.
const STEEP: f32 = 0.34;
const DEEP: f32 = 0.25;
const KERB: f32 = 0.18;
/// How fast it goes, forwards and backwards, in metres a second, how softly it stops, and how far ahead it steers for.
const FAST: [f32; 2] = [2.7, 1.9];
const STOPS: f32 = 0.9;
const AIMS: f32 = 1.9;
/// Whoever is in the way of the next strides, or comes there, is let through, if they are no further from its sides than that,
/// in metres: at first, and once it has waited for a while. It takes so many seconds for each stride.
const LOOKS: [(usize, f32); 2] = [(5, 0.5), (3, 0.15)];
const TAKES: f32 = 0.45;

/// How a car stands: the middle between its back wheels, which way it faces, as an angle, and how high the ground is.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stand {
    pub place: Vec2,
    pub faces: f32,
    pub level: f32,
}

impl Stand {
    pub fn of(car: &Car) -> Self {
        let (place, turn) = car.now;
        let (rear, ahead) = (place + turn * car.kind.wheels[2].with_x(0.0), turn * Vec3::Z);
        Self { place: rear.xz(), faces: ahead.xz().to_angle(), level: place.y - car.kind.ride() }
    }

    pub fn ahead(&self) -> Vec2 {
        Vec2::from_angle(self.faces)
    }

    /// Where it is so many metres further, less than nothing for backwards, on a bend to the right: one divided by its radius.
    fn after(&self, metres: f32, bend: f32) -> Self {
        let turned = bend * metres;
        Self { place: self.place + Vec2::from_angle(self.faces + 0.5 * turned) * metres, faces: self.faces + turned, ..*self }
    }

    /// What it takes up there.
    pub fn takes(&self, kind: &Kind) -> Rolling {
        let ahead = self.ahead();
        let place = self.place - ahead * kind.wheels[2].z;
        Rolling { key: 0, place, level: self.level, velocity: Vec2::ZERO, ahead, half: vec2(kind.body.x, kind.body.z), turns: 0.0, minds: false }
    }
}

/// What a car has around it that wants to get out of somewhere.
pub(super) struct Room<'a> {
    pub around: &'a Surroundings,
    pub bed: &'a Roadbed<'a>,
    pub kind: &'static Kind,
    /// All other cars that stand there.
    pub cars: Vec<Rolling>,
}

impl Room<'_> {
    /// Whether it could stand there with so many metres left on all sides. Then how high the ground is there.
    pub fn holds(&self, at: Stand, spare: f32) -> Option<Stand> {
        let own = at.takes(self.kind);
        let (half, right) = (own.half, right_of(own.ahead));
        let ground = |way: Vec2| self.bed.at(own.place + way, at.level);
        // It stands on its wheels.
        let (nose, tail) = (self.kind.wheels[0].z, self.kind.wheels[2].z);
        let [front, back] = [nose, tail].map(|it| ground(own.ahead * it));
        let [one, other] = [1.0, -1.0].map(|it| ground(right * it * half.x));
        let climbs = (front - back) / (nose - tail);
        let level = back - climbs * tail;
        let steep = climbs.abs() > STEEP || (one - other).abs() > STEEP * 2.0 * half.x + 0.1;
        // In a dip it would dig its nose or its tail into the ground, and on a hump its belly.
        let clears = (self.kind.ride() - self.kind.body.y).max(KERB);
        let digs = spare > 0.0 && [half.y, 0.0, -half.y].iter().any(|it| ground(own.ahead * *it) - level - climbs * it > clears);
        let middle = vec3(own.place.x, level, own.place.y);
        let wet = self.around.land.water_around(middle + Vec3::Y * 0.3).is_some_and(|it| it - level > DEEP);
        let there = Stand { level, ..at };
        if steep || digs || (level - at.level).abs() > 0.6 || wet || self.cars.iter().any(|it| there.takes(self.kind).meets(it, spare)) {
            return None;
        }
        let ahead = vec3(own.ahead.x, climbs, own.ahead.y).normalize_or(Vec3::Z);
        let left = Vec3::Y.cross(ahead).normalize_or(Vec3::X);
        let up = ahead.cross(left);
        let shape = Cuboid::new(to_physics(vec3(half.x + spare, 0.5 * (HIGH[1] - HIGH[0]), half.y + spare)));
        let at = pose(middle + up * 0.5 * (HIGH[0] + HIGH[1]), Quat::from_mat3(&Mat3::from_cols(left, up, ahead)));
        let solid = |_: ColliderHandle, it: &Collider| ![kind::GROUND, kind::LOOSE, kind::PEOPLE].contains(&it.user_data);
        let filter = QueryFilter::only_fixed().exclude_sensors().predicate(&solid);
        let queries = self.around.world.query_pipeline_with_filter(filter);
        queries.intersect_shape(at, &shape).next().is_none().then_some(there)
    }
}

/// One of the strides that have been looked at.
#[derive(Clone, Copy)]
struct Tried {
    stand: Stand,
    backwards: bool,
    cost: f32,
    /// Which one is before it, and how many there are up to it, if they are only a few.
    before: usize,
    count: u8,
}

/// Looks for the way, a little of it in every step.
pub(super) struct Search {
    /// Where it may end, and which way the car has to face there.
    goals: Vec<(Vec2, f32)>,
    /// The radius of the tightest bend.
    tightest: f32,
    all: Vec<Tried>,
    /// Those from which it has not looked on yet, whichever looks best first.
    open: BinaryHeap<Reverse<(u32, usize)>>,
    /// What it takes at best to stand somewhere.
    known: HashMap<(i32, i32, i32, bool), f32>,
    looked: usize,
}

impl Search {
    pub fn new(from: Stand, goals: &[(Vec2, Vec2)], kind: &Kind) -> Self {
        Self {
            goals: goals.iter().map(|it| (it.0, it.1.to_angle())).collect(),
            tightest: kind.wheelbase() / (TURNED * LOCK).tan(),
            all: vec![Tried { stand: from, backwards: false, cost: 0.0, before: 0, count: 0 }],
            open: BinaryHeap::from([Reverse((0, 0))]),
            known: HashMap::new(),
            looked: 0,
        }
    }

    /// Looks on for a step. As soon as it is done it tells the way, or that there is none.
    pub fn goes_on(&mut self, room: &Room<'_>) -> Option<Option<Shunt>> {
        for _ in 0..AT_ONCE {
            let next = self.open.pop().filter(|_| self.looked < MOST);
            let Some(Reverse((_, index))) = next else { return Some(None) };
            self.looked += 1;
            if index > 0 && !self.all[index].backwards && self.is_there(&self.all[index].stand) {
                return Some(Some(self.way_to(index)));
            }
            self.look_on(index, room);
        }
        None
    }

    /// At least so many metres are left from there.
    fn left(&self, it: &Stand) -> f32 {
        let each = self.goals.iter().map(|&(place, faces)| it.place.distance(place).max(self.tightest * turn_between(it.faces, faces).abs()));
        each.fold(f32::MAX, f32::min)
    }

    fn is_there(&self, it: &Stand) -> bool {
        self.goals.iter().any(|&(place, faces)| {
            let (way, away) = (Vec2::from_angle(faces), it.place - place);
            away.dot(way).abs() < 1.6 && away.perp_dot(way).abs() < THERE.0 && turn_between(it.faces, faces).abs() < THERE.1
        })
    }

    /// Tries all strides that one can make from there.
    fn look_on(&mut self, index: usize, room: &Room<'_>) {
        let cell = |it: &Stand, backwards: bool| {
            let [x, y] = (it.place / CELL).to_array().map(|it| it.floor() as i32);
            (x, y, (it.faces.rem_euclid(TAU) / TAU * FACES) as i32, backwards)
        };
        let last = self.all[index];
        if self.known.get(&cell(&last.stand, last.backwards)).is_some_and(|it| *it < last.cost) {
            // It has found a better way to there since.
            return;
        }
        for backwards in [false, true] {
            let changes = index > 0 && backwards != last.backwards;
            let far = if backwards { -STRIDE } else { STRIDE };
            let costs = STRIDE * if backwards { BACKWARDS } else { 1.0 } + if changes { CHANGES } else { 0.0 };
            for turned in BENDS {
                let next = last.stand.after(far, turned / self.tightest);
                let cost = last.cost + costs + 0.08 * turned.abs();
                let there = cell(&next, backwards);
                if self.known.get(&there).is_some_and(|it| *it <= cost) {
                    continue;
                }
                let Some(stand) = room.holds(next, SPARE[usize::from(last.count < FIRST)]) else { continue };
                self.known.insert(there, cost);
                self.open.push(Reverse((((cost + EAGER * self.left(&stand)) * 100.0) as u32, self.all.len())));
                self.all.push(Tried { stand, backwards, cost, before: index, count: last.count.saturating_add(1) });
            }
        }
    }

    fn way_to(&self, index: usize) -> Shunt {
        let mut strides = Vec::new();
        let mut next = index;
        while next > 0 {
            strides.push((self.all[next].stand, self.all[next].backwards));
            next = self.all[next].before;
        }
        strides.push((self.all[0].stand, false));
        strides.reverse();
        Shunt { strides, at: 0, waits: false }
    }
}

pub(super) struct Shunt {
    /// How the car stands after each stride, and whether it goes backwards to get there. The first one is how it stands now.
    strides: Vec<(Stand, bool)>,
    /// The one that it has come to last.
    at: usize,
    /// It lets somebody through.
    pub waits: bool,
}

impl Shunt {
    pub fn is_over(&self) -> bool {
        self.at + 1 >= self.strides.len()
    }

    /// Up to which stride it goes on without changing its direction, and whether that is backwards.
    fn run(&self) -> (usize, bool) {
        let backwards = self.strides.get(self.at + 1).is_some_and(|it| it.1);
        let more = self.strides[self.at + 1..].iter().take_while(|it| it.1 == backwards).count();
        (self.at + more, backwards)
    }

    /// How many metres are left until it stops, or changes its direction.
    fn left(&self, car: &Car) -> f32 {
        let (end, backwards) = self.run();
        let stand = self.strides[end].0;
        let way = if backwards { -stand.ahead() } else { stand.ahead() };
        let last = (stand.place - Stand::of(car).place).dot(way);
        if end - self.at > 2 { last.max((end - self.at - 1) as f32 * STRIDE) } else { last }
    }

    /// The car has moved on.
    pub fn goes_on(&mut self, car: &Car) {
        if self.is_over() {
            return;
        }
        let place = Stand::of(car).place;
        let (end, _) = self.run();
        let away = |it: &usize| self.strides[*it].0.place.distance_squared(place);
        let near = (self.at..=(self.at + 3).min(end)).min_by(|a, b| away(a).total_cmp(&away(b))).unwrap_or(self.at);
        let stops = self.left(car) < 0.12;
        self.at = if stops && car.speed.abs() < 0.3 { end } else { near.min(end - 1) };
    }

    /// Whether somebody would be hit on the next few metres. Whoever has no patience any more looks less far.
    pub fn is_held_up(&self, kind: &Kind, cars: &[Rolling], people: &[Walking], patient: bool) -> bool {
        let (looks, beside) = LOOKS[usize::from(!patient)];
        let (end, _) = self.run();
        let now = self.strides[self.at].0.takes(kind);
        self.strides[self.at..=end].iter().take(looks).enumerate().skip(1).any(|(count, (stand, _))| {
            let (own, soon) = (stand.takes(kind), TAKES * count as f32);
            // What stands so close to it already has not kept it from getting here.
            let stops = |it: &Rolling| own.meets(it, 0.05) && !now.meets(it, 0.05);
            let meets = |it: &Rolling| [soon, soon + 0.6].iter().any(|time| own.meets(&it.after(*time), beside));
            let hits = |it: &Walking| (it.level - own.level).abs() < 2.0 && own.out(it.place + it.velocity * soon, beside).is_some();
            cars.iter().any(|it| if it.velocity.length() > 0.5 { meets(it) } else { stops(it) }) || people.iter().any(hits)
        })
    }

    /// How fast the car should get faster in the direction in which it goes, whether that is backwards, and how far its front
    /// wheels should be turned to the right, in radians. Nothing if it has to stand still.
    pub fn wants(&self, car: &Car) -> (Option<f32>, bool, f32) {
        let (end, backwards) = self.run();
        let toward = if backwards { -1.0 } else { 1.0 };
        let (own, last) = (Stand::of(car), self.strides[end].0);
        // Steers for a place on the way, or beyond its end.
        let on = self.strides[self.at].0;
        let along = (own.place - on.place).dot(on.ahead() * toward).clamp(-0.5, 1.0) * STRIDE + AIMS;
        let index = self.at + (along / STRIDE) as usize;
        let aim = if index >= end {
            last.place + last.ahead() * toward * (along - (end - self.at) as f32 * STRIDE)
        } else {
            self.strides[index].0.place.lerp(self.strides[index + 1].0.place, (along / STRIDE).fract())
        };
        let to = aim - own.place;
        let bend = 2.0 * to.dot(right_of(own.ahead())) / to.length_squared().max(0.25);
        let turned = (car.kind.wheelbase() * bend).atan();
        let wanted = if self.waits { 0.0 } else { (2.0 * STOPS * self.left(car).max(0.0)).sqrt().min(FAST[usize::from(backwards)]) };
        let goes = car.speed * toward;
        let gains = (wanted > 0.15 || goes.abs() > 0.3).then(|| (2.0 * (wanted - goes)).clamp(-3.0, 1.4));
        (gains, backwards, turned)
    }
}

/// What the pedals do for a car to get faster by so many metres a second, every second, in the direction in which it goes.
pub(super) fn press(car: &Car, gains: f32, backwards: bool) -> Pedals {
    // How much the brakes do at most, and what the engine alone takes from its speed.
    const BRAKES: f32 = 8.4;
    const ENGINE: f32 = 0.8;
    if backwards != car.in_reverse() {
        // It first has to stand, and then finds the other gear.
        return match backwards {
            true => Pedals { brake: 0.65, ..Pedals::default() },
            false => Pedals { throttle: 0.35, ..Pedals::default() },
        };
    }
    let climbs = 9.81 * (car.now.1 * Vec3::Z).y * if backwards { -1.0 } else { 1.0 };
    let needs = gains + climbs;
    let most = (car.kind.power / car.speed.abs().max(1.0)).min(car.kind.push) / car.kind.mass * if backwards { REVERSE_PUSH } else { 1.0 };
    let (goes, stops) = if needs > -0.3 { ((needs / most).clamp(0.0, 1.0), 0.0) } else { (0.0, ((-needs - ENGINE) / BRAKES).clamp(0.0, 1.0)) };
    let (throttle, brake) = if backwards { (stops, goes) } else { (goes, stops) };
    Pedals { throttle, brake, ..Pedals::default() }
}
