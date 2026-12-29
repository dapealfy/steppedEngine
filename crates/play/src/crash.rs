//! Finds out what cars hit in a step of the physics, and how hard.

use glam::{Quat, Vec3};
use rapier3d::prelude::*;
use studio_assets::cars::Class;

use crate::car::Car;
use crate::damage::{Blow, News};
use crate::felled::{Small, way_down};
use crate::land::{Surroundings, kind};
use crate::math::{from_physics, pose, to_physics};
use crate::water::{Splasher, Spray, Stuff};

/// Slower than this, in metres a second, the road does no harm to a car from below.
const LANDS: f32 = 5.0;
/// A car that comes closer to something more slowly than this only leans on it, however hard
/// its engine presses.
const LEANS: f32 = 0.7;
/// Whatever the player drives into counts as so many times as heavy as it is. Otherwise cars
/// roll away from a bump as if they were empty shells.
const HEAVY: f32 = 1.6;

/// How a body moves just before the physics steps on.
#[derive(Clone, Copy, Debug, Default)]
pub struct Motion {
    middle: Vec3,
    pub velocity: Vec3,
    spin: Vec3,
}

impl Motion {
    pub fn of(around: &Surroundings, body: RigidBodyHandle) -> Self {
        around.world.bodies.get(body).map_or(Self::default(), |it| Self {
            middle: from_physics(it.center_of_mass()),
            velocity: from_physics(it.linvel()),
            spin: from_physics(it.angvel()),
        })
    }

    pub fn at(&self, place: Vec3) -> Vec3 {
        self.velocity + self.spin.cross(place - self.middle)
    }

    /// The same body one step later, still where it was.
    fn after(&self, around: &Surroundings, body: RigidBodyHandle) -> Self {
        Self { middle: self.middle, ..Self::of(around, body) }
    }
}

/// Lets every car feel what it has hit in the last step, before it settles. `before`
/// is how each of them moved right before that step. Small trees give way to them.
pub fn crash(around: &mut Surroundings, cars: &mut [Car], before: &[Motion]) {
    for index in (0..cars.len()).filter(|&it| cars[it].ridden) {
        weigh(around, cars, before, index);
    }
    // Where all of them were when they touched.
    let places: Vec<(Vec3, Quat)> = cars.iter().map(|it| it.now).collect();
    for index in 0..cars.len() {
        // Boats never get a scratch.
        if cars[index].kind.class == Class::Boat {
            continue;
        }
        let blows = blows(around, cars, before, index);
        let car = &mut cars[index];
        // The small trees that it knocks over, what each of them is, and how it is pushed.
        let mut down: Vec<(ColliderHandle, Small, Vec3)> = Vec::new();
        for (blow, trunk, rival) in blows {
            if down.iter().any(|it| it.0 == trunk) {
                continue;
            }
            let world = &around.world;
            let (Some(own), Some(other)) = (world.colliders.get(car.collider), world.colliders.get(trunk)) else { continue };
            let (place, turn) = places[index];
            let there = rival.map_or(*other.position(), |it| pose(places[it].0, places[it].1));
            let small = Small::of(other).map(|it| it.0);
            let own = |from: Vec3, way: Vec3, most: f32| {
                let ray = Ray::new(to_physics(from), to_physics(way));
                own.shape().cast_ray(&Pose::IDENTITY, &ray, most, true)
            };
            let other = |from: Vec3, way: Vec3, most: f32| {
                let ray = Ray::new(to_physics(place + turn * from), to_physics(turn * way));
                other.shape().cast_ray(&there, &ray, most, true)
            };
            // How fast the car went into it, over the ground.
            let fast = before[index].at(place + turn * blow.at).with_y(0.0);
            match small.filter(|it| it.falls(car.kind.mass, fast.length())) {
                Some(small) => {
                    car.damage.brush(&blow, small.dents(fast.length()), &own, &other);
                    let way = way_down(fast, turn * Vec3::X, blow.at.x / car.kind.body.x);
                    down.push((trunk, small, way * fast.length()));
                }
                None => car.damage.strike(&blow, &own, &other),
            }
        }
        if !down.is_empty() {
            carry_on(around, car, &before[index], down.iter().map(|it| it.1.takes()).sum());
        }
        if car.kind.class == Class::Aircraft {
            car.takes_crash(around, before[index].velocity);
        }
        for (trunk, _, pushed) in down {
            around.fell(trunk, pushed, pushed.length());
        }
        car.fit_shape(around);
    }
}

/// Lets a car go on as it went before the step in which it knocked something over, slower by
/// the energy that this took, in joules. The trunk has stopped it for that step, and is gone
/// now. Whatever else it met in that step, it meets again in the next one.
fn carry_on(around: &mut Surroundings, car: &Car, before: &Motion, taken: f32) {
    let world = &mut around.world;
    let (falls, dt) = (from_physics(world.gravity), world.integration_parameters.dt);
    let Some(body) = world.bodies.get_mut(car.body) else { return };
    let level = before.velocity.with_y(0.0);
    let had = 0.5 * car.kind.mass * level.length_squared();
    let keeps = (1.0 - taken / had.max(1.0)).max(0.25).sqrt();
    let velocity = level * keeps + Vec3::Y * before.velocity.y + falls * dt;
    let (place, turn) = car.now;
    let turn = (Quat::from_scaled_axis(before.spin * dt) * turn).normalize();
    body.set_position(pose(place + velocity * dt, turn), true);
    body.set_linvel(to_physics(velocity), true);
    body.set_angvel(to_physics(before.spin), true);
}

/// Lets the cars that somebody has just driven into feel as heavy as they look: they do not
/// bounce off, and both cars end up slower than their weights alone would make them. How fast
/// they close in on each other stays the same, so that the dents do as well. A scooter does not
/// do that to a car, but a car to a scooter, whoever rides it.
fn weigh(around: &mut Surroundings, cars: &[Car], before: &[Motion], index: usize) {
    let (own, mass) = (&cars[index], cars[index].kind.mass);
    let mut slower = Vec::new();
    for pair in around.world.contact_pairs_with(own.collider) {
        let first = pair.collider1 == own.collider;
        let other = if first { pair.collider2 } else { pair.collider1 };
        let Some(rival) = cars.iter().position(|it| it.collider == other && (!it.ridden || it.kind.mass < mass)) else { continue };
        let theirs = cars[rival].kind.mass;
        for manifold in pair.solver_manifolds() {
            let press: f32 = manifold.points.iter().map(|it| it.data.impulse).sum();
            // Away from whoever drives.
            let normal = from_physics(manifold.data.normal);
            let away = if first { normal } else { -normal }.with_y(0.0);
            let moves = |it: usize| before[it].after(around, cars[it].body).velocity;
            let bounces = (moves(rival) - moves(index)).dot(away).max(0.0) * f32::from(press > 0.0);
            let both = mass + theirs;
            let pushed = (press / theirs - bounces * mass / both).max(0.0);
            let lost = pushed * (1.0 - both / (mass + HEAVY * theirs));
            slower.push((index, away * (bounces * theirs / both - lost)));
            slower.push((rival, -away * (bounces * mass / both + lost)));
        }
    }
    for (car, change) in slower {
        if let Some(body) = around.world.bodies.get_mut(cars[car].body) {
            body.set_linvel(body.linvel() + to_physics(change), true);
        }
    }
}

/// What hit a car, in its own frame, what that was, and which car, if it was one.
fn blows(
    around: &Surroundings,
    cars: &[Car],
    before: &[Motion],
    index: usize,
) -> Vec<(Blow, ColliderHandle, Option<usize>)> {
    let world = &around.world;
    let car = &cars[index];
    let (place, turn) = car.now;
    let into_car = turn.inverse();
    let after = before[index].after(around, car.body);
    let mut blows = Vec::new();
    for pair in world.contact_pairs_with(car.collider) {
        let first = pair.collider1 == car.collider;
        let other = if first { pair.collider2 } else { pair.collider1 };
        if world.colliders.get(other).is_none_or(|it| it.user_data == kind::LOOSE) {
            continue;
        }
        // Of two cars, each takes in half of it.
        let rival = cars.iter().position(|it| it.collider == other);
        let (theirs, theirs_after) = match rival {
            Some(rival) => (before[rival], before[rival].after(around, cars[rival].body)),
            None => (Motion::default(), Motion::default()),
        };
        let share = if rival.is_some() { 0.5 } else { 1.0 };
        for manifold in pair.solver_manifolds() {
            let press: f32 = manifold.points.iter().map(|it| it.data.impulse).sum();
            if press < 0.02 * car.kind.mass {
                continue;
            }
            // Its own side of every contact, which counts in the car's frame.
            let own = |it: &TrackedContact<ContactData>| if first { it.local_p1 } else { it.local_p2 };
            let middle = manifold.points.iter().map(|it| own(it) * it.data.impulse).sum::<Vector>() / press;
            let part = if first { manifold.subshape_pos1() } else { manifold.subshape_pos2() };
            let from_part = |it: Vector| from_physics(part.map_or(it, |part| *part * it));
            let at = from_part(middle);
            let along = manifold.points.iter().map(|it| from_part(own(it)).z);
            let along = along.fold([at.z; 2], |[back, front], it| [back.min(it), front.max(it)]);
            let there = place + turn * at;
            let normal = from_physics(manifold.data.normal);
            let into = if first { -normal } else { normal };
            let (then, now) = (before[index].at(there) - theirs.at(there), after.at(there) - theirs_after.at(there));
            let [closed, closes] = [then, now].map(|it| (-it.dot(into)).max(0.0));
            let mut blow = Blow {
                at,
                along,
                into: into_car * into,
                energy: if closed < LEANS { 0.0 } else { share * press * 0.5 * (closed + closes) },
                press,
                slides: (then - into * then.dot(into)).length(),
            };
            // Wheels and springs take most of what comes from the road.
            if blow.into.y > 0.7 && blow.at.y < 0.0 {
                if closed < LANDS {
                    continue;
                }
                // Skids have neither.
                blow.energy *= if car.kind.class == Class::Aircraft { 0.7 } else { 0.3 };
            }
            blows.push((blow, other, rival));
        }
    }
    blows
}

/// Nothing of this ever falls into water. Lower than any water.
const DRY: f32 = -1.0e6;

/// Throws splinters, sparks and dust, as the news about a car asks for.
pub fn throw(splasher: &mut Splasher, car: &Car, moves: &Motion, news: News) {
    let (place, turn) = car.now;
    let into_world = |at: Vec3| place + turn * (at + car.damage.at(at).truncate());
    // Splinters lie on the road once they have fallen that far.
    let falls = |at: Vec3, up: f32| {
        let high = (at.y - place.y + car.kind.ride()).max(0.05);
        (up + (up * up + 2.0 * 9.81 * high).sqrt()) / 9.81
    };
    let splinters = |splasher: &mut Splasher, part: usize, count: usize| {
        let it = car.damage.parts[part];
        for _ in 0..count {
            let share = Vec3::new(splasher.luck(), splasher.luck(), splasher.luck());
            let at = into_world(it.low + (it.high - it.low) * share);
            let way = Vec3::new(splasher.between(-1.0, 1.0), splasher.between(-0.2, 1.2), splasher.between(-1.0, 1.0));
            let velocity = 0.8 * moves.at(at) + way * splasher.between(0.6, 3.0);
            let size = splasher.between(0.002, 0.007);
            let lasts = falls(at, velocity.y).clamp(0.1, 2.5);
            splasher.thrown.push(Spray { stuff: Stuff::Glass, place: at, velocity, size, lasts, level: DRY, fine: 0.0 });
        }
    };
    match news {
        News::Glass { part } => {
            let it = car.damage.parts[part];
            let size = it.high - it.low;
            splinters(splasher, part, (70.0 * size.x.max(size.z) * size.y.max(0.3)) as usize + 25);
        }
        News::Lamp { part } => splinters(splasher, part, 14),
        News::Crash { at, speed } => {
            let there = into_world(at);
            for _ in 0..(1.6 * (speed - 3.0)).clamp(0.0, 26.0) as usize {
                let way = Vec3::new(splasher.between(-1.0, 1.0), splasher.between(0.0, 1.0), splasher.between(-1.0, 1.0));
                let at = there + 0.5 * way * Vec3::new(1.0, 0.4, 1.0);
                let (size, lasts) = (splasher.between(0.18, 0.42), splasher.between(0.7, 1.9));
                let velocity = 0.12 * moves.at(at) + way * 1.5;
                splasher.thrown.push(Spray { stuff: Stuff::Dust, place: at, velocity, size, lasts, level: DRY, fine: 0.0 });
            }
            sparks(splasher, there, 0.45 * moves.at(there), (2.0 * (speed - 7.0)).clamp(0.0, 30.0) as usize, &falls);
        }
        News::Scrape { at, hard, slides } if slides > 5.0 => {
            let there = into_world(at);
            let count = 5.0 * hard * (slides / 15.0).min(1.5) + splasher.luck();
            sparks(splasher, there, 0.7 * moves.at(there), count as usize, &falls);
        }
        _ => {}
    }
}

fn sparks(splasher: &mut Splasher, at: Vec3, along: Vec3, count: usize, falls: &dyn Fn(Vec3, f32) -> f32) {
    for _ in 0..count {
        let way = Vec3::new(splasher.between(-1.0, 1.0), splasher.between(-0.3, 1.3), splasher.between(-1.0, 1.0));
        let velocity = along * splasher.between(0.5, 1.1) + way * splasher.between(0.8, 3.2);
        let lasts = splasher.between(0.12, 0.55).min(falls(at, velocity.y));
        splasher.thrown.push(Spray { stuff: Stuff::Sparks, place: at, velocity, size: 0.0035, lasts, level: DRY, fine: 0.0 });
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use glam::vec3;

    use super::*;
    use crate::car::Pedals;
    use crate::car::tests::{Faults, flat, makes, run, thrown};
    use crate::damage::{Hold, News};
    use crate::kinds::Make;
    use crate::land::firm;
    use studio_assets::cars::Role;

    /// Lets everything run on, and collects what happens to the cars.
    fn go(around: &mut Surroundings, cars: &mut [Car], pedals: Pedals, seconds: f32) -> Vec<News> {
        let mut news = Vec::new();
        for _ in 0..(seconds * crate::RATE) as usize {
            for car in cars.iter_mut() {
                car.drive(around, pedals, crate::STEP);
            }
            let before: Vec<Motion> = cars.iter().map(|it| Motion::of(around, it.body)).collect();
            around.world.step();
            crash(around, cars, &before);
            for (car, before) in cars.iter_mut().zip(&before) {
                car.settle(around);
                car.shake(around, before, crate::STEP);
                news.append(&mut car.damage.news);
            }
        }
        news
    }

    /// The deepest dent of a car, in metres, and how much of it is dented.
    fn dents(car: &Car) -> (f32, f32) {
        let nodes = &car.damage.dents.nodes;
        let deep = nodes.iter().map(|it| it.truncate().length());
        let dented = nodes.iter().filter(|it| it.truncate().length() > 0.02).count();
        (deep.fold(0.0, f32::max), dented as f32 / nodes.len() as f32)
    }

    /// A car that has gone straight into something at a speed in kilometres an hour.
    fn into(make: &Make, what: ColliderBuilder, speed: f32) -> (Car, Vec<News>) {
        let (mut around, car) = thrown(make, speed);
        let (place, turn) = car.now;
        let ahead = turn * Vec3::Z;
        let wall = what.position(pose(place + ahead * (car.kind.body.z + 2.6), turn)).user_data(kind::HOUSES);
        around.world.insert_collider(wall.collision_groups(firm()), None);
        let mut cars = [car];
        let news = go(&mut around, &mut cars, Pedals::default(), 1.5);
        let [car] = cars;
        (car, news)
    }

    fn wall() -> ColliderBuilder {
        ColliderBuilder::cuboid(5.0, 2.0, 0.5)
    }

    #[test]
    fn small_bumps_do_nothing_and_hard_crashes_wreck_a_car() {
        let mut faults = Faults::default();
        // Kilometres an hour, how deep the dent may be in metres, and what is left of the engine.
        let cases = [
            (9.0, 0.0..0.001, 0.99..1.01),
            (20.0, 0.02..0.10, 0.96..1.0),
            (40.0, 0.10..0.28, 0.80..0.98),
            (60.0, 0.20..0.46, 0.50..0.88),
            (100.0, 0.38..0.62, 0.0..0.45),
        ];
        for (make, (speed, deep, engine)) in makes().iter().flat_map(|it| cases.clone().map(move |case| (it, case))) {
            let name = make.kind.name;
            let (car, news) = into(make, wall(), speed);
            let (deepest, dented) = dents(&car);
            let worst = news.iter().filter_map(|it| if let News::Crash { speed, .. } = it { Some(*speed) } else { None });
            let worst = 3.6 * worst.fold(0.0, f32::max);
            println!(
                "{name} at {speed} km/h: felt {worst:.0}, {:.0} cm deep, {:.0}% dented, engine {:.2}, crushed {:.2?}, bent {:.2?}",
                100.0 * deepest,
                100.0 * dented,
                car.damage.engine,
                car.damage.crushed,
                car.damage.bent.map(|it| it.steers),
            );
            let hurt = make.parts.iter().zip(&car.damage.states).filter(|it| it.1.broken > 0.0 || it.1.hold != Hold::Firm);
            let hurt: Vec<String> = hurt
                .map(|(part, state)| {
                    let way = |value: f32, words: [&'static str; 3]| words[if value > 0.3 { 0 } else if value < -0.3 { 2 } else { 1 }];
                    let at = part.middle();
                    let place = format!("{}{}", way(at.z, ["front", "middle", "back"]), way(at.x, [" left", "", " right"]));
                    format!("{:?} {place} {}", part.role, if state.hold == Hold::Firm { "broken" } else if state.hold == Hold::Off { "off" } else { "loose" })
                })
                .collect();
            println!("    {}", hurt.join(", "));
            faults.unless(deep.contains(&deepest), || format!("{name}: {deepest} m deep at {speed} km/h"));
            faults.unless(engine.contains(&car.damage.engine), || format!("{name}: the engine has {} at {speed} km/h", car.damage.engine));
            faults.unless(speed < 12.0 || (0.7..1.35).contains(&(worst / speed)), || format!("{name}: {speed} km/h felt like {worst}"));
        }
    }

    #[test]
    fn a_pole_leaves_a_narrow_dent() {
        let mut faults = Faults::default();
        let pole = || ColliderBuilder::cylinder(3.0, 0.12);
        for make in makes() {
            let name = make.kind.name;
            let (car, _) = into(&make, pole(), 50.0);
            // Across its nose, as parts of half its width.
            let front = |x: f32| -car.damage.at(vec3(x * car.kind.body.x, 0.0, car.kind.body.z)).z;
            println!("{name}: {:.2?}, crushed {:.2}", [-1.0, -0.5, 0.0, 0.5, 1.0].map(front), car.damage.crushed[0]);
            let [middle, left, right] = [0.0, 1.0, -1.0].map(front);
            faults.unless(middle > 0.20, || format!("{name}: {middle}"));
            faults.unless(left.max(right) < 0.4 * middle, || format!("{name}: {left}, {middle}, {right}"));
            faults.unless(car.damage.crushed[0] < 0.1, || format!("{name}: its corners still stick out"));
        }
    }

    #[test]
    fn a_wall_along_the_side_scratches_but_does_not_bend() {
        let mut faults = Faults::default();
        for make in makes() {
            let name = make.kind.name;
            let (mut around, car) = thrown(&make, 50.0);
            let (place, turn) = car.now;
            let left = turn * Vec3::X;
            let turned = turn * Quat::from_rotation_y(-0.05);
            // So long that none of them gets past its end.
            let at = place + left * (car.kind.body.x + 0.75) + turn * Vec3::Z * 12.0 + turned * Vec3::Z * 8.0;
            let wall = ColliderBuilder::cuboid(0.4, 2.0, 22.0).position(pose(at, turned));
            around.world.insert_collider(wall.collision_groups(firm()), None);
            let mut cars = [car];
            let news = go(&mut around, &mut cars, Pedals { throttle: 0.6, steer: -0.25, ..Pedals::default() }, 2.0);
            let car = &cars[0];
            let (deepest, _) = dents(car);
            let worn = car.damage.dents.nodes.iter().map(|it| it.w).fold(0.0, f32::max);
            let left = make.parts.iter().zip(&car.damage.states).filter(|(it, _)| it.role == Role::Mirror);
            // The one inside hangs in the middle.
            let left = left.filter(|(it, _)| it.middle().x.abs() > 0.3);
            let mirrors: Vec<_> = left.map(|(it, state)| (it.middle().x > 0.0, state.hold)).collect();
            println!("{name}: {:.0} cm deep, worn {worn:.2}, {mirrors:?}", 100.0 * deepest);
            faults.unless(deepest < 0.05, || format!("{name}: {deepest}"));
            faults.unless(worn > 0.1, || format!("{name}: {worn}"));
            faults.unless(news.iter().any(|it| matches!(it, News::Scrape { .. })), || format!("{name} is not heard"));
            faults.unless(mirrors.contains(&(true, Hold::Off)) && mirrors.contains(&(false, Hold::Firm)), || format!("{name}: {mirrors:?}"));
        }
    }

    #[test]
    fn both_cars_of_a_crash_are_dented_where_they_touch() {
        let mut faults = Faults::default();
        for make in makes() {
            let name = make.kind.name;
            let (mut around, car) = thrown(&make, 60.0);
            let (place, turn) = car.now;
            let ahead = turn * Vec3::Z;
            let other = Car::new(
                &mut around,
                &make,
                (place + ahead * 5.5).with_y(0.0),
                car.heading() + std::f32::consts::FRAC_PI_2,
                [0; 3],
            );
            let mut cars = [car, other];
            go(&mut around, &mut cars, Pedals::default(), 1.5);
            let [front, side] = &cars;
            let nose = -front.damage.at(vec3(0.0, 0.0, front.kind.body.z)).z;
            let doors = [1.0, -1.0].map(|side_of| {
                let place = vec3(side_of * side.kind.body.x, 0.0, 0.0);
                -side_of * side.damage.at(place).x
            });
            println!("{name}: nose {nose:.2}, doors {doors:.2?}, {:.2?} {:.2?}", dents(front), dents(side));
            let good = nose > 0.05 && doors[0].max(doors[1]) > 0.05 && doors[0].min(doors[1]) < 0.03;
            faults.unless(good, || format!("{name}: nose {nose:.2}, doors {doors:.2?}"));
        }
    }

    /// How far a car goes that somebody drives into at a speed in kilometres an hour, whose
    /// nose points `aside` radians away from where the other one comes from: until both stand,
    /// in metres. They keep their foot down for half a second after that.
    fn pushed(make: &Make, by: &Make, speed: f32, aside: f32) -> f32 {
        let (mut around, car) = thrown(by, speed);
        let (place, turn) = car.now;
        let ahead = turn * Vec3::Z;
        let long = if aside.sin().abs() > 0.5 { make.kind.body.x } else { make.kind.body.z };
        let there = (place + ahead * (car.kind.body.z + long + 1.2)).with_y(0.0);
        let mut other = Car::new(&mut around, make, there, car.heading() + aside, [0; 3]);
        other.key = 1;
        let mut cars = [car, other];
        cars[0].ridden = true;
        let from = cars[1].now.0;
        let mut meets = None;
        for step in 0..(5.0 * crate::RATE) as usize {
            let foot = meets.is_none_or(|it| step < it + 30);
            let pedals = Pedals { throttle: if foot { 0.8 } else { 0.0 }, brake: if foot { 0.0 } else { 0.7 }, ..Pedals::default() };
            cars[0].drive(&mut around, pedals, crate::STEP);
            cars[1].drive(&mut around, Pedals::held(), crate::STEP);
            let before: Vec<Motion> = cars.iter().map(|it| Motion::of(&around, it.body)).collect();
            around.world.step();
            crash(&mut around, &mut cars, &before);
            for (car, before) in cars.iter_mut().zip(&before) {
                car.settle(&around);
                car.shake(&around, before, crate::STEP);
            }
            if meets.is_none() && step > 6 && cars[1].now.0.distance(from) > 0.1 {
                meets = Some(step);
            }
        }
        (cars[1].now.0 - from).with_y(0.0).length()
    }

    #[test]
    fn a_car_that_is_hit_is_heavy() {
        let makes = makes();
        let Some(by) = makes.iter().find(|it| it.kind.name.ends_with("Rimba")).or(makes.first()) else { return };
        let some: Vec<&Make> = makes.iter().step_by(makes.len().div_ceil(6)).collect();
        let faults = std::sync::Mutex::new(Faults::default());
        std::thread::scope(|scope| {
            for (name, aside) in [("front", PI), ("back", 0.0), ("side", 0.5 * PI)] {
                let (some, faults) = (&some, &faults);
                scope.spawn(move || {
                    for make in some {
                        let far = [15.0, 30.0, 50.0, 70.0].map(|speed| pushed(make, by, speed, aside));
                        println!("{} ({:.0} kg), {name}: {far:.1?} m", make.kind.name, make.kind.mass);
                        // A light one goes further than a heavy one.
                        let share = 1250.0 / make.kind.mass;
                        let mut faults = faults.lock().unwrap();
                        for (far, most) in far.into_iter().zip([0.7, 1.7, 3.8, 7.0]) {
                            faults.unless(far < most * share, || format!("{} goes {far:.1} m when hit at its {name}, not {:.1}", make.kind.name, most * share));
                        }
                    }
                });
            }
        });
    }

    #[test]
    fn driving_over_things_does_no_harm() {
        let mut faults = Faults::default();
        for make in makes() {
            let name = make.kind.name;
            let mut around = flat();
            let mut car = Car::new(&mut around, &make, Vec3::ZERO, 0.0, [0; 3]);
            // A kerb across the way, and a landing from as high as a jump over a hill.
            let kerb = ColliderBuilder::cuboid(5.0, 0.08, 1.0).translation(Vector::new(0.0, 0.08, -12.0));
            around.world.insert_collider(kerb.user_data(kind::KERBS).collision_groups(firm()), None);
            run(&mut around, &mut car, Pedals::default(), 1.0);
            let mut cars = [car];
            let news = go(&mut around, &mut cars, Pedals { throttle: 1.0, ..Pedals::default() }, 2.5);
            let body = &mut around.world.bodies[cars[0].body];
            body.set_translation(body.translation() + Vector::new(0.0, 1.2, 0.0), true);
            let landing = go(&mut around, &mut cars, Pedals::default(), 1.5);
            faults.unless(cars[0].now.0.z < -13.0, || format!("{name} went over the kerb: {}", cars[0].now.0));
            // Low ones scrape their nose on the road when they land that hard.
            let unharmed = news.is_empty() && landing.iter().all(|it| matches!(it, News::Scrape { .. }));
            let deep = dents(&cars[0]).0;
            faults.unless(unharmed && deep == 0.0, || format!("{name}: {deep}, {news:?}, {landing:?}"));
        }
    }
}
