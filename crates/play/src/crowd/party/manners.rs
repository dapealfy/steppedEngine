//! What the guests of a club do who do not dance, and those who work there: how they sit on
//! chairs, stools and sofas, hold a glass and drink from it, lean on the bar, shake drinks
//! and play the music. Those who eat somewhere sit the same way. Everything is told by where
//! hands, feet and hips are.

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec2, Vec3, vec2, vec3};
use studio_assets::crowd::Glass;
use studio_assets::people::Joint;

use super::dance::{nods, pulse};
use crate::crowd::bones::*;
use crate::crowd::gait::turned_out;
use crate::crowd::rise::{End, Held, hand_to, nod};

/// Begins and ends slowly, from 0 to 1.
pub fn ease(share: f32) -> f32 {
    share * share * (3.0 - 2.0 * share)
}

/// A foot whose ankle would be above this place if it were flat on the ground. It points
/// outwards by so many radians, and its heel is raised by so many degrees around the ball.
/// All of it may be lifted off the ground.
pub fn planted(bones: &Bones, side: usize, place: Vec2, out: f32, raised: f32, lift: f32) -> End {
    let (high, ball) = (bones.measures.ankle, bones.measures.ball);
    let turn = Quat::from_rotation_y(SIDES[side] * out);
    let tips = nod(raised);
    let at = vec3(place.x, lift, place.y) + turn * (Vec3::Z * ball + tips * vec3(0.0, high, -ball));
    End { at, turn: turn * tips * turned_out(bones, side).inverse(), bends: turn * vec3(0.0, 0.25, 1.0) }
}

/// A hand around a glass whose middle is there: which way is up for it, and where the
/// fingers go around it.
pub fn gripping(bones: &Bones, side: usize, glass: Vec3, up: Vec3, fingers: Vec3, bends: Vec3) -> End {
    let size = bones.measures.scale;
    let fingers = (fingers - up * fingers.dot(up)).normalize_or(Vec3::Z);
    let palm = if side == 0 { fingers.cross(up) } else { up.cross(fingers) };
    End { at: glass - fingers * 0.085 * size - palm * 0.040 * size, turn: hand_to(bones, side, fingers, palm), bends }
}

/// Where a glass is that a hand holds, in the frame of whoever holds it.
pub fn in_hand(bones: &Bones, side: usize, placed: &[Joint]) -> glam::Mat4 {
    let size = bones.measures.scale;
    let first = SHOULDER[side];
    let hand = placed[first + HAND];
    let fingers = (bones.at[first + FINGERS] - bones.at[first + HAND]).normalize();
    let palm = vec3(-SIDES[side], 0.0, 0.0);
    let palm = (palm - fingers * palm.dot(fingers)).normalize();
    let up = if side == 0 { palm.cross(fingers) } else { fingers.cross(palm) };
    let turn = Quat::from_mat3(&glam::Mat3::from_cols(up.cross(-fingers), up, -fingers));
    let at = hand.place + hand.turn * (fingers * 0.085 + palm * 0.040) * size;
    glam::Mat4::from_rotation_translation((hand.turn * turn).normalize(), at)
}

/// Where the mouth is of somebody whose trunk is placed.
pub fn mouth(bones: &Bones, placed: &[Joint]) -> Vec3 {
    let head = placed[HEAD];
    head.place + head.turn * (vec3(0.0, 0.030, 0.118) * bones.measures.scale)
}

/// Takes a glass from where it rests to the mouth. `sip` goes from 0 to 1 and back.
pub fn drinks(bones: &Bones, held: &mut Held, (side, glass): (usize, Glass), rests: Vec3, sip: f32, placed: &mut Vec<Joint>) {
    let size = bones.measures.scale;
    let own = SIDES[side];
    let sip = ease(sip.clamp(0.0, 1.0));
    let lifted = ease(((sip - 0.55) / 0.45).clamp(0.0, 1.0));
    held.head = nod(-9.0 * lifted) * held.head;
    held.trunk(bones, 0.0, placed);
    let tilt = (0.95 * lifted).sin_cos();
    let up = held.head * vec3(0.0, tilt.1, -tilt.0);
    // The rim is what touches the lips.
    let there = mouth(bones, placed) - up * glass.rim() + held.head * vec3(0.0, 0.0, 0.026);
    // It goes up in a bow, and not through the chest.
    let bow = vec3(0.05 * own, 0.0, 0.09) * size * (PI * sip).sin();
    let glass = rests.lerp(there, sip) + bow;
    let up = Vec3::Y.lerp(up, sip).normalize();
    let fingers = vec3(-0.45 * own, 0.0, 0.90).lerp(vec3(-0.95 * own, 0.05, 0.12), sip);
    let bends = vec3(0.60 * own, -0.75, -0.40).lerp(vec3(0.80 * own, -0.65, 0.10), sip);
    held.hands[side] = gripping(bones, side, glass, up, fingers, bends);
}

/// Takes a bite from between the fingers of a hand, which lies on the table before and after that. `bite` goes from 0 to 1
/// and back.
fn eats(bones: &Bones, held: &mut Held, side: usize, bite: f32, placed: &mut Vec<Joint>) {
    let (own, bite) = (SIDES[side], ease(bite));
    // The head comes down to meet the hand.
    held.chest = nod(4.0 * bite) * held.chest;
    held.head = nod(5.0 * bite) * held.head;
    held.trunk(bones, 0.0, placed);
    let there = mouth(bones, placed) + held.head * vec3(0.0, -0.015, 0.03);
    let hand = gripping(bones, side, there, vec3(0.25 * own, 0.95, 0.20).normalize(), vec3(-0.62 * own, 0.45, -0.64), vec3(0.75 * own, -0.70, -0.05));
    let mut lifted = held.hands[side].toward(&hand, bite);
    // On its way it goes ahead of the chest.
    lifted.at += vec3(0.04 * own, 0.0, 0.07) * bones.measures.scale * (PI * bite).sin();
    held.hands[side] = lifted;
}

/// What somebody sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chair {
    /// At a table.
    Table,
    /// On a high stool, mostly at a bar.
    Stool,
    /// Something soft for more than one, with a back beside them.
    Sofa,
    /// Something soft for one.
    Armchair,
}

/// Where somebody sits.
#[derive(Clone, Copy, Debug)]
pub struct Seat {
    pub chair: Chair,
    /// Above the floor.
    pub high: f32,
    /// Where the arms can rest at both sides: how far from the middle, and how high above it.
    pub arms: [Option<Vec2>; 2],
    /// The top of the back at both sides: how high above the seat, and how far behind it.
    pub back: [Option<Vec2>; 2],
}

/// What somebody is doing who sits, stands around or works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Rests,
    /// Tells something, with their hands.
    Talks,
    Drinks,
    /// Takes something from the table to the mouth.
    Eats,
    /// Lets the music carry them.
    Nods,
    /// Behind the bar: wipes it, shakes a drink, pours one, and hands it over.
    Wipes,
    Shakes,
    Pours,
    Hands,
    /// Behind the desk: turns knobs, listens with one ear, and lifts an arm to the crowd.
    Mixes,
    Cues,
    Lifts,
}

/// Everything that a pose depends on.
#[derive(Clone, Copy, Debug)]
pub struct Mood {
    pub act: Act,
    /// Seconds since it began, and how long it takes.
    pub since: f32,
    pub lasts: f32,
    /// Their own time in seconds, the beat of the music, and how much they feel it.
    pub time: f32,
    pub beat: f32,
    pub feels: f32,
    /// Where they look: radians to the left, and up.
    pub gaze: Vec2,
    /// From 0 to 1 by chance, the same for as long as they are there.
    pub chance: f32,
    /// The hand that holds a glass, and what kind of one.
    pub glass: Option<(usize, Glass)>,
}

impl Mood {
    fn wave(&self, speed: f32, seed: f32) -> f32 {
        (self.time * speed + seed + self.chance * 20.0).sin()
    }

    /// From 0 to 1 and back, while an act goes on.
    fn fades(&self, quick: f32) -> f32 {
        ease((self.since / quick).min((self.lasts - self.since) / quick).clamp(0.0, 1.0))
    }

    /// How far a glass is on its way to the mouth: up, a sip, and down again.
    fn sip(&self) -> f32 {
        if self.act == Act::Drinks { (self.since / 1.05).min((self.lasts - self.since) / 1.15).clamp(0.0, 1.0) } else { 0.0 }
    }

    /// The same for something to eat.
    fn bite(&self) -> f32 {
        if self.act == Act::Eats { (self.since / 0.85).min((self.lasts - self.since) / 0.95).clamp(0.0, 1.0) } else { 0.0 }
    }
}

/// How high tables and bars are, in metres.
const TABLE: f32 = 0.775;
pub const COUNTER: f32 = 1.135;

/// How somebody sits. In their own frame they are right above the middle of the seat.
/// Nobody lays one leg over the other in a `long` skirt.
pub fn sits(bones: &Bones, seat: &Seat, mood: &Mood, [woman, long]: [bool; 2], placed: &mut Vec<Joint>) -> Held {
    let size = bones.measures.scale;
    let chance = mood.chance;
    let Seat { chair, high, arms, back } = *seat;
    let soft = matches!(chair, Chair::Sofa | Chair::Armchair);
    // Some sit upright, and others hang in their chairs.
    let lazy = (chance * 7.13).fract();
    let breath = 0.7 * mood.wave(1.45, 0.0);
    let slow = mood.wave(0.23, 3.0);
    // Whoever talks or drinks sits up a little.
    let busy = if matches!(mood.act, Act::Talks | Act::Drinks | Act::Eats) { mood.fades(0.9) } else { 0.0 };
    // What they do with their hands and legs in between. Some bend forward and lay their
    // arms on their thighs.
    let way = (chance * 5.39).fract();
    let stoops = soft && way < 0.20;
    let over = usize::from(chance > 0.5);
    let crosses = soft && !stoops && !long && (chance * 11.7).fract() < if woman { 0.60 } else { 0.25 };
    let [pelvis, chest] = match chair {
        Chair::Table => [-7.0 - 4.0 * lazy, 5.0 - 9.0 * lazy + 3.0 * slow + 2.0 * busy],
        Chair::Stool => [3.0 + 3.0 * lazy, 9.0 + 6.0 * lazy + 2.0 * slow + 2.0 * busy],
        _ if stoops => [2.0, 30.0 + 7.0 * lazy + 2.0 * slow - 14.0 * busy],
        _ => [-15.0 - 7.0 * lazy, -9.0 - 9.0 * lazy + 3.0 * slow + 6.0 * busy],
    };
    let beats = mood.feels * if mood.act == Act::Nods { 1.0 } else { 0.4 };
    let yaw = Quat::from_rotation_y(0.30 * mood.gaze.x);
    let hips = vec3(0.0, high + 0.088 * size, if soft { -0.06 } else { -0.02 } * size);
    let apart = if crosses { 0.02 } else if woman { 0.075 } else { 0.13 + 0.05 * lazy };
    let feet = [0, 1].map(|side| {
        let own = SIDES[side];
        // One foot is further ahead than the other.
        let uneven = if (chance > 0.5) == (side == 0) { 1.0 } else { -1.0 };
        // A foot taps to the music.
        let taps = if uneven > 0.0 { 15.0 * beats * (1.0 - pulse(mood.beat)) } else { 0.0 };
        if crosses && side == over {
            // This leg lies over the other one, and its foot swings a little.
            let swings = 5.0 * mood.wave(0.8, 2.0) + 8.0 * beats * (1.0 - pulse(mood.beat));
            let turn = Quat::from_rotation_y(-0.30 * own) * nod(24.0 + swings);
            let at = hips + vec3(-0.13 * own, -0.25, 0.63) * size;
            return End { at, turn: turn * turned_out(bones, side).inverse(), bends: vec3(-0.10 * own, 1.0, 0.25) };
        }
        match chair {
            Chair::Stool => {
                let up = (high - 0.47 * size).max(0.0);
                let mut foot = planted(bones, side, vec2(0.10 * own * size, (0.20 + 0.03 * uneven) * size), 0.15, 8.0, up);
                foot.bends = vec3(0.35 * own, 0.35, 0.9);
                foot
            }
            _ => {
                let ahead = if stoops || crosses { 0.41 } else if soft { 0.47 } else { 0.37 } + 0.05 * uneven + 0.05 * lazy;
                let mut foot = planted(bones, side, vec2(apart * 1.1 * own * size, ahead * size - bones.measures.ball * 0.4), 0.14, taps, 0.0);
                foot.bends = vec3(if woman { 0.02 } else { 0.16 } * own, 0.9, 0.5);
                foot
            }
        }
    });
    let mut held = Held {
        hips,
        pelvis: nod(pelvis),
        chest: yaw * nod(chest + breath + 1.6 * beats * pulse(mood.beat)),
        head: Quat::from_rotation_y(mood.gaze.x) * nods(mood.beat, 7.0 * beats, chance) * Quat::from_rotation_x(-mood.gaze.y) * Quat::from_rotation_z(0.05 * mood.wave(0.31, 1.0)),
        feet,
        hands: feet,
        curl: 0.35,
    };
    held.trunk(bones, 0.0, placed);
    let shoulders = SHOULDER.map(|it| placed[it + ARM].place);
    // A leg that lies over the other one is higher than that.
    let lap = if crosses { 0.055 } else { 0.0 };
    // Hands lie on the table, on the back of the sofa, on the arms of a chair, one in the
    // other in the lap, or on the thighs.
    let rests = |side: usize| {
        let own = SIDES[side];
        // Only on a back that is not as high as the shoulders, and only one arm.
        let one = side == over || back[1 - side].is_none();
        if let Some(back) = back[side].filter(|it| one && it.x < 0.50 * size && !stoops && lazy > 0.35) {
            // Nearly straight: a bent elbow would have to go through the sofa.
            let at = vec3(shoulders[side].x + 0.46 * own * size, high + back.x + 0.040 * size, -back.y);
            return End { at, turn: hand_to(bones, side, vec3(0.95 * own, -0.14, 0.18).normalize(), vec3(0.0, -1.0, -0.1)), bends: vec3(0.1 * own, -0.9, -0.40) };
        }
        if let Some(arm) = arms[side].filter(|_| soft && !stoops && (chance * 3.7 + 0.45 * side as f32).fract() < 0.75) {
            let at = vec3(arm.x * own, high + arm.y + 0.034 * size, hips.z + (0.25 + 0.05 * lazy) * size);
            return End { at, turn: hand_to(bones, side, vec3(-0.08 * own, -0.16, 0.98).normalize(), Vec3::NEG_Y), bends: vec3(0.60 * own, -0.50, -0.62) };
        }
        let upper = if side == over { 0.034 } else { 0.0 };
        let (at, points, bends) = match chair {
            Chair::Table => (vec3(0.17 * own, 0.250, 0.37), vec3(-0.55 * own, -0.05, 0.83), vec3(0.75 * own, -0.60, -0.30)),
            Chair::Stool => (vec3(0.19 * own, 0.275, 0.40), vec3(-0.50 * own, -0.05, 0.86), vec3(0.75 * own, -0.60, -0.25)),
            _ if stoops => (vec3(0.055 * own, 0.105 + upper, 0.46), vec3(-0.62 * own, -0.42, 0.66), vec3(0.88 * own, -0.40, -0.10)),
            // One hand in the other, or only one of them in the lap.
            _ if way < 0.62 || way < 0.84 && side == over => (vec3(0.050 * own, 0.105 + lap + upper, 0.205), vec3(-0.86 * own, -0.16, 0.48), vec3(0.88 * own, -0.30, -0.36)),
            _ => (vec3((0.11 + 0.4 * apart) * own, 0.115 + lap, 0.23 + 0.05 * lazy), vec3(-0.25 * own, -0.22, 0.94), vec3(0.80 * own, -0.25, -0.55)),
        };
        let at = hips + at * size + vec3(0.0, 0.0, 0.015 * mood.wave(0.4, own));
        End { at, turn: hand_to(bones, side, points.normalize(), Vec3::NEG_Y), bends }
    };
    held.hands = [rests(0), rests(1)];
    talks(bones, &mut held, mood, shoulders);
    if let Some((side, glass)) = mood.glass {
        let own = SIDES[side];
        let rests = match chair {
            // It stands on the table or on the bar.
            Chair::Table => vec3(0.17 * own, TABLE + glass.foot(), hips.z + 0.41 * size),
            Chair::Stool => vec3(0.17 * own, COUNTER + glass.foot(), hips.z + 0.45 * size),
            // Between the knees. Any closer it would be behind the shoulder, which hangs over
            // the thighs, and the arm would go through the back of the seat.
            _ if stoops => hips + vec3(0.10 * own, 0.165 + 0.5 * glass.foot(), 0.52) * size,
            _ => hips + vec3(0.17 * own, 0.185 + lap + 0.5 * glass.foot(), 0.31) * size,
        };
        drinks(bones, &mut held, (side, glass), rests, mood.sip(), placed);
    } else if mood.act == Act::Eats {
        // Most of them with their right hand.
        eats(bones, &mut held, usize::from(chance > 0.12), mood.bite(), placed);
    }
    held
}

/// Lets the hands that hold no glass go along with what somebody tells, one more than the
/// other.
fn talks(bones: &Bones, held: &mut Held, mood: &Mood, shoulders: [Vec3; 2]) {
    if mood.act != Act::Talks {
        return;
    }
    let much = mood.fades(0.5);
    for (side, shoulder) in shoulders.into_iter().enumerate() {
        if mood.glass.is_none_or(|it| it.0 != side) {
            let joins = if side == usize::from(mood.chance > 0.3) { 1.0 } else { ease((mood.wave(0.8, 5.0) + 0.6).clamp(0.0, 1.0)) };
            held.hands[side] = held.hands[side].toward(&tells(bones, side, shoulder, mood), much * joins);
        }
    }
}

/// A hand that goes along with what somebody tells.
fn tells(bones: &Bones, side: usize, shoulder: Vec3, mood: &Mood) -> End {
    let own = SIDES[side];
    let seed = 2.4 * own;
    let beat = 0.6 * mood.wave(3.4 + 1.3 * mood.chance, seed) + 0.4 * mood.wave(5.7, 2.0 * seed);
    let at = vec3(own * (0.04 + 0.05 * mood.wave(1.9, seed + 4.0)), -0.26 + 0.07 * beat, 0.31 + 0.05 * mood.wave(2.3, seed + 1.0));
    let points = vec3(-0.28 * own, 0.30 + 0.35 * beat, 0.85).normalize();
    let faces = vec3(-0.70 * own, 0.45 + 0.35 * mood.wave(1.3, seed), 0.0);
    End { at: shoulder + at * bones.measures.scale, turn: hand_to(bones, side, points, faces), bends: vec3(0.55 * own, -0.80, -0.35) }
}

/// What somebody does with their hands who stands, on top of how they stand: they hold a
/// glass, talk, or lean on a bar or a railing that is so high. The ground is at 0.
pub fn stands(bones: &Bones, held: &mut Held, mood: &Mood, leans: Option<f32>, placed: &mut Vec<Joint>) {
    let size = bones.measures.scale;
    // The lower it is, the further they bend.
    let bent = leans.map_or(0.0, |high| 11.0 + 130.0 * (COUNTER - high));
    held.hips.z -= 0.004 * (bent - 11.0).max(0.0);
    held.chest = nod(bent + 1.4 * mood.feels * pulse(mood.beat)) * held.chest;
    held.head *= nods(mood.beat, 5.5 * mood.feels, mood.chance);
    held.trunk(bones, 0.0, placed);
    let shoulders = SHOULDER.map(|it| placed[it + ARM].place);
    if let Some(high) = leans {
        for (side, own) in SIDES.into_iter().enumerate() {
            let (at, points) = if is_railing(high) {
                // The arms lie on it, one across the other, and the hands hang over.
                let upper = if (side == 0) == (mood.chance > 0.5) { 0.040 } else { 0.0 };
                (vec3(0.075 * own, high + 0.015 + upper, 0.54 + 0.03 * mood.chance), vec3(-0.78 * own, -0.30, 0.55))
            } else {
                (vec3(0.13 * own, high + 0.020, 0.34 * size + 0.05 * mood.chance), vec3(-0.75 * own, 0.0, 0.65))
            };
            held.hands[side] = End { at, turn: hand_to(bones, side, points.normalize(), Vec3::NEG_Y), bends: vec3(0.80 * own, -0.60, -0.1) };
        }
    }
    talks(bones, held, mood, shoulders);
    if let Some((side, glass)) = mood.glass {
        let own = SIDES[side];
        let rests = match leans {
            Some(high) if is_railing(high) => vec3(0.12 * own, high + 0.13, 0.52),
            Some(high) => vec3(0.12 * own, high + glass.foot(), 0.46 * size),
            None => shoulders[side] + vec3(-0.03 * own, -0.23 + 0.012 * mood.wave(0.7, 0.0), 0.29) * size,
        };
        drinks(bones, held, (side, glass), rests, mood.sip(), placed);
    }
}

/// Whether something to lean on is lower than any bar. Then one looks down from there.
pub fn is_railing(high: f32) -> bool {
    high < COUNTER - 0.03
}

/// How high a bar is, and how far its edge is from whoever works behind it, in metres.
const BAR: f32 = 1.12;
const EDGE: f32 = 0.46;

/// What somebody does who works behind the bar. Returns the hands that hold something:
/// a glass, a bottle or a shaker.
pub fn serves(bones: &Bones, held: &mut Held, mood: &Mood, placed: &mut Vec<Joint>) {
    let size = bones.measures.scale;
    let much = mood.fades(0.45);
    // Most of them are right-handed.
    let side = usize::from(mood.chance > 0.15);
    let other = 1 - side;
    let own = SIDES[side];
    held.chest = nod(5.0 * much) * held.chest;
    held.trunk(bones, 0.0, placed);
    let mut hands = held.hands;
    let flat = |side: usize, at: Vec3| {
        let own = SIDES[side];
        End { at, turn: hand_to(bones, side, vec3(-0.40 * own, 0.0, 0.92).normalize(), Vec3::NEG_Y), bends: vec3(0.70 * own, -0.60, -0.45) }
    };
    let shoulder = placed[SHOULDER[side] + ARM].place;
    match mood.act {
        Act::Wipes => {
            let round = Vec2::from_angle(mood.since * 5.2) * vec2(0.13, 0.07);
            let along = 0.10 * mood.wave(0.9, 0.0);
            hands[side] = flat(side, vec3(0.06 * own + round.x + along, BAR + 0.035, EDGE + 0.08 + round.y));
            hands[other] = flat(other, vec3(-0.24 * own, BAR + 0.03, EDGE + 0.02));
            held.head = nod(24.0 * much) * held.head;
        }
        Act::Shakes => {
            // Over the shoulder, five times a second.
            let shake = (mood.since * TAU * 4.6).sin();
            let middle = shoulder + vec3(-0.02 * own, 0.04, 0.27) * size + vec3(0.0, 0.022, 0.050) * shake;
            let along = vec3(-0.35 * own, 0.45, 0.82).normalize();
            for (it, end) in [(side, -0.075), (other, 0.075)] {
                let mine = SIDES[it];
                let points = vec3(-0.55 * mine, 0.60, 0.55).normalize();
                hands[it] = End { at: middle + along * end - points * 0.08 * size + vec3(0.045 * mine, 0.0, 0.0), turn: hand_to(bones, it, points, vec3(-mine, 0.0, 0.1)), bends: vec3(0.85 * mine, -0.50, 0.0) };
            }
        }
        Act::Pours => {
            // A bottle in one hand, tilted over the glass in the other.
            let tips = ease(((mood.since - 0.5) / 0.5).min((mood.lasts - 0.6 - mood.since) / 0.5).clamp(0.0, 1.0));
            let glass = vec3(-0.10 * own, BAR + 0.065, EDGE + 0.10);
            let up = Quat::from_rotation_z(own * 1.85 * tips) * Vec3::Y;
            let bottle = vec3(0.16 * own, BAR + 0.20 + 0.06 * tips, EDGE + 0.06);
            hands[side] = gripping(bones, side, bottle, up, vec3(-0.35 * own, 0.0, 0.92), vec3(0.80 * own, -0.45, -0.3));
            hands[other] = gripping(bones, other, glass, Vec3::Y, vec3(0.6 * own, 0.0, 0.8), vec3(-0.70 * own, -0.60, -0.4));
            held.head = nod(20.0 * much) * held.head;
        }
        Act::Hands => {
            let reach = ease((mood.since / 0.9).min((mood.lasts - mood.since) / 0.9).clamp(0.0, 1.0));
            let glass = vec3(0.10 * own, BAR + 0.08 + 0.05 * (PI * reach).sin(), EDGE - 0.02 + 0.22 * reach);
            hands[side] = gripping(bones, side, glass, Vec3::Y, vec3(-0.45 * own, 0.0, 0.88), vec3(0.65 * own, -0.70, -0.3));
            hands[other] = flat(other, vec3(-0.22 * own, BAR + 0.03, EDGE + 0.02));
            held.chest = nod(6.0 * reach) * held.chest;
        }
        _ => {
            // Leans on both hands and looks at the guests.
            hands = [0, 1].map(|it| flat(it, vec3(0.27 * SIDES[it], BAR + 0.03, EDGE + 0.01)));
        }
    }
    held.hands = [0, 1].map(|it| held.hands[it].toward(&hands[it], much));
    held.curl = 0.4 + 0.5 * much * f32::from(matches!(mood.act, Act::Shakes | Act::Pours | Act::Hands));
}

/// Whoever plays the music, behind a desk that is `high` above their feet, with the
/// decks so far ahead.
pub fn plays(bones: &Bones, mood: &Mood, (high, ahead): (f32, f32), placed: &mut Vec<Joint>) -> Held {
    let size = bones.measures.scale;
    let beat = mood.beat;
    let down = pulse(beat);
    let turns = (0.5 * PI * beat).sin();
    let much = mood.fades(0.5);
    let side = usize::from(mood.chance > 0.2);
    let (other, own) = (1 - side, SIDES[side]);
    let feet = [0, 1].map(|it| {
        let taps = if it == side { 16.0 * (1.0 - down) } else { 0.0 };
        planted(bones, it, vec2(0.15 * SIDES[it] * size, 0.0), 0.16, taps, 0.0)
    });
    let looks_down = if mood.act == Act::Lifts { 1.0 - much } else { 1.0 };
    let mut held = Held {
        hips: vec3(0.030 * turns, bones.at[HIPS].y - (0.020 + 0.030 * down) * size, -0.03),
        pelvis: Quat::from_rotation_z(0.04 * turns) * nod(3.0),
        chest: Quat::from_rotation_y(0.07 * turns + 0.25 * mood.gaze.x) * nod(6.0 + 6.0 * looks_down + 3.0 * down),
        head: Quat::from_rotation_y(mood.gaze.x) * nod(20.0 * looks_down + 8.0 * down - 2.0),
        feet,
        hands: feet,
        curl: 0.40,
    };
    held.trunk(bones, 0.0, placed);
    let shoulders = SHOULDER.map(|it| placed[it + ARM].place);
    let on_the_desk = |it: usize| {
        let mine = SIDES[it];
        // From one knob to the next.
        let step = |speed: f32, seed: f32| {
            let t = mood.time * speed + seed + mood.chance * 9.0;
            let (from, to) = ((t.floor() * 0.618).fract(), ((t.floor() + 1.0) * 0.618).fract());
            from + (to - from) * ease(((t.fract() - 0.7) / 0.3).clamp(0.0, 1.0)) - 0.5
        };
        let at = vec3(mine * 0.20 + 0.16 * step(0.55, mine), high + 0.055 + 0.008 * mood.wave(6.0, mine), ahead + 0.14 * step(0.43, 3.0 + mine));
        End { at, turn: hand_to(bones, it, vec3(-0.25 * mine, -0.35, 0.90).normalize(), vec3(0.0, -1.0, -0.2)), bends: vec3(0.75 * mine, -0.55, -0.40) }
    };
    held.hands = [on_the_desk(0), on_the_desk(1)];
    match mood.act {
        Act::Lifts => {
            let pump = 0.10 * down;
            let arm = End {
                at: shoulders[side] + vec3(0.07 * own, 0.46 - pump, 0.16 + 0.5 * pump) * size,
                turn: hand_to(bones, side, vec3(0.0, 0.95, 0.30).normalize(), vec3(-0.2 * own, -0.3, 0.9)),
                bends: vec3(0.80 * own, -0.30, 0.30),
            };
            held.hands[side] = held.hands[side].toward(&arm, much);
        }
        Act::Cues => {
            // One side of the headphones pressed to an ear.
            held.head = Quat::from_rotation_z(own * 0.20 * much) * held.head;
            held.trunk(bones, 0.0, placed);
            let head = placed[HEAD];
            let ear = head.place + head.turn * (vec3(0.125 * own, 0.055, 0.01) * size);
            let hand = End {
                at: ear + vec3(0.035 * own, -0.085, 0.035) * size,
                turn: hand_to(bones, side, vec3(-0.15 * own, 0.95, -0.25).normalize(), vec3(-own, 0.0, 0.0)),
                bends: vec3(0.75 * own, -0.60, 0.25),
            };
            held.hands[other] = on_the_desk(other);
            held.hands[side] = held.hands[side].toward(&hand, much);
        }
        _ => {}
    }
    held
}

/// Puts the hair right in front of a mirror, now with one hand and now with both.
pub fn grooms(bones: &Bones, held: &mut Held, mood: &Mood, placed: &mut Vec<Joint>) {
    let size = bones.measures.scale;
    held.trunk(bones, 0.0, placed);
    let head = placed[HEAD];
    for (side, own) in SIDES.into_iter().enumerate() {
        let much = ease((1.6 * mood.wave(0.42, 1.5 * own) + 0.2).clamp(0.0, 1.0));
        let along = 0.5 + 0.5 * mood.wave(1.25, own);
        let at = head.place + head.turn * (vec3((0.125 + 0.015 * along) * own, 0.10 - 0.09 * along, 0.03 - 0.07 * along) * size);
        let hand = End {
            at: at + vec3(0.03 * own, -0.095, 0.045) * size,
            turn: hand_to(bones, side, vec3(-0.25 * own, 0.90, -0.35).normalize(), vec3(-own, 0.0, -0.2)),
            bends: vec3(0.85 * own, -0.50, 0.25),
        };
        held.hands[side] = held.hands[side].toward(&hand, much);
    }
}

/// Checks that a glass in a hand is where it should be: upright in front of the chest, and
/// tilted towards the face at the mouth.
#[cfg(test)]
pub fn check_glass(bones: &Bones) {
    for (side, own) in SIDES.into_iter().enumerate() {
        let mut placed = Vec::new();
        let mut held = Held {
            hips: bones.at[HIPS],
            pelvis: Quat::IDENTITY,
            chest: Quat::IDENTITY,
            head: Quat::IDENTITY,
            feet: [0, 1].map(|it| planted(bones, it, vec2(0.12 * SIDES[it], 0.0), 0.1, 0.0, 0.0)),
            hands: [End { at: Vec3::Y, turn: Quat::IDENTITY, bends: Vec3::NEG_Z }; 2],
            curl: 0.4,
        };
        let rests = vec3(0.15 * own, 1.15, 0.30);
        let glass = Glass::Tumbler;
        drinks(bones, &mut held, (side, glass), rests, 0.0, &mut placed);
        held.posture(bones, 0.0, &mut placed);
        let there = in_hand(bones, side, &placed);
        assert!(there.w_axis.truncate().distance(rests) < 0.02, "{} instead of {rests}", there.w_axis);
        assert!(there.y_axis.y > 0.97, "it leans: {}", there.y_axis);
        drinks(bones, &mut held, (side, glass), rests, 1.0, &mut placed);
        held.posture(bones, 0.0, &mut placed);
        let (there, lips) = (in_hand(bones, side, &placed), mouth(bones, &placed));
        let rim = there.transform_point3(Vec3::Y * glass.rim());
        assert!(rim.distance(lips) < 0.06, "the rim is at {rim} and the mouth at {lips}");
        assert!(there.y_axis.z < -0.4, "it is not tilted: {}", there.y_axis);
    }
}
