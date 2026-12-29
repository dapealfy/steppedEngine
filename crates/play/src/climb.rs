//! Space in front of something that is too high to step onto: he climbs it. That may be a wall, a
//! terrace, a rock, a car or a boat, also out of the water. Here is what he looks for, and how that
//! goes on; how he moves meanwhile is in [`body::climb`](crate::body).

use glam::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::prelude::*;
use studio_assets::cars::Class;

use crate::body::{Acted, Ledge};
use crate::door::ease;
use crate::land::stops_people;
use crate::math::{heading_of, to_physics, turn_between, way_of};
use crate::person::Person;
use crate::{Play, STEP, WALK};

/// So high above his soles the edge has to be at least, on land and in the water, and at most, in
/// metres. Everything lower he steps onto or jumps over.
const LOWEST: [f32; 2] = [0.46, 0.95];
const HIGHEST: f32 = 2.45;
/// Somebody in the water kicks and gets so much higher up: 1.3 m above it.
const KICKS: f32 = 0.3;
/// So far ahead of him it may be, and so much further for each metre a second that he runs.
const REACH: f32 = 0.95;
const RUNS: f32 = 0.14;
/// Ways to the side of where he goes that he tries as well, in radians, on land and in the water, where
/// he can hardly turn on the spot.
const ASIDE: [f32; 5] = [0.0, 0.3, -0.3, 0.55, -0.55];
const AFLOAT: [f32; 9] = [0.0, 0.35, -0.35, 0.7, -0.7, 1.05, -1.05, 1.4, -1.4];
/// Steps in which he looks along a way, in metres.
const FINE: f32 = 0.05;
/// He stands so far behind the edge in the end if there is room for it, and at least so far, and the
/// floor behind a rim is so much lower at most.
const BEHIND: (f32, f32) = (0.25, 0.04);
const DEEPEST: f32 = 0.85;
/// A bench is so wide at most that he goes over it at once, in metres.
const WIDEST: f32 = 0.45;
/// It goes up by so much within so many metres, or it is only a slope or a stair.
const STEEP: (f32, f32) = (0.36, 0.20);
/// Where he stands it is level up to so much within so many metres around him: on the ground or a wall,
/// and on a car or a boat.
const LEVEL: [(f32, f32); 2] = [(0.16, 0.08), (0.20, 0.15)];
/// Air that he needs above the edge to get over it, and how wide he is then.
const OVER: (f32, f32) = (0.46, 0.17);
/// Nobody climbs on something that goes faster than this, in metres a second.
const QUICKEST: f32 = 2.5;
/// Seconds in which what is left of the climb goes over into how he stands or walks.
const SETTLES: f32 = 0.26;

/// He climbs somewhere.
pub(crate) struct Climb {
    /// The key of the car or the boat that he gets onto, if it is one.
    on: Option<u32>,
    /// The edge, and which way is ahead there, in the frame of that, or in the world.
    edge: Vec3,
    heading: f32,
    ledge: Ledge,
    elapsed: f32,
    /// Where he was as he began, for the pose that he comes from.
    stood: (Vec3, f32),
    /// He is on his own feet again.
    done: bool,
}

/// What there is above and below the ground along a way: how high the top of it is there.
struct Top {
    high: f32,
    /// Which of the cars it is part of.
    car: Option<usize>,
}

/// An edge that he can get up to, in the world.
struct Found {
    car: Option<usize>,
    edge: Vec3,
    to: Vec3,
    heading: f32,
    cost: f32,
}

impl Climb {
    /// The frame of the edge, with what it is part of at that place.
    fn frame(&self, (place, turn): (Vec3, Quat)) -> Mat4 {
        let heading = heading_of(turn * Vec3::Z) + self.heading;
        Mat4::from_rotation_translation(Quat::from_rotation_y(std::f32::consts::PI - heading), place + turn * self.edge)
    }

    fn time(&self, share: f32) -> f32 {
        (self.elapsed + (share - 1.0) * STEP).max(0.0)
    }
}

/// The frame of the world, whose z is south: a heading of zero is north.
fn world() -> (Vec3, Quat) {
    (Vec3::ZERO, Quat::from_rotation_y(std::f32::consts::PI))
}

impl Play {
    /// Whether he is on his way up somewhere, and not on his feet yet.
    pub(crate) fn is_climbing(&self) -> bool {
        self.climb.as_ref().is_some_and(|it| !it.done)
    }

    /// The key of the car or the boat that he stands on, or that he is climbing.
    pub(crate) fn is_on(&self) -> Option<u32> {
        let climbs = self.climb.as_ref().filter(|it| !it.done).and_then(|it| it.on);
        climbs.or_else(|| self.deck.map(|it| it.key))
    }

    /// He wants to jump: if there is something to climb where he goes or looks, he climbs it.
    pub(crate) fn climbs_up(&mut self, wish: Vec2) -> bool {
        let busy = self.body.is_none() || self.is_climbing() || self.carrying || self.story.as_ref().is_some_and(|it| it.leads());
        if busy {
            return false;
        }
        let mut found = self.finds_a_ledge(wish);
        if found.is_none() && !self.person.swims {
            // A car of the traffic that stands there is only a picture until somebody touches it.
            let feet = self.person.feet;
            let car = self.traffic.as_mut().and_then(|it| it.give_away(&mut self.around, feet));
            if let Some(car) = car {
                self.cars.push(car);
                found = self.finds_a_ledge(wish);
            }
        }
        let Some(Found { car, edge, to, heading, .. }) = found else { return false };
        let on = car.map(|it| &self.cars[it]);
        let (place, turn) = on.map_or(world(), |it| it.now);
        let own = Quat::from_rotation_y(std::f32::consts::PI - heading).inverse();
        let (feet, facing) = (self.person.feet, self.person.facing);
        let climb = Climb {
            on: on.map(|it| it.key),
            edge: turn.inverse() * (edge - place),
            heading: turn_between(heading_of(turn * Vec3::Z), heading),
            ledge: Ledge { from: own * (feet - edge), to: own * (to - edge), yaw: turn_between(facing, heading), wet: self.person.swims },
            elapsed: 0.0,
            stood: (feet, facing),
            done: false,
        };
        if climb.ledge.wet {
            self.comes_out(feet);
        }
        self.climb = Some(climb);
        self.deck = None;
        (self.person.velocity, self.person.dry, self.person.swims, self.person.grounded) = (Vec3::ZERO, true, false, true);
        true
    }

    /// Water runs off somebody who comes out of it.
    fn comes_out(&mut self, feet: Vec3) {
        let Some(level) = crate::water::surface(&self.around.land, feet, self.time) else { return };
        self.splasher.crown(feet.with_y(level + 0.01), 1.6, 0.22, Vec3::ZERO, self.time);
    }

    /// One step further up, once whatever he gets onto has moved.
    pub(crate) fn goes_on_climbing(&mut self) {
        let Some(mut climb) = self.climb.take() else { return };
        let on = climb.on.map(|key| self.cars.iter().position(|it| it.key == key));
        // It is gone, or he has been knocked down.
        if on == Some(None) || self.is_down() || self.driving.is_some() {
            self.person.dry = false;
            return;
        }
        climb.elapsed += STEP;
        let (all, free) = climb.ledge.seconds();
        if climb.done {
            if climb.elapsed < free + SETTLES {
                self.climb = Some(climb);
            }
            return;
        }
        let car = on.flatten().map(|it| &self.cars[it]);
        let frame = climb.frame(car.map_or(world(), |it| it.now));
        let heading = {
            let ahead = frame.transform_vector3(Vec3::Z);
            heading_of(ahead)
        };
        let time = climb.elapsed.min(all);
        let turned = ease(0.0, 0.3, time);
        self.person.before = (self.person.feet, self.person.facing);
        self.person.feet = frame.transform_point3(climb.ledge.soles(time));
        self.person.facing = heading - climb.ledge.yaw * (1.0 - turned);
        for lands in climb.ledge.lands() {
            if (lands..lands + STEP).contains(&climb.elapsed)
                && let Some(hearing) = &mut self.hearing
            {
                hearing.steps_up(car.is_some());
            }
        }
        if climb.elapsed >= free {
            // He goes on by himself from here, and the rest of the move fades away.
            climb.done = true;
            let key = car.map(|it| it.key);
            let (feet, before) = (frame.transform_point3(climb.ledge.to), self.person.before);
            self.person.put(feet, heading);
            self.person.before = before;
            self.person.grounded = true;
            self.person.dry = false;
            if let Some(body) = &mut self.body {
                body.comes_ashore(&self.person);
            }
            if let Some(key) = key {
                self.steps_onto(key);
            }
        }
        self.climb = Some(climb);
    }

    /// How he is drawn meanwhile, who would be like that at `standing` without it.
    pub(crate) fn climbs_as(&self, share: f32) -> Option<Acted> {
        let (climb, body) = (self.climb.as_ref()?, self.body.as_ref()?);
        let (feet, facing) = self.person.shown(share);
        if climb.done {
            let (_, free) = climb.ledge.seconds();
            let left = 1.0 - ease(0.0, SETTLES, climb.time(share) - free);
            let own = body.frame(feet, facing);
            let now = own * Mat4::from_translation(-climb.ledge.to);
            return body.climbs_out(&climb.ledge, climb.time(share), now, own, left);
        }
        let car = climb.on.and_then(|key| self.cars.iter().find(|it| it.key == key));
        let now = climb.frame(car.map_or(world(), |it| it.shown(share)));
        body.climbs(&climb.ledge, climb.time(share), now, body.frame(climb.stood.0, climb.stood.1))
    }

    /// The best place to climb up to, close by.
    fn finds_a_ledge(&self, wish: Vec2) -> Option<Found> {
        let wet = self.person.swims;
        let facing = way_of(self.person.facing);
        let toward = if wish.length() > 0.3 { wish.normalize() } else { vec2(facing.x, facing.z) };
        let reach = REACH + RUNS * (vec2(self.person.velocity.x, self.person.velocity.z).length() - WALK).max(0.0);
        let sides: &[f32] = if wet { &AFLOAT } else { &ASIDE };
        let all = sides.iter().filter_map(|aside| {
            let way = Vec2::from_angle(*aside).rotate(toward);
            // Square to it, if there is a wall.
            let square = self.faces_a_wall(way, reach + 0.4)?.filter(|it| it.dot(way) > 0.62);
            let found = square.and_then(|it| self.ledge_ahead(it, reach)).or_else(|| self.ledge_ahead(way, reach))?;
            Some(Found { cost: found.cost + 0.5 * aside.abs(), ..found })
        });
        all.min_by(|a, b| a.cost.total_cmp(&b.cost))
    }

    /// Whether anything is in his way there, and which way he would look at it if it is a wall, seen
    /// from above.
    fn faces_a_wall(&self, way: Vec2, reach: f32) -> Option<Option<Vec2>> {
        let feet = self.person.feet;
        let filter = QueryFilter::default().exclude_sensors().predicate(&stops_people);
        let queries = self.around.world.query_pipeline_with_filter(filter);
        // A pier or a boat may have nothing below its edge.
        let heights: &[f32] = if self.person.swims { &[0.42, 0.9, 1.35, 1.7, 2.0, 2.3, 2.6] } else { &[0.42, 0.9, 1.35, 1.7] };
        let hits = heights.iter().filter_map(|high| {
            let ray = Ray::new(to_physics(feet + Vec3::Y * *high), to_physics(vec3(way.x, 0.0, way.y)));
            let (_, hit) = queries.cast_ray_and_get_normal(&ray, reach, true)?;
            Some((hit.time_of_impact, vec2(hit.normal.x, hit.normal.z)))
        });
        let hits: Vec<(f32, Vec2)> = hits.collect();
        let upright = hits.iter().filter(|it| it.1.length() > 0.8).min_by(|a, b| a.0.total_cmp(&b.0));
        (!hits.is_empty()).then(|| upright.map(|it| -it.1.normalize()))
    }

    /// How far above his soles he can reach an edge.
    fn highest(&self) -> f32 {
        if self.person.swims { HIGHEST + KICKS } else { HIGHEST }
    }

    /// The top of whatever there is at a place, as long as it is lower than what he can reach.
    fn top_at(&self, at: Vec2, ceiling: f32) -> Option<Top> {
        let ray = Ray::new(to_physics(vec3(at.x, ceiling, at.y)), Vector::new(0.0, -1.0, 0.0));
        let filter = QueryFilter::only_fixed().exclude_sensors();
        let ground = self.around.world.cast_ray(&ray, HIGHEST + 6.0, true, filter).map(|(_, far)| Top { high: ceiling - far, car: None });
        let fits = |it: &crate::car::Car| it.kind.class != Class::Scooter && (it.speed.abs() < QUICKEST || self.is_on() == Some(it.key));
        let ways = self.cars.iter().enumerate().filter(|(_, it)| fits(it));
        let cars = ways.filter(|(_, it)| vec2(it.now.0.x - at.x, it.now.0.z - at.y).length() < it.kind.body.length() + 1.0);
        let cars = cars.filter_map(|(index, it)| Some(Top { high: crate::deck::top(it, vec3(at.x, it.now.0.y, at.y))?, car: Some(index) }));
        cars.filter(|it| it.high < ceiling).chain(ground).max_by(|a, b| a.high.total_cmp(&b.high))
    }

    /// What he can climb that way, if anything.
    fn ledge_ahead(&self, way: Vec2, reach: f32) -> Option<Found> {
        let feet = self.person.feet;
        let from = vec2(feet.x, feet.z);
        let highest = self.highest();
        let ceiling = feet.y + highest + 0.3;
        let lowest = LOWEST[usize::from(self.person.swims)];
        let mut tops: Vec<Top> = Vec::new();
        let mut best: Option<Found> = None;
        let count = ((reach + 1.0) / FINE) as usize;
        for index in 0..count {
            let far = (index + 1) as f32 * FINE;
            let top = self.top_at(from + way * far, ceiling).unwrap_or(Top { high: f32::MIN, car: None });
            if top.high > feet.y + highest {
                // Nobody gets up there, or through it.
                break;
            }
            tops.push(top);
            let to = &tops[index];
            // From something that goes fast he gets nowhere else.
            if self.deck_speed().length() > QUICKEST && to.car.map(|it| self.cars[it].key) != self.is_on() {
                continue;
            }
            let crest = tops.iter().map(|it| it.high).fold(f32::MIN, f32::max);
            if crest - feet.y < lowest || to.high < crest - DEEPEST {
                continue;
            }
            // The first place that is as high as that is where he holds on to it.
            let edge = tops.iter().position(|it| it.high > crest - 0.09)?;
            let edge_far = (edge + 1) as f32 * FINE - 0.5 * FINE;
            if edge_far > reach {
                break;
            }
            let before = edge.checked_sub((STEEP.1 / FINE) as usize).map_or(feet.y, |it| tops[it].high.max(feet.y));
            let behind = far - edge_far;
            if crest - before < STEEP.0 || behind < BEHIND.1 {
                continue;
            }
            // Behind the rim of a wall it goes down again: he does not stand there.
            if to.car.is_none() && to.high < crest - 0.2 {
                continue;
            }
            // Onto a boat he wants to get to its floor, over its side.
            let afloat = to.car.is_some_and(|it| self.cars[it].kind.class == Class::Boat);
            let down = if to.high > crest - 0.2 { 0.0 } else if afloat { -0.4 } else { 0.2 };
            // And who is on it already rather gets onto a bench than over all of it.
            let bench = down < 0.0 && to.car.map(|it| self.cars[it].key) == self.is_on();
            let cost = edge_far + 0.8 * (behind - BEHIND.0).abs() + down + if bench { 1.5 * (behind - WIDEST).max(0.0) } else { 0.0 };
            if best.as_ref().is_some_and(|it| it.cost <= cost) {
                continue;
            }
            // Rather where it is flat, and where he doesn't have to go up so high.
            let Some((slopes, tallest)) = self.slopes(from + way * far, to, ceiling) else { continue };
            let cost = cost + 1.5 * slopes + 0.6 * (crest - feet.y);
            if best.as_ref().is_some_and(|it| it.cost <= cost) {
                continue;
            }
            let (edge_at, to_at) = (from + way * edge_far, from + way * far);
            let (edge, mut landing) = (vec3(edge_at.x, crest, edge_at.y), vec3(to_at.x, to.high, to_at.y));
            if to.car.is_none() {
                // What sticks out of a wall holds him as well.
                landing.y = Person::settles(&self.around, landing.with_y(tallest));
            }
            if self.is_free(edge, landing, to.car) {
                best = Some(Found { car: to.car, edge, to: landing, heading: heading_of(vec3(way.x, 0.0, way.y)), cost });
            }
        }
        best
    }

    /// How far it goes up and down around there, and how high it is at most, in metres, if it is level
    /// enough to stand on.
    fn slopes(&self, at: Vec2, top: &Top, ceiling: f32) -> Option<(f32, f32)> {
        let (most, wide) = LEVEL[usize::from(top.car.is_some())];
        let ring = (0..8).map(|it| at + wide * Vec2::from_angle(it as f32 * std::f32::consts::FRAC_PI_4));
        let off: Vec<f32> = ring.filter_map(|it| Some(self.top_at(it, ceiling)?.high - top.high).filter(|it| it.abs() < most)).collect();
        // On a narrow wall there is only something on two sides of him.
        let holds = off.len() >= if top.car.is_some() { 7 } else { 4 };
        holds.then(|| off.into_iter().fold((0.0, top.high), |(far, high), it| (it.abs().max(far), high.max(top.high + it))))
    }

    /// Whether nothing is in his way there, up along it and over the edge, and where he stands then.
    fn is_free(&self, edge: Vec3, to: Vec3, car: Option<usize>) -> bool {
        let skip = car.map(|it| self.cars[it].body);
        let firm = |own: ColliderHandle, it: &Collider| stops_people(own, it) && (skip.is_none() || it.parent() != skip);
        let queries = self.around.world.query_pipeline_with_filter(QueryFilter::default().exclude_sensors().predicate(&firm));
        let feet = self.person.feet;
        let ball = Ball::new(OVER.1);
        let passes = |from: Vec3, to: Vec3| {
            let options = ShapeCastOptions { max_time_of_impact: 1.0, stop_at_penetration: false, ..Default::default() };
            queries.cast_shape(&Pose::from_translation(to_physics(from)), to_physics(to - from), &ball, options).is_none()
        };
        let over = edge.y + OVER.0;
        let above = feet.with_y(over.max(feet.y + 1.2));
        passes(feet + Vec3::Y * 1.2, above) && passes(above, to.with_y(above.y)) && Person::fits(&self.around, to, skip)
    }

    /// Whether a swimmer is held by the water there, for tests.
    #[cfg(test)]
    pub(crate) fn floats(&self) -> bool {
        self.person.swims && self.around.land.water_around(self.person.feet).is_some_and(|it| (it - crate::person::FLOATS - self.person.feet.y).abs() < 0.3)
    }
}

/// How high the top of a car is where he stands, for tests.
#[cfg(test)]
pub(crate) fn above(car: &crate::car::Car, feet: Vec3) -> Option<f32> {
    crate::deck::top(car, feet).map(|it| feet.y - it)
}

#[cfg(test)]
pub(crate) mod island;
#[cfg(test)]
mod tests;
