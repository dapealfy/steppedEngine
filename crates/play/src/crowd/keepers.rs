//! Who is in a shop while the player is close to it: somebody behind the counter, who greets
//! those who come in, and a few others who look for something to buy.

use glam::{Vec2, Vec3, vec2, vec3};
use studio_assets::crowd::{Passers, Sex};
use studio_core::{BuildingKind, right_of};
use studio_town::{Facts, Lot};

use super::mind::Cue;
use super::streets::Player;
use super::voice::{Speech, Throat, Voices};
use super::wardrobe::{shop_shirt, suits_staff};
use super::{Doing, Figure, Luck, Manner, Steering, Streets, dress};
use crate::land::Surroundings;
use crate::math::{heading_of, smoothing, turn_between};

/// Whoever is this close to a counter finds people in the shop, who are not there any more
/// once they are this far away, in metres.
const COMES: f32 = 46.0;
const GOES: f32 = 60.0;
/// So many times farther in a harbour, where no walls hide them.
const OPEN: f32 = 2.6;
/// From the cash register to the place behind it, and down to the floor.
const BEHIND: f32 = 0.86;
const COUNTER: f32 = 1.05;
/// So close they notice who comes in, and so far away they have forgotten them.
const NOTICES: f32 = 6.5;
const FORGETS: f32 = 18.0;
/// Whoever looks at the shelves only notices who stands next to them.
const CLOSE: f32 = 2.0;
/// How many of the places for customers are taken, more or less.
const TAKEN: f32 = 0.55;

pub(super) struct Shop {
    register: Vec3,
    /// How many times farther away its people are seen than those in other shops.
    reach: f32,
    /// The first one stands behind the counter.
    people: Vec<Somebody>,
}

struct Somebody {
    figure: Figure,
    steering: Steering,
    level: f32,
    serves: bool,
    throat: Throat,
    luck: Luck,
    chance: f32,
    doing: Doing,
    /// Seconds since they began that, and since they are there.
    since: f32,
    time: f32,
    speech: Option<Speech>,
    greeted: bool,
}

impl Shop {
    fn open(streets: &Streets, lot: &Lot, facts: &Facts) -> Option<Self> {
        let register = facts.register?;
        let mut luck = Luck::new(0x5709 ^ u64::from(lot.seed));
        // Customers stand to the right of the counter.
        let right = right_of(lot.into);
        let aside = vec3(right.x, 0.0, right.y);
        let behind = register - aside * BEHIND - Vec3::Y * COUNTER;
        let mut people = vec![Somebody::new(streets, (behind, right), Some(facts.shirt), &mut luck)?];
        for &place in &facts.customers {
            if luck.chance(TAKEN) {
                people.extend(Somebody::new(streets, place, None, &mut luck));
            }
        }
        Some(Self { register, reach: reach(lot), people })
    }

    pub fn show(&self, passers: &mut Passers) {
        self.people.iter().for_each(|it| it.figure.show(passers));
    }

    /// What they say right now, and from where.
    pub fn says(&self) -> impl Iterator<Item = (&Speech, Vec3)> {
        self.people.iter().filter_map(|it| Some((it.speech.as_ref()?, it.face())))
    }

    /// Takes from the way that somebody goes what would lead them into these people.
    pub fn bump(&self, feet: Vec3, wish: &mut Vec2, velocity: &mut Vec3) {
        const TOUCH: f32 = 0.46;
        for it in self.people.iter().filter(|it| (feet.y - it.level).abs() < 1.3) {
            let away = vec2(feet.x, feet.z) - it.steering.place;
            let far = away.length();
            if far > TOUCH {
                continue;
            }
            let way = away / far.max(1e-3);
            *wish += way * (-wish.dot(way)).max(0.0);
            let toward = -(velocity.x * way.x + velocity.z * way.y);
            if toward > 0.0 {
                velocity.x += way.x * toward;
                velocity.z += way.y * toward;
            }
        }
    }
}

impl Somebody {
    /// Somebody at a place, who faces that way, and wears the shirt of the shop if they work there.
    fn new(streets: &Streets, (feet, way): (Vec3, Vec2), shirt: Option<[u8; 3]>, luck: &mut Luck) -> Option<Self> {
        let mut luck = Luck::new(luck.draw());
        let fits = |it: &usize| shirt.is_none() || suits_staff(&streets.looks[*it]);
        let fits: Vec<usize> = streets.street.iter().copied().filter(fits).collect();
        let index = *fits.get((luck.share() * fits.len() as f32) as usize)?;
        let look = &streets.looks[index];
        let level = feet.y;
        let place = vec2(feet.x, feet.z);
        let steering = Steering { place, heading: heading_of(vec3(way.x, 0.0, way.y)), ..Steering::default() };
        let chance = luck.share();
        let width = if look.sex == Sex::Female { 0.034 } else { 0.056 };
        let clothes = dress(look, &mut luck);
        let clothes = shirt.map_or(clothes, |it| shop_shirt(clothes, it));
        let manner = Manner { arms: 0.9, width, seed: chance, ..Manner::default() };
        let throat = streets.voices.throat(look, &mut luck);
        Some(Self {
            figure: Figure::new((index, look), streets.bones[index].clone(), clothes, manner, &steering, |_| level),
            steering,
            level,
            serves: shirt.is_some(),
            throat,
            chance,
            doing: Doing::Nothing,
            since: luck.between(0.0, 3.0),
            time: luck.between(0.0, 60.0),
            speech: None,
            greeted: false,
            luck,
        })
    }

    fn face(&self) -> Vec3 {
        vec3(self.steering.place.x, self.level + 1.55, self.steering.place.y)
    }

    fn begin(&mut self, doing: Doing) {
        (self.doing, self.since) = (doing, 0.0);
    }

    fn update(&mut self, player: &Player, voices: &mut Voices, seconds: f32) {
        self.since += seconds;
        self.time += seconds;
        let way = player.feet + Vec3::Y * 1.55 - self.face();
        let away = way.length();
        let notices = if self.serves { NOTICES } else { CLOSE };
        let sees = player.on_foot && away < notices && (player.feet.y - self.level).abs() < 0.5;
        if sees && self.serves && !self.greeted {
            self.greeted = true;
            self.begin(Doing::Wave);
            self.speech = Some(voices.speak(self.throat, Cue::Hello, &mut self.luck));
        }
        self.greeted &= away < FORGETS;
        if self.since >= self.doing.lasts(self.chance) {
            let next = match (self.serves, sees) {
                (true, true) => [Doing::Nothing, Doing::Listen, Doing::Hip, Doing::Listen],
                (true, false) => [Doing::Phone, Doing::Around, Doing::Nothing, Doing::Fold],
                (false, _) => [Doing::Nothing, Doing::Hip, Doing::Phone, Doing::Hair],
            };
            let next = *self.luck.pick(&next);
            self.begin(next);
        }
        let turn = turn_between(self.steering.heading, heading_of(way));
        // Otherwise their eyes go along the shelves, from one to the next.
        let slow = (self.time * 0.33 + self.chance * 9.0).sin();
        let wander = if self.serves { vec2(0.28 * slow, -0.06) } else { vec2(0.5 * slow, -0.22 + 0.26 * (self.time * 0.21).sin()) };
        let looks = if sees && turn.abs() < 1.7 {
            vec2(-turn.clamp(-1.2, 1.2), (way.y / vec2(way.x, way.z).length().max(0.3)).atan().clamp(-0.5, 0.4))
        } else {
            wander
        };
        self.steering.gaze += (looks - self.steering.gaze) * smoothing(seconds, 0.22);
        let level = self.level;
        self.figure.follow(&self.steering, &self.doing.at(self.since, self.chance), |_| level, seconds);
        if let Some(speech) = &mut self.speech {
            speech.since += seconds;
        }
        self.speech = self.speech.filter(|it| !it.is_over());
        self.figure.mien.voice = self.speech.as_ref().map_or(0.0, |it| voices.mouth(it));
    }
}

fn reach(lot: &Lot) -> f32 {
    if lot.kind == BuildingKind::Harbour { OPEN } else { 1.0 }
}

impl Streets {
    /// Lets people be in the shop that the player is closest to.
    pub fn mind_the_shop(&mut self, around: &Surroundings, player: &Player, seconds: f32) {
        if self.shop.as_ref().is_some_and(|it| it.register.distance(player.feet) > GOES * it.reach) {
            self.shop = None;
        }
        self.looks_for_shops -= seconds;
        if self.looks_for_shops <= 0.0 && !self.street.is_empty() {
            self.looks_for_shops = 0.6;
            let settled = &around.land.settled;
            let far = |(lot, facts): &(&Lot, &Facts)| facts.register.map_or(f32::MAX, |it| it.distance(player.feet) / reach(lot));
            let close = settled.lots.iter().zip(&settled.facts).min_by(|a, b| far(a).total_cmp(&far(b)));
            if let Some((lot, facts)) = close.filter(|it| far(it) < COMES)
                && self.shop.as_ref().map(|it| it.register) != facts.register
            {
                self.shop = Shop::open(self, lot, facts);
            }
        }
        if let Some(shop) = &mut self.shop {
            shop.people.iter_mut().for_each(|it| it.update(player, &mut self.voices, seconds));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use studio_core::{Building, HeightField, Network, Scene, Swell};
    use studio_town::Settled;

    use super::*;
    use crate::land::Land;

    /// Behind the counter, on the floor of the shop, and facing whoever comes to it.
    #[test]
    fn somebody_stands_behind_the_counter_of_every_shop() {
        let file = studio_assets::library_folder().join(studio_assets::crowd::FILE);
        let Ok(looks) = studio_assets::crowd::wardrobe(&file).map(|it| it.looks(1)) else { return };
        for (kind, turn) in [(BuildingKind::MiniMart, 0.0), (BuildingKind::GasStation, 1.3), (BuildingKind::Harbour, 0.0)] {
            let mut scene = Scene::new(1024.0);
            scene.buildings.push(Building::new(kind, vec2(64., 64.), turn, 1));
            let heights = Arc::new(HeightField::level(1024.0, 513));
            let roads = Arc::new(Network::default());
            let settled = Arc::new(Settled::new(&scene, &roads, &heights, &[]));
            let register = settled.facts[0].register.expect("shops have one");
            let right = right_of(settled.lots[0].into);
            let land = Land { heights, roads, settled, sea: None, pools: Vec::new(), swell: Swell::default() };
            let around = Surroundings::new(Arc::new(land));
            let mut streets = Streets::new(looks.clone(), 7);
            let feet = register + vec3(right.x, 0.0, right.y) * 1.3 - Vec3::Y * COUNTER;
            let player = Player { feet, velocity: Vec2::ZERO, on_foot: true, car: None };
            for _ in 0..90 {
                streets.mind_the_shop(&around, &player, 1.0 / 30.0);
            }
            let keeper = &streets.shop.as_ref().expect("the counter is close").people[0];
            assert!(keeper.greeted);
            let head = keeper.figure.now.transform_point3(keeper.figure.joints()[super::super::bones::HEAD].place);
            assert!((1.2..2.0).contains(&(head.y - keeper.level)), "{kind:?}: their head is {} m up", head.y - keeper.level);
            assert!((1.8..2.6).contains(&vec2(head.x, head.z).distance(vec2(feet.x, feet.z))), "{kind:?} {head} {feet}");
        }
    }
}
