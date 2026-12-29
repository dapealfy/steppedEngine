//! RydeGo: somebody comes along the road on a scooter or in a small car, waits at the kerb
//! until the player has got on, takes him where he wants to go while they talk, and is gone
//! again.
//!
//! The story calls `order` first, then `get_on` once they wait there, `get_off` once they have
//! arrived, and `send_away`. What happens in between it finds in `ride`, in every frame. Each
//! of these may also come too early: it is done as soon as that is possible. Whoever waits for
//! him in vain goes on their way without him after a while, and then there is no ride any more.

mod gaze;
pub(crate) mod helmet;

use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use studio_assets::cars::{CarPose, Class, NOTHING, Part, Role};
use studio_assets::crowd::Passers;
use studio_town::Mesh;

use crate::body::{Doorway, Riding};
use crate::car::Car;
use crate::crowd::{Chauffeur, Cue, Helmet, Limb, Mien, Said};
use crate::damage::Damage;
use crate::door::ease;
use crate::kinds::Kind;
use crate::math::{heading_of, smoothing, turn_between, way_of};
use crate::person::WALK;
use crate::traffic::{Order, Traffic, Vehicle};
use crate::{Make, Play, STEP};

pub use gaze::Gaze;
use gaze::Eyes;

/// How long it takes to get in or out, and on or off, in seconds.
const CLIMBS: f32 = 2.3;
const MOUNTS: f32 = 1.9;
/// How far the door opens, in radians, and in which parts of the way in it opens and is shut.
const OPEN: f32 = 1.12;
const OPENS: [f32; 2] = [0.14, 0.36];
const SHUT: [f32; 2] = [0.78, 0.955];
/// Whoever has not got to the door after so many seconds is there at once.
const PATIENCE: f32 = 7.0;
/// So close to it he asks to get on, whatever else is there, and from so far away he walks up to
/// it by himself, unless there is something else that he could get into, in metres.
const NEAR: f32 = 3.4;
const CALLS: f32 = 9.0;
/// Before he gets off, both sit still for a moment.
const RESTS: f32 = 0.5;
/// Seconds after he has sat down until somebody says something, and what they have talked who have
/// said goodbye.
const SETTLES: f32 = 1.6;
const PARTED: usize = usize::MAX;
/// They wait for him at the kerb for so many seconds, and for so many once he is further away
/// than that many metres: before he has got on, and after he has got off.
const WAITS: [[f32; 2]; 2] = [[240.0, 20.0], [60.0, 5.0]];
const STRAYS: f32 = 30.0;
/// Where he gets off, in metres ahead of his usual place: a little behind it if something is in
/// the way there.
const BESIDE: [f32; 3] = [0.0, -0.35, -0.70];

/// What one can order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ride {
    /// Behind somebody on a scooter.
    Bike,
    /// Beside somebody in a small car.
    Car,
}

/// How far a ride has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// On the way to whoever has ordered it.
    Comes,
    /// It stands at the kerb and waits: until he gets on, and once more after he has got off,
    /// but not forever.
    Waits,
    /// He goes up to it and gets on.
    Boards,
    /// He is on the way, or has arrived and still sits there.
    Rides,
    /// He gets off.
    Alights,
    /// It goes off without him, and is gone as soon as nobody sees that.
    Leaves,
}

/// A ride as it is in this frame.
#[derive(Clone, Copy, Debug)]
pub struct Rides {
    pub ride: Ride,
    pub stage: Stage,
    /// He sits on it, or is just getting on or off. He can't walk then.
    pub aboard: bool,
    /// It has brought him to where he wanted to go, or as close to it as they can get, and
    /// stands there.
    pub there: bool,
    /// How many metres along the road are left: to whoever has ordered it as long as it comes,
    /// and then to where he wants to go.
    pub left: f32,
    /// Metres a second.
    pub speed: f32,
    /// The middle of its body as it is drawn, how that is turned (its own frame has z ahead, y
    /// up and x to the left), and half its size.
    pub place: Vec3,
    pub turn: Quat,
    pub half: Vec3,
    /// Clockwise from north.
    pub heading: f32,
    /// The places between the eyes of whoever drives and of the player, and which way both look.
    pub heads: [Vec3; 2],
    pub looks: [Vec3; 2],
}

/// Somebody who has been called, and how far all that has come.
pub(crate) struct Fare {
    ride: Ride,
    stage: Stage,
    key: u32,
    driver: Chauffeur,
    to: Vec3,
    /// He wants to get on or off as soon as that is possible, and they may go after that.
    wants: Option<bool>,
    away: bool,
    /// He sits on it.
    seated: bool,
    there: bool,
    rests: f32,
    /// For how many seconds they have stood at the kerb without him.
    waits: f32,
    /// They could not get to him, and he has to walk there.
    short: bool,
    crossing: Option<Crossing>,
    left: f32,
    eyes: [Eyes; 2],
    /// How bends and brakes move him.
    sways: Vec2,
    /// How he sits there in this frame.
    pose: Option<Pose>,
    begun: bool,
    /// How often they have spoken to each other, and seconds until the next time.
    talks: (usize, f32),
}

/// Somebody of the library as they are drawn: their frame, and how their bones have moved.
type Pose = (Mat4, Vec<[glam::Vec4; 2]>);

/// He gets on or off.
struct Crossing {
    on: bool,
    /// Where he stands beside it, in its frame, and the door there.
    outside: Vec3,
    door: Option<usize>,
    /// What he passes on the way there, the last place first, and for how long he has been
    /// on his way.
    route: Vec<Vec3>,
    waited: f32,
    elapsed: Option<f32>,
    seconds: f32,
}

const BIKE: (&str, [u8; 3]) = ("Lebah", [34, 34, 38]);

#[derive(Clone, Copy, Debug)]
pub(crate) struct PassingRide {
    pub driver: &'static str,
    pub passenger: bool,
}

impl PassingRide {
    /// Keep the same crew when a scooter comes back into view or switches to full physics.
    pub fn on(key: u32, kind: &Kind) -> Option<Self> {
        if !kind.name.ends_with(BIKE.0) {
            return None;
        }
        let mut luck = crate::crowd::Luck::new(u64::from(key) ^ 0x7269_6465);
        luck.chance(0.25).then(|| Self { driver: *luck.pick(&["udin", "tini"]), passenger: luck.chance(0.5) })
    }

    pub fn paint(self) -> [u8; 3] {
        BIKE.1
    }
}

impl Ride {
    /// What comes: the first of these makes that there is, and in which colour.
    fn makes(self) -> &'static [(&'static str, [u8; 3])] {
        match self {
            Self::Bike => &[BIKE],
            Self::Car => &[("Kotori", [236, 236, 232]), ("Semut", [236, 236, 232]), ("Kogane", [236, 236, 232])],
        }
    }
}

impl Fare {
    /// Whether they have waited long enough for somebody who is so many metres away.
    fn gives_up(&self, away: f32) -> bool {
        let [near, far] = WAITS[usize::from(self.there)];
        self.stage == Stage::Waits && self.waits > if away > STRAYS && !self.short { far } else { near }
    }
}

impl Crossing {
    fn new(on: bool, kind: &Kind, parts: &[Part]) -> Self {
        let (outside, door) = beside(kind, parts);
        let seconds = if door.is_some() { CLIMBS } else { MOUNTS };
        Self { on, outside, door, route: Vec::new(), waited: 0.0, elapsed: None, seconds }
    }

    /// 0 on foot, and 1 for whoever sits there.
    fn phase(&self, share: f32) -> f32 {
        let elapsed = self.elapsed.unwrap_or(0.0);
        let done = ((elapsed + (share - 1.0) * STEP) / self.seconds).clamp(0.0, 1.0);
        if self.on { done } else { 1.0 - done }
    }

    /// From the other side he goes around the closer end of it.
    fn approach(&mut self, kind: &Kind, feet: Vec3) {
        let (half, wide) = (kind.body, kind.body.x + 0.66);
        self.route.clear();
        if self.door.is_none() && feet.distance(self.outside.with_y(feet.y)) > 1.0 {
            // From behind, so that he already looks ahead when he gets there.
            self.route.push(self.outside - Vec3::Z * 0.55);
        }
        if feet.x < half.x {
            let end = (half.z + 0.7).copysign(feet.z);
            self.route.push(vec3(wide, self.outside.y, end));
            if feet.z.abs() < half.z && feet.x < 0.0 {
                self.route.push(vec3(-wide, self.outside.y, end));
            }
        }
    }
}

/// Where one stands to get on, on the left side, at the kerb: beside its front door, or beside
/// the seat behind whoever rides it.
fn beside(kind: &Kind, parts: &[Part]) -> (Vec3, Option<usize>) {
    if kind.class == Class::Scooter {
        return (vec3(kind.body.x + 0.24, -kind.ride(), kind.behind[0].z + 0.02), None);
    }
    let doors = parts.iter().enumerate().filter(|(_, it)| it.role == Role::Door && it.middle().x > 0.0);
    let front = doors.max_by(|a, b| a.1.high.z.total_cmp(&b.1.high.z));
    let z = front.map_or(-0.3, |(_, panel)| panel.low.z - 0.12);
    (vec3(kind.body.x + 0.48, -kind.ride(), z), front.map(|it| it.0))
}

/// How far a door has moved since it was shut.
fn opened(damage: &Damage, part: usize, phase: f32) -> Mat4 {
    let open = ease(OPENS[0], OPENS[1], phase) * (1.0 - ease(SHUT[0], SHUT[1], phase));
    damage.door(part, OPEN * open)
}

impl Play {
    /// Lets somebody come along the road on a scooter or in a car: `driver` by their name in
    /// the cast (`udin`, `tini`), or anybody. They stop at the kerb next to `at`, and once he
    /// has got on they take him to `to`. Whoever came before is gone. Returns whether there is
    /// a way.
    pub fn order(&mut self, ride: Ride, driver: &str, at: Vec3, to: Vec3) -> bool {
        self.cancel_ride();
        let view = self.view();
        let (Some(traffic), Some(streets)) = (&mut self.traffic, &self.streets) else { return false };
        let named = |name: &str| self.makes.iter().position(|it| it.kind.name.ends_with(name));
        let Some((make, paint)) = ride.makes().iter().find_map(|&(name, paint)| Some((named(name)?, paint))) else { return false };
        let Some(driver) = Chauffeur::new(streets, driver) else { return false };
        self.keys += 1;
        let key = self.keys;
        let Make { kind, parts, .. } = &self.makes[make];
        let parked = self.cars.iter().map(|it| it.rolling(&self.around)).filter(|it| it.velocity.length() < 0.4);
        let parked = parked.map(|it| (it.place, it.ahead, it.half)).collect();
        let order = Order { make, paint, at, ahead: kind.body.z - beside(kind, parts).0.z, time: self.time, parked };
        if !traffic.hire(&mut self.around, &view, &order, key) {
            return false;
        }
        let eyes = [Eyes::new(u64::from(key)), Eyes::new(u64::from(key) + 77)];
        self.fare = Some(Fare {
            ride,
            stage: Stage::Comes,
            key,
            driver,
            to,
            wants: None,
            away: false,
            seated: false,
            there: false,
            rests: 0.0,
            waits: 0.0,
            short: false,
            crossing: None,
            left: f32::MAX,
            eyes,
            sways: Vec2::ZERO,
            pose: None,
            begun: false,
            talks: (0, SETTLES),
        });
        true
    }

    /// He gets on or in, as soon as it waits at the kerb. Returns whether there is something to
    /// get on.
    pub fn get_on(&mut self) -> bool {
        let Some(fare) = self.fare.as_mut().filter(|it| !it.there && !it.away && it.stage != Stage::Leaves) else { return false };
        if !fare.seated && fare.stage != Stage::Boards {
            fare.wants = Some(true);
        }
        true
    }

    /// He gets off or out, as soon as they have arrived.
    pub fn get_off(&mut self) -> bool {
        let Some(fare) = self.fare.as_mut().filter(|it| it.seated || it.stage == Stage::Boards) else { return false };
        fare.wants = Some(false);
        true
    }

    /// They let him get off at the next kerb, wherever they were going. Returns whether they do.
    pub fn stop_ride(&mut self) -> bool {
        let land = self.around.land.clone();
        let (Some(fare), Some(traffic)) = (self.fare.as_mut().filter(|it| it.stage == Stage::Rides && !it.there), &mut self.traffic) else { return false };
        let Some(it) = traffic.hired(fare.key) else { return false };
        let ((way, forward, along), ahead) = (it.path.end(), it.kind.body.z - beside(it.kind, &it.damage.parts).0.z);
        // Their way is laid so far already. Some metres behind that they can stop.
        let course = &land.roads.ways[way].course;
        let places = [22.0, 45.0, 80.0, 130.0].map(|it| course.at((along + if forward { it } else { -it }).clamp(0.0, course.length)));
        let next = places.into_iter().map(|it| it.place.extend(it.height).xzy()).find(|it| traffic.send(&land, fare.key, Some((*it, ahead))));
        let (stops, next) = (next.is_some(), next.unwrap_or(fare.to));
        if stops {
            fare.to = next;
        }
        stops
    }

    /// They go on their way without him, once he is off, and are gone when nobody sees that.
    pub fn send_away(&mut self) {
        if let Some(fare) = &mut self.fare {
            fare.away = true;
            if fare.seated {
                fare.wants = Some(false);
            }
        }
    }

    /// Whoever has been called is gone at once, and he stands where he is.
    pub fn cancel_ride(&mut self) {
        let Some(fare) = self.fare.take() else { return };
        if let Some(traffic) = &mut self.traffic {
            traffic.remove(&mut self.around, fare.key);
        }
        if fare.seated || fare.crossing.is_some_and(|it| it.elapsed.is_some()) {
            let feet = self.surface_below(self.person.feet + Vec3::Y * 1.0).unwrap_or(self.person.feet);
            self.stand_at(feet, self.person.facing);
        }
    }

    /// Puts both of them on their way, so many metres before where he wants to go, at speed:
    /// for a cut in the film. With 0 they stand there. Works as soon as something is ordered.
    /// If they had to brake for a traffic light at once, they are already behind the junction.
    pub fn jump_ahead(&mut self, left: f32) -> bool {
        let Some(mut fare) = self.fare.take() else { return false };
        let Some(mut traffic) = self.traffic.take() else { return false };
        let land = self.around.land.clone();
        let mut done = matches!(fare.stage, Stage::Rides);
        if matches!(fare.stage, Stage::Comes | Stage::Waits | Stage::Boards) && !fare.there {
            let ahead = traffic.hired(fare.key).map(|it| it.kind.body.z - beside(it.kind, &it.damage.parts).0.z);
            done = ahead.is_some_and(|it| traffic.send(&land, fare.key, Some((fare.to, it))));
        }
        if done && traffic.jump_ahead(&mut self.around, fare.key, left.max(0.0)) {
            (fare.stage, fare.seated, fare.there, fare.begun) = (Stage::Rides, true, false, false);
            (fare.crossing, fare.wants, fare.sways) = (None, None, Vec2::ZERO);
            fare.left = left.max(0.0);
            if let Some(it) = traffic.hired(fare.key) {
                self.person.put(it.place() - Vec3::Y * it.kind.ride(), heading_of(it.now().1 * Vec3::Z));
                self.around.ground_now(self.person.feet);
                self.around.follow(&[self.person.feet]);
            }
            if let Some(streets) = &mut self.streets {
                streets.begin_anew();
            }
            // Nothing has moved there: it is another picture.
            self.drawn.clear();
        } else {
            done = false;
        }
        (self.traffic, self.fare) = (Some(traffic), Some(fare));
        done
    }

    /// What the ride does in this frame, if there is one.
    pub fn ride(&self) -> Option<Rides> {
        let fare = self.fare.as_ref()?;
        let it = self.traffic.as_ref()?.hired(fare.key)?;
        let now = it.drawn(self.share());
        let (_, turn, place) = now.to_scale_rotation_translation();
        let driver = fare.driver.head();
        let standing = || Mat4::from_translation(self.person.feet + Vec3::Y * 1.58);
        let player = fare.pose.as_ref().and_then(|it| self.body.as_ref()?.head(it)).unwrap_or_else(standing);
        let heads = [driver, player].map(|it| it.transform_point3(EYES));
        let looks = [driver, player].map(|it| it.transform_vector3(Vec3::Z).normalize_or(Vec3::Z));
        Some(Rides {
            ride: fare.ride,
            stage: fare.stage,
            aboard: self.is_aboard(),
            there: fare.there,
            left: fare.left,
            speed: it.speed,
            place,
            turn,
            half: it.kind.body,
            heading: heading_of(turn * Vec3::Z),
            heads,
            looks,
        })
    }

    /// The face of whoever drives, for the story to let them talk and smile.
    pub fn driver_mien(&mut self) -> Option<&mut Mien> {
        self.fare.as_mut().map(|it| it.driver.mien())
    }

    /// Where whoever drives looks, and where the player does as long as he rides along.
    pub fn look_along(&mut self, driver: Gaze, player: Gaze) {
        if let Some(fare) = &mut self.fare {
            (fare.eyes[0].gaze, fare.eyes[1].gaze) = (driver, player);
        }
    }

    /// He sits on something that somebody else drives, or is just getting on or off.
    pub fn is_aboard(&self) -> bool {
        self.fare.as_ref().is_some_and(|it| it.seated || it.crossing.as_ref().is_some_and(|it| it.elapsed.is_some()))
    }

    /// Where the car or the scooter is on which he sits, in this frame, whoever drives it.
    pub fn company(&self) -> Option<Vec3> {
        let car = self.driving.and_then(|it| self.cars.get(it));
        let car = car.or_else(|| self.fare.as_ref().filter(|it| it.seated).and_then(|fare| self.cars.iter().find(|it| it.key == fare.key)));
        car.map(|it| it.shown(self.behind / STEP).0)
    }

    /// The car in which somebody else drives him. On a scooter he hears nothing but the wind.
    pub(crate) fn is_driven_in(&self) -> Option<&Car> {
        let fare = self.fare.as_ref().filter(|it| it.seated && it.ride == Ride::Car)?;
        self.cars.iter().find(|it| it.key == fare.key)
    }

    /// He sits behind or beside somebody who drives him.
    pub(crate) fn is_carried(&self) -> bool {
        self.fare.as_ref().is_some_and(|it| it.seated && it.crossing.is_none())
    }

    /// How far he has got on or off so far, from 0 to 1, for pictures.
    pub fn ride_phase(&self) -> f32 {
        let crossing = self.fare.as_ref().and_then(|it| it.crossing.as_ref());
        crossing.map_or(0.0, |it| if it.on { it.phase(self.share()) } else { 1.0 - it.phase(self.share()) })
    }

    /// One line about whoever drives him, for finding faults.
    pub fn tell_of_ride(&self) -> Option<String> {
        let fare = self.fare.as_ref()?;
        Some(format!("{:?} {:.0} m left, {}", fare.stage, fare.left, self.traffic.as_ref()?.hired(fare.key)?.tell()))
    }

    /// What has been called, wherever it is.
    pub(crate) fn hired(&self) -> Option<&Vehicle> {
        self.traffic.as_ref()?.hired(self.fare.as_ref()?.key)
    }

    pub(crate) fn share(&self) -> f32 {
        (self.behind / STEP).clamp(0.0, 1.0)
    }

    fn stand_at(&mut self, feet: Vec3, facing: f32) {
        self.person.put(feet, facing);
        if let Some(body) = &mut self.body {
            body.appear(&self.person);
        }
    }

    /// F beside somebody who waits for him, or on the seat behind them. Returns whether that is
    /// all it does.
    pub(crate) fn asks_for_ride(&mut self) -> bool {
        let Some(fare) = &self.fare else { return false };
        if fare.seated {
            return !fare.there || self.get_off();
        }
        fare.stage == Stage::Boards || self.may_ask_for_ride() && self.get_on()
    }

    /// Somebody waits for him so close that F lets him get on.
    pub(crate) fn may_ask_for_ride(&self) -> bool {
        let Some(fare) = self.fare.as_ref().filter(|it| it.stage == Stage::Waits && !it.there && !it.away && !it.seated) else { return false };
        if self.driving.is_some() || self.boarding.is_some() {
            return false;
        }
        let away = self.traffic.as_ref().and_then(|it| it.hired(fare.key)).map_or(f32::MAX, |it| it.place().distance(self.person.feet));
        away < NEAR || away < CALLS && self.within_reach().is_none()
    }

    /// Where he has to go to get on, if he is on his way there: as east and south.
    pub(crate) fn approach_ride(&self) -> Option<Vec2> {
        let fare = self.fare.as_ref()?;
        let crossing = fare.crossing.as_ref().filter(|it| it.on)?;
        let it = self.traffic.as_ref()?.hired(fare.key)?;
        let (place, turn) = it.now();
        let target = place + turn * crossing.route.last().copied().unwrap_or(crossing.outside);
        let to = target - self.person.feet;
        let to = vec2(to.x, to.z);
        if crossing.route.is_empty() && to.length() < 0.30 {
            // On the spot he turns the way they will go.
            let ahead = heading_of(turn * Vec3::Z);
            let off = turn_between(self.person.facing, ahead).abs() > 0.6 && crossing.door.is_none();
            let way = way_of(ahead);
            return Some(if off { vec2(way.x, way.z) * 0.35 } else { Vec2::ZERO });
        }
        Some(to.normalize_or_zero() * WALK * (0.35 + to.length()).min(1.0))
    }

    /// One step of the physics: how far all of that comes.
    pub(crate) fn tend_ride(&mut self) {
        let is_theirs = |fare: &Fare| self.traffic.as_ref().is_none_or(|it| it.hired(fare.key).is_some());
        if let Some(key) = self.fare.as_ref().filter(|it| !is_theirs(it)).map(|it| it.key) {
            // Somebody has shot at it. It is a car like all others now, and nobody waits for him any more.
            self.hands_over_driver(key);
            self.cancel_ride();
        }
        let Some(mut fare) = self.fare.take() else { return };
        let Some(mut traffic) = self.traffic.take() else { return };
        let land = self.around.land.clone();
        fare.left = traffic.left(&land, fare.key).map_or(fare.left, |it| it.max(0.0).min(fare.left));
        let mut stays = true;
        fare.waits = if fare.stage == Stage::Waits { fare.waits + STEP } else { 0.0 };
        fare.away |= traffic.hired(fare.key).is_some_and(|it| fare.gives_up(it.place().distance(self.person.feet)));
        match fare.stage {
            Stage::Comes => {
                let near = self.driving.is_none() && traffic.hired(fare.key).is_some_and(|it| it.place().distance(self.person.feet) < NEAR);
                fare.short = !near && traffic.is_held_up(&land, fare.key);
                if traffic.stands(fare.key) || (near || fare.short) && traffic.is_met(fare.key) {
                    fare.stage = Stage::Waits;
                }
            }
            Stage::Waits | Stage::Leaves if fare.away => {
                if fare.stage != Stage::Leaves {
                    fare.stage = Stage::Leaves;
                    traffic.send(&land, fare.key, None);
                }
                let view = self.view();
                stays = !traffic.dismiss(&mut self.around, (self.person.feet, &view), fare.key);
            }
            Stage::Waits | Stage::Leaves => {
                if fare.wants.take_if(|it| *it).is_some()
                    && let Some(it) = traffic.hired(fare.key)
                {
                    let mut crossing = Crossing::new(true, it.kind, &it.damage.parts);
                    let feet = own(it, self.person.feet);
                    crossing.approach(it.kind, feet);
                    crossing.waited = -feet.distance(crossing.outside) / WALK;
                    fare.crossing = Some(crossing);
                    fare.stage = Stage::Boards;
                }
            }
            Stage::Boards => {
                if let Some(it) = traffic.hired(fare.key) {
                    self.climb_on(&mut fare, it);
                }
                if fare.away && fare.crossing.as_ref().is_none_or(|it| it.elapsed.is_none()) && !fare.seated {
                    (fare.crossing, fare.stage) = (None, Stage::Waits);
                }
                if fare.seated {
                    let ahead = traffic.hired(fare.key).map_or(0.0, |it| it.kind.body.z - beside(it.kind, &it.damage.parts).0.z);
                    fare.stage = Stage::Rides;
                    fare.left = f32::MAX;
                    fare.there = fare.away || !traffic.send(&land, fare.key, Some((fare.to, ahead)));
                    if fare.away {
                        fare.wants = Some(false);
                    }
                }
            }
            Stage::Rides => {
                // Nobody has to sit in a jam for the last metres. In the film they go on.
                let walks = self.pocket.has_booked() && traffic.is_held_up(&land, fare.key);
                fare.there = fare.there || traffic.stands(fare.key) || walks && traffic.is_met(fare.key);
                fare.rests = if fare.there { fare.rests + STEP } else { 0.0 };
                if fare.there {
                    fare.left = 0.0;
                }
                if fare.there && fare.rests > RESTS && fare.wants.take_if(|it| !*it).is_some()
                    && let Some(it) = traffic.hired(fare.key)
                {
                    self.climb_off(&mut fare, it);
                }
            }
            Stage::Alights => {
                if let Some(crossing) = &mut fare.crossing {
                    self.go_through(crossing);
                    if crossing.elapsed.is_some_and(|it| it >= crossing.seconds + STEP) {
                        (fare.crossing, fare.seated) = (None, false);
                        fare.stage = Stage::Waits;
                    }
                }
            }
        }
        if let Some(it) = traffic.hired(fare.key).filter(|_| fare.seated && fare.crossing.is_none()) {
            let (place, turn) = it.now();
            let ahead = turn * Vec3::Z;
            self.person.carry(place - turn * Vec3::Y * it.kind.ride(), heading_of(ahead), ahead * it.speed);
        }
        self.traffic = Some(traffic);
        if stays {
            self.fare = Some(fare);
        }
    }

    /// One step on his way in or out. The door falls shut near its end.
    fn go_through(&mut self, crossing: &mut Crossing) {
        let before = crossing.elapsed.unwrap_or(0.0);
        let shuts = crossing.seconds * if crossing.on { SHUT[1] } else { 1.0 - OPENS[0] };
        crossing.elapsed = Some(before + STEP);
        if crossing.door.is_some() && (before..before + STEP).contains(&shuts)
            && let Some(hearing) = &mut self.hearing
        {
            hearing.shut();
        }
    }

    /// He goes up to it, and gets on once he is there.
    fn climb_on(&mut self, fare: &mut Fare, it: &Vehicle) {
        let Some(crossing) = &mut fare.crossing else { return };
        if crossing.elapsed.is_some() {
            self.go_through(crossing);
            if crossing.elapsed.is_some_and(|it| it >= crossing.seconds + STEP) {
                (fare.crossing, fare.seated) = (None, true);
            }
            return;
        }
        crossing.waited += STEP;
        let (place, turn) = it.now();
        let away = |to: Vec3| (place + turn * to - self.person.feet).with_y(0.0).length();
        if crossing.route.last().is_some_and(|&next| away(next) < 0.42) {
            crossing.route.pop();
        }
        let heading = heading_of(turn * Vec3::Z);
        let turned = crossing.door.is_some() || turn_between(self.person.facing, heading).abs() < 0.6 || crossing.waited > PATIENCE;
        let near = crossing.route.is_empty() && away(crossing.outside) < 0.40 && turned;
        if near || crossing.waited > PATIENCE + 1.5 {
            let spot = place + turn * crossing.outside;
            crossing.outside.y = self.surface_below(spot + Vec3::Y * 0.7).map_or(crossing.outside.y, |it| own_place((place, turn), it).y);
            if !near {
                self.stand_at(spot, heading);
            }
            self.person.before = (self.person.feet, self.person.facing);
            self.person.velocity = Vec3::ZERO;
            crossing.elapsed = Some(0.0);
        }
    }

    /// He begins to get off: from here on his feet are where he will stand.
    fn climb_off(&mut self, fare: &mut Fare, it: &Vehicle) {
        let mut crossing = Crossing::new(false, it.kind, &it.damage.parts);
        let (place, turn) = it.now();
        let spots = BESIDE.map(|ahead| place + turn * (crossing.outside + Vec3::Z * ahead));
        let body = it.body().unwrap_or_default();
        let free = spots.iter().find_map(|spot| self.free_spot(*spot, body));
        let feet = free.or_else(|| self.surface_below(spots[0] + Vec3::Y * 0.7)).unwrap_or(spots[0]);
        crossing.outside = own_place((place, turn), feet);
        crossing.elapsed = Some(0.0);
        // Out of a car he looks back at whoever has driven him.
        let facing = heading_of(turn * Vec3::Z) + if crossing.door.is_some() { 0.9 } else { 0.0 };
        self.stand_at(feet, facing);
        fare.crossing = Some(crossing);
        fare.stage = Stage::Alights;
    }

    /// In every frame: how both sit there.
    pub(crate) fn move_ride(&mut self, seconds: f32) {
        let share = self.share();
        let Some(mut fare) = self.fare.take() else { return };
        self.small_talk(&mut fare, seconds);
        if let Some(it) = self.traffic.as_ref().and_then(|it| it.hired(fare.key)) {
            self.seat_both(&mut fare, it, share, seconds);
        }
        self.fare = Some(fare);
    }

    /// On a trip of his own whoever drives him asks how he is. He answers, and they tell him something
    /// now and then, until they say goodbye.
    fn small_talk(&mut self, fare: &mut Fare, seconds: f32) {
        let Some(streets) = &mut self.streets else { return };
        fare.driver.speaks(streets, seconds);
        let films = self.story.as_ref().is_some_and(|it| it.leads());
        let (count, rests) = &mut fare.talks;
        if !self.pocket.has_booked() || films || !fare.seated || *count == PARTED {
            return;
        }
        *rests -= seconds;
        if fare.stage == Stage::Alights {
            fare.driver.tells(Cue::Bye, streets);
            *count = PARTED;
        } else if *rests <= 0.0 && fare.stage == Stage::Rides && !fare.there {
            let (lasts, pause) = match *count {
                0 => (fare.driver.tells(Cue::HowAreYou, streets), 0.3),
                1 => (self.talk.begins("fine").unwrap_or(0.0), 0.35),
                2 => (fare.driver.tells(Cue::Fine, streets), 12.0),
                _ => (fare.driver.tells(streets.small_talk(*count - 3), streets), 26.0),
            };
            (*count, *rests) = (*count + 1, lasts + pause);
        }
    }

    /// What whoever drives him says, for the ears.
    pub(crate) fn chauffeur_says(&self) -> Option<Said> {
        let driver = &self.fare.as_ref()?.driver;
        let said = Said::of(driver.says()?, driver.head().transform_point3(EYES), false)?;
        Some(Said { drives_him: true, ..said })
    }

    /// The same in words.
    pub(crate) fn chauffeur_tells(&self) -> Option<&str> {
        self.streets.as_ref()?.words(self.fare.as_ref()?.driver.says()?)
    }

    fn seat_both(&self, fare: &mut Fare, it: &Vehicle, share: f32, seconds: f32) {
        let now = it.drawn(share);
        let speaks = fare.driver.mien().voice > 0.04;
        let own = now.inverse();
        let standing = self.person.feet + Vec3::Y * 1.62;
        let driver = own.transform_point3(fare.driver.head().transform_point3(EYES));
        let player = fare.pose.as_ref().and_then(|it| self.body.as_ref()?.head(it)).map_or(standing, |it| it.transform_point3(EYES));
        let player = own.transform_point3(player);
        let rides = (fare.ride, it.speed, it.steered());
        let [first, second] = &mut fare.eyes;
        let waits = matches!(fare.stage, Stage::Comes | Stage::Waits | Stage::Boards | Stage::Alights) && it.speed < 1.0;
        first.go_on(gaze::driver(rides, speaks, waits), (driver, player), own, seconds);
        second.go_on(gaze::player(rides, speaks), (player, driver), own, seconds);
        fare.driver.gaze = first.looks;

        if let Some(saddle) = it.saddle(share) {
            fare.driver.ride(&saddle, seconds);
        } else if let Some(seat) = it.seat(share) {
            fare.driver.sit(&seat, seconds);
        }
        if !fare.begun {
            fare.begun = true;
            fare.driver.begin();
        }

        // Bends push him outwards, and the brakes ahead.
        let bends = it.speed * it.speed * it.steered().tan() / it.kind.wheelbase();
        let goal = match fare.ride {
            Ride::Car => vec2(-0.030 * it.pushes(), -0.026 * bends),
            Ride::Bike => vec2(-0.045 * it.pushes(), 0.0),
        };
        fare.sways += (goal.clamp(Vec2::splat(-0.14), Vec2::splat(0.14)) - fare.sways) * smoothing(seconds, 0.28);

        let crossing = fare.crossing.as_ref().filter(|it| it.elapsed.is_some());
        let phase = crossing.map_or(1.0, |it| it.phase(share));
        let Some(body) = self.body.as_ref().filter(|_| fare.seated || crossing.is_some()) else {
            fare.pose = None;
            return;
        };
        let riding = Riding { looks: second.looks, sways: fare.sways };
        let (feet, facing) = self.person.shown(share);
        let standing = body.frame(feet, facing);
        fare.pose = if let Some(saddle) = it.saddle(share) {
            body.pillion(&saddle, &riding, crossing.map(|it| it.outside), phase, standing)
        } else {
            let doorway = crossing.map(|crossing| {
                let panel = crossing.door.map(|part| (&it.damage.parts[part], Some(opened(&it.damage, part, phase))));
                Doorway { side: 1.0, outside: crossing.outside, panel, haul: None, enters: crossing.on }
            });
            it.seat(share).and_then(|seat| body.passenger((&seat, it.kind.body.y - 0.065), &riding, doorway.as_ref(), phase, standing))
        };
    }

    /// Adds whoever drives to those who are drawn.
    pub(crate) fn show_driver(&self, passers: &mut Passers) {
        if let Some(fare) = self.fare.as_ref().filter(|it| it.begun) {
            fare.driver.show(passers);
        }
    }

    /// The number of what he drives or is taken along by, and where it is now.
    pub(crate) fn carried_by(&self) -> Option<(u32, Mat4)> {
        let share = self.share();
        if let Some(car) = self.driving.and_then(|it| self.cars.get(it)) {
            let (place, turn) = car.drawn(share);
            return Some((car.key, Mat4::from_rotation_translation(turn, place)));
        }
        let it = self.traffic.as_ref()?.hired(self.fare.as_ref()?.key)?;
        Some((it.key, it.drawn(share)))
    }

    /// How the player is drawn on his seat or on his way there, if he is there: his own frame,
    /// and how far his bones have moved since they were at rest.
    pub(crate) fn rides_as(&self) -> Option<&Pose> {
        self.fare.as_ref()?.pose.as_ref()
    }

    pub(crate) fn wears_helmet(&self) -> bool {
        self.fare.as_ref().is_some_and(|it| it.ride == Ride::Bike && it.pose.is_some())
    }

    /// How far away a bullet from there meets whoever drives him or comes for him, the number of what they drive, and
    /// where it hits them.
    pub(crate) fn driver_in_the_way(&self, from: Vec3, way: Vec3) -> Option<(f32, u32, Limb)> {
        let fare = self.fare.as_ref().filter(|it| it.begun)?;
        fare.driver.in_the_way(from, way).map(|(far, limb)| (far, fare.key, limb))
    }

    /// They are somebody of the streets from now on, in the car or on the scooter with that number, if they drive that.
    pub(crate) fn hands_over_driver(&mut self, key: u32) {
        let Some(fare) = self.fare.take_if(|it| it.key == key && !it.seated) else { return };
        if let Some(streets) = &mut self.streets {
            let helmet = (fare.ride == Ride::Bike).then_some(Helmet { colour: helmet::ORANGE, size: 1.0 });
            streets.takes_in(key, fare.driver, helmet);
        }
    }

    /// The door that he goes through, and the helmets of both.
    pub(crate) fn show_ride(&self, cars: &mut [CarPose], mesh: &mut Mesh, moved: &mut dyn FnMut(u32, Mat4) -> Mat4) {
        let Some(fare) = &self.fare else { return };
        let Some(it) = self.traffic.as_ref().and_then(|it| it.hired(fare.key)) else { return };
        let share = self.share();
        if let Some(crossing) = fare.crossing.as_ref().filter(|it| it.elapsed.is_some())
            && let Some(part) = crossing.door
            && let Some(car) = cars.iter_mut().find(|it| it.key == fare.key)
        {
            let panel = opened(&it.damage, part, crossing.phase(share));
            for (index, pose) in car.parts.iter_mut().enumerate() {
                let on = it.damage.parts[index].on;
                if (index == part || on != NOTHING && usize::from(on) == part)
                    && let Some(pose) = pose
                {
                    pose.moved = panel * pose.moved;
                }
            }
        }
        if fare.ride == Ride::Bike {
            let player = fare.pose.as_ref().and_then(|it| self.body.as_ref()?.head(it));
            let driver = fare.begun.then(|| fare.driver.head());
            let player = player.map(|it| helmet::on(it, helmet::OWN));
            for (number, head) in [driver, player].into_iter().enumerate() {
                if let Some(head) = head {
                    helmet::add(mesh, None, [head, moved(u32::MAX - number as u32, head)]);
                }
            }
        }
    }

    /// The helmets of all others who ride scooters, or have fallen off one.
    pub(crate) fn show_helmets(&self, mesh: &mut Mesh, moved: &mut dyn FnMut(u32, Mat4) -> Mat4) {
        let eye = self.view().eye;
        for (key, head, colour) in self.streets.iter().flat_map(|it| it.helmets()) {
            if head.w_axis.truncate().distance(eye) < helmet::SEEN {
                helmet::add(mesh, Some(colour), [head, moved(HELMETS + key, head)]);
            }
        }
    }

    /// What he sits in while somebody else drives him.
    pub(crate) fn carrier(&self) -> Option<&Vehicle> {
        carrier(self.fare.as_ref(), self.traffic.as_ref())
    }

    /// What the camera follows while he rides along: how it is drawn, how fast it goes, and how
    /// fast it turns to the right.
    pub(crate) fn follow_ride(&mut self, seconds: f32) -> bool {
        let share = self.share();
        let Some(it) = carrier(self.fare.as_ref(), self.traffic.as_ref()) else { return false };
        let (_, turn, place) = it.shown(share).to_scale_rotation_translation();
        let velocity = turn * Vec3::Z * it.speed;
        let yaw = -it.steered().tan() * it.speed / it.kind.wheelbase();
        self.follow.driving(&self.around, (it.kind, it.body().unwrap_or_default()), (place, turn), velocity, yaw, seconds);
        true
    }
}

/// From the bone of a head to the middle between the eyes, in metres.
const EYES: Vec3 = vec3(0.0, 0.085, 0.09);
/// What is added to the number of a scooter for the helmet of whoever rides it.
const HELMETS: u32 = 1 << 30;

fn carrier<'a>(fare: Option<&Fare>, traffic: Option<&'a Traffic>) -> Option<&'a Vehicle> {
    let fare = fare.filter(|it| it.seated && it.crossing.is_none())?;
    traffic?.hired(fare.key)
}

/// Where something of the world is in the frame of a vehicle.
fn own(it: &Vehicle, place: Vec3) -> Vec3 {
    own_place(it.now(), place)
}

fn own_place((place, turn): (Vec3, Quat), at: Vec3) -> Vec3 {
    turn.inverse() * (at - place)
}

#[cfg(test)]
pub(crate) mod tests;
