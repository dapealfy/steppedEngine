//! The toll gates on the highways. A barrier closes each of their lanes and opens for whoever comes: everybody else
//! has paid by then, and the player pays as he gets there. Without the money it stays shut for him. If he goes through
//! all the same, the police want him at once.

use glam::{Quat, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use rapier3d::prelude::*;
use studio_core::BuildingKind;
use studio_town::toll::{self, LANES, PART, PARTS};
use studio_town::{Lot, Mesh};

use crate::land::{FURNITURE, Land, Surroundings, kind};
use crate::loose::Landed;
use crate::math::{from_physics, from_pose, pose, to_physics};
use crate::purse::written;
use crate::rolling::Rolling;
use crate::{Play, STEP};

/// What it costs each time, in rusos, and how badly the police want whoever goes through without paying.
const COSTS: i64 = 5_000;
const WANTED: usize = 2;
/// Further away from the player than this, in metres, nobody sees whether a gate is open, and nothing happens there.
const FAR: f32 = 160.0;
/// Whoever is within so many metres of the middle of a lane is in it.
const HALF: f32 = 1.8;
/// A barrier opens for a car that is so close to it, in metres, for somebody on foot, and for whoever gets there
/// within so many seconds. So many seconds before that the player is told that he does not have the money.
const CLOSE: f32 = 7.0;
const ON_FOOT: f32 = 2.5;
const SOON: f32 = 1.0;
const TOLD: f32 = 3.5;
/// Seconds from shut to open, and how far open it is, from 0 to 1, once it no longer stops a car.
const TAKES: f32 = 0.8;
const PASSES: f32 = 0.5;
/// It shuts again once whoever has gone through is so many metres behind it.
const BEHIND: f32 = 0.6;
/// The next time costs the player something again once he has been so far from the middle of the gate, in metres.
const AGAIN: f32 = 16.0;
/// A car that is faster than this, in metres a second, breaks a barrier off, and keeps that share of its speed.
const BREAKS: f32 = 2.5;
const KEEPS: f32 = 0.92;
/// A slower one that is so close to it, in metres, has to push against it for so many seconds.
const LEANS: f32 = 0.25;
const GIVES_WAY: f32 = 0.6;
/// A piece of it lies around for so many seconds, and weighs so many kilograms. A jolt of so many metres a second is
/// a hit.
const LASTS: f32 = 45.0;
const WEIGHS: f32 = 2.5;
const HITS: f32 = 0.9;

/// How it is about the player and the money at a gate.
#[derive(Clone, Copy, PartialEq)]
enum Fare {
    Owed,
    /// He may go through once.
    Paid,
    /// He has gone through, and is still close to it.
    Used,
}

#[derive(Default)]
struct Barrier {
    /// How far it was open after the last two steps, from 0 for shut to 1.
    before: f32,
    open: f32,
    /// Only a stump of it is left.
    broken: bool,
    /// For so many seconds the player has pushed against it.
    pushed: f32,
    /// What stops a car while it is shut.
    stops: Option<ColliderHandle>,
}

struct Gate {
    lot: Lot,
    barriers: [Barrier; LANES.len()],
    fare: Fare,
    /// How far into the lot the player was in the last step, if he drove there.
    was: Option<f32>,
}

/// Somebody at a gate or on the way there, in metres to the right of the middle of the road and into the lot.
struct Comer {
    /// Its place among the cars that can break something.
    car: Option<usize>,
    at: Vec2,
    velocity: Vec2,
    half: Vec2,
    /// A barrier opens for it from so far away, in metres, even if it stands there.
    close: f32,
    /// The player drives it, and has to pay. How hard he wants to go on into the lot, from -1 to 1.
    pays: bool,
    pushes: f32,
}

/// The same as seen from the barrier of the lane that it is in.
struct Near<'a> {
    who: &'a Comer,
    /// Metres that are left to it, less than nothing below it, and how fast they get less.
    left: f32,
    speed: f32,
    /// How hard the player wants to go through it.
    pushes: f32,
}

/// Two parts of a barrier that have come off together.
struct Piece {
    body: RigidBodyHandle,
    before: (Vec3, Quat),
    now: (Vec3, Quat),
    velocity: Vec3,
    /// Seconds until it is gone, and since it last hit something.
    left: f32,
    rest: f32,
}

/// All toll gates, and what lies around of their barriers.
#[derive(Default)]
pub(crate) struct Tolls {
    gates: Vec<Gate>,
    pieces: Vec<Piece>,
    /// He is on his way to one of them without the money for it.
    lacks: bool,
}

impl Comer {
    /// How it is about the barrier of a lane, for whoever is in that lane.
    fn near(&self, lot: &Lot, lane: usize) -> Option<Near<'_>> {
        let between = toll::inward(lot, lane) - self.at.y;
        let toward = between.signum();
        let is_there = (self.at.x - LANES[lane]).abs() < HALF + self.half.x;
        is_there.then(|| Near { who: self, left: between.abs() - self.half.y, speed: self.velocity.y * toward, pushes: self.pushes * toward })
    }
}

impl Near<'_> {
    /// Whether it gets there within so many seconds, stands right in front of it, or is not quite through yet.
    fn comes(&self, seconds: f32) -> bool {
        self.left < BEHIND || self.speed > -0.5 && self.left < self.who.close + seconds * self.speed.max(0.0)
    }
}

impl Piece {
    fn new(around: &mut Surroundings, now: (Vec3, Quat), velocity: Vec3, spin: Vec3) -> Self {
        let body = RigidBodyBuilder::dynamic()
            .pose(pose(now.0, now.1))
            .linvel(to_physics(velocity))
            .angvel(to_physics(spin))
            .angular_damping(0.6)
            .linear_damping(0.05);
        let collider = ColliderBuilder::cuboid(PART, 0.05, 0.025)
            .mass(WEIGHS)
            .friction(0.6)
            .restitution(0.3)
            .user_data(kind::LOOSE)
            // It begins right in front of the car that has broken it off, and shall not lift that.
            .collision_groups(InteractionGroups::new(Group::GROUP_2, !Group::GROUP_3, InteractionTestMode::And));
        let (body, _) = around.world.insert(body, collider);
        Self { body, before: now, now, velocity, left: LASTS, rest: 0.0 }
    }
}

/// What stops a car while the barrier of a lane is shut. It reaches down to where every car has its nose, and is not
/// in the way of a camera.
fn bar(lot: &Lot, lane: usize) -> ColliderBuilder {
    let [from, to] = toll::barrier(lot, lane, 0.0);
    let turn = Quat::from_rotation_y(lot.into.x.atan2(lot.into.y));
    ColliderBuilder::cuboid(0.5 * from.distance(to), 0.35, 0.03)
        .position(pose(0.5 * (from + to) - Vec3::Y * 0.2, turn))
        .user_data(kind::POST)
        .collision_groups(InteractionGroups::new(FURNITURE, Group::ALL, InteractionTestMode::And))
}

impl Gate {
    /// Nobody is around: all of it is whole and shut again.
    fn renews(&mut self, around: &mut Surroundings) {
        for it in &mut self.barriers {
            if let Some(stops) = std::mem::take(it).stops {
                around.world.remove_collider(stops);
            }
        }
        self.was = None;
        if self.fare == Fare::Used {
            self.fare = Fare::Owed;
        }
    }

    /// Everybody who is there or on the way. `pushes` says how hard the player wants to drive on, from -1 to 1.
    fn comers(&self, play: &Play, pushes: f32) -> Vec<Comer> {
        let lot = &self.lot;
        let own = |way: Vec2| vec2(way.dot(lot.right()), way.dot(lot.into));
        // In a scene of the story somebody else has paid for him.
        let watches = play.story.as_ref().is_some_and(|it| it.leads());
        let drives = play.driving.map(|it| play.cars[it].key);
        let player = play.player();
        let walks = player.on_foot.then(|| Rolling {
            key: 0,
            place: player.feet.xz(),
            level: player.feet.y,
            velocity: player.velocity,
            ahead: lot.into,
            half: Vec2::splat(0.3),
            turns: 0.0,
            minds: false,
        });
        let comer = |it: Rolling| {
            let is_his = drives == Some(it.key);
            let away = lot.distance(it.place).max(0.0);
            // The road may rise or fall on the way there. Whoever is higher or lower than that is on another one, or in
            // the air.
            let is_on_it = (it.level - lot.level).abs() < 2.5 + 0.06 * away;
            is_on_it.then(|| Comer {
                car: play.cars.iter().position(|car| car.key == it.key),
                at: own(it.place - lot.front),
                velocity: own(it.velocity),
                half: vec2(it.reach(lot.right()), it.reach(lot.into)),
                close: if it.key == 0 { ON_FOOT } else { CLOSE },
                pays: is_his && !watches,
                pushes: if is_his { pushes * it.ahead.dot(lot.into) } else { 0.0 },
            })
        };
        play.rolling().into_iter().chain(walks).filter_map(comer).collect()
    }

    /// The player pays once he comes to one of the barriers, or wherever else he gets past them. If he can't, the police
    /// want him for that. Tells whether he is on his way there without the money.
    fn charges(&mut self, play: &mut Play, comers: &[Comer]) -> bool {
        let Some(it) = comers.iter().find(|it| it.pays) else {
            self.was = None;
            return false;
        };
        let lot = self.lot;
        if self.fare == Fare::Used && (it.at.y - 0.5 * lot.depth).abs() > AGAIN {
            self.fare = Fare::Owed;
        }
        let comes = |seconds: f32| (0..LANES.len()).filter_map(|lane| it.near(&lot, lane)).any(|it| it.comes(seconds));
        if self.fare == Fare::Owed && comes(SOON) && play.pocket.purse.pay("Toll", COSTS) {
            self.fare = Fare::Paid;
            let next = (0..LANES.len()).find(|lane| it.near(&lot, *lane).is_some_and(|it| it.comes(SOON)));
            if let (Some(lane), Some(hearing)) = (next, &mut play.hearing) {
                let [from, to] = toll::barrier(&lot, lane, 0.0);
                hearing.takes_toll(0.5 * (from + to));
            }
        }
        // He is past them once he gets over the line on which the closest of them is, whether he opens it or not.
        let away = |lane: usize| (it.at.x - LANES[lane]).abs();
        let lane = (0..LANES.len()).min_by(|a, b| away(*a).total_cmp(&away(*b))).unwrap_or(0);
        let line = toll::inward(&lot, lane);
        // Whoever is somewhere else all of a sudden has not driven there.
        let was = self.was.replace(it.at.y).filter(|was| (it.at.y - was).abs() < 3.0);
        if was.is_some_and(|was| (was < line) != (it.at.y < line)) && it.at.x.abs() < 0.5 * lot.width {
            if self.fare == Fare::Owed && !play.pocket.purse.pay("Toll", COSTS) {
                play.wanted_for(WANTED);
            }
            self.fare = Fare::Used;
        }
        self.fare == Fare::Owed && comes(TOLD)
    }

    /// Opens or shuts the barrier of a lane, or lets a car break it off. Then its pieces are added to the others.
    fn tends(&mut self, play: &mut Play, lane: usize, comers: &[Comer], pieces: &mut Vec<Piece>) {
        let lot = self.lot;
        let owes = self.fare == Fare::Owed;
        let near: Vec<Near<'_>> = comers.iter().filter_map(|it| it.near(&lot, lane)).collect();
        let barrier = &mut self.barriers[lane];
        // It opens for whoever gets there next, and does not come down on anybody.
        let next = near.iter().filter(|it| it.comes(SOON)).min_by(|a, b| a.left.total_cmp(&b.left));
        let below = barrier.open >= PASSES && near.iter().any(|it| it.left < 0.0);
        let opens = below || next.is_some_and(|it| !(it.who.pays && owes));
        let step = STEP / TAKES;
        barrier.before = barrier.open;
        barrier.open = (barrier.open + if opens { step } else { -step }).clamp(0.0, 1.0);
        if barrier.broken {
            return;
        }
        if barrier.open >= PASSES {
            barrier.pushed = 0.0;
            if let Some(stops) = barrier.stops.take() {
                play.around.world.remove_collider(stops);
            }
            return;
        }
        if barrier.stops.is_none() {
            barrier.stops = Some(play.around.world.insert_collider(bar(&lot, lane), None));
        }
        let leans = |it: &Near<'_>| it.left < LEANS && it.pushes > 0.3;
        barrier.pushed = if near.iter().any(leans) { barrier.pushed + STEP } else { 0.0 };
        let gives_way = barrier.pushed > GIVES_WAY;
        // Before it stops the car, so that this feels nothing of it but what is said here.
        let through = |it: &Near<'_>| it.speed > BREAKS && it.left < it.speed * STEP + 0.2 || gives_way && leans(it);
        let hit = near.iter().find_map(|it| it.who.car.filter(|_| through(it)).map(|car| (it.who, car)));
        let Some((who, car)) = hit else { return };
        let middle = play.cars[car].now.0;
        let body = play.cars[car].body;
        let Some(body) = play.around.world.bodies.get_mut(body) else { return };
        let velocity = from_physics(body.linvel());
        body.set_linvel(to_physics(KEEPS * velocity), true);
        barrier.broken = true;
        if let Some(stops) = barrier.stops.take() {
            play.around.world.remove_collider(stops);
        }
        let [from, to] = toll::barrier(&lot, lane, barrier.open);
        // A stump of it stays, and the rest flies off ahead of the car and out of its way.
        let turn = Quat::from_rotation_arc(Vec3::X, (to - from).normalize());
        let right = lot.right();
        for part in (1..PARTS).step_by(2) {
            let place = from.lerp(to, (part + 1) as f32 / PARTS as f32);
            let aside = 2.5 * right * (place - middle).xz().dot(right).clamp(-1.0, 1.0);
            let luck = &mut play.splasher;
            let flies = 1.15 * velocity + vec3(aside.x, luck.between(2.0, 4.0), aside.y);
            let spins = vec3(luck.between(-6.0, 6.0), luck.between(-6.0, 6.0), luck.between(-6.0, 6.0));
            pieces.push(Piece::new(&mut play.around, (place, turn), flies, spins));
        }
        if let Some(hearing) = &mut play.hearing {
            hearing.snaps(0.5 * (from + to));
        }
        if who.pays && owes {
            self.fare = Fare::Used;
            play.wanted_for(WANTED);
        }
    }
}

impl Tolls {
    pub fn new(land: &Land) -> Self {
        let lots = land.settled.lots.iter().filter(|it| it.kind == BuildingKind::TollGate);
        let gates = lots.map(|it| Gate { lot: *it, barriers: Default::default(), fare: Fare::Owed, was: None }).collect();
        Self { gates, ..Self::default() }
    }

    fn go_on(&mut self, play: &mut Play, pushes: f32) {
        self.lacks = false;
        let around = play.focus().0.xz();
        for gate in &mut self.gates {
            if gate.lot.distance(around) > FAR {
                gate.renews(&mut play.around);
                continue;
            }
            let comers = gate.comers(play, pushes);
            self.lacks |= gate.charges(play, &comers);
            for lane in 0..LANES.len() {
                gate.tends(play, lane, &comers, &mut self.pieces);
            }
        }
    }

    /// After the world has moved on. Returns which of the pieces have just hit something.
    pub fn settle(&mut self, around: &mut Surroundings) -> Vec<Landed> {
        let mut landed = Vec::new();
        for it in &mut self.pieces {
            it.before = it.now;
            it.left -= STEP;
            it.rest += STEP;
            let Some(body) = around.world.bodies.get(it.body) else { continue };
            it.now = from_pose(body.position());
            let velocity = from_physics(body.linvel());
            let hard = (velocity - it.velocity + Vec3::Y * 9.81 * STEP).length();
            it.velocity = velocity;
            if hard > HITS && it.rest > 0.09 {
                it.rest = 0.0;
                landed.push(Landed { at: it.now.0, hard, mass: WEIGHS, plastic: false });
            }
        }
        for it in self.pieces.extract_if(.., |it| it.left <= 0.0) {
            around.world.remove_body(it.body);
        }
        landed
    }

    /// Draws the barriers that one sees from there, and what lies around of others, between the last two steps.
    pub fn show(&self, mesh: &mut Mesh, around: Vec2, share: f32) {
        for gate in self.gates.iter().filter(|it| it.lot.distance(around) < FAR) {
            for (lane, it) in gate.barriers.iter().enumerate() {
                let open = it.before + (it.open - it.before) * share;
                let [from, to] = toll::barrier(&gate.lot, lane, open * open * (3.0 - 2.0 * open));
                let parts = if it.broken { 1 } else { PARTS };
                toll::stripes(mesh, [from, from.lerp(to, parts as f32 / PARTS as f32)], 0, parts);
            }
        }
        for it in &self.pieces {
            let ((a, p), (b, q)) = (it.before, it.now);
            let (middle, half) = (a.lerp(b, share), p.slerp(q, share) * Vec3::X * PART);
            toll::stripes(mesh, [middle - half, middle + half], 1, 2);
        }
    }
}

impl Play {
    /// One step for all toll gates. `pushes` says how hard the player wants to drive on, from -1 to 1.
    pub(crate) fn tend_tolls(&mut self, pushes: f32) {
        let mut tolls = std::mem::take(&mut self.tolls);
        tolls.go_on(self, pushes);
        self.tolls = tolls;
    }

    /// What the player is told on his way to a toll gate without the money for it, and how much of that is seen.
    pub fn toll_line(&self) -> Option<(String, f32)> {
        self.tolls.lacks.then(|| (format!("The toll is {}. You don't have that.", written(COSTS)), 1.0))
    }
}
