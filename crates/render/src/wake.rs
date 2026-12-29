//! Where hulls have gone: a row of marks for each of them, between which the water is white
//! for some seconds. See wake.wgsl.

use std::collections::VecDeque;

use bytemuck::{Pod, Zeroable};
use glam::Vec2;

use crate::ripples::Dip;

/// Marks of all hulls together, and of one of them. Match ripples.wgsl.
pub const MARKS: usize = 64;
const EACH: usize = 44;
/// The water shows nothing of a track that is so many seconds old.
const FADES: f32 = 13.0;
/// Below this speed through the water, in metres a second, a hull leaves nothing behind.
const DRIFTS: f32 = 0.9;
/// What is as narrow as a float only leaves a short line, in seconds.
const NARROW: (f32, f32) = (0.2, 3.0);

/// Matches `Mark` in wake.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Mark {
    pub place: Vec2,
    pub gone: f32,
    pub since: f32,
    pub speed: f32,
    pub half: f32,
    pub long: f32,
    pub churns: f32,
    pub along: f32,
    pub motor: f32,
    pub stirs: f32,
    pub _pad: f32,
}

/// The track of one hull, the latest mark first.
struct Wake {
    key: u32,
    marks: VecDeque<Mark>,
    /// Metres that it has gone, and where its stern was in the frame before.
    along: f32,
    stern: Vec2,
    /// It is in the water right now, and leaves marks there.
    there: bool,
    goes: bool,
}

#[derive(Default)]
pub struct Wakes {
    all: Vec<Wake>,
}

impl Wakes {
    pub fn clear(&mut self) {
        self.all.clear();
    }

    /// After so many seconds, in which the current has carried everything along.
    pub fn go_on(&mut self, bodies: &[Dip], current: Vec2, seconds: f32) {
        for wake in &mut self.all {
            for mark in &mut wake.marks {
                mark.place += current * seconds;
                mark.since += seconds;
            }
            wake.stern += current * seconds;
            (wake.there, wake.goes) = (false, false);
        }
        for it in bodies.iter().filter(|it| it.churns > 0.0 && it.depth > 0.0) {
            let stern = it.middle - it.way * it.half.x;
            let index = self.all.iter().position(|wake| wake.key == it.key).unwrap_or_else(|| {
                self.all.push(Wake { key: it.key, marks: VecDeque::new(), along: 0.0, stern, there: true, goes: false });
                self.all.len() - 1
            });
            self.all[index].leave(it, stern, seconds);
        }
        for wake in &mut self.all {
            while wake.marks.back().is_some_and(|it| it.since > if it.half < NARROW.0 { NARROW.1 } else { FADES }) {
                wake.marks.pop_back();
            }
        }
        self.all.retain(|it| it.there || !it.marks.is_empty());
    }

    /// All marks one behind the other, how many there are, and the corners around all that is
    /// white between them. The hulls that go come first.
    pub fn marks(&self) -> ([Mark; MARKS], u32, (Vec2, Vec2)) {
        let mut marks = [Mark::default(); MARKS];
        let mut count = 0;
        let (mut low, mut high) = (Vec2::MAX, Vec2::MIN);
        let mut wakes: Vec<&Wake> = self.all.iter().collect();
        wakes.sort_by_key(|it| (!it.goes, std::cmp::Reverse(it.marks.len())));
        for wake in wakes {
            let room = (MARKS - count).min(EACH);
            if room < 2 || wake.marks.len() < 2 {
                continue;
            }
            for mark in wake.marks.iter().take(room) {
                let mark = Mark { gone: wake.along - mark.along, ..*mark };
                let reach = 2.2 * mark.half + 0.42 * (mark.gone + mark.long).clamp(0.0, 40.0) + 2.5;
                low = low.min(mark.place - reach);
                high = high.max(mark.place + reach);
                marks[count] = mark;
                count += 1;
            }
            // Here its track ends.
            marks[count - 1].churns = 0.0;
        }
        (marks, count as u32, (low, high))
    }
}

impl Wake {
    /// The hull is there now.
    fn leave(&mut self, it: &Dip, stern: Vec2, seconds: f32) {
        let moved = stern - self.stern;
        (self.stern, self.there) = (stern, true);
        let speed = moved.dot(it.way) / seconds.max(1e-3);
        // The last two marks go along with it: where its bow meets the water, and its stern.
        if self.goes_along() {
            self.marks.drain(..2);
        }
        if speed < DRIFTS || moved.length() > 8.0 {
            return;
        }
        self.goes = true;
        self.along += moved.length();
        // A fast hull lifts its bow and meets the water further back.
        let long = it.half.x * (1.95 - 0.45 * ((speed - 6.0) / 14.0).clamp(0.0, 1.0));
        let mark = Mark { place: stern, along: self.along, speed, half: it.half.y, long, churns: it.churns, ..Mark::default() };
        // What has no motor hardly stirs the water behind it.
        let mark = Mark { motor: it.motor.unwrap_or(0.0), stirs: if it.motor.is_some() { 1.0 } else { 0.3 }, ..mark };
        let apart = (0.11 * speed).max(if it.half.y < NARROW.0 { 2.5 } else { 1.0 });
        let last = self.marks.front().copied();
        let bends = |last: &Mark| {
            let way = (stern - last.place).normalize_or_zero();
            self.along - last.along > 0.4 && way.dot(it.way) < 0.995
        };
        if last.is_none_or(|last| self.along - last.along > apart || bends(&last)) {
            self.marks.push_front(mark);
        }
        self.marks.push_front(mark);
        let bow = Mark { place: stern + it.way * long, gone: -long, since: -long / speed, along: self.along + long, ..mark };
        self.marks.push_front(bow);
        self.marks.truncate(EACH);
    }

    /// Whether its first two marks are those of the hull itself.
    fn goes_along(&self) -> bool {
        self.marks.front().is_some_and(|it| it.gone < 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec2;

    fn hull(middle: Vec2, way: Vec2) -> Dip {
        Dip { key: 7, middle, way, half: vec2(2.5, 0.8), depth: 0.3, most: 0.8, churns: 0.9, ..Dip::default() }
    }

    /// Goes ahead at so many metres a second and then round a bend, and returns the marks.
    fn sails(speed: f32, seconds: f32) -> (Vec<Mark>, (Vec2, Vec2)) {
        let mut wakes = Wakes::default();
        let (mut at, mut way) = (Vec2::ZERO, Vec2::X);
        for step in 0..(seconds * 60.0) as usize {
            if step as f32 > seconds * 30.0 {
                way = Vec2::from_angle(0.4 / 60.0).rotate(way);
            }
            at += way * speed / 60.0;
            wakes.go_on(&[hull(at, way)], Vec2::ZERO, 1.0 / 60.0);
        }
        let (marks, count, around) = wakes.marks();
        (marks[..count as usize].to_vec(), around)
    }

    #[test]
    fn a_track_follows_the_hull_and_ends() {
        let (marks, (low, high)) = sails(8.0, 12.0);
        assert!(marks.len() > 20 && marks.len() <= EACH, "{} marks", marks.len());
        // From the bow back, with nothing left out and nothing twice.
        assert!(marks[0].gone < 0.0 && marks[1].gone.abs() < 1e-3);
        assert!(marks.windows(2).all(|it| it[0].gone <= it[1].gone), "{marks:?}");
        for pair in marks.windows(2) {
            let apart = pair[0].place.distance(pair[1].place);
            assert!((apart - (pair[1].gone - pair[0].gone)).abs() < 0.05, "{pair:?}");
        }
        assert!(marks.iter().all(|it| it.place.cmpgt(low).all() && it.place.cmplt(high).all()));
        assert!(marks[..marks.len() - 1].iter().all(|it| it.churns > 0.0));
        assert_eq!(marks[marks.len() - 1].churns, 0.0, "the track goes on into nothing");
    }

    #[test]
    fn what_drifts_leaves_nothing() {
        assert!(sails(0.5, 6.0).0.is_empty());
    }

    #[test]
    fn a_track_fades_once_the_hull_is_gone() {
        let mut wakes = Wakes::default();
        for step in 0..240 {
            wakes.go_on(&[hull(vec2(step as f32 * 0.2, 0.0), Vec2::X)], Vec2::ZERO, 1.0 / 60.0);
        }
        wakes.go_on(&[], Vec2::ZERO, 1.0 / 60.0);
        assert!(wakes.marks().1 > 4, "it was gone at once");
        (0..((FADES + 1.0) * 10.0) as usize).for_each(|_| wakes.go_on(&[], Vec2::ZERO, 0.1));
        assert_eq!(wakes.marks().1, 0);
    }
}
