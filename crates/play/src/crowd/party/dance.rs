//! How the guests of a club dance. Some of it was recorded: three dances of couples who
//! dance salsa, and three of people on their own. scripts/club/dances.py has made loops of
//! them. The other dances are calculated right on the beat. Both tell where hips, feet and
//! hands are, so that they fit people of any size.

use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

use glam::{Quat, Vec2, Vec3, vec2, vec3};
use studio_assets::people::Joint;

use super::manners::{ease, planted};
use crate::crowd::bones::*;
use crate::crowd::gait::turned_out;
use crate::crowd::rise::{End, Held, hand_to, nod};

/// Pictures for each beat, numbers in each of them, and steps in a metre, as
/// scripts/club/dances.py writes them.
const BEAT: f32 = 15.0;
const NUMBERS: usize = 63;
const FINE: f32 = 8192.0;

/// How somebody holds themselves at a moment of a dance, and where that is.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    /// From the middle of the dance, to its left and ahead, in metres.
    pub at: Vec2,
    /// Radians to the left of the way that the dance as a whole faces.
    pub facing: f32,
    pub held: Held,
}

impl Moment {
    pub fn toward(&self, other: &Self, share: f32) -> Self {
        let turn = crate::math::turn_between(self.facing, other.facing);
        Self {
            at: self.at.lerp(other.at, share),
            facing: self.facing + turn * share,
            held: self.held.toward(&other.held, share),
        }
    }
}

/// A dance that was recorded, of one or two people.
pub struct Recorded {
    people: Vec<Vec<[i16; NUMBERS]>>,
    /// One more number that the file tells of it: how far it reaches, or when something happens in it.
    pub tells: f32,
}

/// The dances of couples come first, and then those of people on their own.
static RECORDED: LazyLock<Vec<Recorded>> = LazyLock::new(|| {
    read(include_bytes!("../../../../../assets/town/club/dances.bin")).expect("the dances are whole").0
});
/// How many of them are for couples.
pub const COUPLES: usize = 3;

/// The dances in a file, and what comes after them there.
pub fn read(bytes: &[u8]) -> Option<(Vec<Recorded>, &[u8])> {
    let four = |at: usize| -> Option<[u8; 4]> { bytes.get(at..at + 4)?.try_into().ok() };
    let number = |at: usize| Some(u32::from_le_bytes(four(at)?) as usize);
    if bytes.get(..4)? != b"DNCE" || number(4)? != 1 {
        return None;
    }
    let mut at = 12;
    let mut dances = Vec::new();
    for _ in 0..number(8)? {
        let (count, long, tells) = (number(at)?, number(at + 4)?, f32::from_le_bytes(four(at + 8)?));
        at += 12;
        let mut people = Vec::new();
        for _ in 0..count {
            let size = long * NUMBERS * 2;
            let rows = bytes.get(at..at + size)?.chunks_exact(NUMBERS * 2);
            people.push(rows.map(|row| std::array::from_fn(|it| i16::from_le_bytes([row[2 * it], row[2 * it + 1]]))).collect());
            at += size;
        }
        dances.push(Recorded { people, tells });
    }
    Some((dances, bytes.get(at..)?))
}

impl Recorded {
    /// How many pictures of its people there are.
    pub fn pictures(&self) -> usize {
        self.people[0].len()
    }

    /// How one of them holds themselves so far from one picture to another one.
    pub fn between(&self, who: usize, [first, next]: [usize; 2], share: f32, bones: &Bones, placed: &mut Vec<Joint>) -> Moment {
        let rows = &self.people[who];
        told([&rows[first], &rows[next]], share, bones, placed)
    }
}

/// How many people a recorded dance is for, and how many beats it takes.
#[cfg(test)]
fn about(dance: usize) -> (usize, f32) {
    let it = &RECORDED[dance];
    (it.people.len(), it.people[0].len() as f32 / BEAT)
}

/// What one of the people in a recorded dance does at a beat.
pub fn recorded(dance: usize, who: usize, beat: f32, bones: &Bones, placed: &mut Vec<Joint>) -> Moment {
    let (dance, count) = (&RECORDED[dance], RECORDED[dance].pictures());
    let at = (beat * BEAT).rem_euclid(count as f32);
    let first = at as usize % count;
    dance.between(who, [first, (first + 1) % count], at.fract(), bones, placed)
}

/// What the numbers of two pictures say about somebody with these bones.
fn told([a, b]: [&[i16; NUMBERS]; 2], share: f32, bones: &Bones, placed: &mut Vec<Joint>) -> Moment {
    let value = |it: usize| (f32::from(a[it]) + (f32::from(b[it]) - f32::from(a[it])) * share) / FINE;
    let place = |it: usize| vec3(value(it), value(it + 1), value(it + 2));
    let turn = |it: usize| {
        let [a, b] = [a, b].map(|row| Quat::from_array(std::array::from_fn(|k| f32::from(row[it + k]) / FINE)));
        let b = if a.dot(b) < 0.0 { -b } else { b };
        (a * (1.0 - share) + b * share).normalize()
    };
    let measures = &bones.measures;
    let leg = measures.thigh + measures.shin;
    let above = |it: Vec3| vec3(it.x, it.y * leg + measures.ankle, it.z);
    let pelvis = turn(7);
    let middle = 0.5 * (bones.at[THIGH[0]] + bones.at[THIGH[1]]);
    let feet = [19, 29].map(|it| (above(place(it)), turn(it + 3), place(it + 7)));
    let feet = [0, 1].map(|side| {
        let (at, turn, bends) = feet[side];
        End { at, turn: turn * turned_out(bones, side).inverse(), bends }
    });
    let mut held = Held {
        hips: above(place(4)) - pelvis * (middle - bones.at[HIPS]),
        pelvis,
        chest: turn(11),
        head: turn(15),
        feet,
        hands: feet,
        curl: 0.45,
    };
    held.trunk(bones, 0.0, placed);
    for (side, it) in [39, 51].into_iter().enumerate() {
        let arm = SHOULDER[side];
        let [root, elbow, wrist] = [ARM, FOREARM, HAND].map(|it| bones.at[arm + it]);
        let long = root.distance(elbow) + elbow.distance(wrist);
        let turn = hand_to(bones, side, place(it + 6).normalize_or(Vec3::NEG_Y), place(it + 9));
        held.hands[side] = End { at: placed[arm + ARM].place + place(it) * long, turn, bends: place(it + 3) };
    }
    Moment { at: vec2(value(0), value(1)), facing: value(2).atan2(value(3)), held }
}

/// Dances that anybody can do without having learned them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Groove {
    /// From side to side, one foot after the other.
    Steps,
    /// In the knees, with one arm up in the air.
    Bounces,
    /// With the hips, and hardly moving the feet.
    Sways,
    /// Both arms up.
    Reaches,
}

/// 1 right on every beat, and 0 halfway between two of them.
pub fn pulse(beat: f32) -> f32 {
    0.5 + 0.5 * (TAU * beat).cos()
}

/// One of these dances at a beat. `gusto` is about 1, and `left` is 1 for whoever begins
/// with the left foot and raises the left arm, or -1.
pub fn groove(which: Groove, bones: &Bones, beat: f32, gusto: f32, left: f32, placed: &mut Vec<Joint>) -> Held {
    let size = bones.measures.scale;
    let hip = bones.at[HIPS].y;
    let first = usize::from(left < 0.0);
    // Everything is worked out for somebody who begins with the left, and mirrored.
    let mirrored = |it: Vec3| vec3(it.x * left, it.y, it.z);
    let turned = |roll: f32, yaw: f32, bends: f32| {
        Quat::from_rotation_y(left * yaw) * Quat::from_rotation_z(left * roll) * Quat::from_rotation_x(bends.to_radians())
    };
    let down = pulse(beat);
    let mut held = Held {
        hips: Vec3::Y * hip,
        pelvis: Quat::IDENTITY,
        chest: Quat::IDENTITY,
        head: Quat::IDENTITY,
        feet: [0, 1].map(|side| planted(bones, side, vec2(0.12 * SIDES[side] * size, 0.0), 0.10, 0.0, 0.0)),
        hands: [End { at: Vec3::ZERO, turn: Quat::IDENTITY, bends: Vec3::NEG_Z }; 2],
        curl: 0.45,
    };
    // Where the hands are from the shoulders, for the leading and the other side, where they
    // point, and which way the palms face. Along x all of that is told to their own side.
    let hands: [(Vec3, Vec3, Vec3); 2];
    match which {
        Groove::Steps => {
            let p = beat.rem_euclid(4.0);
            let wide = 0.15 * gusto;
            // The left foot steps out right before the first beat, and closes before the
            // fourth. The right one does the same two beats later.
            let foot = |p: f32| {
                let (out, near) = (wide + 0.13, -wide + 0.10);
                let glide = |from: f32, to: f32, start: f32| {
                    let t = ((p - start) / 0.58).clamp(0.0, 1.0);
                    (from + (to - from) * ease(t), (PI * t).sin())
                };
                if p < 2.42 {
                    (out, 0.0)
                } else if p < 3.42 {
                    glide(out, near, 2.42)
                } else {
                    glide(near, out, 3.42)
                }
            };
            for (side, way) in SIDES.into_iter().enumerate() {
                let (x, lift) = foot(if side == first { p } else { (p + 2.0).rem_euclid(4.0) });
                // Only the ball of a foot that closes touches the ground.
                let raised = 14.0 * ease(((0.06 - x) / 0.1).clamp(0.0, 1.0)) * (1.0 - lift) + 16.0 * lift;
                held.feet[side] = planted(bones, side, vec2(way * x * size, 0.02 * lift), 0.12, raised, 0.035 * lift);
            }
            let swing = (0.5 * PI * (p - 0.75)).cos();
            held.hips = mirrored(vec3(wide * 1.05 * swing, 0.0, 0.0)) * size + Vec3::Y * (hip - (0.032 + 0.030 * gusto * down) * size);
            held.pelvis = turned(0.075 * swing, 0.10 * (0.5 * PI * p).sin(), 3.0);
            held.chest = turned(-0.06 * swing, -0.16 * (0.5 * PI * p).sin(), 6.0 + 2.5 * down);
            held.head = turned(0.02 * swing, 0.0, 4.0 * down);
            let arm = |phase: f32| {
                let s = (PI * beat + phase).sin();
                (vec3(0.07 + 0.03 * s, -0.25 + 0.05 * gusto * down + 0.03 * s, 0.27 + 0.09 * gusto * s), vec3(-0.35, 0.35, 0.85), vec3(-0.8, -0.5, 0.0))
            };
            hands = [arm(0.0), arm(PI)];
        }
        Groove::Bounces => {
            let turns = (PI * beat).sin();
            let slow = (0.125 * PI * beat).sin();
            for (side, way) in SIDES.into_iter().enumerate() {
                let own = if side == first { turns } else { -turns };
                held.feet[side] = planted(bones, side, vec2(0.15 * way * size, 0.0), 0.16, 20.0 * own.max(0.0) * gusto, 0.0);
            }
            held.hips = mirrored(vec3(-0.035 * turns, 0.0, 0.012)) * size + Vec3::Y * (hip - (0.030 + 0.045 * gusto * down) * size);
            held.pelvis = turned(-0.05 * turns, 0.12 * slow, 2.0);
            held.chest = turned(0.05 * turns, 0.16 * slow, 3.0 + 5.0 * down * gusto);
            held.head = turned(0.0, 0.10 * slow, -4.0 + 8.0 * down);
            let pump = 0.09 * gusto * down;
            hands = [
                (vec3(0.04, 0.43 - pump, 0.17 + 0.6 * pump), vec3(0.0, 0.93, 0.36), vec3(-0.2, -0.35, 0.9)),
                (vec3(0.08, -0.20 + 0.5 * pump, 0.27), vec3(-0.45, 0.45, 0.75), vec3(-0.8, -0.4, 0.0)),
            ];
        }
        Groove::Sways => {
            let swing = (PI * beat).cos();
            let round = (PI * beat).sin();
            for (side, way) in SIDES.into_iter().enumerate() {
                let own = if side == first { swing } else { -swing };
                // The heel of the leg that carries nothing comes up.
                held.feet[side] = planted(bones, side, vec2(0.10 * way * size, 0.02 * way * left), 0.10, 17.0 * (-own).max(0.0), 0.0);
            }
            held.hips = mirrored(vec3(0.062 * swing * gusto, 0.0, 0.022 * round)) * size + Vec3::Y * (hip - (0.030 + 0.014 * down) * size);
            held.pelvis = turned(0.13 * swing * gusto, 0.16 * round * gusto, 2.0);
            held.chest = turned(-0.07 * swing, -0.10 * round, 3.0);
            held.head = turned(0.05 * swing, 0.0, 1.0 + 2.0 * down);
            let arm = |phase: f32| {
                let (s, c) = (PI * beat + phase).sin_cos();
                (vec3(0.10 + 0.04 * c, -0.27 + 0.05 * s, 0.24 + 0.05 * c), vec3(-0.45, 0.25, 0.85), vec3(-0.45, -0.85, 0.0))
            };
            hands = [arm(0.4), arm(PI + 0.4)];
        }
        Groove::Reaches => {
            let swing = (0.5 * PI * beat).sin();
            let quick = (PI * beat).cos();
            for (side, way) in SIDES.into_iter().enumerate() {
                let own = if side == first { quick } else { -quick };
                held.feet[side] = planted(bones, side, vec2(0.13 * way * size, 0.0), 0.12, 15.0 * (-own).max(0.0), 0.0);
            }
            held.hips = mirrored(vec3(0.05 * quick, 0.0, 0.0)) * size + Vec3::Y * (hip - (0.028 + 0.026 * down * gusto) * size);
            held.pelvis = turned(0.09 * quick, 0.10 * swing, 1.0);
            held.chest = turned(-0.05 * quick + 0.05 * swing, 0.12 * swing, 0.0);
            held.head = turned(0.04 * swing, 0.10 * swing, -5.0 + 3.0 * down);
            let arm = |own: f32| {
                let lean = 0.10 * swing * own;
                (vec3(0.02 + lean, 0.42 - 0.04 * down + 0.03 * own * swing, 0.10), vec3(0.25 * own * swing - 0.15, 0.95, 0.10), vec3(-0.35, 0.0, 0.9))
            };
            hands = [arm(1.0), arm(-1.0)];
        }
    }
    held.trunk(bones, 0.0, placed);
    for side in 0..2 {
        let own = SIDES[side];
        let (at, points, faces) = hands[usize::from(side != first)];
        let to_side = |it: Vec3| vec3(it.x * own, it.y, it.z);
        let high = at.y > 0.2;
        let bends = if high { vec3(0.75 * own, -0.35, 0.25) } else { vec3(0.55 * own, -0.75, -0.45) };
        held.hands[side] = End {
            at: placed[SHOULDER[side] + ARM].place + to_side(at) * size,
            turn: hand_to(bones, side, to_side(points).normalize(), to_side(faces)),
            bends,
        };
    }
    held
}

/// Whoever dances salsa holds the hands of the other: brings those together that are close.
/// The hands are given in the world.
pub fn join(hands: &mut [[Vec3; 2]; 2]) {
    /// The wrists of two who hold hands are so far apart, in metres.
    const APART: f32 = 0.12;
    let [ours, theirs] = hands;
    // The closest two first, so that nobody takes two hands with one.
    let mut pairs: Vec<(f32, usize, usize)> = [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(a, b)| (ours[a].distance(theirs[b]), a, b)).to_vec();
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut used, mut taken) = ([false; 2], [false; 2]);
    for (far, a, b) in pairs {
        if used[a] || taken[b] {
            continue;
        }
        let much = 1.0 - ease(((far - 0.17) / 0.13).clamp(0.0, 1.0));
        if much <= 0.0 {
            continue;
        }
        (used[a], taken[b]) = (true, true);
        let way = (theirs[b] - ours[a]) / far.max(1e-3);
        let by = way * (0.5 * (far - APART) * much);
        ours[a] += by;
        theirs[b] -= by;
    }
}

/// Nods to the music by so many degrees, a little later than everybody else.
pub fn nods(beat: f32, much: f32, chance: f32) -> Quat {
    nod(much * pulse(beat - 0.10 * chance))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_recorded_dances_are_loops_on_the_beat() {
        assert_eq!(RECORDED.len(), 6);
        for (index, dance) in RECORDED.iter().enumerate() {
            let (people, beats) = about(index);
            assert_eq!(people, if index < COUPLES { 2 } else { 1 });
            assert!(beats.fract() == 0.0 && beats >= 6.0, "dance {index} takes {beats} beats");
            for rows in &dance.people {
                // No jump from the end to the beginning, for hips and feet.
                let step = |a: &[i16; NUMBERS], b: &[i16; NUMBERS]| {
                    [0, 1, 4, 5, 6, 19, 20, 21, 29, 30, 31].into_iter().map(|it| f32::from(a[it].abs_diff(b[it])) / FINE).fold(0.0, f32::max)
                };
                let most = rows.windows(2).map(|it| step(&it[0], &it[1])).fold(0.0, f32::max);
                let last = step(rows.last().expect("a dance has pictures"), &rows[0]);
                assert!(last <= 1.05 * most, "dance {index} jumps by {last} m, and otherwise by {most} m at most");
            }
        }
    }

    #[test]
    fn hands_that_are_close_meet() {
        let mut hands = [[Vec3::ZERO, vec3(0.4, 0.0, 0.0)], [vec3(0.0, 0.2, 0.0), vec3(1.4, 0.0, 0.0)]];
        join(&mut hands);
        assert!((0.11..0.2).contains(&hands[0][0].distance(hands[1][0])));
        assert_eq!((hands[0][1], hands[1][1]), (vec3(0.4, 0.0, 0.0), vec3(1.4, 0.0, 0.0)));
    }
}
