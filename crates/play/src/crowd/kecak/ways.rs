//! The stage of the temple as those see it who sing and dance on it, and how they get around there. Everything is told in
//! metres to the east and to the south of the middle of the stage. The seats are in the east.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Vec2, vec2};
use studio_core::cliff_temple::{self as temple, ARENA, BEHIND_GATE, FORESTAGE, RAISED, SEA_WALL, SEATS, SEATS_TURN, STAGE_ROUND, TIER, TIERS, TOP_WALK};

use crate::crowd::Steering;
use crate::math::{turn_between, way_of};

/// Whoever sets out takes so many seconds until they are as fast as they get, and as many to stop.
const STARTS: f32 = 0.45;
/// How deep a row of seats is.
pub const DEEP: f32 = (SEATS[1] - SEATS[0]) / TIERS as f32;
/// The seat of whoever has bought a ticket stays free for him: its row, and how far to the north of the middle it is, in
/// radians. Nobody else sits that close to it, in metres, in his own row and in those before and behind it: one has to see him
/// from the stage, and the stage over his shoulder.
pub const OWN: (usize, f32) = (4, 0.0);
pub const ROOM: f32 = 1.0;
/// The way from the gate to the path along the cliffs, and along that to the north and to the south. There the singers wait.
const BEHIND: [[Vec2; 5]; 2] = [
    [vec2(-SEA_WALL, -0.36), vec2(-SEA_WALL - BEHIND_GATE + 0.6, -0.36), vec2(-23.4, -6.0), vec2(-25.2, -18.0), vec2(-26.6, -24.9)],
    [vec2(-SEA_WALL, 0.36), vec2(-SEA_WALL - BEHIND_GATE + 0.6, 0.36), vec2(-22.0, 8.0), vec2(-18.2, 22.0), vec2(-14.9, 27.5)],
];

/// The middle of the stage in the world.
pub fn middle() -> Vec2 {
    temple::world(temple::STAGE)
}

/// So far from the middle, and so many radians to the north of the way to the seats.
pub fn spot(away: f32, turn: f32) -> Vec2 {
    away * vec2(turn.cos(), -turn.sin())
}

/// How far to the north of the seats a place is, in radians.
pub fn turn_of(at: Vec2) -> f32 {
    (-at.y).atan2(at.x)
}

/// Which way somebody faces who looks from one place to another.
pub fn facing(from: Vec2, to: Vec2) -> f32 {
    let way = to - from;
    way.x.atan2(-way.y)
}

/// How high the ground is there, above the sea.
pub fn ground(at: Vec2) -> f32 {
    let away = at.length();
    let turn = turn_of(at).abs();
    if away < STAGE_ROUND {
        ARENA + RAISED
    } else if turn < SEATS_TURN && (SEATS[0]..TOP_WALK).contains(&away) {
        let row = ((away - SEATS[0]) / DEEP).min(TIERS as f32 - 0.5);
        // Half a step lies between two rows where one walks up.
        let half = temple::AISLES.iter().any(|it| (turn - it).abs() * away < 0.62) && row.fract() > 0.5 && row < TIERS as f32 - 1.0;
        ARENA + TIER * (row.floor() + 1.0 + if half { 0.5 } else { 0.0 })
    } else if away < FORESTAGE || (at.y.abs() < 0.76 && at.x < 0.0 && away < SEA_WALL + BEHIND_GATE) {
        ARENA
    } else {
        let at = temple::STAGE + vec2(-at.y, -at.x);
        temple::paved(at).unwrap_or_else(|| temple::height(at))
    }
}

/// How far a line of places goes on, in metres.
pub fn long(line: &[Vec2]) -> f32 {
    line.windows(2).map(|it| it[0].distance(it[1])).sum()
}

/// The place so many metres after the beginning of a line.
fn along(line: &[Vec2], mut gone: f32) -> Vec2 {
    for it in line.windows(2) {
        let step = it[0].distance(it[1]);
        if gone <= step && step > 0.0 {
            return it[0].lerp(it[1], (gone / step).max(0.0));
        }
        gone -= step;
    }
    line.last().copied().unwrap_or_default()
}

/// The way along the cliffs to the gate for those in the north (1) or in the south (-1), from so many metres before the gate on.
pub fn to_the_gate(north: f32, before: f32) -> Vec<Vec2> {
    let line = BEHIND[usize::from(north < 0.0)];
    let mut all = vec![along(&line, before)];
    let mut left = long(&line);
    for it in line.windows(2).rev() {
        left -= it[0].distance(it[1]);
        if left < before {
            all.push(it[0]);
        }
    }
    all
}

/// An arc around the middle that far away from it.
pub fn arc(away: f32, from: f32, to: f32) -> impl Iterator<Item = Vec2> {
    let steps = ((to - from).abs() / 0.14).ceil().max(1.0) as usize;
    (0..=steps).map(move |it| spot(away, from + (to - from) * it as f32 / steps as f32))
}

fn ease(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// How somebody goes from one place to another at a certain time.
#[derive(Clone, Debug)]
pub struct Walk {
    pub from: f32,
    pub until: f32,
    line: Vec<Vec2>,
    long: f32,
    /// Which way they face before it and after it.
    faces: [f32; 2],
}

impl Walk {
    /// Sets out at one time and is there at another one.
    pub fn between([from, until]: [f32; 2], line: Vec<Vec2>, faces: [f32; 2]) -> Self {
        Self { from, until: until.max(from + 0.1), long: long(&line), line, faces }
    }

    /// Sets out at a time, and goes at so many metres a second.
    pub fn new(from: f32, speed: f32, line: Vec<Vec2>, faces: [f32; 2]) -> Self {
        let lasts = (long(&line) / speed + STARTS).max(2.0 * STARTS);
        Self::between([from, from + lasts], line, faces)
    }

    /// Where they are at a time and how they go there. Before it and after it they stand.
    pub fn at(&self, time: f32) -> Steering {
        let lasts = self.until - self.from;
        let since = (time - self.from).clamp(0.0, lasts);
        let starts = STARTS.min(0.5 * lasts);
        let speed = self.long / (lasts - starts);
        let gone = |since: f32| {
            let since = since.clamp(0.0, lasts);
            let left = lasts - since;
            if since < starts {
                0.5 * speed * since * since / starts
            } else if left < starts {
                self.long - 0.5 * speed * left * left / starts
            } else {
                speed * (since - 0.5 * starts)
            }
        };
        let heading = |since: f32| {
            let at = gone(since);
            let (behind, ahead) = (along(&self.line, (at - 0.22).max(0.0)), along(&self.line, (at + 0.22).min(self.long)));
            if behind.distance(ahead) < 0.02 {
                return self.faces[1];
            }
            let way = facing(behind, ahead);
            let begun = self.faces[0] + turn_between(self.faces[0], way) * ease(since / 0.5);
            self.faces[1] + turn_between(self.faces[1], begun) * ease((lasts - since) / 0.5)
        };
        let now = heading(since);
        let moves = if (self.from..self.until).contains(&time) { (since.min(lasts - since) / starts).min(1.0) } else { 0.0 };
        let turning = if moves > 0.0 { turn_between(heading((since - 0.05).max(0.0)), heading((since + 0.05).min(lasts))) / 0.1 } else { 0.0 };
        Steering { place: along(&self.line, gone(since)), speed: speed * moves, heading: now, turning: turning.clamp(-4.0, 4.0), ..Steering::default() }
    }
}

/// All ways that somebody goes, one after the other. In between they stay where they are.
#[derive(Clone, Debug)]
pub struct Course(pub Vec<Walk>);

impl Course {
    pub fn at(&self, time: f32) -> Steering {
        self.0.iter().rev().find(|it| it.from <= time).or(self.0.first()).map(|it| it.at(time)).unwrap_or_default()
    }

    /// Where they are once they have gone the last one so far, and which way they face there.
    pub fn ends(&self) -> (Vec2, f32) {
        self.0.last().map_or((Vec2::ZERO, 0.0), |it| (it.line.last().copied().unwrap_or_default(), it.faces[1]))
    }
}

/// The heading of those who face the seats, and of those who face the gate.
pub const TO_SEATS: f32 = FRAC_PI_2;
pub const TO_GATE: f32 = PI + FRAC_PI_2;

/// A step along a heading, to the east and to the south.
pub fn step(heading: f32, ahead: f32) -> Vec2 {
    let way = way_of(heading);
    ahead * vec2(way.x, way.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_goes_somewhere_gets_there_without_a_jump() {
        let line = vec![vec2(-15.0, 0.3), vec2(-4.0, 0.3), vec2(0.0, 4.0), vec2(5.0, 1.0)];
        let walk = Walk::new(3.0, 2.0, line.clone(), [TO_SEATS, TO_GATE]);
        let steps: Vec<Steering> = (0..=1400).map(|it| walk.at(2.0 + it as f32 * 0.01)).collect();
        assert_eq!(steps[0].place, line[0]);
        assert!(steps[1400].place.distance(line[3]) < 1e-3, "{:?}", steps[1400]);
        assert!(turn_between(steps[1400].heading, TO_GATE).abs() < 1e-3);
        for it in steps.windows(2) {
            let (far, turn) = (it[0].place.distance(it[1].place), turn_between(it[0].heading, it[1].heading).abs());
            assert!(far < 0.022 && turn < 0.09, "{far} m and {turn} at {:?}", it[0]);
            assert!((far * 100.0 - it[0].speed).abs() < 0.15, "{} against {}", far * 100.0, it[0].speed);
        }
    }

    #[test]
    fn the_way_to_the_gate_begins_where_one_waits() {
        for (side, north) in [1.0, -1.0].into_iter().enumerate() {
            for before in [0.0, 3.0, 9.0, 24.0, 28.0] {
                let line = to_the_gate(north, before);
                assert!((long(&line) - before).abs() < 0.01, "{before}: {line:?}");
                assert_eq!(line.last(), Some(&BEHIND[side][0]));
                // It leads over a path, and not over the cliffs.
                assert!(line.iter().all(|it| ground(*it) > ARENA - 0.2), "{line:?}");
            }
        }
    }
}
