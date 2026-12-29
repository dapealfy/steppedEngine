//! What the others photograph for Pamer: themselves, the sights of the island, and crashes. All of
//! it is seen with a second camera in somebody's hand, in the pose that went to the renderer in
//! this frame, including how a rider leans and the step that a dancer is at.

use glam::{Vec2, Vec3, vec3};
use studio_assets::crowd::Sex;
use studio_core::{BuildingKind, Id};

use super::{Figure, Streets};
use crate::damage::News;
use crate::{Car, Play};

/// How fast a car has to hit something, in metres a second, for people to take out their phones.
const LOUD: f32 = 7.0;
/// Seconds after which the first of them have done so, and after which nobody does any more.
const STARES: [f32; 2] = [1.4, 25.0];
/// How far from the player somebody may stand who takes a picture. The world is not as fine
/// farther away.
const NEAR: f32 = 38.0;

/// What somebody who takes a picture of themselves is up to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outing {
    Ride,
    Street,
    Door(Id),
    Party(Id),
}

/// What is on a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Subject {
    /// Whoever takes it.
    Selfie(Outing),
    /// A building that people travel far to see.
    Sight(Id),
    Crash,
    Incident(super::Incident, bool),
}

/// Somebody takes a picture: from where, of what, and who they are.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub eye: Vec3,
    pub target: Vec3,
    /// How much it takes in, in radians.
    pub fov: f32,
    pub subject: Subject,
    pub woman: bool,
    pub person: usize,
}

/// The last crash that was worth looking at.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wreck {
    /// The number of the car, which stays the same when others come and go.
    key: u32,
    speed: f32,
    /// On the clock of the sea.
    since: f32,
}

impl Wreck {
    /// Of all that has just hit something, whatever did so hardest, if anybody would look at it.
    pub fn of(car: &Car, news: &[News], time: f32) -> Option<Self> {
        let hits = news.iter().filter_map(|it| if let News::Crash { speed, .. } = it { Some(*speed) } else { None });
        let speed = hits.fold(0.0, f32::max);
        (speed > LOUD).then_some(Self { key: car.key, speed, since: time })
    }

    /// Whether people still talk about the one before this one instead.
    pub fn is_less_than(&self, before: &Self) -> bool {
        self.since - before.since < STARES[1] && self.speed < before.speed
    }
}

/// How high a sight is, and how high its lowest part that one wants to see, in metres above its
/// yard. Other buildings are none.
fn sight(kind: BuildingKind) -> Option<[f32; 2]> {
    match kind {
        BuildingKind::Statue => Some([121.0, 20.0]),
        BuildingKind::Monument => Some([45.0, 6.0]),
        BuildingKind::Quarry => Some([18.0, 3.0]),
        BuildingKind::Merak => Some([14.0, 3.0]),
        BuildingKind::Temple => Some([9.0, 2.0]),
        _ => None,
    }
}

impl Play {
    /// Some club around him is full of people.
    pub fn at_party(&self) -> bool {
        self.streets.as_ref().is_some_and(Streets::is_watched)
    }

    /// Prefers people in a club to passing traffic. Whoever is beside its door has to look away from
    /// it, so that the club is really behind them.
    pub fn selfie(&self, turn: usize, recent: &[usize]) -> Option<Shot> {
        let streets = self.streets.as_ref().filter(|it| !it.stay_away)?;
        let near = self.view().eye;
        let mut shots = Vec::new();
        let mut consider = |figure: &Figure, outing: Outing| {
            let shot = streets.portrait(figure, outing, turn);
            let far = shot.eye.distance(near);
            if !(1.4..NEAR).contains(&far) || recent.contains(&shot.person) || self.is_walled(shot.target, shot.eye) {
                return;
            }
            let priority = match outing {
                Outing::Door(_) => 0,
                Outing::Party(_) => 1,
                Outing::Ride if !turn.is_multiple_of(3) => 2,
                Outing::Street => 3,
                Outing::Ride => 4,
            };
            shots.push((priority, shot));
        };
        if let Some(party) = &streets.party {
            for (figure, club) in party.photographers() {
                consider(figure, Outing::Party(club));
            }
        }
        for figure in streets.riders() {
            consider(figure, Outing::Ride);
        }
        let here = self.status().place;
        let clubs: Vec<_> = self.land().settled.lots.iter()
            .filter(|it| matches!(it.kind, BuildingKind::NightClub | BuildingKind::Merak) && it.front.distance_squared(here) < 65.0_f32.powi(2))
            .collect();
        for figure in streets.strolling() {
            let head = figure.head();
            let door = clubs.iter().find(|it| {
                let front = vec3(it.front.x, it.level + 1.6, it.front.y);
                let toward = front - head.w_axis.truncate();
                (3.0..20.0).contains(&toward.length()) && head.z_axis.truncate().dot(toward.normalize()) < -0.84
            });
            consider(figure, door.map_or(Outing::Street, |it| Outing::Door(it.owner)));
        }
        let best = shots.iter().map(|it| it.0).min()?;
        shots.retain(|it| it.0 == best);
        Some(shots.swap_remove(turn % shots.len()).1)
    }

    /// Somebody close to him holds their phone up to a sight that they can see from there.
    pub fn sight(&self, turn: usize, recent: &[usize]) -> Option<Shot> {
        let streets = self.streets.as_ref().filter(|it| !it.stay_away)?;
        let near = self.view().eye;
        let heads: Vec<(Vec3, &Figure)> = streets.strolling().map(|it| (it.head().w_axis.truncate(), it))
            .filter(|(head, it)| head.distance(near) < NEAR && !recent.contains(&streets.looks[it.look].person)).collect();
        let mut shots = Vec::new();
        for lot in &self.land().settled.lots {
            let Some([high, low]) = sight(lot.kind) else { continue };
            let middle = lot.front + lot.into * 0.5 * lot.depth;
            // From closer than that one does not see all of it, and from farther away not much.
            let reach = 0.9 * high + 0.4 * lot.depth..5.0 * high + lot.depth;
            for (head, figure) in &heads {
                let toward = middle - Vec2::new(head.x, head.z);
                if !reach.contains(&toward.length()) {
                    continue;
                }
                // At arm's length, so that nobody has their own nose on it.
                let ahead = toward.normalize();
                let eye = *head + 0.55 * vec3(ahead.x, 0.0, ahead.y);
                let at = |up: f32| vec3(middle.x, lot.level + up, middle.y);
                // Its own walls stand around it: what counts is what there is on the way to them.
                let way = at(0.6 * high) - eye;
                let until = eye + way * (1.0 - (0.75 * lot.depth / toward.length()).min(0.8));
                if self.is_walled(eye, until) {
                    continue;
                }
                let look = &streets.looks[figure.look];
                let rises = |up: f32| ((lot.level + up - eye.y) / toward.length()).atan();
                let fov = (1.35 * (rises(high) - rises(low))).clamp(0.45, 1.3);
                shots.push(Shot { eye, target: at(0.5 * (high + low)), fov, subject: Subject::Sight(lot.owner), woman: look.sex == Sex::Female, person: look.person });
            }
        }
        (!shots.is_empty()).then(|| shots.swap_remove(turn % shots.len()))
    }

    /// Somebody who stands at the side of the road films what has just happened there. After that
    /// nobody does so again.
    pub fn street_shot(&mut self)->Option<Shot>{
        self.streets.as_mut()?.footage(&self.around)
    }

    pub fn onlooker(&mut self, turn: usize) -> Option<Shot> {
        let wreck = self.wreck?;
        let age = self.time - wreck.since;
        if !(0.0..STARES[1]).contains(&age) {
            self.wreck = None;
            return None;
        }
        let car = self.cars.iter().find(|it| it.key == wreck.key)?;
        if age < STARES[0] {
            return None;
        }
        let (place, _) = car.shown(0.0);
        let looks = &self.streets.as_ref().filter(|it| !it.stay_away)?.looks;
        let person = turn * 7 + 3;
        let woman = looks.get(person % looks.len().max(1)).is_some_and(|it| it.sex == Sex::Female);
        let target = place + 0.5 * Vec3::Y;
        // From all around it, but first of all from where nobody has to stand in the way.
        let shot = (0..12).find_map(|step| {
            let angle = 2.399_963 * (turn + step) as f32;
            let far = 6.0 + (step % 4) as f32;
            let spot = place + far * vec3(angle.cos(), 0.0, angle.sin());
            let ground = self.surface_below(spot + 2.0 * Vec3::Y).filter(|it| (it.y - place.y).abs() < 1.6)?;
            let eye = ground + 1.55 * Vec3::Y;
            (!self.is_walled(target, eye) && self.view().eye.distance(eye) > 1.0).then_some(eye)
        });
        self.wreck = None;
        shot.map(|eye| Shot { eye, target, fov: 0.95, subject: Subject::Crash, woman, person })
    }
}

impl Streets {
    fn portrait(&self, figure: &Figure, outing: Outing, turn: usize) -> Shot {
        let look = &self.looks[figure.look];
        let head = figure.head();
        let face = head.transform_point3(vec3(0.0, 0.075, 0.09) * look.size);
        let side = if turn.is_multiple_of(2) { -1.0 } else { 1.0 };
        let forward = (head.z_axis.truncate() * vec3(1.0, 0.0, 1.0)).normalize_or(Vec3::Z);
        let left = Vec3::Y.cross(forward) * side;
        let (reach, across, high, aim) = match outing {
            Outing::Ride => (0.76, 0.42, 0.02, -0.22),
            Outing::Door(_) => (0.72, 0.12, -0.18, 0.09),
            _ => (0.64, 0.23, -0.09, -0.06),
        };
        Shot {
            eye: face + forward * reach + left * across + Vec3::Y * high,
            target: face + left * 0.11 + Vec3::Y * aim,
            fov: 1.28,
            subject: Subject::Selfie(outing),
            woman: look.sex == Sex::Female,
            person: look.person,
        }
    }
}
