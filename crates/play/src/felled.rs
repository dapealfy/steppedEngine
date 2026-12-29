//! Small trees give way. A car that drives into one knocks it over, and so does a scooter
//! that is fast enough: the tree tips the way it was pushed, comes to lie, and stays there
//! for as long as the player is around. What hit it loses a little of its speed, and gets a
//! dent as shallow as a thin trunk leaves. Big trees stand as they did, and stop a car.

use std::f32::consts::FRAC_PI_2;

use glam::{Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::prelude::*;

use crate::land::{Land, Surroundings, kind, upright};
use crate::math::from_pose;
use crate::{Play, STEP};

/// The trees that give way: how thick the trunk of each is at its usual size, as half of it
/// across, and how high the whole tree is, in metres, as the models of the library are; and
/// up to which size it still falls.
const KINDS: [(&str, f32, f32, f32); 5] = [
    // Young trees up to eight metres: those on boulevards, and the rows along streets.
    ("slim_tree", 0.11, 9.1, 0.88),
    // Up to six metres, as they stand in the middle of a boulevard. Those in forests have
    // trunks that nobody knocks over.
    ("round_tree", 0.38, 14.5, 0.37),
    // Those along streets. In parks they are grown up.
    ("flame_tree", 0.24, 9.3, 0.62),
    ("frangipani", 0.11, 4.1, 1.3),
    // Its stem is soft, which counts like a thinner one.
    ("banana", 0.05, 4.4, 1.5),
];
/// What it takes to knock over a trunk grows with the wood that has to break: by its
/// thickness times itself, so many joules for one that is two metres across. One that is
/// twenty centimetres across takes a car at 20 km/h, or a scooter at 50.
const HOLDS: f32 = 1.6e6;
/// How much of that the tree takes from whatever knocks it over.
const TAKES: f32 = 1.0 / 3.0;
/// Trunks begin this far below where a tree stands, in metres.
const ROOTED: f32 = 0.3;
/// A stout tree has a wide crown, which keeps its trunk off the ground once it lies: by so
/// many radians for a trunk that is as thick as the tree is high, and no more than that.
const CROWN: f32 = 12.0;
const PROPPED: [f32; 2] = [0.1, 0.32];
/// How fast the top of a tree goes down at first, compared to what pushed it, so that its
/// crown stays ahead of the car, and the least and the most of that in radians a second.
const PUSHED: f32 = 2.0;
const TIPS: [f32; 2] = [1.3, 7.0];
/// How much of its speed the leaves take in every second, and what is left of it when the
/// crown springs back from the ground.
const LEAVES: f32 = 0.9;
const SPRINGS: f32 = 0.28;
/// A tree that was hit beside the middle of a car falls this far to that side, at its corner.
const ASIDE: f32 = 0.7;
/// So many lie around at most, and none further than this from the player, in metres. Those
/// stand again when he comes back.
const MOST: usize = 64;
const FAR: f32 = 300.0;
/// Two trees stand at least this far apart, in metres.
const SAME: f32 = 0.05;

/// A tree that gives way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Small {
    /// Half of its trunk across, and how high the whole tree is, in metres.
    pub thick: f32,
    pub tall: f32,
}

/// Whether a tree of the library gives way at this size, by what one sees of it: its kind,
/// how thick its trunk is and how high it stands.
pub fn small(asset: &str, scale: f32) -> Option<Small> {
    let &(_, thick, tall, largest) = KINDS.iter().find(|it| it.0 == asset)?;
    (scale <= largest).then_some(Small { thick: thick * scale, tall: tall * scale })
}

impl Small {
    /// What stands there for the physics: its trunk, as thick and as high as the tree.
    pub fn collider(&self, foot: Vec3, up: Vec3) -> Collider {
        let mut trunk = upright(foot, foot + up * (self.tall + ROOTED), self.thick.max(0.05));
        trunk.user_data = kind::SAPLING;
        trunk
    }

    /// The tree that a collider stands for, if it is a small one, and where it stands.
    pub fn of(collider: &Collider) -> Option<(Self, Vec3)> {
        let trunk = Some(collider).filter(|it| it.user_data == kind::SAPLING)?.shape().as_cylinder()?;
        let (middle, turn) = from_pose(collider.position());
        let foot = middle - turn * Vec3::Y * trunk.half_height;
        let tall = 2.0 * trunk.half_height - ROOTED;
        Some((Self { thick: trunk.radius, tall }, foot + Vec3::Y * ROOTED))
    }

    /// What it takes to knock it over, in joules.
    fn needs(&self) -> f32 {
        HOLDS * self.thick * self.thick
    }

    /// Whether something this heavy and this fast knocks it over, in kilograms and metres a
    /// second.
    pub fn falls(&self, mass: f32, speed: f32) -> bool {
        0.5 * mass * speed * speed >= self.needs()
    }

    /// The energy that this takes from whatever knocks it over, in joules.
    pub fn takes(&self) -> f32 {
        TAKES * self.needs()
    }

    /// How deep a dent it leaves in what hits it this fast, in metres: the thicker the
    /// deeper, and nothing below the speed of a bicycle.
    pub fn dents(&self, speed: f32) -> f32 {
        0.35 * self.thick * ((speed - 4.0) / 12.0).clamp(0.0, 1.0)
    }
}

/// A tree on its way down, or on the ground.
#[derive(Clone, Copy, Debug)]
struct Fallen {
    /// Where it stood.
    place: Vec3,
    /// The level way that it falls.
    way: Vec2,
    tall: f32,
    thick: f32,
    /// How far it has tipped at the last two steps, in radians, and how fast it tips.
    before: f32,
    angle: f32,
    speed: f32,
    /// How far it tips until it lies, and whether it has touched the ground yet.
    lies: f32,
    down: bool,
}

/// A tree as it is drawn: where it stood, and how it has to be turned around that place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lying {
    pub place: Vec3,
    pub tip: Quat,
}

/// What one hears of a tree: where, how high and how thick it is, and whether it has just
/// been hit or has come down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rustle {
    pub at: Vec3,
    pub tall: f32,
    pub thick: f32,
    pub lands: bool,
}

/// All trees that lie around.
#[derive(Default)]
pub struct Felled {
    trees: Vec<Fallen>,
    /// What they did in the last step.
    pub heard: Vec<Rustle>,
}

impl Felled {
    /// Whether the tree that stood at a place lies there.
    pub fn lies_at(&self, place: Vec3) -> bool {
        self.trees.iter().any(|it| vec2(it.place.x - place.x, it.place.z - place.z).length() < SAME)
    }

    /// A tree begins to fall: pushed along `way` at so many metres a second.
    fn knock(&mut self, land: &Land, small: Small, place: Vec3, way: Vec3, speed: f32) {
        if self.lies_at(place) {
            return;
        }
        let way = vec2(way.x, way.z).normalize_or(Vec2::Y);
        // It lies along the ground, which may rise or fall where its crown comes down.
        let reach = 0.8 * small.tall;
        let there = vec2(place.x, place.z) + way * reach;
        let slope = ((place.y - land.ground(there)) / reach).atan();
        let propped = (CROWN * small.thick / small.tall).clamp(PROPPED[0], PROPPED[1]);
        let lies = (FRAC_PI_2 - propped + slope).clamp(0.9, 2.0);
        if self.trees.len() >= MOST {
            // The one that is furthest away stands again.
            let far = |it: &Fallen| it.place.distance_squared(place);
            let furthest = (0..self.trees.len()).max_by(|&a, &b| far(&self.trees[a]).total_cmp(&far(&self.trees[b])));
            furthest.map(|it| self.trees.swap_remove(it));
        }
        let speed = (PUSHED * speed / small.tall).clamp(TIPS[0], TIPS[1]);
        self.trees.push(Fallen { place, way, tall: small.tall, thick: small.thick, before: 0.0, angle: 0.0, speed, lies, down: false });
        self.heard.push(Rustle { at: place + Vec3::Y * 0.5, tall: small.tall, thick: small.thick, lands: false });
    }

    /// One step of the physics. Trees that are further than a few streets from `around`
    /// stand again.
    fn go_on(&mut self, around: Vec3, dt: f32) {
        self.trees.retain(|it| it.place.distance(around) < FAR);
        for it in self.trees.iter_mut().filter(|it| it.before != it.lies || it.angle != it.lies) {
            it.before = it.angle;
            // It tips around its foot like a pole, and its leaves hold it back.
            let pull = 1.5 * 9.81 / it.tall * it.angle.sin();
            it.speed += (pull - LEAVES * it.speed) * dt;
            it.angle += it.speed * dt;
            if it.angle < it.lies {
                continue;
            }
            if !it.down {
                let at = it.place + vec3(it.way.x, 0.0, it.way.y) * 0.7 * it.tall;
                self.heard.push(Rustle { at, tall: it.tall, thick: it.thick, lands: true });
            }
            // The crown springs back once or twice.
            (it.angle, it.down) = (it.lies, true);
            it.speed = if it.speed > 0.6 { -SPRINGS * it.speed } else { 0.0 };
        }
    }

    /// How they are drawn, `share` of the way from the last step to this one.
    fn shown(&self, share: f32) -> Vec<Lying> {
        let lying = |it: &Fallen| {
            let angle = it.before + (it.angle - it.before) * share;
            Lying { place: it.place, tip: Quat::from_axis_angle(vec3(it.way.y, 0.0, -it.way.x), angle) }
        };
        self.trees.iter().map(lying).collect()
    }
}

impl Surroundings {
    /// Knocks over the small tree that a collider stands for: pushed along `way` at so many
    /// metres a second. From then on nothing stands there.
    pub fn fell(&mut self, trunk: ColliderHandle, way: Vec3, speed: f32) {
        let Some((small, place)) = self.world.colliders.get(trunk).and_then(Small::of) else { return };
        self.world.remove_collider(trunk);
        self.felled.knock(&self.land, small, place, way, speed);
    }

    /// Whether a collider stands for a small tree that lies on the ground by now.
    pub fn has_fallen(&self, trunk: &Collider) -> bool {
        Small::of(trunk).is_some_and(|(_, place)| self.felled.lies_at(place))
    }
}

/// Which way a tree falls that something going along `ahead` has hit with a place of its
/// own that is so far to its `left`, from -1 to 1 for its corners: ahead, and away from
/// its middle.
pub fn way_down(ahead: Vec3, left: Vec3, aside: f32) -> Vec3 {
    (ahead.with_y(0.0).normalize_or(Vec3::Z) + left * ASIDE * aside.clamp(-1.0, 1.0)).with_y(0.0).normalize_or(Vec3::Z)
}

impl Play {
    /// After a step of the physics: trees that were knocked over fall, and are heard.
    pub(crate) fn fall_over(&mut self) {
        let around = self.focus().0;
        self.around.felled.go_on(around, STEP);
        let heard = std::mem::take(&mut self.around.felled.heard);
        if let Some(hearing) = &mut self.hearing {
            hearing.rustle(&heard);
        }
    }

    /// The trees that somebody has knocked over, as they are drawn in this frame.
    pub fn felled(&self) -> Vec<Lying> {
        self.around.felled.shown(self.behind / STEP)
    }
}

#[cfg(test)]
mod tests {
    use studio_assets::cars::Class;

    use super::*;
    use crate::car::tests::{Faults, all, flat, makes, thrown};
    use crate::car::{Car, Pedals};
    use crate::crash::{Motion, crash};
    use crate::damage::News;
    use crate::kinds::Make;
    use crate::land::Obstacle;
    use crate::math::from_physics;
    use crate::person::Person;

    /// A tree of the library at a place, as the app hands it over.
    fn tree(asset: &str, scale: f32, place: Vec3) -> Obstacle {
        let radius = if asset == "round_tree" { 0.2 } else { 0.1 };
        let foot = place - Vec3::Y * ROOTED;
        Obstacle::Trunk { foot, up: Vec3::Y, radius: radius * scale.sqrt(), height: 4.0, palm: false, small: small(asset, scale) }
    }

    /// What became of a car that went straight into a tree.
    struct Met {
        around: Surroundings,
        car: Car,
        /// Where the tree stood, how fast the car was right before it, a moment after it
        /// had met it, and in the end, in metres a second.
        place: Vec3,
        fast: f32,
        after: f32,
        last: f32,
        /// The most that its speed changed within a tenth of a second, in metres a second.
        jolt: f32,
        news: Vec<News>,
    }

    /// A car goes into a tree at a speed in kilometres an hour, which stands so far to the
    /// left of its middle, in parts of half its width. It keeps its foot down that far for so
    /// many seconds.
    fn meet(make: &Make, (asset, scale): (&str, f32), speed: f32, aside: f32, (throttle, seconds): (f32, f32)) -> Met {
        let (mut around, car) = thrown(make, speed);
        let (at, turn) = car.now;
        let place = (at + turn * vec3(aside * car.kind.body.x, 0.0, car.kind.body.z + 2.6)).with_y(0.0);
        around.set_plants(vec2(place.x, place.z), &[tree(asset, scale, place)]);
        let mut cars = [car];
        cars[0].ridden = true;
        let speed_of = |around: &Surroundings, car: &Car| from_physics(around.world.bodies[car.body].linvel());
        let (mut fast, mut after, mut jolt, mut news) = (0.0, None, 0.0_f32, Vec::new());
        let (mut went, mut since) = (std::collections::VecDeque::new(), 0);
        for step in 0..(seconds * crate::RATE) as usize {
            cars[0].drive(&mut around, Pedals { throttle, ..Pedals::default() }, STEP);
            let before = [Motion::of(&around, cars[0].body)];
            let met = !news.is_empty() || !around.felled.trees.is_empty();
            if !met {
                fast = before[0].velocity.length();
            }
            went.push_back(before[0].velocity);
            around.world.step();
            crash(&mut around, &mut cars, &before);
            cars[0].settle(&around);
            cars[0].shake(&around, &before[0], STEP);
            news.append(&mut cars[0].damage.news);
            around.felled.go_on(cars[0].now.0, STEP);
            if went.len() > 6 {
                went.pop_front();
            }
            if step > 6 {
                jolt = jolt.max((went[0] - speed_of(&around, &cars[0])).length());
            }
            since += usize::from(met);
            if since == 6 {
                after = Some(speed_of(&around, &cars[0]).length());
            }
        }
        let last = speed_of(&around, &cars[0]).length();
        let [car] = cars;
        Met { around, car, place, fast, after: after.unwrap_or(last), last, jolt, news }
    }

    /// The deepest dent of a car, in metres.
    fn dent(car: &Car) -> f32 {
        car.damage.dents.nodes.iter().map(|it| it.truncate().length()).fold(0.0, f32::max)
    }

    fn stands(around: &Surroundings) -> bool {
        around.world.colliders.iter().any(|(_, it)| it.user_data == kind::SAPLING)
    }

    #[test]
    fn young_and_small_trees_give_way_and_grown_ones_do_not() {
        // Kind, size, and whether it falls: the smallest and the largest of each that are planted.
        let cases = [
            ("slim_tree", 0.36, true),
            ("slim_tree", 0.86, true),
            ("slim_tree", 1.0, false),
            ("round_tree", 0.24, true),
            ("round_tree", 0.36, true),
            ("round_tree", 0.38, false),
            ("round_tree", 1.0, false),
            ("frangipani", 1.25, true),
            ("banana", 1.3, true),
            ("coconut_palm", 0.57, false),
            ("column_tree", 0.9, false),
            ("canopy_tree", 0.45, false),
        ];
        for (asset, scale, falls) in cases {
            let found = small(asset, scale);
            assert_eq!(found.is_some(), falls, "{asset} at {scale}");
            if let Some(it) = found {
                assert!(it.thick <= 0.141 && it.tall <= 8.01, "{asset} at {scale}: {it:?}");
                // What a collider says of it is what it was made from.
                let (back, place) = Small::of(&it.collider(vec3(3.0, 1.0 - ROOTED, -7.0), Vec3::Y)).unwrap();
                assert!((back.thick - it.thick.max(0.05)).abs() < 1e-4 && (back.tall - it.tall).abs() < 1e-3, "{back:?} for {it:?}");
                assert!(place.distance(vec3(3.0, 1.0, -7.0)) < 1e-3, "{place}");
            }
        }
    }

    #[test]
    fn a_car_knocks_a_thin_tree_over_and_keeps_most_of_its_speed() {
        let mut faults = Faults::default();
        // Those of a boulevard, the largest of a row along a street, and a banana plant.
        let trees = [("slim_tree", 0.45), ("round_tree", 0.33), ("slim_tree", 0.86), ("banana", 1.0)];
        for (make, (asset, scale)) in makes().iter().flat_map(|it| trees.map(move |tree| (it, tree))) {
            let name = make.kind.name;
            for aside in [0.0, 0.8] {
                let met = meet(make, (asset, scale), 40.0, aside, (0.0, 1.3));
                let (kept, deep) = (met.after / met.fast, dent(&met.car));
                let turned = crate::math::turn_between(0.8, met.car.heading()).to_degrees();
                println!(
                    "{name} into a {asset} of {scale} at {aside}: {:.1} to {:.1} km/h, {:.1} cm deep, turned by {turned:.1}°, {:?}",
                    3.6 * met.fast,
                    3.6 * met.after,
                    100.0 * deep,
                    met.news
                );
                faults.unless(met.around.felled.lies_at(met.place) && !stands(&met.around), || format!("the {asset} of {scale} stands in front of {name}"));
                // The lightest of them loses the most.
                faults.unless(kept > 0.87, || format!("{name} keeps {kept} of its speed after a {asset} of {scale}"));
                faults.unless(deep < 0.07 && met.car.damage.engine > 0.999, || format!("{name}: {deep} m deep after a {asset} of {scale}"));
                faults.unless(!met.news.iter().any(|it| matches!(it, News::Crash { .. })), || format!("{name} crashes into a {asset} of {scale}: {:?}", met.news));
                faults.unless(turned.abs() < 4.0 && met.car.now.0.distance(met.place) > 5.0, || format!("{name} is at {}, turned by {turned}°", met.car.now.0));
            }
        }
    }

    #[test]
    fn a_thick_trunk_stops_a_car_and_so_does_a_small_tree_that_it_only_leans_on() {
        let mut faults = Faults::default();
        for make in makes() {
            let name = make.kind.name;
            // One of a row along a street, and one of a forest.
            for (asset, scale) in [("round_tree", 0.45), ("slim_tree", 1.1)] {
                let met = meet(&make, (asset, scale), 40.0, 0.0, (0.0, 1.3));
                println!("{name} into a {asset} of {scale}: {:.1} to {:.1} km/h, {:.1} cm deep", 3.6 * met.fast, 3.6 * met.last, 100.0 * dent(&met.car));
                faults.unless(met.last < 0.3 * met.fast && met.around.felled.trees.is_empty(), || format!("{name} goes on at {} m/s after a {asset} of {scale}", met.last));
                faults.unless(met.news.iter().any(|it| matches!(it, News::Crash { .. })) && dent(&met.car) > 0.08, || format!("{name} is not dented by a {asset} of {scale}"));
            }
            // Not fast enough for one of a boulevard, however long it pushes on with its engine.
            let needs = small("round_tree", 0.33).map_or(0.0, |it| it.needs());
            let slow = 0.7 * (2.0 * needs / make.kind.mass).sqrt();
            let met = meet(&make, ("round_tree", 0.33), 3.6 * slow, 0.0, (0.3, 3.0));
            println!("{name} into a round_tree of 0.33, slowly: {:.1} to {:.1} km/h", 3.6 * met.fast, 3.6 * met.last);
            faults.unless(met.fast > 0.6 * slow && met.last < 0.5, || format!("{name} goes from {} to {} m/s", met.fast, met.last));
            faults.unless(stands(&met.around) && met.around.felled.trees.is_empty(), || format!("{name} knocks a tree over at {} m/s", met.fast));
        }
    }

    #[test]
    fn a_scooter_knocks_a_small_tree_over_at_some_speed_and_stays_upright() {
        let Some(make) = all(&[Class::Scooter]).into_iter().next() else { return };
        let mut faults = Faults::default();
        // How fast it goes in kilometres an hour, and whether the tree falls.
        let cases = [("slim_tree", 0.45, 15.0, false), ("slim_tree", 0.45, 40.0, true), ("round_tree", 0.3, 35.0, false), ("round_tree", 0.3, 70.0, true)];
        for (asset, scale, speed, falls) in cases {
            for aside in [0.0, 0.5] {
                let met = meet(&make, (asset, scale), speed, aside, (0.0, 1.3));
                let up = (met.car.now.1 * Vec3::Y).y;
                println!(
                    "at {speed} km/h into a {asset} of {scale} at {aside}: {:.1} to {:.1} km/h, a jolt of {:.1} m/s, up {up:.2}, {:.1} cm deep",
                    3.6 * met.fast,
                    3.6 * met.after,
                    met.jolt,
                    100.0 * dent(&met.car)
                );
                faults.unless(met.around.felled.lies_at(met.place) == falls, || format!("the {asset} of {scale} at {speed} km/h: falls {}", !falls));
                if falls {
                    // Whoever rides it is thrown off by a jolt of 4.5 m/s, or once it lies.
                    faults.unless(met.jolt < 3.6 && up > 0.9, || format!("a {asset} of {scale} at {speed} km/h throws its rider off: {} m/s, up {up}", met.jolt));
                    faults.unless(met.after > 0.8 * met.fast, || format!("it goes on at {} of {} m/s after a {asset} of {scale}", met.after, met.fast));
                }
            }
        }
    }

    #[test]
    fn nobody_walks_through_a_small_tree() {
        let mut around = flat();
        let place = vec3(0.0, 0.0, -3.0);
        around.set_plants(Vec2::ZERO, &[tree("slim_tree", 0.45, place)]);
        around.world.step();
        // Straight at it, and a little beside its middle, where he slides past.
        for start in [0.0, 0.2] {
            let mut player = Person::new(vec3(start, 0.05, 0.0), 0.0);
            let mut closest = f32::MAX;
            for _ in 0..(4.0 * crate::RATE) as usize {
                player.step(&around, Vec2::NEG_Y * 2.0, true, STEP);
                closest = closest.min(vec2(player.feet.x - place.x, player.feet.z - place.z).length());
            }
            println!("from {start} m beside it he gets as close as {closest:.2} m, and ends at {:.2}", player.feet);
            assert!(closest > 0.27, "he walks through it: {closest}");
            assert!(start > 0.0 || player.feet.z > place.z, "he got past it: {}", player.feet);
        }
        assert!(stands(&around) && around.felled.trees.is_empty());
    }

    #[test]
    fn it_tips_the_way_it_was_pushed_comes_to_lie_and_stays_down() {
        let mut around = flat();
        let place = vec3(10.0, 0.0, -20.0);
        let trees = [tree("slim_tree", 0.5, place), tree("round_tree", 0.3, place + Vec3::X * 6.0)];
        around.set_plants(vec2(place.x, place.z), &trees);
        let trunk = around.world.colliders.iter().find(|(_, it)| Small::of(it).is_some_and(|it| it.1.distance(place) < 0.01)).unwrap().0;
        around.fell(trunk, vec3(0.6, 0.0, -0.8), 12.0);
        assert!(around.felled.lies_at(place) && around.world.colliders.get(trunk).is_none());
        let mut angles = Vec::new();
        for _ in 0..(4.0 * crate::RATE) as usize {
            around.felled.go_on(place, STEP);
            angles.push(around.felled.trees[0].angle);
        }
        let down = angles.iter().position(|it| *it >= around.felled.trees[0].lies).unwrap() as f32 * STEP;
        let heard: Vec<bool> = around.felled.heard.iter().map(|it| it.lands).collect();
        let lying = around.felled.shown(1.0)[0];
        let top = lying.tip * Vec3::Y;
        println!("down after {down:.2} s, it lies at {:.1}° along {top:.2}", angles.last().unwrap().to_degrees());
        assert!((0.25..1.2).contains(&down), "it takes {down} s to fall");
        assert!(angles.windows(2).take_while(|it| it[1] < around.felled.trees[0].lies).all(|it| it[1] >= it[0]), "it tips back before it is down");
        assert!(angles[angles.len() - 30..].iter().all(|it| *it == around.felled.trees[0].lies), "it does not come to rest");
        assert_eq!(heard, [false, true], "it is heard when it is hit and when it comes down");
        assert!((0.0..0.3).contains(&top.y) && vec2(top.x, top.z).normalize().distance(vec2(0.6, -0.8)) < 0.01, "it lies along {top}");
        // The plants are read back as the player moves on: it stays down, and the other one stands.
        around.set_plants(vec2(place.x, place.z) + 40.0, &trees);
        assert_eq!(around.world.colliders.iter().filter(|(_, it)| it.user_data == kind::SAPLING).count(), 1);
        // Far away it is forgotten, and stands again when he comes back.
        around.felled.go_on(place + Vec3::X * 400.0, STEP);
        around.set_plants(vec2(place.x, place.z), &trees);
        assert_eq!(around.world.colliders.iter().filter(|(_, it)| it.user_data == kind::SAPLING).count(), 2);
        assert!(around.felled.shown(1.0).is_empty());
    }
}
