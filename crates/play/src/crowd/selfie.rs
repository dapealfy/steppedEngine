//! A second, hand-held viewpoint for Pamer. Use the pose that went to the renderer
//! this frame, including the rider's lean and the dancer's current step.

use glam::{Vec3, vec3};
use studio_assets::crowd::Sex;
use studio_core::{BuildingKind, Id};

use super::{Figure, Streets};
use crate::Play;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outing {
    Ride,
    Street,
    Door(Id),
    Party(Id),
}

pub struct Selfie {
    pub eye: Vec3,
    pub target: Vec3,
    pub outing: Outing,
    pub woman: bool,
    pub person: usize,
}

impl Play {
    pub fn at_party(&self) -> bool {
        self.streets.as_ref().is_some_and(Streets::is_watched)
    }

    /// Prefer people at the club to passing traffic. Anyone beside a door has to
    /// be facing out, so that the club will actually be behind them.
    pub fn selfie(&self, turn: usize, recent: &[usize]) -> Option<Selfie> {
        let streets = self.streets.as_ref()?;
        if streets.stay_away || self.story().is_some_and(|it| it.leads()) {
            return None;
        }
        let near = self.view().eye;
        let mut shots = Vec::new();
        let mut consider = |figure: &Figure, outing: Outing| {
            let shot = streets.portrait(figure, outing, turn);
            let far = shot.eye.distance(near);
            if !(1.4..38.0).contains(&far) || recent.contains(&shot.person) || self.is_walled(shot.target, shot.eye) {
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
}

impl Streets {
    fn portrait(&self, figure: &Figure, outing: Outing, turn: usize) -> Selfie {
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
        Selfie {
            eye: face + forward * reach + left * across + Vec3::Y * high,
            target: face + left * 0.11 + Vec3::Y * aim,
            outing,
            woman: look.sex == Sex::Female,
            person: look.person,
        }
    }
}
