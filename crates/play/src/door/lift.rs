//! A scooter that lies on the road. The player goes to the side to which it has fallen, bends
//! down to it, takes it by the handle and behind the seat, and heaves it back onto its wheels
//! with a few steps towards it. Then he gets on.

use std::f32::consts::PI;

use glam::{Mat4, Quat, Vec3, vec3};
use rapier3d::prelude::{Cuboid, QueryFilter};

use super::{Boarding, Pause, ease};
use crate::Play;
use crate::car::Car;
use crate::math::{heading_of, pose, to_physics, turn_between};

/// It lies as long as its up points no higher than this.
const LIES: f32 = 0.75;
/// How far from the line on which it will stand he bends down to it, in metres, and how far
/// beside what lies there: the flatter it lies, the further out its handlebar is.
const AWAY: f32 = 1.14;
const BESIDE: f32 = 0.40;
/// He has hold of it after so many seconds, and has put it on its wheels after so many.
const HEAVES: [f32; 2] = [0.62, 1.66];

#[derive(Clone, Copy, Debug)]
pub(crate) struct Lift {
    /// Where the scooter lies, and where it will stand.
    lay: (Vec3, Quat),
    stands: (Vec3, Quat),
    /// Where he bends down to it, in the frame in which it will stand.
    from: Vec3,
}

/// How far he has got with picking up a scooter.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Heave {
    /// Seconds since he has begun.
    pub time: f32,
    /// Where it will stand. All places are counted from there.
    pub frame: Mat4,
    /// Where he bends down to it, and where he stands beside it in the end, on this side: 1 for
    /// its left one.
    pub from: Vec3,
    pub outside: Vec3,
    pub side: f32,
}

impl Lift {
    /// How long all of it takes, in seconds.
    pub const LASTS: f32 = 2.0;

    pub fn stands(&self) -> (Vec3, Quat) {
        self.stands
    }

    /// How the scooter is after so many seconds, whose wheels stand `ride` below its middle. It
    /// turns around them.
    fn pose(&self, time: f32, ride: f32) -> (Vec3, Quat) {
        let up = ease(HEAVES[0], HEAVES[1], time);
        let wheels = |(place, turn): (Vec3, Quat)| place - turn * Vec3::Y * ride;
        let turn = self.lay.1.slerp(self.stands.1, up).normalize();
        // At first its side still lies on the road.
        let line = wheels(self.lay).lerp(wheels(self.stands), ease(0.0, 0.6, up));
        (line + turn * Vec3::Y * ride, turn)
    }
}

impl Boarding {
    /// Where he goes before anything else begins, in the frame of what he gets into.
    pub(super) fn stop(&self) -> Vec3 {
        if let Some(Pause::Lifts(it)) = &self.pause { it.from } else { self.outside }
    }

    /// He is there, and it goes on from how the scooter lies now.
    pub(super) fn stops_at(&mut self, own: Vec3, car: &Car) {
        match &mut self.pause {
            Some(Pause::Lifts(it)) => (it.from, it.lay) = (own, car.now),
            _ => self.outside = own,
        }
    }

    /// How far he has got with picking up a scooter, if he does that right now.
    pub fn heaves(&self, share: f32) -> Option<Heave> {
        let Some(Pause::Lifts(it)) = &self.pause else { return None };
        let time = self.paused(share).filter(|it| *it < Lift::LASTS)?;
        let frame = Mat4::from_rotation_translation(it.stands.1, it.stands.0);
        Some(Heave { time: time.max(0.0), frame, from: it.from, outside: self.outside, side: self.side })
    }

    /// Whether a scooter that somebody gets onto stands upright: he has it in his hands halfway
    /// through, and whoever he takes it from had it before that.
    pub fn is_upright(&self) -> bool {
        self.phase(1.0) > 0.4 || matches!(&self.pause, Some(Pause::Robs(it)) if it.rides())
    }

    /// Whether he has one hand on the scooter that he gets on, because he has just picked it up,
    /// or pushed somebody off it.
    pub fn holds_it(&self) -> bool {
        matches!(&self.pause, Some(Pause::Lifts(_))) || matches!(&self.pause, Some(Pause::Robs(it)) if it.rides())
    }
}

impl Heave {
    /// How much of the way from where he bent down to where he gets on he has gone.
    pub fn walks(&self) -> f32 {
        ease(0.80, 1.66, self.time)
    }

    /// Which way he looks, in radians to the left of where the scooter points: to it at first,
    /// and a little ahead before he gets on.
    pub fn facing(&self) -> f32 {
        -self.side * (1.45 - 0.90 * ease(1.15, 1.80, self.time))
    }
}

impl Play {
    /// How a scooter can be put back on its wheels, and the side to which it has fallen, if it
    /// lies on the road.
    pub(super) fn picks_up(&self, car: &Car) -> Option<(Lift, f32)> {
        let (place, turn) = car.now;
        if (turn * Vec3::Y).y > LIES {
            return None;
        }
        let side = if (turn * Vec3::X).y < 0.0 { 1.0 } else { -1.0 };
        let level = Quat::from_rotation_y(PI - car.heading());
        let (ahead, ride) = (level * Vec3::Z, car.kind.ride());
        let line = place - turn * Vec3::Y * ride;
        let high = line.with_y(place.y.max(line.y) + 0.5);
        let shape = Cuboid::new(to_physics(car.kind.body * vec3(0.9, 0.8, 0.95)));
        let filter = QueryFilter::default().exclude_rigid_body(car.body).exclude_sensors();
        let queries = self.around.world.query_pipeline_with_filter(filter);
        let there = |aside: f32| {
            let at = high + level * Vec3::X * side * aside;
            let ground = self.surface_below(at)?;
            // As the road slopes below its wheels.
            let [front, back] = [0.55, -0.55].map(|it| self.surface_below(at + ahead * it).map_or(ground.y, |it| it.y));
            let slope = ((front - back) / 1.1).atan().clamp(-0.35, 0.35);
            let turn = level * Quat::from_rotation_x(-slope);
            Some((ground + turn * Vec3::Y * (ride + 0.01), turn))
        };
        let free = |it: &(Vec3, Quat)| queries.intersect_shape(pose(it.0 + Vec3::Y * 0.12, it.1), &shape).next().is_none();
        // A little closer to him if there is a wall behind it.
        let stands = [0.0, 0.25, 0.5, -0.25].into_iter().filter_map(there).find(free).or_else(|| there(0.0))?;
        Some((Lift { lay: car.now, stands, from: Vec3::ZERO }, side))
    }

    /// Lets the way in begin with that, if there is room for him on this side.
    pub(super) fn bends_down(&self, car: &Car, mut lift: Lift, door: &mut Boarding) -> Option<()> {
        let (place, turn) = lift.stands;
        let flat = (1.0 - (car.now.1 * Vec3::Y).y.powi(2)).max(0.0).sqrt();
        let away = AWAY.max((car.kind.ride() + car.kind.body.y) * flat + BESIDE);
        let feet = self.free_spot(place + turn * vec3(door.side * away, 0.0, door.outside.z), car.body)?;
        lift.from = turn.inverse() * (feet - place);
        door.pause = Some(Pause::Lifts(lift));
        Some(())
    }

    /// He holds the scooter in his hands, and goes with it.
    pub(super) fn heave(&mut self, door: &mut Boarding, index: usize) {
        let Some(heave) = door.heaves(1.0) else { return };
        let Some(Pause::Lifts(lift)) = &door.pause else { return };
        let car = &mut self.cars[index];
        let now = lift.pose(heave.time, car.kind.ride());
        car.hold_at(&mut self.around, now);
        let (place, turn) = lift.stands;
        let person = &mut self.person;
        person.before = (person.feet, person.facing);
        // He has stopped somewhere close to where he bends down.
        let share = ease(0.0, 0.4, heave.time);
        let feet = place + turn * heave.from.lerp(heave.outside, heave.walks());
        person.feet = person.feet.lerp(feet, share);
        let looks = turn * Quat::from_rotation_y(heave.facing()) * Vec3::Z;
        person.facing += turn_between(person.facing, heading_of(looks.with_y(0.0))) * share;
        person.velocity = Vec3::ZERO;
    }
}

#[cfg(test)]
mod tests {
    use studio_assets::cars::Class;
    use studio_assets::people::Joint;

    use super::super::tests::beside;
    use super::*;
    use crate::car::tests::{Faults, all};
    use crate::{Controls, STEP};

    #[test]
    fn a_scooter_on_its_side_is_picked_up_by_hand() {
        let Some(make) = all(&[Class::Scooter]).into_iter().next() else { return };
        let mut faults = Faults::default();
        // It has fallen to its left or to its right, and he comes from there or from behind it.
        for (fell, comes) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
            let case = format!("fallen to its {}, from {}", if fell > 0.0 { "left" } else { "right" }, if comes > 0.0 { "there" } else { "behind" });
            let mut play = beside(make.clone());
            if play.body.is_none() {
                return;
            }
            play.driving = None;
            let (place, turn) = play.cars[0].now;
            let level = place.y - make.kind.ride();
            play.person.put((place + turn * Vec3::X * fell * comes * 2.1).with_y(level + 0.05), 0.4);
            play.cars[0].ridden = false;
            let tips = (place, turn * Quat::from_rotation_z(-0.3 * fell));
            play.cars[0].hold_at(&mut play.around, tips);
            faults.unless(play.cars[0].topple() == fell, || format!("{case}: it falls to the other side"));
            (0..150).for_each(|_| play.update(STEP, &Controls::default()));
            let up = |play: &Play| (play.cars[0].now.1 * Vec3::Y).y;
            faults.unless(up(&play) < 0.5, || format!("{case}: it does not lie, its up is {:.2}", up(&play)));
            let line = |play: &Play| play.cars[0].now.0 - play.cars[0].now.1 * Vec3::Y * make.kind.ride();
            let lay = line(&play);

            let mut last: Option<(Vec<Joint>, (Vec3, Quat))> = None;
            let (mut leaps, mut scooter, mut low, mut held) = ((0.0_f32, 0, 0.0), 0.0_f32, (f32::MAX, 0, 0.0), (0.0_f32, 0.0));
            let (mut lifted, mut rode, mut elbow) = (None, None, (0.0_f32, 0.0));
            for step in 0..900 {
                play.update(STEP, &Controls { enter: step == 0, ..Controls::default() });
                let time = step as f32 * STEP;
                let shown = play.shown();
                let own = &shown.people[0];
                let joints = play.body.as_ref().unwrap().joints_of(&(own.now, own.bones.clone()));
                let deep = play.body.as_ref().unwrap().elbow_inside(&joints);
                elbow = if deep > elbow.0 { (deep, time) } else { elbow };
                let drawn = play.cars[0].drawn(play.behind / STEP);
                if let Some((before, scooter_before)) = &last {
                    for (bone, (a, b)) in before.iter().zip(&joints).enumerate() {
                        if a.place.distance(b.place) > leaps.0 {
                            leaps = (a.place.distance(b.place), bone, time);
                        }
                    }
                    let tip = |it: &(Vec3, Quat)| it.0 + it.1 * Vec3::Y * 0.6;
                    scooter = scooter.max(tip(scooter_before).distance(tip(&drawn)));
                }
                if let Some(heave) = play.boarding.as_ref().and_then(|it| it.heaves(1.0)) {
                    let ground = |at: Vec3| play.around.land.ground(glam::vec2(at.x, at.z));
                    for (bone, it) in joints.iter().enumerate() {
                        let high = it.place.y - ground(it.place);
                        if high < low.0 {
                            low = (high, bone, heave.time);
                        }
                    }
                    if (0.7..1.5).contains(&heave.time) {
                        let body = play.body.as_ref().unwrap();
                        let hand = body.bone(if heave.side > 0.0 { "LeftHand" } else { "RightHand" }).unwrap();
                        let into = Mat4::from_rotation_translation(drawn.1, drawn.0).inverse();
                        let at = into.transform_point3(joints[hand].place);
                        // Where the wrist is of whoever holds its handle.
                        let wide = play.cars[0].damage.parts.iter().map(|it| it.high.x).fold(0.0, f32::max);
                        let grip = vec3(heave.side * (wide - 0.115), make.kind.fork.y + 0.075, make.kind.fork.z - 0.125);
                        if at.distance(grip) > held.0 {
                            held = (at.distance(grip), heave.time);
                        }
                        if (0.99..1.007).contains(&heave.time) {
                            println!("{case}: hand at {at:.2} of the scooter, handle at {grip:.2}");
                        }
                    }
                    lifted.get_or_insert(time);
                }
                if play.driving.is_some() {
                    rode = Some(time);
                    break;
                }
                last = Some((joints, drawn));
            }
            let moved = (line(&play) - lay).with_y(0.0).length();
            let bone = |index: usize| play.body.as_ref().unwrap().name_of(index);
            println!(
                "{case}: begins after {:.1?} s, rides after {:.1?} s; leaps {:.3} m (bone {} at {:.2} s), scooter {scooter:.3} m, lowest bone {:.3} m (bone {} at {:.2} s), hand off {:.3} m at {:.2} s, its wheels moved by {moved:.2} m",
                lifted, rode, leaps.0, bone(leaps.1), leaps.2, low.0, bone(low.1), low.2, held.0, held.1
            );
            faults.unless(rode.is_some(), || format!("{case}: he does not ride it after 15 s"));
            faults.unless(up(&play) > 0.95, || format!("{case}: it does not stand, its up is {:.2}", up(&play)));
            faults.unless(leaps.0 < 0.16, || format!("{case}: {} leaps by {:.2} m after {:.2} s", bone(leaps.1), leaps.0, leaps.2));
            faults.unless(scooter < 0.05, || format!("{case}: the scooter leaps by {scooter:.2} m"));
            faults.unless(low.0 > -0.03, || format!("{case}: {} is {:.2} m below the road", bone(low.1), -low.0));
            println!("{case}: an elbow {:.2} m inside his chest at {:.2} s", elbow.0, elbow.1);
            faults.unless(elbow.0 < 0.03, || format!("{case}: an elbow is {:.2} m inside his chest at {:.2} s", elbow.0, elbow.1));
            faults.unless(held.0 < 0.10, || format!("{case}: his hand is {:.3} m off the handle after {:.2} s", held.0, held.1));
            faults.unless(moved < 0.6, || format!("{case}: its wheels are {moved:.2} m from where they were"));
        }
    }
}
