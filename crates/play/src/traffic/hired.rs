//! Those who drive others for their living: they come to where somebody has called them, wait
//! at the kerb, take them where they want to go, and are gone again. On the way they are
//! cars of the traffic like all others, only that nobody takes theirs from them.

use glam::{Vec2, Vec3, vec2, vec3};

use super::driver::SOFTLY;
use super::guide::{Guide, Parked, Stop};
use super::path::{Gate, Map, Path};
use super::vehicle::{Hired, Vehicle};
use super::{AHEAD, GONE, NEAR, ROOM, Roadbed, Traffic, UNSEEN};
use crate::crowd::{Luck, visible};
use crate::follow::View;
use crate::land::{Land, Surroundings};

/// They begin about so many metres before the place where they stop, from where they need some
/// twelve seconds, and never closer or further away than that. Rather than where one sees them
/// appear they begin so many metres closer or further away, and still more rather than where
/// one sees that somebody vanishes who is in their way there.
const COMES: f32 = 86.0;
const LEAST: f32 = 60.0;
const MOST: f32 = 240.0;
const SEEN: f32 = 36.0;
const VANISHES: f32 = 60.0;
/// Every second in front of a red light is as bad as so many metres more. Some lights are red for
/// more than a minute, and whoever has called somebody sees them stand there. They may get to
/// one so many seconds later than one thinks.
const RED: f32 = 12.0;
const LATER: f32 = 2.5;
/// If something stands where they want to stop, they are there so many metres before that, once
/// they have stood for so many seconds.
const SHORT: f32 = 22.0;
const HELD_UP: f32 = 7.0;
/// They have to stand for so many seconds before somebody can get on who has walked up to them.
const MEETS: f32 = 0.8;
/// Whoever is called and stands in a jam for so many seconds, or for so many with all the red
/// lights, waits right there if it is not further than that many metres any more.
const JAMS: [f32; 2] = [20.0, 80.0];
const WALKS: f32 = 80.0;
/// Nobody has to sit in a jam for longer than that many seconds: they may get out there.
const STUCK: f32 = 150.0;
/// Whoever is put on their way somewhere has driven so many metres before that. If a traffic
/// light is so close ahead of them that they might have to brake for it at once, they are
/// already so far behind the junction. That does not count for the last metres of their way.
const RUNS_UP: f32 = 45.0;
const LIGHT: f32 = 55.0;
const BEYOND: f32 = 12.0;
const ENDS: f32 = 30.0;
/// Whoever is so close ahead of them hurries a little, compared to how everybody else drives.
const CLOSE: f32 = 75.0;
const HURRIES: f32 = 1.2;

/// Somebody is called to a place.
pub(crate) struct Order {
    /// Which make, by its number, and in which colour.
    pub make: usize,
    pub paint: [u8; 3],
    /// Where somebody waits for them, and how far ahead of that place the front end stops, so
    /// that the seat or the door is right there.
    pub at: Vec3,
    pub ahead: f32,
    /// When that is, for the traffic lights.
    pub time: f32,
    /// What stands around there for longer.
    pub parked: Vec<Parked>,
}

impl Traffic {
    /// Lets somebody come along the road whom nobody sees yet. Returns whether there is a way.
    pub fn hire(&mut self, around: &mut Surroundings, view: &View, order: &Order, key: u32) -> bool {
        let land = around.land.clone();
        let map = Map { roads: &land.roads, junctions: &self.junctions };
        let kind = self.makes[order.make].kind;
        let sizes = [kind.body.x, 2.0 * kind.body.z, order.ahead + 1.0];
        let sees = |at: Vec3| visible(around, view, at + Vec3::Y * 1.2);
        // Whether somebody who goes the same way is right where one begins.
        let blocks = |it: &Vehicle, (way, forward, along): (usize, bool, f32)| {
            let at = land.roads.ways[way].course.at(along);
            let same = it.ahead().dot(at.ahead) * if forward { 1.0 } else { -1.0 } > 0.0;
            same && it.flat().distance(at.place) < ROOM && (it.place().y - at.height).abs() < 3.0
        };
        let flat = vec2(order.at.x, order.at.z);
        for stop in Stop::beside(&map, order.at, sizes, &order.parked) {
            let guide = Guide::to(&map, stop);
            // Where they could begin, and how good that is.
            let mut best: Option<(f32, (usize, bool, f32))> = None;
            for start in self.starts.iter().filter(|it| it.place.distance(flat) < MOST) {
                for forward in [true, false] {
                    if !forward && land.roads.ways[start.way].one_way {
                        continue;
                    }
                    let Some(left) = guide.left(&map, start.way, forward, start.along).filter(|it| (LEAST..MOST).contains(it)) else { continue };
                    let mut cost = (left - COMES).abs();
                    if best.is_some_and(|it| it.0 <= cost) {
                        continue;
                    }
                    let from = (start.way, forward, start.along);
                    cost += RED * [0.0, LATER].map(|it| guide.stands(&map, from, order.time + it)).into_iter().fold(0.0, f32::max);
                    let at = land.roads.ways[start.way].course.at(start.along);
                    if sees(vec3(at.place.x, at.height, at.place.y)) {
                        cost += SEEN;
                    }
                    if self.vehicles.iter().any(|it| blocks(it, from) && sees(it.place())) {
                        cost += VANISHES;
                    }
                    if best.is_none_or(|it| cost < it.0) {
                        best = Some((cost, from));
                    }
                }
            }
            let Some((_, from)) = best else { continue };
            let path = brisk_path(&map, from);
            let mut it = Vehicle::new(key, order.make, &self.makes[order.make], order.paint, path, Luck::new(self.luck.draw()));
            (it.haste, it.apart) = (1.0, 1.15);
            it.hired = Some(Hired { guide: Some(guide), ..Hired::default() });
            lay(&map, &mut it);
            it.set_out(&Roadbed { land: &land, decks: &self.decks });
            self.clear(around, |it| blocks(it, from));
            it.harden(around);
            self.vehicles.push(it);
            return true;
        }
        false
    }

    /// Takes everybody away for whom that is so.
    fn clear(&mut self, around: &mut Surroundings, goes: impl Fn(&Vehicle) -> bool) {
        let mut gone = Vec::new();
        self.vehicles.retain_mut(|it| {
            let goes = goes(it);
            if goes {
                gone.extend(it.let_go());
            }
            !goes
        });
        for body in gone {
            around.world.remove_body(body);
        }
    }

    /// All that drive here now.
    pub fn vehicles(&self) -> &[Vehicle] {
        &self.vehicles
    }

    pub fn hired(&self, key: u32) -> Option<&Vehicle> {
        self.vehicles.iter().find(|it| it.key == key)
    }

    fn hired_mut(&mut self, key: u32) -> Option<&mut Vehicle> {
        self.vehicles.iter_mut().find(|it| it.key == key)
    }

    /// How many metres of its way one still has ahead of it, if it has somewhere to go.
    pub fn left(&self, land: &Land, key: u32) -> Option<f32> {
        still_ahead(&Map { roads: &land.roads, junctions: &self.junctions }, self.hired(key)?)
    }

    /// It has got to the kerb and stands there, or as close to it as it can get.
    pub fn stands(&mut self, key: u32) -> bool {
        let Some(it) = self.hired_mut(key) else { return false };
        let there = is_there(it);
        if let Some(hired) = it.hired.as_mut().filter(|_| there) {
            hired.parks = true;
        }
        there
    }

    /// It is close to whoever has called it, but does not get any closer.
    pub fn is_held_up(&self, land: &Land, key: u32) -> bool {
        let jams = self.hired(key).is_some_and(|it| it.waits > JAMS[0] || it.stands > JAMS[1]);
        jams && self.left(land, key).is_some_and(|it| it < WALKS)
    }

    /// Whoever has called them has walked up to them while they stand somewhere, at a traffic light
    /// or in a jam. Then they wait right there. Returns whether they do.
    pub fn is_met(&mut self, key: u32) -> bool {
        let still = self.hired_mut(key).filter(|it| it.speed < 0.06 && it.stands > MEETS);
        let Some(hired) = still.and_then(|it| it.hired.as_mut()) else { return false };
        hired.parks = true;
        true
    }

    /// Sends one that waits at the kerb on its way: so that a door or a seat stops next to a
    /// place, as far behind its front end as `ahead`, or to nowhere in particular.
    pub fn send(&mut self, land: &Land, key: u32, to: Option<(Vec3, f32)>) -> bool {
        let map = Map { roads: &land.roads, junctions: &self.junctions };
        let Some(it) = self.vehicles.iter_mut().find(|it| it.key == key) else { return false };
        let (way, forward, along) = it.path.end();
        let guide = to.and_then(|(place, ahead)| {
            let sizes = [it.kind.body.x, 2.0 * it.kind.body.z, ahead + 1.0];
            let mut guides = Stop::beside(&map, place, sizes, &[]).into_iter().map(|stop| Guide::to(&map, stop));
            guides.find(|guide| guide.left(&map, way, forward, along).is_some())
        });
        if to.is_some() && guide.is_none() {
            return false;
        }
        it.path.ends = false;
        it.stands = 0.0;
        it.hired = Some(Hired { guide, from: Some((way, forward, along)), parks: false, sets_off: true });
        true
    }

    /// Puts one so many metres before the place to which it goes, or a little closer if there is
    /// a traffic light, at speed, and lets the streets around it fill anew.
    pub fn jump_ahead(&mut self, around: &mut Surroundings, key: u32, mut left: f32) -> bool {
        let land = around.land.clone();
        let map = Map { roads: &land.roads, junctions: &self.junctions };
        let Some(index) = self.vehicles.iter().position(|it| it.key == key) else { return false };
        let it = &mut self.vehicles[index];
        let Some(Hired { guide: Some(guide), from: Some(from), .. }) = &it.hired else { return false };
        // The path begins some way before that, so that they are in their lane by then.
        let Some(all) = guide.left(&map, from.0, from.1, from.2) else { return false };
        let own = it.nose() + 1.0;
        let runs_up = (all - left - own).clamp(0.0, RUNS_UP);
        let Some(place) = guide.before(&map, *from, left + own + runs_up) else { return false };
        it.put_on(brisk_path(&map, place));
        let begins = it.path.nearest(land.roads.ways[place.0].course.at(place.2).place, 0.0, 30.0);
        it.at = it.at.max(begins + runs_up);
        // Bends are a little shorter or longer than the way through a junction.
        for _ in 0..2 {
            lay(&map, it);
            let off = still_ahead(&map, it).map_or(0.0, |it| it - left);
            it.at = (it.at + off).max(it.kind.wheelbase() + 1.0);
        }
        lay(&map, it);
        if let Some(further) = past_the_light(it).filter(|it| left - it > ENDS) {
            it.at += further;
            left -= further;
            lay(&map, it);
        }
        if let Some(hired) = &mut it.hired {
            (hired.parks, hired.sets_off) = (false, false);
        }
        it.set_out(&Roadbed { land: &land, decks: &self.decks });
        it.go_at(it.speed.min(calm(it, left)));
        let old = it.let_go();
        let (flat, ahead) = (it.flat(), it.ahead());
        it.harden(around);
        if let Some(body) = old {
            around.world.remove_body(body);
        }
        self.clear(around, |it| {
            let there = it.flat() - flat;
            it.key != key && there.length() < if there.dot(ahead) > 0.0 { 34.0 } else { 16.0 }
        });
        self.begun = false;
        true
    }

    /// Takes one away that nobody needs any more, once nobody sees that. Returns whether it is gone.
    pub fn dismiss(&mut self, around: &mut Surroundings, (feet, view): (Vec3, &View), key: u32) -> bool {
        let Some(index) = self.vehicles.iter().position(|it| it.key == key) else { return true };
        let place = self.vehicles[index].place();
        let away = place.distance(feet);
        let unseen = away > 0.5 * NEAR && (away > UNSEEN || !visible(around, view, place + Vec3::Y));
        if away > GONE || unseen {
            self.remove(around, key);
            return true;
        }
        false
    }

    pub fn remove(&mut self, around: &mut Surroundings, key: u32) {
        let Some(index) = self.vehicles.iter().position(|it| it.key == key) else { return };
        if let Some(body) = self.vehicles.remove(index).let_go() {
            around.world.remove_body(body);
        }
    }

    /// Nobody holds up somebody with a passenger more than necessary.
    pub(super) fn let_them_through(&mut self) {
        let hired: Vec<(Vec2, Vec2)> = (self.vehicles.iter())
            .filter(|it| it.hired.is_some() && !it.parks())
            .map(|it| (it.flat(), it.ahead()))
            .collect();
        for (place, ahead) in hired {
            for it in self.vehicles.iter_mut().filter(|it| it.hired.is_none() && it.ahead().dot(ahead) > 0.7) {
                let there = it.flat() - place;
                if (0.0..CLOSE).contains(&there.dot(ahead)) && there.perp_dot(ahead).abs() < 6.0 {
                    it.haste = it.haste.max(HURRIES);
                }
            }
        }
    }
}

/// A path from a place on a road, in the lane at the kerb.
fn brisk_path(map: &Map<'_>, (way, forward, along): (usize, bool, f32)) -> Path {
    let mut path = Path::new(map, way, forward, along, 0);
    path.brisk = true;
    path.spots.iter_mut().for_each(|it| it.most = super::roads::brisk(&map.roads.ways[way]));
    path
}

fn lay(map: &Map<'_>, it: &mut Vehicle) {
    let Vehicle { path, luck, at, hired, .. } = it;
    let guide = hired.as_ref().and_then(|it| it.guide.as_ref());
    path.lead(map, luck, guide, *at, *at + AHEAD);
}

/// How many metres further one is behind the junction with a traffic light that is close ahead.
fn past_the_light(it: &Vehicle) -> Option<f32> {
    let close = |gate: &&Gate| gate.light.is_some() && gate.to > it.at && gate.at < it.front() + LIGHT;
    let gate = it.path.gates.iter().rfind(close)?;
    Some(gate.to + it.tail() + BEYOND - it.at)
}

/// How fast one goes there who brakes gently for the bends ahead and for the end of the way.
fn calm(it: &Vehicle, left: f32) -> f32 {
    let bends = it.path.between(it.at, it.at + AHEAD).map(|spot| {
        let most = spot.most * if spot.way.is_some() { it.haste } else { 1.0 };
        (most * most + 2.0 * SOFTLY * (spot.at - it.at).max(0.0)).sqrt()
    });
    bends.fold((2.0 * SOFTLY * left).sqrt(), f32::min)
}

/// Whether it stands where it was to go, or as close to that as it can get.
pub(super) fn is_there(it: &Vehicle) -> bool {
    let left = it.path.length() - it.front();
    let held_up = it.stands > STUCK || it.path.ends && left < SHORT && it.stands > HELD_UP;
    it.speed < 0.06 && (it.path.ends && left < 1.6 || held_up)
}

/// How many metres are left until its front end is there.
pub(super) fn still_ahead(map: &Map<'_>, it: &Vehicle) -> Option<f32> {
    let guide = it.hired.as_ref()?.guide.as_ref()?;
    let laid = it.path.length() - it.front() - 1.0;
    let (way, forward, along) = it.path.end();
    Some(if it.path.ends { laid } else { laid + guide.left(map, way, forward, along)? })
}
