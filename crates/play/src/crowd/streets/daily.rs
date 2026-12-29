//! What the hour and the weather have people do. In the morning, at noon and in the evening
//! they go for something to eat, between that to work, later out, and at night home: each to a
//! house of that kind close by, in front of which they stand for a while. In the rain they look
//! for a roof. They get there as they get anywhere: along the pavements, over the crossings and
//! out of the way of cars, and where no such house is close they go on as before.

use super::*;

/// So far away a house may be that somebody goes to, in metres, and so close to it they have
/// arrived.
const REACH: f32 = 60.0;
const ARRIVED: f32 = 1.65;
/// From so close they walk straight to it, if nothing is in the way.
const STRAIGHT: f32 = 7.5;
/// Seconds after which somebody who has not arrived gives it up.
const GIVES_UP: f32 = 55.0;
/// How high above their feet a roof may be that keeps the rain off, in metres.
const ROOF: f32 = 9.0;
/// Metres a second at which they run for it.
const RUNS: f32 = 2.6;

/// The hour of the day, and whether it rains.
#[derive(Default)]
pub(super) struct Day {
    pub hour: f32,
    pub raining: bool,
}

impl Streets {
    /// Tells everybody the hour of the day, and how hard it rains, from 0 to 1.
    pub(crate) fn weather(&mut self, hour: f32, rain: f32) {
        self.day = Day { hour, raining: rain > 0.08 };
    }
}

/// Where somebody is on their way to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Stop {
    Home,
    Work,
    Food,
    Leisure,
    Shelter,
}

/// What the hour has somebody with this number do. Not everybody keeps the same hours, and
/// one in seven works at night.
fn shift(hour: f32, id: u32) -> Stop {
    let own = hour + (id % 5) as f32 * 0.4 + if id.is_multiple_of(7) { 12.0 } else { 0.0 };
    match (own % 24.0) as u32 {
        6..=8 | 12..=13 | 18..=19 => Stop::Food,
        9..=11 | 14..=17 => Stop::Work,
        20..=22 => Stop::Leisure,
        _ => Stop::Home,
    }
}

pub(super) struct Routine {
    home: Vec2,
    visit: Stop,
    /// Where they are going, and for how many seconds they still stand there.
    goal: Option<Vec2>,
    pause: f32,
    /// Seconds until they look for a place again, and since they set out.
    check: f32,
    elapsed: f32,
    /// They have been where they wanted to go, and are on their way back.
    returning: bool,
    /// It rains, and they stand under a roof.
    wet: bool,
    covered: bool,
}

/// Whether there is a roof over a place at that height.
fn roof(around: &Surroundings, place: Vec2, level: f32) -> bool {
    let ray = Ray::new(Vector::new(place.x, level + 1.72, place.y), Vector::Y);
    around.world.cast_ray(&ray, ROOF, true, QueryFilter::only_fixed().exclude_sensors()).is_some()
}

impl Routine {
    pub(super) fn new(home: Vec2) -> Self {
        Self { home, visit: Stop::Home, goal: None, pause: 0.0, check: 0.0, elapsed: 0.0, returning: false, wet: false, covered: false }
    }

    /// Where the hour and the weather send them.
    pub(super) fn visits(&self) -> Stop {
        self.visit
    }

    /// Whether they stand where they wanted to go.
    pub(super) fn rests(&self) -> bool {
        self.pause > 0.0
    }

    /// Makes up the mind of somebody with that number, who stands at a place at that height, where
    /// to go. The last time was `seconds` ago.
    pub(super) fn update(&mut self, sight: &Sight<'_>, day: &Day, plan: &Plan, id: u32, (place, level): (Vec2, f32), seconds: f32) {
        self.check -= seconds;
        self.elapsed += seconds;
        let visit = if day.raining {
            Stop::Shelter
        } else if self.returning {
            Stop::Home
        } else {
            shift(day.hour, id)
        };
        if self.wet != day.raining || self.visit != visit {
            (self.check, self.goal, self.pause, self.elapsed) = (0.0, None, 0.0, 0.0);
            (self.wet, self.visit, self.covered) = (day.raining, visit, false);
        }
        if self.check <= 0.0 && self.wet {
            self.covered = roof(sight.around, place, level);
            if self.covered {
                (self.goal, self.pause, self.check) = (Some(place), 2.0, 1.2);
                return;
            }
        }
        if self.pause > 0.0 {
            self.pause -= seconds;
            if self.pause <= 0.0 {
                self.returning = !self.returning && self.visit != Stop::Home;
                (self.goal, self.check, self.elapsed) = (None, 3.0, 0.0);
            }
            return;
        }
        if !matches!(plan, Plan::Stand { .. } | Plan::Stroll | Plan::Beach { .. }) {
            return;
        }
        if let Some(at) = self.goal {
            if place.distance(at) < ARRIVED && !self.wet {
                let stays = match visit {
                    Stop::Work => 34.0,
                    Stop::Food => 18.0,
                    Stop::Home => 22.0,
                    _ => 12.0,
                };
                self.pause = stays + (id % 11) as f32;
                return;
            }
            if self.elapsed > GIVES_UP {
                (self.goal, self.check, self.elapsed) = (None, 5.0, 0.0);
            }
        }
        if self.check > 0.0 {
            return;
        }
        self.check = if self.wet { 1.3 } else { 6.0 + (id % 6) as f32 };
        if self.wet {
            // Under the eaves close by, also along a road without a shop.
            for step in 0..12 {
                let at = place + Vec2::from_angle(step as f32 * 2.4) * (1.6 + 0.42 * step as f32);
                if roof(sight.around, at, level) && free(sight.around, at, level + 0.08) && safe(sight, place, at, level) {
                    self.goal = Some(at);
                    return;
                }
            }
        }
        if self.goal.is_some() {
            return;
        }
        use BuildingKind::*;
        let accepts = |kind| match visit {
            Stop::Home => matches!(kind, House | Compound | Guesthouse | Villa | Cottage),
            Stop::Work => matches!(kind, Office | Shophouses | Harbour | GasStation | Hall | MiniMart | ClothesShop | FastFood | Pawnshop | FleaMarket),
            Stop::Food => matches!(kind, Cafe | FastFood | MiniMart | Warung | Komang | Shophouses),
            Stop::Leisure => matches!(kind, Park | Square | Cinema | ClothesShop | NightClub | Merak | Temple | FleaMarket),
            Stop::Shelter => matches!(kind, Cafe | FastFood | Shophouses | Warung | MiniMart | GasStation | Komang),
        };
        let mut best = 52.0;
        for lot in &sight.land.settled.lots {
            if !accepts(lot.kind) || (lot.street - level).abs() > 3.5 || place.distance_squared(lot.front) > REACH * REACH {
                continue;
            }
            // In front of it, each a little beside the next one.
            let target = lot.front - lot.into * lot.verge.max(0.85) + right_of(lot.into) * ((id % 5) as f32 * 0.65 - 1.3);
            let score = place.distance(target) + ((lot.seed ^ id) % 13) as f32;
            if score < best && place.distance(target) > 2.0 {
                (self.goal, best) = (Some(target), score);
            }
        }
        if self.returning && self.goal.is_none() {
            self.goal = Some(self.home);
        }
        self.elapsed = 0.0;
    }

    /// What they do with their hands where they stand.
    pub(super) fn activity(&self) -> Option<Doing> {
        if self.covered {
            return Some(Doing::Fold);
        }
        if self.wet {
            return Some(Doing::Hair);
        }
        if self.pause <= 0.0 {
            return None;
        }
        Some(match (self.visit, (self.pause as usize / 5) % 3) {
            (Stop::Work, 0) => Doing::Watch,
            (Stop::Work, _) => Doing::Call,
            (Stop::Food, 0) => Doing::Give,
            (Stop::Food, _) => Doing::Phone,
            (Stop::Leisure, 0) => Doing::Film,
            (_, 0) => Doing::Hip,
            (_, 1) => Doing::Around,
            _ => Doing::Fold,
        })
    }
}

/// Whether the straight way between two places leads over no road and through no water, and
/// nothing stands on it.
fn safe(sight: &Sight<'_>, from: Vec2, to: Vec2, level: f32) -> bool {
    let dry = (1..=4).all(|step| {
        let at = from.lerp(to, step as f32 * 0.25);
        sight.land.roads.at_streets(at, level).is_none_or(|it| it.edge > -0.55) && sight.land.sea.is_none_or(|sea| sight.land.ground(at) > sea)
    });
    dry && encounter::clear(sight.around, vec3(from.x, level, from.y), vec3(to.x, level, to.y))
}

impl Passerby {
    /// Where what they are up to takes them, as long as their speed. Without an answer they go
    /// where they were going anyway.
    pub(super) fn errand(&mut self, sight: &Sight<'_>) -> Option<Vec2> {
        if self.flees > 0.0 || self.mind.deed().is_some() || self.contact.officer {
            return None;
        }
        let place = self.steering.place;
        if self.routine.wet && !self.routine.covered {
            // Nobody stands about in the rain.
            self.hastes = 0.5;
            if matches!(self.plan, Plan::Stand { .. }) {
                self.resume(sight.land);
            }
        }
        if !matches!(self.plan, Plan::Stroll | Plan::Stand { .. } | Plan::Beach { .. }) {
            return None;
        }
        let goal = self.routine.goal?;
        if self.routine.pause > 0.0 {
            self.faces = Some(goal);
            return Some(Vec2::ZERO);
        }
        let to = goal - place;
        if to.length() < STRAIGHT && safe(sight, place, goal, self.level) {
            return Some(to.normalize_or_zero() * if self.routine.wet { RUNS } else { self.pace });
        }
        // Along the pavement, on the side that leads there.
        if matches!(self.plan, Plan::Stroll)
            && let Some((_, out)) = edge_and_way(sight.land, place, self.level)
        {
            let along = right_of(out).dot(to);
            if along.abs() > 4.0 {
                self.side = along.signum();
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hour_sends_people_to_eat_to_work_out_and_home() {
        assert_eq!(shift(7.0, 5), Stop::Food);
        assert_eq!(shift(10.0, 5), Stop::Work);
        assert_eq!(shift(12.0, 5), Stop::Food);
        assert_eq!(shift(21.0, 5), Stop::Leisure);
        assert_eq!(shift(23.0, 5), Stop::Home);
        // One in seven has the night shift.
        assert_ne!(shift(10.0, 7), Stop::Work);
    }
}
