//! Who is in the shops around the player: somebody behind the counter, who greets
//! those who come in, a few others who look for something to buy, and in restaurants those who
//! eat there, see diners.rs. The player can turn to whoever serves there as to anybody in the streets: they answer him, let him have it if he taunts them, and
//! some of them trade with him.

use glam::{Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use studio_assets::crowd::{Passers, Sex};
use studio_core::cliff_temple::{TICKETS, plan};
use studio_core::{BuildingKind, right_of};
use studio_town::{Facts, Lot};

use super::diners::Diner;
use super::mind::Cue;
use super::streets::{Player, Prompt, Word};
use super::voice::{Speech, Throat, Voices};
use super::wardrobe::{shop_shirt, suits_staff};
use super::{Doing, Figure, Luck, Manner, Steering, Streets, dress};
use crate::fishing::Counter;
use crate::land::Surroundings;
use crate::math::{heading_of, smoothing, turn_between};

/// Whoever is this close to a counter finds people in the shop, in metres, and to whoever works in a small shop beside
/// the street, into which one only looks from the pavement. They are not there any more once he is so many times
/// farther away.
const COMES: f32 = 46.0;
const NEXT_DOOR: f32 = 24.0;
const GOES: f32 = 1.3;
/// So many times farther in a harbour and at a flea market, where no walls hide them.
const OPEN: f32 = 2.6;
/// In so many shops there are people at once.
pub(super) const SHOPS: usize = 4;
/// Everybody who serves has a number, and each of these shops has so many of them.
const EACH: u32 = 64;
/// From the cash register to the place behind it, and down to the floor.
const BEHIND: f32 = 0.86;
const COUNTER: f32 = 1.05;
/// So close they notice who comes in, in a small shop as well, and so far away they have forgotten them.
const NOTICES: f32 = 6.5;
const NOTICES_NEXT_DOOR: f32 = 3.8;
const FORGETS: f32 = 18.0;
/// Whoever looks at the shelves only notices who stands next to them, and of those behind the long counter of a restaurant
/// only the one before whom he stands.
const CLOSE: f32 = 2.0;
/// How many of the places for customers are taken, more or less.
const TAKEN: f32 = 0.55;
/// Whoever is so close to where one stands at the fish market sells there, in metres.
const STALL: f32 = 3.0;
/// Seconds for which whoever serves is cross with a player who has taunted them, and after which a talk is
/// over that he has not gone on with.
const SORE: f32 = 45.0;
const LAPSES: f32 = 25.0;
/// How far the corners of their mouth go up as long as they talk with him.
const SMILES: f32 = 0.5;

pub(super) struct Shop {
    /// Its cash register, or where the first one works in a shop without one.
    at: Vec3,
    /// From how far away one sees its people.
    reach: f32,
    /// The first one stands behind the counter, and behind them come those at other counters.
    people: Vec<Somebody>,
    /// Those who sit and eat there.
    diners: Vec<Diner>,
}

pub(super) struct Somebody {
    figure: Figure,
    steering: Steering,
    level: f32,
    serves: bool,
    /// So close they notice somebody.
    notices: f32,
    throat: Throat,
    luck: Luck,
    chance: f32,
    doing: Doing,
    /// Seconds since they began that, and since they are there.
    since: f32,
    time: f32,
    speech: Option<Speech>,
    greeted: bool,
    /// What the player can trade with them, if anything.
    counter: Option<Counter>,
    /// Seconds for which they still look back at him, who has turned to them, and are cross with him.
    seen: f32,
    cross: f32,
    /// What he has said in this talk so far, a bit for each kind of it, seconds since the last of it, and
    /// whether they know him from another one.
    heard: u16,
    quiet: f32,
    knows: bool,
    /// What they are about to answer, and seconds until then.
    owes: Option<(Cue, f32)>,
}

impl Shop {
    /// The people of a shop, or of that part of a large site.
    fn open(streets: &Streets, lot: &Lot, facts: &Facts, (at, reach): (Vec3, f32)) -> Option<Self> {
        let closest = |place: Vec3| facts.gatherings.iter().copied().min_by(|a, b| a.distance(place).total_cmp(&b.distance(place)));
        let here = |place: Vec3| closest(place).is_none_or(|it| it == at);
        let mut luck = Luck::new(0x5709 ^ u64::from(lot.seed) ^ if facts.gatherings.is_empty() { 0 } else { u64::from(at.x.to_bits()) });
        let mut people = Vec::new();
        if let Some(register) = facts.register {
            // Customers stand to the right of the counter.
            let right = right_of(lot.into);
            let behind = register - vec3(right.x, 0.0, right.y) * BEHIND - Vec3::Y * COUNTER;
            let keeper = Somebody::new(streets, (behind, right), Some(facts.shirt), &mut luck)?;
            people.push(Somebody { counter: Counter::behind_register(lot.kind), ..keeper });
        }
        for &(place, way, shirt) in facts.keepers.iter().filter(|it| here(it.0)) {
            let market = facts.market.filter(|it| it.distance(place) < STALL).map(|_| Counter::Market);
            let tickets = || (lot.kind == BuildingKind::CliffTemple && plan(place.xz()).distance(TICKETS) < STALL).then_some(Counter::Tickets);
            let counter = market.or_else(tickets);
            people.extend(Somebody::new(streets, (place, way), Some(shirt), &mut luck).map(|it| Somebody { counter, ..it }));
        }
        for &place in facts.customers.iter().filter(|it| here(it.0)) {
            if luck.chance(TAKEN) {
                people.extend(Somebody::new(streets, place, None, &mut luck));
            }
        }
        let meal = lot.kind != BuildingKind::CliffTemple;
        let mut diners: Vec<Diner> = facts.guests.iter().filter(|it| here(it.0)).filter_map(|&it| Diner::new(streets, it, meal, &mut luck)).collect();
        Diner::meet(&mut diners);
        if facts.register.is_none() {
            let notices = if lot.kind == BuildingKind::FastFood { CLOSE } else { NOTICES_NEXT_DOOR };
            people.iter_mut().filter(|it| it.serves).for_each(|it| it.notices = notices);
        }
        Some(Self { at, reach, people, diners })
    }

    /// How far away that is, as a share of how far one sees its people.
    fn away(&self, feet: Vec3) -> f32 {
        self.at.distance(feet) / self.reach
    }

    pub fn show(&self, passers: &mut Passers) {
        self.people.iter().for_each(|it| it.figure.show(passers));
        self.diners.iter().for_each(|it| it.show(passers));
    }

    /// The numbers of all who serve here, and where their heads are. It is the shop with that number.
    fn keepers(&self, shop: usize) -> impl Iterator<Item = (u32, Vec3)> {
        let first = u32::MAX - shop as u32 * EACH;
        let people = self.people.iter().take(EACH as usize).enumerate().filter(|it| it.1.serves);
        people.map(move |(index, it)| (first - index as u32, it.head()))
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
        let mut figure = Figure::new((index, look), streets.bones[index].clone(), clothes, manner, &steering, |_| level);
        figure.blow(None);
        Some(Self {
            figure,
            steering,
            level,
            serves: shirt.is_some(),
            notices: if shirt.is_some() { NOTICES } else { CLOSE },
            throat,
            chance,
            doing: Doing::Nothing,
            since: luck.between(0.0, 3.0),
            time: luck.between(0.0, 60.0),
            speech: None,
            greeted: false,
            counter: None,
            seen: 0.0,
            cross: 0.0,
            heard: 0,
            quiet: 0.0,
            knows: false,
            owes: None,
            luck,
        })
    }

    fn face(&self) -> Vec3 {
        vec3(self.steering.place.x, self.level + 1.55, self.steering.place.y)
    }

    /// Where their head is.
    pub fn head(&self) -> Vec3 {
        if self.figure.joints().is_empty() {
            return self.face();
        }
        self.figure.head().transform_point3(vec3(0.0, 0.08, 0.04))
    }

    /// What the player takes them for.
    pub fn kind(&self) -> &'static str {
        match self.counter {
            Some(Counter::Market) => "Fish seller",
            Some(Counter::Tickets) => "Ticket seller",
            _ => "Vendor",
        }
    }

    pub fn speech(&self) -> Option<&Speech> {
        self.speech.as_ref()
    }

    pub fn is_cross(&self) -> bool {
        self.cross > 0.0
    }

    pub fn knows(&self) -> bool {
        self.knows
    }

    /// The player has turned to them, and they look back.
    pub fn looks_back(&mut self) {
        self.seen = 0.5;
    }

    /// What the player can say to them now, if they have an ear for him, and what that is called: a
    /// `greeting`, then what there is to say about the `weather`, that he is new here, and goodbye.
    pub fn offers(&self, greeting: Word, weather: Option<Word>) -> Option<(Word, Prompt)> {
        if self.speech.is_some() || self.owes.is_some() {
            return None;
        }
        if self.is_cross() {
            return Some((Word::Sorry, Prompt::Defuse));
        }
        if self.heard == 0 {
            return Some(if self.knows { (Word::Again, Prompt::Greet) } else { (greeting, if self.greeted { Prompt::Respond } else { Prompt::Greet }) });
        }
        let next = weather.into_iter().chain([Word::New]).find(|it| self.heard & 1 << *it as u16 == 0);
        Some(next.map_or((Word::Bye, Prompt::Goodbye), |it| (it, Prompt::Talk)))
    }

    /// The player says that to them, which takes so many seconds, and that is what they answer.
    pub fn hears(&mut self, word: Word, answer: Cue, seconds: f32) {
        if word == Word::Sorry {
            self.cross = 0.0;
        }
        self.heard |= 1 << word as u16;
        (self.owes, self.quiet) = (Some((answer, seconds + self.luck.between(0.25, 0.55))), 0.0);
        self.begin(Doing::Listen);
    }

    /// The player has taunted them. They let him have it, and want to hear that he is sorry.
    pub fn is_taunted(&mut self, voices: &mut Voices) {
        (self.cross, self.owes) = (SORE, None);
        self.tells(Cue::Dares, voices);
    }

    /// Something goes over their counter, with a kind word.
    fn hands_over(&mut self, voices: &mut Voices) {
        self.begin(Doing::Give);
        self.speech = voices.say(self.throat, &[Cue::Bye], &mut self.luck);
    }

    /// Says something to the player, with the hands that go with it.
    fn tells(&mut self, cue: Cue, voices: &mut Voices) {
        self.speech = voices.say(self.throat, &[cue], &mut self.luck).or_else(|| voices.speak(self.throat, cue, &mut self.luck));
        self.begin(match cue {
            Cue::Dares => Doing::Scold,
            Cue::Fine | Cue::Hot | Cue::Wet | Cue::Welcome => Doing::Talk,
            _ => Doing::Wave,
        });
        if self.doing == Doing::Talk {
            // Hands that talk do so for as long as the sentence takes.
            let lasts = self.speech.map_or(0.0, |it| it.lasts);
            self.since = (self.doing.lasts(self.chance) - lasts - 0.4).max(0.0);
        }
        if cue == Cue::Bye {
            (self.heard, self.knows) = (0, true);
        }
    }

    fn begin(&mut self, doing: Doing) {
        (self.doing, self.since) = (doing, 0.0);
    }

    fn update(&mut self, player: &Player, voices: &mut Voices, seconds: f32) {
        self.since += seconds;
        self.time += seconds;
        (self.seen, self.cross, self.quiet) = (self.seen - seconds, self.cross - seconds, self.quiet + seconds);
        let way = player.feet + Vec3::Y * 1.55 - self.face();
        let away = way.length();
        let close = away < self.notices && (player.feet.y - self.level).abs() < 0.5;
        let sees = player.on_foot && (close || self.seen > 0.0);
        if sees && self.serves && !self.greeted {
            self.greeted = true;
            self.tells(Cue::Hello, voices);
        }
        self.greeted &= away < FORGETS;
        if let Some((_, left)) = &mut self.owes {
            *left -= seconds;
        }
        // Whatever they are saying they say to the end.
        let speaks = self.speech.is_some();
        if let Some((cue, _)) = self.owes.take_if(|it| it.1 <= 0.0 && !speaks) {
            self.tells(cue, voices);
        }
        if self.heard != 0 && self.quiet > LAPSES {
            (self.heard, self.knows) = (0, true);
        }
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
        self.figure.mien.smile = if self.heard != 0 && self.cross <= 0.0 { SMILES } else { 0.0 };
    }
}

/// Where a shop is, and from how far away one sees its people, if there are any. A large site has several such places.
fn seen_from<'a>(lot: &Lot, facts: &'a Facts) -> impl Iterator<Item = (Vec3, f32)> + use<'a> {
    let one = match facts.register {
        Some(register) => Some((register, COMES * if matches!(lot.kind, BuildingKind::Harbour | BuildingKind::FleaMarket) { OPEN } else { 1.0 })),
        None => facts.keepers.first().map(|it| (it.0, if lot.kind == BuildingKind::FastFood { COMES } else { NEXT_DOOR })),
    };
    facts.gatherings.iter().map(|it| (*it, COMES * OPEN)).chain(one.filter(|_| facts.gatherings.is_empty()))
}

/// In which shop somebody with that number serves, and who of its people that is. These numbers are the highest that
/// there are, so nobody in the streets has the same.
fn place_of(number: u32) -> (usize, usize) {
    let down = u32::MAX - number;
    ((down / EACH) as usize, (down % EACH) as usize)
}

/// Whoever serves in one of these shops and has that number.
pub(super) fn keeper_in(shops: &mut [Option<Shop>], number: u32) -> Option<&mut Somebody> {
    let (shop, index) = place_of(number);
    shops.get_mut(shop)?.as_mut()?.people.get_mut(index).filter(|it| it.serves)
}

impl Streets {
    /// Whoever serves in one of the shops around the player and has that number.
    pub(super) fn keeper(&self, number: u32) -> Option<&Somebody> {
        let (shop, index) = place_of(number);
        self.shops.get(shop)?.as_ref()?.people.get(index).filter(|it| it.serves)
    }

    /// The numbers of all who serve in them, and where their heads are.
    pub(super) fn keepers(&self) -> impl Iterator<Item = (u32, Vec3)> {
        self.shops.iter().enumerate().filter_map(|(number, it)| Some((number, it.as_ref()?))).flat_map(|(number, it)| it.keepers(number))
    }

    /// What the player can trade with somebody, if they serve in a shop that buys or sells anything.
    pub(crate) fn counter_of(&self, number: u32) -> Option<Counter> {
        self.keeper(number)?.counter
    }

    /// He has traded something with somebody who serves in a shop.
    pub(crate) fn hand_over(&mut self, number: u32) {
        if let Some(it) = keeper_in(&mut self.shops, number) {
            it.hands_over(&mut self.voices);
        }
    }

    /// Lets people be in the shops that the player is closest to.
    pub fn mind_the_shops(&mut self, around: &Surroundings, player: &Player, seconds: f32) {
        for shop in &mut self.shops {
            shop.take_if(|it| it.away(player.feet) > GOES);
        }
        self.looks_for_shops -= seconds;
        if self.looks_for_shops <= 0.0 && !self.street.is_empty() {
            self.looks_for_shops = 0.4;
            let settled = &around.land.settled;
            let all = settled.lots.iter().zip(&settled.facts).flat_map(|(lot, facts)| seen_from(lot, facts).map(move |place| (lot, facts, place)));
            let closed = all.filter_map(|(lot, facts, (at, reach))| {
                let away = at.distance(player.feet) / reach;
                let is_open = || self.shops.iter().flatten().any(|it| it.at == at);
                (away < 1.0 && !is_open()).then_some((away, lot, facts, (at, reach)))
            });
            if let Some((away, lot, facts, place)) = closed.min_by(|a, b| a.0.total_cmp(&b.0)) {
                // The one farthest away has to go for it, if that is much farther.
                let far = |shop: &Option<Shop>| shop.as_ref().map_or(f32::MAX, |it| it.away(player.feet));
                let last = (0..SHOPS).max_by(|a, b| far(&self.shops[*a]).total_cmp(&far(&self.shops[*b])));
                if let Some(last) = last.filter(|it| far(&self.shops[*it]) > away + 0.2) {
                    self.shops[last] = Shop::open(self, lot, facts, place);
                }
            }
        }
        for shop in self.shops.iter_mut().flatten() {
            shop.people.iter_mut().for_each(|it| it.update(player, &mut self.voices, seconds));
            shop.diners.iter_mut().for_each(|it| it.update(seconds));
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
        for (kind, turn) in [(BuildingKind::MiniMart, 0.0), (BuildingKind::GasStation, 1.3), (BuildingKind::Harbour, 0.0), (BuildingKind::ClothesShop, 0.4)] {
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
            let player = Player { feet, velocity: Vec2::ZERO, on_foot: true, car: None, door: None, parked: false };
            for _ in 0..90 {
                streets.mind_the_shops(&around, &player, 1.0 / 30.0);
            }
            let keeper = &streets.shops.iter().flatten().next().expect("the counter is close").people[0];
            assert!(keeper.greeted);
            let head = keeper.figure.now.transform_point3(keeper.figure.joints()[super::super::bones::HEAD].place);
            assert!((1.2..2.0).contains(&(head.y - keeper.level)), "{kind:?}: their head is {} m up", head.y - keeper.level);
            assert!((1.8..2.6).contains(&vec2(head.x, head.z).distance(vec2(feet.x, feet.z))), "{kind:?} {head} {feet}");
        }
    }

    /// Those who sell something beside the street are there as well, in several shops at once.
    #[test]
    fn the_small_shops_around_him_are_open_too() {
        let file = studio_assets::library_folder().join(studio_assets::crowd::FILE);
        let Ok(looks) = studio_assets::crowd::wardrobe(&file).map(|it| it.looks(1)) else { return };
        let mut scene = Scene::new(1024.0);
        for number in 0..5 {
            scene.buildings.push(Building::new(BuildingKind::Shophouses, vec2(20.0 * number as f32, 64.0), 180.0, 10 + number));
        }
        let heights = Arc::new(HeightField::level(1024.0, 513));
        let roads = Arc::new(Network::default());
        let settled = Arc::new(Settled::new(&scene, &roads, &heights, &[]));
        let front = settled.lots[2].front;
        let land = Land { heights, roads, settled, sea: None, pools: Vec::new(), swell: Swell::default() };
        let around = Surroundings::new(Arc::new(land));
        let mut streets = Streets::new(looks, 7);
        let at = |feet: Vec3| Player { feet, velocity: Vec2::ZERO, on_foot: true, car: None, door: None, parked: false };
        for _ in 0..90 {
            streets.mind_the_shops(&around, &at(vec3(front.x, 0.0, front.y + 1.0)), 1.0 / 30.0);
        }
        let open = streets.shops.iter().flatten().count();
        let keepers: Vec<(u32, Vec3)> = streets.keepers().collect();
        assert!(open >= 2 && keepers.len() >= open, "{open} shops with {} who serve", keepers.len());
        for (number, head) in keepers {
            let keeper = streets.keeper(number).expect("they are known by their number");
            assert!(keeper.head().distance(head) < 1e-3 && (1.2..2.0).contains(&(head.y - keeper.level)));
        }
        streets.mind_the_shops(&around, &at(vec3(front.x, 0.0, front.y + 200.0)), 1.0 / 30.0);
        assert_eq!(streets.shops.iter().flatten().count(), 0);
    }

    /// Of the three behind its long counter only the one greets him before whom he stands, and others sit and eat.
    #[test]
    fn one_is_served_in_a_restaurant() {
        let file = studio_assets::library_folder().join(studio_assets::crowd::FILE);
        let Ok(looks) = studio_assets::crowd::wardrobe(&file).map(|it| it.looks(1)) else { return };
        let mut scene = Scene::new(1024.0);
        scene.buildings.push(Building::new(BuildingKind::FastFood, vec2(64., 64.), 0.7, 1));
        let heights = Arc::new(HeightField::level(1024.0, 513));
        let roads = Arc::new(Network::default());
        let settled = Arc::new(Settled::new(&scene, &roads, &heights, &[]));
        let (keeper, way, _) = settled.facts[0].keepers[0];
        let guests = settled.facts[0].guests.len();
        let land = Land { heights, roads, settled, sea: None, pools: Vec::new(), swell: Swell::default() };
        let around = Surroundings::new(Arc::new(land));
        let mut streets = Streets::new(looks, 7);
        let player = Player { feet: keeper + vec3(way.x, 0.0, way.y) * 1.6, velocity: Vec2::ZERO, on_foot: true, car: None, door: None, parked: false };
        for _ in 0..90 {
            streets.mind_the_shops(&around, &player, 1.0 / 30.0);
        }
        let shop = streets.shops.iter().flatten().next().expect("he is in it");
        assert_eq!(shop.diners.len(), guests);
        let greeted: Vec<bool> = shop.people.iter().filter(|it| it.serves).map(|it| it.greeted).collect();
        assert_eq!(greeted, [true, false, false, false]);
    }
}
