//! On top of cars and boats. For the physics a boat is filled up to its rim and a car is a few
//! boxes, so nobody stands on that. The steps of somebody up there are worked out on the
//! [`Relief`](crate::kinds::Relief) of what they stand on, and after each step of the physics it
//! takes them along as far as it has gone itself.

use glam::{Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::prelude::*;
use studio_assets::cars::Class;

use crate::body::Carried;
use crate::car::Car;
use crate::crash::Motion;
use crate::door::Boarding;
use crate::kinds::{SLIM, WIDE};
use crate::land::Surroundings;
use crate::math::{heading_of, smoothing, to_physics, turn_between};
use crate::person::Footing;
use crate::{Controls, Play, STEP};

/// Something else has taken them elsewhere if they are this far from where the last step ended, in
/// metres.
const MOVED: f32 = 0.6;
/// Whoever comes down this close to it, in metres above and below, stands on it.
const LANDS: (f32, f32) = (0.12, 0.30);
/// On a car that goes faster than this, in metres a second, and changes that by more than so much
/// in a second, nobody stays on their feet.
const ROUGH: (f32, f32) = (5.0, 6.5);
/// So far from the helm there is a place to stand, at most, and so far around his feet it has to be
/// free, and level, in metres.
const NEAR: f32 = 1.5;
const STANDS: (f32, f32) = (0.17, 0.13);
/// Off a boat he walks onto ground that is at most so far below his soles, and so far above them.
const STEPS: (f32, f32) = (0.7, 0.36);

/// What he stands on, if that is a car or a boat.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Deck {
    pub key: u32,
    /// Where his soles were after the last step, in the world.
    at: Vec3,
    /// How fast it goes, and how much that changes in a second, evened out.
    speed: Vec3,
    shakes: f32,
}

/// Where a place of the world is on something, in its own frame.
fn own(car: &Car, at: Vec3) -> Vec3 {
    car.now.1.inverse() * (at - car.now.0)
}

/// How high the top of it is there, in the world, below or above a place.
pub(crate) fn top(car: &Car, at: Vec3) -> Option<f32> {
    let own = own(car, at);
    let high = car.relief.holds(vec2(own.x, own.z))?;
    Some((car.now.0 + car.now.1 * own.with_y(high)).y)
}

/// What is left of a way over it, in metres, for soles of somebody so wide at a place that get over so
/// much. Nobody walks over the side of a boat, unless there is ground next to it. Whoever jumps gets
/// over it.
fn free_way(around: &Surroundings, car: &Car, (at, wide): (Vec3, f32), way: Vec2, most: f32, stands: bool) -> Vec2 {
    let (place, turn) = car.now;
    let from = own(car, at);
    let turned = turn.inverse() * vec3(way.x, 0.0, way.y);
    let beyond = |it: Vec2| {
        let above = place + turn * vec3(it.x, from.y, it.y) + Vec3::Y * STEPS.1;
        let ray = Ray::new(to_physics(above), Vector::new(0.0, -1.0, 0.0));
        around.world.cast_ray(&ray, STEPS.0 + STEPS.1, true, QueryFilter::only_fixed().exclude_sensors()).is_some()
    };
    let stays = stands && car.kind.class == Class::Boat;
    let free = car.relief.free_way((from, wide), vec2(turned.x, turned.z), most, stays, beyond);
    let back = turn * vec3(free.x, 0.0, free.y);
    vec2(back.x, back.z)
}

impl Play {
    /// The car or boat that he stands on.
    pub(crate) fn stands_on(&self) -> Option<&Car> {
        let deck = self.deck.as_ref()?;
        self.cars.iter().find(|it| it.key == deck.key)
    }

    /// He stands on it from now on, where his feet are.
    pub(crate) fn steps_onto(&mut self, key: u32) {
        let Some(car) = self.cars.iter().find(|it| it.key == key) else { return };
        let speed = Motion::of(&self.around, car.body).at(self.person.feet);
        self.deck = Some(Deck { key, at: self.person.feet, speed, shakes: 0.0 });
        self.person.dry = true;
    }

    /// He is on his own again, and goes on as fast as that went.
    pub(crate) fn steps_off(&mut self) {
        let Some(deck) = self.deck.take() else { return };
        self.person.dry = false;
        self.person.velocity += deck.speed.with_y(deck.speed.y.max(0.0));
    }

    /// Whatever has moved him elsewhere since the last step has taken him down as well.
    fn is_still_there(&mut self) -> bool {
        let there = self.deck.is_some_and(|it| it.at.distance(self.person.feet) < MOVED) && self.stands_on().is_some();
        if !there {
            self.deck = None;
            self.person.dry = false;
        }
        there
    }

    /// One step of somebody up there. Returns the same as [`Play::walk`].
    pub(crate) fn walk_on_deck(&mut self, controls: &Controls, jump: bool) -> Option<(f32, Vec3, bool)> {
        if !self.is_still_there() {
            return None;
        }
        let deck = self.deck?;
        let index = self.cars.iter().position(|it| it.key == deck.key)?;
        let told = self.story.as_mut().and_then(|it| it.wish(self.person.feet));
        let asked = self.approach_car().or(told).unwrap_or_else(|| self.wish(controls));
        let mut body = self.body.take()?;
        let car = &self.cars[index];
        self.person.stands_in(self.around.world.bodies.get(car.body).map_or(&[][..], |it| it.colliders()));
        let (falls, stood) = (self.person.velocity, self.person.grounded);
        let around = &self.around;
        let most = self.person.gets_over();
        // His legs know what is in his way before he touches it.
        let feet = self.person.feet;
        // On his way to the helm he squeezes past whatever stands there.
        let wide = if self.boarding.is_some() { SLIM } else { WIDE };
        let clear = |way: Vec2| {
            let far = 0.14 * way.normalize_or_zero();
            let left = free_way(around, car, (feet, wide), far, most, stood);
            if left == far { way } else { left.normalize_or_zero() * way.length() * (left.length() / far.length().max(1e-3)) }
        };
        let free = clear(self.person.free_way(&self.around, asked));
        body.boxing = Default::default();
        let mut step = body.step(&self.person, (asked, free), jump, 1.0);
        step.turn += self.fishing.turns(&self.person).unwrap_or_else(|| self.talk.turns(&self.person, step.way));
        let footing = Footing { high: &|at| top(car, at), free: &|at, way, most| free_way(around, car, (at, wide), way, most, stood && !step.leaps) };
        let holds = self.person.go_aboard(&self.around, step, &footing, STEP);
        // What is too high to step onto is a wall for his feet as well.
        let most = self.person.feet.y + most;
        body.settle(&self.person, |at| top(car, at).filter(|it| *it < most));
        let steps = body.landed != [false; 2];
        let before = match body.landed {
            [true, _] => 1.5 * std::f32::consts::PI,
            [_, true] => 0.5 * std::f32::consts::PI,
            _ => std::f32::consts::PI,
        };
        self.person.stride = before + if steps { 0.1 } else { 0.0 };
        self.body = Some(body);
        if holds {
            self.deck = Some(Deck { at: self.person.feet, ..deck });
        } else {
            self.steps_off();
        }
        Some((before - if steps { 0.1 } else { 0.0 }, falls, stood))
    }

    /// After a step of the physics: what he stands on has moved, and takes him along.
    pub(crate) fn goes_along(&mut self) {
        let Some(deck) = self.deck else { return };
        let Some(car) = self.cars.iter().find(|it| it.key == deck.key) else { return };
        let ((from, was), (to, is)) = (car.before, car.now);
        let heading = |turn: Quat| heading_of(turn * Vec3::Z);
        let feet = self.person.feet;
        let there = to + is * (was.inverse() * (feet - from));
        let turned = turn_between(heading(was), heading(is));
        let by = Carried { from: feet, to: there, turned: -turned };
        self.person.goes_with(&by);
        if let Some(body) = &mut self.body {
            body.goes_with(&by);
        }
        let speed = (there - feet) / STEP;
        let shakes = ((speed - deck.speed) / STEP).with_y(0.0).length().min(60.0);
        let shakes = deck.shakes + (shakes - deck.shakes) * smoothing(STEP, 0.12);
        self.deck = Some(Deck { at: there, speed, shakes, ..deck });
        // Whoever stands on a roof is thrown off by a bend or by the brakes. On a boat he holds on.
        let rough = car.kind.class != Class::Boat && speed.length() > ROUGH.0 && shakes > ROUGH.1;
        if rough && self.boarding.is_none() {
            self.steps_off();
            self.hurl(None, (deck.speed + Vec3::Y * 0.6, deck.speed.normalize().cross(Vec3::NEG_Y) * 1.2));
        }
    }

    /// Whoever comes down on a car or a boat stands on it, and not on the blunt shapes that these
    /// are for the physics.
    pub(crate) fn finds_a_deck(&mut self) {
        let (feet, before) = (self.person.feet, self.person.before.0);
        if self.deck.is_some() || self.body.is_none() || self.person.swims || self.person.velocity.y > 0.0 {
            return;
        }
        let there = |car: &&Car| car.kind.class != Class::Scooter && car.now.0.distance(feet) < 1.5 + car.kind.body.length();
        let found = self.cars.iter().filter(there).find(|car| {
            let Some(high) = top(car, feet) else { return false };
            if self.person.grounded {
                // On one of its shapes, which is a little higher or lower.
                (-LANDS.0..2.0 * LANDS.1).contains(&(feet.y - high)) && self.rests_on(car.body)
            } else {
                feet.y < high + 0.01 && before.y > high - LANDS.0
            }
        });
        if let Some(key) = found.map(|it| it.key) {
            self.steps_onto(key);
            // His own speed is what is left above that of what he stands on now.
            if let Some(deck) = self.deck {
                self.person.velocity -= deck.speed.with_y(0.0);
            }
        }
    }

    /// Whether that body is what is right below his feet.
    fn rests_on(&self, body: RigidBodyHandle) -> bool {
        let ray = Ray::new(to_physics(self.person.feet + Vec3::Y * 0.3), Vector::new(0.0, -1.0, 0.0));
        let hit = self.around.world.cast_ray(&ray, 0.5, true, QueryFilter::default().exclude_sensors());
        hit.and_then(|(it, _)| self.around.world.colliders.get(it)).and_then(|it| it.parent()) == Some(body)
    }

    /// The place on the deck of a boat that is closest to its helm, in its own frame.
    pub(crate) fn beside_the_helm(&self, car: &Car) -> Option<Vec3> {
        let [hips, feet] = car.kind.seat;
        if car.kind.class != Class::Boat || (car.now.1 * Vec3::Y).y < 0.7 {
            return None;
        }
        let steps = (NEAR / 0.06) as i32;
        let around = (-steps..=steps).flat_map(|x| (-steps..=steps).map(move |z| 0.06 * vec2(x as f32, z as f32)));
        let from = vec2(feet.x, feet.z);
        let fits = |away: Vec2| {
            let at = from + away;
            let (low, high) = car.relief.floor(at, STANDS.0)?;
            // On the floor, and not on a bench.
            let good = high - low < STANDS.1 && (low - feet.y).abs() < 0.25;
            // Not on the far side of where he sits, if he can help it.
            let far = away.length() + 0.4 * (at - vec2(hips.x, hips.z)).length();
            good.then(|| (far, vec3(at.x, car.relief.even(at).unwrap_or(low), at.y)))
        };
        around.filter_map(fits).min_by(|a, b| a.0.total_cmp(&b.0)).map(|it| it.1)
    }

    /// He lets the helm go and stands on the deck, however fast the boat is, or takes it from there.
    pub(crate) fn at_the_helm(&self, car: &Car, takes: bool) -> Option<Boarding> {
        self.body.as_ref()?;
        Some(Boarding::on_deck(car, takes, self.beside_the_helm(car)?))
    }

    /// How fast that goes what he stands on.
    pub(crate) fn deck_speed(&self) -> Vec3 {
        self.deck.map_or(Vec3::ZERO, |it| it.speed)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::{Arc, Mutex};

    use glam::Mat4;
    use studio_core::{HeightField, Network, Swell, Wave};
    use studio_town::Settled;

    use super::*;
    use crate::car::tests::{Faults, all};
    use crate::{Land, Make, Start};

    /// Somebody of the library in a boat on the open sea, 6 m deep, with the bow to the north.
    pub(crate) fn at_sea(make: Make, swell: Swell) -> Option<Play> {
        let people = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")).ok()?;
        let land = Land {
            heights: Arc::new(HeightField::level(1024.0, 513)),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: Some(6.0),
            pools: Vec::new(),
            swell,
        };
        let mut play = Play::new(land, Start::Riding { eye: vec3(60.0, 7.7, 300.0), forward: Vec3::NEG_Z });
        play.bring(vec![make]);
        assert!(play.embody(0, people.into_iter().next()?.rig));
        for _ in 0..5000 {
            play.update(STEP, &Controls::default());
            if !play.status().loading {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(play.status().driving);
        (0..120).for_each(|_| play.update(STEP, &Controls::default()));
        Some(play)
    }

    /// Something like the real waves of the sea: 0.4 m up and down.
    pub(crate) fn waves() -> Swell {
        let wave = |long: f32, way: f32, height: f32| {
            let turns = Vec2::from_angle(way) * std::f32::consts::TAU / long;
            Wave { turns, speed: (9.81 * turns.length()).sqrt(), height: vec2(height, 0.3 * height), depths: [0.4, 9.0] }
        };
        Swell { waves: vec![wave(23.0, 1.5, 0.20), wave(11.0, 1.1, 0.10), wave(5.0, 2.0, 0.05)], coasts: false }
    }

    /// Where his hips are as he is drawn, in the frame of what is drawn there.
    fn hips(play: &mut Play) -> Vec3 {
        let shown = play.shown();
        assert_eq!(shown.people.len(), 1);
        let one = &shown.people[0];
        assert!(one.bones.iter().flatten().all(|it| it.is_finite()));
        let [real, dual] = one.bones[0];
        let shift = 2.0 * (real.w * dual.truncate() - dual.w * real.truncate() + real.truncate().cross(dual.truncate()));
        let at = one.now.transform_point3(Quat::from_vec4(real) * Vec3::Y * 0.94 + shift);
        let boat: Mat4 = shown.cars[0].now;
        boat.inverse().transform_point3(at)
    }

    #[test]
    fn whoever_leaves_the_helm_stands_on_the_boat() {
        let faults = Mutex::new(Faults::default());
        std::thread::scope(|scope| {
            for make in all(&[Class::Boat]) {
                for seconds in [0.0, 6.0] {
                    let (make, faults) = (make.clone(), &faults);
                    scope.spawn(move || leaves_the_helm(make, seconds, faults));
                }
            }
        });
    }

    fn leaves_the_helm(make: Make, seconds: f32, faults: &Mutex<Faults>) {
        let name = make.kind.name;
        let Some(mut play) = at_sea(make, Swell::default()) else { return };
        let ahead = Controls { go: vec2(0.0, 1.0), ..Controls::default() };
        (0..(60.0 * seconds) as usize).for_each(|_| play.update(STEP, &ahead));
        let went = play.cars[0].speed;
        let unless = |good: bool, what: String| faults.lock().unwrap().unless(good, || format!("{name} at {went:.1} m/s: {what}"));
        let (mut leap, mut camera, mut stands) = (0.0_f32, 0.0_f32, None);
        let mut last = hips(&mut play);
        let eye = |play: &Play| play.view().eye - play.cars[0].shown(play.behind / STEP).0;
        let mut seen = eye(&play);
        let from = play.cars[0].now.0;
        for step in 0..1200 {
            play.update(STEP, &Controls { enter: step == 0, ..Controls::default() });
            let now = hips(&mut play);
            leap = leap.max(now.distance(last));
            camera = camera.max(eye(&play).distance(seen));
            (last, seen) = (now, eye(&play));
            if stands.is_none() && play.driving.is_none() {
                stands = Some((step + 1) as f32 * STEP);
            }
        }
        let car = &play.cars[0];
        let place = own(car, play.person.feet);
        let high = top(car, play.person.feet).map(|it| play.person.feet.y - it);
        println!(
            "{name} at {went:.1} m/s: stands after {:.2} s at {place:.2} ({high:.2?} above the deck), hips at {last:.2}, leaps {leap:.3} m, camera {camera:.3} m, it goes {:.1} m/s after {:.0} m",
            stands.unwrap_or(f32::NAN), car.speed, car.now.0.distance(from)
        );
        unless(stands.is_some_and(|it| it < 1.8), format!("he stands after {stands:?}"));
        unless(play.stands_on().is_some() && high.is_some_and(|it| it.abs() < 0.05), format!("he is at {place}, {high:?} above the deck"));
        unless(leap < 0.06, format!("he leaps by {leap} m"));
        unless(camera < 0.35, format!("the camera leaps by {camera} m"));
        unless(car.speed.abs() < 0.8, format!("it still goes at {} m/s", car.speed));
        unless(!play.person.swims, "he swims".into());
        // Back to the helm.
        (0..240).for_each(|step| play.update(STEP, &Controls { enter: step == 0, ..Controls::default() }));
        unless(play.driving.is_some() && play.deck.is_none(), "he does not get back to the helm".into());
    }

    #[test]
    fn nobody_falls_off_a_boat_who_walks_around_on_it() {
        let faults = Mutex::new(Faults::default());
        std::thread::scope(|scope| {
            for make in all(&[Class::Boat]) {
                let faults = &faults;
                scope.spawn(move || {
                    let name = make.kind.name;
                    let Some(mut play) = at_sea(make, Swell::default()) else { return };
                    (0..90).for_each(|step| play.update(STEP, &Controls { enter: step == 0, ..Controls::default() }));
                    let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
                    for step in 0..1500 {
                        let way = Vec2::from_angle((step / 150) as f32 * 2.4);
                        play.update(STEP, &Controls { go: way, ..Controls::default() });
                        let at = own(&play.cars[0], play.person.feet);
                        (low, high) = (low.min(at), high.max(at));
                        hips(&mut play);
                    }
                    println!("{name}: he gets from {low:.2} to {high:.2}");
                    let mut faults = faults.lock().unwrap();
                    faults.unless(play.stands_on().is_some(), || format!("{name}: he is not on it any more, but at {:.1}", own(&play.cars[0], play.person.feet)));
                    faults.unless((high - low).with_y(0.0).length() > 0.8, || format!("{name}: he only gets from {low} to {high}"));
                    drop(faults);
                });
            }
        });
    }
    /// He goes out in waves, lets the helm go, jumps into the sea, swims back and gets on again with
    /// Space, and drives on.
    #[test]
    fn he_jumps_into_the_sea_and_gets_back_on() {
        let faults = Mutex::new(Faults::default());
        std::thread::scope(|scope| {
            for make in all(&[Class::Boat]) {
                for side in [1.0_f32, -1.0] {
                    let (make, faults) = (make.clone(), &faults);
                    scope.spawn(move || overboard(make, side, faults));
                }
            }
        });
    }

    fn overboard(make: Make, side: f32, faults: &Mutex<Faults>) {
        let name = make.kind.name;
        let Some(mut play) = at_sea(make, waves()) else { return };
        let goes = |jump: bool| Controls { go: vec2(0.0, 1.0), jump, space: jump, ..Controls::default() };
        (0..180).for_each(|_| play.update(STEP, &goes(false)));
        (0..240).for_each(|step| play.update(STEP, &Controls { enter: step == 0, ..Controls::default() }));
        let unless = |good: bool, what: String| faults.lock().unwrap().unless(good, || format!("{name}, over its side at {side}: {what}"));
        unless(play.stands_on().is_some(), "he does not stand on it".into());
        // Space again and again, as somebody does who holds the way ahead.
        let tries = |play: &mut Play, looks: &dyn Fn(&Car) -> Vec3, until: &dyn Fn(&Play) -> bool| {
            let mut took = 0;
            while took < 1800 && !until(play) {
                play.follow.aim.x = heading_of(looks(&play.cars[0]) - play.person.feet);
                play.update(STEP, &goes(took % 45 == 20));
                took += 1;
            }
            took as f32 * STEP
        };
        let off = tries(&mut play, &|car| car.now.0 + car.now.1 * vec3(30.0 * side, 0.0, 0.0), &|play| play.person.swims && play.deck.is_none());
        unless(play.person.swims, format!("he does not get into the water: he is at {:.1}", own(&play.cars[0], play.person.feet)));
        (0..60).for_each(|_| play.update(STEP, &goes(false)));
        let far = own(&play.cars[0], play.person.feet);
        let back = tries(&mut play, &|car| car.now.0, &|play| play.stands_on().is_some());
        unless(play.stands_on().is_some() && !play.person.swims, format!("he does not get back on: he is at {:.1}", own(&play.cars[0], play.person.feet)));
        (0..60).for_each(|_| play.update(STEP, &Controls::default()));
        let place = own(&play.cars[0], play.person.feet);
        let mut helm = 0;
        while helm < 900 && play.driving.is_none() {
            play.update(STEP, &Controls { enter: helm == 0, ..Controls::default() });
            helm += 1;
        }
        let helm = helm as f32 * STEP;
        println!("{name}, over its side at {side}: in the water after {off:.1} s, {far:.1} away, on it again after {back:.1} s at {place:.1}, at the helm {helm:.1} s later");
        unless(play.driving.is_some() && helm < 6.0, format!("he is at the helm after {helm} s"));
        unless(back < 10.0, format!("he needs {back} s to get back on"));
    }
    /// From wherever he stands on a boat F brings him to the helm: around the console, and over a bench.
    #[test]
    fn he_gets_to_the_helm_from_everywhere_on_deck() {
        let faults = Mutex::new(Faults::default());
        std::thread::scope(|scope| {
            for make in all(&[Class::Boat]) {
                for part in 0..3 {
                    let (make, faults) = (make.clone(), &faults);
                    scope.spawn(move || to_the_helm(make, part, faults));
                }
            }
        });
    }

    fn to_the_helm(make: Make, part: usize, faults: &Mutex<Faults>) {
        let name = make.kind.name;
        let Some(mut play) = at_sea(make, Swell::default()) else { return };
        (0..120).for_each(|step| play.update(STEP, &Controls { enter: step == 0, ..Controls::default() }));
        let (low, high) = play.cars[0].relief.reach();
        let steps = ((high - low) / 0.3).ceil();
        let spots = (0..steps.x as i32).flat_map(|x| (0..steps.y as i32).map(move |z| low + 0.3 * (vec2(x as f32, z as f32) + 0.5)));
        let free: Vec<Vec2> = spots.filter(|it| play.cars[0].relief.floor(*it, 0.2).is_some_and(|(low, high)| high - low < 0.2)).collect();
        let (mut longest, mut rough, mut count) = ((0.0_f32, Vec2::ZERO), (0.0_f32, Vec2::ZERO), 0);
        for spot in free.iter().skip(part).step_by(3) {
            let key = play.cars[0].key;
            (play.driving, play.boarding, play.climb) = (None, None, None);
            let car = &play.cars[0];
            let feet = car.now.0 + car.now.1 * vec3(spot.x, car.relief.at(*spot).unwrap(), spot.y);
            play.person.put(feet, 0.0);
            play.person.grounded = true;
            play.steps_onto(key);
            (0..30).for_each(|_| play.update(STEP, &Controls::default()));
            if play.stands_on().is_none() {
                continue;
            }
            count += 1;
            let mut last = hips(&mut play);
            let mut took = 0;
            while took < 900 && play.driving.is_none() {
                play.update(STEP, &Controls { enter: took == 0, ..Controls::default() });
                let now = hips(&mut play);
                // Down from a roof he falls faster than that.
                if play.person.velocity.y > -3.0 && now.distance(last) > rough.0 {
                    rough = (now.distance(last), *spot);
                }
                last = now;
                took += 1;
            }
            let took = took as f32 * STEP;
            if took > longest.0 {
                longest = (took, *spot);
            }
            faults.lock().unwrap().unless(play.driving.is_some() && took < 9.0, || format!("{name}: from {spot} he is at the helm after {took:.1} s"));
        }
        println!("{name}: from {count} places on deck to the helm, at most {:.1} s from {:.1}, his hips go {:.3} m in a frame at most from {:.1}", longest.0, longest.1, rough.0, rough.1);
        // Up the windscreen of a cabin he goes in steps.
        faults.lock().unwrap().unless(rough.0 < 0.105, || format!("{name}: from {} his hips go {} m in a frame", rough.1, rough.0));
        faults.lock().unwrap().unless(count > 2, || format!("{name}: only {count} places"));
    }
}
