//! Surfing. At three beaches of the island waves come in that break as they do in the world. There he takes a
//! board out of a rack, or one that stands in the sand, carries it into the sea under his arm and lies down on
//! it as soon as the water is deep enough. He paddles out, dives below the waves that have broken already,
//! waits where they begin to do so, and paddles to the beach as a good one comes. Once it takes him along he
//! stands up, and from there on `ride.rs` says what the board does and `judge.rs` what that is worth.
//!
//! Whoever falls swims, with the board on its leash beside him. In a heat three others surf against him.

mod judge;
mod ride;
#[cfg(test)]
mod tries;

use std::f32::consts::{PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use studio_assets::people::Joint;
use studio_core::right_of;
use studio_core::surf::{SPOTS, Spot};
use studio_town::Mesh;
use studio_town::beach::CampKind;
use studio_town::surfboard::{COLOURS, LONG, PLUG, WIDE, board, cuff, leash};

pub use judge::{Line, Records, Shown, Table};

use crate::body::{Aboard, Acted};
use crate::crowd::Luck;
use crate::door::ease;
use crate::follow::Surfs;
use crate::land::Land;
use crate::math::{heading_of, turn_between, way_of};
use crate::person::{FLOATS, WALK};
use crate::purse::{COIN, coins, written};
use crate::water::{By, Dip};
use crate::{Controls, Mover, Play, STEP, water};
use judge::{End, Judge, Result};
use ride::{DEEP, News, Ride, Sea, Stance, Wants, Why};

/// So close he has to be to a rack, to a board in the sand and to his own one, in metres.
const REACH: [f32; 3] = [3.0, 1.9, 2.6];
/// So many seconds it takes to get the board under his arm or from there, to get onto it, and off it.
const TAKES: f32 = 0.55;
const GETS_ON: f32 = 0.75;
const GETS_OFF: f32 = 0.60;
/// As he gets onto it, its nose is no further than this from where he looks, in radians.
const SWINGS: f32 = 1.9;
/// Nobody finds his board again from which he has gone so far away, in metres.
const FAR: f32 = 160.0;
/// He hears how it is done until he has ridden so many waves.
const LEARNS: u32 = 4;
/// So many seconds lie between two looks around for boards, and for so many he hears where they stand after he has
/// come to a beach.
const LOOKS: f32 = 0.2;
const HEARS: f32 = 30.0;
/// Where one waits for waves: so many metres closer to the beach than they begin to break there, and further
/// out, and so far beside the last place where they do.
const WAITS: (f32, f32, f32) = (6.0, 75.0, 30.0);
/// A wave that is so many seconds away is one to paddle for.
const COMES: f32 = 5.0;
/// The number of the wake among all that is in the water.
const WAKE: u32 = 0x2100_0000;
/// The leash is so long, in metres.
const LEASH: f32 = 2.5;

/// Where his board is.
#[derive(Clone, Debug, Default)]
enum Board {
    #[default]
    None,
    /// Under his right arm.
    Carried,
    /// Below him.
    Ridden(Box<Ride>),
    /// It floats or lies somewhere, on its leash or not, and on something so high that is not the ground.
    Loose(Box<Ride>, bool, Option<f32>),
}

#[derive(Default)]
pub(crate) struct Surfing {
    board: Board,
    /// Which of the boards it is.
    paint: usize,
    /// Seconds since that has changed, where the board was drawn before, and where his own frame was as he got onto
    /// it, as seen from the board.
    since: f32,
    from: Option<Mat4>,
    stood: Mat4,
    /// How he was on it as he got off, where it was as seen from him, and how much of that is left.
    leaves: Option<(Aboard, Mat4, f32)>,
    judge: Judge,
    /// He stands beside boards that he can take, and seconds until he looks again.
    near: bool,
    looks: f32,
    /// Which of the beaches he has come to, for how many seconds he still hears where its boards are, and the words
    /// for that.
    beach: Option<usize>,
    hears: f32,
    leads: Option<String>,
    says: Option<(String, f32)>,
    /// Water that is still to be thrown, less than one drop: by the board, and by the waves.
    owed: [f32; 2],
    /// The ankle that the leash hangs on, where the board was drawn last, and what it looks like.
    ankle: Option<Vec3>,
    shown: Option<Mat4>,
    drawn: Option<Mat4>,
    made: Option<(usize, Mesh)>,
}

/// Between two places, and up a little on the way.
fn lifted(from: Mat4, to: Mat4, share: f32) -> Mat4 {
    let (_, turn, place) = from.to_scale_rotation_translation();
    let (_, turns, goes) = to.to_scale_rotation_translation();
    let up = Vec3::Y * (0.25 * (PI * share).sin() * (goes - place).length().min(1.0));
    Mat4::from_rotation_translation(turn.slerp(turns, share), place.lerp(goes, share) + up)
}

/// How far outside of the line at which a usual wave begins to break somebody is there, in metres.
fn outside(spot: &Spot, own: Vec2) -> f32 {
    let aside = own.x - spot.peak;
    let peel = spot.peels[usize::from(aside >= 0.0)];
    own.y - (spot.breaks - spot.speed * aside.abs().min(spot.half) / peel)
}

/// Where something is for somebody who has to turn so far to look at it, in radians.
fn side(turn: f32) -> &'static str {
    match turn.to_degrees() {
        it if it.abs() < 40.0 => "ahead of you",
        it if it.abs() > 140.0 => "behind you",
        it if it > 0.0 => "to your right",
        _ => "to your left",
    }
}

/// Whether one waits for waves there.
fn waits_there(spot: &Spot, own: Vec2) -> bool {
    (-WAITS.0..WAITS.1).contains(&outside(spot, own)) && (own.x - spot.peak).abs() < spot.half + WAITS.2
}

impl Surfing {
    fn say(&mut self, words: impl Into<String>, seconds: f32) {
        self.says = Some((words.into(), seconds));
    }

    /// The board is somewhere else from now on.
    fn goes(&mut self, to: Board) {
        (self.board, self.since, self.from) = (to, 0.0, self.shown);
    }

    /// One step. Returns what is left of the keys to get on and off things, to do something with his hands and
    /// to jump.
    fn tend(&mut self, play: &mut Play, [enter, fish, jump]: [bool; 3]) -> [bool; 3] {
        self.since += STEP;
        if let Some((_, left)) = &mut self.says {
            *left -= STEP;
        }
        self.says.take_if(|it| it.1 <= 0.0);
        if let Some((_, _, left)) = &mut self.leaves {
            *left -= STEP / GETS_OFF;
        }
        self.leaves.take_if(|it| it.2 <= 0.0);
        if let Some(result) = self.judge.go_on(STEP, &mut play.pocket.surfing) {
            self.ends_heat(play, result);
        }
        self.throws_spray(play);
        let led = play.is_over() || play.story.as_ref().is_some_and(|it| it.leads());
        let rides = play.driving.is_some() || play.boarding.is_some() || play.is_aboard();
        let busy = led || rides || play.is_down() || play.is_climbing();
        match &self.board {
            Board::Carried if busy => self.puts_down(play),
            Board::Ridden(_) if led || rides || play.is_down() => self.lets_go(play),
            _ => {}
        }
        if self.judge.in_heat().is_some() && (led || rides || Spot::at(play.person.feet.xz()).is_none()) {
            self.judge.leaves_heat();
            self.say("You left the heat.", 3.0);
        }
        self.drifts(play);
        if busy {
            (self.near, self.leads) = (false, None);
            if rides {
                // He hears it again when he gets out.
                self.beach = None;
            }
            return [enter, fish, jump];
        }
        let (feet, swims) = (play.person.feet, is_afloat(play));
        match &self.board {
            Board::Ridden(_) => {
                if enter {
                    self.gets_off(play);
                } else if fish {
                    self.asks_for_heat(play);
                }
                return [false, false, jump];
            }
            Board::Loose(..) if self.is_close(play) => {
                // Beside a boat the keys that bring him aboard are for that.
                let boat = play.within_reach().is_some();
                if swims && (fish || (enter || jump) && !boat) {
                    self.gets_on(play);
                    return [false; 3];
                } else if fish && play.has_free_hands() {
                    play.pocket.sound("cloth", -4.0);
                    self.goes(Board::Carried);
                    return [enter, false, jump];
                }
            }
            Board::Carried if fish => {
                self.puts_down(play);
                return [enter, false, jump];
            }
            Board::Carried => {}
            _ => {
                self.looks -= STEP;
                if self.looks <= 0.0 {
                    self.looks = LOOKS;
                    self.near = !swims && play.has_free_hands() && !play.fishing.is_busy() && is_at_boards(play, feet);
                    self.guides(play);
                }
                if fish && self.near {
                    self.takes_one(play);
                    return [enter, false, jump];
                }
            }
        }
        [enter, fish, jump]
    }

    /// Whoever comes to one of the beaches on foot and has not surfed much yet hears where its boards are.
    fn guides(&mut self, play: &Play) {
        let (land, feet) = (&play.around.land, play.person.feet);
        let waves = land.swell.coasts && land.sea.is_some();
        let beach = SPOTS.iter().position(|it| waves && it.has_beach(feet.xz()));
        if beach != self.beach {
            (self.beach, self.hears) = (beach, HEARS);
        }
        self.hears -= LOOKS;
        let learns = play.pocket.surfing.rides < LEARNS;
        self.leads = None;
        if beach.is_some() && learns && self.hears > 0.0 && matches!(self.board, Board::None) && !play.fishing.is_busy() {
            let ways = land.settled.camps.iter().filter(|it| it.kind == CampKind::Boards).map(|it| it.foot - feet);
            self.leads = ways.min_by(|a, b| a.length().total_cmp(&b.length())).map(|it| {
                let far = 5.0 * (it.length() / 5.0).round().max(1.0);
                let turn = turn_between(play.follow.view().heading, heading_of(it));
                format!("You can surf here. The surfboards are {far:.0} m {}, at the tall flag.", side(turn))
            });
        }
    }

    /// Whether he can reach the board that he has left there.
    fn is_close(&self, play: &Play) -> bool {
        let Board::Loose(it, ..) = &self.board else { return false };
        let him = play.person.feet + Vec3::Y * if play.person.swims { FLOATS } else { 0.4 };
        // Any part of it will do.
        let far = it.place - him;
        let along = way_of(it.heading) * far.dot(way_of(it.heading)).clamp(-LONG, LONG);
        (far - along).length() < REACH[2]
    }

    /// Out of the rack, or out of the sand.
    fn takes_one(&mut self, play: &mut Play) {
        self.paint = (self.paint + 1) % COLOURS.len();
        self.shown = play.body.as_ref().map(|it| {
            let ahead = Mat4::from_rotation_translation(Quat::from_rotation_x(-1.35), vec3(-0.25, 1.05, 0.75));
            it.frame(play.person.feet, play.person.facing) * ahead
        });
        self.near = false;
        self.goes(Board::Carried);
        play.pocket.sound("cloth", -4.0);
    }

    /// It lies beside him from now on.
    fn puts_down(&mut self, play: &mut Play) {
        let (feet, facing) = (play.person.feet, play.person.facing);
        let at = feet + way_of(facing + 0.5 * PI) * 0.62 + way_of(facing) * 0.15;
        let ground = play.around.land.ground(at.xz());
        let floor = play.surface_below(at + Vec3::Y).map(|it| it.y).filter(|it| (it - ground).abs() > 0.10);
        let mut there = Ride::new(at.with_y(floor.unwrap_or(ground)), facing, Vec2::ZERO);
        there.velocity = play.person.velocity * 0.5;
        self.goes(Board::Loose(Box::new(there), false, floor));
        play.pocket.sound("cloth", -7.0);
    }

    /// He is somewhere else all of a sudden, as in a scene.
    fn lets_go(&mut self, play: &mut Play) {
        if let Board::Ridden(ride) = std::mem::take(&mut self.board) {
            play.person.dry = false;
            self.leaves = None;
            self.board = Board::Loose(ride, false, None);
        }
    }

    /// A board without him: it floats, or lies there.
    fn drifts(&mut self, play: &Play) {
        let feet = play.person.feet;
        let wet = play.person.swims || play.is_down() || play.person.wet(&play.around.land) > 0.25;
        let held = self.ankle.unwrap_or(feet);
        let Board::Loose(it, held_by, floor) = &mut self.board else { return };
        *held_by &= wet;
        let land = &play.around.land;
        let sea = Sea { land, time: play.time - play.behind };
        if let Some(floor) = *floor {
            it.lies_on(|_| floor);
        } else if sea.depth(it.at()) > 0.10 {
            it.drifts(&sea, held_by.then_some(held));
        } else {
            it.lies_on(|at| land.ground(at));
        }
        if it.place.distance(feet) > FAR {
            self.goes(Board::None);
        }
    }

    /// Onto the board: down from under his arm, or up to it out of the water.
    fn gets_on(&mut self, play: &mut Play) {
        let (feet, facing, velocity) = (play.person.feet, play.person.facing, play.person.velocity);
        let level = water::surface(&play.around.land, feet, play.time - play.behind).unwrap_or(feet.y + DEEP);
        let ride = match std::mem::take(&mut self.board) {
            Board::Loose(mut it, ..) => {
                // He swings it around, at least most of the way to where he looks himself.
                let off = turn_between(facing, it.heading);
                it.faces(facing + off.clamp(-SWINGS, SWINGS));
                (it.was, it.seen) = (Aboard::default(), Aboard::default());
                it
            }
            _ => Box::new(Ride::new(feet.with_y(level) + way_of(facing) * 0.35, facing, velocity.xz())),
        };
        // From there he comes along with the board, wherever that turns in the meantime.
        let own = ride.frame(1.0).inverse();
        self.stood = play.body.as_ref().map_or(Mat4::IDENTITY, |it| own * it.frame(feet, facing));
        self.goes(Board::Ridden(ride));
        self.leaves = None;
        (play.person.dry, play.person.swims) = (true, false);
        if let Some(hearing) = &mut play.hearing {
            hearing.plunge(1.8);
        }
    }

    /// From lying on it into the water beside it, or onto his feet if that is shallow.
    fn gets_off(&mut self, play: &mut Play) {
        let Board::Ridden(mut ride) = std::mem::take(&mut self.board) else { return };
        if ride.stands() {
            self.ends_ride(play, &ride, End::Gone);
        }
        let (seen, place, heading) = (ride.seen, ride.frame(1.0), ride.heading);
        let sea = Sea { land: &play.around.land, time: play.time - play.behind };
        let shallow = ride.depth < DEEP;
        // To the side that is further away from the beach nobody slips in front of his own board.
        let aside = if shallow { Vec2::ZERO } else { right_of(way_of(heading).xz()) * 0.62 };
        let at = ride.at() + aside;
        let ground = play.surface_below(vec3(at.x, sea.level(at) + 1.0, at.y)).map_or(play.around.land.ground(at), |it| it.y);
        let floats = (sea.level(at) - FLOATS).max(ground);
        play.person.put(vec3(at.x, floats, at.y), heading);
        play.person.velocity = ride.velocity.with_y(0.0) * 0.6;
        play.person.dry = false;
        play.person.swims = floats > ground + 0.02;
        if let Some(body) = &mut play.body {
            body.comes_off(&play.person);
            let own = body.frame(play.person.feet, heading);
            self.leaves = Some((seen, own.inverse() * place, 1.0));
        }
        if shallow {
            self.goes(Board::Carried);
        } else {
            ride.seen = Aboard::default();
            ride.velocity *= 0.5;
            self.board = Board::Loose(ride, true, None);
            if let Some(hearing) = &mut play.hearing {
                hearing.plunge(2.2);
            }
        }
    }

    /// He falls into the water at this speed, and the board goes its own way as far as the leash lets it.
    fn falls(&mut self, play: &mut Play, velocity: Vec3, why: Why) {
        let as_seen = self.poses(play, 1.0);
        let Board::Ridden(mut ride) = std::mem::take(&mut self.board) else { return };
        let ahead = way_of(ride.heading);
        // Off the side of the board, head first if the lip has hit him.
        let spin = ahead.cross(Vec3::Y) * if why == Why::Lip { -2.6 } else { 1.8 } + ahead * 2.2 * ride.side;
        ride.velocity = velocity.with_y(0.0) * 0.75;
        ride.seen = Aboard::default();
        let at = ride.place;
        self.board = Board::Loose(ride, true, None);
        play.person.dry = false;
        play.splasher.crown(at, 4.0, 0.45, velocity.with_y(0.0) * 0.5, play.time);
        play.feels.shake(0.85, 0.55, 0.5);
        if !as_seen.is_some_and(|it| play.washes_off(&it, velocity, spin)) {
            // Without bones to fall with he swims at once.
            play.person.put(vec3(at.x, at.y - FLOATS, at.z), play.person.facing);
            play.person.swims = true;
        }
        if let Some(hearing) = &mut play.hearing {
            hearing.plunge(4.5);
        }
    }

    /// One step of the physics while he is on it. Returns whether he is.
    fn rides(&mut self, play: &mut Play, controls: &Controls, jump: bool, time: f32) -> bool {
        if matches!(self.board, Board::Carried) && self.since > TAKES && play.person.wet(&play.around.land) > DEEP {
            self.gets_on(play);
        }
        let Board::Ridden(ride) = &mut self.board else { return false };
        if ride.at().distance(play.person.feet.xz()) > 6.0 {
            // Somebody has put him somewhere else.
            self.lets_go(play);
            return false;
        }
        let wants = Wants {
            way: (play.wish(controls) / WALK).clamp_length_max(1.0),
            hurries: controls.run,
            steer: controls.go.x.clamp(-1.0, 1.0),
            weight: controls.go.y.clamp(-1.0, 1.0),
            hops: jump,
        };
        let land = play.around.land.clone();
        let news = ride.go_on(&Sea { land: &land, time }, &wants);
        // His feet are on the deck, or below it as long as he lies there.
        let low = Vec3::Y * (0.85 * (1.0 - ride.seen.stands));
        play.person.carry(ride.place - low, ride.heading, ride.velocity);
        (play.person.dry, play.person.swims) = (true, false);
        if matches!(ride.stance, Stance::Stands | Stance::Flies { .. })
            && let Some(moment) = ride.moment()
        {
            self.judge.sees(&moment, STEP);
        }
        self.sprays(play, time);
        for it in news {
            self.hears(play, it);
        }
        true
    }

    fn hears(&mut self, play: &mut Play, news: News) {
        let Board::Ridden(ride) = &self.board else { return };
        let (place, wave, velocity) = (ride.place, ride.wave, ride.velocity);
        let mut splash = |falls: f32, wide: f32| {
            play.splasher.crown(place, falls, wide, velocity.with_y(0.0) * 0.6, play.time);
            if let Some(hearing) = &mut play.hearing {
                hearing.plunge(falls);
            }
        };
        match news {
            // It lifts him, and off he goes.
            News::Caught => play.feels.shake(0.30, 0.10, 0.35),
            News::Rises => {
                if let Some(wave) = wave {
                    self.judge.begins(wave.roller.high, wave.face.passed);
                }
            }
            News::Ducks => splash(2.0, 0.30),
            News::Flat => self.say("No wave takes you along here. Wait for one, and paddle to the beach with it.", 3.0),
            News::Leaps => splash(1.6, 0.20),
            News::Lands { seconds, turned } => {
                splash(2.0 + 2.0 * seconds, 0.35);
                play.feels.shake(0.25 + 0.35 * seconds, 0.20, 0.16);
                self.judge.lands(seconds, turned);
            }
            News::Ends(how) => {
                let Board::Ridden(ride) = std::mem::take(&mut self.board) else { return };
                self.ends_ride(play, &ride, how);
                self.board = Board::Ridden(ride);
            }
            News::Falls(velocity, why) => self.falls(play, velocity, why),
            // Up to his knees he takes it under his arm.
            News::Ashore => self.gets_off(play),
        }
    }

    fn ends_ride(&mut self, play: &mut Play, ride: &Ride, how: End) {
        let Some(spot) = ride.wave.map(|it| it.spot).or_else(|| Spot::at(ride.at())) else { return };
        let before = play.pocket.surfing;
        let score = self.judge.ends(how, spot, &mut play.pocket.surfing);
        let at = SPOTS.iter().position(|it| it.name == spot.name).unwrap_or(0);
        if score > before.best[at] && before.best[at] > 0.0 && score >= 3.0 {
            self.say(format!("New best wave at {}: {score:.1}", spot.name), 4.0);
        }
    }

    /// He wants to surf against others.
    fn asks_for_heat(&mut self, play: &Play) {
        let Board::Ridden(ride) = &self.board else { return };
        let own = ride.wave.filter(|_| !ride.stands()).map(|it| (it.spot, it.own));
        if let Some(left) = self.judge.in_heat() {
            let left = left.max(0.0) as i32;
            self.say(format!("The heat goes on for {}:{:02}. Your two best waves count.", left / 60, left % 60), 3.0);
        } else if let Some((spot, _)) = own.filter(|(spot, own)| waits_there(spot, *own)) {
            self.judge.starts_heat(spot, &mut Luck::new(u64::from(play.time.to_bits())));
            self.say("The heat is on: five minutes, and your two best waves count.", 5.0);
        } else if !ride.stands() {
            self.say("Paddle out to where the waves begin to break. There you can start a heat.", 3.5);
        }
    }

    fn ends_heat(&mut self, play: &mut Play, it: Result) {
        let place = ["", "first", "second", "third", "last"][it.place.min(4)];
        if it.prize > 0 {
            let prize = coins(it.prize as f32).max(COIN);
            play.pocket.purse.earn("Surf heat", prize);
            self.say(format!("You won the heat with {:.1} points and get {}!", it.score, written(prize)), 7.0);
        } else {
            self.say(format!("You came {place} with {:.1} points. Press [E] out there for another heat.", it.score), 6.0);
        }
    }

    /// What the board throws up: a fan from its edge in every turn, and a little all the time.
    fn sprays(&mut self, play: &mut Play, time: f32) {
        let Board::Ridden(ride) = &self.board else { return };
        let speed = ride.velocity.xz().length();
        if ride.stance != Stance::Stands || speed < 2.0 {
            return;
        }
        let turns = ride.seen.turns;
        let fast = (speed / 6.0).min(1.6);
        self.owed[0] += STEP * (14.0 * fast + 150.0 * turns.abs().powf(1.4) * fast * fast);
        let (ahead, now) = (way_of(ride.heading), ride.frame(1.0));
        let right = vec3(-ahead.z, 0.0, ahead.x);
        // Out of the turn it flies.
        let out = -right * turns.signum();
        let level = water::surface(&play.around.land, ride.place, time).unwrap_or(ride.place.y);
        while self.owed[0] >= 1.0 {
            self.owed[0] -= 1.0;
            let splasher = &mut play.splasher;
            let along = splasher.between(-0.95, -0.35);
            let edge = splasher.between(0.6, 1.0) * WIDE * turns.signum();
            let from = now.transform_point3(vec3(-edge, 0.02, along));
            let hard = turns.abs() * fast;
            let up = splasher.between(0.5, 1.2) + 3.6 * hard * splasher.between(0.4, 1.0);
            let aside = (0.4 + 3.2 * hard) * splasher.between(0.4, 1.1);
            let velocity = ride.velocity * splasher.between(0.25, 0.6) + out * aside + Vec3::Y * up;
            let size = splasher.between(0.05, 0.10) + 0.10 * hard * splasher.luck();
            if splasher.luck() < 0.55 {
                splasher.toss(from.with_y(from.y.max(level)), velocity, size, level);
            } else {
                splasher.throw(from.with_y(from.y.max(level)), velocity, 1.4 * size, level);
            }
        }
    }

    /// The lip of a wave throws water up where it comes down, close to him.
    fn throws_spray(&mut self, play: &mut Play) {
        let (land, time) = (play.around.land.clone(), play.time - play.behind);
        let at = play.person.feet.xz();
        let Some(spot) = Spot::at(at).filter(|_| land.swell.coasts && land.sea.is_some()) else { return };
        let sea = Sea { land: &land, time };
        let own = spot.own(at);
        self.owed[1] += STEP * 34.0;
        while self.owed[1] >= 1.0 {
            self.owed[1] -= 1.0;
            let luck = play.splasher.luck();
            // One of the last waves, on one of the two sides on which it breaks.
            let side = if play.splasher.luck() < 0.5 { -1.0 } else { 1.0 };
            let first = spot.around(own, sea.depth(at), time)[1].0.number;
            let roller = spot.roller(first + (3.0 * luck) as i32 - 1, time);
            let peel = spot.peels[usize::from(side > 0.0)];
            // So long ago the lip has come down there.
            let since = play.splasher.between(0.1, 1.5);
            let right = roller.peak + side * peel * ((spot.breaks - roller.at) / spot.speed - since);
            let there = vec2(right, roller.at - 0.9 * roller.high);
            let gone = (right - roller.peak) * side;
            let world = spot.world(there);
            if !(0.0..spot.half).contains(&gone) || world.distance(at) > 90.0 || sea.depth(world) < 0.6 {
                continue;
            }
            let level = sea.level(world);
            let up = play.splasher.between(1.0, 2.9) * roller.high.sqrt();
            let way = spot.way() * spot.speed * play.splasher.between(0.7, 1.25);
            let size = play.splasher.between(0.25, 0.6) * (0.5 + 0.25 * roller.high);
            play.splasher.throw(vec3(world.x, level + 0.05, world.y), vec3(way.x, up, way.y), size, level);
        }
    }

    /// How he is drawn on it, or as he has just got off it.
    fn poses(&self, play: &Play, share: f32) -> Option<Acted> {
        let body = play.body.as_ref()?;
        if let Board::Ridden(ride) = &self.board {
            let on = ease(0.0, GETS_ON, self.since - STEP + share * STEP);
            let now = ride.frame(share);
            return body.surfs(&Aboard::between(&ride.was, &ride.seen, share), now, now * self.stood, on);
        }
        let (seen, place, left) = self.leaves.as_ref()?;
        let (feet, facing) = play.person.shown(share);
        let own = body.frame(feet, facing);
        body.surfs(seen, own * *place, own, ease(0.0, 1.0, *left))
    }

    /// Draws the board and its leash, while his bones are there.
    pub(crate) fn build(&mut self, play: &Play, bones: Option<&[Joint]>, mesh: &mut Mesh, movers: &mut Vec<Mover>) {
        let share = play.behind / STEP;
        let body = play.body.as_ref();
        let ankle = bones.zip(body).and_then(|(bones, body)| body.ankle(bones));
        self.ankle = ankle.map(|it| it.0);
        let now = match &self.board {
            Board::None => None,
            Board::Carried => body.and_then(|it| it.board_under_arm(bones)),
            Board::Ridden(it) | Board::Loose(it, ..) => Some(it.frame(share)),
        };
        let Some(now) = now else {
            (self.shown, self.drawn) = (None, None);
            return;
        };
        let goes = ease(0.0, if matches!(self.board, Board::Ridden(_)) { GETS_ON } else { TAKES }, self.since + share * STEP);
        let now = self.from.filter(|_| goes < 1.0).map_or(now, |from| lifted(from, now, goes));
        self.shown = Some(now);
        if self.made.as_ref().is_none_or(|it| it.0 != self.paint) {
            let mut own = Mesh::default();
            board(&mut own, COLOURS[self.paint % COLOURS.len()]);
            self.made = Some((self.paint, own));
        }
        let Some((_, own)) = &self.made else { return };
        let mut there = Mesh::default();
        there.put(own, now);
        Mover::show(&there, now, &mut self.drawn, mesh, movers);
        let tied = matches!(self.board, Board::Ridden(_) | Board::Loose(_, true, _));
        if let Some((ankle, up)) = ankle.filter(|_| tied) {
            let end = now.transform_point3(PLUG);
            let far = ankle.distance(end);
            // What is left of it hangs down, and floats on the water.
            let slack = (0.6 * (LEASH * LEASH - far * far).max(0.0)).sqrt().min(0.9);
            let time = play.time;
            let floats = |at: Vec3| water::surface(&play.around.land, at, time).map_or(at, |it| at.with_y(at.y.max(it - 0.06)));
            let aside = now.transform_vector3(Vec3::X);
            let places = (0..=10).map(|it| {
                let along = it as f32 / 10.0;
                let bow = (PI * along).sin();
                let at = ankle.lerp(end, along) - Vec3::Y * (0.55 * slack * bow) + aside * (0.30 * slack * (TAU * along).sin());
                if it == 0 || it == 10 { at } else { floats(at) }
            });
            leash(mesh, &places.collect::<Vec<_>>());
            cuff(mesh, ankle, up);
        }
    }

    /// The wake of the board.
    pub(crate) fn dip(&self, play: &Play) -> Option<Dip> {
        let share = play.behind / STEP;
        let Board::Ridden(ride) = &self.board else { return None };
        if matches!(ride.stance, Stance::Flies { .. }) || ride.is_below() {
            return None;
        }
        let (_, turn, place) = ride.frame(share).to_scale_rotation_translation();
        let ahead = (turn * Vec3::Z).xz().normalize_or(Vec2::Y);
        Some(Dip {
            key: WAKE,
            by: By::Somebody,
            middle: place.xz(),
            way: ahead,
            half: vec2(0.80, 0.20),
            depth: 0.07 + 0.05 * ride.seen.turns.abs(),
            most: 0.12,
            churns: if ride.stands() { 0.85 } else { 0.15 },
            ..Dip::default()
        })
    }
}

/// How fast the water rushes along below his board, in metres a second, how hard that turns, from 0 to 1, and whether
/// the wave comes down over him.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rush {
    pub speed: f32,
    pub turns: f32,
    pub covered: bool,
}

/// Where one can surf: the rack of boards closest to the waves, or a single board, and what the beach is called.
pub fn spots(land: &Land) -> Vec<(Vec2, &'static str)> {
    if !land.swell.coasts || land.sea.is_none() {
        return Vec::new();
    }
    let place = |spot: &Spot| {
        let peak = spot.world(vec2(spot.peak, 0.0));
        let closest = |kind: CampKind| {
            let there = land.settled.camps.iter().filter(|it| it.kind == kind).map(|it| it.foot.xz()).filter(|it| spot.has_beach(*it));
            there.min_by(|a, b| a.distance(peak).total_cmp(&b.distance(peak)))
        };
        closest(CampKind::Boards).or_else(|| closest(CampKind::Board)).unwrap_or(peak)
    };
    SPOTS.iter().map(|it| (place(it), it.name)).collect()
}

/// Whether he is out where nobody can stand, also while a wave has just dropped him.
fn is_afloat(play: &Play) -> bool {
    let land = &play.around.land;
    play.person.swims || !play.person.grounded && land.sea.is_some_and(|sea| sea - land.ground(play.person.feet.xz()) > FLOATS)
}

/// Whether there are boards that he can take beside that place.
fn is_at_boards(play: &Play, feet: Vec3) -> bool {
    play.around.land.settled.camps.iter().any(|it| {
        let reach = match it.kind {
            CampKind::Boards => REACH[0],
            CampKind::Board => REACH[1],
            _ => return false,
        };
        it.foot.distance(feet) < reach
    })
}

impl Play {
    /// He is on a surfboard.
    pub fn is_surfing(&self) -> bool {
        matches!(self.surfing.board, Board::Ridden(_))
    }

    /// He has one under his arm, or is on it: his hands are not free for anything else.
    pub(crate) fn has_a_board(&self) -> bool {
        matches!(self.surfing.board, Board::Ridden(_) | Board::Carried)
    }

    /// He needs a hand for something else: a board that he carries is put down. Returns false while he is on it.
    pub(crate) fn frees_a_hand(&mut self) -> bool {
        let mut surfing = std::mem::take(&mut self.surfing);
        if matches!(surfing.board, Board::Carried) {
            surfing.puts_down(self);
        } else if matches!(surfing.board, Board::Ridden(_)) {
            surfing.say("The phone stays in its dry bag while you surf.", 2.5);
        }
        self.surfing = surfing;
        !self.is_surfing()
    }

    /// One step of all that is about surfing. The keys to get on and off things, to do something with his hands
    /// and to jump may be meant for the board: returns what is left of them.
    pub(crate) fn tend_surfing(&mut self, keys: [bool; 3]) -> [bool; 3] {
        let mut surfing = std::mem::take(&mut self.surfing);
        let left = surfing.tend(self, keys);
        self.surfing = surfing;
        let carries = matches!(self.surfing.board, Board::Carried);
        if let Some(body) = &mut self.body {
            body.board = (body.board + if carries { STEP } else { -STEP } / (0.6 * TAKES)).clamp(0.0, 1.0);
        }
        left
    }

    /// The board moves him on, if he is on one.
    pub(crate) fn surfs(&mut self, controls: &Controls, jump: bool, time: f32) -> bool {
        let mut surfing = std::mem::take(&mut self.surfing);
        let rides = surfing.rides(self, controls, jump, time);
        self.surfing = surfing;
        rides
    }

    pub(crate) fn surfs_as(&self, share: f32) -> Option<Acted> {
        self.surfing.poses(self, share)
    }

    /// What the camera has to know about it.
    pub(crate) fn surfs_there(&self, share: f32) -> Option<Surfs> {
        let Board::Ridden(ride) = &self.surfing.board else { return None };
        let place = ride.frame(share).w_axis.truncate();
        let along = ride.wave.filter(|_| ride.stands()).map(|it| {
            let (way, right) = (it.spot.way(), right_of(it.spot.way()) * ride.side);
            (heading_of(vec3(right.x, 0.0, right.y)), vec3(way.x, 0.0, way.y))
        });
        Some(Surfs { place, along, covered: ride.covered > 0.0, high: ride.wave.map_or(0.0, |it| it.face.high) })
    }

    /// What the screen shows of his ride and of a heat, if there is anything.
    pub fn surf_table(&self) -> Option<Table> {
        self.surfing.judge.table(Spot::at(self.person.feet.xz()), &self.pocket.surfing)
    }

    /// What the water below his board does, as long as that touches it.
    pub(crate) fn surf_rush(&self) -> Option<Rush> {
        let Board::Ridden(ride) = &self.surfing.board else { return None };
        let touches = !matches!(ride.stance, Stance::Flies { .. }) && !ride.is_below();
        touches.then(|| Rush { speed: ride.velocity.xz().length(), turns: ride.seen.turns.abs(), covered: ride.covered > 0.0 })
    }

    /// A hint about surfing, if there is something to say, and how much of it is seen. The keys in it stand in
    /// brackets.
    pub fn surf_line(&self) -> Option<(String, f32)> {
        if self.story.as_ref().is_some_and(|it| it.leads()) || self.is_over() {
            return None;
        }
        let it = &self.surfing;
        if let Some((words, left)) = &it.says {
            return Some((words.clone(), (left / 0.4).min(1.0)));
        }
        let learns = self.pocket.surfing.rides < LEARNS;
        let words = match &it.board {
            Board::None if it.near => "Press [E] to take a surfboard.",
            Board::None => return it.leads.clone().map(|words| (words, 1.0)),
            Board::Carried if learns || it.since < 5.0 => "Walk into the sea to surf. Press [E] to put the board down.",
            Board::Loose(..) if self.is_down() || !it.is_close(self) => return None,
            Board::Loose(..) if is_afloat(self) => "Press [F] to get back on the board.",
            Board::Loose(..) => "Press [E] to pick up the surfboard.",
            Board::Ridden(ride) if ride.is_caught() => "Press [Space|X] to stand up!",
            Board::Ridden(ride) if ride.stands() && learns => "Turn with [A|Left stick] [D|]. Lean with [W|Left stick] [S|] to go faster or slower. [Space|X] jumps off the top of the wave.",
            Board::Ridden(ride) if ride.stands() || self.surfing.judge.in_heat().is_some() && !learns => return None,
            Board::Ridden(ride) => {
                let Some(wave) = ride.wave else { return Some(("There are no waves to surf here. The map shows where there are.".into(), 1.0)) };
                let comes = wave.face.ahead / wave.spot.speed;
                if !waits_there(wave.spot, wave.own) {
                    if outside(wave.spot, wave.own) < 0.0 && learns {
                        "Paddle out to where the waves begin to break. [Space|X] dives under a wave."
                    } else {
                        return None;
                    }
                } else if learns && wave.face.high > 0.6 * wave.spot.high && (0.5..COMES).contains(&comes) {
                    "Here comes a wave: turn to the beach and paddle!"
                } else if self.surfing.judge.in_heat().is_some() {
                    return None;
                } else if learns {
                    "Wait here for a big wave. Press [E] to surf a heat against others."
                } else {
                    "Press [E] to surf a heat against others."
                }
            }
            _ => return None,
        };
        Some((words.into(), 1.0))
    }
}
