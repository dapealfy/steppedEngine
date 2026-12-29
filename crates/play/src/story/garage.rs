//! The vehicles of the story: scooters in front of Pak Nyoman's stand, Bobby's car behind the
//! club, the scooter in Ibu Komang's yard, and whatever the player has come with.

use std::collections::HashMap;
use std::f32::consts::PI;

use glam::{Quat, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use studio_assets::cars::{Class, Role};

use super::Part;
use super::place::Frame;
use super::script::Ease;
use crate::math::{approach, pose, to_physics, turn_between, way_of};
use crate::Play;

/// What Pak Nyoman rents to people, and in which colours.
const SCOOTER: &str = "Lebah";
pub const SCOOTERS: usize = 5;
const COLOURS: [[u8; 3]; SCOOTERS] = [[214, 214, 208], [176, 34, 38], [30, 32, 36], [44, 92, 148], [196, 158, 62]];
/// The one that Ibu Komang's son has left behind has stood in the sun for years. Another driver
/// has his own.
const FADED: [u8; 3] = [126, 148, 138];
const KADEKS: [u8; 3] = [38, 40, 44];
/// So many riders stand in front of the old cinema on its first night, one behind the other
/// and so far apart, in metres.
const RIDERS: usize = 6;
const APART: f32 = 1.45;
/// A long cream-coloured car from across the sea: one is supposed to look at it.
const BOBBY: (&str, [u8; 3]) = ("Harrow", [206, 196, 168]);
/// A small pickup that waits on the pier for fish.
const TRUCK: (&str, [u8; 3]) = ("Semut", [58, 92, 126]);
/// Pak Darma's is the same make, in the colour of his shop. He lends it with his loudspeakers.
const PICKUP: (&str, [u8; 3]) = ("Semut", [204, 176, 96]);
/// How far the lid of a boot opens, in radians.
const LID: f32 = 1.15;
/// Whatever the player has come with is put aside if it stands closer than this, in metres,
/// to where a scene is filmed.
const ROOM: f32 = 24.0;
/// How deep the wheels of a car are in the water while it floats, in metres, and how far its nose
/// dips while it goes under, in radians.
const DRAFT: f32 = 0.5;
const DIPS: f32 = 0.3;

/// Bobby's car on its way somewhere with nobody in it: where it began and which way it pointed
/// there, where it goes, and for how long.
struct Rolling {
    from: (Vec2, f32),
    to: Frame,
    time: f32,
    seconds: f32,
    ease: Ease,
}

/// Something that opens or shuts, or goes on or off.
#[derive(Clone, Copy, Debug, Default)]
struct Turning {
    now: f32,
    goal: f32,
    speed: f32,
}

impl Turning {
    fn change(&mut self, goal: f32, seconds: f32) {
        (self.goal, self.speed) = (goal, (goal - self.now).abs() / seconds.max(1e-3));
    }
}

#[derive(Default)]
pub struct Garage {
    /// Their keys, the one that he rents first.
    scooters: Vec<u32>,
    bobby: Option<u32>,
    /// Ibu Komang's, and that of somebody who only talks to him.
    komang: Option<u32>,
    lent: Option<u32>,
    truck: Option<u32>,
    pickup: Option<u32>,
    /// Those of the riders who bring guests to the old cinema.
    riders: Vec<u32>,
    boot: Turning,
    lamps: Turning,
    rolling: Option<Rolling>,
}

impl Garage {
    /// Puts everything where this part of the story needs it, once the ground is there.
    pub fn arrange(&mut self, part: Part, rented: bool, marks: &HashMap<String, Frame>, play: &mut Play) {
        self.scooters.retain(|it| play.has(*it));
        for it in [&mut self.bobby, &mut self.komang, &mut self.truck, &mut self.pickup] {
            it.take_if(|it| !play.has(*it));
        }
        match marks.get("harbour.truck").filter(|_| matches!(part, Part::Pier | Part::Rusli | Part::Crates | Part::Paid | Part::Lex)) {
            Some(place) => {
                self.truck = play.brings(self.truck, TRUCK, *place);
                self.truck.into_iter().for_each(|it| play.lock(it, true));
            }
            None => self.truck.take().into_iter().for_each(|it| play.take_away(it)),
        }
        let lent = match part {
            Part::Gadai | Part::Gently => marks.get("gadai.pickup"),
            it if it > Part::Gently && it < Part::Yosep => marks.get("utara.pickup"),
            _ => None,
        };
        match lent {
            Some(place) => {
                self.pickup = play.brings(self.pickup, PICKUP, *place);
                self.pickup.into_iter().for_each(|it| play.lock(it, part != Part::Gently));
            }
            None => self.pickup.take().into_iter().for_each(|it| play.take_away(it)),
        }
        self.take_back(play);
        self.riders.retain(|it| play.has(*it));
        let crowded = matches!(part, Part::Fuse | Part::Rice | Part::Nadia);
        if !crowded {
            self.riders.drain(..).for_each(|it| play.take_away(it));
        } else if let Some(first) = marks.get("utara.scooter").filter(|_| self.riders.is_empty()) {
            let places = (1..=RIDERS).map(|it| Frame { place: first.at(vec3(0.0, 0.0, APART * it as f32)), ..*first });
            self.riders = places.zip(COLOURS.into_iter().cycle()).filter_map(|(at, paint)| play.place(SCOOTER, at, paint)).collect();
            self.riders.clone().into_iter().for_each(|it| play.lock(it, true));
        }
        self.rolling = None;
        if part > Part::Sink {
            // It lies on the bottom of the sea.
            self.bobby.take().into_iter().for_each(|it| play.take_away(it));
        }
        let airport = matches!(part, Part::Gold | Part::Arrivals | Part::ToMerak | Part::Rental | Part::Bike | Part::Car);
        if airport && self.scooters.is_empty() {
            let places = (1..=COLOURS.len()).filter_map(|it| marks.get(&format!("airport.scooter.{it}")));
            self.scooters = places.zip(COLOURS).filter_map(|(it, paint)| play.place(SCOOTER, *it, paint)).collect();
        }
        // The one that he has paid for waits in the open, away from the others.
        if let Some((key, place)) = self.scooters.first().zip(marks.get("airport.rented")).filter(|_| rented && part == Part::ToMerak) {
            play.park(*key, *place);
        }
        for (index, key) in self.scooters.iter().enumerate() {
            // Nobody rides off on one that has not been paid for.
            play.lock(*key, !(rented && index == 0));
        }
        let home = match part {
            Part::Door | Part::Field | Part::After | Part::Road => Some("merak.car"),
            Part::Call | Part::North => Some("north.start"),
            Part::Harbour | Part::Window | Part::Hungry => Some("harbour.park"),
            // He has fetched it, if he has not come with it.
            Part::Komang | Part::Earn | Part::Supper | Part::Dark => Some("komang.car"),
            Part::Sink => Some("sinks.stop"),
            _ => None,
        };
        if let Some(home) = home.and_then(|it| marks.get(it)) {
            self.bobby = play.brings(self.bobby, BOBBY, *home);
            (self.boot, self.lamps) = (Turning::default(), Turning::default());
        }
        // It stands where he has left it for the scene before.
        let stands = match part {
            Part::Coffee => "harbour.park",
            Part::Gadai | Part::Gently => "gadai.scooter",
            it if it > Part::Coffee && it < Part::Yosep => "utara.scooter",
            _ => "komang.scooter",
        };
        if let Some(yard) = marks.get(stands).filter(|_| part >= Part::Window) {
            self.komang = play.brings(self.komang, (SCOOTER, FADED), *yard);
            // It is his as soon as he has the key.
            self.komang.into_iter().for_each(|it| play.lock(it, part < Part::Earn));
        }
        if part == Part::Door {
            self.put_aside(marks, play);
        }
        if let Some(key) = self.bobby {
            play.lock(key, matches!(part, Part::Door | Part::Field));
            if matches!(part, Part::Call | Part::North) {
                play.sit_in(key);
            }
        }
    }

    /// Whatever stands in front of the club goes a little further along the road.
    fn put_aside(&self, marks: &HashMap<String, Frame>, play: &mut Play) {
        let (Some(front), Some(stop)) = (marks.get("merak.front"), marks.get("merak.stop")) else { return };
        let near = play.cars.iter().filter(|it| Some(it.key) != self.bobby && it.now.0.distance(front.place) < ROOM);
        let near: Vec<u32> = near.map(|it| it.key).collect();
        for (index, key) in near.into_iter().enumerate() {
            let behind = Frame { place: stop.at(vec3(0.0, 0.0, -13.0 - 7.0 * index as f32)), ..*stop };
            play.park(key, behind);
        }
    }

    /// Somebody who talks to him has come on a scooter, and leaves again with it.
    pub fn lend(&mut self, at: Frame, play: &mut Play) {
        self.take_back(play);
        self.lent = play.place(SCOOTER, at, KADEKS);
        self.lent.into_iter().for_each(|it| play.lock(it, true));
    }

    pub fn take_back(&mut self, play: &mut Play) {
        self.lent.take().into_iter().for_each(|it| play.take_away(it));
    }

    /// Bobby's car.
    pub fn car(&self) -> Option<u32> {
        self.bobby
    }

    /// Whether the story needs the one with this number. Those never burn.
    pub fn needs(&self, key: u32) -> bool {
        let one = [self.bobby, self.komang, self.lent, self.truck, self.pickup];
        one.contains(&Some(key)) || self.scooters.contains(&key) || self.riders.contains(&key)
    }

    /// The scooter that Ibu Komang has given him.
    pub fn scooter(&self) -> Option<u32> {
        self.komang
    }

    /// The pickup that Pak Darma has lent him.
    pub fn pickup(&self) -> Option<u32> {
        self.pickup
    }

    /// What the story wants him to come with: that pickup while he has it, or else the scooter.
    pub fn lent(&self) -> Option<u32> {
        self.pickup.or(self.komang)
    }

    /// Its boot opens so far, or its lamps go on, in so many seconds.
    pub fn open(&mut self, share: f32, seconds: f32) {
        self.boot.change(share, seconds);
    }

    pub fn light(&mut self, share: f32, seconds: f32) {
        self.lamps.change(share, seconds);
    }

    /// Bobby's car stands there at once.
    pub fn stand(&mut self, at: Frame, play: &mut Play) {
        self.rolling = None;
        self.bobby.into_iter().for_each(|it| play.park(it, at));
    }

    /// It rolls there in a straight line and in so many seconds, over whatever ground lies on the
    /// way, and floats where the water is deep. A place below the water is where it sinks to.
    pub fn roll(&mut self, to: Frame, seconds: f32, ease: Ease, play: &Play) {
        let Some(car) = self.bobby.and_then(|key| play.cars.iter().find(|it| it.key == key)) else { return };
        self.rolling = Some(Rolling { from: (car.now.0.xz(), car.heading()), to, time: 0.0, seconds: seconds.max(1e-3), ease });
    }

    pub fn go_on(&mut self, play: &mut Play, seconds: f32) {
        for it in [&mut self.boot, &mut self.lamps] {
            it.now = approach(it.now, it.goal, it.speed * seconds);
        }
        if let (Some(rolling), Some(key)) = (&mut self.rolling, self.bobby) {
            rolling.time += seconds;
            // Where it has come to it stays, whatever would pull at it there.
            play.roll_on(key, rolling, rolling.ease.at((rolling.time / rolling.seconds).min(1.0)));
        }
        let Some(car) = self.bobby.and_then(|key| play.cars.iter_mut().find(|it| it.key == key)) else { return };
        car.lit = self.lamps.now;
        if self.boot.speed > 0.0
            && let Some(lid) = car.damage.parts.iter().position(|it| it.role == Role::Boot)
        {
            car.damage.states[lid].swing = LID * self.boot.now;
        }
    }
}

impl Play {
    fn has(&self, key: u32) -> bool {
        self.cars.iter().any(|it| it.key == key)
    }

    /// Puts a new one somewhere, by the end of its name.
    fn place(&mut self, name: &str, at: Frame, paint: [u8; 3]) -> Option<u32> {
        let make = self.makes.iter().position(|it| it.kind.name.ends_with(name))?;
        let ground = self.surface_below(at.place + Vec3::Y * 1.5).unwrap_or(at.place);
        Some(self.put(make, ground, at.heading(), paint))
    }

    /// Puts one where it belongs that is there already, or else a new one.
    fn brings(&mut self, key: Option<u32>, (name, paint): (&str, [u8; 3]), home: Frame) -> Option<u32> {
        if let Some(key) = key {
            self.park(key, home);
            return Some(key);
        }
        self.place(name, home, paint)
    }

    /// Whether somebody on foot stands at a scooter that is locked, and at nothing else that
    /// they could take.
    pub(crate) fn is_at_locked_scooter(&self) -> bool {
        let feet = self.person.feet + Vec3::Y * 0.5;
        let locked = |it: &crate::car::Car| it.locked && !it.fire.is_lost() && it.kind.class == Class::Scooter && it.now.0.distance(feet) < 2.6;
        self.driving.is_none() && self.boarding.is_none() && self.within_reach().is_none() && self.cars.iter().any(locked)
    }

    /// Nobody gets into it.
    fn lock(&mut self, key: u32, locked: bool) {
        self.cars.iter_mut().filter(|it| it.key == key).for_each(|it| it.locked = locked);
    }

    /// Puts one somewhere else, where it stands still on its wheels.
    pub(super) fn park(&mut self, key: u32, at: Frame) {
        let ground = self.surface_below(at.place + Vec3::Y * 1.5).unwrap_or(at.place);
        let Some(car) = self.cars.iter_mut().find(|it| it.key == key) else { return };
        let place = ground + Vec3::Y * (car.kind.ride() + 0.04);
        let turn = Quat::from_rotation_y(PI - at.heading());
        if let Some(body) = self.around.world.bodies.get_mut(car.body) {
            body.set_enabled(true);
            body.set_position(pose(place, turn), true);
            body.set_linvel(to_physics(Vec3::ZERO), true);
            body.set_angvel(to_physics(Vec3::ZERO), true);
        }
        car.now = (place, turn);
        car.before = car.now;
        self.drawn.remove(&key);
    }

    /// The same on the ground at a place, facing a heading.
    pub(crate) fn park_at(&mut self, key: u32, ground: Vec3, heading: f32) {
        self.park(key, Frame::standing(ground, heading));
    }

    /// Holds a car where it has rolled to after a share of its way.
    fn roll_on(&mut self, key: u32, rolling: &Rolling, share: f32) {
        let Some(index) = self.cars.iter().position(|it| it.key == key) else { return };
        let (kind, above) = (self.cars[index].kind, self.cars[index].now.0.y + 3.0);
        let (from, began) = rolling.from;
        let at = from.lerp(rolling.to.place.xz(), share);
        let heading = began + turn_between(began, rolling.to.heading()) * share;
        let ahead = way_of(heading).xz();
        let land = &self.around.land;
        // Each axle stands on the ground, or as deep in the water as something does that floats.
        let axle = |along: f32| {
            let place = at + along * ahead;
            let ground = self.surface_below(vec3(place.x, above, place.y)).map_or_else(|| land.ground(place), |it| it.y);
            ground.max(land.water(place).map_or(f32::MIN, |level| level - DRAFT))
        };
        let half = 0.5 * kind.wheelbase();
        let (front, back) = (axle(half), axle(-half));
        let (mut high, mut pitch) = (0.5 * (front + back), (back - front).atan2(2.0 * half));
        if land.water(rolling.to.place.xz()).is_some_and(|level| rolling.to.place.y < level - 2.0 * DRAFT) {
            // It goes under, nose first.
            high += (rolling.to.place.y - high) * share;
            pitch += DIPS * (PI * share).sin();
        }
        let place = vec3(at.x, high + kind.ride() + 0.04, at.y);
        let turn = Quat::from_rotation_y(PI - heading) * Quat::from_rotation_x(pitch);
        let car = &mut self.cars[index];
        if let Some(body) = self.around.world.bodies.get_mut(car.body) {
            body.set_enabled(true);
            body.set_position(pose(place, turn), true);
            body.set_linvel(to_physics(Vec3::ZERO), true);
            body.set_angvel(to_physics(Vec3::ZERO), true);
        }
        car.now = (place, turn);
    }

    /// He sits at its wheel at once.
    pub(super) fn sit_in(&mut self, key: u32) {
        let Some(index) = self.cars.iter().position(|it| it.key == key) else { return };
        let heading = self.cars[index].heading();
        self.boarding = None;
        self.driving = Some(index);
        self.follow.aim = vec2(heading, -0.2);
    }

    /// Takes a car away for good.
    pub(crate) fn take_away(&mut self, key: u32) {
        let Some(index) = self.cars.iter().position(|it| it.key == key) else { return };
        let car = self.cars.remove(index);
        self.around.world.remove_body(car.body);
        self.driving = self.driving.filter(|it| *it != index).map(|it| if it > index { it - 1 } else { it });
        self.boarding.take_if(|it| it.key == key);
    }

    /// Cars that somebody has left far behind wait there until there is ground below them
    /// again. Returns which ones are there.
    pub(crate) fn hold_up(&mut self) -> Vec<bool> {
        let around = &mut self.around;
        self.cars
            .iter()
            .enumerate()
            .map(|(index, car)| {
                let waits = around.world.bodies.get(car.body).is_some_and(|it| !it.is_enabled());
                // Below a helicopter there may be the roof of a house, or its pad, that takes longer.
                let firm = !waits || car.kind.class != Class::Aircraft || around.is_ready(car.now.0);
                let there = Some(index) == self.driving && !self.hangs || around.carries(car.now.0) && firm;
                if let Some(body) = around.world.bodies.get_mut(car.body).filter(|it| it.is_enabled() != there) {
                    body.set_enabled(there);
                    if there {
                        // Not a jolt of all that it has missed.
                        body.set_linvel(to_physics(Vec3::ZERO), true);
                        body.set_angvel(to_physics(Vec3::ZERO), true);
                    }
                }
                there
            })
            .collect()
    }
}
