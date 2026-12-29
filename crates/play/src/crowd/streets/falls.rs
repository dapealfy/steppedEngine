//! People whom a car hits. They fall, lie there for a while, get up and run away, or stay
//! where they are. Whoever is close to that runs as well, or stops and stares.

use glam::{Vec2, Vec3, vec2, vec3};
use studio_assets::cars::Class;
use studio_assets::people::Joint;
use studio_core::right_of;

use super::*;
use crate::STEP;
use crate::car::Car;
use crate::crowd::bones::Posture;
use crate::crowd::ragdoll::{FALLS, Ragdoll, Thud};
use crate::crowd::rise::{Rise, Upwards};
use crate::crowd::tumble::own;
use crate::crowd::{Gait, frame};

/// So many people fall at the same time at most, for the physics to keep up. Whoever has
/// fallen for the longest lies still then.
const AT_ONCE: usize = 12;
/// So many steps of the physics before a car reaches them they go limp.
const BEFORE: usize = 2;
/// Whoever is hit with fewer metres a second than the first always gets up again, and
/// with more than the second hardly anybody does.
const HARMLESS: f32 = 10.0;
const DEADLY: f32 = 19.0;
/// As far from their middle a car takes hold of somebody who stands or walks, in metres,
/// and one that comes closer than that to whoever lies there may touch them.
const TOUCHED: f32 = 0.46;
const STIRRED: f32 = 1.25;
/// A car that is faster than this still rolls, in metres a second.
const ROLLS: f32 = 0.3;
/// Whatever is no wider than that to each side has two wheels, in metres.
const LIGHT: f32 = 0.55;

/// Somebody who does not stand on their feet.
pub(super) enum Down {
    Falls(Box<Ragdoll>),
    /// They lie like this for so many more seconds. Some stay for good.
    Lies { posture: Posture, left: f32 },
    Rises { rise: Box<Rise>, last: Posture },
}

/// How something on wheels hits somebody: how fast, and which way that pushes their chest
/// if it only comes past them, all in metres a second.
#[derive(Clone, Copy, Debug)]
struct Hit {
    /// The number of the car, if it is one.
    car: Option<u32>,
    speed: f32,
    push: Vec2,
}

impl Streets {
    /// Right before the physics moves on: whoever is about to be hit goes limp, and is
    /// hit by the car itself then.
    pub fn knock(&mut self, around: &mut Surroundings, cars: &[Rolling], player: Option<u32>) {
        for body in self.leaves.drain(..) {
            around.world.remove_body(body);
        }
        let mut hits = Vec::new();
        for it in &mut self.people {
            it.near = it.down.is_some() && is_stirred(it.steering.place, it.level, cars);
            if let Some(Down::Falls(ragdoll)) = &mut it.down {
                ragdoll.pull(around);
            } else if it.near && matches!(it.down, Some(Down::Lies { .. })) {
                // Whoever lies there is as solid as everybody else.
                it.fall(around, Hit { car: None, speed: 0.0, push: Vec2::ZERO });
            } else if let Some(hit) = it.is_hit(cars) {
                it.fall(around, hit);
                hits.push((it.number, it.steering.place, hit));
                self.hit = Some(it.number);
            }
        }
        self.hits += hits.len();
        let falls = |it: &Passerby| if let Some(Down::Falls(ragdoll)) = &it.down { Some(ragdoll.time()) } else { None };
        while self.people.iter().filter_map(falls).count() > AT_ONCE {
            let longest = self.people.iter_mut().max_by(|a, b| falls(a).unwrap_or(-1.0).total_cmp(&falls(b).unwrap_or(-1.0)));
            let Some(it) = longest else { break };
            self.leaves.extend(it.come_to_rest());
        }
        for (number, place, hit) in hits {
            let own = hit.car.is_some() && hit.car == player;
            self.mind_hit(number, place, hit.speed, own);
            self.hit_report(number, place, own, hit.speed > DEADLY - 4.0);
        }
    }

    /// After the physics has moved on. What it sounded like stays in `thuds`.
    pub fn feel(&mut self, around: &mut Surroundings) {
        for it in &mut self.people {
            let Some(Down::Falls(ragdoll)) = &mut it.down else { continue };
            self.thuds.extend(ragdoll.feel(around));
            if ragdoll.has_settled() && !it.near {
                self.leaves.extend(it.come_to_rest());
            }
        }
        let falls = |number: u32| match &self.people.iter().find(|it| it.number == number)?.down {
            Some(Down::Falls(ragdoll)) => Some(&**ragdoll),
            _ => None,
        };
        self.clears.retain(|(number, it)| !it.is_over(around, falls(*number)));
    }

    /// Right before the physics moves on as well: cars whose wheels roll over somebody
    /// climb over them, and take hold of them. `also` is somebody who is not one of them.
    pub fn roll_over(&mut self, around: &mut Surroundings, cars: &mut [Car], also: Option<&Ragdoll>) {
        for car in cars.iter_mut().filter(|it| !matches!(it.kind.class, Class::Boat | Class::Aircraft)) {
            let (place, reach) = (car.now.0, car.kind.body.z + 1.4);
            let mut lifts = [0.0_f32; 4];
            let mut treads = None;
            let fallen = self.people.iter().filter_map(|it| if let Some(Down::Falls(it)) = &it.down { Some(&**it) } else { None });
            for ragdoll in fallen.chain(also).filter(|it| it.place(1.0).distance(place) < reach) {
                let treads = treads.get_or_insert_with(|| car.treads(around));
                let own = ragdoll.roll_over(around, treads);
                lifts.iter_mut().zip(own).for_each(|(it, own)| *it = it.max(own));
            }
            let begun = car.climb(around, lifts);
            for (tread, _) in treads.iter().flatten().zip(begun).filter(|it| it.1) {
                self.thuds.push(Thud { at: tread.middle, hard: 2.0 + 0.2 * tread.velocity.length() });
            }
        }
    }

    /// Lets everybody know who is close to where something bad has happened.
    pub fn alarm(&mut self, land: &Land, danger: Vec2, reach: f32) {
        for it in self.people.iter_mut().filter(|it| it.down.is_none()) {
            let away = it.steering.place.distance(danger);
            if away > reach {
                continue;
            }
            it.startled = (vec3(danger.x, it.level + 0.6, danger.y), it.luck.between(3.0, 7.0));
            if away < 0.7 * reach && it.luck.chance(0.8) {
                let seconds = it.luck.between(4.0, 9.0);
                it.run_from(land, danger, seconds);
            }
        }
    }

    /// Where fists have just hit somebody, and how hard.
    pub fn take_punches(&mut self) -> Vec<(Vec3, f32)> {
        std::mem::take(&mut self.punches)
    }

    /// What the bodies of those who fell have just sounded like.
    pub fn take_thuds(&mut self) -> Vec<Thud> {
        std::mem::take(&mut self.thuds)
    }

    /// Whom a car could hit at a speed in metres a second that gets there in about a
    /// second: where they are then, and from which way it comes. They do not notice it.
    /// For trying it out.
    pub fn victim(&mut self, around: &Surroundings, close: Vec2, speed: f32, long: f32) -> Option<(Vec3, Vec2)> {
        let mut people: Vec<&mut Passerby> = self.people.iter_mut().filter(|it| it.down.is_none()).collect();
        // Rather somebody with friends, who shows more.
        let far = |it: &Passerby| it.steering.place.distance(close) + if it.friends.is_empty() { 25.0 } else { 0.0 };
        people.sort_by(|a, b| far(a).total_cmp(&far(b)));
        people.into_iter().take(12).find_map(|it| {
            let there = it.steering.place + it.velocity();
            let far = speed + long;
            let open = |way: Vec2| {
                let from = there - way * far;
                let level = surface(around, vec3(from.x, it.level + 1.5, from.y));
                let even = level.is_some_and(|level| (level - it.level).abs() < 0.35);
                even && [-0.7, 0.0, 0.7].iter().all(|&aside| {
                    let from = from + right_of(way) * aside;
                    room(around, vec3(from.x, it.level + 0.75, from.y), vec3(way.x, 0.0, way.y), far) > far - 0.1
                })
            };
            let way = (0..32).map(|step| Vec2::from_angle(step as f32 * TAU / 32.0)).find(|&way| open(way))?;
            it.nerve = Some((Nerve::Dreams, 4.0));
            Some((vec3(there.x, it.level, there.y), way))
        })
    }

    /// The number of whoever was hit last.
    pub fn struck(&self) -> Option<u32> {
        self.hit
    }

    /// The camera of a film looks at them.
    pub fn watch(&mut self, number: u32) {
        self.hit = Some(number);
    }

    /// The camera of a film looks at whoever came last.
    pub fn watch_last(&mut self) {
        self.hit = self.people.last().map(|it| it.number);
    }

    /// Nobody notices any car for the next moments. For finding out how much their luck
    /// does.
    pub fn dream(&mut self) {
        self.people.iter_mut().for_each(|it| it.nerve = Some((Nerve::Dreams, 0.5)));
    }

    /// Where the pieces of everybody are who falls right now.
    pub fn limbs(&self) -> Vec<(u32, Vec<Vec3>)> {
        let falls = |it: &Passerby| match &it.down {
            Some(Down::Falls(ragdoll)) => Some((it.number, ragdoll.places().collect())),
            _ => None,
        };
        self.people.iter().filter_map(falls).collect()
    }

    /// Where whoever was hit last is now.
    pub fn last_hit(&self) -> Option<Vec3> {
        self.people.iter().find(|it| Some(it.number) == self.hit).map(Passerby::at)
    }

    /// How many have fallen, lie there, and are getting up, and how many have been hit so
    /// far.
    pub fn fallen(&self) -> [usize; 4] {
        let count = |of: fn(&Down) -> bool| self.people.iter().filter(|it| it.down.as_ref().is_some_and(of)).count();
        [
            count(|it| matches!(it, Down::Falls(_))),
            count(|it| matches!(it, Down::Lies { .. })),
            count(|it| matches!(it, Down::Rises { .. })),
            self.hits,
        ]
    }
}

/// Whether a car that moves is so close to somebody that it may touch them as they lie there.
pub(in crate::crowd) fn is_stirred(place: Vec2, level: f32, cars: &[Rolling]) -> bool {
    let close = |car: &&Rolling| (car.level - level).abs() < 1.6 && car.place.distance(place) < 7.0;
    cars.iter().filter(close).any(|car| car.velocity.length() > 0.12 && car.out(place, STIRRED).is_some())
}

impl Passerby {
    /// They lie still from now on. What has to leave the physics.
    fn come_to_rest(&mut self) -> Vec<RigidBodyHandle> {
        let Some(Down::Falls(ragdoll)) = &self.down else { return Vec::new() };
        let bodies = ragdoll.bodies().collect();
        let hips = ragdoll.place(1.0);
        self.steering.place = vec2(hips.x, hips.z);
        let posture = ragdoll.posture(&self.figure.bones, (self.steering.place, self.steering.heading), 1.0);
        self.steering.drift = Vec2::ZERO;
        self.down = Some(Down::Lies { posture, left: self.rests() });
        bodies
    }

    /// Whether something on wheels hits them within the next steps, and how.
    fn is_hit(&self, cars: &[Rolling]) -> Option<Hit> {
        if matches!(self.down, Some(Down::Lies { .. } | Down::Falls(_))) {
            return None;
        }
        // Between a car and a wall nobody stays on their feet.
        if self.pinned > 0.12 {
            return Some(Hit { car: None, speed: FALLS, push: Vec2::ZERO });
        }
        let (place, velocity) = (self.steering.place, self.velocity());
        cars.iter()
            .filter(|car| (car.level - self.level).abs() < 1.4 && car.place.distance(place) < 7.0)
            .filter_map(|car| {
                let out = (0..=BEFORE).find_map(|step| {
                    let time = step as f32 * STEP;
                    car.after(time).out(place + velocity * time, TOUCHED)
                })?;
                let comes = car.at(place) - velocity;
                let closes = comes.dot(out.normalize_or_zero());
                // A mirror or a corner that only comes past them takes them along as well,
                // though not as hard.
                let clips = 0.5 * comes.length();
                let grazes = clips > closes || out.length() < TOUCHED - 0.30;
                let push = if grazes { 0.45 * comes + 1.2 * out.normalize_or_zero() } else { Vec2::ZERO };
                let speed = closes.max(clips);
                (speed > FALLS).then_some(Hit { car: Some(car.key), speed, push })
            })
            .max_by(|a, b| a.speed.total_cmp(&b.speed))
    }

    /// Goes limp, because something hits them.
    pub(super) fn knocked_out(&mut self, around: &mut Surroundings, push: Vec2) {
        self.fall(around, Hit { car: None, speed: 5.0, push });
    }

    fn fall(&mut self, around: &mut Surroundings, hit: Hit) {
        let steering = self.steering;
        let bones = self.figure.bones.clone();
        let stands = self.figure.joints().to_vec();
        if stands.is_empty() {
            return;
        }
        let mut ragdoll = Ragdoll::new(around, &bones, &stands, (steering.place, steering.heading), steering.velocity());
        if matches!(self.down, Some(Down::Lies { .. })) {
            ragdoll.slacken();
        } else {
            ragdoll.push(around, hit.push);
        }
        self.go_limp(ragdoll, hit.speed);
    }

    /// They were thrown out of a car or off a scooter, by something as fast as `hurt` in metres a
    /// second. They sat there like that, with their bones there in the world. Returns their
    /// number.
    pub fn is_thrown(&mut self, around: &mut Surroundings, sat: Figure, joints: &[Joint], (velocity, spin): (Vec3, Vec3), hurt: f32) -> u32 {
        let Steering { place, heading, .. } = self.steering;
        let bones = self.figure.bones.clone();
        self.figure.placed = own(joints, place, heading);
        self.figure.takes_after(sat);
        self.figure.lies = true;
        let ragdoll = Ragdoll::new(around, &bones, &self.figure.placed, (place, heading), vec2(velocity.x, velocity.z));
        ragdoll.toss(around, Vec3::Y * velocity.y, spin);
        self.go_limp(ragdoll, hurt.max(FALLS));
        self.number
    }

    /// From now on the physics has them, whom something has hit at `speed`.
    fn go_limp(&mut self, ragdoll: Ragdoll, speed: f32) {
        self.pinned = 0.0;
        self.hurt = self.hurt.max(speed);
        self.contact.is_out();
        self.down = Some(Down::Falls(Box::new(ragdoll)));
        self.circle = None;
        (self.dodge.1, self.flees, self.stares, self.startled.1, self.braces) = (0.0, 0.0, 0.0, 0.0, 0.0);
        self.nerve = None;
        self.wish = Vec2::ZERO;
        self.mind.is_out();
        self.speech = None;
        (self.scare, self.hastes, self.faces) = (0.0, 0.0, None);
    }

    /// Has just got out of a car, the way that they were seen, or was pulled out of it that way.
    /// The player may have `rammed` it before.
    pub fn step_out(&mut self, around: &mut Surroundings, seen: Option<Figure>, out: Vec2, pulled: bool, rammed: bool) {
        if let Some(seen) = seen {
            let (level, posture) = (self.level, seen.seen_from(&self.steering));
            self.figure.stand(posture, &self.steering, |_| level);
            self.figure.takes_after(seen);
        }
        if pulled {
            // Bones that nobody has posed yet are nowhere.
            let level = self.level;
            self.figure.follow(&self.steering, &Gesture::default(), |_| level, STEP);
            self.fall(around, Hit { car: None, speed: 1.5, push: out * 2.4 });
        } else {
            (self.doing, self.since, self.chance) = (Doing::Phone, 0.0, self.luck.between(0.6, 1.0));
        }
        if rammed {
            self.happened = self.steering.place - out * 1.6;
            self.mind.learns(Wrong::WreckedMyCar, true, 1.0);
        }
    }

    /// For how long they stay on the ground.
    fn rests(&mut self) -> f32 {
        let stays = ((self.hurt - HARMLESS) / (DEADLY - HARMLESS)).clamp(0.0, 0.92);
        self.gone = self.gone || self.luck.chance(stays);
        if self.gone {
            return f32::INFINITY;
        }
        // Whoever was only dragged out of their car wants it back at once.
        let [least, most] = if self.owns.is_some() && self.hurt <= FALLS { [0.3, 0.9] } else { [1.1, 2.6] };
        self.luck.between(least, most) + 0.16 * self.hurt.min(18.0)
    }

    /// How they are drawn.
    pub fn seen(&self) -> &Figure {
        &self.figure
    }

    /// Whether they will not get up any more.
    pub(super) fn is_down_for_good(&self) -> bool {
        self.gone && self.down.is_some()
    }

    /// Everything that has to leave the physics together with them.
    pub(super) fn bodies(&self) -> Vec<RigidBodyHandle> {
        match &self.down {
            Some(Down::Falls(ragdoll)) => ragdoll.bodies().collect(),
            _ => Vec::new(),
        }
    }

    /// Moves on by `seconds` while they are not on their feet. The world is drawn `share`
    /// of the way from the last step of the physics to the one before.
    pub(super) fn lie(&mut self, sight: &Sight<'_>, share: f32, seconds: f32) {
        let Some(mut down) = self.down.take() else { return };
        let bones = self.figure.bones.clone();
        match &mut down {
            Down::Falls(ragdoll) => {
                let hips = ragdoll.place(share);
                let steering = &mut self.steering;
                steering.place = vec2(hips.x, hips.z);
                (steering.speed, steering.turning, steering.drift) = (0.0, 0.0, ragdoll.velocity());
                self.level = surface(sight.around, hips + Vec3::Y * 0.35).unwrap_or_else(|| sight.land.ground(steering.place));
                let posture = ragdoll.posture(&bones, (steering.place, steering.heading), share);
                // While they fly, their frame flies along.
                let level = self.level.max(hips.y - 1.0);
                self.figure.hold(posture, steering, level, true, seconds);
            }
            Down::Lies { posture, left } => {
                *left -= seconds;
                self.figure.hold(posture.clone(), &self.steering, self.level, true, seconds);
                // Not under a car, not this close to one that still rolls, and not where there is
                // no room to stand. A car that stands beside them does not keep them down: one
                // that is parked there, or that has hit them and stopped, may stand for good. Nor does
                // the motorbike that they have fallen with, even if it lies on them.
                let covered = || {
                    sight.cars.iter().any(|it| {
                        let rolls = it.velocity.length() > ROLLS;
                        let beside = if rolls { 0.6 } else { 0.0 };
                        let near = (it.level - self.level).abs() < 1.6 && it.out(self.steering.place, beside).is_some();
                        near && (rolls || it.half.x > LIGHT)
                    })
                };
                if *left <= 0.0 {
                    let rises = if covered() { None } else { self.get_up(sight) };
                    match rises {
                        Some(rises) => down = rises,
                        None => *left = 0.7,
                    }
                }
            }
            Down::Rises { rise, last } => {
                let mut placed = Vec::new();
                *last = rise.update(seconds, self.level, &mut placed);
                self.figure.hold(last.clone(), &self.steering, self.level, true, seconds);
                if rise.is_done() {
                    let level = self.level;
                    self.figure.stand(last.clone(), &self.steering, |_| level);
                    self.hurt *= 0.6;
                    self.resume(sight.land);
                    let car = sight.cars.iter().min_by(|a, b| {
                        a.place.distance(self.steering.place).total_cmp(&b.place.distance(self.steering.place))
                    });
                    self.mind.say(Cue::Ouch);
                    // Whoever has a bone to pick with the player sees to that first.
                    let car = car.filter(|_| !self.mind.holds_a_grudge());
                    if let Some(car) = car.filter(|it| it.place.distance(self.steering.place) < 40.0) {
                        let seconds = self.luck.between(5.0, 10.0);
                        self.run_from(sight.land, car.place, seconds);
                        self.startled = (vec3(car.place.x, car.level + 1.0, car.place.y), 1.6);
                    }
                    return;
                }
            }
        }
        self.down = Some(down);
    }

    /// Begins to stand up from how they lie, if there is room for that.
    fn get_up(&mut self, sight: &Sight<'_>) -> Option<Down> {
        let bones = self.figure.bones.clone();
        let old = self.steering;
        let up = Upwards::from(sight.around, self.figure.joints(), (old.place, old.heading), self.level, bones.measures.scale, &[])?;
        self.steering = Steering { place: up.place, heading: up.heading, ..Steering::default() };
        self.level = up.level;
        let level = self.level;
        let mut stood = Vec::new();
        let mut gait = Gait::new(&bones, self.figure.gait.manner, &self.steering, |_| level);
        gait.update(&bones, &self.steering, &Gesture::default(), |_| level, STEP, &mut stood);
        let slow = self.luck.between(0.88, 1.12) * (1.0 + 0.025 * self.hurt.min(14.0));
        let rise = Rise::new(&bones, [&up.lies, &stood], level, up.on_the_back, slow);
        // Seen from there they still lie where they did.
        (self.figure.now, self.figure.placed) = (frame(&self.steering), up.lies);
        self.figure.before = self.figure.now;
        Some(Down::Rises { rise: Box::new(rise), last: gait.posture })
    }
}
