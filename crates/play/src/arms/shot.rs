//! What his bullets meet: a wall, somebody, a car or the sea, and what that does there. They are there at once. What
//! one sees of them is a streak, fire at the muzzle, splinters, and the hole that they leave, and brass that falls
//! beside him.

use std::f32::consts::TAU;

use glam::{Mat4, Quat, Vec3, Vec3Swizzles, vec3};
use rapier3d::prelude::*;
use studio_assets::cars::Class;
use studio_core::Lamp;
use studio_town::mesh::{Kit, Paint, look};
use studio_town::Mesh;

use super::Arm;
use crate::Play;
use crate::crowd::{Limb, Player, Wound, meets};
use crate::land::kind;
use crate::law::shots::{Shot, splinters};
use crate::math::{from_physics, to_physics, way_of};
use crate::traffic::SHOTS;
use crate::water::{Spray, Stuff};

/// So far a bullet goes at most, in metres.
pub(super) const GOES: f32 = 220.0;
/// Up to so far away it does all of its harm, for the weapon with the least reach and for the one with the most. Four
/// times as far away no more than the last share of it is left.
const REACHES: (f32, f32) = (5.0, 45.0);
const FADES: f32 = 0.3;
/// All balls of a shotgun together do so much more harm than its number says, as long as all of them hit. One of them
/// flies where he aims, and the others around it: so far apart at most, in radians, and at least that share of it.
const TOGETHER: f32 = 2.4;
const BURSTS: (f32, f32) = (0.055, 0.5);
/// From further away than this, in metres, they are spent, and it takes one hit more than its number says.
const SPENT: f32 = 35.0;
/// How large the fire at its muzzle is, and the holes that it leaves, compared to those of a pistol.
const ROARS: (f32, f32) = (2.3, 1.6);
/// How likely whoever drives a car that is hit gives it up and runs.
const GIVES_UP: f32 = 0.35;
/// How much of the harm of a bullet is left behind the glass of a car, behind the metal of its sides, and behind
/// its engine or its boot and its seats.
const THROUGH: [f32; 3] = [1.0, 0.75, 0.40];
/// How hard a bullet pushes a car for each point of harm, in newton seconds.
const PUSHES: f32 = 9.0;
/// Where somebody sits on two wheels, for whoever only just hits them: so far above the ground from and to, in metres,
/// how thick, and how bad it is for them, as if a car had hit them at so many metres a second.
const RIDES: (f32, f32, f32, f32) = (0.80, 1.45, 0.20, 9.0);
/// So many holes and so many cases there are at most, and seconds for which a case lies there.
const HOLES: usize = 80;
const CASES: usize = 24;
const LIES: f32 = 25.0;

/// What a bullet meets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Struck {
    Somebody(u32, Limb),
    /// Whoever rides the scooter with that number, or sticks out of that car.
    Seated(u32, Limb),
    /// The body of something on wheels, or of a boat.
    Vehicle(RigidBodyHandle),
    Water,
    /// Anything else, as [`kind`] counts.
    Firm(u128),
}

/// Where it does.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hit {
    pub place: Vec3,
    /// Which way that faces, and how far away it is.
    pub out: Vec3,
    pub far: f32,
    pub what: Struck,
    /// Who sits right behind that, at the wheel of the car with that number: a bullet goes on through glass and
    /// metal as thin as that.
    pub behind: Option<(u32, Limb)>,
}

impl Hit {
    pub(crate) fn is_somebody(&self) -> bool {
        self.behind.is_some() || matches!(self.what, Struck::Somebody(..) | Struck::Seated(..))
    }
}

/// What one still sees of his shots.
#[derive(Default)]
pub(crate) struct Traces {
    shots: Vec<Shot>,
    holes: Vec<Hole>,
    cases: Vec<Case>,
}

/// A hole that a bullet has left: where, which way that faces, how it is turned around that, and how large it is
/// compared to that of a pistol.
struct Hole {
    place: Vec3,
    out: Vec3,
    turn: f32,
    size: f32,
}

/// Brass that falls out of a weapon, or a shell of the shotgun.
struct Case {
    place: Vec3,
    velocity: Vec3,
    turn: Quat,
    spin: Vec3,
    floor: f32,
    shell: bool,
    /// It lies there, and seconds since it has left the weapon.
    lies: bool,
    since: f32,
}

/// Whom the balls of one shot have hit, by their numbers, where the first of them did, and what all of them do together.
type Hits = Vec<(u32, Vec3, Wound)>;

/// One more ball has hit whoever has that number, so many of which are the end of them.
fn adds(all: &mut Hits, number: u32, place: Vec3, (harm, limb, kills): (f32, Limb, u32)) {
    let at = all.iter().position(|it| it.0 == number).unwrap_or_else(|| {
        all.push((number, place, Wound { harm: 0.0, head: false, kills }));
        all.len() - 1
    });
    let sum = &mut all[at].2;
    (sum.harm, sum.head) = (sum.harm + harm * limb.counts(), sum.head || limb == Limb::Head);
}

/// How many hits are the end of somebody who is so far away.
fn kills(arm: Arm, far: f32) -> u32 {
    let facts = arm.facts();
    facts.kills + u32::from(facts.balls > 1 && far > SPENT)
}

/// How far from where he aims the balls of one shot fly apart at most, in radians.
pub(super) fn bursts_of(arm: Arm) -> f32 {
    if arm.facts().balls > 1 { BURSTS.0 } else { 0.0 }
}

/// How much of its harm a bullet still does so far away.
fn fades(arm: Arm, far: f32) -> f32 {
    let all = REACHES.0 + (REACHES.1 - REACHES.0) * arm.facts().range / 10.0;
    1.0 - (1.0 - FADES) * ((far - all) / (3.0 * all)).clamp(0.0, 1.0)
}

/// A way that is so far beside another one, in radians, and that way around it.
fn aside(way: Vec3, round: f32, far: f32) -> Vec3 {
    let side = way.cross(Vec3::Y).normalize_or(Vec3::X);
    (way + (side * round.cos() + side.cross(way) * round.sin()) * far).normalize()
}

impl Play {
    /// What a bullet meets first that flies from there, no further away than that.
    pub(crate) fn strikes(&self, from: Vec3, way: Vec3, longest: f32) -> Option<Hit> {
        let world = &self.around.world;
        // The smooth hull of a car counts, and not the boxes that it is for everything else.
        let is_car = |it: &Collider| it.collision_groups().memberships.intersects(Group::GROUP_5);
        let counts = |_: ColliderHandle, it: &Collider| {
            is_car(it) || it.user_data != kind::PEOPLE && !it.collision_groups().memberships.intersects(Group::GROUP_3)
        };
        let filter = QueryFilter::default().exclude_sensors().predicate(&counts);
        let ray = Ray::new(to_physics(from), to_physics(way));
        let firm = world.query_pipeline_with_filter(filter).cast_ray_and_get_normal(&ray, longest, true);
        let mut hit = firm.map(|(handle, it)| {
            let collider = &world.colliders[handle];
            let what = collider.parent().filter(|_| is_car(collider)).map_or(Struck::Firm(collider.user_data), Struck::Vehicle);
            Hit { place: from + way * it.time_of_impact, out: from_physics(it.normal), far: it.time_of_impact, what, behind: None }
        });
        let ends = |hit: &Option<Hit>| hit.map_or(longest, |it| it.far);
        let closer = |far: f32, out: Vec3, what: Struck| Some(Hit { place: from + way * far, out, far, what, behind: None });
        if let Some(streets) = &self.streets {
            // Whoever sits behind the metal of a car sits no further behind it than a car is long.
            let most = ends(&hit) + 5.0;
            let hired = self.driver_in_the_way(from, way).filter(|it| it.0 < most);
            let seated = streets.seated_in_the_way(from, way, most).into_iter().chain(hired).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((far, key, limb)) = seated {
                match &mut hit {
                    Some(it) if it.far < far => {
                        let same = matches!(it.what, Struck::Vehicle(body) if self.key_of(body) == Some(key));
                        it.behind = same.then_some((key, limb));
                    }
                    _ => hit = closer(far, -way, Struck::Seated(key, limb)).filter(|_| far < longest).or(hit),
                }
            }
            // Only something on two wheels is so narrow.
            for it in self.rolling().iter().filter(|it| it.half.x < 0.6 && it.half.y < 1.3 && streets.is_seated(it.key)) {
                let rod = [RIDES.0, RIDES.1].map(|up| vec3(it.place.x, it.level + up, it.place.y));
                if let Some(far) = meets(from, way, rod, RIDES.2).filter(|far| *far < ends(&hit) && !matches!(hit.map(|it| it.what), Some(Struck::Seated(..)))) {
                    hit = closer(far, -way, Struck::Seated(it.key, Limb::Trunk));
                }
            }
            if let Some((far, number, limb)) = streets.in_the_way(from, way, ends(&hit)) {
                hit = closer(far, -way, Struck::Somebody(number, limb));
            }
        }
        let last = from + way * ends(&hit);
        if let Some(level) = self.around.land.water(last.xz()).filter(|level| last.y < *level && from.y > *level) {
            hit = closer((from.y - level) / -way.y, Vec3::Y, Struck::Water);
        }
        hit
    }

    /// He shoots at a place, from the muzzle that is there, and misses it by so much at most, in radians. The balls of a
    /// shotgun fly apart from there. Returns whether he has hit somebody.
    pub(super) fn shoots(&mut self, arm: Arm, muzzle: Vec3, target: Vec3, strays: f32) -> bool {
        let facts = arm.facts();
        // Whoever stands right in front of a wall cannot shoot through it.
        let chest = self.person.feet + Vec3::Y * 1.42;
        let reach = muzzle - chest;
        let walled = self.strikes(chest, reach.normalize_or(Vec3::Z), reach.length()).is_some_and(|it| !it.is_somebody());
        let from = if walled { chest } else { muzzle };
        let aims = (target - from).normalize_or(way_of(self.person.facing));
        let bursts = facts.balls > 1;
        let harm = if bursts { TOGETHER / facts.balls as f32 } else { 1.0 } * facts.damage;
        let (roars, wide) = if bursts { ROARS } else { (0.85 + 0.07 * facts.damage, 1.0) };
        let (aims, turned) = (self.goes_astray(aims, strays), self.splasher.between(0.0, TAU));
        let player = self.player();
        // All balls that hit the same person count together, and it is another matter if one of them was in the head.
        let (mut people, mut seated) = (Vec::new(), Vec::new());
        let mut first = None;
        for ball in 0..facts.balls {
            let round = turned + (ball as f32 + self.splasher.between(-0.3, 0.3)) * TAU / (facts.balls.max(2) - 1) as f32;
            let far = if ball == 0 { 0.0 } else { BURSTS.0 * self.splasher.between(BURSTS.1, 1.0) };
            let way = aside(aims, round, far);
            let hit = self.strikes(from, way, GOES);
            let to = hit.map_or(from + way * GOES, |it| it.place);
            first = first.or(hit.map(|it| it.place));
            let fire = if ball == 0 { roars } else { 0.0 };
            self.traces.shots.push(Shot { from: muzzle, to, since: 0.0, fire });
            let Some(hit) = hit else { continue };
            let (harm, kills) = (harm * fades(arm, hit.far), kills(arm, hit.far));
            match hit.what {
                Struck::Somebody(number, limb) => adds(&mut people, number, hit.place, (harm, limb, kills)),
                Struck::Seated(key, limb) => adds(&mut seated, key, hit.place, (harm, limb, kills)),
                Struck::Vehicle(body) => {
                    let left = self.is_car_shot(body, &hit, way, harm);
                    if let Some((key, limb)) = hit.behind {
                        adds(&mut seated, key, hit.place, (harm * left, limb, kills));
                    }
                }
                Struck::Water => self.splashes(hit.place, harm),
                Struck::Firm(what) => {
                    splinters(&mut self.splasher, hit.place + 0.02 * hit.out, hit.out, [kind::POST, kind::LOOSE].contains(&what));
                    if what != kind::LOOSE {
                        self.traces.holes.push(Hole { place: hit.place, out: hit.out, turn: self.splasher.between(0.0, TAU), size: wide });
                    }
                }
            }
        }
        let surplus = self.traces.holes.len().saturating_sub(HOLES);
        self.traces.holes.drain(..surplus);
        let hits = !people.is_empty() || !seated.is_empty();
        if let Some(hearing) = &mut self.hearing {
            hearing.shot(muzzle, bursts);
        }
        self.smokes(muzzle, aims, bursts);
        let at = first.unwrap_or(target);
        if let Some(streets) = &mut self.streets {
            // Whoever runs does not call anybody any more.
            streets.sees_him_fire(&self.around, &player);
            for (number, place, wound) in people {
                streets.is_shot(&mut self.around, number, (place, aims), wound, &player);
            }
            streets.hears_shots(&self.around, muzzle, at);
        }
        for (key, _, wound) in seated {
            self.shoots_at_the_wheel(key, aims, wound, &player);
        }
        self.dealer_hears(at);
        self.scares_drivers(muzzle, SHOTS);
        hits
    }

    /// A way that is a little beside another one.
    fn goes_astray(&mut self, way: Vec3, strays: f32) -> Vec3 {
        aside(way, self.splasher.between(0.0, TAU), strays * self.splasher.luck().sqrt())
    }

    /// What hangs in front of the muzzle after a shot: a little smoke, or a cloud of it after that of a shotgun.
    fn smokes(&mut self, muzzle: Vec3, way: Vec3, bursts: bool) {
        let (puffs, size, fast) = if bursts { (10, 0.15, 6.0) } else { (3, 0.06, 2.5) };
        for _ in 0..puffs {
            let aside = Vec3::from_array(std::array::from_fn(|_| self.splasher.between(-0.2, 0.2)));
            let velocity = (way + aside) * fast * self.splasher.between(0.15, 1.0);
            let (size, lasts) = (size * self.splasher.between(0.7, 1.4), self.splasher.between(0.35, 0.95));
            self.splasher.thrown.push(Spray { stuff: Stuff::Dust, place: muzzle + way * 0.04, velocity, size, lasts, level: f32::MIN, fine: 0.0 });
        }
    }

    /// The number of the car with that body.
    fn key_of(&self, body: RigidBodyHandle) -> Option<u32> {
        self.cars.iter().find(|it| it.body == body).map(|it| it.key).or_else(|| self.traffic.as_ref()?.key_of(body))
    }

    /// A bullet hits a car. One of the traffic is a car like all others from now on. Returns how much of its harm is
    /// left behind the metal or the glass that it has gone through.
    fn is_car_shot(&mut self, body: RigidBodyHandle, hit: &Hit, way: Vec3, harm: f32) -> f32 {
        let gives_up = self.splasher.luck() < GIVES_UP;
        let traffic = &mut self.traffic;
        let known = self.cars.iter().position(|it| it.body == body);
        let index = known.or_else(|| {
            self.cars.push(traffic.as_mut()?.is_shot(&mut self.around, body, gives_up)?);
            Some(self.cars.len() - 1)
        });
        let Some(index) = index else { return 0.0 };
        let car = &mut self.cars[index];
        let (place, turn) = car.now;
        let (at, comes) = (turn.inverse() * (hit.place - place), turn.inverse() * way);
        let through = car.damage.pierce(at, comes, harm);
        // Along the car there is an engine in the way, or a boot and two rows of seats.
        let left = if through { THROUGH[0] } else if comes.z.abs() < 0.8 { THROUGH[1] } else { THROUGH[2] };
        if through || known.is_some() && gives_up {
            traffic.iter_mut().for_each(|it| it.gives_up(car.key));
        }
        self.police.feels(car.key);
        if let Some(body) = self.around.world.bodies.get_mut(car.body) {
            body.apply_impulse_at_point(to_physics(way * harm * PUSHES), to_physics(hit.place), true);
        }
        if !through {
            splinters(&mut self.splasher, hit.place + 0.02 * hit.out, hit.out, true);
        }
        left
    }

    /// Whoever sits at the wheel of the car with that number or rides that scooter is hit like that. On two wheels they fall
    /// off. In a car whoever is dead sinks down where they sit, and it rolls on without them. Whoever still can stops,
    /// gets out and runs.
    fn shoots_at_the_wheel(&mut self, key: u32, way: Vec3, wound: Wound, player: &Player) {
        if let Some(car) = self.traffic.as_mut().and_then(|it| it.hand_out(&mut self.around, key)) {
            self.cars.push(car);
        }
        self.hands_over_driver(key);
        let Some(streets) = &mut self.streets else { return };
        let Some(dead) = streets.is_shot_at_the_wheel(&self.around, key, wound, player) else { return };
        let Some(index) = self.cars.iter().position(|it| it.key == key) else { return };
        if self.cars[index].kind.class == Class::Scooter {
            return self.throws_rider(index, (way * 2.2 + Vec3::Y * 0.6, Vec3::Y.cross(way) * 1.5), RIDES.3);
        }
        self.police.feels(key);
        if let Some(traffic) = &mut self.traffic {
            if dead { traffic.dies_at_the_wheel(key) } else { traffic.gives_up(key) }
        }
        if dead {
            // Nobody gets out of it any more.
            self.exits.retain(|it| it.key != key || it.is_empty());
        }
    }

    /// A bullet goes into the water there.
    fn splashes(&mut self, at: Vec3, harm: f32) {
        for _ in 0..7 {
            let aside = vec3(self.splasher.between(-0.5, 0.5), 0.0, self.splasher.between(-0.5, 0.5));
            let velocity = aside + Vec3::Y * self.splasher.between(1.5, 3.0 + 0.2 * harm);
            let (size, lasts) = (self.splasher.between(0.03, 0.09), 2.0 * velocity.y / 9.81);
            self.splasher.thrown.push(Spray { stuff: Stuff::Water, place: at, velocity, size, lasts, level: at.y, fine: 0.0 });
        }
    }

    /// A case falls out of a weapon that is there, or the empty ones of a revolver.
    pub(super) fn drops_case(&mut self, arm: Arm, weapon: Mat4) {
        let own = self.person.velocity;
        let (count, out, fast) = match arm {
            Arm::Kancil => (arm.facts().holds, vec3(0.045, 0.030, -0.030), vec3(0.2, -0.3, -0.7)),
            Arm::Banteng => (1, vec3(-0.020, 0.012, -0.120), vec3(-1.9, 1.0, -0.2)),
            _ => (1, vec3(-0.012, 0.074, 0.020), vec3(-2.1, 1.5, -0.5)),
        };
        let place = weapon.transform_point3(out);
        let Some(floor) = self.surface_below(place).map(|it| it.y) else { return };
        for _ in 0..count {
            let mut wild = |far: f32| Vec3::from_array(std::array::from_fn(|_| self.splasher.between(-far, far)));
            let velocity = own + weapon.transform_vector3(fast) + wild(0.35);
            let (spin, turn) = (wild(24.0), weapon.to_scale_rotation_translation().1);
            self.traces.cases.push(Case { place: place + wild(0.008), velocity, turn, spin, floor, shell: arm == Arm::Banteng, lies: false, since: 0.0 });
        }
        let surplus = self.traces.cases.len().saturating_sub(CASES);
        self.traces.cases.drain(..surplus);
    }

    /// Lets all of that go on, once a frame.
    pub(crate) fn tend_traces(&mut self, seconds: f32) {
        let traces = &mut self.traces;
        traces.shots.iter_mut().for_each(|it| it.since += seconds);
        traces.shots.retain(|it| !it.is_over());
        traces.cases.retain(|it| it.since < LIES);
        let mut falls = None;
        for it in &mut traces.cases {
            it.since += seconds;
            if !it.lies && it.goes_on(seconds.min(0.05)) {
                falls = Some((it.place, it.shell));
            }
        }
        if let Some((place, shell)) = falls {
            self.hears_case(place, shell);
        }
    }

    pub(crate) fn show_traces(&self, mesh: &mut Mesh) {
        let eye = self.view().eye;
        self.traces.shots.iter().for_each(|it| it.show(mesh, eye));
        let mut kit = Kit::in_the_world(mesh);
        for it in self.traces.holes.iter().filter(|it| it.place.distance(eye) < 45.0) {
            it.show(&mut kit);
        }
        for it in self.traces.cases.iter().filter(|it| it.place.distance(eye) < 12.0) {
            round(&mut kit, it.place, it.turn * Vec3::Z, it.shell);
        }
    }

    /// The light of the fire at the muzzle.
    pub(crate) fn trace_lights(&self) -> impl Iterator<Item = Lamp> {
        self.traces.shots.iter().filter_map(Shot::light)
    }
}

const BRASS: Paint = Paint::new(look::PAINT, [184, 142, 62]).aged(0.0).with([210, 0, 0]);
const SHELL: Paint = Paint::new(look::PAINT, [150, 28, 24]).aged(0.0).with([120, 0, 0]);
const HOLE: Paint = Paint::new(look::PAINT, [17, 16, 15]).aged(0.0).with([10, 0, 0]);
const CHIPPED: Paint = Paint::new(look::PAINT, [92, 86, 78]).aged(0.0).with([10, 0, 0]);

/// The case of a round with its middle there, along that way: of a shotgun or of a pistol.
fn round(kit: &mut Kit<'_>, place: Vec3, way: Vec3, shell: bool) {
    let (long, wide, paint) = if shell { (0.029, 0.0185, SHELL) } else { (0.0095, 0.0088, BRASS) };
    kit.beam(place - way * long, place + way * long, wide, wide, paint);
}

/// A shell between his fingers.
pub(super) fn show_shell(mesh: &mut Mesh, place: Vec3, way: Vec3) {
    round(&mut Kit::in_the_world(mesh), place, way, true);
}

impl Hole {
    /// Draws it a little above what it is in: what has chipped off around it, and the hole.
    fn show(&self, kit: &mut Kit<'_>) {
        let side = self.out.any_orthonormal_vector();
        let up = self.out.cross(side);
        for (wide, above, uneven, paint) in [(0.024 * self.size, 0.004, 0.45, CHIPPED), (0.010 * self.size, 0.0055, 0.15, HOLE)] {
            let rim = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0].map(|corner: f32| {
                let round = self.turn + corner * TAU / 7.0;
                let far = wide * (1.0 - uneven * (0.5 + 0.5 * (3.7 * corner + 9.0 * self.turn).sin()));
                self.place + self.out * above + (side * round.cos() + up * round.sin()) * far
            });
            kit.fan(&rim, self.out, 1.0, paint);
        }
    }
}

impl Case {
    /// Falls on for so many seconds. Returns whether it touches the ground for the first time.
    fn goes_on(&mut self, seconds: f32) -> bool {
        self.velocity.y -= 9.81 * seconds;
        self.place += self.velocity * seconds;
        self.turn = (Quat::from_scaled_axis(self.spin * seconds) * self.turn).normalize();
        let thick = if self.shell { 0.010 } else { 0.005 };
        if self.place.y > self.floor + thick || self.velocity.y > 0.0 {
            return false;
        }
        self.place.y = self.floor + thick;
        let first = self.velocity.y < -1.6;
        self.velocity *= vec3(0.55, -0.34, 0.55);
        self.spin *= 0.5;
        if self.velocity.y < 0.35 {
            // It comes to rest on its side.
            let along = (self.turn * Vec3::Z).with_y(0.0).normalize_or(Vec3::X);
            (self.turn, self.lies) = (Quat::from_rotation_arc(Vec3::Z, along), true);
        }
        first
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bullet_does_less_harm_far_away() {
        for arm in Arm::ALL {
            assert_eq!(fades(arm, 3.0), 1.0);
            assert!((fades(arm, GOES) - FADES).abs() < 1e-6 && fades(arm, 40.0) < 1.0, "{arm:?}");
        }
        assert!(fades(Arm::Badak, 40.0) > fades(Arm::Banteng, 40.0));
        assert!(kills(Arm::Banteng, 30.0) == 1 && kills(Arm::Banteng, 60.0) == 2 && kills(Arm::Cakar, GOES) == 2);
    }

    #[test]
    fn a_way_beside_another_one_is_as_far_beside_it_as_it_says() {
        for way in [Vec3::Z, vec3(0.3, -0.8, 0.5).normalize(), Vec3::Y] {
            for round in [0.0, 1.3, 4.0] {
                assert!((aside(way, round, 0.05).angle_between(way) - 0.05).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn a_case_bounces_and_then_lies_on_the_ground() {
        let turn = Quat::from_rotation_x(0.8);
        let mut case = Case { place: Vec3::Y * 1.5, velocity: vec3(2.0, 1.5, 0.0), turn, spin: vec3(9.0, 4.0, 0.0), floor: 0.2, shell: false, lies: false, since: 0.0 };
        let mut rings = 0;
        for _ in 0..400 {
            if case.lies {
                break;
            }
            rings += usize::from(case.goes_on(0.01));
        }
        assert!(case.lies && (1..=3).contains(&rings), "it rang {rings} times");
        assert!((case.place.y - 0.205).abs() < 1e-4 && (case.turn * Vec3::Z).y.abs() < 1e-4);
    }
}
