//! For trying out crashes without anybody at the wheel, as `examples/traffic.rs` does.

use std::f32::consts::TAU;

use glam::{Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::prelude::*;

use super::SHOTS;
use super::fright::Flight;
use super::shaken::Mind;
use super::vehicle::Vehicle;
use crate::Play;
use crate::car::Car;
use crate::crowd::Streets;
use crate::damage::Damage;
use crate::land::kind;
use crate::math::{pose, to_physics};

/// Seconds until both meet when one of them is sent into the other.
const SOON: f32 = 0.45;

impl Play {
    /// For looking at crashes: sends the car that is driven into the closest one of the traffic
    /// whose name ends like this, at a speed in metres a second, so that they meet in about half
    /// a second. It comes from `aside` radians to the left of straight ahead of the other one.
    /// The number of that.
    pub fn ram(&mut self, speed: f32, aside: f32, name: &str) -> Option<u32> {
        let index = self.driving?;
        let traffic = self.traffic.as_ref()?;
        let car = &self.cars[index];
        let place = car.now.0;
        let named = |it: &&Vehicle| self.makes[it.make].kind.name.to_lowercase().ends_with(&name.to_lowercase());
        let on_a_road = |it: &&Vehicle| it.hired.is_none() && it.speed > 3.0 && it.path.at(it.at + 10.0).way.is_some();
        let away = |it: &&Vehicle| it.place().distance(place);
        // Rather one that goes straight ahead.
        let bent = |it: &&Vehicle| 4000.0 * it.path.bend(it.at + 4.0, 6.0).abs();
        let other = traffic.vehicles.iter().filter(named).filter(on_a_road).min_by(|a, b| (away(a) + bent(a)).total_cmp(&(away(b) + bent(b))))?;
        // Where its middle will be then, and from where one gets there.
        let there = other.path.at(other.at - 0.5 * other.kind.wheelbase() + SOON * other.speed);
        let from = Vec2::from_angle(-aside).rotate(there.ahead);
        let at = there.place + from * (speed * SOON + car.kind.body.z + 0.4);
        // Not into somebody who stands there.
        let parked = self.cars.iter().enumerate().filter(|it| it.0 != index).map(|(_, it)| vec2(it.now.0.x, it.now.0.z));
        let others = traffic.vehicles.iter().filter(|it| it.key != other.key).map(Vehicle::flat);
        if others.chain(parked).any(|it| it.distance(at) < 4.5) {
            return None;
        }
        let turn = Quat::from_rotation_arc(Vec3::Z, vec3(-from.x, 0.0, -from.y));
        let (key, high) = (other.key, there.height + car.kind.ride());
        let body = &mut self.around.world.bodies[car.body];
        body.set_position(pose(vec3(at.x, high, at.y), turn), true);
        body.set_linvel(to_physics(turn * Vec3::Z * speed), true);
        body.set_angvel(to_physics(Vec3::ZERO), true);
        self.forget_speed();
        Some(key)
    }

    /// For looking at how drivers panic: somebody shoots at that place.
    pub fn alarm(&mut self, at: Vec3) {
        if let Some(streets) = &mut self.streets {
            streets.hears_shots(&self.around, at, at);
        }
        self.scares_drivers(at, SHOTS);
    }

    /// How many race off right now, want to turn round, and are about to leave what they drive, how many of the traffic
    /// the physics has besides them, and how many of those nobody drives any more.
    pub fn panics(&self) -> [usize; 5] {
        let Some(traffic) = &self.traffic else { return [0; 5] };
        let does = |what: Flight| traffic.vehicles.iter().filter(|it| it.flight() == Some(what)).count();
        let gone = traffic.shaken.iter().filter(|it| it.mind == Mind::Gone).count();
        [does(Flight::Races), does(Flight::Turns), does(Flight::Leaves), traffic.shaken.len(), gone]
    }

    /// The numbers of everything that drives within so many metres of a place.
    #[cfg(test)]
    pub(crate) fn near_traffic(&self, at: Vec3, metres: f32) -> Vec<u32> {
        let vehicles = self.traffic.iter().flat_map(|it| &it.vehicles);
        vehicles.filter(|it| it.place().distance(at) < metres).map(|it| it.key).collect()
    }

    /// The number of whatever drives closest by, and is called like that at the end of its name.
    pub fn passes(&self, name: &str) -> Option<u32> {
        let place = self.focus().0;
        let named = |it: &&Vehicle| self.makes[it.make].kind.name.to_lowercase().ends_with(&name.to_lowercase());
        let vehicles = self.traffic.as_ref()?.vehicles.iter().filter(named);
        vehicles.min_by(|a, b| a.place().distance(place).total_cmp(&b.place().distance(place))).map(|it| it.key)
    }

    /// Where the car with this number is, how it is turned, and how fast it goes.
    pub fn find(&self, key: u32) -> Option<(Vec3, Quat, f32)> {
        let own = self.cars.iter().find(|it| it.key == key).map(|it| (it.now.0, it.now.1, it.speed));
        own.or_else(|| self.traffic.as_ref()?.vehicles.iter().find(|it| it.key == key).map(|it| (it.now().0, it.now().1, it.speed)))
    }

    /// For looking at how people fall: sends the car that is driven towards the closest
    /// person whom it can reach, at a speed in metres a second, so that it gets there in
    /// about a second. Where they are then.
    pub fn run_over(&mut self, speed: f32) -> Option<Vec3> {
        let car = &self.cars[self.driving?];
        let (place, long) = (vec2(car.now.0.x, car.now.0.z), car.kind.body.z + 0.3);
        let (there, way) = self.streets.as_mut()?.victim(&self.around, place, speed, long)?;
        self.autopilot = None;
        let at = there - vec3(way.x, 0.0, way.y) * (speed + long) + Vec3::Y * car.kind.ride();
        let turn = Quat::from_rotation_arc(Vec3::Z, vec3(way.x, 0.0, way.y));
        let body = &mut self.around.world.bodies[car.body];
        body.set_position(pose(at, turn), true);
        body.set_linvel(to_physics(turn * Vec3::Z * speed), true);
        body.set_angvel(to_physics(Vec3::ZERO), true);
        self.forget_speed();
        Some(there)
    }

    /// Takes a car whose name ends like this from whoever drives it: the closest one that stands
    /// or goes slowly, or else the closest of all, which stops for that.
    pub fn steal(&mut self, name: &str) -> bool {
        let place = self.focus().0;
        let Some(traffic) = &mut self.traffic else { return false };
        let named = |it: &Vehicle| self.makes[it.make].kind.name.to_lowercase().ends_with(&name.to_lowercase());
        let away = |it: &Vehicle| it.place().distance(place) + if it.speed < 3.0 { 0.0 } else { 1000.0 };
        let cars = traffic.vehicles.iter_mut().filter(|it| it.hired.is_none() && named(it));
        let Some(car) = cars.min_by(|a, b| away(a).total_cmp(&away(b))) else { return false };
        car.speed = car.speed.min(2.9);
        let feet = car.place() + car.going().turn * vec3(-2.6, -0.48, -1.4);
        self.driving = None;
        self.person.put(feet, 0.0);
        self.get_in_or_out();
        self.boarding.is_some()
    }

    /// Where the car is that the player gets into right now, and how it is turned.
    pub fn boarded(&self) -> Option<(Vec3, Quat)> {
        let key = self.boarding.as_ref()?.key;
        self.cars.iter().find(|it| it.key == key).map(|it| it.now)
    }

    /// Puts the player on foot right in front of the closest person who stands there, so many
    /// metres away and face to face, or behind one who walks. Who that is.
    pub fn meet(&mut self, away: f32, stands: bool) -> Option<u32> {
        let near = self.focus().0;
        let streets = self.streets.as_mut()?;
        let (number, at, facing) = streets.someone(near, stands)?;
        streets.watch(number);
        let way = crate::math::way_of(facing) * if stands { away } else { -away };
        self.driving = None;
        self.boarding = None;
        let towards = facing + if stands { std::f32::consts::PI } else { 0.0 };
        self.person.put(at + way + Vec3::Y * 0.05, towards);
        // The camera is behind him, and sees them as well.
        self.follow.face(towards);
        Some(number)
    }

    /// Puts the player on foot beside the way of the closest person who walks: so many metres
    /// ahead of them and to their right, turned to them. They come past him. Who that is.
    pub fn await_walker(&mut self, ahead: f32, aside: f32) -> Option<u32> {
        let near = self.focus().0;
        let streets = self.streets.as_mut()?;
        let (number, at, facing) = streets.someone(near, false)?;
        streets.watch(number);
        let way = crate::math::way_of(facing);
        let towards = facing + std::f32::consts::PI;
        self.driving = None;
        self.boarding = None;
        self.person.put(at + way * ahead + way.cross(Vec3::Y) * aside + Vec3::Y * 0.05, towards);
        self.follow.face(towards);
        Some(number)
    }

    /// Lets somebody in the streets feel like that about him: see [`Streets::dispose`].
    pub fn dispose(&mut self, number: u32, how: &str) -> bool {
        self.streets.as_mut().is_some_and(|it| it.dispose(number, how))
    }

    /// The same in front of a guest of the night club, if one is within so many metres.
    pub fn meet_guest(&mut self, away: f32, within: f32) -> bool {
        let near = self.focus().0;
        let guest = self.streets.as_ref().and_then(|it| it.guest(near)).filter(|it| it.0.distance(near) < within);
        let Some((at, facing)) = guest else { return false };
        self.driving = None;
        self.boarding = None;
        self.person.put(at + crate::math::way_of(facing) * away + Vec3::Y * 0.05, facing + std::f32::consts::PI);
        true
    }

    /// Puts the player on foot in front of the closest car that waits or comes slowly, so many
    /// metres ahead of its nose. The number of the car.
    pub fn stand_in_the_way(&mut self, away: f32) -> Option<u32> {
        let near = self.focus().0;
        let ahead = |it: &Vehicle| it.path.at(it.nose() + away);
        let on_a_road = |it: &&Vehicle| it.speed < 9.0 && ahead(it).way.is_some();
        let car = self.traffic.as_ref()?.vehicles.iter().filter(on_a_road).min_by(|a, b| a.place().distance(near).total_cmp(&b.place().distance(near)))?;
        let (spot, key) = (ahead(car), car.key);
        self.driving = None;
        self.boarding = None;
        self.person.put(vec3(spot.place.x, spot.height + 0.1, spot.place.y), 0.0);
        Some(key)
    }

    /// Nobody walks there any more, or nobody drives, to see what they cost.
    pub fn empty_streets(&mut self, people: bool, cars: bool) {
        if people {
            self.streets = Some(Streets::new(Vec::new(), 0));
        }
        if cars {
            self.traffic = None;
        }
    }

    /// The numbers of all makes, for pictures of each: boats come last, because the player
    /// goes to sea with them. What flies is not among them.
    pub fn fleet(&self) -> Vec<usize> {
        let mut all: Vec<usize> = (0..self.makes.len()).filter(|&it| self.makes[it].kind.class != studio_assets::cars::Class::Aircraft).collect();
        all.sort_by_key(|&it| self.makes[it].kind.hull.is_some());
        all
    }

    /// Where the first car stands on the ground, and which way it points: a place for
    /// pictures of cars.
    pub fn parking(&self) -> Option<(Vec3, f32)> {
        let car = self.cars.first()?;
        Some((car.now.0 - Vec3::Y * car.kind.ride(), car.heading()))
    }

    /// Leaves nothing there but one of a make, in its first colour or in another, with nobody
    /// in it, for a picture of it alone. Returns what it is called and half the size of its
    /// body. Boats and the police stay out of it.
    pub fn stand_alone(&mut self, number: usize, paint: Option<[u8; 3]>, (place, heading): (Vec3, f32)) -> Option<(&'static str, Vec3)> {
        let kind = self.makes.get(number)?.kind;
        if kind.hull.is_some() || kind.police {
            return None;
        }
        self.clear_cars();
        let ground = self.surface_below(place + Vec3::Y * 2.5).unwrap_or(place);
        self.put(number, ground, heading, paint.unwrap_or(kind.paints[0]));
        Some((kind.name, kind.body))
    }

    /// No car stands or drives anywhere any more.
    pub fn clear_cars(&mut self) {
        self.traffic = None;
        for key in self.cars.iter().map(|it| it.key).collect::<Vec<_>>() {
            self.take_away(key);
        }
    }

    /// Puts one of another make in the place of the car that is driven, for pictures, and
    /// returns what it is called. A boat goes to the closest beach instead.
    pub fn swap_car(&mut self, number: usize) -> Option<&'static str> {
        self.autopilot = None;
        let make = self.makes.get(number)?.clone();
        let car = self.cars.get(self.driving?)?;
        let (place, mut heading) = (car.now.0 - Vec3::Y * car.kind.ride(), car.heading());
        let mut ground = self.surface_below(place + Vec3::Y * 2.5).unwrap_or(place);
        if let Some(hull) = make.kind.hull {
            let (sea, bow) = self.closest_berth(vec2(place.x, place.z))?;
            (ground, heading) = (sea - Vec3::Y * hull.draft, bow);
        }
        let paint = make.kind.paints[number % make.kind.paints.len()];
        self.keys += 1;
        let mut car = Car::new(&mut self.around, &make, ground, heading, paint);
        car.key = self.keys;
        let old = std::mem::replace(&mut self.cars[self.driving?], car);
        self.around.world.remove_body(old.body);
        Some(make.kind.name)
    }

    /// Turns the camera, and with it the way that somebody on foot walks.
    pub fn face(&mut self, heading: f32) {
        self.follow.aim.x = heading;
    }

    /// Nobody in the street notices any car for the next moments.
    pub fn let_dream(&mut self) {
        if let Some(streets) = &mut self.streets {
            streets.dream();
        }
    }

    /// Whether a wall or a roof stands between two places.
    pub fn is_walled(&self, from: Vec3, to: Vec3) -> bool {
        let way = to - from;
        let far = way.length();
        if far < 1e-4 {
            return false;
        }
        let wall = |_: ColliderHandle, it: &Collider| it.user_data == kind::HOUSES;
        let filter = QueryFilter::only_fixed().exclude_sensors().predicate(&wall);
        let ray = Ray::new(to_physics(from), to_physics(way / far));
        self.around.world.cast_ray(&ray, far, true, filter).is_some()
    }

    /// Whether a car gets from one place to another in a straight line, past houses and
    /// whatever else stands there.
    pub fn is_open(&self, from: Vec3, to: Vec3) -> bool {
        let way = to - from;
        let far = way.length().max(1e-3);
        let stands = |_: ColliderHandle, it: &Collider| [kind::HOUSES, kind::POST, kind::PLANT, kind::SAPLING].contains(&it.user_data);
        let filter = QueryFilter::only_fixed().exclude_sensors().predicate(&stands);
        let queries = self.around.world.query_pipeline_with_filter(filter);
        let options = ShapeCastOptions { max_time_of_impact: far, stop_at_penetration: false, ..ShapeCastOptions::default() };
        let start = Pose::from_translation(to_physics(from));
        queries.cast_shape(&start, to_physics(way / far), &Ball::new(0.78), options).is_none()
    }

    /// What the car that is driven touches, as the kinds of land.rs.
    pub fn touched(&self) -> Vec<(u128, Vec3)> {
        let Some(car) = self.driving.map(|index| &self.cars[index]) else { return Vec::new() };
        let world = &self.around.world;
        let pairs = world.contact_pairs_with(car.collider).filter(|it| it.has_any_active_contact());
        let kinds = pairs.filter_map(|it| {
            let other = if it.collider1 == car.collider { it.collider2 } else { it.collider1 };
            let other = world.colliders.get(other)?;
            Some((other.user_data, crate::math::from_physics(other.position().translation)))
        });
        kinds.collect()
    }

    /// Where the cars are that do not belong to the traffic.
    pub fn own_cars(&self) -> Vec<Vec3> {
        self.cars.iter().map(|it| it.now.0).collect()
    }

    /// How the car that is driven stands there: how far it leans and over whom its wheels
    /// climb, and how many people have fallen beside it.
    pub fn stance(&self) -> String {
        let Some(car) = self.driving.map(|index| &self.cars[index]) else { return String::new() };
        let (place, turn) = car.now;
        let up = turn * Vec3::Y;
        let close = self.limbs().iter().filter(|it| it.1.first().is_some_and(|it| it.distance(place) < 3.5)).count();
        let hangs = car.wheels().map(|it| (100.0 * (it.0.y - car.kind.wheels[0].y)).round());
        format!("up {:.2}, wheels {hangs:?} cm higher, climb {:.2?}, {close} fallen people, engine {:.2}, {:.1} m/s", up.y, car.climbs, car.damage.engine, car.speed)
    }

    /// Where the pieces of everybody are who falls right now, the hips and the chest first.
    pub fn limbs(&self) -> Vec<(u32, Vec<Vec3>)> {
        self.streets.as_ref().map_or_else(Vec::new, |it| it.limbs())
    }

    /// Puts the car that is driven on a road close to a place, as good as new, for another
    /// try.
    pub fn put_on_road(&mut self, place: Vec2) -> bool {
        let Some(index) = self.driving else { return false };
        let kind = self.cars[index].kind;
        if let Some(make) = self.makes.iter().find(|it| it.kind.name == kind.name) {
            self.cars[index].damage = Damage::none(kind, make.parts.clone());
        }
        let roads = self.around.land.roads.clone();
        let Some(near) = roads.closest(place, 40.0).and_then(|it| roads.at(it)).filter(|it| it.edge < 0.5) else { return false };
        let (ahead, car) = (near.station.ahead, &self.cars[index]);
        let at = vec3(near.station.place.x, near.station.height + car.kind.ride() + 0.05, near.station.place.y);
        let turn = Quat::from_rotation_arc(Vec3::Z, vec3(ahead.x, 0.0, ahead.y));
        let body = &mut self.around.world.bodies[car.body];
        body.set_position(pose(at, turn), true);
        body.set_linvel(to_physics(Vec3::ZERO), true);
        body.set_angvel(to_physics(Vec3::ZERO), true);
        true
    }

    /// Where somebody was hit last, or else where the car is that is driven.
    pub fn last_hit(&self) -> Vec3 {
        self.streets.as_ref().and_then(|it| it.last_hit()).unwrap_or_else(|| self.focus().0)
    }

    /// From which side one sees a place best from so many metres away, and best from where
    /// one looked before.
    pub fn clear_way(&self, at: Vec3, far: f32, before: Option<Vec3>) -> Vec3 {
        let filter = QueryFilter::only_fixed().exclude_sensors();
        let open = |way: Vec3| {
            let ray = Ray::new(to_physics(at), to_physics(way));
            self.around.world.cast_ray(&ray, far + 0.3, true, filter).map_or(far + 0.3, |it| it.1)
        };
        let ways = (0..32).map(|step| {
            let flat = Vec2::from_angle(step as f32 * TAU / 32.0 + 0.6);
            vec3(flat.x, 0.30, flat.y).normalize()
        });
        let keeps = |way: Vec3| before.map_or(0.0, |it| 0.25 * far * it.dot(way));
        let worth = |way: Vec3| open(way) + keeps(way);
        ways.max_by(|a, b| worth(*a).total_cmp(&worth(*b))).unwrap_or(Vec3::Y)
    }

    /// One line about every car that was in a crash, for finding faults.
    pub fn crashed(&self) -> Vec<String> {
        let shaken = self.traffic.iter().flat_map(|it| &it.shaken);
        let told = shaken.filter_map(|it| {
            let car = self.cars.iter().find(|car| car.key == it.vehicle.key)?;
            let (place, turn) = car.now;
            let deep = car.damage.dents.nodes.iter().map(|it| it.truncate().length()).fold(0.0, f32::max);
            Some(format!(
                "{} {} at {place:.1}, {:.1} m/s, up {:.2}, hit with {:.1} m/s, {:.0} cm dents, engine {:.2}, still {:.1} s, fit {}, {:?}",
                it.vehicle.key,
                car.kind.name,
                car.speed,
                (turn * Vec3::Y).y,
                it.hard,
                100.0 * deep,
                car.damage.engine,
                it.still,
                it.is_fit(car),
                it.mind,
            ))
        });
        told.collect()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use glam::Mat4;
    use studio_assets::cars::Class;
    use studio_assets::crowd::Look;
    use studio_assets::people::Joint;
    use studio_core::{HeightField, Id, Network, Road, RoadKind, RoadPoint, Swell};
    use studio_town::Settled;

    use super::super::path::Map;
    use super::super::shaken::Mind;
    use super::super::{NEAR, SHOTS};
    use super::*;
    use crate::car::tests::{Faults, all, makes};
    use crate::body::elbow_inside;
    use crate::crowd::{ARM, FOOT, FOREARM, HAND, SHOULDER, THIGH};
    use crate::{Controls, Land, Make, STEP, Start};

    /// Streets around a block on level ground, with traffic on them, and the player in a car
    /// beside one of them. There are only such cars and people.
    fn block(makes: Vec<Make>, looks: Vec<Look>) -> Play {
        let road = |id: u32, places: [(f32, f32); 2]| {
            let points = places.map(|place| RoadPoint { place: place.into(), height: 0.0, bridge: false, tunnel: false });
            Road { id: Id(id), width: 8.0, ..Road::new(RoadKind::Street, points.to_vec()) }
        };
        let corners = [(-110.0, -110.0), (110.0, -110.0), (110.0, 110.0), (-110.0, 110.0)];
        let roads: Vec<Road> = (0..4).map(|it| road(it as u32 + 1, [corners[it], corners[(it + 1) % 4]])).collect();
        let land = Land {
            heights: Arc::new(HeightField::level(1024.0, 513)),
            roads: Arc::new(Network::new(&roads, 1024.0)),
            settled: Arc::new(Settled::default()),
            sea: None,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let mut play = Play::new(land, Start::Riding { eye: vec3(0.0, 2.0, -90.0), forward: vec3(0.0, -0.4, 1.0).normalize() });
        play.bring(makes);
        play.populate(looks);
        while play.status().loading {
            play.update(STEP, &Controls::default());
            std::thread::sleep(Duration::from_millis(1));
        }
        play
    }

    fn run(play: &mut Play, seconds: f32, mut each: impl FnMut(&Play)) {
        for _ in 0..(seconds / STEP) as usize {
            play.time += STEP;
            play.update(STEP, &Controls::default());
            each(play);
        }
    }

    #[test]
    fn whoever_was_hit_drives_on() {
        let mut play = block(Vec::new(), Vec::new());
        run(&mut play, 6.0, |_| ());
        assert!(play.crowded()[1] > 3, "{:?} people and cars", play.crowded());
        assert!(play.ram(11.0, 0.0, "").is_some(), "nobody to drive into");
        let deep = |car: &crate::car::Car| car.damage.dents.nodes.iter().map(|it| it.truncate().length()).fold(0.0, f32::max);
        let mut other = None;
        run(&mut play, 4.0, |play| {
            let shaken = &play.traffic.as_ref().expect("there is traffic").shaken;
            other = other.or_else(|| shaken.iter().find(|it| it.hard > 2.0).map(|it| it.vehicle.key));
        });
        let key = other.expect("somebody was hit");
        // Both are bent, and they are not in each other.
        let own = &play.cars[play.driving.expect("somebody drives")];
        assert!(deep(own) > 0.01, "its own dents are {} m deep", deep(own));
        let theirs = play.cars.iter().find(|it| it.key == key).expect("it is a car like all others now");
        assert!(deep(theirs) > 0.01, "the dents of the other one are {} m deep", deep(theirs));
        assert!(own.now.0.distance(theirs.now.0) > 1.5, "{} and {}", own.now.0, theirs.now.0);
        // The player gets out of the way, and after a while the other one goes on.
        let from = theirs.now.0;
        let own = play.cars[play.driving.expect("somebody drives")].body;
        play.around.world.bodies[own].set_position(pose(vec3(0.0, 0.6, 0.0), Quat::IDENTITY), true);
        let mut far = 0.0_f32;
        run(&mut play, 25.0, |play| {
            let traffic = play.traffic.as_ref().expect("there is traffic");
            let shaken = play.cars.iter().filter(|it| it.key == key).map(|it| it.now.0);
            let calm = traffic.vehicles.iter().filter(|it| it.key == key).map(|it| it.place());
            far = shaken.chain(calm).map(|it| it.distance(from)).fold(far, f32::max);
        });
        assert!(far > 15.0, "it only went {far} m further");
    }

    #[test]
    fn traffic_keeps_its_distance() {
        let mut play = block(Vec::new(), Vec::new());
        let mut closest = f32::MAX;
        run(&mut play, 45.0, |play| {
            let places: Vec<Vec3> = play.traffic.iter().flat_map(|it| &it.vehicles).map(Vehicle::place).collect();
            for (index, one) in places.iter().enumerate() {
                closest = places[index + 1..].iter().map(|it| it.distance(*one)).fold(closest, f32::min);
            }
        });
        // They pass each other on two lanes.
        assert!(closest > 2.4, "two of them were {closest} m apart");
    }

    /// A block where this make drives around, the player as he looks in the game, and everybody
    /// else. None without the library.
    fn lively(make: &Make) -> Option<Play> {
        let library = studio_assets::library_folder();
        let people = studio_assets::people::open(&library.join("people.pack")).ok()?;
        let wardrobe = studio_assets::crowd::wardrobe(&library.join(studio_assets::crowd::FILE)).ok()?;
        let mut play = block(vec![make.clone()], wardrobe.looks(1));
        assert!(play.embody(0, people[0].rig.clone()));
        run(&mut play, 5.0, |_| ());
        Some(play)
    }

    /// Lets the closest car stop where it is, and puts the player beside it. Its number.
    fn stop_one(play: &mut Play) -> u32 {
        let place = play.focus().0;
        let away = |it: &Vehicle| it.place().distance(place);
        let cars = &mut play.traffic.as_mut().unwrap().vehicles;
        let car = cars.iter_mut().filter(|it| it.path.at(it.at + 12.0).way.is_some()).min_by(|a, b| away(a).total_cmp(&away(b))).unwrap();
        car.speed = 0.0;
        car.key
    }

    /// Nobody's elbow goes further into their chest than this, in metres.
    const INSIDE: f32 = 0.03;

    /// How somebody moved while they were watched: how far any of their bones went at most from
    /// one step to the next, which one that was, and when.
    #[derive(Default)]
    struct Moves {
        last: Option<Vec<Joint>>,
        most: (f32, usize, f32),
        /// How deep an elbow of theirs was inside their chest, and when.
        elbow: (f32, f32),
    }

    impl Moves {
        fn on(&mut self, time: f32, joints: Vec<Joint>) {
            for (bone, (a, b)) in self.last.iter().flatten().zip(&joints).enumerate() {
                let far = a.place.distance(b.place);
                if far > self.most.0 {
                    self.most = (far, bone, time);
                }
            }
            self.last = Some(joints);
        }

        /// The same for somebody of the crowd who does `what`.
        fn sees(&mut self, time: f32, what: &str, joints: Vec<Joint>) {
            if what != "falls" {
                let at = |bone: usize| SHOULDER.map(|it| joints[it + bone].place);
                self.elbows(time, elbow_inside(at(ARM), at(FOREARM), joints[0].place));
            }
            self.on(time, joints);
        }

        fn elbows(&mut self, time: f32, deep: f32) {
            if deep > self.elbow.0 {
                self.elbow = (deep, time);
            }
        }
    }

    #[test]
    fn drivers_are_dragged_out_before_he_gets_in() {
        let chosen = ["Hibari", "Tafano", "Knapp", "Vind"];
        let mut few: Vec<Make> = makes().into_iter().filter(|it| chosen.iter().any(|name| it.kind.name.ends_with(name))).collect();
        if few.is_empty() {
            few = makes().into_iter().skip(1).take(3).collect();
        }
        std::thread::scope(|scope| {
            for make in &few {
                scope.spawn(move || steals(make));
            }
        });
    }

    fn steals(make: &Make) {
        let Some(mut play) = lively(make) else { return };
        let (name, mut faults) = (make.kind.name, Faults::default());
        let key = stop_one(&mut play);
        assert!(play.steal(""), "{name}: nobody to take a car from");
        assert_eq!(play.boarding.as_ref().map(|it| it.key), Some(key));
        let (mut own, mut theirs) = (Moves::default(), Moves::default());
        let (mut apart, mut off, mut crown) = ((f32::MAX, 0.0), (0.0_f32, 0.0), (f32::MIN, 0.0));
        let (mut seen, mut time, mut hauls, mut fell, mut rides) = (Vec::new(), 0.0, None, None, None);
        while time < 12.0 && rides.is_none() {
            run(&mut play, 1.01 * STEP, |_| ());
            time += STEP;
            let Some(car) = play.cars.iter().find(|it| it.key == key) else { continue };
            let into = Mat4::from_rotation_translation(car.now.1, car.now.0).inverse();
            let shown = play.shown();
            let body = play.body.as_ref().unwrap();
            let own_bones = body.joints_of(&(shown.people[0].now, shown.people[0].bones.clone()));
            let at = |it: &Joint| into.transform_point3(it.place);
            let car = play.cars.iter().find(|it| it.key == key).unwrap();
            let haul = play.boarding.as_ref().and_then(|it| it.haul(1.0));
            let Some((what, bones)) = play.streets.as_ref().unwrap().whereabouts(key) else {
                faults.unless(seen.is_empty(), || format!("{name}: nobody is there after {time:.2} s"));
                continue;
            };
            if seen.last() != Some(&what) {
                seen.push(what);
                println!("{name} {time:.2} s: {what}, hips at {:.2}, his own at {:.2}", at(&bones[0]), at(&own_bones[0]));
            }
            if let Some(haul) = haul {
                if what == "leaves" {
                    hauls.get_or_insert(time);
                    let near = bones[0].place.distance(own_bones[0].place);
                    if near < apart.0 {
                        apart = (near, time);
                    }
                    // Their head is below the edge of the roof as long as it is inside.
                    let head = at(&bones[5]);
                    if head.x.abs() < car.kind.body.x - 0.12 && head.y - car.kind.roof() > crown.0 {
                        crown = (head.y - car.kind.roof(), time);
                    }
                }
                if let Some(grips) = haul.grips.filter(|_| haul.holds > 0.98) {
                    let hands = ["LeftHand", "RightHand"].map(|it| at(&own_bones[body.bone(it).unwrap()]));
                    let far = grips.iter().map(|grip| hands.iter().map(|it| it.distance(*grip)).fold(f32::MAX, f32::min)).fold(0.0, f32::max);
                    if far > off.0 {
                        off = (far, time);
                    }
                }
            }
            if what == "falls" && fell.is_none() {
                fell = Some((time, at(&bones[0])));
            }
            theirs.sees(time, what, bones);
            own.elbows(time, body.elbow_inside(&own_bones));
            own.on(time, own_bones);
            if play.driving.is_some() {
                rides = Some(time);
            }
        }
        // They lie on the road beside the door, or are getting up from there.
        let (_, bones) = play.streets.as_ref().unwrap().whereabouts(key).expect("somebody has lost their car");
        let car = play.cars.iter().find(|it| it.key == key).unwrap();
        let lies = car.now.1.inverse() * (bones[0].place - car.now.0);
        println!(
            "{name}: hauls from {hauls:.2?} s, thrown at {fell:.2?}, rides after {rides:.2?} s; they leap {:.3} m (bone {} at {:.2} s), he leaps {:.3} m (bone {} at {:.2} s); hips {:.2} m apart at {:.2} s, hands {:.2} m off at {:.2} s, head {:.2} m above the roof at {:.2} s; in the end they are at {lies:.2}",
            theirs.most.0, theirs.most.1, theirs.most.2, own.most.0, own.most.1, own.most.2, apart.0, apart.1, off.0, off.1, crown.0, crown.1
        );
        faults.unless(seen.starts_with(&["sits", "leaves", "falls"]), || format!("{name}: the driver {seen:?}"));
        faults.unless(rides.is_some(), || format!("{name}: he does not sit at the wheel after 12 s"));
        faults.unless(theirs.most.0 < 0.24, || format!("{name}: bone {} of the driver leaps {:.2} m at {:.2} s", theirs.most.1, theirs.most.0, theirs.most.2));
        faults.unless(own.most.0 < 0.19, || format!("{name}: his bone {} leaps {:.2} m at {:.2} s", own.most.1, own.most.0, own.most.2));
        println!("{name}: an elbow of his {:.2} m inside his chest at {:.2} s, and one of theirs {:.2} m at {:.2} s", own.elbow.0, own.elbow.1, theirs.elbow.0, theirs.elbow.1);
        faults.unless(own.elbow.0 < INSIDE, || format!("{name}: his elbow is {:.2} m inside his chest at {:.2} s", own.elbow.0, own.elbow.1));
        faults.unless(theirs.elbow.0 < INSIDE, || format!("{name}: their elbow is {:.2} m inside their chest at {:.2} s", theirs.elbow.0, theirs.elbow.1));
        faults.unless(apart.0 > 0.30, || format!("{name}: both are only {:.2} m apart at {:.2} s", apart.0, apart.1));
        faults.unless(off.0 < 0.30, || format!("{name}: a hand is {:.2} m off what it holds at {:.2} s", off.0, off.1));
        faults.unless(crown.0 < -0.02, || format!("{name}: their head is {:.2} m above the edge of the roof at {:.2} s", crown.0, crown.1));
        faults.unless(lies.x.abs() > car.kind.body.x + 0.2, || format!("{name}: they end at {lies:.2}"));
    }

    #[test]
    fn whoever_gives_up_opens_the_door_and_gets_out() {
        let all = makes();
        let Some(make) = all.iter().find(|it| it.kind.name.ends_with("Hibari")).or(all.last()) else { return };
        let Some(mut play) = lively(make) else { return };
        let (key, mut faults) = (stop_one(&mut play), Faults::default());
        let place = play.traffic.as_ref().unwrap().vehicles.iter().find(|it| it.key == key).unwrap().place();
        play.driving = None;
        play.person.put(place + vec3(2.5, 0.1, 6.0), 0.0);
        let mut traffic = play.traffic.take().unwrap();
        let car = traffic.give_away(&mut play.around, place).unwrap();
        assert_eq!(car.key, key);
        play.cars.push(car);
        traffic.shaken.last_mut().unwrap().mind = Mind::Gone;
        play.traffic = Some(traffic);
        let (mut moves, mut seen, mut time, mut widest, mut stood) = (Moves::default(), Vec::new(), 0.0, 0.0_f32, 0.0);
        let mut last = 0.0;
        while time < 9.0 && stood < 1.5 {
            run(&mut play, 1.01 * STEP, |_| ());
            time += STEP;
            let shown = play.shown();
            let Some(index) = play.cars.iter().position(|it| it.key == key) else { continue };
            let open = |it: &studio_assets::cars::PartPose| Quat::from_mat4(&it.moved).to_scaled_axis().y.abs();
            let doors = play.cars[index].damage.parts.iter().zip(&shown.cars[index].parts).filter(|it| it.0.role == studio_assets::cars::Role::Door);
            last = doors.filter_map(|it| it.1.as_ref().map(open)).fold(0.0, f32::max);
            widest = widest.max(last);
            let Some((what, bones)) = play.streets.as_ref().unwrap().whereabouts(key) else { continue };
            if seen.last() != Some(&what) {
                seen.push(what);
                println!("{time:.2} s: {what}");
            }
            stood += if what == "stands" { STEP } else { 0.0 };
            moves.sees(time, what, bones);
        }
        println!("{seen:?}, the door opens {widest:.2} and ends at {last:.2}; they leap {:.3} m (bone {} at {:.2} s)", moves.most.0, moves.most.1, moves.most.2);
        faults.unless(seen == ["sits", "leaves", "stands"], || format!("they {seen:?}"));
        faults.unless(widest > 1.0 && last < 0.02, || format!("the door opens by {widest:.2} and ends at {last:.2}"));
        faults.unless(moves.most.0 < 0.12, || format!("bone {} leaps {:.2} m at {:.2} s", moves.most.1, moves.most.0, moves.most.2));
    }

    /// Scooters with riders, or cars as well, on the block.
    pub(crate) fn riders(cars: bool) -> Option<Play> {
        let mut few = all(&[Class::Scooter]);
        few.truncate(1);
        few.extend(makes().into_iter().take(if cars { 3 } else { 0 }));
        let library = studio_assets::library_folder();
        let people = studio_assets::people::open(&library.join("people.pack")).ok()?;
        let wardrobe = studio_assets::crowd::wardrobe(&library.join(studio_assets::crowd::FILE)).ok()?;
        let mut play = block(few, wardrobe.looks(1));
        assert!(play.embody(0, people[0].rig.clone()));
        run(&mut play, 3.0, |_| ());
        Some(play)
    }

    #[test]
    fn rydego_passes_with_and_without_a_passenger() {
        let Some(mut play) = riders(false) else { return };
        let mut seen = [false; 2];
        // The same few bikes can circle the block indefinitely. Sample fresh traffic.
        for seed in 1..=12 {
            let streets = play.streets.as_ref().unwrap();
            for bike in &play.traffic.as_ref().unwrap().vehicles {
                let Some(saddle) = bike.saddle(1.0) else { continue };
                let Some(ride) = saddle.passing else { continue };
                if !streets.is_seated(bike.key) {
                    continue;
                }
                assert!(bike.hired.is_none());
                assert_eq!(bike.paint, ride.paint());
                let helmets: Vec<_> = streets.helmets().filter(|(key, _, _)| *key == bike.key || *key == bike.key | (1 << 29)).collect();
                assert_eq!(helmets.len(), 1 + usize::from(ride.passenger));
                assert!(helmets.iter().all(|(_, head, colour)| head.is_finite() && *colour == crate::ride::helmet::ORANGE));
                if ride.passenger {
                    let back = helmets[1].1.w_axis.truncate() - helmets[0].1.w_axis.truncate();
                    assert!(saddle.now.inverse().transform_vector3(back).z < -0.22, "{back:?}");
                }
                seen[usize::from(ride.passenger)] = true;
            }
            if seen == [true, true] {
                return;
            }
            play.shuffle_traffic(seed);
            run(&mut play, 0.5, |_| ());
        }
        panic!("RydeGo sightings [solo, shared]: {seen:?}");
    }

    #[test]
    fn everybody_on_a_scooter_sits_there_calmly() {
        let Some(mut play) = riders(true) else { return };
        let mut faults = Faults::default();
        let (mut moves, mut most, mut hands, mut feet) = (std::collections::HashMap::<u32, Moves>::new(), 0, (0.0_f32, 0), (0.0_f32, 0));
        let mut reach = std::collections::HashMap::<u32, f32>::new();
        let (mut time, mut closest, mut kerb, mut helmets) = (0.0, f32::MAX, (f32::MAX, f32::MIN), 0);
        while time < 30.0 {
            run(&mut play, 1.01 * STEP, |_| ());
            time += STEP;
            let traffic = play.traffic.as_ref().unwrap();
            let streets = play.streets.as_ref().unwrap();
            let (eye, share) = (play.view().eye, (play.behind / STEP).clamp(0.0, 1.0));
            let scooters: Vec<&Vehicle> = (traffic.vehicles.iter())
                .filter(|it| it.kind.class == Class::Scooter && it.place().distance(eye) < 200.0)
                .collect();
            most = most.max(scooters.len());
            helmets = helmets.max(streets.helmets().count());
            for it in &scooters {
                let Some(("sits", bones)) = streets.whereabouts(it.key) else {
                    faults.unless(false, || format!("{time:.2} s: nobody rides {} at {:.1}", it.key, it.place()));
                    continue;
                };
                let saddle = it.saddle(share).unwrap();
                for (side, grip) in saddle.grips.iter().enumerate() {
                    let wrist = bones[SHOULDER[side] + HAND].place;
                    let off = wrist.distance(saddle.now.transform_point3(*grip));
                    hands = if off > hands.0 { (off, it.key) } else { hands };
                    let own = reach.entry(it.key).or_insert(0.0_f32);
                    *own = own.max(off);
                    let foot = bones[THIGH[side] + FOOT].place.y - (it.place().y - it.kind.ride());
                    feet = if -foot > feet.0 { (-foot, it.key) } else { feet };
                }
                // Compared to how far the scooter itself goes.
                let own: Vec<Joint> = bones.iter().map(|bone| Joint { place: saddle.now.inverse().transform_point3(bone.place), ..*bone }).collect();
                moves.entry(it.key).or_default().on(time, own);
                if let Some(near) = play.around.land.roads.at_streets(it.flat(), it.place().y - it.kind.ride()) {
                    kerb = (kerb.0.min(-near.edge), kerb.1.max(-near.edge));
                }
            }
            for (index, one) in traffic.vehicles.iter().enumerate() {
                closest = traffic.vehicles[index + 1..].iter().map(|it| it.place().distance(one.place())).fold(closest, f32::min);
            }
        }
        let worst = moves.iter().max_by(|a, b| a.1.most.0.total_cmp(&b.1.most.0)).map(|it| (*it.0, it.1.most));
        println!("{most} scooters, {helmets} helmets, wrists {:.2} m from the grips, feet {:.2} m below the road, {worst:.3?} leaps, {closest:.1} m apart, {:.2} to {:.2} m from the kerb", hands.0, feet.0, kerb.0, kerb.1);
        println!("wrists: {reach:.2?}");
        faults.unless(most > 2, || format!("only {most} scooters"));
        faults.unless(helmets > most / 3, || format!("only {helmets} of {most} wear a helmet"));
        faults.unless(hands.0 < 0.13, || format!("a wrist of {} is {:.2} m from its grip", hands.1, hands.0));
        faults.unless(feet.0 <= 0.0, || format!("a foot of {} is {:.2} m below the road", feet.1, feet.0));
        faults.unless(worst.is_some_and(|it| it.1.0 < 0.06), || format!("{worst:.3?} leaps"));
        faults.unless(closest > 1.4, || format!("two of them were {closest:.1} m apart"));
        faults.unless(kerb.0 > 0.55, || format!("one is {:.2} m from the kerb", kerb.0));
    }

    /// Lets the closest scooter stop, as [`stop_one`] does, and puts the player on foot far from it.
    fn watch_one(play: &mut Play, speed: f32) -> u32 {
        let key = stop_one(play);
        let it = play.traffic.as_mut().unwrap().vehicles.iter_mut().find(|it| it.key == key).unwrap();
        it.speed = speed;
        let place = it.place();
        play.driving = None;
        play.person.put(place + vec3(9.0, 0.1, 9.0), 0.0);
        key
    }

    #[test]
    fn a_crash_throws_others_off_their_scooters() {
        std::thread::scope(|scope| {
            for (speed, aside) in [(9.0, 0.0), (12.0, 1.4), (14.0, std::f32::consts::PI)] {
                scope.spawn(move || knocks_off(speed, aside));
            }
        });
    }

    /// He drives his car into somebody on a scooter, at so many metres a second and from so many
    /// radians to the left of straight ahead of them.
    fn knocks_off(speed: f32, aside: f32) {
        let Some(mut play) = riders(false) else { return };
        let mut faults = Faults::default();
        let cars = makes();
        let own = cars.first().expect("a car");
        // His own car is one, whatever comes along the road.
        let ground = vec3(0.0, 0.0, -80.0);
        let mut car = Car::new(&mut play.around, own, ground, 0.0, [200; 3]);
        car.key = 9000;
        play.cars.push(car);
        play.driving = Some(play.cars.len() - 1);
        run(&mut play, 1.0, |_| ());
        let key = play.ram(speed, aside, "").expect("a scooter on the road");
        let (mut seen, mut moves, mut time, mut low) = (Vec::new(), Moves::default(), 0.0, f32::MAX);
        while time < 14.0 {
            run(&mut play, 1.01 * STEP, |_| ());
            time += STEP;
            let Some((what, bones)) = play.streets.as_ref().unwrap().whereabouts(key) else { continue };
            low = low.min(bones.iter().map(|it| it.place.y).fold(f32::MAX, f32::min));
            if seen.last() != Some(&what) {
                println!("{speed} m/s from {aside:.1}: {what} after {time:.2} s, at {:.1}", bones[0].place);
                seen.push(what);
            }
            moves.sees(time, what, bones);
            if what == "stands" {
                break;
            }
        }
        let scooter = play.cars.iter().find(|it| it.key == key).map_or(1.0, |it| (it.now.1 * Vec3::Y).y);
        let minded = play.streets.as_ref().unwrap().rams();
        println!("{speed} m/s from {aside:.1}: {seen:?}, bone {} leaps {:.2} m at {:.2} s, lowest {low:.2} m, the scooter's up {scooter:.2}, {minded} rammed", moves.most.1, moves.most.0, moves.most.2);
        faults.unless(seen.ends_with(&["falls", "stands"]) || seen.ends_with(&["falls"]), || format!("{speed} m/s from {aside:.1}: they {seen:?}"));
        faults.unless(scooter < 0.6, || format!("{speed} m/s from {aside:.1}: the scooter still stands, {scooter:.2}"));
        faults.unless(moves.most.0 < 0.55, || format!("{speed} m/s from {aside:.1}: bone {} leaps {:.2} m at {:.2} s", moves.most.1, moves.most.0, moves.most.2));
        faults.unless(low > -0.10, || format!("{speed} m/s from {aside:.1}: a bone is {low:.2} m below the road"));
        faults.unless(minded > 0, || format!("{speed} m/s from {aside:.1}: nobody knows who did it"));
    }

    #[test]
    fn riders_are_pushed_off_before_he_gets_on() {
        let Some(mut play) = riders(false) else { return };
        let mut faults = Faults::default();
        let key = stop_one(&mut play);
        assert!(play.steal(""), "nobody to take a scooter from");
        let (mut own, mut theirs) = (Moves::default(), Moves::default());
        let (mut apart, mut off, mut tips) = ((f32::MAX, 0.0), (0.0_f32, 0.0), 0.0_f32);
        let (mut seen, mut time, mut fell, mut rides, mut handle) = (Vec::new(), 0.0, None, None, 0.0_f32);
        while time < 12.0 && rides.is_none() {
            run(&mut play, 1.01 * STEP, |_| ());
            time += STEP;
            let Some(car) = play.cars.iter().find(|it| it.key == key) else { continue };
            tips = tips.max((car.now.1 * Vec3::X).y.abs());
            let shown = play.shown();
            let body = play.body.as_ref().unwrap();
            let own_bones = body.joints_of(&(shown.people[0].now, shown.people[0].bones.clone()));
            let shove = play.boarding.as_ref().and_then(|it| it.shoves(1.0));
            let Some((what, bones)) = play.streets.as_ref().unwrap().whereabouts(key) else {
                faults.unless(seen.is_empty(), || format!("nobody is there after {time:.2} s"));
                continue;
            };
            if seen.last() != Some(&what) {
                println!("{what} after {time:.2} s, their hips at {:.2}, his at {:.2}", bones[0].place, own_bones[0].place);
                seen.push(what);
            }
            if let Some(shove) = shove {
                let near = bones[0].place.distance(own_bones[0].place);
                apart = if what == "leaves" && near < apart.0 { (near, shove.time) } else { apart };
                let car = play.cars.iter().find(|it| it.key == key).unwrap();
                let into = Mat4::from_rotation_translation(car.now.1, car.now.0).inverse();
                let hands = ["LeftHand", "RightHand"].map(|it| into.transform_point3(own_bones[body.bone(it).unwrap()].place));
                if let Some(grips) = shove.grips.filter(|_| (0.36..0.78).contains(&shove.time)) {
                    let far = grips.iter().map(|grip| hands.iter().map(|it| it.distance(*grip)).fold(f32::MAX, f32::min)).fold(0.0, f32::max);
                    off = if far > off.0 { (far, shove.time) } else { off };
                }
                handle = hands.iter().map(|it| it.distance(vec3(shove.side * 0.3, car.kind.fork.y, car.kind.fork.z))).fold(f32::MAX, f32::min);
            }
            if what == "falls" && fell.is_none() {
                fell = Some(time);
            }
            theirs.sees(time, what, bones);
            own.elbows(time, body.elbow_inside(&own_bones));
            own.on(time, own_bones);
            if play.driving.is_some() {
                rides = Some(time);
            }
        }
        let (_, bones) = play.streets.as_ref().unwrap().whereabouts(key).expect("somebody has lost their scooter");
        let car = play.cars.iter().find(|it| it.key == key).unwrap();
        let lies = car.now.1.inverse() * (bones[0].place - car.now.0);
        println!(
            "pushed off at {fell:.2?}, rides after {rides:.2?} s; they leap {:.3} m (bone {} at {:.2} s), he {:.3} m (bone {} at {:.2} s); hips {:.2} m apart at {:.2} s, hands {:.2} m off at {:.2} s, {handle:.2} m from the handle in the end; it tips by {tips:.2}, they end at {lies:.2}",
            theirs.most.0, theirs.most.1, theirs.most.2, own.most.0, own.most.1, own.most.2, apart.0, apart.1, off.0, off.1
        );
        faults.unless(seen.starts_with(&["sits", "leaves", "falls"]), || format!("they {seen:?}"));
        faults.unless(rides.is_some(), || "he does not ride after 12 s".into());
        faults.unless(theirs.most.0 < 0.24, || format!("bone {} of the rider leaps {:.2} m at {:.2} s", theirs.most.1, theirs.most.0, theirs.most.2));
        faults.unless(own.most.0 < 0.19, || format!("his bone {} leaps {:.2} m at {:.2} s", own.most.1, own.most.0, own.most.2));
        println!("an elbow of his {:.2} m inside his chest at {:.2} s, and one of theirs {:.2} m at {:.2} s", own.elbow.0, own.elbow.1, theirs.elbow.0, theirs.elbow.1);
        faults.unless(own.elbow.0 < INSIDE, || format!("his elbow is {:.2} m inside his chest at {:.2} s", own.elbow.0, own.elbow.1));
        faults.unless(theirs.elbow.0 < INSIDE, || format!("their elbow is {:.2} m inside their chest at {:.2} s", theirs.elbow.0, theirs.elbow.1));
        faults.unless(apart.0 > 0.30, || format!("both are only {:.2} m apart at {:.2} s", apart.0, apart.1));
        faults.unless(off.0 < 0.30, || format!("a hand is {:.2} m off what it holds at {:.2} s", off.0, off.1));
        faults.unless(tips < 0.12, || format!("the scooter tips over by {tips:.2}"));
        faults.unless(lies.x.abs() > 0.6, || format!("they end at {lies:.2}"));
    }

    #[test]
    fn whoever_gives_up_on_a_scooter_gets_off() {
        let Some(mut play) = riders(false) else { return };
        let mut faults = Faults::default();
        let key = watch_one(&mut play, 0.0);
        let mut traffic = play.traffic.take().unwrap();
        let place = traffic.vehicles.iter().find(|it| it.key == key).unwrap().place();
        let car = traffic.give_away(&mut play.around, place).unwrap();
        assert_eq!(car.key, key);
        play.cars.push(car);
        traffic.shaken.last_mut().unwrap().mind = Mind::Gone;
        play.traffic = Some(traffic);
        let (mut moves, mut seen, mut time, mut stood, mut low) = (Moves::default(), Vec::new(), 0.0, 0.0, f32::MAX);
        while time < 9.0 && stood < 1.5 {
            run(&mut play, 1.01 * STEP, |_| ());
            time += STEP;
            let Some((what, bones)) = play.streets.as_ref().unwrap().whereabouts(key) else { continue };
            if seen.last() != Some(&what) {
                println!("{what} after {time:.2} s, hips at {:.2}", bones[0].place);
                seen.push(what);
            }
            stood += if what == "stands" { STEP } else { 0.0 };
            low = low.min(bones.iter().map(|it| it.place.y).fold(f32::MAX, f32::min));
            moves.sees(time, what, bones);
        }
        let up = play.cars.iter().find(|it| it.key == key).map_or(0.0, |it| (it.now.1 * Vec3::Y).y);
        println!("{seen:?}; they leap {:.3} m (bone {} at {:.2} s), lowest {low:.2} m, the scooter's up {up:.2}", moves.most.0, moves.most.1, moves.most.2);
        faults.unless(seen == ["sits", "leaves", "stands"], || format!("they {seen:?}"));
        println!("an elbow {:.2} m inside their chest at {:.2} s", moves.elbow.0, moves.elbow.1);
        faults.unless(moves.elbow.0 < INSIDE, || format!("their elbow is {:.2} m inside their chest at {:.2} s", moves.elbow.0, moves.elbow.1));
        faults.unless(moves.most.0 < 0.12, || format!("bone {} leaps {:.2} m at {:.2} s", moves.most.1, moves.most.0, moves.most.2));
        faults.unless(low > 0.0, || format!("a bone is {low:.2} m below the road"));
        faults.unless(up > 0.97, || format!("the scooter falls over: {up:.2}"));
    }

    #[test]
    fn whoever_keeps_their_car_drives_on() {
        let all = makes();
        let Some(make) = all.last() else { return };
        let Some(mut play) = lively(make) else { return };
        let key = stop_one(&mut play);
        assert!(play.steal(""));
        run(&mut play, 1.2, |_| ());
        let calm = |play: &Play| play.traffic.as_ref().unwrap().vehicles.iter().any(|it| it.key == key);
        assert!(!calm(&play), "it does not wait for him");
        // He changes his mind.
        play.boarding = None;
        play.person.put(play.person.feet + Vec3::Y * 0.1 + vec3(0.0, 0.0, 9.0), 0.0);
        run(&mut play, 2.0, |_| ());
        assert!(calm(&play), "it does not drive on");
    }

    /// Whoever turns round does that on the road, in a bend that their wheels can follow, and is on the other side then.
    #[test]
    fn whoever_turns_round_stays_on_the_road() {
        let mut play = block(Vec::new(), Vec::new());
        run(&mut play, 6.0, |_| ());
        let (land, traffic) = (play.around.land.clone(), play.traffic.as_ref().unwrap());
        let map = Map { roads: &land.roads, junctions: &traffic.junctions };
        let (mut faults, mut turns) = (Faults::default(), 0);
        for it in &traffic.vehicles {
            let (mut path, needs) = (it.path.clone(), it.needs());
            let start = path.at(it.at);
            if !path.turn_back(&map, it.at, needs) {
                continue;
            }
            turns += 1;
            let spots: Vec<_> = path.between(it.at, it.at + 80.0).copied().collect();
            let (mut leaps, mut tightest) = (0.0_f32, f32::MAX);
            for three in spots.windows(3).skip(1) {
                let (a, b) = (three[1].place - three[0].place, three[2].place - three[1].place);
                leaps = leaps.max(a.length());
                tightest = tightest.min(0.5 * (a.length() + b.length()) / a.angle_to(b).abs().max(1e-4));
            }
            let over = spots.iter().filter_map(|it| land.roads.at(it.place)).map(|it| it.edge).fold(f32::MIN, f32::max);
            let last = spots.last().unwrap();
            println!("{:.1} m from the start: bends of {tightest:.2} m of {:.2} m, {over:.2} m over the edge, ends {:.1} m aside", it.at, needs.0, last.aside);
            faults.unless(leaps < 1.0 && tightest > 0.93 * needs.0, || format!("{leaps:.2} m apart, and a bend of {tightest:.2} m"));
            faults.unless(over < 0.0 - needs.1 + 0.7, || format!("{over:.2} m over the edge"));
            faults.unless(last.ahead.dot(start.ahead) < -0.99 && start.aside < 0.0 && last.aside < 0.0, || format!("{start:?} becomes {last:?}"));
        }
        faults.unless(turns > 2, || format!("only {turns} could turn round"));
    }

    /// Whoever hears shots gets away from there, on along the road or back, and much faster than otherwise.
    #[test]
    fn whoever_hears_shots_drives_for_their_life() {
        let mut play = block(Vec::new(), Vec::new());
        run(&mut play, 6.0, |_| ());
        let mut faults = Faults::default();
        let (mut all, mut away, mut turned, mut left, mut speeds) = (0, 0, 0, 0, Vec::new());
        for round in 0..8 {
            // At the kerb, in the middle of one of the streets.
            let at = Vec2::from_angle(0.25 * TAU * round as f32) * 104.0;
            let near: Vec<(u32, Vec2, Vec2)> = (play.traffic.as_ref().unwrap().vehicles.iter())
                .filter(|it| it.flat().distance(at) < 45.0)
                .map(|it| (it.key, it.flat(), it.ahead()))
                .collect();
            let scared = play.traffic.as_mut().unwrap().frighten(at, SHOTS);
            faults.unless(near.iter().all(|it| scared.contains(&it.0)), || "somebody close by does not hear it".into());
            let mut most = std::collections::HashMap::<u32, f32>::new();
            run(&mut play, 8.0, |play| {
                for it in &play.traffic.as_ref().unwrap().vehicles {
                    let own = most.entry(it.key).or_default();
                    *own = own.max(it.speed);
                }
            });
            for (key, was, faced) in near {
                all += 1;
                let Some((place, turn, _)) = play.find(key) else { continue };
                let (now, faces) = (vec2(place.x, place.z), turn * Vec3::Z);
                let over = play.cars.iter().any(|it| it.key == key);
                let fastest = most.get(&key).copied().unwrap_or(0.0);
                println!("round {round}: from {:.0} m to {:.0} m, {fastest:.1} m/s, left there: {over}", was.distance(at), now.distance(at));
                left += u32::from(over);
                away += u32::from(!over && now.distance(at) > was.distance(at).max(26.0));
                turned += u32::from(!over && vec2(faces.x, faces.z).dot(faced) < -0.8);
                if !over {
                    speeds.push(fastest);
                }
            }
            // Until all have calmed down and others have come.
            for it in &mut play.traffic.as_mut().unwrap().vehicles {
                (it.fright, it.path.shuns) = (None, None);
            }
            run(&mut play, 5.0, |_| ());
        }
        speeds.sort_by(f32::total_cmp);
        println!("{all} were close: {away} got away, {turned} of them the other way, {left} left what they drove; {speeds:.1?} m/s");
        faults.unless(all > 8, || format!("only {all} came by"));
        faults.unless(away + left >= all - all / 8, || format!("only {away} of {all} got away, and {left} on foot"));
        faults.unless(away > 2 * left, || format!("{left} of {all} left what they drove"));
        faults.unless(turned > 0, || "nobody turned round".into());
        faults.unless(speeds.get(speeds.len() / 2).is_some_and(|it| *it > 12.0), || format!("they are no faster than otherwise: {speeds:.1?}"));
    }

    /// Whoever can neither get on nor back leaves the car there and runs.
    #[test]
    fn whoever_cannot_get_away_in_the_car_runs() {
        let all = makes();
        let Some(make) = all.iter().find(|it| it.kind.name.ends_with("Hibari")).or(all.last()) else { return };
        let Some(mut play) = lively(make) else { return };
        let key = stop_one(&mut play);
        let it = play.traffic.as_ref().unwrap().vehicles.iter().find(|it| it.key == key).unwrap();
        let (place, turn, long, middle) = (it.place(), it.going().turn, it.kind.body.z, -it.path.at(it.at).aside);
        let there = |right: f32, ahead: f32| (place + turn * vec3(-right, 0.0, ahead)).with_y(0.0);
        play.driving = None;
        play.person.put(there(-6.0, 0.0), 0.0);
        // Cars stand right across the road, before it and behind it.
        let across = crate::math::heading_of(turn * Vec3::Z) + 0.25 * TAU;
        for (side, far) in [(-1.0, 8.0), (1.0, 8.0), (-1.0, -8.0), (1.0, -8.0)] {
            play.put(0, there(middle + side * (long + 0.08), far), across, [200; 3]);
        }
        let danger = there(-3.0, 20.0);
        let it = play.traffic.as_mut().unwrap().vehicles.iter_mut().find(|it| it.key == key).unwrap();
        it.takes_fright(vec2(danger.x, danger.z), 18.0);
        let (mut seen, mut far, mut after) = (Vec::new(), 0.0_f32, None);
        let mut time = 0.0;
        run(&mut play, 16.0, |play| {
            time += STEP;
            let Some((what, bones)) = play.streets.as_ref().unwrap().whereabouts(key) else { return };
            if seen.last() != Some(&what) {
                seen.push(what);
            }
            if what == "stands" {
                after = after.or(Some(time));
                far = far.max(bones[0].place.distance(place));
            }
        });
        println!("they {seen:?}, are out after {after:.1?} s, and {far:.1} m away in the end");
        assert!(after.is_some_and(|it| it < 10.0) && far > 8.0, "they {seen:?} and come {far} m far, out after {after:?} s");
    }

    /// What he has taken from somebody waits for him, also while he does not see it.
    #[test]
    fn a_stolen_car_stays_where_he_leaves_it() {
        let all = makes();
        let Some(make) = all.last() else { return };
        let Some(mut play) = lively(make) else { return };
        let key = stop_one(&mut play);
        assert!(play.steal(""));
        let mut waits = 0;
        while play.driving.is_none() && waits < 12 {
            run(&mut play, 1.0, |_| ());
            waits += 1;
        }
        let car = play.driving.map(|it| (play.cars[it].key, play.cars[it].now.0));
        assert_eq!(car.map(|it| it.0), Some(key), "he does not get in");
        play.driving = None;
        play.boarding = None;
        play.person.put(car.unwrap().1 + vec3(1.6 * NEAR, 0.1, 0.0), 0.25 * TAU);
        play.face(0.25 * TAU);
        run(&mut play, 2.0, |_| ());
        assert!(play.cars.iter().any(|it| it.key == key), "it is gone while he looks the other way");
    }

    /// Whoever drives a car waits as long as he stands on its bonnet, and goes on without him.
    #[test]
    fn nobody_drives_on_with_him_on_the_bonnet() {
        let all = makes();
        let Some(make) = all.iter().find(|it| it.kind.name.ends_with("Hibari")).or(all.last()) else { return };
        let Some(mut play) = lively(make) else { return };
        let key = stop_one(&mut play);
        let car = play.traffic.as_ref().unwrap().vehicles.iter().find(|it| it.key == key).unwrap();
        let (from, turn, half) = (car.place(), car.going().turn, car.kind.body);
        let feet = from + turn * vec3(-half.x - 0.5, -car.kind.ride(), 0.62 * half.z);
        let heading = crate::math::heading_of(turn * Vec3::X);
        play.driving = None;
        play.person.put(feet, heading);
        play.follow.aim.x = heading;
        for step in 0..480 {
            play.time += STEP;
            play.update(STEP, &Controls { jump: step == 0, ..Controls::default() });
            if step > 120 {
                assert_eq!(play.is_on(), Some(key), "after {step} steps he is at {:.1}", play.person.feet);
                assert!(play.person.feet.y > feet.y + 0.5);
            }
        }
        let car = play.cars.iter().find(|it| it.key == key).unwrap();
        let waited = car.now.0.distance(from);
        play.person.put(feet + turn * vec3(-6.0, 0.1, 0.0), heading);
        run(&mut play, 8.0, |_| ());
        let calm = play.traffic.as_ref().unwrap().vehicles.iter().find(|it| it.key == key).map(|it| it.place());
        let gone = calm.or_else(|| play.cars.iter().find(|it| it.key == key).map(|it| it.now.0)).map_or(f32::MAX, |it| it.distance(from));
        println!("it moved {waited:.2} m while he was on it, and is {gone:.1} m on 8 s later");
        assert!(waited < 0.5, "it drives {waited} m with him on it");
        assert!(gone > 8.0, "it does not go on without him: {gone} m");
    }
}
