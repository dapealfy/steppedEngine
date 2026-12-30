//! A level place with nobody but a few people and a car that comes at them, to look at how
//! they get out of its way or fall. `crates/app/examples/crowd.rs --hit` draws it.

use std::sync::{Arc, OnceLock};

use glam::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use studio_assets::cars::CarPose;
use studio_assets::crowd::{Look, Passers};
use studio_core::{HeightField, Network, Swell};
use studio_town::Settled;

use super::{Down, Luck, Nerve, Passerby, Plan, Sight, Spot, Streets};
use crate::STEP;
use crate::car::{Car, Going, Pedals};
use crate::crowd::{Place, Player, Strides, seat_of};
use crate::damage::Damage;
use crate::kinds::Make;
use crate::land::{Land, Surroundings};
use crate::math::way_of;
use crate::rolling::Rolling;

pub struct Stage {
    around: Surroundings,
    streets: Streets,
    cars: Vec<Car>,
    /// The number before that of the first car, which decides who drives it.
    first: u32,
    pub pedals: Pedals,
    pub time: f32,
}

/// How the player moves, as far as the library has him: everybody in the game has learned that.
fn learned() -> Option<Arc<Strides>> {
    static STRIDES: OnceLock<Option<Arc<Strides>>> = OnceLock::new();
    let read = || {
        let people = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")).ok()?;
        Strides::of(&people.first()?.rig).map(Arc::new)
    };
    STRIDES.get_or_init(read).clone()
}

impl Stage {
    /// Level ground at sea level.
    pub fn new(looks: Vec<Look>, seed: u64) -> Self {
        let land = Land {
            heights: Arc::new(HeightField::level(1024.0, 513)),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: None,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let mut around = Surroundings::new(Arc::new(land));
        for corner in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            around.ground_now(Vec3::new(corner.0, 0.0, corner.1));
        }
        around.world.step();
        let mut streets = Streets::new(looks, seed);
        learned().into_iter().for_each(|it| streets.learn(it));
        Self { around, streets, cars: Vec::new(), first: 10 * seed as u32, pedals: Pedals::default(), time: 0.0 }
    }

    /// Somebody who walks straight on at a speed. `wary` is how many seconds before it
    /// hits them they jump aside, or freeze if it is below zero. Without a number they
    /// take it as they like.
    pub fn add(&mut self, look: usize, place: Vec2, heading: f32, speed: f32, wary: f32) {
        let (street, beach) = (std::mem::replace(&mut self.streets.street, vec![look]), std::mem::take(&mut self.streets.beach));
        let plan = Plan::Stand { facing: heading, left: f32::MAX };
        self.streets.add(&self.around, Spot { place, level: 0.0, heading, plan }, false);
        (self.streets.street, self.streets.beach) = (street, beach);
        let way = way_of(heading);
        if let Some(it) = self.streets.people.last_mut() {
            it.wish = vec2(way.x, way.z) * speed;
            it.steering.speed = speed;
            it.nerve = match wary {
                it if it.is_nan() => None,
                0.0 => Some((Nerve::Dreams, 9.0)),
                it if it < 0.0 => Some((Nerve::Freezes(-it), 9.0)),
                it => Some((Nerve::Steps(it, 3.6), 9.0)),
            };
            if speed > 0.0 {
                it.plan = Plan::Beach { right: true, high: 1.0 };
            }
        }
    }

    /// A car from there that passes over another place at a speed, without anybody who
    /// steers it.
    pub fn send(&mut self, make: &Make, from: Vec2, over: Vec2, speed: f32) {
        let way = (over - from).normalize_or(Vec2::Y);
        let turn = Quat::from_rotation_arc(Vec3::Z, vec3(way.x, 0.0, way.y));
        let going = Going {
            place: vec3(from.x, make.kind.ride(), from.y),
            turn,
            velocity: turn * Vec3::Z * speed,
            spin: Vec3::ZERO,
            rolled: 0.0,
            steered: 0.0, leans: 0.0,
        };
        let mut car = Car::going(&mut self.around, make, going, make.kind.paints[0], Damage::none(make.kind, make.parts.clone()));
        car.key = self.first + self.cars.len() as u32 + 1;
        self.cars.push(car);
    }

    /// One step of the physics, as [`crate::Play`] does it, and a picture after it.
    pub fn step(&mut self) {
        for car in &mut self.cars {
            car.drive(&mut self.around, self.pedals, STEP);
        }
        let rolling = |around: &Surroundings, cars: &[Car]| -> Vec<Rolling> { cars.iter().map(|it| it.rolling(around)).collect() };
        let cars = rolling(&self.around, &self.cars);
        self.streets.knock(&mut self.around, &cars, None);
        self.streets.roll_over(&mut self.around, &mut self.cars, None);
        self.around.world.step();
        self.cars.iter_mut().for_each(|it| it.settle(&self.around));
        self.streets.feel(&mut self.around);
        self.time += STEP;
        let cars = rolling(&self.around, &self.cars);
        let player = Player { feet: Vec3::splat(400.0), velocity: Vec2::ZERO, on_foot: false, car: None, door: None, parked: false };
        let sight = Sight { around: &self.around, land: &self.around.land, others: &[], cars: &cars, player: &player, time: self.time };
        for it in &mut self.streets.people {
            if it.down.is_some() {
                it.lie(&sight, 1.0, STEP);
                it.plan = Plan::Stand { facing: it.steering.heading, left: f32::MAX };
            } else {
                let way = way_of(it.steering.heading);
                it.thinks -= STEP;
                if it.thinks <= 0.0 {
                    it.thinks = super::THINKS;
                    it.mind_cars(&sight, vec2(way.x, way.z), super::THINKS);
                }
                it.act(&sight, STEP);
            }
        }
    }

    pub fn passers(&self, eye: Vec3) -> Passers {
        self.streets.show(eye)
    }

    /// Seats somebody in every car.
    pub fn sit(&mut self, eye: Vec3, seconds: f32) {
        let seat = |car: &Car| {
            let (place, turn) = car.shown(1.0);
            seat_of(car.key, car.kind, &car.damage, Mat4::from_rotation_translation(turn, place), car.wheels()[0].2)
        };
        let seats: Vec<Place> = self.cars.iter().filter_map(seat).map(Place::Wheel).collect();
        self.streets.sit(&seats, &[], eye, seconds);
    }

    pub fn cars(&self) -> Vec<CarPose> {
        let pose = |car: &Car| {
            let (place, turn) = car.shown(1.0);
            let now = Mat4::from_rotation_translation(turn, place);
            CarPose {
                key: car.key,
                model: car.model,
                paint: car.paint,
                now,
                before: now,
                parts: car.parts(),
                dents: car.damage.dents.clone(),
                lamps: [1.0, 0.0, 0.0, 0.0],
                shades: 1.0,
                clear: 0.0,
                burnt: Vec2::ZERO,
                siren: 0.0,
            }
        };
        self.cars.iter().map(pose).collect()
    }

    /// How a car stands in the world.
    pub fn car(&self, index: usize) -> Mat4 {
        let (place, turn) = self.cars[index].shown(1.0);
        Mat4::from_rotation_translation(turn, place)
    }

    /// Where the hips of somebody are.
    pub fn place(&self, index: usize) -> Vec3 {
        let it = &self.streets.people[index];
        let hips = it.figure.joints().first().map_or(1.0, |it| it.place.y);
        vec3(it.steering.place.x, hips, it.steering.place.y)
    }

    /// What everybody is up to: where they are, how fast, and how far any two of their
    /// limbs have come apart that hang together.
    pub fn tell(&self) -> String {
        let one = |it: &Passerby| {
            let how = match &it.down {
                None => "stands".to_owned(),
                Some(Down::Falls(ragdoll)) => {
                    let (torn, (strays, worst)) = (ragdoll.torn(&it.figure.bones), ragdoll.strays(&it.figure.bones));
                    format!("falls at {:.1} m/s, torn by {:.0} mm, {:.0} mm from where it is drawn with {worst}", ragdoll.speed(), 1000.0 * torn, 1000.0 * strays)
                }
                Some(Down::Lies { left, .. }) => format!("lies for {left:.1} s"),
                Some(Down::Rises { .. }) => "gets up".to_owned(),
            };
            let hips = it.figure.joints().first().map_or(0.0, |it| it.place.y);
            format!("{how} at {:.1}, {:.1}, hips {hips:.2} m up", it.steering.place.x, it.steering.place.y)
        };
        let car = self.cars.first().map_or(String::new(), |it| format!("; car {:.1} m/s at {:.1}", it.speed, it.now.0));
        self.streets.people.iter().map(one).collect::<Vec<_>>().join("; ") + &car
    }

    /// How many people have been hit so far.
    pub fn hit(&self) -> usize {
        self.streets.people.iter().filter(|it| it.hurt > 0.0).count()
    }

    /// The same luck again for whoever is hit next, so that a picture can be repeated.
    pub fn settle_luck(&mut self, seed: u64, stays: bool) {
        for (index, it) in self.streets.people.iter_mut().enumerate() {
            it.luck = Luck::new(seed + index as u64);
            if !stays {
                it.hurt = -1000.0;
            }
        }
    }
}

impl Streets {
    /// Somebody of the story stands there from now on, for pictures.
    pub(crate) fn poses(&mut self, around: &Surroundings, name: &str, place: Vec2, heading: f32) -> bool {
        let Some(index) = self.looks.iter().position(|it| it.cast.as_deref() == Some(name)) else { return false };
        let plan = Plan::Stand { facing: heading, left: f32::MAX };
        let clothes = self.looks[index].own;
        self.appear(around, Spot { place, level: around.land.ground(place), heading, plan }, (index, clothes), false);
        true
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::{FRAC_PI_2, PI};

    use rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder};

    use super::*;
    use crate::crowd::{Does, Incident, Prompt, Social, Word};
    use crate::follow::View;
    use crate::land::{firm, kind};
    use crate::math::{to_physics, turn_between};

    /// After so many steps whoever has seen something has called the police, and is done with it.
    const LATER: usize = 800;

    /// Those of the library, once it has been prepared.
    fn looks() -> Option<Vec<Look>> {
        let file = studio_assets::library_folder().join(studio_assets::crowd::FILE);
        studio_assets::crowd::wardrobe(&file).ok().map(|it| it.looks(1))
    }

    /// How many of a hundred people are hit by a car that is steered straight at them.
    fn hit(looks: &[Look], speed: f32, walk: f32, from: f32) -> usize {
        let mut count = 0;
        let make = Make::stand_in();
        for index in 0..100 {
            let mut stage = Stage::new(looks.to_vec(), 77 + index as u64);
            stage.add(index % looks.len(), Vec2::ZERO, 0.0, walk, f32::NAN);
            stage.settle_luck(1000 + 7 * index as u64, true);
            // Walking north, and the car comes from so many radians to the right of that.
            let there = vec2(0.0, -walk * 2.4);
            let way = -Vec2::from_angle(from - 0.5 * std::f32::consts::PI);
            stage.send(&make, there - way * (speed * 2.4 + 2.5), there, speed);
            while stage.time < 3.2 && stage.hit() == 0 {
                stage.pedals.throttle = if stage.cars[0].speed < speed { 0.7 } else { 0.0 };
                stage.step();
            }
            count += stage.hit();
        }
        count
    }

    /// Somebody who stands or walks north at the origin, and does not notice cars.
    fn alone(looks: &[Look], look: usize, walk: f32) -> Stage {
        let mut stage = Stage::new(looks.to_vec(), 5 + look as u64);
        stage.add(look % looks.len(), Vec2::ZERO, 0.0, walk, 0.0);
        stage
    }

    /// Somebody right in front of the player, who does not shy away from a quarrel nor wait for a
    /// third taunt, and the camera behind him.
    fn face_to_face() -> Option<(Stage, Player, View)> {
        let mut stage = Stage::new(looks()?, 13);
        stage.add(0, vec2(0.0, -0.95), PI, 0.0, 0.0);
        (stage.streets.people[0].mind.nature.nerve, stage.streets.people[0].mind.nature.temper) = (0.7, 0.7);
        let player = Player { feet: Vec3::ZERO, velocity: Vec2::ZERO, on_foot: true, car: None, door: None, parked: false };
        let view = View { eye: vec3(0.0, 1.7, 2.0), heading: 0.0, pitch: 0.0, fov: 0.95 };
        Some((stage, player, view))
    }

    /// So many steps of what the player does to whoever he looks at: `f` taunts them as it
    /// begins, `p` hits and `d` steps aside, `q` keeps his guard up, and anything else only
    /// looks.
    fn quarrel(stage: &mut Stage, player: &Player, view: &View, key: char, steps: usize) {
        for step in 0..steps {
            let begins = |it: char| step == 0 && key == it;
            let input = Social { focus: true, punch: begins('p'), block: key == 'q', dodge: begins('d'), ..Social::default() };
            let whom = stage.streets.looked_at(&stage.around, player.feet + Vec3::Y * 1.62, view, None);
            stage.time += STEP;
            whom.filter(|_| begins('f')).into_iter().for_each(|it| stage.streets.taunt(it));
            stage.streets.interact(&mut stage.around, player, view, Some((input, whom)), STEP);
            stage.streets.update(&stage.around, player, view, &[], (stage.time, 1.0), STEP);
        }
    }

    #[test]
    fn nobody_is_taunted_or_seen_through_a_wall() {
        let Some((mut stage, player, view)) = face_to_face() else { return };
        wall(&mut stage, [vec2(-4.0, -0.5), vec2(4.0, -0.5)]);
        quarrel(&mut stage, &player, &view, 'f', 2);
        assert!(!stage.streets.people[0].contact.is_cross());
        stage.streets.record(&stage.around, Incident::Fight, 0, player.feet, &player);
        assert!(!stage.streets.hud().called && stage.streets.reports().is_empty());
    }

    #[test]
    fn a_taunt_is_answered_the_next_one_with_a_shove_and_a_word_ends_it() {
        let Some((mut stage, player, view)) = face_to_face() else { return };
        let number = stage.streets.people[0].number;
        quarrel(&mut stage, &player, &view, 'f', 48);
        assert!(stage.streets.hud().fight.is_none() && stage.streets.people[0].contact.is_cross());
        assert_eq!(stage.streets.offers(number).map(|it| it.1), Some(Prompt::Defuse));
        quarrel(&mut stage, &player, &view, 'f', 32);
        assert!(stage.streets.hud().warning);
        assert!(stage.streets.chances(number).is_some_and(|it| it.0 && it.1.iter().any(|it| it.0 == Does::Guard)));
        quarrel(&mut stage, &player, &view, ' ', 20);
        assert!(stage.streets.encounter().push().y > 2.0);
        quarrel(&mut stage, &player, &view, ' ', 25);
        // He says that he is sorry.
        let (word, prompt) = stage.streets.offers(number).expect("they still hear him");
        assert_eq!((word, prompt), (Word::Sorry, Prompt::Defuse));
        stage.streets.hear(&stage.around.land, number, (word, false), player.feet, 0.6);
        quarrel(&mut stage, &player, &view, ' ', 3);
        assert!(stage.streets.hud().fight.is_none() && !stage.streets.people[0].contact.is_cross());
    }

    #[test]
    fn whoever_guards_gets_a_counter_and_whoever_does_nothing_goes_down() {
        let Some((mut stage, player, view)) = face_to_face() else { return };
        let number = stage.streets.people[0].number;
        quarrel(&mut stage, &player, &view, 'f', 48);
        quarrel(&mut stage, &player, &view, 'f', 24);
        quarrel(&mut stage, &player, &view, 'q', 32);
        assert!(stage.streets.chances(number).is_some_and(|it| it.1.iter().any(|it| it.0 == Does::Counter)));
        assert_eq!(stage.streets.encounter().push(), Vec2::ZERO);
        quarrel(&mut stage, &player, &view, 'p', 20);
        assert!(stage.streets.hud().fight.unwrap()[2] < 0.6);
        quarrel(&mut stage, &player, &view, ' ', 780);
        assert!(stage.streets.fall_back().is_some());
    }

    #[test]
    fn whoever_sees_a_blow_calls_it_in_and_films_it() {
        let Some((mut stage, player, view)) = face_to_face() else { return };
        stage.add(2, vec2(3.0, -1.0), -FRAC_PI_2, 0.0, 0.0);
        quarrel(&mut stage, &player, &view, 'p', 15);
        assert!(!stage.streets.hud().called && stage.streets.reports().is_empty());
        quarrel(&mut stage, &player, &view, ' ', 46);
        assert!(stage.streets.footage(&stage.around).is_some());
        assert!(stage.streets.footage(&stage.around).is_none());
        // They only take out their phone after a while.
        let mut waits = 61;
        while !stage.streets.hud().called && waits < 1000 {
            quarrel(&mut stage, &player, &view, ' ', 1);
            waits += 1;
        }
        assert!((4.9..10.1).contains(&(waits as f32 * STEP)), "after {waits} steps");
        assert!(stage.streets.people[1].contact.phone > 0.0 && stage.streets.reports().is_empty());
        quarrel(&mut stage, &player, &view, ' ', 180);
        let number = stage.streets.people[0].number;
        assert!(stage.streets.reports().iter().any(|it| it.whom == number && it.weighs >= 1.0 && !it.seen));
    }

    #[test]
    fn blows_that_nobody_sees_are_not_reported() {
        let Some((mut stage, player, view)) = face_to_face() else { return };
        for _ in 0..7 {
            quarrel(&mut stage, &player, &view, 'p', 28);
            if stage.streets.people[0].down.is_some() {
                break;
            }
        }
        assert!(stage.streets.people[0].down.is_some());
        assert!(!stage.streets.hud().called && stage.streets.reports().is_empty());
    }

    #[test]
    fn the_police_look_for_him_as_he_looked_when_it_happened() {
        let Some((mut stage, player, view)) = face_to_face() else { return };
        stage.add(1, vec2(3.0, -1.0), -FRAC_PI_2, 0.0, 0.0);
        stage.streets.describe(0, true, None, false, true);
        let looked = stage.streets.described();
        quarrel(&mut stage, &player, &view, 'p', 15);
        stage.streets.describe(1, false, None, true, false);
        quarrel(&mut stage, &player, &view, ' ', LATER);
        let reports = stage.streets.reports();
        assert_eq!(reports.first().map(|it| it.who), Some(looked));
        assert!(!looked.matches(stage.streets.described()));
        // Whoever calls it in has to get to the end of that call, but may go away before it.
        for (stopped, reports) in [(true, 0), (false, 1)] {
            let Some((mut stage, player, view)) = face_to_face() else { return };
            stage.add(1, vec2(3.0, -1.0), -FRAC_PI_2, 0.0, 0.0);
            quarrel(&mut stage, &player, &view, 'p', 15);
            if stopped {
                stage.streets.people[1].contact.attacks();
                quarrel(&mut stage, &player, &view, ' ', 1);
            }
            stage.streets.people.pop();
            quarrel(&mut stage, &player, &view, ' ', LATER);
            assert!(!stage.streets.hud().called);
            assert_eq!(stage.streets.reports().len(), reports);
        }
    }

    #[test]
    fn whoever_has_not_called_yet_tells_the_worst_of_it() {
        let Some((mut stage, player, view)) = face_to_face() else { return };
        stage.add(2, vec2(3.0, -1.0), -FRAC_PI_2, 0.0, 0.0);
        quarrel(&mut stage, &player, &view, 'p', 15);
        stage.streets.record(&stage.around, Incident::Shooting, 0, player.feet, &player);
        stage.streets.record(&stage.around, Incident::Fight, 0, player.feet, &player);
        quarrel(&mut stage, &player, &view, ' ', LATER);
        let reports = stage.streets.reports();
        assert_eq!(reports.iter().map(|it| it.weighs).collect::<Vec<_>>(), [3.0]);
    }

    #[test]
    fn nobody_looks_for_him_any_more_once_he_is_forgotten() {
        // While somebody is about to call the police, while they do, and once they have.
        for wait in [Some(1), None, Some(LATER)] {
            let Some((mut stage, player, view)) = face_to_face() else { return };
            stage.add(2, vec2(3.0, -1.0), -FRAC_PI_2, 0.0, 0.0);
            quarrel(&mut stage, &player, &view, 'p', 15);
            match wait {
                Some(steps) => quarrel(&mut stage, &player, &view, ' ', steps),
                None => (0..LATER).for_each(|_| {
                    if !stage.streets.hud().called {
                        quarrel(&mut stage, &player, &view, ' ', 1);
                    }
                }),
            }
            assert_eq!(stage.streets.hud().called, wait.is_none());
            stage.streets.forget_him();
            quarrel(&mut stage, &player, &view, ' ', LATER);
            assert!(!stage.streets.hud().called && stage.streets.reports().is_empty(), "after {wait:?} steps");
        }
    }

    #[test]
    fn in_the_rain_people_wait_under_a_roof() {
        let Some((mut stage, player, view)) = face_to_face() else { return };
        let roof = ColliderBuilder::cuboid(3.0, 0.1, 3.0).translation(to_physics(Vec3::Y * 3.0));
        stage.around.world.insert(RigidBodyBuilder::fixed(), roof.user_data(kind::HOUSES).collision_groups(firm()));
        stage.around.world.step();
        stage.streets.weather(8.0, 0.8);
        quarrel(&mut stage, &player, &view, ' ', 18);
        assert_eq!(stage.streets.people[0].routine.activity(), Some(crate::crowd::Doing::Fold));
        stage.streets.weather(8.0, 0.0);
        quarrel(&mut stage, &player, &view, ' ', 18);
        assert_eq!(stage.streets.people[0].routine.activity(), None);
    }

    /// A wall as thin as those of houses.
    fn wall(stage: &mut Stage, [a, b]: [Vec2; 2]) {
        let corner = |at: Vec2, up: f32| to_physics(vec3(at.x, up, at.y));
        let corners = vec![corner(a, -0.5), corner(b, -0.5), corner(b, 3.0), corner(a, 3.0)];
        let sheet = ColliderBuilder::trimesh(corners, vec![[0, 1, 2], [0, 2, 3]]).expect("two triangles");
        stage.around.world.insert(RigidBodyBuilder::fixed(), sheet.user_data(kind::HOUSES).collision_groups(firm()));
        stage.around.world.step();
    }

    /// Checks that whoever falls stays in one piece, above the ground and at a speed that
    /// can be. Whether they do fall. A joint may only give way for a moment, when a car
    /// squeezes them: `stretched` counts those.
    fn holds_together(stage: &Stage, stretched: &mut usize, what: &str) -> bool {
        let it = &stage.streets.people[0];
        let Some(Down::Falls(ragdoll)) = &it.down else { return false };
        let (torn, speed) = (ragdoll.torn(&it.figure.bones), ragdoll.speed());
        *stretched += usize::from(torn > 0.05);
        assert!(torn < 0.25 && *stretched < 8, "{what}: torn by {torn} m after {:.2} s, {stretched} times so far", stage.time);
        assert!(speed < 45.0, "{what}: {speed} m/s after {:.2} s", stage.time);
        for at in ragdoll.places() {
            assert!(at.is_finite() && at.y > -0.12, "{what}: a piece is at {at} after {:.2} s", stage.time);
        }
        true
    }

    #[test]
    fn whoever_is_hit_falls_and_gets_up_again() {
        let Some(looks) = looks() else { return };
        let make = Make::stand_in();
        for (look, from) in [(0, 0.0_f32), (5, FRAC_PI_2), (9, PI), (14, -FRAC_PI_2), (20, 0.8)] {
            let mut stage = alone(&looks, look, 0.0);
            let way = Vec2::from_angle(from);
            stage.send(&make, way * -9.0, Vec2::ZERO, 9.0);
            let (mut fell, mut lay, mut rose, mut stretched) = (false, false, false, 0);
            while stage.time < 16.0 && !(rose && stage.streets.people[0].down.is_none()) {
                stage.step();
                fell |= holds_together(&stage, &mut stretched, &format!("{look} from {from}"));
                lay |= matches!(stage.streets.people[0].down, Some(Down::Lies { .. }));
                rose |= matches!(stage.streets.people[0].down, Some(Down::Rises { .. }));
            }
            assert!(fell && lay && rose, "{look} from {from}: fell {fell}, lay {lay}, rose {rose}; {}", stage.tell());
            assert!(stage.streets.people[0].down.is_none(), "{look} from {from}: {}", stage.tell());
        }
    }

    #[test]
    fn friends_look_round_at_whoever_stands_there() {
        let Some(looks) = looks() else { return };
        // One faces north and one south, and the player stands right behind the second one.
        let mut stage = Stage::new(looks.clone(), 3);
        stage.add(0, vec2(0.0, 0.5), 0.0, 0.0, 0.0);
        stage.add(3, vec2(0.0, -0.5), PI, 0.0, 0.0);
        let (one, two) = (stage.streets.people[0].number, stage.streets.people[1].number);
        for (it, friend) in stage.streets.people.iter_mut().zip([two, one]) {
            (it.friends, it.circle) = (vec![friend], Some(Vec2::ZERO));
        }
        let view = View { eye: vec3(0.0, 2.0, -6.0), heading: PI, pitch: 0.0, fov: 0.9 };
        let mut player = Player { feet: vec3(0.1, 0.0, -1.2), velocity: Vec2::ZERO, on_foot: true, car: None, door: None, parked: false };
        // How far the second one has turned away from the first one.
        let mut turned = |player: &Player, seconds: f32| {
            let steps = (seconds / STEP) as usize;
            let mut most = 0.0_f32;
            for _ in 0..steps {
                stage.time += STEP;
                stage.streets.update(&stage.around, player, &view, &[], (stage.time, 1.0), STEP);
                most = most.max(turn_between(PI, stage.streets.people[1].steering.heading).abs());
            }
            (most, turn_between(PI, stage.streets.people[1].steering.heading).abs())
        };
        let (most, _) = turned(&player, 9.0);
        assert!(most > 2.4, "they only turned by {most:.2}");
        player.feet = vec3(0.0, 0.0, -30.0);
        let (_, left) = turned(&player, 7.0);
        assert!(left < 0.3, "they did not turn back to their friend, but stand {left:.2} away from there");
    }

    #[test]
    fn a_car_feels_whoever_lies_on_the_road() {
        let Some(looks) = looks() else { return };
        let make = Make::stand_in();
        for look in [0, 7, 15] {
            let mut stage = alone(&looks, look, 0.0);
            stage.send(&make, vec2(-9.0, 0.0), Vec2::ZERO, 9.0);
            while stage.time < 12.0 && !matches!(stage.streets.people[0].down, Some(Down::Lies { .. })) {
                stage.step();
            }
            let there = stage.place(0);
            let there = vec2(there.x, there.z + 0.6);
            stage.send(&make, there - Vec2::X * 9.0, there, 7.0);
            let rests = make.kind.ride();
            let (end, mut climbs, mut high, mut solid, mut stretched) = (stage.time + 2.5, 0.0_f32, 0.0_f32, 0, 0);
            while stage.time < end {
                stage.step();
                solid += usize::from(holds_together(&stage, &mut stretched, &format!("{look} under a car")));
                climbs = stage.cars[1].climbs.into_iter().fold(climbs, f32::max);
                high = high.max(stage.cars[1].now.0.y - rests);
            }
            assert!(solid > 20, "{look} was solid for {solid} steps");
            assert!(climbs > 0.08 && climbs < 0.40, "{look}: the wheels rose by {climbs} m");
            assert!(high > 0.03 && high < 0.35, "{look}: the car rose by {high} m");
        }
    }

    #[test]
    fn walls_stop_everybody() {
        let Some(looks) = looks() else { return };
        // Those who walk or run at one, straight or at an angle.
        for (speed, lean) in [(1.3, 0.0), (4.0, 0.0), (1.3, 0.7), (4.0, 0.7), (6.0, 1.2)] {
            let mut stage = alone(&looks, 3, speed);
            wall(&mut stage, [vec2(-20.0, -1.5 - 20.0 * lean), vec2(20.0, -1.5 + 20.0 * lean)]);
            while stage.time < 4.0 {
                stage.step();
                let at = stage.streets.people[0].steering.place;
                let beyond = -1.5 + at.x * lean - at.y;
                assert!(beyond < 0.0, "{speed} m/s, {lean}: at {at} after {:.2} s", stage.time);
            }
        }
        // Those whom a car pushes into one, and it as well.
        let make = Make::stand_in();
        for (look, speed) in [(1, 5.0), (18, 5.0), (8, 9.0), (31, 9.0), (12, 14.0), (17, 14.0), (10, 20.0), (21, 20.0)] {
            let mut stage = alone(&looks, look, 0.0);
            wall(&mut stage, [vec2(-20.0, -0.7), vec2(20.0, -0.7)]);
            stage.send(&make, vec2(0.0, speed), Vec2::ZERO, speed);
            stage.pedals.throttle = 0.8;
            let (mut fell, mut stretched) = (false, 0);
            while stage.time < 4.0 {
                stage.step();
                fell |= holds_together(&stage, &mut stretched, &format!("{look} at a wall"));
                let it = &stage.streets.people[0];
                assert!(it.steering.place.y > -0.72, "{look} at {speed} m/s: {}", stage.tell());
                if let Some(Down::Falls(ragdoll)) = &it.down {
                    for (piece, at) in ragdoll.middles().enumerate() {
                        assert!(at.z > -0.72, "{look} at {speed} m/s: piece {piece} is at {at} after {:.2} s", stage.time);
                    }
                }
            }
            assert!(fell, "{look} at {speed} m/s: {}", stage.tell());
        }
    }

    #[test]
    fn nobody_ducks_when_a_car_comes() {
        let Some(looks) = looks() else { return };
        let make = Make::stand_in();
        for (look, walk, wary) in [(0, 0.0, 1.2), (6, 1.3, 1.2), (11, 1.3, 0.8), (16, 1.3, -1.0), (22, 0.0, -1.0)] {
            let mut stage = Stage::new(looks.to_vec(), 3 + look as u64);
            stage.add(look, Vec2::ZERO, 0.0, walk, wary);
            stage.send(&make, vec2(0.0, -28.0), Vec2::ZERO, 11.0);
            stage.step();
            let stands = stage.place(0).y;
            let (mut lowest, mut aside) = (stands, 0.0_f32);
            while stage.time < 3.5 && stage.streets.people[0].down.is_none() {
                stage.step();
                let place = stage.place(0);
                if stage.streets.people[0].down.is_none() {
                    (lowest, aside) = (lowest.min(place.y), aside.max(place.x.abs()));
                }
            }
            // Long steps take them a little lower as well.
            assert!(lowest > 0.83 * stands, "{look}: the hips sank from {stands} m to {lowest} m");
            assert!(wary < 1.0 || aside > 0.9, "{look} only went {aside} m aside");
        }
    }

    #[test]
    fn hardly_anybody_gets_away_from_a_fast_car() {
        let Some(looks) = looks() else { return };
        for from in [0.0, FRAC_PI_2, PI] {
            let fast = hit(&looks, 12.0, 1.25, from);
            assert!(fast >= 93, "{fast} of 100 were hit from {from}");
        }
        // Some do step aside for one that is slow.
        let slow = hit(&looks, 4.0, 1.25, 0.0);
        assert!((60..98).contains(&slow), "{slow} of 100 were hit by a slow car");
    }

    #[test]
    #[ignore = "for looking at numbers"]
    fn how_many_are_hit() {
        let Some(looks) = looks() else { return };
        for speed in [4.0, 6.0, 8.0, 12.0, 18.0] {
            let ways = [(1.25, 0.0), (1.25, FRAC_PI_2), (1.25, PI)];
            let counts = ways.map(|(walk, from)| hit(&looks, speed, walk, from));
            println!("{:3.0} km/h: from ahead {}, the side {}, behind {}", 3.6 * speed, counts[0], counts[1], counts[2]);
        }
    }
}
