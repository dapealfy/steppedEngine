//! What one hears in Play, as plain numbers: the sea, the wind, woods, fields,
//! rivers and towns around the player, animals, their own steps, and the car.
//! Playing it is up to others.

mod arms;
mod breakers;
mod crashes;
mod fires;
mod gearbox;
mod hired;
mod patrols;
mod survey;
mod tune;

use std::f32::consts::PI;

use glam::{Vec2, Vec3, Vec3Swizzles, vec2};
use rapier3d::prelude::*;
use studio_assets::cars::Class;
use studio_core::{Pavement, Sun, Wind, wind};

use crate::car::{Car, Pedals};
use crate::crowd::Said;
use crate::land::{Land, Obstacle, Surroundings, kind};
use crate::math::{from_physics, smoothing, to_physics, way_of};
use crate::person::Person;
use crate::radio::Aired;
use crate::story::Tale;
use crate::{Play, View, water};

use gearbox::Gearbox;
use survey::{Bed, Hour, Nature, Sum, Sums, survey};

pub use survey::Rice;
pub use tune::Beat;
use tune::Tune;

/// How a sound reaches the ears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placing {
    /// In decibels, compared to how loud every sound lies in the library.
    pub level: f32,
    /// From -1 for the left to 1 for the right.
    pub side: f32,
    /// From 0 for a spot to 1 for what is all around.
    pub width: f32,
    /// What lies above so many hertz is lost on the way.
    pub clear: f32,
    /// How much faster than recorded.
    pub pitch: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Noise {
    /// Its own for every short sound, and always the same for one that goes on.
    pub key: u64,
    /// Its name in the library.
    pub sound: &'static str,
    pub placing: Placing,
}

/// Somebody says something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spoken {
    /// The same for as long as they say it.
    pub key: u64,
    /// The number of the line in the library of voices.
    pub line: usize,
    pub placing: Placing,
}

/// What the car that the player drives does, as far as one hears it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarNoise {
    pub placing: Placing,
    /// From 0 for an engine that is off to 1.
    pub runs: f32,
    /// Turns of the engine a minute, and how hard it pulls, from 0 to 1.
    pub revs: f32,
    pub load: f32,
    /// Metres a second.
    pub speed: f32,
    /// Its wheels on the ground, how rough that is, and how much they slide, all
    /// from 0 to 1.
    pub rolls: f32,
    pub rough: f32,
    pub slides: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Heard {
    pub noises: Vec<Noise>,
    pub voices: Vec<Spoken>,
    pub car: Option<CarNoise>,
    /// Voices, music and sounds of the story.
    pub tales: Vec<Tale>,
    /// What the radio plays.
    pub radio: Option<Aired>,
}

/// Short sounds, by their names in the library.
const SHORT: [&str; 14] = [
    "step_hard",
    "step_sand",
    "step_grass",
    "step_leaves",
    "plop",
    "splash",
    "wash",
    "door",
    "starter",
    "stopping",
    "rooster",
    "tokay",
    "cast",
    "toll_open",
];

/// He winds in his line.
const REEL: &str = "reel";

/// The blow with which the word comes that says that it is over with him.
pub(crate) const TOLL: &str = "toll";

/// The horns of a car and of a scooter.
const HORNS: [&str; 2] = ["horn_car", "horn_bike"];

/// The names of all sounds that Play may ask for from the library. The noise between two stations of the radio is
/// made instead.
pub fn sound_names() -> impl Iterator<Item = &'static str> {
    let short = SHORT.into_iter().chain(crashes::SHORT).chain(fires::SHORT).chain(arms::SHORT).chain([patrols::SHOT, patrols::BOOM, TOLL]);
    let police = patrols::SIRENS.into_iter().chain(patrols::ROTORS);
    let traffic = hired::MOTORS.into_iter().flatten().chain(HORNS);
    let long = [crashes::SCRAPE, fires::BURNS, tune::SOUND, REEL].into_iter().chain(police).chain(traffic);
    Bed::ALL.into_iter().map(|it| it.sound().0).chain(short).chain(long)
}

/// Seconds between two looks around.
const LOOK: f32 = 0.25;
/// Quieter than this, in decibels, nobody would notice it.
const FAINT: f32 = -45.0;
/// Nothing is lost on the way.
const CLEAR: f32 = 20_000.0;

/// How loud a voice is close by in decibels, for a chat and for a scream, and so many metres
/// away it has lost half of its power.
const VOICE: [f32; 2] = [4.0, 15.0];
const CARRIES: [f32; 2] = [4.0, 9.0];
/// Above so many decibels, music makes people raise their voices.
const LOUD: f32 = 6.0;
/// What is left of a voice behind the windows of a car, in decibels and up to so many hertz.
const WINDOWS: (f32, f32) = (-7.0, 2200.0);

/// Something short that is heard from its place: an animal that calls, or a crash.
struct Call {
    key: u64,
    sound: &'static str,
    place: Vec3,
    level: f32,
    clear: f32,
    pitch: f32,
    /// Seconds until it is over.
    left: f32,
    /// Neither the car nor a tunnel is between it and the player.
    near: bool,
}

/// What the ears know from one moment to the next.
pub struct Hearing {
    /// What the driver does.
    pub pedals: Pedals,
    pub horn: bool,
    nature: Nature,
    tune: Tune,
    now: Sums,
    goal: Sums,
    /// Seconds since Play began, and until the next look around.
    clock: f32,
    rest: f32,
    /// How far inside a tunnel the ears are, from 0 to 1.
    inside: f32,
    fresh: Vec<(&'static str, Placing)>,
    calls: Vec<Call>,
    /// Seconds until the next of them.
    rooster: f32,
    tokay: f32,
    /// How many short sounds there were.
    count: u64,
    luck: u32,
    /// Whether the player sat in a car, for how long that has been so, and how
    /// fast the car was.
    drove: bool,
    since: f32,
    velocity: Vec3,
    gearbox: Gearbox,
    load: f32,
    rough: f32,
    slides: f32,
    /// Seconds until the next splash and the next bump may be heard.
    calm: f32,
    firm: f32,
    blows: crashes::Blows,
    motors: [[hired::Motor; 2]; 2],
    bangs: fires::Bangs,
    breakers: breakers::Breakers,
    shots: patrols::Shots,
    /// Whether the engine of the car could run.
    whole: bool,
}

/// What everybody says who is close enough, for somebody who looks along `ahead`, and maybe sits in
/// a car. `outside` is what walls and speed leave of whatever is further away, and guests of the
/// club speak louder by `raised` decibels.
fn voices(play: &Play, eye: Vec3, ahead: Vec2, rides: bool, raised: f32, outside: impl Fn(Placing) -> Placing) -> impl Iterator<Item = Spoken> {
    play.streets.iter().flat_map(|it| it.said()).chain(play.pocket.says()).chain(play.chauffeur_says()).map(move |said| {
        let between = |it: [f32; 2]| it[0] + (it[1] - it[0]) * said.loud;
        let metres = said.place.distance(eye);
        let half = between(CARRIES) * between(CARRIES);
        let mut sum = Sum::default();
        sum.add(vec2(said.place.x - eye.x, said.place.z - eye.z), metres, half / (metres * metres + half));
        let mut placing = Placing { pitch: said.pitch, ..sum.placing(between(VOICE), ahead) };
        let between = if said.drives_him { 0 } else { usize::from(rides) + usize::from(said.inside) };
        for _ in 0..between {
            (placing.level, placing.clear) = (placing.level + WINDOWS.0, placing.clear.min(WINDOWS.1));
        }
        let placing = match said {
            Said { at_club: true, .. } => Placing { level: placing.level + raised, ..placing },
            Said { drives_him: true, .. } => placing,
            _ => outside(placing),
        };
        Spoken { key: said.key, line: said.line, placing }
    })
}

impl Hearing {
    pub fn new(land: &Land) -> Self {
        Self {
            pedals: Pedals::default(),
            horn: false,
            nature: Nature::of(land),
            tune: Tune::default(),
            now: Sums::default(),
            goal: Sums::default(),
            clock: 0.0,
            rest: 0.0,
            inside: 0.0,
            fresh: Vec::new(),
            calls: Vec::new(),
            rooster: 6.0,
            tokay: 9.0,
            count: 0,
            luck: 0,
            drove: false,
            since: 0.0,
            velocity: Vec3::ZERO,
            gearbox: Gearbox::default(),
            load: 0.0,
            rough: 0.0,
            slides: 0.0,
            calm: 0.0,
            firm: 0.0,
            blows: crashes::Blows::default(),
            motors: Default::default(),
            bangs: fires::Bangs::default(),
            breakers: breakers::Breakers::default(),
            shots: patrols::Shots::default(),
            whole: true,
        }
    }

    pub fn set_trees(&mut self, obstacles: &[Obstacle]) {
        self.nature.set_trees(obstacles);
    }

    /// A number from -1 to 1.
    fn luck(&mut self) -> f32 {
        self.luck = self.luck.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.luck >> 8) as f32 / 8_388_608.0 - 1.0
    }

    /// Something short, right where the player is. No two sound quite the same.
    fn add(&mut self, sound: &'static str, level: f32) {
        self.add_as(sound, level, CLEAR, 1.0);
    }

    fn add_as(&mut self, sound: &'static str, level: f32, clear: f32, pitch: f32) {
        let (level, pitch) = (level + 1.5 * self.luck(), pitch * (1.0 + 0.05 * self.luck()));
        let side = 0.05 * self.luck();
        self.fresh.push((sound, Placing { level, side, width: 0.0, clear, pitch }));
    }

    /// Steps, after one step of the physics. `before` is how the legs stood, how
    /// fast the person was, and whether they stood on the ground.
    pub fn walk(&mut self, around: &Surroundings, person: &Person, before: (f32, Vec3, bool), time: f32) {
        let (stride, velocity, stood) = before;
        let lands = !stood && person.grounded && velocity.y < -1.5;
        let steps = person.grounded && person.pace > 0.4 && foot_down(stride, person.stride);
        if !lands && !steps {
            return;
        }
        let harder = if lands { (-velocity.y).min(8.0) } else { 1.3 * (person.pace - 1.6).max(0.0) };
        let level = -1.0 + harder;
        let wet = !person.dry && water::surface(&around.land, person.feet, time).is_some_and(|it| it - person.feet.y > 0.02);
        if wet {
            self.add("plop", level + 1.0);
            return;
        }
        let ground = if person.dry { "step_hard" } else { self.underfoot(around, person.feet) };
        if ground == "step_hard" {
            self.add(ground, level - 2.0);
        } else {
            self.add(ground, level);
            // The foot itself, on soft ground.
            self.add_as("step_hard", level - 14.0, 260.0, 1.0);
        }
    }

    /// A foot of his comes down on top of something that he climbs, or on a car or a boat.
    pub fn steps_up(&mut self, hollow: bool) {
        self.add("step_hard", if hollow { 2.0 } else { 0.5 });
        if hollow {
            self.add_as("step_hard", 0.0, 900.0, 0.55);
        }
    }

    /// The player falls into deep water at so many metres a second: the splash, and what comes down
    /// again and closes above him.
    pub fn plunge(&mut self, falls: f32) {
        let hard = (falls / 6.0).min(1.3);
        self.add_as("splash", 8.0 * hard, CLEAR, 0.82);
        self.add_as("wash", 8.0 * hard - 8.0, 6000.0, 1.15);
    }

    /// A hand or a foot of the player hits the water with so many metres a second as he swims.
    pub fn stroke(&mut self, force: f32) {
        self.add_as("plop", 2.5 * force.min(4.0) - 10.0, 4200.0, 0.78);
    }

    /// His arms pull through the water below its surface.
    pub fn pull(&mut self) {
        self.add_as("wash", -17.0, 2600.0, 1.3);
    }

    /// His rod whips through the air, and the line runs off.
    pub fn casts(&mut self) {
        self.add("cast", -8.0);
    }

    /// Somebody hits somebody else there, so hard, from 0 to 1.
    pub fn punches(&mut self, at: Vec3, hard: f32) {
        self.call_near("punch", at, 1.0 + 6.0 * hard, CLEAR, 1.06 - 0.14 * hard, 0.5);
    }

    /// The toll gate there has taken his money, and opens.
    pub fn takes_toll(&mut self, at: Vec3) {
        self.call_near("toll_open", at, 0.0, CLEAR, 1.0, 1.6);
    }

    /// Something small falls into the water over there, or beats it.
    pub fn drips(&mut self, place: Vec3, level: f32, pitch: f32) {
        self.call_near("plop", place, level, CLEAR, pitch, 1.5);
    }

    /// Whether rice grows at a place, as far as that is known.
    pub fn grows_rice(&self, land: &Land, place: Vec2) -> bool {
        let Some(rice) = &self.nature.rice else { return false };
        let size = land.heights.size();
        let square = ((place + 0.5 * size) / size * rice.0 as f32).floor();
        square.min_element() >= 0.0 && square.max_element() < rice.0 as f32 && rice.1[square.y as usize * rice.0 + square.x as usize]
    }

    fn underfoot(&self, around: &Surroundings, feet: Vec3) -> &'static str {
        let ray = Ray::new(to_physics(feet + Vec3::Y * 0.5), Vector::new(0.0, -1.0, 0.0));
        let filter = QueryFilter::only_fixed().exclude_sensors();
        let below = around.world.cast_ray(&ray, 2.0, true, filter);
        let below = below.and_then(|(it, _)| around.world.colliders.get(it));
        let land = &around.land;
        let at = vec2(feet.x, feet.z);
        let paved = land.roads.at(at).is_some_and(|near| {
            let beside = land.roads.ways[near.way].pavement != Pavement::None;
            near.edge < if beside { 1.75 } else { 0.0 }
        });
        if paved || below.is_some_and(|it| it.user_data != kind::GROUND) {
            return "step_hard";
        }
        let level = land.heights.rise(at.x, at.y).length() < 0.45;
        if level && land.sea.is_some_and(|sea| feet.y - sea < 4.0) {
            "step_sand"
        } else if self.nature.trees.iter().any(|it| it.foot.distance(feet) < 7.0) {
            "step_leaves"
        } else {
            "step_grass"
        }
    }

    fn hear(&mut self, play: &Play, seconds: f32, sun: Sun) -> Heard {
        let land = &play.around.land;
        let View { eye, heading, .. } = play.view();
        let ahead = way_of(heading);
        let ahead = vec2(ahead.x, ahead.z);
        let hour = Hour::of(sun);
        self.clock += seconds;
        self.rest -= seconds;
        if self.rest <= 0.0 {
            self.rest = LOOK;
            self.goal = survey(land, eye, &self.nature, hour, self.clock);
            self.tune.look(land, eye);
        }
        self.now.follow(&self.goal, smoothing(seconds, 0.7));
        let inside = f32::from(land.roads.tunnel_at(eye).is_some());
        self.inside += (inside - self.inside) * smoothing(seconds, 0.4);

        let car = play.driving.and_then(|index| play.cars.get(index));
        if play.started {
            self.animals(eye, hour, seconds);
            self.crashes(seconds);
            self.bangs(eye, seconds);
            self.notice(play, car, seconds);
        }
        let car = car.map(|car| self.drive(play, car, (eye, ahead), seconds));
        // In a fast car, its own noise covers most of the rest.
        let speed = car.map_or(0.0, |it| it.speed);
        let rides = car.is_some();
        let car = car.or_else(|| self.hired(play, eye, ahead, seconds)).or_else(|| self.races_by(play, eye, ahead, seconds));
        let burning = self.burning(play, (eye, ahead), Bed::ALL.len() as u64 + 1, seconds);
        let patrols = self.patrols(play, (eye, ahead), seconds);
        let motors = self.motors(play, (eye, ahead), seconds);
        let breakers = self.breakers(play, (eye, ahead), seconds);
        let (music, kept) = self.tune.hear(eye, ahead, seconds);
        // The higher somebody flies above the ground, the less of it they hear.
        let above = eye.y - land.heights.height(eye.x, eye.z).max(land.sea.unwrap_or(f32::MIN));
        let covered = 7.0 * (speed / 30.0).min(1.0) + 14.0 * self.inside + 22.0 * kept + 12.0 * ((above - 15.0) / 80.0).clamp(0.0, 1.0);
        let outside = |placing: Placing| Placing {
            level: placing.level - covered,
            clear: placing.clear * (1.0 - 0.85 * self.inside) * (1.0 - 0.85 * kept),
            ..placing
        };

        let gust = gust(&play.wind(), vec2(eye.x, eye.z));
        // Whoever wants to be understood in there has to speak up.
        let raised = music.map_or(0.0, |it| 0.6 * (it.placing.level - LOUD).clamp(0.0, 10.0));
        let mut noises: Vec<Noise> = music.into_iter().collect();
        for bed in Bed::ALL {
            let (sound, level) = bed.sound();
            let gusts = match bed {
                Bed::Wind | Bed::Rattle => 14.0 * gust,
                Bed::Trees | Bed::Palms => 22.0 * gust,
                _ => 0.0,
            };
            let placing = outside(self.now[bed].placing(level + gusts, ahead));
            if placing.level > FAINT {
                noises.push(Noise { key: bed as u64, sound, placing });
            }
        }
        // They take the place of a fall or a brook that is further away.
        for noise in breakers.into_iter().flatten() {
            let noise = Noise { placing: outside(noise.placing), ..noise };
            if noises.iter().all(|it| it.sound != noise.sound || it.placing.level < noise.placing.level) {
                noises.retain(|it| it.sound != noise.sound);
                noises.push(noise);
            }
        }
        for call in &self.calls {
            let mut sum = Sum::default();
            let metres = call.place.distance(eye);
            let offset = vec2(call.place.x - eye.x, call.place.z - eye.z);
            sum.add(offset, metres, 225.0 / (metres * metres + 225.0));
            let placing = sum.placing(call.level, ahead);
            let placing = if call.near { placing } else { outside(placing) };
            let placing = Placing { pitch: call.pitch, clear: placing.clear.min(call.clear), ..placing };
            noises.push(Noise { key: call.key, sound: call.sound, placing });
        }
        // Made sounds have one voice per kind, so retain the loudest horn of each kind.
        let mut horns: [Option<Noise>; 2] = [None, None];
        for (place, bike) in play.traffic.iter().flat_map(|traffic| traffic.horns()) {
            let metres = place.distance(eye);
            let mut sum = Sum::default();
            sum.add(vec2(place.x - eye.x, place.z - eye.z), metres, 225.0 / (metres * metres + 225.0));
            let placing = outside(sum.placing(5.0, ahead));
            let index = usize::from(bike);
            if placing.level > FAINT && horns[index].is_none_or(|old| old.placing.level < placing.level) {
                horns[index] = Some(Noise { key: 800 + index as u64, sound: HORNS[index], placing });
            }
        }
        if self.horn {
            if let Some(car) = play.driving.and_then(|index| play.cars.get(index)) {
                let bike = car.kind.class == Class::Scooter;
                if matches!(car.kind.class, Class::Car | Class::Scooter) {
                    let index = usize::from(bike);
                    horns[index] = Some(Noise { key: 800 + index as u64, sound: HORNS[index], placing: Placing { level: 2.0, side: 0.0, width: 0.0, clear: CLEAR, pitch: 1.0 } });
                }
            }
        }
        noises.extend(horns.into_iter().flatten());
        noises.extend(motors.into_iter().map(|it| Noise { placing: outside(it.placing), ..it }));
        if play.winds_in() {
            noises.push(Noise { key: 0, sound: REEL, placing: Placing { level: -13.0, side: -0.1, width: 0.1, clear: CLEAR, pitch: 1.0 } });
        }
        noises.extend(self.scraping(eye, ahead, Bed::ALL.len() as u64));
        noises.extend(burning);
        noises.extend(patrols);
        let voices = voices(play, eye, ahead, rides, raised, outside).filter(|it| it.placing.level > FAINT).collect();
        // What he does is loud in his own ears, and not so loud for a camera far away.
        let away = play.watched.map(|it| {
            let (offset, mut sum) = (play.person.feet + Vec3::Y - it.eye, Sum::default());
            sum.add(vec2(offset.x, offset.z), offset.length(), 2.9 / offset.length_squared().max(2.9));
            sum
        });
        for (sound, placing) in std::mem::take(&mut self.fresh) {
            let placing = away.as_ref().map_or(placing, |it| {
                let far = it.placing(placing.level, ahead);
                Placing { pitch: placing.pitch, clear: placing.clear.min(far.clear), ..far }
            });
            self.count += 1;
            noises.push(Noise { key: FIRST + self.count, sound, placing });
        }
        Heard { noises, voices, car, ..Heard::default() }
    }

    /// Roosters in the yards by day, and geckos at night.
    fn animals(&mut self, eye: Vec3, hour: Hour, seconds: f32) {
        self.calls.retain_mut(|it| {
            it.left -= seconds;
            it.left > 0.0
        });
        let here = vec2(eye.x, eye.z);
        self.rooster -= seconds;
        if self.rooster <= 0.0 {
            // They crow all day, and most of all in the morning.
            self.rooster = if hour.morning { 13.0 } else { 26.0 } * (1.0 + 0.6 * self.luck());
            let yards = |it: &&Vec2| (20.0..230.0).contains(&it.distance(here));
            let count = self.nature.homes.iter().filter(yards).count();
            let pick = self.pick(count);
            let yard = self.nature.homes.iter().filter(yards).nth(pick).copied();
            if let Some(yard) = yard.filter(|_| hour.day > 0.2) {
                self.call("rooster", yard.extend(eye.y).xzy(), 7.0, 2.4);
            }
        }
        self.tokay -= seconds;
        if self.tokay <= 0.0 {
            self.tokay = 60.0 * (1.0 + 0.4 * self.luck());
            let trees = |it: &&survey::Tree| (5.0..60.0).contains(&it.foot.distance(eye));
            let count = self.nature.trees.iter().filter(trees).count();
            let pick = self.pick(count);
            let tree = self.nature.trees.iter().filter(trees).nth(pick).map(|it| it.foot);
            if let Some(foot) = tree.filter(|_| hour.day < 0.5) {
                self.call("tokay", foot + Vec3::Y * 3.0, 3.0, 21.0);
            }
        }
    }

    /// One of so many.
    fn pick(&mut self, count: usize) -> usize {
        (0.999 * self.luck().abs() * count as f32) as usize
    }

    fn call(&mut self, sound: &'static str, place: Vec3, level: f32, left: f32) {
        self.count += 1;
        let pitch = 1.0 + 0.06 * self.luck();
        self.calls.push(Call { key: FIRST + self.count, sound, place, level, clear: CLEAR, pitch, left, near: false });
    }

    /// The same for what happens right around the player.
    fn call_near(&mut self, sound: &'static str, place: Vec3, level: f32, clear: f32, pitch: f32, left: f32) {
        self.count += 1;
        let (level, pitch) = (level + 0.8 * self.luck(), pitch * (1.0 + 0.05 * self.luck()));
        self.calls.push(Call { key: FIRST + self.count, sound, place, level, clear, pitch, left, near: true });
    }

    /// Doors, splashes and bumps.
    fn notice(&mut self, play: &Play, car: Option<&Car>, seconds: f32) {
        if car.is_some() != self.drove {
            (self.drove, self.since) = (car.is_some(), 0.0);
            self.add("door", 0.0);
            if !self.drove && self.whole {
                self.add("stopping", -5.0);
            }
            self.whole = true;
        }
        let before = self.since;
        self.since += seconds;
        self.calm -= seconds;
        self.firm -= seconds;
        let Some(car) = car else { return };
        if car.kind.class == Class::Aircraft {
            // What one hears of its turbine and its blades goes on after he has left it.
            self.whole = false;
        } else if before < STARTS && self.since >= STARTS {
            self.add("starter", -3.0);
        }
        if self.whole && car.damage.engine <= 0.0 {
            self.whole = false;
            if self.since > STARTS + 0.5 {
                self.add_as("stopping", -1.0, CLEAR, 0.85);
            }
        }
        let drops = play.splasher.drops();
        if drops > 12 && self.calm <= 0.0 {
            self.calm = 0.5;
            let level = (-6.0 + 0.06 * drops as f32).min(4.0);
            self.add(if drops > 90 { "splash" } else { "wash" }, level);
        }
        // Whatever stops it faster than its brakes is a bump.
        let velocity = velocity_of(play, car);
        let bump = (velocity - self.velocity).length() - 14.0 * seconds;
        self.velocity = velocity;
        if bump > 1.6 && self.since > 1.0 && self.firm <= 0.0 && car.soaked.share() == 0.0 {
            self.firm = 0.25;
            let level = (-5.0 + 2.2 * bump).min(9.0);
            self.add_as("door", level, 4000.0, 0.8);
            self.add_as("step_hard", level + 5.0, 4000.0, 0.55);
        }
    }

    /// How rough the ground is below his wheels, by how fast they roll over it, and how much they slide, from 0 to 1.
    pub(crate) fn wheels(&self) -> (f32, f32) {
        (self.rough * (self.velocity.length() / 16.0).min(1.0), self.slides)
    }

    fn drive(&mut self, play: &Play, car: &Car, (eye, ahead): (Vec3, Vec2), seconds: f32) -> CarNoise {
        let speed = car.speed.abs();
        let throttle = if car.in_reverse() { self.pedals.brake } else { self.pedals.throttle };
        let fast = (speed / car.kind.top).min(1.0);
        let (revs, pull) = match car.kind.class {
            Class::Car => self.gearbox.turn(speed, throttle, seconds),
            // Neither a scooter nor a propeller has gears.
            Class::Scooter => (self.gearbox.approach(1500.0 + 2500.0 * throttle + 1900.0 * fast, seconds), 0.7),
            Class::Boat | Class::Aircraft => (self.gearbox.approach(950.0 + 1500.0 * throttle + 3300.0 * fast, seconds), 1.0),
        };
        self.load += (throttle * pull - self.load) * smoothing(seconds, 0.08);
        let afloat = car.kind.class == Class::Boat;
        // The hull of a boat hisses over the water, as tyres do over a road.
        let rolls = if afloat { 0.75 * fast } else { car.contact().iter().filter(|it| it.0).count() as f32 / 4.0 };
        let at = vec2(car.now.0.x, car.now.0.z);
        let on_ground = car.grounds().into_iter().flatten().any(|it| {
            play.around.world.colliders.get(it).is_some_and(|it| it.user_data == kind::GROUND)
        });
        let rough = on_ground && play.around.land.roads.at(at).is_none_or(|near| near.edge > 0.3);
        self.rough += (f32::from(rough) - self.rough) * smoothing(seconds, 0.15);
        let aside = velocity_of(play, car).dot(car.now.1 * Vec3::X).abs();
        let locked = if self.pedals.handbrake { 0.7 * ((speed - 4.0) / 5.0).clamp(0.0, 1.0) } else { 0.0 };
        let slides = if afloat { 0.0 } else { rolls * ((aside - 1.8) / 4.0).clamp(0.0, 1.0).max(locked) };
        self.slides += (slides - self.slides) * smoothing(seconds, 0.06);
        let clear = if car.soaked.share() > 0.3 { 700.0 } else { CLEAR };
        // A broken engine is silent, and one that is nearly broken stutters.
        let silent = car.damage.engine <= 0.0 || car.kind.class == Class::Aircraft;
        let beats = if silent { 0.0 } else if car.damage.misses() { 0.3 } else { 1.0 };
        let near = Placing { level: 0.0, side: 0.0, width: 0.6, clear: CLEAR, pitch: 1.0 };
        let placing = if play.is_cinematic() { hired::filmed(car.now.0 - eye, ahead) } else { near };
        CarNoise {
            placing: Placing { clear: placing.clear.min(clear), ..placing },
            runs: beats * ((self.since - STARTS - 0.5) / 0.4).clamp(0.0, 1.0),
            revs,
            load: beats * self.load,
            speed,
            rolls,
            rough: self.rough,
            slides: self.slides,
        }
    }
}

/// The keys of short sounds come after those of all that go on.
const FIRST: u64 = 1000;
/// Seconds from the door to the starter.
const STARTS: f32 = 0.55;

impl Play {
    /// What is to be heard now, `seconds` after the last time. Call it once in
    /// every frame, before [`Play::shown`].
    /// Hold or release the horn of the vehicle being driven.
    pub fn horn(&mut self, held: bool) {
        if let Some(hearing) = &mut self.hearing { hearing.horn = held; }
    }

    pub fn hear(&mut self, seconds: f32, sun: Sun) -> Heard {
        // It looks at everything else, so it steps aside for a moment.
        let mut hearing = self.hearing.take().expect("nobody else takes it");
        let mut heard = hearing.hear(self, seconds, sun);
        self.hearing = Some(hearing);
        let view = self.view();
        if let Some(story) = &mut self.story {
            story.mix(&mut heard, &view);
        }
        self.pocket.mix(&mut heard, &view);
        self.hear_talk(&mut heard, &view);
        self.hear_dealer(&mut heard, &view);
        self.hear_show(&mut heard, &view);
        self.radio.mix(&mut heard);
        heard
    }

    /// Tells it how far the music of the club has got, in seconds, if one hears it.
    pub fn hear_music(&mut self, played: Option<f32>) {
        self.beat.hear(played);
    }

    /// Beats of that music, which its lamps and its guests follow.
    pub fn beat(&self) -> f32 {
        self.beat.count()
    }

    /// Tells it where rice grows, as soon as that is known.
    pub fn set_rice(&mut self, rice: Option<Rice>) {
        if let Some(hearing) = &mut self.hearing {
            hearing.nature.rice = rice;
        }
    }
}

fn velocity_of(play: &Play, car: &Car) -> Vec3 {
    play.around.world.bodies.get(car.body).map_or(Vec3::ZERO, |it| from_physics(it.linvel()))
}

/// Whether one of the feet comes down between two moments of a stride: where its
/// leg has swung ahead as far as it goes.
fn foot_down(before: f32, after: f32) -> bool {
    [0.0, PI].iter().any(|phase| (before + phase).cos() > 0.0 && (after + phase).cos() <= 0.0)
}

/// How much louder the wind is at a place than the usual breeze: 0 for that, and some tenths more or
/// less in its gusts and lulls.
fn gust(wind: &Wind, place: Vec2) -> f32 {
    (wind.here(place) / wind::USUAL).log10()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn both_feet_come_down_once_in_a_stride() {
        let steps = 1000;
        let stride = |step: usize| 10.0 * 2.0 * PI * step as f32 / steps as f32 + 0.3;
        let down = (0..steps).filter(|&step| foot_down(stride(step), stride(step + 1))).count();
        assert_eq!(down, 20);
        assert!(!foot_down(1.0, 1.0), "somebody who stands makes no steps");
    }

    #[test]
    fn every_sound_has_a_name_of_its_own() {
        let names: Vec<_> = sound_names().collect();
        assert_eq!(names.iter().collect::<HashSet<_>>().len(), names.len());
        assert!(Bed::ALL.iter().enumerate().all(|(index, bed)| *bed as usize == index));
    }

    #[test]
    fn gusts_come_and_go() {
        let gusts: Vec<f32> = (0..3000).map(|it| gust(&Wind::at(it as f32 * 0.1, 0.0), Vec2::ZERO)).collect();
        let (least, most) = gusts.iter().fold((0.0_f32, 0.0_f32), |(a, b), it| (a.min(*it), b.max(*it)));
        assert!((-0.6..-0.2).contains(&least) && (0.1..0.35).contains(&most), "{least} to {most}");
    }
}
