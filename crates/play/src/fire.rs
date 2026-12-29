//! Cars that burn. One that crashes have wrecked badly enough smokes out of its bonnet, pale
//! at first and black in the end. Then flames come out of it there and at the back wheel beside
//! its tank, and grow for some seconds until it explodes: see fire/blast.rs. A black wreck is left,
//! on flat tyres, which smokes for a while.
//!
//! What fire and smoke look like is up to the renderer, and what they sound like to
//! hearing/fires.rs. What people in the streets make of it is in crowd/streets/fires.rs.

mod blast;
mod glow;

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use rapier3d::prelude::*;
use studio_assets::cars::{Class, Role};

use crate::car::Car;
pub use crate::crowd::Spark;
use crate::crash::{self, Motion};
use crate::damage::{Blow, News};
use crate::door::ease;
use crate::follow::View;
use crate::land::Surroundings;
use crate::math::{from_physics, heading_of, pose, to_physics, way_of};
use crate::{Make, Play, STEP};

/// A car catches fire once crashes have done so much harm to it, and only if so many of them were
/// hard ones: three into a wall at 65 km/h are enough, two at 80, and never a single one.
const ENOUGH: f32 = 1.0;
const CRASHES: u32 = 2;
/// The same for one that lies on its roof or on its side for so many seconds.
const LIES: f32 = 7.0;
/// So much harm is enough for a helicopter, however many crashes it takes: one into the ground at
/// 65 km/h. And everything goes so much faster then.
const FRAGILE: f32 = 0.36;
const SOONER: f32 = 0.55;
/// For so many seconds black smoke comes out of it before flames do, and for so many it burns.
const SMOULDERS: [f32; 2] = [2.5, 5.0];
const BURNS: [f32; 2] = [6.5, 11.5];
/// Seconds until the flames are as high as they get, and so much later they reach the tank.
const GROWS: f32 = 4.5;
const LATER: f32 = 1.4;
/// Inside of the wreck it burns on for so many seconds, and it smokes for so many. That of a car that
/// has just exploded stands above it like a tower.
const BURNS_OUT: f32 = 24.0;
const SMOKES: f32 = 62.0;
/// So many cars burn at the same time at most. Others go on smoking until one of them is done.
const AT_ONCE: usize = 3;
/// How many wrecks there are at most. The oldest makes room for a new one where nobody sees it.
const WRECKS: usize = 8;
/// A wreck is cleared away once the player is so far from it and does not see it, in metres.
const CLEARED: f32 = 90.0;
/// How far below the road the wheels of a burnt-out car end, whose tyres are gone, in metres.
pub const FLAT: f32 = 0.07;

/// How far a car has got with burning. All times are in seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stage {
    /// It does not burn, whatever its engine does.
    #[default]
    Cold,
    /// Its smoke is black, and in so much time there will be flames.
    Smoulders { left: f32 },
    /// It has burnt for so long, and explodes after so long.
    Burns { since: f32, lasts: f32 },
    /// It exploded so long ago.
    Burnt { since: f32 },
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Fire {
    pub stage: Stage,
    /// For how long it has lain on its roof or on its side.
    lies: f32,
    /// How many have exploded right before it, each because of the one before.
    link: u32,
    /// For looking at one: for how long it burns.
    lasts: Option<f32>,
}

impl Fire {
    /// How high its flames are at the bonnet, at the tank, and inside, each from 0 to 1.
    fn flames(&self) -> [f32; 3] {
        match self.stage {
            Stage::Burns { since, .. } => {
                let grown = |since: f32| 0.16 * ease(0.0, 0.5, since) + 0.84 * ease(0.3, GROWS, since);
                [grown(since), 0.9 * grown(since - LATER), 0.0]
            }
            Stage::Burnt { since } => {
                let left = 1.0 - ease(0.25 * BURNS_OUT, BURNS_OUT, since);
                [0.60 * left, 0.80 * left * left, 1.45 * left + 0.65 * (1.0 - ease(3.0, 9.0, since))]
            }
            Stage::Cold | Stage::Smoulders { .. } => [0.0; 3],
        }
    }

    pub fn burns(&self) -> bool {
        matches!(self.stage, Stage::Burns { .. })
    }

    /// It burns, and explodes before so many seconds are over.
    fn is_done_in(&self, seconds: f32) -> bool {
        matches!(self.stage, Stage::Burns { since, lasts } if lasts - since < seconds)
    }

    pub fn is_burnt(&self) -> bool {
        matches!(self.stage, Stage::Burnt { .. })
    }

    /// Whether nobody should drive on in it, or could.
    pub fn is_lost(&self) -> bool {
        self.stage != Stage::Cold
    }

    /// How black it is from 0 to 1, and how much its metal still glows.
    pub fn burnt(&self) -> [f32; 2] {
        match self.stage {
            // One that another car has set off is as it was until it explodes.
            Stage::Burns { since, lasts } => [0.42 * ease(0.5, lasts.max(1.5), since), 0.0],
            Stage::Burnt { since } => [1.0, 1.0 - ease(3.0, 0.8 * BURNS_OUT, since)],
            Stage::Cold | Stage::Smoulders { .. } => [0.0; 2],
        }
    }
}

/// Something that burns or smokes, as it is drawn in a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flame {
    /// The same number for the same place of the same car in every frame.
    pub key: u32,
    /// The middle of it, and how far it reaches from there along and across the car.
    pub place: Vec3,
    pub along: Vec3,
    pub across: Vec3,
    pub velocity: Vec3,
    /// How high the flames are, how much smoke there is, and how black that is, from 0 to 1, or a
    /// little more for the highest flames. And how much of a tower the smoke becomes.
    pub high: f32,
    pub smoke: f32,
    pub dark: f32,
    pub tall: f32,
    /// How loud it is, from 0 to 1.
    pub loud: f32,
}

/// An explosion, `since` seconds ago.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blast {
    pub key: u32,
    pub place: Vec3,
    /// The ground right below it, and which way that points up.
    pub ground: Vec3,
    pub up: Vec3,
    /// How large a ball of fire it has of its own, compared to one that explodes by itself.
    pub ball: f32,
    /// 1 for that of a car.
    pub strong: f32,
    pub since: f32,
    /// How many others had exploded right before it, each because of the one before.
    pub link: u32,
}

/// A black mark on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scorch {
    pub place: Vec3,
    /// How far it reaches, in metres, and how it differs from others, from 0 to 1.
    pub reach: f32,
    pub luck: f32,
}

/// All of that in a frame.
#[derive(Clone, Debug, Default)]
pub struct Blaze {
    pub flames: Vec<Flame>,
    pub blasts: Vec<Blast>,
    pub scorches: Vec<Scorch>,
    pub sparks: Vec<Spark>,
}

/// Fuel that burns on the ground.
#[derive(Clone, Copy, Debug)]
struct Puddle {
    key: u32,
    place: Vec3,
    reach: f32,
    since: f32,
    lasts: f32,
}

impl Puddle {
    fn flame(&self) -> Flame {
        let high = 0.34 * self.reach * ease(0.0, 0.25, self.since) * (1.0 - ease(0.45 * self.lasts, self.lasts, self.since));
        let (along, across) = (Vec3::Z * self.reach, Vec3::X * self.reach);
        Flame { key: self.key, place: self.place, along, across, velocity: Vec3::ZERO, high, smoke: 0.25 * high, dark: 1.0, tall: 0.0, loud: 0.0 }
    }
}

/// What explosions have left in the world.
#[derive(Default)]
pub struct Fires {
    pub blasts: Vec<Blast>,
    pub scorches: Vec<Scorch>,
    puddles: Vec<Puddle>,
    /// What cars still have to feel of explosions beside them, by their numbers.
    blows: Vec<(u32, Blow)>,
    count: u32,
    /// How much the last one still shakes the camera, from 0 to 1, and for how long it has.
    shakes: (f32, f32),
    /// Seconds until people look around for fires again.
    looks: f32,
}

/// Where a car burns, in its own frame: at its bonnet, at the wheel beside its tank and in its
/// cabin, each with how far that reaches to the side and along the car.
fn hearths(car: &Car) -> [(Vec3, Vec2); 3] {
    let kind = car.kind;
    let bent = |at: Vec3| at + car.damage.at(at).truncate();
    if kind.class == Class::Scooter {
        // Its engine and its tank are both below the saddle.
        let engine = vec3(0.0, 0.05, kind.engine * kind.body.z);
        return [(engine, vec2(0.10, 0.20)), (engine + vec3(0.06, -0.12, -0.16), vec2(0.06, 0.12)), (engine, vec2(0.08, 0.24))];
    }
    if kind.class == Class::Aircraft {
        // Its engine sits behind the mast, on top of the tank.
        let engine = vec3(0.0, kind.roof() - 0.05, kind.cabin_at.z - 0.5);
        let tank = vec3(0.62 * kind.body.x, -0.3 * kind.body.y, kind.cabin_at.z - 0.6);
        let cabin = vec3(0.0, 0.1 * kind.body.y, 0.38 * kind.body.z);
        return [(bent(engine), vec2(0.30, 0.55)), (bent(tank), vec2(0.10, 0.40)), (bent(cabin), vec2(0.62 * kind.body.x, 0.24 * kind.body.z))];
    }
    let bonnet = car.damage.parts.iter().find(|it| it.role == Role::Bonnet).map(|it| {
        let half = 0.5 * (it.high - it.low);
        (it.middle().with_y(it.high.y - 0.06), vec2(0.62 * half.x, 0.55 * half.z))
    });
    // A van has its engine between the seats and its nose.
    let (nose, wide) = bonnet.unwrap_or((vec3(0.0, kind.body.y, 0.80 * kind.body.z), vec2(0.60 * kind.body.x, 0.14 * kind.body.z)));
    let wheel = kind.wheels[2];
    let tank = wheel + vec3(0.5 * kind.wheel_width + 0.02, 0.10, 0.0);
    let cabin = kind.cabin_at - Vec3::Y * 0.3 * kind.cabin.y;
    [(bent(nose), wide), (bent(tank), vec2(0.05, 0.85 * kind.wheel_radius)), (bent(cabin), vec2(0.7 * kind.cabin.x, 0.7 * kind.cabin.z))]
}

impl Car {
    /// How much its engine smokes and how black that is, each from 0 to 1: pale steam first, grey
    /// once more of it is broken, and black in the end.
    fn smokes(&self) -> (f32, f32) {
        let damage = &self.damage;
        match self.fire.stage {
            Stage::Cold => {
                let bad = ((0.62 - damage.engine) / 0.62).max((damage.harm - 0.45) / 0.55).clamp(0.0, 1.0);
                // Nobody sees an engine smoke for ever that does not run any more.
                let left = if damage.engine > 0.0 { 1.0 } else { (1.0 - damage.cold / 90.0).max(0.12) };
                (0.55 * bad * left, 0.65 * ease(0.30, 1.0, bad))
            }
            Stage::Smoulders { left } => {
                let near = 1.0 - ease(0.0, SMOULDERS[0], left);
                (0.6 + 0.3 * near, 0.75 + 0.25 * near)
            }
            Stage::Burns { .. } => (1.0, 1.0),
            Stage::Burnt { since } => {
                let left = 1.0 - ease(0.2 * SMOKES, SMOKES, since);
                (0.75 * left, 0.55 + 0.45 * left)
            }
        }
    }

    /// Everything on it that burns or smokes, where it is drawn.
    fn blazes(&self, (place, turn): (Vec3, Quat), velocity: Vec3) -> impl Iterator<Item = Flame> {
        let (smoke, dark) = if self.kind.class == Class::Boat { (0.0, 0.0) } else { self.smokes() };
        let (flames, burnt) = (self.fire.flames(), self.fire.is_burnt());
        // From below the bonnet most of all, and out of the windows of a wreck.
        let shares = if burnt { [0.3, 0.0, 1.0] } else { [1.0, if self.fire.burns() { 0.45 } else { 0.0 }, 0.0] };
        let tall = if burnt { [0.0, 0.0, 1.0] } else { [0.35 * flames[0], 0.0, 0.0] };
        // The flames of a wreck are higher than they are loud.
        let loud = if burnt { [0.75, 0.75, 0.41] } else { [1.0; 3] };
        let key = self.key;
        let mut own = (smoke > 0.0 || flames.iter().any(|it| *it > 0.0)).then(|| hearths(self));
        // On its roof it burns out of what is open below its engine, and not towards the road.
        if let Some([(bonnet, _), ..]) = &mut own
            && self.kind.class == Class::Car
            && (turn * Vec3::Y).y < -0.3
        {
            bonnet.y = -0.4 * self.kind.body.y;
        }
        own.into_iter().flatten().enumerate().filter_map(move |(index, (at, half))| {
            let (high, smoke) = (flames[index], smoke * shares[index]);
            (high > 0.0 || smoke > 0.0).then(|| Flame {
                key: 4 * key + index as u32,
                place: place + turn * at,
                along: turn * Vec3::Z * half.y,
                across: turn * Vec3::X * half.x,
                velocity,
                high,
                smoke,
                dark,
                tall: tall[index],
                loud: high * loud[index],
            })
        })
    }

    /// Lets its fire go on for a step. `spared` cars never begin to burn, and none does while there
    /// is no `room` for one more. Returns whether it explodes now.
    fn smoulder(&mut self, spared: bool, room: bool, mut luck: impl FnMut([f32; 2]) -> f32) -> bool {
        let flies = self.kind.class == Class::Aircraft;
        if flies && std::mem::take(&mut self.flight.shatters) && !spared && !self.fire.is_burnt() && self.soaked.share() < 0.2 {
            return true;
        }
        let sooner = if flies { SOONER } else { 1.0 };
        let fire = &mut self.fire;
        // Water puts it out.
        if self.soaked.share() > 0.35 && !fire.is_burnt() {
            fire.stage = Stage::Cold;
            return false;
        }
        match &mut fire.stage {
            Stage::Cold => {
                let up = (self.now.1 * Vec3::Y).y;
                let lies = (self.kind.class == Class::Car || flies) && up < 0.15 && self.speed.abs() < 2.0;
                fire.lies = if lies { fire.lies + STEP } else { (fire.lies - STEP).max(0.0) };
                let wrecked = self.damage.harm >= ENOUGH && self.damage.hits >= CRASHES || flies && self.damage.harm >= FRAGILE;
                if !spared && (wrecked || fire.lies > LIES) {
                    fire.stage = Stage::Smoulders { left: sooner * luck(SMOULDERS) };
                }
            }
            Stage::Smoulders { left } => {
                *left -= STEP;
                if *left <= 0.0 && room {
                    fire.stage = Stage::Burns { since: 0.0, lasts: fire.lasts.unwrap_or_else(|| sooner * luck(BURNS)) };
                }
            }
            Stage::Burns { since, lasts } => {
                *since += STEP;
                self.damage.engine = 0.0;
                return *since >= *lasts;
            }
            Stage::Burnt { since } => *since += STEP,
        }
        false
    }
}

impl Play {
    /// Lets everything that burns go on for a step of the physics, after crashes have done what they do.
    pub(crate) fn tend_fires(&mut self) {
        // Nothing explodes in the middle of a scene.
        if self.story.as_ref().is_some_and(|it| it.leads()) {
            return;
        }
        let burning = self.cars.iter().filter(|it| it.fire.burns()).count();
        let mut explodes = None;
        for (index, car) in self.cars.iter_mut().enumerate() {
            if car.kind.class == Class::Boat || !self.around.carries(car.now.0) {
                continue;
            }
            let spared = self.story.as_ref().is_some_and(|it| it.needs(car.key));
            let before = car.fire.stage;
            let luck = |[low, high]: [f32; 2]| self.splasher.between(low, high);
            if car.smoulder(spared, burning < AT_ONCE, luck) {
                explodes = Some(index);
            }
            if car.fire.is_lost() && before == Stage::Cold {
                // Whoever drives it has seen enough.
                self.traffic.iter_mut().for_each(|it| it.gives_up(car.key));
            }
            if car.fire.burns() && !matches!(before, Stage::Burns { .. }) {
                car.locked = true;
            }
        }
        match explodes {
            Some(index) => self.explode(index),
            None => self.bend_next(),
        }
        self.clear_wrecks();
        self.fires.looks -= STEP;
        if self.fires.looks <= 0.0 {
            self.fires.looks = 0.25;
            let hot = |it: &&Car| it.fire.is_lost() && it.fire.flames().iter().any(|it| *it > 0.02) || matches!(it.fire.stage, Stage::Smoulders { .. });
            let hot: Vec<(u32, Vec3)> = self.cars.iter().filter(hot).map(|it| (it.key, it.now.0 - Vec3::Y * it.kind.ride())).collect();
            if let Some(streets) = &mut self.streets {
                streets.mind_fires(&self.around, &hot);
            }
        }
    }

    /// He has lost so much of his health, and has soot and bruises on him.
    fn is_hurt(&mut self, much: f32) {
        self.hurts(much);
        self.expression.soot = self.expression.soot.max(much);
    }

    /// Those that nobody looks at any more are cleared away, except for his own: a workshop can still
    /// mend those.
    fn clear_wrecks(&mut self) {
        let here = self.focus().0;
        let own = |key: u32| self.pocket.fleet.iter().any(|it| it.key == Some(key));
        let wrecks: Vec<(f32, u32, Vec3)> = (self.cars.iter())
            .filter_map(|it| if let Stage::Burnt { since } = it.fire.stage { Some((since, it.key, it.now.0)) } else { None })
            .filter(|it| Some(it.1) != self.driving.map(|index| self.cars[index].key) && !own(it.1))
            .collect();
        let crowded = wrecks.len() > WRECKS;
        let oldest = wrecks.iter().map(|it| it.0).fold(0.0, f32::max);
        let gone = wrecks.iter().find(|(since, _, at)| {
            let far = at.distance(here) > if crowded && *since == oldest { 0.4 } else { 1.0 } * CLEARED;
            *since > SMOKES && far && !crate::crowd::visible(&self.around, &self.view(), *at + Vec3::Y)
        });
        if let Some(&(_, key, _)) = gone {
            self.take_away(key);
        }
    }

    /// Once a frame: explosions fade away.
    pub(crate) fn watch_fires(&mut self, seconds: f32) {
        self.fires.blasts.iter_mut().for_each(|it| it.since += seconds);
        self.fires.blasts.retain(|it| it.since < 14.0);
        self.fires.puddles.iter_mut().for_each(|it| it.since += seconds);
        self.fires.puddles.retain(|it| it.since < it.lasts);
        self.fires.shakes.1 += seconds;
        // He wipes it off after a while.
        self.expression.soot = (self.expression.soot - seconds / 150.0).max(0.0);
    }

    /// Everything that burns or smokes in this frame, `share` of the way between the last two steps.
    pub(crate) fn blazes(&self, share: f32) -> Blaze {
        if self.story.as_ref().is_some_and(|it| it.leads()) {
            return Blaze::default();
        }
        let velocity = |car: &Car| self.around.world.bodies.get(car.body).map_or(Vec3::ZERO, |it| from_physics(it.linvel()));
        let cars = self.cars.iter().flat_map(|car| car.blazes(car.drawn(share), velocity(car)));
        let dance = self.streets.as_ref().and_then(|it| it.dance.as_ref());
        let flames = cars.chain(self.fires.puddles.iter().map(Puddle::flame)).chain(self.litter.flames(share)).chain(dance.into_iter().flat_map(|it| it.flames())).collect();
        let sparks = dance.into_iter().flat_map(|it| it.sparks()).collect();
        Blaze { flames, blasts: self.fires.blasts.clone(), scorches: self.fires.scorches.clone(), sparks }
    }

    /// An explosion close by gives the camera a push, and then the picture trembles for a moment.
    pub(crate) fn trembles(&self, view: View) -> View {
        let (strong, since) = self.fires.shakes;
        let left = strong * (-2.4 * since).exp();
        if left < 0.004 {
            return view;
        }
        let wave = |fast: f32, from: f32| (TAU * fast * since + from).sin() * left;
        let push = strong * (since / 0.05).min(1.0) * (-since / 0.25).exp();
        View {
            eye: view.eye + vec3(wave(5.3, 0.9), wave(6.7, 2.2), wave(4.7, 4.0)) * 0.07,
            heading: view.heading + 0.030 * wave(7.3, 0.4) + 0.012 * wave(15.7, 1.1),
            pitch: view.pitch + 0.034 * wave(9.1, 1.9) + 0.013 * wave(17.3, 0.2) + 0.045 * push,
            fov: view.fov * (1.0 + 0.05 * push),
        }
    }

    /// The car that he drives, or else the one closest to him.
    fn at_hand(&self) -> Option<usize> {
        let feet = self.focus().0;
        let away = |it: &Car| it.now.0.distance(feet) + if it.kind.class == Class::Boat { 1e6 } else { 0.0 };
        self.driving.or_else(|| (0..self.cars.len()).min_by(|a, b| away(&self.cars[*a]).total_cmp(&away(&self.cars[*b]))))
    }

    /// For looking at what becomes of that: lays that car on its roof. Its number.
    pub fn turn_over(&mut self) -> Option<u32> {
        let car = &self.cars[self.at_hand()?];
        let (place, turn) = car.now;
        let body = self.around.world.bodies.get_mut(car.body)?;
        body.set_position(pose(place + Vec3::Y * 0.8, turn * Quat::from_rotation_z(PI)), true);
        Some(car.key)
    }

    /// For looking at explosions: one more car stands beside the closest one of the traffic whose name ends
    /// like `by`, or beside the player if that is empty, so many metres to the left of it and ahead, and
    /// its own name ends like `name`. Its number.
    pub fn plant(&mut self, by: &str, [left, ahead]: [f32; 2], name: &str) -> Option<u32> {
        let (place, turn) = if by.is_empty() {
            (self.person.feet, Quat::from_rotation_arc(Vec3::Z, way_of(self.person.facing)))
        } else {
            self.find(self.passes(by)?).map(|it| (it.0, it.1))?
        };
        let ground = self.surface_below(place + turn * vec3(left, 1.5, ahead))?;
        let named = |it: &Make| !name.is_empty() && it.kind.name.to_lowercase().ends_with(&name.to_lowercase());
        let make = self.makes.iter().position(named).unwrap_or(0);
        Some(self.put(make, ground, heading_of(turn * Vec3::Z), self.makes[make].kind.paints[0]))
    }

    /// For looking at a fire: the car with that number, or else the one that he drives, or the one closest to
    /// him, or the closest one of the traffic whose name ends like this, smokes more and more for so many
    /// seconds, burns for so many, and then explodes. The number of that car.
    pub fn burn(&mut self, smokes: f32, burns: f32, key: Option<u32>, name: Option<&str>) -> Option<u32> {
        let planted = key.and_then(|key| self.cars.iter().position(|it| it.key == key));
        let index = match name {
            _ if planted.is_some() => planted?,
            Some(name) => {
                let key = self.passes(name)?;
                let woken = self.traffic.as_mut()?.hand_out(&mut self.around, key)?;
                self.cars.push(woken);
                self.cars.len() - 1
            }
            None => self.at_hand()?,
        };
        let car = &mut self.cars[index];
        (car.damage.harm, car.damage.hits, car.damage.engine) = (ENOUGH, CRASHES, 0.1);
        car.fire = Fire { stage: Stage::Smoulders { left: smokes }, lasts: Some(burns), ..Fire::default() };
        let key = car.key;
        self.traffic.iter_mut().for_each(|it| it.gives_up(key));
        Some(key)
    }

    /// How far every car has got with burning, for finding faults.
    pub fn tell_of_fires(&self) -> Vec<String> {
        let told = |it: &Car| format!("{} {} harm {:.2} after {} hard crashes, engine {:.2}, {:?}", it.key, it.kind.name, it.damage.harm, it.damage.hits, it.damage.engine, it.fire.stage);
        self.cars.iter().filter(|it| it.damage.harm > 0.0 || it.fire.is_lost()).map(told).collect()
    }
}

#[cfg(test)]
pub(crate) mod tests;
