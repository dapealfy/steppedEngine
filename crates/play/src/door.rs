//! Getting in and out. Approach on foot, then share one clock between the
//! player's limbs, the hinged panel, its glass and the change of camera. Scooters and
//! boats have no door: one gets on beside them, and off wherever there is room to stand.
//! That clock stops while something else has to be done first: [`theft`] and [`lift`]. Out of what
//! goes fast he jumps: [`leap`].

mod leap;
mod lift;
mod retake;
mod theft;
mod trial;

use glam::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::prelude::{Cuboid, QueryFilter};
use studio_assets::cars::{Class, Part, PartPose, Role};

use crate::car::Car;
use crate::damage::Hold;
use crate::kinds::STANDS;
use crate::math::{pose, to_physics};
use crate::{Play, STEP, WALK};
pub(crate) use lift::{Heave, Lift};
pub(crate) use retake::Retakes;
pub(crate) use theft::{Haul, Shove, Theft};

const SECONDS: f32 = 2.15;
/// The same for a scooter and for a boat.
const MOUNTS: f32 = 1.3;
const CLIMBS: f32 = 2.1;
/// On the way there he gives up after so many seconds without getting any closer.
const PATIENCE: f32 = 1.1;
/// On the deck of a boat he looks for the way to the helm again after so many seconds.
const LOOKS: f32 = 0.2;
/// Whoever has jumped down or climbed over something stands firmly after so many seconds.
const STEADY: f32 = 0.3;
/// How far from the rim of a boat one still gets hold of it, in metres.
const REACH: f32 = 1.7;
/// Seconds that it takes to let go of a helm at which one stands, or to get up from one, and more for
/// every metre to where he stands then.
const LETS_GO: [f32; 3] = [0.38, 0.8, 0.45];
const OPEN: f32 = 1.12;
const STOPPED: f32 = 0.45;
/// He has come to rest at a door once he goes no faster than this, in metres a second. Only then
/// he reaches for it: whoever was caught in the middle of a stride had a foot in the air.
const RESTS: f32 = 0.35;
/// Whoever has got out of a car or off a scooter still stands turned to it so far, in radians: as
/// his feet stood while he shut the door or let go of the handle, so that they need not turn on
/// the road. Matches `STANCE` in body/seat.rs and how `Body::rider` stands beside a scooter.
const TURNED: [f32; 2] = [0.62, 0.55];

pub(crate) fn ease(start: f32, end: f32, at: f32) -> f32 {
    let t = ((at - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What takes its own time on the way in, while the rest of it waits.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Pause {
    /// Somebody else sits there, and is dragged out or pushed off.
    Robs(Theft),
    /// A scooter lies on the road, and is put back on its wheels.
    Lifts(Lift),
}

#[derive(Clone)]
pub(crate) struct Boarding {
    // Traffic can remove cars earlier in the list during a step.
    pub key: u32,
    entering: bool,
    pub camera_in_car: bool,
    /// The door, if there is one.
    pub part: Option<usize>,
    pub side: f32,
    /// In the car's frame, on the ground just behind the trailing edge.
    pub outside: Vec3,
    route: Vec<Vec3>,
    waited: f32,
    /// How close he has come to the next place on the way, and for how long he has not come
    /// closer.
    closest: f32,
    stuck: f32,
    /// Which way the player held when he began to go there. Another way calls him back.
    held: Vec2,
    elapsed: Option<f32>,
    /// How long all of it takes, apart from what has to be done first.
    seconds: f32,
    pause: Option<Pause>,
    /// He jumps out of it while it goes on.
    pub leaps: bool,
    /// Only between the helm of a boat and the deck beside it, however fast it goes.
    pub deck: bool,
    /// In so many seconds he looks again how he gets there over the deck.
    looks: f32,
    /// He stands on top of the car and has to come down from it first.
    above: bool,
    /// He has just come down from somewhere, and stands firmly in so many seconds.
    lands: f32,
}

impl Boarding {
    fn new(car: &Car, entering: bool, part: Option<usize>, outside: Vec3) -> Self {
        let seconds = match car.kind.class {
            Class::Car | Class::Aircraft => SECONDS,
            Class::Scooter => MOUNTS,
            Class::Boat => CLIMBS,
        };
        let side = if outside.x < 0.0 { -1.0 } else { 1.0 };
        Self {
            key: car.key,
            entering,
            camera_in_car: !entering,
            part,
            side,
            outside,
            route: Vec::new(),
            waited: 0.0,
            closest: f32::MAX,
            stuck: 0.0,
            held: Vec2::ZERO,
            elapsed: None,
            seconds,
            pause: None,
            leaps: false,
            deck: false,
            looks: 0.0,
            above: false,
            lands: 0.0,
        }
    }

    /// Whoever stands on top of the car gets off it at the side of that door, right where he is.
    fn comes_down(&mut self, car: &Car, feet: Vec3) {
        let own = car.now.1.inverse() * (feet - car.now.0);
        self.route = vec![vec3(self.side * (car.kind.body.x + 1.0), 0.0, own.z)];
        self.above = true;
    }

    /// Between the helm of a boat and a place on its deck.
    pub fn on_deck(car: &Car, entering: bool, place: Vec3) -> Self {
        let [hips, feet] = car.kind.seat;
        let far = vec2(place.x - feet.x, place.z - feet.z).length();
        let up = if hips.y - feet.y < STANDS { LETS_GO[1] } else { LETS_GO[0] };
        Self { seconds: up + LETS_GO[2] * far, deck: true, ..Self::new(car, entering, None, place) }
    }

    pub fn active(&self) -> bool {
        self.elapsed.is_some()
    }

    pub fn enters(&self) -> bool {
        self.entering
    }

    /// Zero on foot, one at the wheel. Run the choreography backwards on exit.
    pub fn phase(&self, share: f32) -> f32 {
        let [begins, lasts] = self.waits();
        let time = self.elapsed.unwrap_or(0.0) + (share - 1.0) * STEP;
        if self.leaps {
            return self.leaps_at(time.max(0.0));
        }
        let time = if time > begins { (time - lasts).max(begins) } else { time };
        let t = (time / self.seconds).clamp(0.0, 1.0);
        if self.entering { t } else { 1.0 - t }
    }

    /// After how many seconds the way in stops for something else, and for how many.
    fn waits(&self) -> [f32; 2] {
        match &self.pause {
            Some(Pause::Robs(it)) => it.waits(self.seconds),
            Some(Pause::Lifts(_)) => [0.0, Lift::LASTS],
            None => [f32::MAX, 0.0],
        }
    }

    /// For how many seconds he has been about what has to be done first. Below zero he is not
    /// there yet.
    fn paused(&self, share: f32) -> Option<f32> {
        self.pause.as_ref().and(self.elapsed).map(|it| it + (share - 1.0) * STEP - self.waits()[0])
    }

    pub fn panel(&self, car: &Car, part: usize, phase: f32) -> Mat4 {
        if car.damage.states[part].hold != Hold::Firm {
            return car.damage.moved(part);
        }
        let open = if self.leaps { Self::flung(phase) } else { ease(0.14, 0.36, phase) * (1.0 - ease(0.78, 0.955, phase)) };
        car.damage.door(part, OPEN * open)
    }

    /// Never change a crash's hinge state, or put a detached part back on.
    pub fn swing(&self, car: &Car, parts: &mut [Option<PartPose>], share: f32) {
        let Some(part) = self.part.filter(|&it| car.damage.states[it].hold == Hold::Firm) else { return };
        let panel = self.panel(car, part, self.phase(share));
        for (i, pose) in parts.iter_mut().enumerate() {
            if (i == part || usize::from(car.damage.parts[i].on) == part)
                && let Some(pose) = pose
            {
                pose.moved = panel * pose.moved;
            }
        }
    }

    /// What its places are counted from: the car, or a scooter as it will stand there.
    fn frame(&self, car: &Car) -> (Vec3, Quat) {
        if let Some(Pause::Lifts(it)) = &self.pause { it.stands() } else { car.now }
    }

    fn world(&self, car: &Car) -> Vec3 {
        let (place, turn) = self.frame(car);
        place + turn * self.outside
    }

    /// Which way he looks once he is out of it or off it.
    fn faces(&self, car: &Car) -> f32 {
        let turned = match car.kind.class {
            Class::Car | Class::Aircraft => TURNED[0],
            Class::Scooter => TURNED[1],
            Class::Boat => 0.0,
        };
        car.heading() + self.side * turned
    }

    /// On the far side, go around the nearest end instead of crossing the bonnet.
    fn approach(&mut self, car: &Car, feet: Vec3) {
        let (place, turn) = self.frame(car);
        let at = turn.inverse() * (feet - place);
        let stop = self.stop();
        let width = (car.kind.body.x + 0.66).max(stop.x.abs());
        // Nobody gets through below the tail of a helicopter.
        let flies = car.kind.class == Class::Aircraft;
        if at.x * self.side < car.kind.body.x && (at.z.abs() < car.kind.body.z + 0.5 || flies && at.z < 0.0) {
            let end = (car.kind.body.z + 0.7).copysign(if flies { 1.0 } else { at.z });
            self.route.push(vec3(width * self.side, stop.y, end));
            if at.z.abs() < car.kind.body.z && at.x * self.side < 0.0 {
                self.route.push(vec3(-width * self.side, stop.y, end));
            }
        } else if at.x * self.side < car.kind.body.x {
            self.route.push(vec3(width * self.side, stop.y, at.z));
        }
    }

    /// The way over the deck to the helm, around whatever stands there.
    fn looks_around(&mut self, car: &Car, feet: Vec3, most: f32) {
        self.looks -= STEP;
        if self.looks > 0.0 {
            return;
        }
        self.looks = LOOKS;
        let own = car.now.1.inverse() * (feet - car.now.0);
        let way = car.relief.way(vec2(own.x, own.z), vec2(self.outside.x, self.outside.z), most);
        self.route = way.into_iter().map(|it| vec3(it.x, self.outside.y, it.y)).collect();
    }

    /// How far it still is to the next place on the way, and to the last one.
    fn left(&self, car: &Car, feet: Vec3) -> (f32, f32) {
        let next = self.toward(car, feet).length();
        let all = std::iter::once(self.stop()).chain(self.route.iter().copied());
        let all: Vec<Vec3> = all.collect();
        (next, next + all.windows(2).map(|it| vec2(it[0].x - it[1].x, it[0].z - it[1].z).length()).sum::<f32>())
    }

    fn toward(&self, car: &Car, feet: Vec3) -> Vec2 {
        let target = self.route.last().copied().unwrap_or(self.stop());
        let (place, turn) = self.frame(car);
        let to = place + turn * target - feet;
        vec2(to.x, to.z)
    }
}

impl Play {
    /// Test the sweep of the panel before turning the handle. Standing clear
    /// of a wall behind the latch doesn't mean the door can swing past it.
    fn can_open(&self, car: &Car, part: usize) -> bool {
        if car.damage.states[part].hold != Hold::Firm {
            return true;
        }
        let panel = car.damage.parts[part];
        let half = 0.5 * (panel.high - panel.low);
        let shape = Cuboid::new(to_physics(half.max(vec3(0.11, 0.0, 0.0))));
        let filter = QueryFilter::default().exclude_rigid_body(car.body).exclude_sensors();
        let queries = self.around.world.query_pipeline_with_filter(filter);
        let (place, turn) = car.now;
        (1..=6).all(|sample| {
            let moved = car.damage.door(part, OPEN * sample as f32 / 6.0);
            let at = place + turn * moved.transform_point3(panel.middle());
            let facing = turn * glam::Quat::from_mat4(&moved);
            queries.intersect_shape(pose(at, facing), &shape).next().is_none()
        })
    }

    /// The door at one side of a car that is furthest ahead.
    fn front_door(car: &Car, side: f32) -> Option<(usize, &Part)> {
        let doors = car.damage.parts.iter().enumerate().filter(|(_, it)| it.role == Role::Door && it.middle().x * side > 0.0);
        doors.max_by(|a, b| a.1.high.z.total_cmp(&b.1.high.z))
    }

    /// Choose a front door with room to stand. Prefer the driver's side.
    fn doorway(&self, car: &Car, entering: bool) -> Option<Boarding> {
        match car.kind.class {
            Class::Car | Class::Aircraft => {}
            Class::Scooter => return self.beside_scooter(car, entering),
            Class::Boat => return self.beside_boat(car, entering),
        }
        // Outside of the skids of a helicopter.
        let aside = if car.kind.class == Class::Aircraft { 0.60 } else { 0.48 };
        for side in [-1.0, 1.0] {
            let Some((part, panel)) = Self::front_door(car, side) else { continue };
            if !self.can_open(car, part) {
                continue;
            }
            let spot = vec3(side * (car.kind.body.x + aside), 0.0, panel.low.z - 0.12);
            let (place, turn) = car.now;
            let Some(feet) = self.free_spot(place + turn * spot, car.body) else { continue };
            let outside = turn.inverse() * (feet - place);
            let mut door = Boarding::new(car, entering, Some(part), outside);
            if entering {
                door.approach(car, self.person.feet);
            }
            return Some(door);
        }
        None
    }

    /// One gets onto a scooter from the side where one stands, and off to its left, where its
    /// stand is, if there is room. If it lies on the road, it is picked up from the side to which
    /// it has fallen.
    fn beside_scooter(&self, car: &Car, entering: bool) -> Option<Boarding> {
        let lies = self.picks_up(car).filter(|_| entering);
        let (place, turn) = lies.map_or(car.now, |it| it.0.stands());
        let own = turn.inverse() * (self.person.feet - place);
        let near = if entering && own.x < -0.5 * car.kind.body.x { -1.0 } else { 1.0 };
        let first = lies.map_or(near, |it| it.1);
        [first, -first].into_iter().find_map(|side| {
            // So far beside it that the leg next to it is not in its side.
            let spot = vec3(side * (car.kind.body.x + 0.30), 0.0, car.kind.seat[0].z + 0.18);
            let feet = self.free_spot(place + turn * spot, car.body)?;
            let mut it = Boarding::new(car, entering, None, turn.inverse() * (feet - place));
            if let Some((lift, _)) = lies {
                self.bends_down(car, lift, &mut it)?;
            }
            if entering {
                it.approach(car, self.person.feet);
            }
            Some(it)
        })
    }

    /// Into a boat from wherever one has got hold of it, and out of it where it is not too
    /// deep, close to the helm.
    fn beside_boat(&self, car: &Car, entering: bool) -> Option<Boarding> {
        let (place, turn) = car.now;
        let own = |feet: Vec3| Boarding::new(car, entering, None, turn.inverse() * (feet - place));
        if entering {
            return Some(own(self.person.feet));
        }
        let helm = car.kind.seat[0];
        let far = |feet: Vec3| {
            let to = turn.inverse() * (feet - place) - helm;
            vec2(to.x, to.z).length()
        };
        let best = self.places_beside(car).into_iter().filter(|it| far(*it) < 2.3).min_by(|a, b| {
            let cost = |feet: Vec3| {
                let level = self.around.land.water_around(feet).unwrap_or(feet.y);
                // Not over the motor at its side, if there is one.
                let tiller = turn.inverse() * (feet - place) * car.kind.fork;
                level - feet.y + 0.4 * far(feet) + if tiller.x > 0.0 { 0.5 } else { 0.0 }
            };
            cost(*a).total_cmp(&cost(*b))
        });
        best.map(own)
    }

    /// Where one can stand around a boat.
    fn places_beside(&self, car: &Car) -> Vec<Vec3> {
        const ASIDE: f32 = 0.42;
        let (place, turn) = car.now;
        let (half, helm) = (car.kind.body, car.kind.seat[0].z);
        let mut spots = vec![vec3(0.0, 0.0, -half.z - ASIDE), vec3(0.0, 0.0, half.z + ASIDE)];
        for z in [helm, helm + 0.9, helm - 0.9, 0.5 * half.z, 0.85 * half.z] {
            let z = z.clamp(-0.92 * half.z, 0.92 * half.z);
            spots.extend([1.0, -1.0].map(|side| vec3(side * (half.x + ASIDE), 0.0, z)));
        }
        spots.into_iter().filter_map(|it| self.free_spot(place + turn * it, car.body)).collect()
    }

    /// The closest car, scooter or boat of those that somebody on foot can get hold of.
    pub(super) fn within_reach(&self) -> Option<usize> {
        let feet = self.person.feet;
        let away = |car: &Car| {
            let (place, turn) = car.now;
            let far = place.distance(feet + Vec3::Y * 0.5);
            match car.kind.class {
                Class::Car => Some(far).filter(|it| *it < 3.6),
                Class::Scooter => Some(far).filter(|it| *it < 2.8),
                Class::Boat => {
                    let own = turn.inverse() * (feet - place);
                    let out = (vec2(own.x, own.z).abs() - vec2(car.kind.body.x, car.kind.body.z)).max(Vec2::ZERO).length();
                    (out < REACH && own.y.abs() < 2.6).then_some(1.0 + out)
                }
                // From where its blades end, but not from below its tail.
                Class::Aircraft => {
                    let own = turn.inverse() * (feet - place);
                    let out = (vec2(own.x, own.z).abs() - vec2(car.kind.body.x, car.kind.body.z)).max(Vec2::ZERO).length();
                    (out < 4.2 && own.y.abs() < 2.6 && !car.is_airborne()).then_some(1.0 + out)
                }
            }
        };
        let near = self.cars.iter().enumerate().filter(|it| !it.1.locked).filter_map(|(index, car)| Some((index, away(car)?)));
        near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|it| it.0)
    }

    pub(super) fn get_in_or_out(&mut self) {
        if self.boarding.is_some() {
            return;
        }
        if let Some(index) = self.driving {
            let car = &self.cars[index];
            // On a boat he only lets the helm go, and stands there.
            if let Some(door) = self.at_the_helm(car, false) {
                self.boarding = Some(door);
                return;
            }
            if self.is_fast(car) {
                return self.leap_out(index);
            }
            self.boarding = self.doorway(car, false);
            if self.boarding.is_none() && car.kind.class == Class::Boat {
                // Over the bow, if it is on the beach.
                let ground = |it: &Vec3| self.around.land.water_around(*it).unwrap_or(it.y) - it.y;
                let beside = self.places_beside(car).into_iter().min_by(|a, b| ground(a).total_cmp(&ground(b)));
                if let Some(feet) = beside.filter(|_| car.speed.abs() < 1.5) {
                    let heading = car.heading();
                    self.person.put(feet, heading);
                    self.driving = None;
                }
                return;
            }
            let beside = car.now.0 + car.now.1 * Vec3::X * (car.kind.body.x + 0.6);
            // A helicopter can come down on water without going under.
            let afloat = car.kind.class == Class::Aircraft && self.afloat_beside(beside).is_some();
            if self.boarding.is_none() && (car.soaked.share() > 0.2 || afloat) {
                // Out of a car that has gone under he swims, beside it. Without water around
                // it he is back where he was dry last.
                let feet = self.afloat_beside(beside).unwrap_or(self.dry + Vec3::Y * 0.05);
                self.person.put(feet, car.heading());
                self.driving = None;
            }
            return;
        }
        let feet = self.person.feet;
        if let Some(door) = self.stands_on().filter(|it| !it.locked).and_then(|it| self.at_the_helm(it, true)) {
            self.boarding = Some(door);
            return;
        }
        let index = if let Some(index) = self.within_reach() {
            index
        } else if let Some(car) = self.traffic.as_mut().and_then(|it| it.give_away(&mut self.around, feet)) {
            self.cars.push(car);
            self.cars.len() - 1
        } else {
            return;
        };
        let car = &self.cars[index];
        let Some(mut door) = self.doorway(car, true) else { return };
        if self.is_on() == Some(car.key) {
            door.comes_down(car, feet);
        }
        if door.pause.is_none() && self.traffic.as_ref().is_some_and(|it| it.has_driver(car)) {
            door.pause = Some(Pause::Robs(Theft::of(car.kind.class)));
        }
        self.boarding = Some(door);
    }

    /// Whether he has to jump to get down from a car: over the wall of a bed, right before he is there.
    pub(super) fn hops_down(&self) -> bool {
        let Some(door) = self.boarding.as_ref().filter(|it| it.above && self.person.grounded) else { return false };
        let Some(car) = self.cars.iter().find(|it| it.key == door.key) else { return false };
        let feet = self.person.feet;
        let way = door.toward(car, feet).normalize_or_zero();
        let blocks = |far: f32| crate::deck::top(car, feet + far * vec3(way.x, 0.0, way.y)).is_some_and(|it| it > feet.y + self.person.gets_over());
        door.stuck > 0.25 || self.person.velocity.length() > 0.8 && [0.5, 0.6, 0.7].into_iter().any(blocks)
    }

    /// Which way he has to get over something on the deck that he can't step onto, on his way to the
    /// helm.
    pub(super) fn gets_over_it(&self) -> Option<Vec2> {
        let door = self.boarding.as_ref().filter(|it| it.deck && it.entering && !it.active())?;
        let car = self.stands_on().filter(|_| self.person.grounded)?;
        let feet = self.person.feet;
        let to = door.toward(car, feet);
        let way = to.normalize_or_zero();
        let blocks = |far: f32| crate::deck::top(car, feet + far * vec3(way.x, 0.0, way.y)).is_some_and(|it| it > feet.y + self.person.gets_over());
        let close = [0.15, 0.25, 0.35].into_iter().filter(|it| *it < to.length() + 0.1).any(blocks);
        (close && door.stuck > 0.05 || door.stuck > 1.2).then_some(way * WALK)
    }

    /// Whoever wants to go somewhere else meanwhile does not get in.
    pub(super) fn thinks_better(&mut self, go: Vec2) {
        let Some(door) = self.boarding.as_mut().filter(|it| it.entering && !it.active()) else { return };
        if door.waited == 0.0 {
            door.held = go;
        } else if go.length() < 0.3 {
            door.held = Vec2::ZERO;
        } else if go.length() > 0.5 && go.normalize().dot(door.held.normalize_or_zero()) < 0.5 {
            self.boarding = None;
        }
    }

    pub(super) fn approach_car(&self) -> Option<Vec2> {
        let door = self.boarding.as_ref()?;
        let car = self.cars.iter().find(|car| car.key == door.key)?;
        let to = door.toward(car, self.person.feet);
        if door.route.is_empty() && to.length() < 0.32 {
            return Some(Vec2::ZERO);
        }
        Some(to.normalize_or_zero() * WALK)
    }

    pub(super) fn board(&mut self) {
        let Some(mut door) = self.boarding.take() else { return };
        let Some(index) = self.cars.iter().position(|car| car.key == door.key) else { return };
        let car = &self.cars[index];
        if let Some(elapsed) = &mut door.elapsed {
            *elapsed += STEP;
            let elapsed = *elapsed;
            if door.leaps && elapsed >= door.seconds {
                return self.jump_out(door, index);
            }
            if elapsed >= door.seconds + door.waits()[1] + STEP {
                if door.entering {
                    self.driving = Some(index);
                    self.deck = None;
                    self.person.dry = false;
                } else if door.deck {
                    self.driving = None;
                } else if let Some(feet) = self.free_spot(door.world(car) + Vec3::Y * car.kind.ride(), car.body) {
                    self.person.put(feet, door.faces(car));
                    self.driving = None;
                }
                return;
            }
            self.rob(&mut door, index);
            self.heave(&mut door, index);
        } else if self.is_climbing() {
            // Over something that was in his way.
            (door.looks, door.closest, door.stuck) = (0.0, f32::MAX, 0.0);
        } else {
            door.waited += STEP;
            if door.deck && door.entering {
                if self.deck.is_none() {
                    // He has gone overboard.
                    return;
                }
                door.looks_around(car, self.person.feet, self.person.gets_over());
            }
            if door.above && self.deck.is_none() && self.person.grounded {
                // From down there he goes around it like everybody else.
                door.above = false;
                door.route.clear();
                door.approach(car, self.person.feet);
                (door.closest, door.stuck) = (f32::MAX, 0.0);
            }
            door.lands = if self.person.grounded && self.climb.is_none() { door.lands - STEP } else { STEADY };
            let (near, left) = door.left(car, self.person.feet);
            // Whoever is there and only has to come to rest is not stuck: he may have gone past it once.
            let nears = left < door.closest - 0.02;
            door.stuck = if nears || left < 0.32 { 0.0 } else { door.stuck + STEP };
            if nears {
                door.closest = left;
            }
            let [most, patience] = if door.deck { [7.0, 2.0] } else { [9.0, PATIENCE] };
            let stuck = door.waited > most || door.entering && door.stuck > patience;
            if stuck && door.deck && door.entering {
                // Then he goes to it right from there, as soon as he stands.
                if self.person.grounded {
                    let (place, turn) = car.now;
                    door = Boarding::on_deck(car, true, turn.inverse() * (self.person.feet - place));
                    door.looks = f32::MAX;
                }
            } else if stuck {
                // A blocked approach must give control back to the player.
                return;
            }
            if door.entering && !door.route.is_empty() {
                if door.deck && near < if door.stuck > 0.2 { 0.06 } else { 0.2 } {
                    // He cuts corners, unless that stops him.
                    door.route.pop();
                } else if near < 0.58 && !door.above && !door.deck {
                    door.route.pop();
                    (door.closest, door.stuck) = (f32::MAX, 0.0);
                }
            } else if door.deck {
                if !door.entering {
                    let (feet, heading, key) = (door.world(car), door.faces(car), car.key);
                    self.person.put(feet, heading);
                    self.person.grounded = true;
                    if let Some(body) = &mut self.body {
                        body.appear(&self.person);
                    }
                    self.steps_onto(key);
                } else if near < 0.32 && door.lands <= 0.0 && self.person.velocity.length() < RESTS {
                    let (place, turn) = car.now;
                    door.outside = turn.inverse() * (self.person.feet - place);
                    self.person.before = (self.person.feet, self.person.facing);
                    self.person.velocity = Vec3::ZERO;
                } else {
                    self.boarding = Some(door);
                    return;
                }
                self.follow.glide();
                door.elapsed = Some(0.0);
            } else if (!door.entering || near < 0.32 && (self.person.grounded || self.person.swims) && self.person.velocity.length() < RESTS) && car.speed.abs() < STOPPED {
                if door.part.is_some_and(|it| !self.can_open(car, it)) {
                    return;
                }
                if !door.entering && car.kind.class == Class::Boat {
                    // It has gone on since.
                    let Some(again) = self.doorway(car, false) else { return };
                    door = again;
                }
                let (place, turn) = door.frame(car);
                let spot = place + turn * door.stop() + Vec3::Y * car.kind.ride();
                // Out of the water he comes over the side from where he swims.
                let found = if door.entering && self.person.swims { Some(self.person.feet) } else { self.free_spot(spot, car.body) };
                let Some(feet) = found else { return };
                door.stops_at(turn.inverse() * (feet - place), car);
                if !door.entering {
                    self.person.put(feet, door.faces(car));
                    if let Some(body) = &mut self.body {
                        body.appear(&self.person);
                    }
                } else {
                    self.person.before = (self.person.feet, self.person.facing);
                    self.person.velocity = Vec3::ZERO;
                }
                door.elapsed = Some(0.0);
            }
        }
        self.boarding = Some(door);
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::{Controls, Land, Make, Start};
    use glam::Quat;
    use std::f32::consts::PI;
    use std::sync::Arc;
    use studio_assets::garage::Garage;
    use studio_core::{HeightField, Network, Swell};
    use studio_town::Settled;

    fn parked(make: Make) -> Play {
        let land = Land {
            heights: Arc::new(HeightField::level(512.0, 257)),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: None,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        // Well inside one physics tile.
        let mut play = Play::new(land, Start::Riding { eye: vec3(25.0, 1.7, 25.0), forward: Vec3::NEG_Z });
        play.bring(vec![make]);
        for _ in 0..5000 {
            play.update(STEP, &Controls::default());
            if !play.status().loading {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(play.status().driving);
        for _ in 0..120 {
            play.update(STEP, &Controls::default());
        }
        play
    }

    fn cross(play: &mut Play, entering: bool) {
        let mut widest = 0.0_f32;
        let mut last = 0.0_f32;
        let mut eye = play.view().eye;
        let mut camera_step = 0.0_f32;
        for i in 0..158 {
            // A second press while busy must not reopen the door.
            play.update(STEP, &Controls { enter: i == 0 || i == 64, ..Controls::default() });
            let shown = play.shown();
            let car = &play.cars[0];
            camera_step = camera_step.max(play.view().eye.distance(eye));
            eye = play.view().eye;
            if play.body.is_some() {
                assert_eq!(shown.people.len(), 1);
                let driver = &shown.people[0];
                assert!(driver.now.is_finite() && driver.bones.iter().flatten().all(|v| v.is_finite()));
            }
            let Some(door) = &play.boarding else { continue };
            let poses = &shown.cars[0].parts;
            let part = door.part.unwrap();
            let panel = poses[part].unwrap().moved;
            let angle = Quat::from_mat4(&panel).to_scaled_axis().y;
            assert!((angle - last).abs() < 0.10);
            last = angle;
            widest = widest.max(angle);
            assert_eq!(car.damage.states[part].swing, 0.0);
            for (i, it) in car.damage.parts.iter().enumerate() {
                if it.on as usize == part {
                    assert_eq!(poses[i].unwrap().moved, panel);
                } else if it.role == Role::Door && i != part {
                    assert_eq!(poses[i].unwrap().moved, Mat4::IDENTITY);
                }
            }
        }
        assert!(widest > 1.1 && last < 0.001, "widest {widest} last {last}");
        assert_eq!(play.status().driving, entering);
        assert!(play.boarding.is_none());
        assert!(camera_step < 0.4, "camera moved {camera_step} m in a frame");
    }

    #[test]
    fn getting_in_and_out_uses_one_door_and_shuts_it() {
        let mut play = parked(Make::stand_in());
        cross(&mut play, false);
        cross(&mut play, true);
    }

    #[test]
    fn player_and_side_glass_follow_each_make() {
        let library = studio_assets::library_folder();
        let Ok(mut garage) = Garage::open(&library.join("cars.pack")) else { return };
        let Ok(people) = studio_assets::people::open(&library.join("people.pack")) else { return };
        for make in Make::all(&garage.cars().unwrap()).into_iter().filter(|it| it.kind.class == Class::Car) {
            let mut play = parked(make);
            assert!(play.embody(0, people[0].rig.clone()));
            let car = &play.cars[0];
            let door = play.doorway(car, false).unwrap();
            let part = door.part.unwrap();
            let panel = &car.damage.parts[part];
            for role in [Role::Pane, Role::Mirror] {
                // On some old ones the mirrors stand on the wings.
                let ahead = |p: &studio_assets::cars::Part| role == Role::Mirror && p.middle().z > panel.high.z - 0.05;
                let goes = |p: &studio_assets::cars::Part| p.on as usize == part || ahead(p);
                assert!(car.damage.parts.iter().any(|p| p.role == role && goes(p)), "{}: {role:?}", car.kind.name);
            }
            cross(&mut play, false);
            cross(&mut play, true);
        }
    }

    /// A beach that rises to the north, with a boat or a scooter on it that one just looks at.
    pub(super) fn beside(make: Make) -> Play {
        let side = 257;
        let heights = (0..side * side).map(|it| (0.5 - (it / side) as f32 / (side - 1) as f32) * 512.0 * 0.03);
        let boat = make.kind.class == Class::Boat;
        let land = Land {
            heights: Arc::new(HeightField::new(512.0, side, heights.collect())),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: boat.then_some(0.0),
            pools: Vec::new(),
            swell: Swell::default(),
        };
        // Where the sea is 0.8 m deep.
        let eye = vec3(25.0, 1.7, if boat { 0.8 / 0.03 } else { 40.0 });
        let mut play = Play::new(land, Start::Riding { eye, forward: Vec3::X });
        play.bring(vec![make]);
        if let Ok(people) = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")) {
            assert!(play.embody(0, people[0].rig.clone()));
        }
        for _ in 0..5000 {
            play.update(STEP, &Controls::default());
            if !play.status().loading {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        (0..180).for_each(|_| play.update(STEP, &Controls::default()));
        play
    }

    #[test]
    fn one_gets_on_and_off_what_has_no_door() {
        let mut faults = crate::car::tests::Faults::default();
        for make in crate::car::tests::all(&[Class::Scooter, Class::Boat]) {
            let name = make.kind.name;
            let mut play = beside(make);
            faults.unless(play.status().driving, || format!("nobody rides {name} at first"));
            for entering in [false, true, false] {
                let (mut eye, mut camera, mut hips, mut leap) = (play.view().eye, 0.0_f32, None, 0.0_f32);
                for step in 0..200 {
                    play.update(STEP, &Controls { enter: step == 0, ..Controls::default() });
                    camera = camera.max(play.view().eye.distance(eye));
                    eye = play.view().eye;
                    let shown = play.shown();
                    let Some(own) = shown.people.first() else { continue };
                    // The first bone is the hips.
                    let [real, dual] = own.bones[0];
                    let shift = 2.0 * (real.w * dual.truncate() - dual.w * real.truncate() + real.truncate().cross(dual.truncate()));
                    let turn = Quat::from_vec4(real);
                    let at = own.now.transform_point3(turn * Vec3::Y * 0.94 + shift);
                    leap = leap.max(hips.map_or(0.0, |it: Vec3| it.distance(at)));
                    hips = Some(at);
                }
                println!("{name}, {}: camera {camera:.2} m, hips {leap:.3} m in a frame", if entering { "on" } else { "off" });
                faults.unless(play.status().driving == entering, || format!("{name}: driving is {}, not {entering}, at {:.1?}", !entering, play.feet()));
                faults.unless(play.boarding.is_none(), || format!("{name}: still on the way after 3 s"));
                faults.unless(camera < 0.6, || format!("{name}: the camera leaps by {camera} m"));
                faults.unless(leap < 0.12, || format!("{name}: whoever rides it leaps by {leap} m"));
                if !entering {
                    faults.unless(play.within_reach().is_some(), || format!("{name} is out of reach from {:.1?}", play.feet()));
                }
            }
        }
    }

    /// Whoever has walked in among scooters that stand close together gets out again, and not
    /// only exactly the way they came.
    #[test]
    fn nobody_is_held_fast_among_parked_scooters() {
        let Some(make) = crate::car::tests::all(&[Class::Scooter]).into_iter().next() else { return };
        let rows = [(0.95_f32, 0.17_f32), (0.8, 0.0), (1.2, 0.5)];
        let found: Vec<String> = std::thread::scope(|scope| {
            let all = rows.map(|row| (row, make.clone())).map(|(row, make)| scope.spawn(move || among(make, row)));
            all.into_iter().flat_map(|it| it.join().expect("nothing broke")).collect()
        });
        assert!(found.is_empty(), "{} faults:\n  {}", found.len(), found.join("\n  "));
    }

    /// Where he does not get away from a row of four scooters that stand so far apart, and are
    /// turned so far.
    fn among(make: Make, (gap, turned): (f32, f32)) -> Vec<String> {
        let mut faults = Vec::new();
        let mut play = beside(make);
        play.driving = None;
        let first = play.cars[0].key;
        play.take_away(first);
        let middle = vec3(25.0, 0.0, 40.0);
        // How far he has got from the furthest place on the way: out of a run he first goes on.
        let press = |play: &mut Play, heading: f32, seconds: f32, run: bool| {
            play.follow.aim.x = heading;
            let keys = Controls { go: vec2(0.0, 1.0), run, ..Controls::default() };
            let mut way = vec![play.feet()];
            way.extend((0..(seconds / STEP) as usize).map(|_| {
                play.update(STEP, &keys);
                play.feet()
            }));
            way.iter().map(|it| (play.feet() - *it).with_y(0.0).length()).fold(0.0, f32::max)
        };
        let ground = |play: &Play, at: Vec3| play.surface_below(at + Vec3::Y * 3.0).unwrap_or(at);
        let row = [-1.5, -0.5, 0.5, 1.5].map(|it| {
            let place = ground(&play, middle + Vec3::X * gap * it);
            play.put(0, place, turned, [90; 3])
        });
        (0..90).for_each(|_| play.update(STEP, &Controls::default()));
        let places = |play: &Play| row.map(|key| play.cars.iter().find(|it| it.key == key).map_or(Vec3::NAN, |it| it.now.0));
        let first = places(&play);
        // Right in between them, where he can't have come by himself, every way leads out that
        // does not go straight against one of them.
        let along = |way: &(usize, f32)| (way.1 - turned).cos().abs() > 0.5;
        for (between, way) in (1..4).flat_map(|it| (0..8).map(move |way| (it, 0.25 * PI * way as f32))).filter(along) {
            let inside = ground(&play, middle + vec3(gap * (between as f32 - 2.0), 0.0, 0.2));
            play.person.put(inside, way);
            play.body.as_mut().unwrap().appear(&play.person);
            let went = press(&mut play, way, 1.8, false);
            if went < 0.6 {
                faults.push(format!("{gap} m apart, turned {turned}: inside {between} he only gets {went:.2} m towards {way:.1}"));
            }
        }
        // From the south and from the north.
        for (between, from) in (1..4).flat_map(|it| [(it, 1.0), (it, -1.0)]) {
            for (aside, out) in [(0.0, 0.0), (0.0, 0.6), (0.25, -0.6), (-0.25, 1.0), (0.25, 0.0)] {
                let into = if from > 0.0 { 0.0 } else { PI } + aside;
                let gate = ground(&play, middle + vec3(gap * (between as f32 - 2.0), 0.0, 2.2 * from));
                play.person.put(gate, into);
                play.body.as_mut().unwrap().appear(&play.person);
                press(&mut play, into, 1.4, aside > 0.0);
                let deep = play.feet() - middle;
                // Turning around takes a while.
                let went = press(&mut play, into + PI + out, 2.6, false);
                if went < 1.3 {
                    faults.push(format!("{gap} m apart, turned {turned}: between {between} from {from}, {aside:+} aside, out {out:+}: only {went:.2} m from {deep:.2}"));
                }
            }
        }
        let crept = first.iter().zip(places(&play)).map(|(a, b)| a.distance(b)).fold(0.0, f32::max);
        println!("{gap} m apart: they crept {crept:.3} m");
        if !crept.is_finite() || crept > 0.02 {
            faults.push(format!("{gap} m apart: a parked scooter crept {crept:.2} m"));
        }
        faults
    }

    #[test]
    fn a_post_in_the_swing_uses_the_other_door() {
        let mut play = parked(Make::stand_in());
        let car = &play.cars[0];
        let door = play.doorway(car, false).unwrap();
        let part = door.part.unwrap();
        let panel = &car.damage.parts[part];
        let edge = panel.middle().with_z(panel.low.z + 0.08);
        let middle = car.now.0 + car.now.1 * car.damage.door(part, OPEN).transform_point3(edge);
        let post = crate::Obstacle::Stone { middle, half: vec3(0.08, 0.3, 0.08), turn: Quat::IDENTITY };
        play.set_plants(play.status().place, &[post]);
        play.update(STEP, &Controls { enter: true, ..Controls::default() });
        assert_eq!(play.boarding.as_ref().unwrap().side, -door.side);
        for _ in 0..160 {
            play.update(STEP, &Controls::default());
        }
        assert!(!play.status().driving && play.feet().x < 25.0);
    }

    #[test]
    fn damaged_doors_stay_under_crash_control() {
        let mut play = parked(Make::stand_in());
        let mut door = play.doorway(&play.cars[0], false).unwrap();
        door.elapsed = Some(SECONDS * 0.5);
        let (car, part) = (&mut play.cars[0], door.part.unwrap());
        for hold in [Hold::Loose, Hold::Off] {
            car.damage.states[part].hold = hold;
            car.damage.states[part].swing = 0.24;
            let mut parts = car.parts();
            door.swing(car, &mut parts, 0.5);
            assert_eq!(parts, car.parts());
        }
    }

    #[test]
    fn approach_from_either_side_reaches_the_handle() {
        for side in [-1.0, 1.0] {
            let mut play = parked(Make::stand_in());
            if let Ok(people) = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")) {
                play.embody(0, people[0].rig.clone());
            }
            play.driving = None;
            play.person.put(vec3(25.0 + side * 2.2, 0.02, 25.4), 0.0);
            for i in 0..720 {
                play.update(STEP, &Controls { enter: i == 2, ..Controls::default() });
                if play.driving.is_some() {
                    break;
                }
            }
            assert!(play.status().driving, "side {side} at {:?}", play.feet());
        }
    }
}
