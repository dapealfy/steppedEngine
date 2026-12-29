//! Finds the moment among all takes that goes on best from how somebody moves now to
//! where they want to go: where their feet and hips are and how fast those move has to
//! fit, and so does the way they take in the next second.

use std::ops::Range;

use glam::{Quat, Vec2, Vec3, vec2, vec3};
use studio_assets::people::moves::{Kind, Moves, RATE};
use studio_assets::people::{Joint, Posture, Rig};

use crate::math::turn_between;

/// What a moment looks like, seen from the place on the ground and the way somebody
/// faces, in metres and seconds: the left and the right ankle, how fast they move, how
/// fast the hips move, whether each foot stands, then where he is in a third, two thirds
/// and a whole second, and which way he faces then.
pub type Look = [f32; COUNT];
const COUNT: usize = 29;
const FEET: Range<usize> = 0..6;
const FEET_SPEED: Range<usize> = 6..12;
const HIPS_SPEED: Range<usize> = 12..15;
const DOWN: Range<usize> = 15..17;
const PATH: Range<usize> = 17..23;
const FACING: Range<usize> = 23..29;
/// Moments ahead.
pub const AHEAD: [usize; 3] = [20, 40, 60];

/// How much each part of a look counts.
const COUNTS: [(Range<usize>, f32); 6] =
    [(FEET, 0.75), (FEET_SPEED, 1.1), (HIPS_SPEED, 1.1), (DOWN, 0.6), (PATH, 1.35), (FACING, 1.35)];
/// A foot stands more or less, over so many moments before and after.
const ABOUT: usize = 4;

/// A moment of a take, as it was or with left and right swapped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub take: usize,
    /// Moments since its beginning.
    pub time: f32,
    pub mirrored: bool,
}

pub struct Index {
    /// How every moment of everything looks.
    looks: Vec<Look>,
    /// How far each foot turns to the left from one moment to the next, in the world.
    swivels: Vec<[f32; 2]>,
    /// What to multiply each number with to compare it.
    scale: Look,
    /// Every second moment to go on with, and how it looks, ready to be compared.
    spots: Vec<(u32, u16, bool)>,
    ready: Vec<Look>,
    /// Average forward speed of each complete, repeatable gait.
    cycles: Vec<(usize, f32)>,
    /// Which takes somebody runs in, and how many moments each has: a circle has no end.
    runs: Vec<bool>,
    ends: Vec<u16>,
}

/// Whoever is never faster than this in a take, in metres a second, only walks in it.
const WALKS: f32 = 2.4;

/// The bones from the hips down to an ankle.
pub type Leg = [usize; 3];

/// Where the ankles are, for a posture, and how the feet are turned.
fn ankles(rig: &Rig, legs: &[Leg; 2], posture: &Posture) -> [Joint; 2] {
    let hips = Joint { turn: posture.turns[0], place: posture.hips };
    legs.map(|leg| {
        let down = |above: Joint, &bone: &usize| above.after(Joint { turn: posture.turns[bone], place: rig.bones[bone].rest.place });
        leg.iter().fold(hips, down)
    })
}

/// Left and right swapped.
pub fn mirrored(it: &Look) -> Look {
    let mut out = *it;
    for part in [FEET, FEET_SPEED] {
        let middle = part.start + 3;
        for axis in 0..3 {
            let sign = if axis == 0 { -1.0 } else { 1.0 };
            out[part.start + axis] = sign * it[middle + axis];
            out[middle + axis] = sign * it[part.start + axis];
        }
    }
    out.swap(DOWN.start, DOWN.start + 1);
    for index in [HIPS_SPEED.start].into_iter().chain(PATH.step_by(2)).chain(FACING.step_by(2)) {
        out[index] = -it[index];
    }
    out
}

/// Where somebody is on the ground at a moment after the beginning of a take, that may
/// be long after its end: a circle goes on, and everybody else goes on as they did.
pub fn onward(moves: &Moves, take: usize, moment: usize) -> (Vec2, f32) {
    let it = &moves.takes[take];
    let count = it.moments.len();
    let at = |moment: usize| {
        let way = moves.ways[it.moments.start + moment];
        (vec2(way.place[0], way.place[2]), way.turn)
    };
    if moment < count {
        return at(moment);
    }
    let last = at(count - 1);
    if it.circle {
        let (rounds, rest) = (moment / (count - 1), moment % (count - 1));
        let (first, now) = (at(0), at(rest));
        return (now.0 + (last.0 - first.0) * rounds as f32, now.1);
    }
    let before = at(count.saturating_sub(7));
    let more = (moment + 1 - count) as f32 / 6.0;
    (last.0 + (last.0 - before.0) * more, last.1)
}

impl Index {
    pub fn new(rig: &Rig, legs: &[Leg; 2]) -> Self {
        let moves = &rig.moves;
        let mut looks = Vec::with_capacity(moves.ways.len());
        let mut swivels = Vec::with_capacity(moves.ways.len());
        let rest = rig.at_rest();
        for (take, it) in moves.takes.iter().enumerate() {
            let count = it.moments.len();
            // In the world of the recording.
            let mut points = Vec::with_capacity(count);
            let places: Vec<[Vec3; 3]> = (it.moments.clone())
                .map(|moment| {
                    let posture = moves.posture(take, moment);
                    let way = moves.ways[moment];
                    let turn = Quat::from_rotation_y(way.turn);
                    let there = |own: Vec3| Vec3::from(way.place) + turn * own;
                    let feet = ankles(rig, legs, &posture);
                    points.push([0, 1].map(|side| {
                        let ahead = turn * feet[side].turn * rest[legs[side][2]].turn.conjugate() * Vec3::Z;
                        ahead.x.atan2(ahead.z)
                    }));
                    [feet[0].place, feet[1].place, posture.hips].map(there)
                })
                .collect();
            swivels.extend((0..count).map(|moment| {
                let (a, b) = (moment.saturating_sub(1), (moment + 1).min(count - 1));
                [0, 1].map(|side| turn_between(points[a][side], points[b][side]) / (b - a) as f32)
            }));
            let speed = |moment: usize, which: usize| {
                let (a, b) = (moment.saturating_sub(1), (moment + 1).min(count - 1));
                (places[b][which] - places[a][which]) * (RATE / (b - a) as f32)
            };
            for (moment, now) in places.iter().enumerate() {
                let way = moves.ways[it.moments.start + moment];
                let back = Quat::from_rotation_y(-way.turn);
                let mut look = [0.0; COUNT];
                for foot in 0..2 {
                    let own = back * (now[foot] - Vec3::from(way.place));
                    look[FEET.start + 3 * foot..][..3].copy_from_slice(&own.to_array());
                    look[FEET_SPEED.start + 3 * foot..][..3].copy_from_slice(&(back * speed(moment, foot)).to_array());
                }
                look[HIPS_SPEED].copy_from_slice(&(back * speed(moment, 2)).to_array());
                for foot in 0..2 {
                    let about = moment.saturating_sub(ABOUT)..(moment + ABOUT + 1).min(count);
                    let share = 1.0 / about.len() as f32;
                    look[DOWN.start + foot] = about.map(|near| share * f32::from(moves.down[it.moments.start + near][foot])).sum();
                }
                for (step, ahead) in AHEAD.into_iter().enumerate() {
                    let (place, turn) = onward(moves, take, moment + ahead);
                    let own = back * vec3(place.x - way.place[0], 0.0, place.y - way.place[2]);
                    let (x, z) = (turn - way.turn).sin_cos();
                    look[PATH.start + 2 * step..][..2].copy_from_slice(&[own.x, own.z]);
                    look[FACING.start + 2 * step..][..2].copy_from_slice(&[x, z]);
                }
                looks.push(look);
            }
        }
        let of = |kind: Kind| moves.takes.iter().filter(move |it| it.kind == kind).flat_map(|it| it.moments.clone());
        let mut scale = [0.0; COUNT];
        for (part, counts) in COUNTS {
            // How far the numbers of this part spread, all together.
            let spread: f32 = (part.clone())
                .map(|index| {
                    let (mut sum, mut squares, mut count) = (0.0_f64, 0.0_f64, 0.0_f64);
                    for moment in of(Kind::Go) {
                        let it = f64::from(looks[moment][index]);
                        (sum, squares, count) = (sum + it, squares + it * it, count + 1.0);
                    }
                    let mean = sum / count.max(1.0);
                    (squares / count.max(1.0) - mean * mean).max(0.0).sqrt() as f32
                })
                .sum::<f32>()
                / part.len() as f32;
            scale[part].fill(counts / spread.max(1e-3));
        }
        let cycles = moves.takes.iter().enumerate()
            .filter(|(_, it)| it.kind == Kind::Go && it.circle && it.moments.len() > 1)
            .map(|(take, it)| {
                let first = moves.ways[it.moments.start].place[2];
                let last = moves.ways[it.moments.end - 1].place[2];
                (take, (last - first) * RATE / (it.moments.len() - 1) as f32)
            }).collect();
        let runs = moves.takes.iter().map(|it| it.moments.clone().any(|moment| pace(&looks[moment]) > WALKS)).collect();
        let ends = moves.takes.iter().map(|it| if it.circle { u16::MAX } else { it.moments.len() as u16 }).collect();
        let mut index = Self { looks, swivels, scale, spots: Vec::new(), ready: Vec::new(), cycles, runs, ends };
        for (take, it) in moves.takes.iter().enumerate() {
            // What comes after a jump leads on as well as anything.
            let begin = match (it.kind, &it.air) {
                (Kind::Go, _) => 0,
                (Kind::Leap, Some(air)) => air.end + 6 - it.moments.start,
                _ => continue,
            };
            // Nobody begins with the end of something, unless that is standing there.
            let end = it.moments.len() - if it.circle { 1 } else { 12 };
            for moment in (begin..end).step_by(2) {
                let look = index.looks[it.moments.start + moment];
                for swapped in [false, true] {
                    let look = if swapped { mirrored(&look) } else { look };
                    index.spots.push((take as u32, moment as u16, swapped));
                    index.ready.push(index.scaled(&look));
                }
            }
        }
        index
    }

    pub fn cycle_speed(&self, take: usize) -> Option<f32> {
        self.cycles.iter().find(|it| it.0 == take).map(|it| it.1)
    }

    pub fn cycle(&self, pace: f32) -> Option<usize> {
        let error = |speed: f32| (speed - pace).abs();
        self.cycles.iter().filter(|it| error(it.1) < 0.10 * pace)
            .min_by(|a, b| error(a.1).total_cmp(&error(b.1))).map(|it| it.0)
    }

    /// The phase of this stride with the closest foot contacts, positions and velocities.
    pub fn in_step(&self, moves: &Moves, take: usize, now: &Look) -> Spot {
        let mut best = (Spot { take, time: 0.0, mirrored: false }, f32::MAX);
        for moment in 0..moves.takes[take].moments.len() - 1 {
            for mirrored in [false, true] {
                let spot = Spot { take, time: moment as f32, mirrored };
                let cost = self.off_now(now, &self.look(moves, spot));
                if cost < best.1 {
                    best = (spot, cost);
                }
            }
        }
        best.0
    }

    pub fn scaled(&self, look: &Look) -> Look {
        std::array::from_fn(|index| look[index] * self.scale[index])
    }

    /// How a moment looks.
    pub fn look(&self, moves: &Moves, spot: Spot) -> Look {
        let moments = &moves.takes[spot.take].moments;
        let look = &self.looks[(moments.start + spot.time.round() as usize).min(moments.end - 1)];
        if spot.mirrored { mirrored(look) } else { *look }
    }

    /// How far each foot turns to the left in a moment, in the world.
    pub fn swivels(&self, moves: &Moves, spot: Spot) -> [f32; 2] {
        let moments = &moves.takes[spot.take].moments;
        let [left, right] = self.swivels[(moments.start + spot.time.round() as usize).min(moments.end - 1)];
        if spot.mirrored { [-right, -left] } else { [left, right] }
    }

    /// The best moment to go on with, and how far off it is. Those `near` where one is
    /// anyway don't count, and for somebody who is `calm` neither do the takes of a run: the
    /// first step of a sprint fits a quick first step of a walk, but nobody ducks to set off
    /// at a walk. So many moments have to be `left` of a take.
    pub fn best(&self, wanted: &Look, near: Option<Spot>, calm: bool, left: u16) -> (Spot, f32) {
        let wanted = self.scaled(wanted);
        let mut best = (0, f32::MAX);
        for (index, look) in self.ready.iter().enumerate() {
            let off = off(&wanted, look);
            if off < best.1 {
                let (take, time, mirrored) = self.spots[index];
                let close = near.is_some_and(|it| {
                    it.take == take as usize && it.mirrored == mirrored && (it.time - f32::from(time)).abs() < 18.0
                });
                if !close && !(calm && self.runs[take as usize]) && self.ends[take as usize] - time > left {
                    best = (index, off);
                }
            }
        }
        let (take, time, mirrored) = self.spots[best.0];
        (Spot { take: take as usize, time: f32::from(time), mirrored }, best.1)
    }

    /// How far one look is off from another.
    pub fn off(&self, wanted: &Look, look: &Look) -> f32 {
        off(&self.scaled(wanted), &self.scaled(look))
    }

    /// The same for how somebody holds themself and moves only, not for where they go.
    pub fn off_now(&self, wanted: &Look, look: &Look) -> f32 {
        (0..PATH.start).map(|index| ((wanted[index] - look[index]) * self.scale[index]).powi(2)).sum()
    }
}

fn off(a: &Look, b: &Look) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum()
}

/// The parts of a look that say where somebody wants to go, from places and facings.
pub fn heading_for(look: &mut Look, path: [Vec2; 3], facing: [f32; 3]) {
    for step in 0..3 {
        look[PATH.start + 2 * step..][..2].copy_from_slice(&path[step].to_array());
        let (x, z) = facing[step].sin_cos();
        look[FACING.start + 2 * step..][..2].copy_from_slice(&[x, z]);
    }
}

/// Where the ankles are, for somebody who stands.
pub fn standing(look: &mut Look, feet: [Vec3; 2]) {
    look[..DOWN.start].fill(0.0);
    look[DOWN].fill(1.0);
    look[0..3].copy_from_slice(&feet[0].to_array());
    look[3..6].copy_from_slice(&feet[1].to_array());
}

/// The hips of somebody who stands are on their way already, so many metres a second.
pub fn leaning(look: &mut Look, way: Vec2) {
    (look[HIPS_SPEED.start], look[HIPS_SPEED.start + 2]) = (way.x, way.y);
}

/// The way on from two thirds of a second to a whole one, and the speed on it.
pub fn way_on(look: &Look) -> Vec2 {
    let at = |step: usize| vec2(look[PATH.start + 2 * step], look[PATH.start + 2 * step + 1]);
    (at(2) - at(1)) * (RATE / (AHEAD[2] - AHEAD[1]) as f32)
}

/// How fast the hips go over the ground.
pub fn pace(look: &Look) -> f32 {
    look[HIPS_SPEED.start].hypot(look[HIPS_SPEED.start + 2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_are_the_same_swapped_twice() {
        let look: Look = std::array::from_fn(|index| index as f32 + 0.5);
        let other = mirrored(&look);
        assert_eq!(mirrored(&other), look);
        // The left foot is to the left of somebody, and the right one to the right.
        assert_eq!(other[0..3], [-look[3], look[4], look[5]]);
        assert_eq!((other[15], other[16]), (look[16], look[15]));
        assert_eq!((other[17], other[18]), (-look[17], look[18]));
    }

    #[test]
    fn a_moment_goes_on_best_with_itself() {
        let Ok(people) = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")) else { return };
        let rig = &people[0].rig;
        let bone = |name: &str| rig.bone(name).unwrap();
        let legs = ["Left", "Right"].map(|side| ["UpLeg", "Leg", "Foot"].map(|part| bone(&format!("{side}{part}"))));
        let index = Index::new(rig, &legs);
        let take = rig.moves.takes.iter().position(|it| it.kind == Kind::Go && !it.circle).unwrap();
        for mirrored in [false, true] {
            let spot = Spot { take, time: 40.0, mirrored };
            let look = index.look(&rig.moves, spot);
            let (best, off) = index.best(&look, None, false, 0);
            assert_eq!((best, off), (spot, 0.0));
            // Unless that is just where one is.
            let (other, off) = index.best(&look, Some(spot), false, 0);
            assert!(off > 0.0 && (other.take != take || (other.time - 40.0).abs() >= 18.0 || other.mirrored != mirrored));
        }
    }

    #[test]
    fn a_circle_goes_on_and_on() {
        let Ok(people) = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")) else { return };
        let moves = &people[0].rig.moves;
        let Some(take) = moves.takes.iter().position(|it| it.circle) else { return };
        let round = moves.takes[take].moments.len() - 1;
        let far = |moment: usize| onward(moves, take, moment).0.distance(onward(moves, take, 0).0);
        for rounds in 1..4 {
            let long = far(round) * rounds as f32;
            assert!((far(round * rounds) - long).abs() < 0.02 * long, "{} after {rounds} rounds of {}", far(round * rounds), far(round));
        }
    }
}
