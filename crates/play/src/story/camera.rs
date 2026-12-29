//! Whoever holds the camera: it glides from place to place, follows what it looks at a little
//! late, as a person would, and trembles if it is held by hand.

use std::collections::BTreeMap;

use glam::{Vec2, Vec3, vec2};

use super::place::{Frame, Known, Place};
use super::script::Shot;
use crate::follow::View;
use crate::math::{heading_of, smoothing, turn_between, way_of};

/// How wide the picture is compared to its height, between the black bars.
pub const WIDE: f32 = 2.39;
/// Half as wide as the film in a cinema camera, in millimetres.
const HALF_FILM: f32 = 12.45;
/// Seconds that the camera lags behind bumps and bends of what it goes along with.
const BUMPS: f32 = 0.35;
const BENDS: f32 = 0.45;
/// The names of places on something that end like this move exactly as it does, as if the
/// camera were screwed to it.
pub const MOUNT: &str = ".mount";

/// What the camera sees, and what is sharp in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture {
    pub view: View,
    /// Metres ahead that are sharp, and how wide a point of light gets that is infinitely far
    /// away, as a part of the height of the window.
    pub focus: f32,
    pub blur: f32,
}

/// The lens, in millimetres, through which one sees as much in a window of that shape as with a field of view that is so wide
/// from its lower to its upper edge.
pub fn lens_of(fov: f32, shape: f32) -> f32 {
    HALF_FILM / ((0.5 * fov).tan() * shape.min(WIDE))
}

#[derive(Default)]
pub struct Operator {
    /// The way that the camera takes, once the shot has begun.
    rail: Vec<Vec3>,
    /// Where it looks.
    way: Option<Vec3>,
    /// What it goes along with, without its bumps.
    carried: BTreeMap<String, Frame>,
    clock: f32,
}

/// Knows some things a little differently.
struct Smooth<'a, K> {
    known: &'a K,
    carried: &'a BTreeMap<String, Frame>,
}

impl<K: Known> Known for Smooth<'_, K> {
    fn find(&self, name: &str) -> Option<Frame> {
        self.carried.get(name).copied().or_else(|| self.known.find(name))
    }

    fn ground(&self, at: Vec2) -> f32 {
        self.known.ground(at)
    }
}

impl Operator {
    /// A new shot begins.
    pub fn cut(&mut self) {
        *self = Self { clock: self.clock, ..Self::default() };
    }

    /// What it sees `share` of the way through a shot, `seconds` after the last picture. The
    /// window is `shape` times as wide as it is high.
    pub fn film(&mut self, shot: &Shot, share: f32, shape: f32, known: &impl Known, seconds: f32) -> Option<Picture> {
        self.clock += seconds;
        let share = shot.ease.at(share);
        let places = || std::iter::once(&shot.eye).chain(&shot.past).chain(&shot.eye_to);
        let rail: Vec<Vec3> = if shot.along {
            self.carry(places(), known, seconds);
            let smooth = Smooth { known, carried: &self.carried };
            places().filter_map(|it| it.now(&smooth)).map(|it| it.place).collect()
        } else {
            if self.rail.is_empty() {
                self.rail = places().filter_map(|it| it.now(known)).map(|it| it.place).collect();
            }
            self.rail.clone()
        };
        let mut eye = along(&rail, share)?;
        eye.y = eye.y.max(known.ground(vec2(eye.x, eye.z)) + 0.12);
        let seen = |place: &Place| place.now(known).map(|it| it.place);
        let from = seen(&shot.look)?;
        let target = shot.look_to.as_ref().and_then(seen).map_or(from, |to| turned(eye, [from, to], share));
        let goal = (target - eye).normalize_or(Vec3::NEG_Z);
        let before = self.way.unwrap_or(goal);
        let way = before.lerp(goal, smoothing(seconds, shot.lag)).normalize_or(goal);
        self.way = Some(way);
        let sharp = shot.focus.as_ref().and_then(seen).unwrap_or(target);
        let lens = shot.lens * (shot.lens_to.unwrap_or(shot.lens) / shot.lens).powf(share);
        let (shakes, moves) = self.trembles(shot.hand);
        let focus = (sharp - eye).dot(way).max(0.1);
        // As through a real lens, whose opening is an f-number of this for a blur of 1.
        const OPENING: f32 = 3.2;
        let spot = lens * lens / (OPENING * (1000.0 * focus - lens).max(1.0));
        let shape = shape.min(WIDE);
        Some(Picture {
            view: View {
                eye: eye + moves,
                heading: heading_of(way) + shakes.x,
                pitch: way.y.clamp(-1.0, 1.0).asin() + shakes.y,
                fov: 2.0 * (HALF_FILM / lens / shape).atan(),
            },
            focus,
            blur: (shot.blur * spot * shape / (2.0 * HALF_FILM)).min(0.06),
        })
    }

    /// Follows what the camera goes along with, but not every bump of it.
    fn carry<'a>(&mut self, places: impl Iterator<Item = &'a Place>, known: &impl Known, seconds: f32) {
        for name in places.flat_map(Place::names).filter(|it| !it.ends_with(MOUNT)) {
            let Some(now) = known.find(name).map(|it| it.level()) else { continue };
            let kept = self.carried.entry(name.into()).or_insert(now);
            let high = kept.place.y + (now.place.y - kept.place.y) * smoothing(seconds, BUMPS);
            *kept = Frame { place: now.place.with_y(high), turn: kept.turn.slerp(now.turn, smoothing(seconds, BENDS)) };
        }
    }

    /// Hands are never quite still: how far they turn the camera, right and up, and move it.
    fn trembles(&self, hand: f32) -> (Vec2, Vec3) {
        let wave = |quick: f32, late: f32| (self.clock * quick + late).sin();
        let slow = vec2(wave(3.1, 0.0) + 0.6 * wave(5.3, 1.0), wave(3.7, 2.0) + 0.6 * wave(6.1, 0.5));
        let quick = vec2(wave(17.0, 0.3) + wave(29.0, 1.2), wave(19.0, 2.2) + wave(31.0, 0.1));
        let turns = hand * (0.0062 * slow + 0.0011 * quick);
        let moves = 0.012 * hand * Vec3::new(wave(2.3, 1.0), wave(4.6, 0.0), wave(2.9, 2.0));
        (turns, moves)
    }
}

/// What a camera looks at that turns evenly from one thing to another, however much closer one
/// of them is.
fn turned(eye: Vec3, things: [Vec3; 2], share: f32) -> Vec3 {
    let [from, to] = things.map(|it| {
        let way = (it - eye).normalize_or(Vec3::NEG_Z);
        (heading_of(way), way.y.clamp(-1.0, 1.0).asin(), it.distance(eye).max(0.01))
    });
    let heading = from.0 + share * turn_between(from.0, to.0);
    let pitch = from.1 + share * (to.1 - from.1);
    eye + from.2 * (to.2 / from.2).powf(share) * (pitch.cos() * way_of(heading) + pitch.sin() * Vec3::Y)
}

/// A smooth way through some places, at an even speed.
fn along(places: &[Vec3], share: f32) -> Option<Vec3> {
    let (first, last) = (*places.first()?, *places.last()?);
    if places.len() < 3 {
        return Some(first.lerp(last, share));
    }
    let point = |index: isize| {
        let end = places.len() as isize - 1;
        // The way goes straight on beyond both ends.
        match index {
            _ if index < 0 => 2.0 * places[0] - places[1],
            _ if index > end => 2.0 * places[end as usize] - places[end as usize - 1],
            _ => places[index as usize],
        }
    };
    let curve = |index: usize, t: f32| {
        let [a, b, c, d] = [-1, 0, 1, 2].map(|it| point(index as isize + it));
        let (one, two) = (0.5 * (c - a), 0.5 * (d - b));
        let (t2, t3) = (t * t, t * t * t);
        b * (2.0 * t3 - 3.0 * t2 + 1.0) + one * (t3 - 2.0 * t2 + t) + c * (3.0 * t2 - 2.0 * t3) + two * (t3 - t2)
    };
    // Even in metres, whatever the distances between the places are.
    const STEPS: usize = 24;
    let steps = (places.len() - 1) * STEPS;
    let place = |step: usize| {
        let step = step.min(steps);
        let index = (step / STEPS).min(places.len() - 2);
        curve(index, (step - index * STEPS) as f32 / STEPS as f32)
    };
    let long: f32 = (0..steps).map(|it| place(it).distance(place(it + 1))).sum();
    let mut left = share.clamp(0.0, 1.0) * long;
    for step in 0..steps {
        let (from, to) = (place(step), place(step + 1));
        let part = from.distance(to);
        if left <= part {
            return Some(from.lerp(to, left / part.max(1e-6)));
        }
        left -= part;
    }
    Some(last)
}

#[cfg(test)]
mod tests {
    use glam::vec3;

    use super::*;

    struct Walker(Vec3);

    impl Known for Walker {
        fn find(&self, name: &str) -> Option<Frame> {
            (name == "ann").then(|| Frame::standing(self.0, 0.0))
        }

        fn ground(&self, _: Vec2) -> f32 {
            0.0
        }
    }

    fn shot(text: &str) -> Shot {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn the_camera_glides_and_looks_at_somebody() {
        let shot = shot(r#"{"seconds":4,"eye":"0 2 0","eye_to":"4 2 0","look":"ann 0 1.6 0"}"#);
        let ann = Walker(vec3(2.0, 0.0, -5.0));
        let mut operator = Operator::default();
        let first = operator.film(&shot, 0.0, 1.6, &ann, 1.0 / 60.0).unwrap();
        assert_eq!(first.view.eye, vec3(0.0, 2.0, 0.0));
        // She is to the right of north at first, and to the left of it in the end.
        assert!((first.view.heading - 0.4_f32.atan()).abs() < 1e-4);
        let last = (1..=240).map(|it| operator.film(&shot, it as f32 / 240.0, 1.6, &ann, 1.0 / 60.0).unwrap()).last().unwrap();
        assert_eq!(last.view.eye, vec3(4.0, 2.0, 0.0));
        let aside = crate::math::turn_between(0.0, last.view.heading);
        assert!((-0.4..-0.32).contains(&aside), "{aside}");
        // The same part of the world from side to side, whatever the window looks like.
        let wide = |shape: f32| (operator_fov(&shot, shape) / 2.0).tan() * shape;
        assert!((wide(1.6) - wide(1.2)).abs() < 1e-5);
    }

    #[test]
    fn it_turns_evenly_from_something_close_to_something_far_away() {
        let shot = shot(r#"{"seconds":4,"eye":"0 2 0","look":"0 0 -2","look_to":"900 2 0","lag":0}"#);
        let ann = Walker(Vec3::ZERO);
        let seen = |share: f32| Operator::default().film(&shot, share, 1.6, &ann, 1.0).unwrap();
        for quarter in 0..=4 {
            let share = 0.25 * quarter as f32;
            let view = seen(share).view;
            assert!((view.heading - share * std::f32::consts::FRAC_PI_2).abs() < 1e-3, "{share}: {}", view.heading);
            assert!((view.pitch + (1.0 - share) * std::f32::consts::FRAC_PI_4).abs() < 1e-3, "{share}: {}", view.pitch);
        }
    }

    fn operator_fov(shot: &Shot, shape: f32) -> f32 {
        Operator::default().film(shot, 0.0, shape, &Walker(Vec3::NEG_Z), 0.01).unwrap().view.fov
    }

    #[test]
    fn it_goes_along_at_the_side_of_somebody() {
        let shot = shot(r#"{"seconds":4,"eye":"ann 1 1.5 0","look":"ann 0 1.5 0","along":true}"#);
        let mut operator = Operator::default();
        for step in 0..120 {
            // Bobs up and down on her way north.
            let time = step as f32 / 60.0;
            let ann = Walker(vec3(0.0, 0.03 * (12.0 * time).sin(), -1.4 * time));
            let view = operator.film(&shot, time / 4.0, 1.6, &ann, 1.0 / 60.0).unwrap().view;
            assert!((view.eye.z - ann.0.z).abs() < 1e-4 && (view.eye.x - 1.0).abs() < 1e-4);
            assert!((view.eye.y - 1.5).abs() < 0.012, "{}", view.eye.y);
        }
    }

    #[test]
    fn curves_pass_through_their_places_at_an_even_speed() {
        let places = [vec3(0.0, 0.0, 0.0), vec3(1.0, 0.0, 0.0), vec3(6.0, 3.0, 0.0), vec3(8.0, 3.0, 9.0)];
        let steps: Vec<Vec3> = (0..=200).map(|it| along(&places, it as f32 / 200.0).unwrap()).collect();
        for place in places {
            let closest = steps.iter().map(|it| it.distance(place)).fold(f32::MAX, f32::min);
            assert!(closest < 0.06, "{place} is missed by {closest}");
        }
        let speeds: Vec<f32> = steps.windows(2).map(|it| it[0].distance(it[1])).collect();
        let (least, most) = speeds.iter().fold((f32::MAX, 0.0_f32), |(a, b), &it| (a.min(it), b.max(it)));
        assert!(most / least < 1.08, "{least} to {most}");
    }
}
