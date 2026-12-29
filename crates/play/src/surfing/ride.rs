//! A surfboard in the sea with somebody on it. It slides down the slope of a wave as it does in the world: the
//! steeper the water below it, the faster, while the water that it glides over holds it back, and its fins
//! turn whatever speed it has the way its nose points. So nobody has to be told where to be on a wave: ahead
//! of the place where it breaks there is a slope to ride on, further along it gets flat, and behind that
//! place there is only foam. What is left to the player is where the nose points and how deep he crouches,
//! and whoever takes his hands off the keys goes on along the wave by himself.

use std::f32::consts::{PI, TAU};

use glam::{Mat3, Mat4, Quat, Vec2, Vec3, vec2, vec3};
use studio_core::right_of;
use studio_core::surf::{Face, Roller, Spot, lip};

use super::judge::{End, Moment};
use crate::body::{Aboard, Follow};
use crate::land::Land;
use crate::math::{approach, heading_of, smoothing, turn_between, way_of};
use crate::{STEP, water};

const GRAVITY: f32 = 9.81;
/// How fast he paddles, in metres a second: out to sea, with all his strength, and to the beach. And how fast
/// he gets there, and turns, in radians a second.
const PADDLES: (f32, f32, f32) = (3.3, 5.0, 3.1);
const PULLS: f32 = 2.4;
const TURNS: f32 = 1.7;
/// How many seconds one stroke of both arms takes while he paddles at his ease.
const STROKE: f32 = 1.55;
/// After so many seconds without a key he sits up, if nothing takes him along.
const SITS: f32 = 1.3;
/// The slope of a wave that takes him along if he paddles, in metres of height for each metre, and how hard
/// it does beyond what it would do to a board without anybody who knows how, in metres a second each second.
const LIFTS: f32 = 0.13;
const HELPS: f32 = 3.6;
/// He has caught it once he goes so much of its speed.
const CAUGHT: f32 = 0.80;
/// He stays below a wave for so many seconds, so deep, in metres.
const DUCKS: (f32, f32) = (1.35, 0.85);
/// A press to stand up counts for so many seconds, if the wave takes him along by then.
const EAGER: f32 = 0.9;
/// It takes him so many seconds to get to his feet.
pub const RISES: f32 = 0.62;

/// What the water takes from the speed of a board that glides, for every metre a second squared and for every
/// metre a second: on his feet, with his weight ahead, with his weight on the tail, and on his belly.
const GLIDES: (f32, f32) = (0.034, 0.10);
const AHEAD: f32 = 0.024;
const BACK: f32 = 0.090;
const BELLY: (f32, f32) = (0.045, 0.22);
/// What foam takes along with it, for every metre a second that he goes slower.
const FOAM: f32 = 2.6;
/// How fast its fins turn its way to where its nose points, for every second, and what is left of its speed after
/// a turn of one radian.
const FINS: f32 = 9.0;
const SCRUBS: f32 = 0.16;
/// How fast it turns on his feet, in radians a second, how much faster for each metre a second, and at most.
const CARVES: (f32, f32, f32) = (1.30, 0.14, 2.9);
/// Right after he got up he chooses the side of the wave to ride on with a key that he holds for so many seconds.
const CHOOSES: f32 = 0.22;
/// By himself he turns no faster than this.
const TRIMS: f32 = 1.9;
/// How far ahead of the crest he rides by himself, as a share of how high that is: usually, with his weight
/// ahead, and with it on the tail. And how fast he goes back to there, in metres a second for each metre.
const LINES: (f32, f32, f32) = (0.56, 0.90, 0.46);
const RETURNS: f32 = 1.25;
/// With the nose turned up the wave he climbs so fast, in metres a second, and slower the closer he gets to
/// its crest, below which he stays so far, as a share of how high it is. If the player holds the key there
/// for so many seconds more, he goes over it and out of the wave.
const CLIMBS: f32 = 3.1;
const CREST: f32 = 0.13;
/// For that he has to be so much faster than the wave, in metres a second.
const SPARE: f32 = 1.4;
const LEAVES: f32 = 1.0;
/// Turned the other way he goes down the slope to so far ahead of the crest.
const BOTTOM: f32 = 0.95;
/// Nobody falls who has the nose of the board so close to the way that it goes as he lands, in radians.
const LANDS: f32 = 1.2;
/// How fast he goes up from the lip at least, and from anywhere else, in metres a second.
const FLIES: (f32, f32) = (3.4, 1.9);
const SPINS: f32 = 9.4;
/// He needs so much room under the lip once he crouches, in metres.
const ROOM: f32 = 0.85;
/// He is out of the barrel once nothing has been above him for so many seconds.
const LIGHT: f32 = 0.25;
/// The leash lets the board go so far from him, in metres, pulls so hard for every metre more, and never gets
/// longer than the last number.
const LEASH: (f32, f32, f32) = (1.7, 9.0, 2.6);
/// Water less deep than this ends every ride, and one lies down on a board from the second number on.
pub const SHALLOW: f32 = 0.50;
pub const DEEP: f32 = 0.78;

/// What the player wants.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wants {
    /// Which way he wants to go over the sea, as seen by the camera, up to 1 long, and whether he hurries.
    pub way: Vec2,
    pub hurries: bool,
    /// On his feet: the nose to the right, from -1 to 1, and his weight ahead or on the tail.
    pub steer: f32,
    pub weight: f32,
    /// Space was pressed in this step.
    pub hops: bool,
}

/// What has happened in a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// A wave takes him along, on his belly.
    Caught,
    /// He begins to get to his feet.
    Rises,
    /// He dives below a wave, or wanted to stand up without one.
    Ducks,
    Flat,
    Leaps,
    /// He is back on the water after so many seconds, and has turned so far in the air.
    Lands { seconds: f32, turned: f32 },
    /// It is over, and he lies on the board again.
    Ends(End),
    /// He falls off it at this speed, and why.
    Falls(Vec3, Why),
    /// The water is too shallow for it from here on.
    Ashore,
}

/// Why somebody has fallen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The lip of the wave came down on him.
    Lip,
    /// He went across the foam.
    Foam,
    /// His nose did not point to where he went as he came down.
    Landing,
}

/// How he is on it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stance {
    #[default]
    Lies,
    /// Getting to his feet, for so many seconds so far.
    Rises(f32),
    Stands,
    /// In the air for so many seconds, turned so far by himself, and whether that is high enough to turn.
    Flies { seconds: f32, turned: f32, high: bool },
}

/// The sea around the board at a moment.
#[derive(Clone, Copy)]
pub struct Sea<'a> {
    pub land: &'a Land,
    pub time: f32,
}

/// The wave that he is on, or that comes to him.
#[derive(Clone, Copy, Debug)]
pub struct Wave {
    pub spot: &'static Spot,
    pub roller: Roller,
    pub face: Face,
    /// Where he is, as the beach counts.
    pub own: Vec2,
}

fn flat(it: Vec3) -> Vec2 {
    vec2(it.x, it.z)
}

impl Sea<'_> {
    pub fn depth(&self, at: Vec2) -> f32 {
        self.land.sea.map_or(0.0, |it| it - self.land.ground(at))
    }

    /// How high the surface is there with all of its waves.
    pub fn level(&self, at: Vec2) -> f32 {
        let sea = self.land.sea.unwrap_or(0.0);
        water::surface(self.land, vec3(at.x, sea + 1.0, at.y), self.time).unwrap_or(sea)
    }

    fn spot(&self, at: Vec2) -> Option<&'static Spot> {
        Spot::at(at).filter(|_| self.land.swell.coasts)
    }

    /// How far the waves that break raise it there, a moment from now.
    fn up(&self, at: Vec2, later: f32) -> f32 {
        self.spot(at).map_or(0.0, |it| it.height(at, self.depth(at), self.time + later))
    }

    fn drift(&self, at: Vec2) -> Vec2 {
        self.spot(at).map_or(Vec2::ZERO, |it| it.drift(at, self.depth(at), self.time))
    }

    /// The wave whose slope is below that place, or the one of this number.
    pub fn wave(&self, at: Vec2, number: Option<i32>) -> Option<Wave> {
        let spot = self.spot(at)?;
        let (own, depth) = (spot.own(at), self.depth(at));
        let (roller, face) = match number {
            Some(it) => {
                let roller = spot.roller(it, self.time);
                (roller, spot.face(&roller, own, depth, 0.0))
            }
            None => spot.around(own, depth, self.time)[1],
        };
        Some(Wave { spot, roller, face, own })
    }

    /// How a slope pulls at whatever slides over it at `velocity`, in metres a second each second.
    fn slides(&self, at: Vec2, velocity: Vec2) -> Vec2 {
        const LATER: f32 = 0.06;
        let Some(spot) = self.spot(at) else { return Vec2::ZERO };
        let slope = spot.slope(at, self.depth(at), self.time);
        let gone = velocity * LATER;
        // Whatever has to go up a hollow presses harder on it, and over a crest it gets light.
        let bends = (self.up(at + gone, LATER) - 2.0 * self.up(at, 0.0) + self.up(at - gone, -LATER)) / (LATER * LATER);
        -slope * (GRAVITY + bends).clamp(0.45 * GRAVITY, 1.9 * GRAVITY) / (1.0 + slope.length_squared())
    }
}

/// The frame of a board whose nose points there and whose deck looks up that way.
pub fn turned(ahead: Vec3, up: Vec3) -> Quat {
    let up = up.normalize_or(Vec3::Y);
    let ahead = ahead.reject_from_normalized(up).normalize_or(Vec3::Z);
    Quat::from_mat3(&Mat3::from_cols(up.cross(ahead), up, ahead)).normalize()
}

/// The board, whoever is on it, and the wave below them.
#[derive(Clone, Debug)]
pub struct Ride {
    pub place: Vec3,
    pub heading: f32,
    pub velocity: Vec3,
    pub turn: Quat,
    /// Where it was a step ago, for drawing in between.
    pub before: (Vec3, Quat),
    pub stance: Stance,
    /// How he is on it, for whoever draws him, and what came before.
    pub seen: Aboard,
    pub was: Aboard,
    /// The number of the wave that he is on, and which way along it he goes: 1 to the right, looking to the
    /// shore.
    pub number: Option<i32>,
    pub side: f32,
    pub wave: Option<Wave>,
    pub depth: f32,
    /// The lip comes down between him and the beach, and for so many seconds already.
    pub covered: f32,
    /// Seconds since it was above him.
    light: f32,
    /// How well he stands, from 1 to 0, where he falls, and seconds since he has had no more speed.
    steady: f32,
    slow: f32,
    /// For how many seconds he has held the nose up at the crest.
    high: f32,
    yaws: Follow,
    /// How the board speeds up, evened out, in metres a second each second.
    pulls: Vec2,
    rests: f32,
    dives: f32,
    eager: f32,
    rode: bool,
    /// For how many seconds he has held the nose to the right since he got up, or to the left if that is less
    /// than nothing.
    leans: f32,
    low: Follow,
    tilt: [Follow; 2],
    twist: Follow,
    looks: [Follow; 2],
    up: Vec3,
    level: Follow,
}

impl Ride {
    /// On his belly there, with the nose to `heading`.
    pub fn new(place: Vec3, heading: f32, velocity: Vec2) -> Self {
        let turn = turned(way_of(heading), Vec3::Y);
        Self {
            place,
            heading,
            velocity: vec3(velocity.x, 0.0, velocity.y),
            turn,
            before: (place, turn),
            stance: Stance::Lies,
            seen: Aboard::default(),
            was: Aboard::default(),
            number: None,
            side: 1.0,
            wave: None,
            depth: 5.0,
            covered: 0.0,
            light: 1.0,
            steady: 1.0,
            slow: 0.0,
            high: 0.0,
            yaws: Follow::default(),
            pulls: Vec2::ZERO,
            rests: 0.0,
            dives: 0.0,
            eager: 0.0,
            rode: false,
            leans: 0.0,
            low: Follow::default(),
            tilt: [Follow::default(); 2],
            twist: Follow::default(),
            looks: [Follow::default(); 2],
            up: Vec3::Y,
            level: Follow::at(place.y),
        }
    }

    pub fn at(&self) -> Vec2 {
        flat(self.place)
    }

    fn ahead(&self) -> Vec2 {
        flat(way_of(self.heading))
    }

    /// The board in the world, between the last two steps.
    pub fn frame(&self, share: f32) -> Mat4 {
        let (place, turn) = self.before;
        Mat4::from_rotation_translation(turn.slerp(self.turn, share), place.lerp(self.place, share))
    }

    /// He is on his feet, or gets there.
    pub fn stands(&self) -> bool {
        self.stance != Stance::Lies
    }

    /// He dives below a wave.
    pub fn is_below(&self) -> bool {
        self.dives > 0.0
    }

    /// A wave takes him along on his belly, so that he can stand up now.
    pub fn is_caught(&self) -> bool {
        self.stance == Stance::Lies && self.number.is_some()
    }

    /// What those who judge see of him.
    pub fn moment(&self) -> Option<Moment> {
        let Wave { spot, face, .. } = self.wave?;
        let velocity = flat(self.velocity);
        let climbs = spot.speed - velocity.dot(spot.way());
        Some(Moment {
            along: velocity.dot(right_of(spot.way())) * self.side,
            climbs,
            below: face.ahead / face.high.max(0.3),
            curl: face.passed,
            white: face.white,
            covered: self.covered > 0.0,
            flies: matches!(self.stance, Stance::Flies { .. }),
        })
    }

    /// One step of the physics.
    pub fn go_on(&mut self, sea: &Sea, wants: &Wants) -> Vec<News> {
        let mut news = Vec::new();
        (self.before, self.was) = ((self.place, self.turn), self.seen);
        self.depth = sea.depth(self.at());
        self.eager = if wants.hops { EAGER } else { (self.eager - STEP).max(0.0) };
        self.wave = sea.wave(self.at(), self.number);
        match self.stance {
            Stance::Lies => self.paddles(sea, wants, &mut news),
            Stance::Flies { .. } => self.flies(sea, wants, &mut news),
            _ => self.rides(sea, wants, &mut news),
        }
        self.floats(sea);
        self.holds_himself(wants);
        if self.depth < SHALLOW && !matches!(self.stance, Stance::Flies { .. }) && news.is_empty() {
            if self.stands() {
                news.push(News::Ends(End::Gone));
            }
            news.push(News::Ashore);
        }
        news
    }

    /// One step of a board that nobody is on. A leash pulls it to somebody who is there.
    pub fn drifts(&mut self, sea: &Sea, holds: Option<Vec3>) {
        (self.before, self.was) = ((self.place, self.turn), self.seen);
        (self.stance, self.number, self.wave, self.covered) = (Stance::Lies, None, None, 0.0);
        (self.dives, self.seen.sits) = (0.0, 0.0);
        self.depth = sea.depth(self.at());
        let mut thrust = Vec2::ZERO;
        if let Some(to) = holds.map(|it| flat(it) - self.at()).filter(|it| it.length() > LEASH.0) {
            thrust = to.normalize() * ((to.length() - LEASH.0) * LEASH.1).min(30.0);
            // It pulls at the tail, so the nose comes last.
            let off = turn_between(self.heading, heading_of(vec3(-to.x, 0.0, -to.y)));
            self.heading = (self.heading + off * smoothing(STEP, 0.6)).rem_euclid(TAU);
            if to.length() > LEASH.2 {
                let there = flat(holds.unwrap_or(self.place)) - to.normalize() * LEASH.2;
                (self.place.x, self.place.z) = (there.x, there.y);
            }
        }
        self.glides(sea, (0.25, 1.1), thrust, 0.0);
        self.floats(sea);
    }

    /// Somebody turns it round, so that its nose points there.
    pub fn faces(&mut self, heading: f32) {
        self.heading = heading;
        self.turn = turned(way_of(heading), self.up);
        self.before = (self.place, self.turn);
    }

    /// It lies on dry land, whose height `ground` tells.
    pub fn lies_on(&mut self, ground: impl Fn(Vec2) -> f32) {
        self.before = (self.place, self.turn);
        (self.stance, self.number, self.wave, self.velocity) = (Stance::Lies, None, None, Vec3::ZERO);
        let (nose, at) = (self.ahead(), self.at());
        let side = right_of(nose);
        let pitch = (ground(at + nose * 0.7) - ground(at - nose * 0.7)) / 1.4;
        let roll = (ground(at - side * 0.3) - ground(at + side * 0.3)) / 0.6;
        let up = Vec3::Y - vec3(nose.x, 0.0, nose.y) * pitch + vec3(side.x, 0.0, side.y) * roll;
        // Its fins sink into the sand, but not all of them.
        self.place.y += (ground(at) + 0.055 - self.place.y) * smoothing(STEP, 0.06);
        self.up += (up.normalize() - self.up) * smoothing(STEP, 0.06);
        self.level = Follow::at(self.place.y);
        self.turn = turned(vec3(nose.x, 0.0, nose.y), self.up);
    }

    /// Lets the water have the board for a step, whose speed takes so much from it.
    fn glides(&mut self, sea: &Sea, (square, plain): (f32, f32), thrust: Vec2, fins: f32) {
        let (at, before) = (self.at(), flat(self.velocity));
        let below = self.dives > 0.0;
        let flow = if below { Vec2::ZERO } else { sea.drift(at) };
        let slides = if below { Vec2::ZERO } else { sea.slides(at, before) };
        let mut through = before - flow + (slides + thrust) * STEP;
        let fast = through.length();
        if fast > 1e-3 {
            through *= 1.0 - ((square * fast + plain) * STEP).min(1.0);
            // The fins bring its way to where its nose points, and that costs some of the speed.
            let nose = self.ahead();
            let aside = nose.perp_dot(through / fast).atan2(nose.dot(through / fast));
            if aside.abs() < 0.75 * PI {
                let turns = aside * (1.0 - (-fins * STEP).exp());
                through = Vec2::from_angle(-turns).rotate(through) * (-SCRUBS * turns.abs()).exp();
            } else {
                // It is pushed over the water backwards.
                through *= 1.0 - 1.2 * STEP;
            }
        }
        let velocity = through + flow;
        self.velocity = vec3(velocity.x, 0.0, velocity.y);
        self.pulls += ((velocity - before) / STEP - self.pulls) * smoothing(STEP, 0.12);
        self.place.x += velocity.x * STEP;
        self.place.z += velocity.y * STEP;
    }

    /// On his belly, or astride it.
    fn paddles(&mut self, sea: &Sea, wants: &Wants, news: &mut Vec<News>) {
        let wishes = wants.way.length().min(1.0);
        let mut thrust = Vec2::ZERO;
        let way = self.wave.map_or(Vec2::ZERO, |it| it.spot.way());
        let in_foam = self.wave.is_some_and(|it| it.face.white * it.face.up > 0.35);
        let paddles = wishes > 0.2 && self.dives <= 0.0;
        self.rests = if wishes > 0.2 || self.number.is_some() || in_foam || self.dives > 0.0 { 0.0 } else { self.rests + STEP };
        self.seen.sits = approach(self.seen.sits, f32::from(self.rests > SITS), STEP / 0.75);
        let mut turns = 0.0;
        if wishes > 0.2 {
            let off = turn_between(self.heading, heading_of(vec3(wants.way.x, 0.0, wants.way.y)));
            turns = (3.0 * off).clamp(-TURNS, TURNS) * (1.0 - 0.5 * self.seen.sits);
        }
        self.yaws.go(turns, 0.09);
        self.heading = (self.heading + self.yaws.now * STEP).rem_euclid(TAU);
        let nose = self.ahead();
        let through = flat(self.velocity) - sea.drift(self.at());
        let to_beach = nose.dot(way) > 0.35;
        if paddles && self.seen.sits < 0.5 {
            let most = if to_beach && !wants.hurries { PADDLES.2 } else if wants.hurries { PADDLES.1 } else { PADDLES.0 };
            // He does not pull ahead before he has turned about there.
            let there = nose.dot(wants.way.normalize_or_zero()).max(0.15);
            thrust += nose * ((most * wishes * there - through.dot(nose)) * PULLS).clamp(0.0, 4.5);
        }
        // A wave from behind takes him along.
        if let Some(wave) = self.wave {
            let slope = wave.spot.slope(self.at(), self.depth, sea.time).dot(-way);
            let ahead = wave.face.ahead / wave.face.high.max(0.3);
            let speed = flat(self.velocity).dot(way);
            let on = (0.0..2.6).contains(&ahead) && slope > 0.5 * LIFTS && wave.face.high > 0.35;
            let helps = on && to_beach && self.dives <= 0.0 && self.seen.sits < 0.5 && (paddles || self.eager > 0.0 || self.number.is_some());
            if helps && slope > LIFTS {
                thrust += way * ((1.04 * wave.spot.speed - speed) * 3.2).clamp(0.0, HELPS);
            }
            let caught = helps && speed > CAUGHT * wave.spot.speed;
            if caught && self.number.is_none() {
                self.number = Some(wave.roller.number);
                news.push(News::Caught);
            } else if self.number.is_some() && (!on || speed < 0.6 * wave.spot.speed || !to_beach) {
                self.number = None;
            }
        }
        if self.dives > 0.0 {
            self.dives -= STEP;
        } else if wants.hops && self.number.is_none() && self.seen.sits < 0.7 && !to_beach && self.depth > 1.3 {
            self.dives = DUCKS.0;
            self.eager = 0.0;
            news.push(News::Ducks);
        } else if wants.hops && self.number.is_none() && !self.is_wave_near() {
            news.push(News::Flat);
        }
        let drag = if self.dives > 0.0 { (0.02, 0.25) } else if in_foam { (BELLY.0, FOAM) } else { BELLY };
        self.glides(sea, drag, thrust, if self.seen.sits > 0.5 { 1.0 } else { 4.0 });
        let pulls = f32::from(paddles) * if wants.hurries { 1.45 } else { 1.0 };
        self.seen.paddles = approach(self.seen.paddles, f32::from(paddles && self.number.is_none()), STEP / 0.3);
        self.seen.stroke = (self.seen.stroke + STEP * pulls / STROKE).fract();
        if self.eager > 0.0 && self.number.is_some() && self.seen.sits < 0.3 {
            self.gets_up();
            news.push(News::Rises);
        }
    }

    /// Whether a wave comes to him within a moment.
    fn is_wave_near(&self) -> bool {
        self.wave.is_some_and(|it| it.face.high > 0.4 && it.face.ahead / it.spot.speed < 2.0 * EAGER)
    }

    fn gets_up(&mut self) {
        (self.stance, self.steady, self.slow, self.high) = (Stance::Rises(0.0), 1.0, 0.0, 0.0);
        (self.eager, self.rode, self.leans) = (0.0, false, 0.0);
        let Some(wave) = self.wave else { return };
        // Along the side that has not broken yet, unless his nose points to the other one.
        let (along, from) = (self.ahead().dot(right_of(wave.spot.way())), wave.own.x - wave.roller.peak);
        self.side = if from.abs() < 14.0 && along.abs() > 0.25 { along.signum() } else { from.signum() };
    }

    /// On his feet, on a wave.
    fn rides(&mut self, sea: &Sea, wants: &Wants, news: &mut Vec<News>) {
        let Some(wave) = self.wave else { return self.lies_down(End::Gone, news) };
        let Wave { spot, roller, face, own } = wave;
        let rising = match &mut self.stance {
            Stance::Rises(since) => {
                *since += STEP;
                let share = (*since / RISES).min(1.0);
                if *since >= RISES {
                    self.stance = Stance::Stands;
                }
                share
            }
            _ => 1.0,
        };
        self.seen.stands = rising;
        let (way, right) = (spot.way(), right_of(spot.way()));
        let velocity = flat(self.velocity);
        let flow = sea.drift(self.at());
        let through = (velocity - flow).length();
        let high = face.high.max(0.5);
        let steers = if rising < 0.8 { 0.0 } else { wants.steer.clamp(-1.0, 1.0) };
        let (forward, back) = (wants.weight.max(0.0), (-wants.weight).max(0.0));
        let foam = face.white > 0.5;
        // While he is close to where it began to break he may turn to either side.
        let from = own.x - roller.peak;
        self.leans += steers * STEP;
        if !self.rode && from.abs() < 16.0 && self.leans.abs() > CHOOSES {
            // Looking to the shore, a nose that goes to the right ends up on the right.
            self.side = self.leans.signum();
        } else if from.abs() > 14.0 {
            self.side = from.signum();
        }
        self.rode |= velocity.dot(right).abs() > 3.0;
        // Where the nose has to point so that he stays where he wants to be ahead of the crest.
        let line = high * (LINES.0 + (LINES.1 - LINES.0) * forward + (LINES.2 - LINES.0) * back);
        let (up, down) = ((steers * self.side).max(0.0), (-steers * self.side).max(0.0));
        self.high = if up > 0.5 && face.ahead < 0.25 * high { self.high + STEP } else { 0.0 };
        // Too slow to stay ahead of the crest, nobody gets up there and down again.
        let spare = ((through - spot.speed + flow.dot(way)) / SPARE).clamp(0.0, 1.0);
        let returns = (RETURNS * (line - face.ahead)).clamp(-1.6, 2.6);
        let sinks = if self.high > LEAVES {
            -CLIMBS
        } else if up > 0.1 {
            let climbs = (up * CLIMBS).min(2.7 * (face.ahead - CREST * high)).max(-1.0);
            returns + (-climbs - returns) * spare
        } else if down > 0.1 {
            // Down the slope and around, back to where it breaks.
            (2.0 * (BOTTOM * high - face.ahead)).clamp(-1.0, 2.6)
        } else {
            returns
        };
        let to_shore = spot.speed + sinks - flow.dot(way);
        let aside = if foam && up < 0.1 { 0.12 } else { (to_shore / through.max(1.0)).clamp(-0.1, 1.0).acos() };
        // Right after the start he first goes down the slope.
        let aside = aside * if rising < 1.0 { 0.35 * rising } else if down > 0.1 { -down } else { 1.0 };
        let trims = heading_of(vec3(way.x, 0.0, way.y)) + self.side * aside;
        let off = turn_between(self.heading, trims);
        let carves = (CARVES.0 + CARVES.1 * through).min(CARVES.2);
        let turns = if steers.abs() > 0.1 {
            (9.0 * off).clamp(-carves, carves)
        } else {
            (3.4 * off).clamp(-TRIMS, TRIMS)
        };
        self.yaws.go(turns, if steers.abs() > 0.1 { 0.050 } else { 0.10 });
        self.heading = (self.heading + self.yaws.now * STEP).rem_euclid(TAU);
        let mut thrust = Vec2::ZERO;
        // The lip throws him back down the slope, unless he wants to leave the wave.
        if self.high <= LEAVES && face.white < 0.5 && face.ahead > -0.4 * high {
            thrust += way * (7.0 * (0.8 * CREST * high - face.ahead)).clamp(0.0, 5.0);
        }
        // In the barrel he keeps his place for a while, unless he wants to get out of it.
        if self.covered > 0.0 && self.covered < 2.6 && forward < 0.3 {
            let wanted = (face.passed - 0.30 * spot.falls(roller.high)).clamp(-1.0, 1.5);
            thrust += right * self.side * (1.6 * wanted);
        } else if self.covered > 0.0 && forward > 0.3 {
            thrust += right * self.side * 2.2;
        }
        let drag = GLIDES.0 + (AHEAD - GLIDES.0) * forward + (BACK - GLIDES.0) * back;
        self.glides(sea, (drag, GLIDES.1 + if foam { 0.35 } else { 0.0 }), thrust, FINS);
        if wants.hops && rising >= 1.0 {
            return self.leaps(sea, &wave, news);
        }
        self.keeps_his_feet(&wave, news);
    }

    /// Whether he is still on it, or falls.
    fn keeps_his_feet(&mut self, wave: &Wave, news: &mut Vec<News>) {
        let Wave { spot, roller, face, .. } = *wave;
        let velocity = flat(self.velocity);
        let speed = velocity.dot(spot.way());
        // The lip: whoever is behind its tip has it over him.
        let share = face.passed / spot.falls(roller.high);
        let tip = lip(face.high, share.clamp(0.0, 1.0));
        let breaks = (0.03..1.25).contains(&share) && face.high > 1.35 && face.white < 0.9;
        let over = face.high * (1.0 - (face.ahead / (1.05 * face.high)).powi(2)) - face.up;
        let under = breaks && face.ahead > 0.05 && face.ahead < tip.x;
        let hit = under && over < ROOM && face.ahead < 0.95 * tip.x;
        if hit {
            // It comes down on his head.
            self.steady -= STEP * if over < 0.6 * ROOM { 4.0 } else { 1.8 };
        }
        // For a moment there is always some light between him and it.
        self.light = if under && over > ROOM { 0.0 } else { self.light + STEP };
        self.covered = if self.light == 0.0 || self.covered > 0.0 && self.light < LIGHT { self.covered + STEP } else { 0.0 };
        // In the foam nobody stays on his feet for long who does not point to the beach.
        let nose = self.ahead().dot(spot.way());
        if face.white > 0.5 && face.up > 0.4 {
            let aside = (0.80 - nose).max(0.0);
            self.steady -= STEP * (1.5 * aside).min(1.2);
        }
        if !under && (face.white < 0.5 || nose > 0.85) {
            self.steady = (self.steady + 0.8 * STEP).min(1.0);
        }
        if self.steady <= 0.0 {
            let throws = velocity + spot.way() * 1.5;
            return self.falls(vec3(throws.x, 1.2, throws.y), if hit { Why::Lip } else { Why::Foam }, news);
        }
        let (over_the_back, slow) = (face.ahead < -0.55 * face.high.max(0.8), speed < 0.55 * spot.speed && velocity.length() < 0.8 * spot.speed);
        self.slow = if over_the_back || slow { self.slow + STEP } else { 0.0 };
        if self.slow > if over_the_back { 0.35 } else { 0.9 } {
            self.lies_down(if over_the_back { End::Out } else { End::Gone }, news);
        }
    }

    /// He falls, and the board goes its own way.
    fn falls(&mut self, velocity: Vec3, why: Why, news: &mut Vec<News>) {
        news.push(News::Ends(End::Falls));
        news.push(News::Falls(velocity, why));
    }

    fn lies_down(&mut self, how: End, news: &mut Vec<News>) {
        (self.stance, self.number, self.covered, self.rests) = (Stance::Lies, None, 0.0, 0.0);
        news.push(News::Ends(how));
    }

    /// Off the water: high from the lip, and only a little from everywhere else.
    fn leaps(&mut self, sea: &Sea, wave: &Wave, news: &mut Vec<News>) {
        let Wave { spot, face, .. } = *wave;
        let velocity = flat(self.velocity);
        let climbs = spot.speed - velocity.dot(spot.way());
        let rises = (sea.up(self.at() + velocity * 0.05, 0.05) - sea.up(self.at(), 0.0)) / 0.05;
        let at_lip = face.ahead < 0.55 * face.high && climbs > 0.4 && face.white < 0.6;
        self.velocity.y = if at_lip { (rises + 0.9 + 0.25 * climbs).clamp(FLIES.0, 5.6) } else { rises.clamp(-1.0, 1.0) + FLIES.1 };
        self.stance = Stance::Flies { seconds: 0.0, turned: 0.0, high: at_lip };
        news.push(News::Leaps);
    }

    fn flies(&mut self, sea: &Sea, wants: &Wants, news: &mut Vec<News>) {
        let Stance::Flies { mut seconds, mut turned, high } = self.stance else { return };
        seconds += STEP;
        self.velocity.y -= GRAVITY * STEP;
        let mut velocity = flat(self.velocity);
        if let Some(wave) = self.wave {
            // He goes up from it with the wave, and comes down in front of its crest.
            let (way, speed) = (wave.spot.way(), velocity.dot(wave.spot.way()));
            let wanted = wave.spot.speed + 1.3 * (0.75 * wave.face.high - wave.face.ahead).clamp(-0.6, 1.4);
            velocity += way * (wanted - speed).clamp(-15.0 * STEP, 15.0 * STEP);
        }
        let goes = heading_of(vec3(velocity.x, 0.0, velocity.y));
        let spins = if high && wants.steer.abs() > 0.3 && seconds > 0.06 {
            let whirls = wants.steer * SPINS;
            turned += whirls * STEP;
            whirls
        } else {
            // Without a key he brings the nose to where he goes.
            (7.0 * turn_between(self.heading, goes)).clamp(-5.0, 5.0)
        };
        self.yaws.go(spins, 0.035);
        self.heading = (self.heading + self.yaws.now * STEP).rem_euclid(TAU);
        (self.velocity.x, self.velocity.z) = (velocity.x, velocity.y);
        self.place += self.velocity * STEP;
        self.stance = Stance::Flies { seconds, turned, high };
        let level = sea.level(self.at());
        if self.place.y > level || self.velocity.y > 0.0 && seconds < 0.15 {
            return;
        }
        let (falls, off) = (self.velocity.y, turn_between(self.heading, goes).abs());
        self.velocity.y = 0.0;
        self.stance = Stance::Stands;
        if off > LANDS {
            return self.falls(vec3(velocity.x, 0.8, velocity.y), Why::Landing, news);
        }
        // He takes it with his knees.
        self.low.go(1.6, 0.03);
        self.steady = (self.steady - 0.05 * (-falls - 4.0).max(0.0)).max(0.15);
        self.level = Follow::at(self.place.y);
        news.push(News::Lands { seconds, turned });
    }

    /// Lies the board onto the water below it.
    fn floats(&mut self, sea: &Sea) {
        let (nose, at) = (self.ahead(), self.at());
        let side = right_of(nose);
        let level = |ahead: f32, aside: f32| sea.level(at + nose * ahead + side * aside);
        let ends = [level(0.70, 0.0), level(-0.70, 0.0)];
        let rails = [level(0.0, 0.30), level(0.0, -0.30)];
        let middle = level(0.0, 0.0);
        let stands = self.stands();
        // On its feet it glides on top of the water, and with him on his belly it lies in it.
        let sinks = if stands { 0.0 } else { 0.028 + 0.075 * self.seen.sits };
        let there = 0.5 * middle + 0.25 * (ends[0] + ends[1]) - sinks;
        let flies = matches!(self.stance, Stance::Flies { .. });
        if flies {
            self.level = Follow::at(self.place.y);
        } else {
            let below = if self.dives > 0.0 {
                let at = 1.0 - self.dives / DUCKS.0;
                DUCKS.1 * (PI * at).sin().powf(0.8)
            } else {
                0.0
            };
            self.level.go(there - below, 0.022);
            self.place.y = self.level.now;
        }
        let mut pitch = (ends[0] - ends[1]) / 1.4;
        let mut roll = (rails[1] - rails[0]) / 0.6;
        if self.dives > 0.0 {
            // Down first, and up again.
            pitch = 0.55 * -(TAU * (1.0 - self.dives / DUCKS.0)).sin();
            roll = 0.0;
        }
        pitch += 0.20 * self.seen.sits;
        let ahead3 = vec3(nose.x, 0.0, nose.y);
        let right3 = vec3(side.x, 0.0, side.y);
        let mut up = if flies {
            // In the air it follows the way that he flies.
            let rises = (self.velocity.y / flat(self.velocity).length().max(3.0)).clamp(-0.6, 0.8);
            Vec3::Y - ahead3 * rises
        } else {
            Vec3::Y - ahead3 * pitch.clamp(-1.3, 1.3) + right3 * roll.clamp(-1.4, 1.4)
        };
        if stands && !flies {
            // Whoever stands on it lays it over into its turn, and on a slope onto the rail in the wave.
            let speed = flat(self.velocity).length();
            let lays = (0.55 * self.yaws.now * speed / GRAVITY).clamp(-0.85, 0.85);
            up = up.normalize() + right3 * lays + Vec3::Y * 0.30;
        }
        self.up += (up.normalize() - self.up) * smoothing(STEP, if flies { 0.10 } else { 0.045 });
        self.turn = turned(ahead3, self.up);
    }

    /// How he holds himself on it.
    fn holds_himself(&mut self, wants: &Wants) {
        let heading = self.heading;
        let flies = matches!(self.stance, Stance::Flies { .. });
        let stands = self.stands();
        let seen = &mut self.seen;
        seen.time += STEP;
        if !stands {
            seen.stands = approach(seen.stands, 0.0, STEP / 0.5);
        }
        seen.ducks = approach(seen.ducks, f32::from(self.dives > 0.18), STEP / 0.22);
        // Whatever pulls at him: he leans against it.
        let pulls = if flies { Vec2::ZERO } else { self.pulls.clamp_length_max(11.0) };
        let against = self.turn.inverse() * vec3(pulls.x, GRAVITY, pulls.y);
        let upright = against.y.max(0.35 * GRAVITY);
        let lean = [against.x / upright, against.z / upright];
        for (tilt, wanted) in self.tilt.iter_mut().zip(lean) {
            tilt.go(if stands { wanted } else { 0.0 }, 0.055);
        }
        seen.tilt = vec2(self.tilt[0].now, self.tilt[1].now);
        let curves = (self.yaws.now / CARVES.2).clamp(-1.0, 1.0);
        self.twist.go(if flies { wants.steer } else { curves }, 0.06);
        seen.turns = self.twist.now;
        let covered = f32::from(self.covered > 0.0);
        let low = if flies {
            0.75
        } else {
            0.16 + 0.42 * curves.abs() + 0.30 * wants.weight.max(0.0) + 0.75 * covered + 0.35 * (1.0 - self.steady)
        };
        self.low.go(low.min(1.0), if flies { 0.09 } else { 0.10 });
        seen.low = self.low.now.min(1.0);
        seen.shakes = approach(seen.shakes, if self.steady < 0.75 { 1.2 * (1.0 - self.steady) } else { 0.0 }, STEP / 0.2);
        seen.grabs = approach(seen.grabs, f32::from(matches!(self.stance, Stance::Flies { seconds, .. } if seconds > 0.12)), STEP / 0.18);
        // Which side of the board the wave is on: to the left of the nose if he goes left.
        let (mut drags, mut sees) = (0.0, vec2(0.0, 0.0));
        if let Some(wave) = self.wave {
            let to_wave = -wave.spot.way();
            let left = -right_of(flat(way_of(heading))).dot(to_wave);
            if self.covered > 0.0 && stands {
                drags = left.signum();
            }
            if !stands && !flies {
                // On his belly he looks over his shoulder for the next one, if he does not go out to it.
                let near = wave.face.ahead / wave.spot.speed;
                let behind = -turn_between(heading, heading_of(vec3(to_wave.x, 0.0, to_wave.y)));
                if (0.0..5.0).contains(&near) && wave.face.high > 0.5 && self.number.is_none() {
                    sees.x = behind.clamp(-1.1, 1.1);
                }
            }
        }
        seen.drags = approach(seen.drags, drags, STEP / 0.3);
        if stands {
            // Into the turn, and along the wave.
            sees.x = -0.9 * curves;
            sees.y = if self.stance == Stance::Stands { 0.02 } else { 0.10 };
        }
        for (look, wanted) in self.looks.iter_mut().zip(sees.to_array()) {
            look.go(wanted, 0.12);
        }
        seen.looks = vec2(self.looks[0].now, self.looks[1].now);
    }
}
