//! What moves his clothes and his hair: the wind where he is, the air that he walks or rides through, and
//! the body below them, which cloth follows a little later. people.wgsl shows what comes of it.

use glam::{Mat4, Vec3, Vec4, vec3};
use studio_assets::cars::Class;
use studio_assets::people::{Drape, Joint, Rig};
use studio_core::Wind;

use crate::math::smoothing;
use crate::{Play, follow};

/// The hems that swing: where the middle of each is at rest, in his own frame, and with which bone it goes. That
/// of his shirt, and those of the left and of the right leg of his shorts.
const HEMS: [(&str, Vec3); 3] = [("Hips", vec3(0.0, 0.93, 0.0)), ("LeftUpLeg", vec3(0.11, 0.66, 0.0)), ("RightUpLeg", vec3(-0.11, 0.66, 0.0))];
/// How fast cloth swings that nobody holds, in radians a second, and how much of that is lost each time.
const SWINGS: f32 = 14.0;
const LOST: f32 = 0.35;
/// It lies against him, so only so much of that is left, and never more than so many metres.
const LEFT: f32 = 0.5;
const FURTHEST: f32 = 0.028;
/// Whoever is somewhere else at once was put there: nothing goes so many metres in a second.
const FASTEST: f32 = 60.0;
/// The longest step in which a hem is moved on, in seconds.
const STEP: f32 = 0.008;
/// How often he feels about for walls and a roof, in seconds, and how far, in metres.
const LOOK: f32 = 0.4;
const WALLS: f32 = 5.0;
const ROOF: f32 = 8.0;

/// A hem as if it hung on a spring.
#[derive(Clone, Copy)]
struct Hem {
    /// Where it belongs, and how far behind that it is.
    place: Vec3,
    lag: Vec3,
    velocity: Vec3,
}

#[derive(Default)]
pub(crate) struct Flutter {
    bones: [Option<usize>; 3],
    hems: Option<[Hem; 3]>,
    /// How fast he goes, evened over a step.
    goes: Vec3,
    passed: f32,
    /// How much of the wind gets to him, from 0 in a room to 1 in the open, what it will be soon, and how
    /// long until he feels about again.
    open: f32,
    becomes: f32,
    waits: f32,
    /// The wind where he is. None if he sits in a car, whose air goes along with him.
    wind: Option<Vec3>,
    /// What came at him in the last frame.
    air: Vec3,
}

impl Flutter {
    pub fn new(rig: Option<&Rig>) -> Self {
        Self { bones: HEMS.map(|(name, _)| rig.and_then(|it| it.bone(name))), open: 1.0, becomes: 1.0, wind: Some(Vec3::ZERO), ..Self::default() }
    }

    pub fn go_on(&mut self, seconds: f32) {
        self.passed += seconds;
    }

    /// What his clothes do in this frame, with his body like this.
    pub fn drape(&mut self, now: &Mat4, bones: &[[Vec4; 2]]) -> Drape {
        let seconds = std::mem::take(&mut self.passed);
        let mut places = [Vec3::ZERO; 3];
        for ((place, bone), (_, rest)) in places.iter_mut().zip(self.bones).zip(HEMS) {
            let Some(joint) = bone.and_then(|it| bones.get(it)).map(|it| Joint::of(*it)) else { return Drape::default() };
            *place = now.transform_point3(joint.place + joint.turn * rest);
        }
        let new = places.map(|place| Hem { place, lag: Vec3::ZERO, velocity: Vec3::ZERO });
        let hems = self.hems.get_or_insert(new);
        if hems[0].place.distance(places[0]) > 0.5 + FASTEST * seconds {
            (*hems, self.goes) = (new, Vec3::ZERO);
        }
        if seconds > 0.0 {
            let goes = (places[0] - hems[0].place) / seconds;
            self.goes += (goes - self.goes) * smoothing(seconds, 0.15);
            for (hem, place) in hems.iter_mut().zip(places) {
                hem.move_to(place, seconds);
            }
        }
        self.air = self.wind.map_or(Vec3::ZERO, |it| it - self.goes);
        Drape { air: self.air, lags: hems.map(|it| (LEFT * it.lag).clamp_length_max(FURTHEST)) }
    }
}

impl Hem {
    fn move_to(&mut self, place: Vec3, seconds: f32) {
        let goes = (place - self.place) / seconds;
        if self.lag == Vec3::ZERO && self.velocity == Vec3::ZERO {
            // It begins with him.
            self.velocity = goes;
        }
        let steps = (seconds / STEP).ceil().max(1.0);
        let step = seconds / steps;
        for _ in 0..steps as u32 {
            let slides = self.velocity - goes;
            self.velocity += step * (-SWINGS * SWINGS * self.lag - 2.0 * LOST * SWINGS * slides);
            self.lag += step * (self.velocity - goes);
        }
        self.place = place;
    }
}

impl Play {
    /// The air that came at him in the last frame, in metres a second.
    pub fn air(&self) -> Vec3 {
        self.expression.flutter.air
    }

    /// The wind for those who are where he is, if he is not in a house.
    pub(crate) fn wind_outside(&self) -> Option<Wind> {
        (self.expression.flutter.open > 0.5).then(|| self.wind())
    }

    /// Finds out how much of the wind gets to him: walls keep it off, those most that it comes over, and a
    /// room lets none of it in.
    pub(crate) fn feel_the_wind(&mut self, seconds: f32) {
        let in_car = self.driving.and_then(|it| self.cars.get(it)).is_some_and(|it| it.kind.class == Class::Car);
        // Behind somebody on a scooter he sits in the open.
        let carried = self.is_carried() && !self.wears_helmet();
        let feet = self.focus().0;
        let wind = self.wind().velocity(glam::vec2(feet.x, feet.z));
        let wind = vec3(wind.x, 0.0, wind.y);
        let mut flutter = std::mem::take(&mut self.expression.flutter);
        flutter.waits -= seconds;
        if flutter.waits <= 0.0 && self.started {
            flutter.waits = LOOK;
            let chest = feet + 1.2 * Vec3::Y;
            let stands = |way: Vec3, reach: f32| f32::from(follow::clear(&self.around, chest, way, reach, None) < reach);
            let ahead = wind.normalize_or(Vec3::X);
            let aside = ahead.cross(Vec3::Y);
            let (before, others) = (stands(-ahead, WALLS), [ahead, aside, -aside].map(|it| stands(it, WALLS)).iter().sum::<f32>());
            flutter.becomes = if stands(Vec3::Y, ROOF) > 0.0 { 0.6 - 0.15 * (before + others) } else { 1.0 - 0.4 * before - 0.05 * others };
        }
        flutter.open += (flutter.becomes - flutter.open) * smoothing(seconds, 0.5);
        flutter.wind = (!in_car && !carried).then(|| flutter.open * wind);
        self.expression.flutter = flutter;
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use studio_assets::people::Bone;

    use super::*;

    fn rig() -> Rig {
        let bone = |name: &str, parent| Bone { name: name.into(), parent, rest: Joint::IDENTITY };
        Rig { bones: vec![bone("Hips", None), bone("LeftUpLeg", Some(0)), bone("RightUpLeg", Some(0))], ..Default::default() }
    }

    /// What his clothes do while he goes from place to place, 30 times a second.
    fn walks(flutter: &mut Flutter, seconds: f32, place: impl Fn(f32) -> Vec3) -> Vec<Drape> {
        let at_rest = vec![Joint::IDENTITY.dual(); 3];
        let frames = (seconds * 30.0) as usize;
        let mut frame = |it: usize| {
            flutter.go_on(1.0 / 30.0);
            flutter.drape(&Mat4::from_translation(place(it as f32 / 30.0)), &at_rest)
        };
        (0..frames).map(&mut frame).collect()
    }

    #[test]
    fn nothing_moves_on_whoever_stands_in_a_room() {
        let mut flutter = Flutter::new(Some(&rig()));
        assert!(walks(&mut flutter, 1.0, |_| Vec3::X).iter().all(|it| *it == Drape::default()));
    }

    #[test]
    fn whoever_walks_meets_the_air_and_his_hems_follow_his_steps() {
        let mut flutter = Flutter::new(Some(&rig()));
        flutter.wind = Some(vec3(0.0, 0.0, 3.0));
        // At 1.5 m/s, up and down by 2 cm with each step.
        let steps = |t: f32| vec3(1.5 * t, 0.02 * (2.0 * TAU * t).sin(), 0.0);
        let all = walks(&mut flutter, 4.0, steps);
        let last = all.last().unwrap();
        assert!((last.air - vec3(-1.5, 0.0, 3.0)).length() < 0.35, "{}", last.air);
        let most = all[30..].iter().map(|it| it.lags[0].y.abs()).fold(0.0, f32::max);
        assert!((0.003..0.028).contains(&most), "his shirt goes up and down by {most} m");
        assert!(all[30..].iter().all(|it| it.lags[0].x.abs() < 0.004), "it does not trail behind at an even pace");
        // Then he stands still, and so do his clothes soon.
        let after = walks(&mut flutter, 3.0, |_| steps(4.0 - 1.0 / 30.0));
        assert!(after.last().unwrap().lags.iter().all(|it| it.length() < 1e-3));
        assert!(after.iter().flat_map(|it| it.lags).all(|it| it.length() <= FURTHEST + 1e-6));
    }

    #[test]
    fn a_jump_to_another_place_is_no_storm() {
        let mut flutter = Flutter::new(Some(&rig()));
        let all = walks(&mut flutter, 1.0, |t| if t < 0.5 { Vec3::ZERO } else { vec3(900.0, 3.0, -40.0) });
        assert!(all.iter().all(|it| it.air.length() < 1e-3 && it.lags[0].length() < 1e-6), "{all:?}");
    }
}
