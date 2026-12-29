//! Somebody else at the wheel of a car that the physics has, who goes somewhere of their own and not
//! along the lanes of the traffic: the police, and whoever has taken their car back.

use glam::{Vec2, Vec3, Vec3Swizzles, vec2};
use studio_assets::cars::Class;
use studio_core::right_of;

use super::shaken::rolls_on;
use crate::car::{Car, Pedals};
use crate::rolling::Rolling;
use crate::STEP;

/// Metres a second that they take in bends, sideways, and to slow down.
const SIDEWAYS: f32 = 6.0;
const SLOWING: f32 = 6.5;
/// Seconds after which somebody who gets nowhere backs off, for how long they do, and for how much
/// longer each time that they get stuck again less than so many metres from there.
const STUCK: f32 = 1.3;
const BACKS: f32 = 1.6;
const LONGER: (f32, f32) = (0.9, 8.0);
/// Closer than the first one to whoever stands in their way, in metres, they go slowly. To get around them
/// they back off until they are so far away as the second one, for so many seconds at most.
const CLOSE: f32 = 2.5;
const CLEARS: (f32, f32) = (5.6, 5.0);
/// So much room is left beside whoever they get past, in metres. They steer for a place there that is so
/// far before their closer end, but also at least so far ahead.
const BESIDE: f32 = 0.7;
const AHEAD: f32 = 2.0;
/// With less room than the first one between them and their way somebody is in it, in metres, and until
/// they are past them with less than the second one.
const ROOM: (f32, f32) = (0.4, 0.95);
/// Closer than this to the end of the way, in metres, they are there.
const THERE: f32 = 6.0;

/// Where somebody drives.
#[derive(Clone, Debug, Default)]
pub(crate) enum Goal {
    /// Nowhere: they stop.
    #[default]
    Stops,
    /// Along a line of places on the roads, no faster than that in metres a second.
    Road { line: Vec<Vec2>, most: f32 },
    /// Straight at somewhere, no faster than that, up to so many metres before it.
    Straight { to: Vec2, most: f32, stops: f32 },
}

/// Whether they sit there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sits {
    AtTheWheel,
    /// They are on their way in or out.
    Boards,
    /// They have got out, and it waits for them.
    Out,
}

pub(crate) struct Driver {
    /// The number of the car.
    pub key: u32,
    pub goal: Goal,
    pub sits: Sits,
    /// How far along the line they are: the place that they have passed last.
    at: usize,
    /// For how many seconds they have got nowhere, and still back off.
    stuck: f32,
    backs: f32,
    /// Where they got stuck last, and how often they have been there.
    jammed: (Vec2, u32),
    /// They do that because of whoever stands before them.
    clears: bool,
    /// Where they steer for to get past somebody, on which side of them that is, which is 1 for the right
    /// one and 0 as long as nobody is there, and how far it is to whoever is right before them, in metres.
    around: Option<Vec2>,
    side: f32,
    gap: f32,
    /// Seconds since they have died at the wheel.
    dead: Option<f32>,
}

impl Driver {
    fn new(key: u32) -> Self {
        let jammed = (Vec2::INFINITY, 0);
        Self { key, goal: Goal::Stops, sits: Sits::AtTheWheel, at: 0, stuck: 0.0, backs: 0.0, jammed, clears: false, around: None, side: 0.0, gap: f32::MAX, dead: None }
    }

    pub fn is_dead(&self) -> bool {
        self.dead.is_some()
    }

    /// Whether they have come to the end of the road that they were to take.
    pub fn is_there(&self, car: &Car) -> bool {
        match &self.goal {
            Goal::Stops => false,
            Goal::Road { line, .. } => line.last().is_none_or(|it| it.distance(car.now.0.xz()) < THERE),
            Goal::Straight { to, stops, .. } => to.distance(car.now.0.xz()) < stops + 1.0,
        }
    }

    /// Looks where they are on their way, and at whoever is in it. That is not the car that they drive
    /// straight at, if it is the one with the number `after`.
    fn look(&mut self, car: &Car, others: &[Rolling], after: Option<u32>) {
        let (place, ahead, body) = (car.now.0.xz(), ahead(car), car.kind.body);
        let (way, most, after) = match &self.goal {
            Goal::Stops => (ahead, 0.0, None),
            Goal::Road { line, most } => {
                let near = line.iter().enumerate().skip(self.at).take(12);
                self.at = near.min_by(|a, b| a.1.distance_squared(place).total_cmp(&b.1.distance_squared(place))).map_or(self.at, |it| it.0);
                let next = line.iter().skip(self.at).take(2);
                let way = next.copied().reduce(|from, to| to - from).filter(|_| self.at + 1 < line.len());
                (way.unwrap_or(ahead).normalize_or(ahead), *most, None)
            }
            Goal::Straight { to, most, .. } => ((to - place).normalize_or(ahead), *most, after),
        };
        // Whoever still has to turn around looks where they drive.
        let way = if way.dot(ahead) > 0.5 { way } else { ahead };
        let (right, speed) = (right_of(way), car.speed.max(0.0));
        let reach = 6.0 + 1.1 * speed;
        let room = if self.around.is_some() { ROOM.1 } else { ROOM.0 };
        // Whoever is ahead of them or beside them, and slower than they want to be: how far their closer end
        // is, how far they stand to the right, how far that would have to be to get past them, and whether
        // they are right before the nose of the car.
        let minds = |it: &&Rolling| it.key != self.key && Some(it.key) != after && (it.level + car.kind.ride() - car.now.0.y).abs() < 2.0;
        let nose = place + ahead * body.z;
        let blocks: Vec<(f32, f32, f32, bool)> = others.iter().filter(minds).filter_map(|it| {
            let half = |way: Vec2| it.ahead.dot(way).abs() * it.half.y + right_of(it.ahead).dot(way).abs() * it.half.x;
            let (to, long, wide) = (it.place - place, half(way), body.x + half(right));
            let (gap, across) = (to.dot(way) - long - body.z, to.dot(right));
            let there = gap > -2.0 * (long + body.z) && gap < reach && across.abs() < wide + room;
            let before = (it.place - nose).dot(right).abs() < wide + 0.1 && (it.place - nose).dot(way) > 0.0;
            (there && most.max(speed) - it.velocity.dot(way) > 1.0).then_some((gap, across, wide, before))
        }).collect();
        self.gap = blocks.iter().filter(|it| it.3).map(|it| it.0).fold(f32::MAX, f32::min);
        self.around = blocks.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).map(|(gap, across, wide, _)| {
            if self.side == 0.0 {
                // On the side where there is more room, which is the middle of the road.
                self.side = if across > 0.4 { -1.0 } else { 1.0 };
            }
            place + way * (gap - AHEAD).max(AHEAD) + right * (across + self.side * (wide + BESIDE))
        });
        if self.around.is_none() {
            self.side = 0.0;
        }
    }

    /// The place that they steer for, how fast they go, and how far it is to where they stop.
    fn aims(&self, car: &Car) -> Option<(Vec2, f32, f32)> {
        let place = car.now.0.xz();
        let speed = car.speed.max(0.0);
        match &self.goal {
            Goal::Stops => None,
            Goal::Straight { to, most, stops } => {
                let far = (to.distance(place) - stops).max(0.0);
                Some((*to, most.min((2.0 * SLOWING * far).sqrt()), far))
            }
            Goal::Road { line, most } => {
                let reach = 4.5 + 0.42 * speed;
                let (mut left, mut from, mut aim) = (reach, place, None);
                let (mut wanted, mut far) = (*most, 0.0);
                let mut way: Option<Vec2> = None;
                for &next in &line[self.at.min(line.len())..] {
                    let to = next - from;
                    let long = to.length();
                    if long < 0.05 {
                        continue;
                    }
                    let own = to / long;
                    if way.is_none() && own.dot(ahead(car)) < 0.0 && long < 6.0 {
                        // Already past that one.
                        continue;
                    }
                    if let Some(way) = way {
                        // A bend over the metres that they need to get around it.
                        let bend = way.angle_to(own).abs() / long.clamp(4.0, 9.0);
                        let fits = (SIDEWAYS / bend.max(1e-3)).sqrt().max(4.0);
                        wanted = wanted.min((fits * fits + 2.0 * SLOWING * far).sqrt());
                    }
                    if aim.is_none() && long >= left {
                        aim = Some(from + own * left);
                    }
                    left -= long;
                    far += long;
                    (from, way) = (next, Some(own));
                    if far > 90.0 {
                        break;
                    }
                }
                let ends = far <= 90.0;
                if ends {
                    wanted = wanted.min((2.0 * SLOWING * (far - 0.5 * THERE).max(0.0)).sqrt());
                }
                Some((aim.unwrap_or(from), wanted, far))
            }
        }
    }

    /// What they do with the wheel and the pedals.
    fn pedals(&self, car: &Car) -> Pedals {
        if self.sits != Sits::AtTheWheel {
            return Pedals::held();
        }
        if let Some(since) = self.dead {
            return rolls_on(car, since, if self.key.is_multiple_of(2) { 0.2 } else { -0.2 });
        }
        let Some((aim, wanted, _)) = self.aims(car) else { return Pedals::held() };
        let (place, turn) = car.now;
        let ahead = ahead(car);
        let rear = (place + turn * car.kind.wheels[2].with_x(0.0)).xz();
        let to = aim - rear;
        let angle = ahead.perp_dot(to).atan2(ahead.dot(to));
        if self.backs > 0.0 {
            // Backwards with the wheels turned the other way, so that its nose comes around.
            let steer = -angle.signum() * if self.clears { 0.0 } else if angle.abs() > 0.35 { 1.0 } else { 0.4 };
            return Pedals { brake: 0.8, steer, smooth_steering: true, ..Pedals::default() };
        }
        let to = self.around.map_or(to, |it| it - rear);
        let angle = ahead.perp_dot(to).atan2(ahead.dot(to));
        let wheels = (2.0 * car.kind.wheelbase() * angle.sin() / to.length().max(1.0)).atan();
        // Whoever has it behind them turns as tightly as the wheels allow.
        let steer = if angle.abs() > 1.7 { angle.signum() } else { (wheels / car.kind.lock(car.speed)).clamp(-1.0, 1.0) };
        let sharp = if angle.abs() > 0.9 { 6.0 } else { f32::MAX };
        let slow = match self.around {
            _ if self.gap < CLOSE => (2.0 * SLOWING * (self.gap - 0.6).max(0.0)).sqrt(),
            // No faster around them than in any other bend.
            Some(_) => (SIDEWAYS * to.length() / (2.0 * angle.sin().abs()).max(1e-3)).sqrt().max(3.0),
            None => f32::MAX,
        };
        let wanted = wanted.min(sharp).min(slow);
        if wanted < 0.3 {
            return Pedals { steer, ..Pedals::held() };
        }
        let lacks = wanted - car.speed;
        Pedals {
            throttle: (0.6 * lacks).clamp(0.0, 1.0),
            brake: (-0.30 * (lacks + 0.6)).clamp(0.0, 1.0),
            steer,
            smooth_steering: true,
            ..Pedals::default()
        }
    }

    /// Notices that they get nowhere, and backs off then.
    fn go_on(&mut self, car: &Car) {
        if let Some(since) = &mut self.dead {
            *since += STEP;
            return;
        }
        self.backs -= STEP;
        let wants = self.sits == Sits::AtTheWheel && self.aims(car).is_some_and(|it| it.1 > 1.5 && it.2 > 1.0);
        self.stuck = if wants && self.backs <= 0.0 && car.speed.abs() < 0.5 { self.stuck + STEP } else { 0.0 };
        if self.stuck > STUCK {
            let place = car.now.0.xz();
            let again = if place.distance(self.jammed.0) < LONGER.1 { self.jammed.1 + 1 } else { 0 };
            self.jammed = (place, again);
            self.clears = self.gap < CLOSE;
            if again > 0 {
                // There was no way around on this side.
                self.side = -self.side;
            }
            (self.stuck, self.backs) = (0.0, if self.clears { CLEARS.1 } else { BACKS + LONGER.0 * again.min(3) as f32 });
        }
        if self.clears && self.gap > CLEARS.0 {
            self.backs = self.backs.min(0.0);
        }
    }
}

/// Which way a car faces, seen from above.
fn ahead(car: &Car) -> Vec2 {
    let it = car.now.1 * Vec3::Z;
    vec2(it.x, it.z).normalize_or(Vec2::Y)
}

/// All of them.
#[derive(Default)]
pub(crate) struct Drivers(Vec<Driver>);

impl Drivers {
    /// Somebody drives the car with that number from now on.
    pub fn add(&mut self, key: u32) -> &mut Driver {
        self.remove(key);
        self.0.push(Driver::new(key));
        let last = self.0.len() - 1;
        &mut self.0[last]
    }

    pub fn remove(&mut self, key: u32) {
        self.0.retain(|it| it.key != key);
    }

    pub fn of(&self, key: u32) -> Option<&Driver> {
        self.0.iter().find(|it| it.key == key)
    }

    pub fn of_mut(&mut self, key: u32) -> Option<&mut Driver> {
        self.0.iter_mut().find(|it| it.key == key)
    }

    /// Somebody has got in, or out, or is about to.
    pub fn sits(&mut self, key: u32, sits: Sits) {
        if let Some(it) = self.of_mut(key) {
            it.sits = sits;
        }
    }

    /// Somebody has died at the wheel.
    pub fn dies(&mut self, key: u32) {
        if let Some(it) = self.of_mut(key) {
            it.dead = it.dead.or(Some(0.0));
        }
    }

    /// Sends somebody somewhere else.
    pub fn send(&mut self, key: u32, goal: Goal) {
        if let Some(it) = self.of_mut(key) {
            (it.goal, it.at) = (goal, 0);
        }
    }

    /// Somebody who follows a line goes no faster than that along the rest of it, in metres a second.
    pub fn paces(&mut self, key: u32, faster: f32) {
        if let Some(Goal::Road { most, .. }) = self.of_mut(key).map(|it| &mut it.goal) {
            *most = faster;
        }
    }

    /// Whether one of them sits in the car with that number, or is on their way in or out.
    pub fn drives(&self, key: u32) -> bool {
        self.of(key).is_some_and(|it| it.sits != Sits::Out)
    }

    pub fn pedals(&self, car: &Car) -> Option<Pedals> {
        self.of(car.key).map(|it| it.pedals(car))
    }

    /// For finding faults: what each of them is up to.
    pub fn tell(&self, cars: &[Car]) -> Vec<String> {
        let tells = |it: &Driver| {
            let car = cars.iter().find(|car| car.key == it.key)?;
            let goal = match &it.goal {
                Goal::Stops => "stops".to_owned(),
                Goal::Road { line, most } => format!("road {} of {} at {most:.0} m/s", it.at, line.len()),
                Goal::Straight { to, most, .. } => format!("straight {:.0} m at {most:.0} m/s", to.distance(car.now.0.xz())),
            };
            let pedals = it.pedals(car);
            let doing = format!("throttle {:.1}, brake {:.1}, steers {:.1}", pedals.throttle, pedals.brake, pedals.steer);
            Some(format!("{} {:?} at {:.0}, {:.1} m/s, {goal}, {doing}, stuck {:.1}, backs {:.1}, gap {:.1}", it.key, it.sits, car.now.0, car.speed, it.stuck, it.backs, it.gap.min(99.0)))
        };
        self.0.iter().filter_map(tells).collect()
    }

    /// One step for all of them. Those whose cars are gone are gone as well. The player drives the one with
    /// the number `after`.
    pub fn go_on(&mut self, cars: &[Car], others: &[Rolling], after: Option<u32>) {
        self.0.retain(|it| cars.iter().any(|car| car.key == it.key));
        for it in &mut self.0 {
            let Some(car) = cars.iter().find(|car| car.key == it.key) else { continue };
            it.look(car, others, after);
            it.go_on(car);
        }
    }
}

/// Whether nobody can drive a car any more: it lies on its side or its roof, burns, has gone under, or
/// its engine is broken.
pub(crate) fn is_lost(car: &Car) -> bool {
    let upright = car.kind.class == Class::Scooter || (car.now.1 * Vec3::Y).y > 0.5;
    !upright || car.fire.is_lost() || car.soaked.share() > 0.5 || car.damage.engine <= 0.05
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::car::tests::{all, flat};
    use crate::math::heading_of;

    /// Lets somebody drive a car for so long, and tells where it is then.
    fn drives(goal: Goal, others: &[Rolling], seconds: f32, mut each: impl FnMut(&Car)) -> Option<Vec2> {
        let makes = all(&[Class::Car]);
        let make = makes.first()?;
        let mut around = flat();
        let north = heading_of(Vec3::NEG_Z);
        let mut cars = vec![Car::new(&mut around, make, Vec3::ZERO, north, [0; 3])];
        cars[0].key = 1;
        let mut drivers = Drivers::default();
        drivers.add(1).goal = goal;
        for _ in 0..(seconds / STEP) as usize {
            drivers.go_on(&cars, others, None);
            let pedals = drivers.pedals(&cars[0]).unwrap_or_default();
            cars[0].drive(&mut around, pedals, STEP);
            around.world.step();
            cars[0].settle(&around);
            each(&cars[0]);
        }
        Some(cars[0].now.0.xz())
    }

    #[test]
    fn somebody_follows_a_road_around_its_corners_and_stops_at_its_end() {
        let mut line: Vec<Vec2> = (0..12).map(|it| vec2(0.0, -5.0 * it as f32)).collect();
        line.extend((1..14).map(|it| vec2(5.0 * it as f32, -55.0)));
        let end = line[line.len() - 1];
        let road = line.clone();
        let mut off = 0.0_f32;
        let there = drives(Goal::Road { line, most: 20.0 }, &[], 16.0, |car| {
            let place = car.now.0.xz();
            let away = road.windows(2).map(|it| {
                let along = ((place - it[0]).dot(it[1] - it[0]) / 25.0).clamp(0.0, 1.0);
                place.distance(it[0].lerp(it[1], along))
            });
            off = off.max(away.fold(f32::MAX, f32::min));
        });
        let Some(there) = there else { return };
        assert!(there.distance(end) < 8.0, "it ended at {there}, not at {end}");
        assert!(off < 4.0, "{off} m off the road");
    }

    #[test]
    fn somebody_gets_past_a_car_that_stands_right_in_front_of_them() {
        let stands = Rolling { key: 2, place: vec2(0.0, -6.2), level: 0.0, velocity: Vec2::ZERO, ahead: vec2(0.0, -1.0), half: vec2(0.9, 2.2), turns: 0.0, minds: false };
        let line: Vec<Vec2> = (0..14).map(|it| vec2(0.0, -5.0 * it as f32)).collect();
        let end = line[line.len() - 1];
        let Some(there) = drives(Goal::Road { line, most: 12.0 }, &[stands], 22.0, |_| {}) else { return };
        assert!(there.distance(end) < 8.0, "it ended at {there}, not at {end}");
    }

    #[test]
    fn whoever_has_it_behind_them_turns_around() {
        let Some(there) = drives(Goal::Straight { to: vec2(0.0, 40.0), most: 12.0, stops: 5.0 }, &[], 14.0, |_| {}) else { return };
        assert!(there.distance(vec2(0.0, 40.0)) < 9.0, "it ended at {there}");
    }
}
