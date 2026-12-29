//! Out of something that goes fast. Nobody waits there until it stands: the player throws the door
//! open and himself out of it, or off the saddle, and the physics has him from then on. What he was
//! in rolls on without him, and the wind shuts its door.

use glam::{Vec3, vec3};
use studio_assets::cars::Class;

use super::{Boarding, ease};
use crate::car::Car;
use crate::crash::Motion;
use crate::{Play, STEP};

/// Slower than this, in metres a second, it stops for him and he gets out as always.
const FAST: f32 = 4.0;
/// So many seconds after the key he is out of a car, and off a scooter, and so far he has got with
/// getting out by then. A door that nobody holds is shut again after so many seconds more.
const GATHERS: [f32; 2] = [0.36, 0.18];
const OUT: f32 = 0.5;
const SHUTS: f32 = 0.85;
/// How fast he pushes himself away from it, to its side, up and back, in metres a second, and how
/// that turns him over: onto his face, and away from it, in radians a second.
const PUSHES: Vec3 = vec3(2.7, 1.5, -0.8);
const ROLLS: [f32; 2] = [0.8, 2.2];
/// Something firm that close beside it, in metres, and he takes the other side.
const ROOM: f32 = 1.1;
/// For so many seconds at most nobody holds what he has jumped out of.
const LOOSE: f32 = 14.0;

impl Boarding {
    /// How far he has got with getting out, from 1 to 0, so many seconds after the key.
    pub(super) fn leaps_at(&self, time: f32) -> f32 {
        if time < self.seconds { 1.0 - (1.0 - OUT) * time / self.seconds } else { OUT * (1.0 - (time - self.seconds) / SHUTS).max(0.0) }
    }

    /// How far its door is open then: he throws it open, and the wind shuts it.
    pub(super) fn flung(phase: f32) -> f32 {
        if phase > OUT {
            return ease(0.0, 0.75, (1.0 - phase) / (1.0 - OUT));
        }
        1.0 - ((1.0 - phase / OUT - 0.3) / 0.7).max(0.0).powi(2)
    }

    /// He is out of it, and only its door still moves.
    pub(crate) fn is_empty(&self) -> bool {
        self.leaps && self.elapsed.is_some_and(|it| it > self.seconds)
    }

    pub(super) fn is_shut(&self) -> bool {
        self.elapsed.is_some_and(|it| it > self.seconds + SHUTS)
    }
}

impl Play {
    /// Whether he would have to wait too long for it to stop.
    pub(super) fn is_fast(&self, car: &Car) -> bool {
        car.kind.class == Class::Aircraft && car.is_airborne() || car.kind.class != Class::Boat && Motion::of(&self.around, car.body).velocity.length() > FAST
    }

    /// He throws himself out of the car or off the scooter with that index.
    pub(super) fn leap_out(&mut self, index: usize) {
        let car = &self.cars[index];
        let (kind, (place, turn)) = (car.kind, car.now);
        let scooter = kind.class == Class::Scooter;
        let walled = |side: f32| self.wall_ahead(place, turn * Vec3::X * side, kind.body.x + ROOM).is_some();
        let own = if scooter { 1.0 } else { -1.0 };
        let side = if walled(own) && !walled(-own) { -own } else { own };
        let front = if scooter { None } else { Self::front_door(car, side) };
        let (wide, along) = match front {
            _ if scooter => (0.30, kind.seat[0].z + 0.18),
            Some((_, panel)) => (0.48, panel.low.z - 0.12),
            None => (0.48, 0.0),
        };
        let outside = vec3(side * (kind.body.x + wide), -kind.ride(), along);
        let mut door = Boarding::new(car, false, front.map(|it| it.0), outside);
        (door.leaps, door.seconds, door.elapsed) = (true, GATHERS[usize::from(scooter)], Some(0.0));
        self.boarding = Some(door);
    }

    /// He has got ready for it, and jumps.
    pub(super) fn jump_out(&mut self, mut door: Boarding, index: usize) {
        let car = &mut self.cars[index];
        let turn = car.now.1;
        let went = Motion::of(&self.around, car.body).at(car.now.0 + turn * door.outside);
        car.rolls = LOOSE;
        if car.kind.class == Class::Scooter {
            car.topple_to(door.side < 0.0);
        }
        let flies = turn * (PUSHES * vec3(door.side, 1.0, 1.0));
        let spin = turn * vec3(ROLLS[0], 0.0, -door.side * ROLLS[1]);
        let (feet, heading) = (door.world(car), car.heading());
        self.boarding = Some(door.clone());
        self.hurl(Some(index), (went + flies, spin));
        if self.driving.is_some() {
            // Without a body that can fall he just stands there.
            self.person.put(feet, heading);
            (self.driving, self.boarding) = (None, None);
        }
        door.elapsed = Some(door.seconds + STEP);
        self.exits.push(door);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::{Quat, Vec3, vec3};
    use studio_core::{HeightField, Network, Swell};
    use studio_town::Settled;

    use super::*;
    use crate::car::tests::{Faults, all};
    use crate::math::to_physics;
    use crate::{Controls, Land, Make, Start};

    /// Somebody of the library who goes north that fast, in kilometres an hour, on a wide plain.
    fn goes(make: Make, speed: f32) -> Option<Play> {
        let people = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")).ok()?;
        let land = Land {
            heights: Arc::new(HeightField::level(1024.0, 513)),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: None,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let mut play = Play::new(land, Start::Riding { eye: vec3(60.0, 1.7, 300.0), forward: Vec3::NEG_Z });
        play.bring(vec![make]);
        assert!(play.embody(0, people.into_iter().next()?.rig));
        for _ in 0..5000 {
            play.update(STEP, &Controls::default());
            if !play.status().loading {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        (0..60).for_each(|_| play.update(STEP, &Controls::default()));
        let body = play.cars[0].body;
        play.around.world.bodies[body].set_linvel(to_physics(Vec3::NEG_Z * speed / 3.6), true);
        play.forget_speed();
        (0..20).for_each(|_| play.update(STEP, &Controls { go: glam::vec2(0.0, 1.0), ..Controls::default() }));
        Some(play)
    }

    #[test]
    fn he_jumps_out_of_whatever_goes_fast() {
        let makes = all(&[Class::Car, Class::Scooter]);
        let some = |name: &str| makes.iter().find(|it| it.kind.name.ends_with(name)).cloned();
        let faults = std::sync::Mutex::new(Faults::default());
        std::thread::scope(|scope| {
            for make in ["Lebah", "Kotori", "Jalak", "Semut"].into_iter().filter_map(some) {
                for speed in [20.0, 60.0, 120.0] {
                    let (make, faults) = (make.clone(), &faults);
                    scope.spawn(move || jumps(make, speed, faults));
                }
            }
        });
    }

    fn jumps(make: Make, speed: f32, faults: &std::sync::Mutex<Faults>) {
        let name = make.kind.name;
        let Some(mut play) = goes(make, speed) else { return };
        let unless = |good: bool, what: String| faults.lock().unwrap().unless(good, || format!("{name} at {speed} km/h: {what}"));
        let went = play.cars[0].speed;
        let (mut out, mut up, mut leap, mut camera, mut open) = (None, None, 0.0_f32, 0.0_f32, 0.0_f32);
        let mut last: Option<Vec3> = None;
        let mut eye = play.view().eye;
        let from = play.cars[0].now.0;
        for step in 0..900 {
            play.update(STEP, &Controls { enter: step == 0, ..Controls::default() });
            let time = (step + 1) as f32 * STEP;
            let shown = play.shown();
            assert_eq!(shown.people.len(), 1, "{name} at {time:.2} s");
            assert!(shown.people[0].bones.iter().flatten().all(|it| it.is_finite()));
            let [real, dual] = shown.people[0].bones[0];
            let shift = 2.0 * (real.w * dual.truncate() - dual.w * real.truncate() + real.truncate().cross(dual.truncate()));
            let at = shown.people[0].now.transform_point3(Quat::from_vec4(real) * Vec3::Y * 0.94 + shift);
            let fast = went.max(5.0) * STEP;
            leap = leap.max(last.map_or(0.0, |it| it.distance(at)) - fast);
            camera = camera.max(play.view().eye.distance(eye) - fast);
            (last, eye) = (Some(at), play.view().eye);
            let doors = play.cars[0].parts();
            let mut parts = doors.clone();
            play.open_doors(&play.cars[0], &mut parts, 1.0);
            for (a, b) in doors.iter().zip(&parts) {
                if let (Some(a), Some(b)) = (a, b) {
                    open = open.max((a.moved.inverse() * b.moved).to_scale_rotation_translation().1.to_scaled_axis().length());
                }
            }
            if play.is_down() {
                out = out.or(Some(time));
            } else if out.is_some() && up.is_none() {
                up = Some(time);
            }
            if up.is_some_and(|it| time > it + 0.6) {
                break;
            }
        }
        let (out, up) = (out.unwrap_or(f32::NAN), up.unwrap_or(f32::NAN));
        // It rolls on for a while, and then stands.
        let rolled = play.cars[0].now.0.distance(from);
        let stops = (0..3600).find(|_| {
            play.update(STEP, &Controls::default());
            play.cars[0].speed.abs() < 0.1
        });
        let stops = stops.map_or(f32::INFINITY, |it| it as f32 * STEP);
        let car = &play.cars[0];
        println!(
            "{name} at {speed} km/h: out after {out:.2} s, up after {up:.2} s and {:.1} m, it had rolled {rolled:.1} m by then and stands {stops:.1} s later after {:.1} m, door {open:.2}, leaps {leap:.3} m, camera {camera:.3} m, up {:.2}",
            play.feet().distance(from), car.now.0.distance(from), (car.now.1 * Vec3::Y).y
        );
        unless(out < 0.45, format!("he is out after {out} s"));
        // No two falls are the same.
        unless(up < 9.0, format!("he stands after {up} s"));
        unless(leap < 0.12, format!("he leaps by {leap} m in a frame"));
        unless(camera < 0.2, format!("the camera leaps by {camera} m"));
        unless(rolled > 0.6 * went, format!("it stops after {rolled} m"));
        unless(stops < 45.0, format!("it still rolls {stops} s later"));
        unless(play.driving.is_none() && play.boarding.is_none(), "he is still in it".into());
    }
}
