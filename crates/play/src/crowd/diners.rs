//! Those who sit in a restaurant with a tray before them, or on the steps before a stage. They eat if they have something,
//! tell something to whoever sits with them, and look around in between.

use glam::{Vec2, Vec3, vec2, vec3};
use studio_assets::crowd::{Passers, Sex};
use studio_assets::people::Joint;

use super::bones::{SHIN, THIGH};
use super::party::manners::{self, Act, Chair, Mood, Seat};
use super::{Figure, Luck, Manner, Steering, Streets, dress};
use crate::math::{heading_of, smoothing, turn_between};

/// From this height on a seat is a stool at a high table, in metres above the floor.
const STOOL: f32 = 0.6;
/// They talk to somebody who sits so close, in metres, and rather to those before them than beside them: whoever is one
/// radian aside counts as so much farther away.
const COMPANY: f32 = 1.7;
const ASIDE: f32 = 0.6;

pub(super) struct Diner {
    figure: Figure,
    steering: Steering,
    level: f32,
    seat: Seat,
    /// Whether she is a woman, and whether her skirt ends below the knees.
    wears: [bool; 2],
    /// They have a meal before them.
    meal: bool,
    /// How far to their left whoever they talk to is, in radians.
    company: Option<f32>,
    act: Act,
    /// Seconds since that began, how long it takes, and since they are there.
    since: f32,
    lasts: f32,
    time: f32,
    gaze: Vec2,
    chance: f32,
    luck: Luck,
}

impl Diner {
    /// Somebody on a seat that is so high, right above a place on the floor. They face that way, and eat if there is a `meal`.
    pub fn new(streets: &Streets, (feet, way, high): (Vec3, Vec2, f32), meal: bool, luck: &mut Luck) -> Option<Self> {
        let mut luck = Luck::new(luck.draw());
        let index = *streets.street.get((luck.share() * streets.street.len() as f32) as usize)?;
        let look = &streets.looks[index];
        let steering = Steering { place: vec2(feet.x, feet.z), heading: heading_of(vec3(way.x, 0.0, way.y)), ..Steering::default() };
        let (chance, woman, level) = (luck.share(), look.sex == Sex::Female, feet.y);
        let manner = Manner { width: if woman { 0.034 } else { 0.056 }, seed: chance, ..Manner::default() };
        let mut figure = Figure::new((index, look), streets.bones[index].clone(), dress(look, &mut luck), manner, &steering, |_| level);
        figure.blow(None);
        Some(Self {
            figure,
            steering,
            level,
            seat: Seat { chair: if high > STOOL { Chair::Stool } else { Chair::Table }, high, arms: [None; 2], back: [None; 2] },
            wears: [woman, look.skirt.is_some_and(|it| it.low < look.bones[THIGH[0] + SHIN].at.y)],
            meal,
            company: None,
            act: Act::Rests,
            since: 0.0,
            lasts: luck.between(0.2, 5.0),
            time: luck.between(0.0, 60.0),
            gaze: Vec2::ZERO,
            chance,
            luck,
        })
    }

    /// Lets each of them know who sits with them.
    pub fn meet(all: &mut [Self]) {
        let places: Vec<Vec2> = all.iter().map(|it| it.steering.place).collect();
        for (index, it) in all.iter_mut().enumerate() {
            let own = &it.steering;
            let others = places.iter().enumerate().filter(|other| other.0 != index).map(|(_, at)| *at - own.place).filter(|way| way.length() < COMPANY);
            let others = others.map(|way| (way.length(), -turn_between(own.heading, heading_of(vec3(way.x, 0.0, way.y))))).filter(|it| it.1.abs() < 1.9);
            let score = |it: &(f32, f32)| it.0 + ASIDE * it.1.abs();
            it.company = others.min_by(|a, b| score(a).total_cmp(&score(b))).map(|it| it.1);
        }
    }

    pub fn update(&mut self, seconds: f32) {
        (self.since, self.time) = (self.since + seconds, self.time + seconds);
        if self.since >= self.lasts {
            let talks = if self.company.is_some() { 0.3 } else { 0.0 };
            let (act, [low, high]) = match self.luck.share() {
                it if it < talks => (Act::Talks, [3.0, 6.5]),
                it if it < talks + 0.45 && self.meal && self.act != Act::Eats => (Act::Eats, [2.3, 3.2]),
                _ => (Act::Rests, [2.0, 6.0]),
            };
            (self.act, self.since, self.lasts) = (act, 0.0, self.luck.between(low, high));
        }
        let slow = (self.time * 0.31 + self.chance * 9.0).sin();
        let looks = match self.company {
            // At what they are about to eat.
            _ if self.act == Act::Eats => vec2(0.0, -0.40),
            // Whoever waits for a dance looks at the stage most of the time.
            Some(left) if self.act == Act::Talks || slow > if self.meal { -0.2 } else { 0.6 } => vec2(left.clamp(-1.2, 1.2), -0.03),
            _ => vec2(0.5 * slow, if self.meal { -0.25 } else { 0.0 } + 0.25 * (self.time * 0.19).sin()),
        };
        self.gaze += (looks - self.gaze) * smoothing(seconds, 0.25);
        let mood = Mood {
            act: self.act,
            since: self.since,
            lasts: self.lasts,
            time: self.time,
            beat: 0.0,
            feels: 0.0,
            gaze: self.gaze,
            chance: self.chance,
            glass: None,
        };
        let (bones, mut placed) = (self.figure.bones.clone(), Vec::<Joint>::new());
        let held = manners::sits(&bones, &self.seat, &mood, self.wears, &mut placed);
        let posture = held.posture(&bones, self.level, &mut placed);
        self.figure.hold(posture, &self.steering, self.level, false, seconds);
    }

    pub fn show(&self, passers: &mut Passers) {
        self.figure.show(passers);
    }
}

#[cfg(test)]
mod tests {
    use super::super::bones::{HAND, HEAD, HIPS, SHOULDER};
    use super::*;

    /// Two who sit across from each other at a table, and one alone on a stool at a bar.
    #[test]
    fn they_sit_on_their_seats_and_eat() {
        let file = studio_assets::library_folder().join(studio_assets::crowd::FILE);
        let Ok(looks) = studio_assets::crowd::wardrobe(&file).map(|it| it.looks(1)) else { return };
        let streets = Streets::new(looks, 7);
        let seats = [(vec3(0.0, 2.0, 0.0), Vec2::Y, 0.45), (vec3(0.0, 2.0, 1.24), Vec2::NEG_Y, 0.45), (vec3(9.0, 2.0, 0.0), Vec2::X, 0.77)];
        let mut eaten = 0;
        for seed in 0..12 {
            let mut luck = Luck::new(seed);
            let mut all: Vec<Diner> = seats.iter().map(|&it| Diner::new(&streets, it, true, &mut luck).expect("there are people")).collect();
            Diner::meet(&mut all);
            assert!(all[0].company.is_some_and(|it| it.abs() < 0.1) && all[1].company.is_some() && all[2].company.is_none());
            for _ in 0..30 * 24 {
                for (it, seat) in all.iter_mut().zip(seats) {
                    it.update(1.0 / 30.0);
                    let joints = it.figure.joints();
                    let at = |bone: usize| it.figure.now.transform_point3(joints[bone].place);
                    let hips = at(HIPS) - seat.0;
                    assert!(vec2(hips.x, hips.z).length() < 0.12 && (0.0..0.2).contains(&(hips.y - seat.2)), "they sit at {hips}");
                    assert!((1.0..1.75).contains(&(at(HEAD).y - 2.0)), "a head is {} m up", at(HEAD).y - 2.0);
                    let closest = SHOULDER.map(|it| at(it + HAND).distance(at(HEAD))).into_iter().fold(f32::MAX, f32::min);
                    eaten += usize::from(closest < 0.25);
                }
            }
        }
        assert!(eaten > 300, "a hand is at a mouth only {eaten} times");
    }
}
