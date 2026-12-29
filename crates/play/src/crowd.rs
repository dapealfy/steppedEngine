//! The people in the streets.

mod actor;
mod alight;
mod bones;
mod diners;
mod face;
mod gait;
mod gesture;
mod kecak;
mod keepers;
mod kerb;
mod leave;
mod mind;
mod party;
mod ragdoll;
mod rise;
mod seat;
mod selfie;
pub(crate) use selfie::Wreck;
pub use selfie::{Outing, Shot, Subject};
mod streets;
mod strides;
mod sway;
mod tumble;
mod voice;
mod wardrobe;

use std::f32::consts::PI;
use std::sync::Arc;

use glam::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use studio_assets::cars::{Class, Role};
use studio_assets::crowd::{Clothes, Look, Passers, Walker};
use studio_assets::people::Joint;
use studio_assets::voices::VoiceIndex;
use studio_core::Wind;

use crate::car::{GEARED, ROLLS, turned};
use crate::crash::Motion;
use crate::damage::Damage;
use crate::kinds::Kind;
use crate::loose::Landed;
use crate::math::from_physics;
use crate::rolling::Rolling;
use crate::traffic::{Others, Traffic};
use crate::{Land, Play, STEP};

pub(crate) use actor::{AT_ONCE, Actor, Looks, ahead, look_at};
pub use bones::Bones;
pub(crate) use bones::{ARM, FINGERS, FOOT, FOREARM, HAND, HEAD, HIPS, NECK, SHIN, SHOULDER, SPINE, SPINE1, SPINE2, THIGH, TOES};
pub use gait::{Gait, Manner, Steering};
pub(crate) use bones::elbow;
pub(crate) use gait::bent;
pub use gesture::{Doing, Gesture};
pub use kecak::Spark;
pub(crate) use kecak::ways as kecak_ways;
pub(crate) use kerb::Waiting;
pub(crate) use leave::{Exit, Leaving, Way};
pub(crate) use seat::{Chauffeur, Helmet, Place, Saddle, Seat};
pub use streets::stage::Stage;
pub use strides::Strides;
pub use mind::Cue;
pub use streets::{Does, Incident, Player, Prompt, Said, Social, StreetHud, Streets, Word};
pub(crate) use streets::Boxing;
pub(crate) use streets::{CLOSE, Description, Limb, Officer, Order, Report, Serving, Wound, clear_between, free, is_deep, meets, sees_head, visible};
pub(crate) use tumble::Thrown;
pub use wardrobe::{Luck, dress};

pub use face::Mien;
pub(crate) use voice::babble;

pub(crate) use bones::Posture;
use ragdoll::Thud;
use sway::Sway;

/// A crash that changes the way of a car by so many metres a second at once frightens
/// whoever is close.
const LOUD: f32 = 2.6;
/// The same for two cars at once, of which the player drives one: whoever drives the other one
/// knows whose fault it was.
const RAMS: f32 = 0.7;

/// Somebody in the street: what they look like, and how they move.
pub struct Figure {
    pub look: usize,
    pub clothes: Clothes,
    pub mien: Mien,
    bones: Arc<Bones>,
    gait: Gait,
    sway: Sway,
    placed: Vec<Joint>,
    now: Mat4,
    before: Mat4,
    /// How high their own frame is above the sea, and whether they lie or fly rather than
    /// stand.
    level: f32,
    lies: bool,
    /// They sit in a car, and are only seen through its windows.
    rides: bool,
    /// They are in a room, where there is no wind.
    sheltered: bool,
    /// The helmet that they wear, if they do.
    helmet: Option<Helmet>,
    /// In which hand they hold a phone.
    phone: Option<usize>,
    /// How they held themselves before they stood up again, and how much of that is left.
    fades: Option<(Posture, f32)>,
}

impl Figure {
    pub fn new(
        look: (usize, &Look),
        bones: Arc<Bones>,
        clothes: Clothes,
        manner: Manner,
        steering: &Steering,
        ground: impl Fn(Vec2) -> f32,
    ) -> Self {
        let gait = Gait::new(&bones, manner, steering, ground);
        let now = frame(steering);
        let level = gait.level();
        let (sway, placed, mien) = (Sway::new(look.1), Vec::new(), Mien::new(manner.seed));
        let (lies, rides, sheltered, helmet, phone, fades) = (false, false, false, None, None, None);
        Self { look: look.0, clothes, mien, gait, sway, placed, now, before: now, bones, level, lies, rides, sheltered, helmet, phone, fades }
    }

    /// Lets the wind have their hair and their clothes, or keeps it off, in a room.
    pub(crate) fn blow(&mut self, wind: Option<Wind>) {
        (self.sway.wind, self.sheltered) = (wind, wind.is_none());
    }

    /// Moves on by `seconds` to where `steering` says.
    pub fn follow(&mut self, steering: &Steering, gesture: &Gesture, ground: impl Fn(Vec2) -> f32, seconds: f32) {
        self.gait.update(&self.bones, steering, gesture, ground, seconds, &mut self.placed);
        if let Some((from, left)) = &mut self.fades {
            *left -= seconds / 0.35;
            let share = (*left).clamp(0.0, 1.0);
            let share = share * share * (3.0 - 2.0 * share);
            let posture = &mut self.gait.posture;
            posture.hips = posture.hips.lerp(from.hips, share);
            posture.turns.iter_mut().zip(&from.turns).for_each(|(it, from)| *it = it.slerp(*from, share));
            self.bones.limits.hold(&mut posture.turns);
            self.bones.placed(posture, &mut self.placed);
            if *left <= 0.0 {
                self.fades = None;
            }
        }
        self.level = self.gait.level();
        self.lies = false;
        self.phone = gesture.phone;
        self.swing(steering, seconds);
    }

    /// Holds themselves like this, whatever the gait would do. Their hips are at heights
    /// of the world, and their own frame begins at `level`.
    fn hold(&mut self, posture: Posture, steering: &Steering, level: f32, lies: bool, seconds: f32) {
        self.gait.posture = posture;
        self.bones.placed(&self.gait.posture, &mut self.placed);
        (self.level, self.lies, self.phone) = (level, lies, None);
        self.swing(steering, seconds);
    }

    /// Sits in something whose frame is `now`.
    fn ride(&mut self, posture: Posture, now: Mat4) {
        self.gait.posture = posture;
        self.bones.placed(&self.gait.posture, &mut self.placed);
        (self.level, self.lies, self.rides) = (0.0, false, true);
        self.before = self.now;
        self.now = now;
    }

    /// Hair and skirts follow whoever sits in something, as if that stood still.
    fn drape(&mut self, seconds: f32) {
        self.sway.follow(&self.bones, &mut self.gait.posture, &mut self.placed, Vec3::ZERO, Quat::IDENTITY, seconds);
    }

    /// Hair and skirts follow the body, and the face goes on.
    fn swing(&mut self, steering: &Steering, seconds: f32) {
        self.mien.go_on(seconds);
        let place = vec3(steering.place.x, 0.0, steering.place.y);
        let level = Quat::from_rotation_y(PI - steering.heading);
        self.sway.follow(&self.bones, &mut self.gait.posture, &mut self.placed, place, level, seconds);
        self.before = self.now;
        self.now = frame(steering);
    }

    /// Stands on their own feet again after they were held like `from`.
    fn stand(&mut self, from: Posture, steering: &Steering, ground: impl Fn(Vec2) -> f32) {
        self.gait = Gait::new(&self.bones, self.gait.manner, steering, ground);
        self.fades = Some((from, 1.0));
    }

    /// Adds them to those who are drawn. Their own frame begins at the height of the
    /// ground, so that whoever culls them knows where they are.
    pub fn show(&self, passers: &mut Passers) {
        let first = passers.bones.len();
        let up = self.level;
        let lowered: Vec<Joint> =
            self.placed.iter().map(|it| Joint { turn: it.turn, place: it.place - vec3(0.0, up, 0.0) }).collect();
        self.bones.moved(&lowered, &mut passers.bones);
        let raised = |it: Mat4| Mat4::from_translation(vec3(0.0, up, 0.0)) * it;
        passers.walkers.push(Walker {
            look: self.look,
            clothes: self.clothes,
            face: self.mien.face(),
            now: raised(self.now),
            before: raised(self.before),
            first,
            lies: self.lies,
            rides: self.rides,
            sheltered: self.sheltered,
            phone: self.phone,
        });
    }

    /// They go on as somebody who looks the same and was drawn like that before, from somewhere
    /// else.
    fn takes_after(&mut self, other: Self) {
        (self.mien, self.sway, self.helmet) = (other.mien, other.sway.goes_on(), other.helmet);
        self.sheltered = other.sheltered;
    }

    /// From the bone of their head into the world.
    fn head(&self) -> Mat4 {
        let head = self.placed.get(bones::HEAD).copied().unwrap_or(Joint::IDENTITY);
        self.now * Mat4::from_rotation_translation(head.turn, head.place)
    }

    /// Where all their bones are in the world.
    fn in_the_world(&self) -> Vec<Joint> {
        let (_, turn, place) = self.now.to_scale_rotation_translation();
        let frame = Joint { turn, place };
        self.placed.iter().map(|it| frame.after(*it)).collect()
    }

    /// How they are bent as somebody sees it who stands there.
    fn seen_from(&self, steering: &Steering) -> Posture {
        let mut posture = self.gait.posture.clone();
        if let Some(hips) = self.in_the_world().first() {
            let (_, turn, place) = frame(steering).inverse().to_scale_rotation_translation();
            posture.turns[bones::HIPS] = (turn * hips.turn).normalize();
            posture.hips = turn * hips.place + place - self.bones.at[bones::HIPS];
        }
        posture
    }

    pub fn gait(&self) -> &Gait {
        &self.gait
    }

    /// Their left fist (0) or their right one (1) in the world, for something to be drawn in it, such as
    /// [`studio_town::police::pistol`]: that runs along y, past the thumb, and z leads out of the palm.
    pub fn fist(&self, side: usize) -> Option<Mat4> {
        Some(self.now * self.bones.fist(&self.placed, side)?)
    }

    /// Where all their bones are in their own frame, at the heights of the world.
    pub fn joints(&self) -> &[Joint] {
        &self.placed
    }
}

/// The place at the wheel of a car, if there is one, whose front wheels are turned to the
/// left by so many radians.
pub(crate) fn seat_of(key: u32, kind: &Kind, damage: &Damage, now: Mat4, steered: f32) -> Option<Seat> {
    let wheel = damage.parts.iter().find(|it| it.role == Role::SteeringWheel)?;
    let across = wheel.high - wheel.low;
    let radius = 0.5 * across.x.max(across.y) - 0.015;
    let crushed = damage.presses(wheel.middle() + vec3(0.0, -0.46, 0.50));
    let floor = if kind.seat[1] == Vec3::ZERO { f32::MIN } else { kind.seat[1].y };
    let (wheel, axis, roof) = (wheel.middle(), wheel.axis, kind.roof());
    Some(Seat { key, now, wheel, axis, radius, roof, floor, turned: -GEARED * steered, crushed })
}

/// Whoever rides a scooter for others sits so much further ahead and higher than usual, so that
/// there is room behind them: else both helmets touch.
const SHARES: Vec3 = vec3(0.0, 0.04, 0.06);

/// The places on a scooter, if it is one, which is drawn like the first of these frames and would
/// be like the second one if it did not lean. Its front wheel is turned to the left by so many
/// radians, and it goes so many metres a second and wins so many of them every second. Whoever
/// rides it leaves room for somebody behind them if it is `shared`.
pub(crate) fn saddle_of(
    key: u32,
    kind: &Kind,
    damage: &Damage,
    [now, level]: [Mat4; 2],
    steered: f32,
    [speed, pushes]: [f32; 2],
    shared: bool,
) -> Option<Saddle> {
    let bars = damage.parts.iter().find(|it| it.role == Role::SteeringWheel).filter(|_| kind.class == Class::Scooter)?;
    let fork = turned(kind, damage, steered);
    let [behind, feet] = kind.behind;
    let passing = if shared { None } else { crate::ride::PassingRide::on(key, kind) };
    let shared = shared || passing.is_some_and(|it| it.passenger);
    Some(Saddle {
        passing,
        key,
        now,
        level,
        hips: [kind.seat[0] + if shared { SHARES } else { Vec3::ZERO }, behind],
        floor: kind.seat[1],
        grips: [1.0, -1.0].map(|left| fork.transform_point3(vec3(left * (bars.high.x - 0.065), kind.fork.y + 0.02, kind.fork.z - 0.04))),
        pegs: [1.0, -1.0].map(|left| feet + vec3(0.19 * left, 0.0, 0.0)),
        ride: kind.ride(),
        rolls: crate::door::ease(ROLLS[0], ROLLS[1], speed.abs()),
        steered,
        speed,
        pushes,
    })
}

/// From somebody's own frame into the world, at sea level.
fn frame(steering: &Steering) -> Mat4 {
    let place = vec3(steering.place.x, 0.0, steering.place.y);
    Mat4::from_rotation_translation(Quat::from_rotation_y(PI - steering.heading), place)
}

impl Play {
    /// Fills the streets with people who look like these, once they are known, and with
    /// cars. They move like the player, if he has his body already.
    pub fn populate(&mut self, looks: Vec<Look>) {
        let mut streets = Streets::new(looks, 0x5eed_0f0a);
        if let Some(strides) = self.body.as_ref().and_then(|it| Strides::of(it.rig())) {
            streets.learn(Arc::new(strides));
        }
        self.streets = Some(streets);
        self.shuffle_traffic(0);
    }

    /// Other cars than usual are out there, for finding faults.
    pub fn shuffle_traffic(&mut self, seed: u64) {
        let Land { roads, settled, .. } = &*self.around.land;
        self.traffic = Some(Traffic::new(roads, settled, self.makes.clone(), 0xca45_0002 ^ seed.wrapping_mul(0x9e37_79b9)));
    }

    /// Gives the people in the streets voices, once they are there.
    pub fn let_speak(&mut self, voices: VoiceIndex) {
        if let Some(streets) = &mut self.streets {
            streets.let_speak(voices);
        }
    }

    pub fn is_populated(&self) -> bool {
        self.streets.is_some()
    }

    /// Everybody in the streets as they are in this frame, the closest first.
    pub fn passers(&self) -> Passers {
        let streets = self.streets.as_ref().filter(|_| !self.story.as_ref().is_some_and(|it| it.is_quiet()));
        let mut all = streets.map_or_else(Passers::default, |it| it.show(self.view().eye));
        self.show_driver(&mut all);
        self.story.iter().for_each(|it| it.show(&mut all));
        self.pocket.show(&mut all);
        all
    }

    /// A scene of the story wants the streets for itself.
    fn stay_away(&self) -> bool {
        self.story.as_ref().is_some_and(|it| it.is_empty())
    }

    /// How many people are out in the streets right now, and how many cars.
    pub fn crowded(&self) -> [usize; 2] {
        [self.streets.as_ref().map_or(0, Streets::count), self.traffic.as_ref().map_or(0, Traffic::count)]
    }

    /// What they are all up to, for finding faults.
    pub fn tell_of_streets(&self) -> Vec<String> {
        let cars = self.traffic.iter().flat_map(Traffic::tell).map(|it| format!("car,{it}"));
        // Those that stand there, and the one that he drives.
        let own = self.cars.iter().map(|it| {
            let (place, turn) = it.now;
            format!("own,{},{:.2},{:.2},{:.2},{:.2},{}", it.key, place.x, place.y, place.z, crate::math::heading_of(turn * Vec3::Z), it.kind.name)
        });
        self.streets.iter().flat_map(Streets::tell).chain(cars).chain(own).collect()
    }

    /// Who says what right now, for finding faults: each time with a key of its own, what it is for,
    /// and the words.
    pub fn talk_of_streets(&self) -> Vec<(String, u64, &'static str, &str)> {
        let Some(streets) = &self.streets else { return Vec::new() };
        streets.talk().map(|(who, it)| (who, it.key, it.cue.name(), streets.words(it).unwrap_or_default())).collect()
    }

    /// Whoever was hit last, or lost their car, and their friends. For finding faults.
    pub fn struck(&self) -> Option<(u32, Vec<u32>)> {
        let streets = self.streets.as_ref()?;
        let number = streets.struck()?;
        Some((number, streets.friends_of(number).to_vec()))
    }

    /// How many people have fallen, lie on the ground, and are getting up, and how many
    /// have been hit so far.
    pub fn fallen(&self) -> [usize; 4] {
        self.streets.as_ref().map_or([0; 4], Streets::fallen)
    }

    /// The ways that cars could take around a place, for finding faults.
    pub fn lay_out_traffic(&self, reach: f32) -> Vec<Vec<(Vec2, f32)>> {
        let place = self.status().place;
        self.traffic.as_ref().map_or_else(Vec::new, |it| it.lay_out(self.land(), place, reach))
    }

    pub(crate) fn player(&self) -> Player {
        let (place, velocity) = self.focus();
        let on_foot = self.driving.is_none() && !self.is_aboard();
        let feet = if on_foot { self.person.feet } else { place };
        // Whoever opens the door of a car has already made up their mind to take it.
        let boards = self.boarding.as_ref().filter(|it| it.enters()).map(|it| it.key);
        let driven = self.driving.and_then(|index| self.cars.get(index));
        let car = driven.map(|it| it.key).or(boards);
        let door = driven.and_then(Self::beside_driver).map(|it| vec2(it.x, it.z));
        let parked = car.is_some_and(|it| self.parked.has(it));
        Player { feet, velocity: vec2(velocity.x, velocity.z), on_foot, car, door, parked }
    }

    /// One step for all other cars, at a time of the traffic lights.
    pub(crate) fn move_traffic(&mut self, time: f32) {
        let Some(mut traffic) = self.traffic.take() else { return };
        let cars: Vec<Rolling> = self.cars.iter().map(|it| it.rolling(&self.around)).collect();
        self.cars.extend(traffic.wake(&mut self.around, &cars));
        let cars: Vec<(Rolling, bool)> = (self.cars.iter().enumerate())
            .map(|(index, car)| (car.rolling(&self.around), Some(index) == self.driving || traffic.is_driven(car)))
            .collect();
        let mut people = self.streets.as_ref().map_or_else(Vec::new, Streets::walking);
        people.extend(self.pocket.shift.walking());
        if let Some(index) = self.driving {
            traffic.drives_itself(&self.around, &self.cars[index], &cars, &people);
        }
        let others = Others { player: self.player(), view: self.view(), cars: &cars, people: &people, time, stay_away: self.stay_away(), closed: self.is_racing() };
        let keys = &mut self.keys;
        let mut key = || {
            *keys += 1;
            *keys
        };
        traffic.step(&mut self.around, &others, &mut key, STEP);
        let all: Vec<Rolling> = cars.iter().map(|it| it.0).chain(traffic.rolling()).collect();
        traffic.drivers.go_on(&self.cars, &all, self.driving.map(|it| self.cars[it].key));
        self.traffic = Some(traffic);
    }

    /// Somebody shoots there, or something explodes: whoever drives within so many metres of it wants to get away, and some of
    /// them cry out.
    pub(crate) fn scares_drivers(&mut self, from: Vec3, reach: f32) {
        let Some(traffic) = &mut self.traffic else { return };
        let scared = traffic.frighten(vec2(from.x, from.z), reach);
        if let Some(streets) = &mut self.streets {
            streets.cry_out(&scared);
        }
    }

    /// What the screen shows of a quarrel with somebody in the streets, and of what comes of it.
    pub fn street_hud(&self) -> StreetHud {
        self.streets.as_ref().map(Streets::hud).unwrap_or_default()
    }

    /// Tells the people in the streets the hour of the day, and how hard it rains, from 0 to 1.
    pub fn street_weather(&mut self, hour: f32, rain: f32) {
        if let Some(streets) = &mut self.streets {
            streets.weather(hour, rain);
        }
    }

    /// Moves everybody in the streets on, and lets the player have it out with whoever he has
    /// turned to.
    pub(crate) fn move_streets(&mut self, input: Social, seconds: f32) {
        let Some(mut streets) = self.streets.take() else { return };
        streets.stay_away = self.stay_away();
        let player = self.player();
        let share = (self.behind / STEP).clamp(0.0, 1.0);
        let free = !self.is_down() && self.boarding.is_none() && !self.carrying && !self.has_a_board() && !self.story.as_ref().is_some_and(|it| it.leads());
        let view = self.view();
        let vehicle = player.car.and_then(|key| self.cars.iter().find(|it| it.key == key).map(|it| (key, it.kind.name)));
        let armed = player.on_foot && (self.long_gun || self.arm_in_hand().is_some());
        streets.describe(self.looks(), self.masked || self.wears_helmet(), vehicle, self.dyed, armed);
        // With his phone out his hands are busy.
        let input = if self.pocket.phone.is_out() { Social::default() } else { input };
        streets.interact(&mut self.around, &player, &view, free.then_some((input, self.talk.whom())), seconds);
        if let Some(push) = streets.fall_back() {
            self.floored(push);
        }
        if let Some(job) = streets.reward() {
            self.pocket.purse.earn(job, 25_000);
        }
        streets.blow(self.wind());
        streets.update(&self.around, &player, &self.view(), &self.rolling(), (self.time, share), seconds);
        streets.sit(&self.seats(share), &self.leaving(share), self.view().eye, seconds);
        self.take_hold(&streets);
        self.beat.go_on(seconds, streets.is_watched());
        streets.celebrate(&self.around, &player, &self.view(), self.beat.count(), seconds);
        streets.perform(&player, self.since_the_show(), seconds);
        streets.mind_the_shops(&self.around, &player, seconds);
        streets.forget_seats(|key| self.cars.iter().any(|it| it.key == key) || self.traffic.as_ref().is_some_and(|it| it.has(key)));
        self.streets = Some(streets);
    }

    /// The places at the wheels of all cars and on all scooters that somebody else drives.
    fn seats(&self, share: f32) -> Vec<Place> {
        let Some(traffic) = &self.traffic else { return Vec::new() };
        let shaken = self.cars.iter().filter(|it| traffic.has_driver(it)).filter_map(|car| {
            let of = |(place, turn): (Vec3, Quat)| Mat4::from_rotation_translation(turn, place);
            let (level, steered) = (of(car.shown(share)), car.wheels()[0].2);
            if car.kind.class == Class::Scooter {
                let frames = [of(car.drawn(share)), level];
                return saddle_of(car.key, car.kind, &car.damage, frames, steered, [car.speed, 0.0], false).map(Place::Saddle);
            }
            seat_of(car.key, car.kind, &car.damage, level, steered).map(Place::Wheel)
        });
        traffic.seats(share).chain(shaken).collect()
    }

    /// Right before the physics moves on: lets those fall who are about to be hit.
    pub(crate) fn knock_down(&mut self) {
        self.tense();
        let cars = self.rolling();
        self.runs_over(&cars);
        let Some(mut streets) = self.streets.take() else { return };
        let own = self.driving.and_then(|index| self.cars.get(index)).map(|it| it.key);
        streets.knock(&mut self.around, &cars, own);
        let limp = self.thrown.limp();
        streets.roll_over(&mut self.around, &mut self.cars, limp);
        self.streets = Some(streets);
    }

    /// After the physics has moved on: how those who fell came down, and who heard the
    /// cars crash that moved like `before`.
    pub(crate) fn fall_about(&mut self, before: &[Motion]) {
        // As heavy as somebody's chest, and soft.
        let landed = |it: Thud| Landed { at: it.at, hard: it.hard, mass: 28.0, plastic: true };
        let own = self.tumble();
        if let Some(hearing) = &mut self.hearing {
            hearing.land(own.into_iter().map(landed));
        }
        let Some(streets) = &mut self.streets else { return };
        streets.feel(&mut self.around);
        let jolts: Vec<f32> = (self.cars.iter().zip(before))
            .map(|(car, before)| self.around.world.bodies.get(car.body).map_or(0.0, |it| (from_physics(it.linvel()) - before.velocity).length()))
            .collect();
        // Two of them that are thrown about in the same moment, side by side, have met. The heavier
        // one hardly feels that.
        if let Some(own) = self.driving.and_then(|it| self.cars.get(it).zip(jolts.get(it).copied())) {
            let (own, jolt) = own;
            for (car, _) in self.cars.iter().zip(&jolts).filter(|(car, it)| car.key != own.key && **it > RAMS) {
                let felt = jolt * (own.kind.mass / car.kind.mass).max(1.0);
                if felt > RAMS && car.now.0.distance(own.now.0) < car.kind.body.length() + own.kind.body.length() + 0.5 {
                    streets.is_rammed(car.key);
                    if own.speed.abs() > car.speed.abs() {
                        self.police.feels(car.key);
                    }
                }
            }
        }
        for (car, jolt) in self.cars.iter().zip(jolts) {
            if jolt > LOUD {
                streets.alarm(&self.around.land, vec2(car.now.0.x, car.now.0.z), 7.0 + 1.5 * jolt);
            }
        }
        let (thuds, punches) = (streets.take_thuds(), streets.take_punches());
        if let Some(hearing) = &mut self.hearing {
            hearing.land(thuds.into_iter().map(landed));
            for (at, hard) in punches {
                hearing.punches(at, hard);
            }
        }
    }

    /// Everything with wheels, as people on foot see it.
    pub(crate) fn rolling(&self) -> Vec<Rolling> {
        let traffic = self.traffic.iter().flat_map(Traffic::rolling);
        // His own one brakes for people while it drives itself.
        let itself = self.driving.filter(|_| self.drives_itself());
        let own = self.cars.iter().enumerate().map(|(index, it)| Rolling { minds: Some(index) == itself, ..it.rolling(&self.around) });
        own.chain(traffic).collect()
    }

    /// What became of the cars of the traffic in the last step of the physics.
    pub(crate) fn settle_traffic(&mut self) {
        let Some(mut traffic) = self.traffic.take() else { return };
        let (feet, view) = (self.focus().0, self.view());
        // Nobody drives on with somebody on the roof.
        let boarded = self.boarding.as_ref().map(|it| it.key).or_else(|| self.is_on());
        traffic.settle(&mut self.around, &mut self.cars, &mut self.driving, boarded, (feet, &view));
        for key in traffic.given_up() {
            let Some(car) = self.cars.iter().find(|it| it.key == key) else { continue };
            if boarded == Some(key) || self.exits.iter().any(|it| it.key == key) {
                continue;
            }
            let (place, turn) = car.now;
            // Whoever is seen opens the door and gets out of it.
            if turn.mul_vec3(Vec3::Y).y > 0.7
                && self.streets.as_ref().is_some_and(|it| it.is_seated(key))
                && let Some(door) = self.way_out(car)
            {
                self.exits.push(door);
                continue;
            }
            let Some(streets) = &mut self.streets else { continue };
            // Out of the other door if there is no room on their own side.
            let door = car.door() - place;
            let other = turn * (turn.inverse() * door * vec3(-1.0, 1.0, 1.0));
            let gets_out = turn.mul_vec3(Vec3::Y).y > 0.7
                && [door, other].into_iter().any(|door| streets.get_out(&mut self.around, (key, car.body), place + door, door, false));
            if gets_out {
                traffic.leave(key);
                streets.runs_off(&self.around, key, traffic.afraid_of(key));
            } else {
                traffic.stays(key);
            }
        }
        self.traffic = Some(traffic);
    }
}
