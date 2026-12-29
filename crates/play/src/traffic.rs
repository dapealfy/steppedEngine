//! The cars that others drive. They keep to their lanes, stop at red lights and for
//! whoever crosses the road, let others go first where they have to, and turn off
//! where they like.
//!
//! None of them needs the physics for that: each follows a path that is laid some
//! hundred metres ahead, and only its driver decides how fast. Those close to the player
//! are solid, and as soon as one of them is about to be hit it becomes a car like the
//! player's own, with everything that can happen to that.

mod driver;
mod drivers;
mod fright;
mod guide;
mod hired;
mod own;
mod path;
mod roads;
mod gps;
pub use gps::Directions;
mod shaken;
mod shunt;
mod stance;
pub use stance::Stance;
pub(crate) mod trial;
mod vehicle;
pub(crate) use drivers::{Drivers, Goal, Sits, is_lost};
pub(crate) use fright::SHOTS;
pub(crate) use hired::Order;
pub(crate) use own::Ends;
pub(crate) use vehicle::Vehicle;

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, vec2, vec3};
use studio_assets::cars::{CarPose, Class};
use studio_core::Network;
use studio_core::structures::Decks;
use studio_town::{Crowd, Settled};

use crate::crowd::{Luck, Place, Player, visible};
use crate::follow::View;
use crate::kinds::Make;
use crate::land::{Land, Surroundings};
use crate::rolling::Rolling;

use driver::{Sight, Thing};
use path::{Map, Path};
pub(crate) use roads::is_open;
use roads::{BUSIEST, Junctions, Lanes, Toll, busy, fullness, is_tight, times};
use shaken::Shaken;

/// So many cars are on their way around the player at most, elsewhere and in the towns whose
/// streets are full.
const MOST: [f32; 2] = [28.0, 76.0];
/// How many of them are scooters there, on wide streets and on roads that are too narrow for two
/// cars. Elsewhere that follows from how common they are.
const SCOOTERS: [f32; 2] = [0.56, 0.84];
/// They come into being between these distances from the player where nobody sees it,
/// or beyond the third, and are gone beyond the last one, in metres.
const NEAR: f32 = 70.0;
/// Whoever does not get on is gone beyond this distance already, if nobody sees it.
const LOST: f32 = 30.0;
const FAR: f32 = 235.0;
const UNSEEN: f32 = 195.0;
const GONE: f32 = 265.0;
/// How far apart the places are where one can begin, and how much room it needs there.
const EVERY: f32 = 20.0;
const ROOM: f32 = 15.0;
/// How far ahead a path is laid, in metres.
const AHEAD: f32 = 120.0;
/// Seconds between two thoughts of a driver.
const THINKS: f32 = 0.1;
/// Those on two wheels ride so many metres closer to the kerb than the middle of their lane.
const LEFT: [f32; 2] = [0.30, 0.75];

/// Somebody on foot, as drivers see them.
#[derive(Clone, Copy, Debug)]
pub struct Walking {
    pub place: Vec2,
    pub level: f32,
    pub velocity: Vec2,
    /// They are on their way across a road.
    pub crosses: bool,
    /// They lie there.
    pub lies: bool,
}

/// A place where a car can come into being.
#[derive(Clone, Copy, Debug)]
struct Start {
    way: usize,
    along: f32,
    place: Vec2,
    /// How many cars belong on the metres around it.
    busy: f32,
}

/// What carries the wheels of a car: the ground, or the deck of a bridge or of a tunnel.
pub(crate) struct Roadbed<'a> {
    pub land: &'a Land,
    pub decks: &'a Decks,
}

impl Roadbed<'_> {
    /// How high the road is at a place, for whoever is about as high as `level`.
    pub fn at(&self, place: Vec2, level: f32) -> f32 {
        self.decks.at(place, level).unwrap_or_else(|| self.land.ground(place))
    }
}

pub struct Traffic {
    junctions: Junctions,
    decks: Decks,
    /// The towns with more traffic than elsewhere, or less.
    crowds: Vec<Crowd>,
    starts: Vec<Start>,
    makes: Vec<Make>,
    vehicles: Vec<Vehicle>,
    /// Those that the physics moves for a while.
    shaken: Vec<Shaken>,
    /// Whoever goes somewhere of their own in a car that the physics has.
    pub drivers: Drivers,
    /// The car of the player, as long as it drives itself.
    own: Option<(Vehicle, own::Own)>,
    luck: Luck,
    /// How many of them belong around a place.
    wanted: Option<(Vec2, usize)>,
    begun: bool,
    /// Seconds until others may come.
    comes: f32,
}

/// Everything else that drivers mind.
pub struct Others<'a> {
    pub player: Player,
    pub view: View,
    /// The cars that the physics moves, and whether somebody drives them.
    pub cars: &'a [(Rolling, bool)],
    pub people: &'a [Walking],
    /// Of the traffic lights.
    pub time: f32,
    /// The roads belong to a scene of the story, and only those are on them whom it has called.
    pub stay_away: bool,
    /// Somebody races there, and nobody else comes.
    pub closed: bool,
}

impl Traffic {
    pub fn new(roads: &Network, settled: &Settled, makes: Vec<Make>, seed: u64) -> Self {
        let crowds = &settled.crowds;
        let junctions = Junctions { tolls: Toll::all(roads, &settled.lots), ..Junctions::of(roads) };
        let mut starts = Vec::new();
        for (way, road) in roads.ways.iter().enumerate().filter(|(_, it)| is_open(it)) {
            let count = (road.course.length / EVERY) as usize;
            for index in 0..count {
                let along = (index as f32 + 0.5) * EVERY;
                let free = junctions.ways[way].iter().all(|it| along < it.from - 9.0 || along > it.to + 9.0);
                let leads = junctions.leads_on(way, true, along) || (!road.one_way && junctions.leads_on(way, false, along));
                if free && leads {
                    let place = road.course.at(along).place;
                    starts.push(Start { way, along, place, busy: busy(road) * times(crowds, place) * EVERY / 1000.0 });
                }
            }
        }
        Self {
            junctions,
            decks: Decks::new(roads),
            crowds: crowds.to_vec(),
            starts,
            makes,
            vehicles: Vec::new(),
            shaken: Vec::new(),
            drivers: Drivers::default(),
            own: None,
            luck: Luck::new(seed),
            wanted: None,
            begun: false,
            comes: 0.0,
        }
    }

    /// Drivers briefly sound their horns when held up in traffic.
    pub(crate) fn horns(&self) -> impl Iterator<Item = (Vec3, bool)> + '_ {
        self.vehicles.iter().filter(|v| v.waits > 2.0 && v.whom.is_some() && (v.waits - 2.0).rem_euclid(8.0) < 0.35)
            .map(|v| (v.place(), v.kind.class == Class::Scooter))
    }

    /// Those whose engines run, but for the ones that are heard by themselves: one that he has called, and one that
    /// somebody drives for their life.
    pub(crate) fn running(&self) -> impl Iterator<Item = &Vehicle> {
        self.vehicles.iter().filter(|it| it.whom.is_some() && !it.is_lost() && it.hired.is_none() && it.flight().is_none())
    }

    pub fn count(&self) -> usize {
        self.vehicles.len() + self.shaken.len()
    }

    /// One step of the physics, before the world moves on.
    pub fn step(&mut self, around: &mut Surroundings, others: &Others<'_>, keys: &mut dyn FnMut() -> u32, dt: f32) {
        if self.makes.is_empty() {
            return;
        }
        let land = around.land.clone();
        let own = self.joins_in();
        self.comes -= dt;
        if self.comes <= 0.0 || self.begun == others.stay_away {
            self.comes = 0.25;
            self.junctions.blocked.clear();
            for p in others.people.iter().filter(|p|p.lies) {
                if let Some(near)=land.roads.at_streets(p.place,p.level).filter(|n|n.edge<0.0) {
                    self.junctions.blocked.push((near.way,near.along));
                }
            }
            self.come_and_go(around, others, keys);
        }
        let map = Map { roads: &land.roads, junctions: &self.junctions };
        let shaken = self.shaken.iter_mut().map(|it| (&mut it.vehicle, true));
        for (it, shaken) in self.vehicles.iter_mut().map(|it| (it, false)).chain(shaken) {
            let Vehicle { path, luck, at, hired, .. } = it;
            let guide = hired.as_ref().and_then(|it| it.guide.as_ref());
            path.lead(&map, luck, guide, *at, *at + AHEAD);
            it.thinks -= dt;
            it.fears(&map, shaken, dt);
        }
        if self.vehicles.iter().any(|it| it.thinks <= 0.0) {
            let things = self.things(others);
            let sight = Sight { map: &map, vehicles: &self.vehicles, things: &things, time: others.time };
            let plans: Vec<_> = (0..self.vehicles.len())
                .filter(|&it| self.vehicles[it].thinks <= 0.0)
                .map(|it| (it, driver::decide(&sight, it)))
                .collect();
            for (index, plan) in plans {
                let it = &mut self.vehicles[index];
                it.thinks += THINKS * it.luck.between(0.9, 1.1);
                it.heed(plan, THINKS);
                if plan.turns {
                    it.turns_round(&map);
                }
            }
            self.spread_fright();
        }
        self.leaves_them(own);
        let bed = Roadbed { land: &land, decks: &self.decks };
        for it in &mut self.vehicles {
            it.roll(&bed, dt);
            it.carry(around);
        }
    }

    /// Everything that somebody could drive into, those of the traffic first, in order.
    fn things(&self, others: &Others<'_>) -> Vec<Thing> {
        let mut things: Vec<Thing> = self.vehicles.iter().map(Thing::from).collect();
        // The one that drives itself is already among them.
        let others_cars = others.cars.iter().filter(|(it, _)| self.vehicles.iter().all(|own| own.key != it.key));
        things.extend(others_cars.map(|&(it, driven)| Thing {
            place: it.place,
            level: it.level,
            ahead: it.ahead,
            half: it.half,
            velocity: it.velocity,
            rests: !driven && it.velocity.length() < 0.4,
            person: false,
            crosses: false,
            guest: false,
        }));
        let person = |place: Vec2, level: f32, velocity: Vec2, crosses: bool, rests: bool| Thing {
            place,
            level,
            ahead: velocity.normalize_or(Vec2::X),
            half: Vec2::splat(if rests { 0.6 } else { 0.28 }),
            velocity,
            rests,
            person: true,
            crosses,
            guest: false,
        };
        things.extend(others.people.iter().map(|it| person(it.place, it.level, it.velocity, it.crosses, it.lies)));
        if others.player.on_foot {
            let Player { feet, velocity, .. } = others.player;
            things.push(Thing { guest: true, ..person(vec2(feet.x, feet.z), feet.y, velocity, true, velocity.length() < 0.2) });
        }
        things
    }

    /// Everybody leaves the roads at once, but for those who have been called.
    pub fn clears(&mut self, around: &mut Surroundings) {
        let mut gone = Vec::new();
        self.vehicles.retain_mut(|it| {
            let stays = it.hired.is_some();
            if !stays {
                gone.extend(it.let_go());
            }
            stays
        });
        for body in gone {
            around.world.remove_body(body);
        }
    }

    /// Cars appear where nobody sees it, and those that are far away are gone.
    fn come_and_go(&mut self, around: &mut Surroundings, others: &Others<'_>, keys: &mut dyn FnMut() -> u32) {
        let land = around.land.clone();
        let feet = others.player.feet;
        let place = vec2(feet.x, feet.z);
        let times = times(&self.crowds, place);
        let full = fullness(times);
        let most = MOST[0] + (MOST[1] - MOST[0]) * full;
        if self.wanted.is_none_or(|(at, _)| at.distance(place) > 25.0) {
            let busy: f32 = self.starts.iter().filter(|it| it.place.distance(place) < FAR).map(|it| it.busy).sum();
            self.wanted = Some((place, busy.min(most).round() as usize));
        }
        // Those who have been called come on top of them.
        let usual = self.wanted.filter(|_| !others.stay_away && !others.closed).map_or(0, |it| it.1);
        let wanted = usual + self.vehicles.iter().filter(|it| it.hired.is_some()).count();
        self.let_them_through();
        let sees = |around: &Surroundings, at: Vec3| visible(around, &others.view, at + Vec3::Y * 1.2);
        let mut over = self.count().saturating_sub(wanted);
        let mut gone = Vec::new();
        self.vehicles.retain_mut(|it| {
            if it.hired.is_some() {
                return true;
            }
            let away = it.place().distance(feet);
            let mut goes = away > GONE || others.stay_away;
            let lost = it.is_lost();
            if !goes && away > if lost { LOST } else { NEAR } && (over > 0 || lost) && (away > UNSEEN || !sees(around, it.place())) {
                over = over.saturating_sub(1);
                goes = true;
            }
            if goes {
                gone.extend(it.let_go());
            }
            !goes
        });
        for body in gone {
            around.world.remove_body(body);
        }
        // At the beginning they are all there at once, and later they come one by one.
        let tries = if self.begun { 4.0 + 4.0 * full } else { 60.0 * most } as usize;
        let ahead = (others.player.velocity * 3.0).clamp_length_max(70.0);
        let near: Vec<Start> = (self.starts.iter())
            .filter(|it| {
                let away = it.place.distance(place);
                away > if self.begun { NEAR } else { 14.0 } && away < GONE - 8.0 && it.place.distance(place + ahead) < FAR
            })
            .copied()
            .collect();
        for _ in 0..tries {
            if self.count() >= wanted || near.is_empty() {
                break;
            }
            let start = *self.luck.pick(&near);
            // Busy roads get more of them.
            if !self.luck.chance(start.busy * 1000.0 / EVERY / (BUSIEST * times.max(1.0))) {
                continue;
            }
            let road = &land.roads.ways[start.way];
            let forward = road.one_way || self.luck.chance(0.5);
            let along = start.along + self.luck.between(-5.0, 5.0);
            if !self.junctions.leads_on(start.way, forward, along) {
                continue;
            }
            let at = road.course.at(along);
            let stands = vec3(at.place.x, at.height, at.place.y);
            let far = at.place.distance(place);
            if self.begun && far < UNSEEN && sees(around, stands) {
                continue;
            }
            let close = |it: Vec2, level: f32| it.distance(at.place) < ROOM && (level - at.height).abs() < 3.0;
            if self.vehicles.iter().any(|it| close(it.flat(), it.place().y)) || others.cars.iter().any(|(it, _)| close(it.place, it.level)) {
                continue;
            }
            let lanes = Lanes::of(road).count;
            let lane = if lanes > 1 && self.luck.chance(0.45) { 1 } else { 0 };
            let make = self.any_make(at.place, is_tight(road));
            let map = Map { roads: &land.roads, junctions: &self.junctions };
            let scooter = self.makes[make].kind.class == Class::Scooter;
            let left = if scooter { self.luck.between(LEFT[0], LEFT[1]) } else { 0.0 };
            let path = Path::beside(&map, (start.way, forward, along), lane, left);
            let mut luck = Luck::new(self.luck.draw());
            let paint = *luck.pick(self.makes[make].kind.paints);
            let key = keys();
            let paint = crate::ride::PassingRide::on(key, self.makes[make].kind).map_or(paint, |it| it.paint());
            let mut it = Vehicle::new(key, make, &self.makes[make], paint, path, luck);
            let Vehicle { path, luck, at, .. } = &mut it;
            path.extend(&map, luck, *at, *at + AHEAD);
            it.set_out(&Roadbed { land: &land, decks: &self.decks });
            it.harden(around);
            self.vehicles.push(it);
        }
        self.begun = !others.stay_away;
    }

    /// One of the makes for a road at a place, those more often that are common on the island.
    /// Where the streets are full most people ride a scooter.
    fn any_make(&mut self, place: Vec2, tight: bool) -> usize {
        let rides = |it: &Make| it.kind.class == Class::Scooter;
        let sum = |on_two: bool| self.makes.iter().filter(|it| rides(it) == on_two).map(|it| it.kind.often).sum::<f32>();
        let (scooters, cars) = (sum(true), sum(false));
        let usual = scooters / (scooters + cars).max(1e-6);
        let share = usual + (SCOOTERS[usize::from(tight)] - usual).max(0.0) * fullness(times(&self.crowds, place));
        // As if there were more of them than there are.
        let more = if usual > 0.0 && usual < 1.0 { share * cars / ((1.0 - share) * scooters) } else { 1.0 };
        let often = |it: &Make| it.kind.often * if rides(it) { more } else { 1.0 };
        let mut left = self.luck.between(0.0, scooters * more + cars);
        let found = self.makes.iter().position(|it| {
            left -= often(it);
            it.kind.often > 0.0 && left <= 0.0
        });
        found.unwrap_or(0)
    }

    /// Whether one of its cars has that number.
    pub fn has(&self, key: u32) -> bool {
        self.vehicles.iter().any(|it| it.key == key)
    }

    /// All of them as people on foot see them.
    pub fn rolling(&self) -> impl Iterator<Item = Rolling> {
        self.vehicles.iter().map(Vehicle::rolling)
    }

    /// How they are drawn, between the last two steps.
    pub fn poses(&self, share: f32, drawn: &mut dyn FnMut(u32, glam::Mat4) -> glam::Mat4) -> Vec<CarPose> {
        self.vehicles.iter().map(|it| it.pose(&self.makes[it.make], share, drawn)).collect()
    }

    /// The places at their wheels and on their saddles, between the last two steps.
    pub fn seats(&self, share: f32) -> impl Iterator<Item = Place> {
        let seat = move |it: &Vehicle| it.seat(share).map(Place::Wheel).or_else(|| it.saddle(share).map(Place::Saddle));
        self.vehicles.iter().filter(|it| it.hired.is_none()).filter_map(seat)
    }

    /// Everybody in a line each: their number, where they are, which way they face, how
    /// fast they go, and what they are up to. For finding faults.
    pub fn tell(&self) -> impl Iterator<Item = String> {
        self.vehicles.iter().map(Vehicle::tell)
    }

    /// Every bend that there is around a place, as lines on the ground. For finding faults.
    pub fn lay_out(&self, land: &Land, place: Vec2, reach: f32) -> Vec<Vec<(Vec2, f32)>> {
        let map = Map { roads: &land.roads, junctions: &self.junctions };
        let mut lines = Vec::new();
        let mut luck = Luck::new(5);
        for start in self.starts.iter().filter(|it| it.place.distance(place) < reach) {
            for forward in [true, false] {
                if !self.junctions.leads_on(start.way, forward, start.along) || (!forward && land.roads.ways[start.way].one_way) {
                    continue;
                }
                for _ in 0..8 {
                    let mut path = Path::new(&map, start.way, forward, start.along, usize::from(luck.chance(0.5)));
                    path.extend(&map, &mut luck, 0.0, 70.0);
                    lines.push(path.spots.iter().map(|it| (it.place, it.most)).collect());
                }
            }
        }
        lines
    }
}

/// An angle for something that goes round and round.
fn around_once(angle: f32) -> f32 {
    angle.rem_euclid(TAU)
}
