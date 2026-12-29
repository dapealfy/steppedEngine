//! His clothes. The library has all garments that there are, see `studio_assets::people::wardrobe`, and any top goes
//! with any trousers and any shoes. Each chain of clothes shops sells its own. There he sees each of them on himself
//! before he pays for it. What he owns he can change into anywhere, on the same screen: only the shop's part of that
//! is missing then.

use glam::{Vec2, Vec3, Vec3Swizzles, vec2};
use serde::{Deserialize, Serialize};
use studio_assets::people::wardrobe::{Garment, Slot, Sort};
use studio_town::Brand;

use crate::follow::{View, clear};
use crate::math::{heading_of, smoothing, turn_between, way_of};
use crate::phone::Press;
use crate::purse::{COIN, written};
use crate::Play;

/// What he has from the beginning, one for each of `Slot::ALL`, and the shirt that the story gives him.
const OWN: [&str; 3] = ["tank-top", "navy-shorts", "white-shoes"];
const GIFT: &str = "blue-shirt";

/// How the camera looks at him while he chooses something for each of `Slot::ALL`: from so high up, from so far away,
/// and at so high a place, in metres.
const LOOKS: [[f32; 3]; 3] = [[1.42, 2.05, 1.16], [1.05, 2.45, 0.80], [0.85, 1.45, 0.24]];
/// Its lens, and how far to the left of him it points, in radians: the list has the left of the picture.
const LENS: f32 = 0.66;
const ASIDE: f32 = 0.17;
/// It never comes closer to him than that, in metres, and stays so far away from walls and from the floor.
const CLOSEST: f32 = 0.9;
const WALL: f32 = 0.25;
const LOW: f32 = 0.12;
/// Seconds in which it goes most of the way from one of these looks to the next one.
const GLIDES: f32 = 0.14;
/// Where it begins, to the side of straight in front of him, in radians: the first of these with room for it.
const SIDES: [f32; 8] = [0.0, 0.5, -0.5, 1.0, -1.0, 1.6, -1.6, 3.1];
/// How far one can turn it up and down, in radians.
const TILTS: f32 = 0.45;
/// How blurred everything behind him is.
const BLUR: f32 = 0.0022;
/// Whoever is so close to a rail or a table of a shop can try on what is on it, in metres. Nothing may be between them
/// at the height of his chest.
const REACH: f32 = 0.95;
const CHEST: f32 = 1.2;
/// Seconds that one reads what the screen says to something.
const SAYS: f32 = 3.2;
/// What it says to somebody who has nothing else to put on.
const MORE: &str = "Clothes shops sell more. They are on the map.";

/// What he owns of all garments, and what of that he has on, by the names that the library has for them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Closet {
    pub owned: Vec<String>,
    /// One for each of `Slot::ALL`.
    pub worn: [String; 3],
}

impl Default for Closet {
    fn default() -> Self {
        let own = OWN.map(String::from);
        Self { owned: own.to_vec(), worn: own }
    }
}

impl Closet {
    pub fn has(&self, id: &str) -> bool {
        self.owned.iter().any(|it| it == id)
    }

    /// Something that is his from now on, and that he puts on.
    fn put_on(&mut self, slot: Slot, id: &str) {
        if !self.has(id) {
            self.owned.push(id.into());
        }
        self.worn[slot as usize] = id.into();
    }
}

/// The screen on which he chooses clothes, while it is open.
pub(crate) struct Fitting {
    /// Whose shop he is in, which sells what he does not own yet.
    shop: Option<Brand>,
    /// What he looks for, and what he sees on himself in each of `Slot::ALL`, as places among all garments.
    sort: Sort,
    tries: [usize; 3],
    /// How far the player has turned the camera around him and up, in radians.
    turned: Vec2,
    pub view: View,
    /// How far away from him that is, in metres.
    pub away: f32,
    /// Seconds since it was opened, what the screen says, and for how many seconds more.
    since: f32,
    says: Option<(String, f32)>,
}

/// What the screen shows.
pub struct Rack<'a> {
    /// Whose shop he is in, if any.
    pub shop: Option<Brand>,
    /// Of which sorts there is something, and which of them it shows.
    pub sorts: Vec<Sort>,
    pub sort: Sort,
    pub lines: Vec<Line<'a>>,
    /// The line of what he sees on himself, unless that is of another sort.
    pub chosen: Option<usize>,
    pub rusos: i64,
    /// Seconds since it was opened.
    pub since: f32,
    /// What it says to what he has just done, and how much of that is seen, from 0 to 1.
    pub says: Option<(&'a str, f32)>,
}

/// A garment on the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line<'a> {
    pub shown: &'a str,
    /// In rusos.
    pub price: i64,
    pub owned: bool,
    pub worn: bool,
}

fn price(it: &Garment) -> i64 {
    it.price as i64 * COIN
}

impl Play {
    /// What he has on, as places among all garments. Nothing without a library that has them.
    fn wears(&self) -> Option<[usize; 3]> {
        let closet = &self.pocket.closet;
        let place = |slot: usize| {
            let find = |id: &str| self.wardrobe.iter().position(|it| it.id == id && it.slot() == Slot::ALL[slot]);
            // Something that is not made any more he has never had.
            find(&closet.worn[slot]).or_else(|| find(OWN[slot]))
        };
        Some([place(0)?, place(1)?, place(2)?])
    }

    /// How he is drawn: in one of the outfits that are in one piece, or in these garments instead of what that has on.
    pub(crate) fn dressed(&self) -> (usize, Vec<usize>) {
        let outfit = self.outfit.min(self.outfits.saturating_sub(1));
        let Some(worn) = self.fitting.as_ref().map(|it| it.tries).or_else(|| self.wears()) else { return (outfit, Vec::new()) };
        let ids = worn.map(|it| self.wardrobe[it].id.as_str());
        match [OWN, [GIFT, OWN[1], OWN[2]]].iter().position(|it| *it == ids).filter(|it| *it < self.outfits) {
            Some(outfit) => (outfit, Vec::new()),
            // Tops hang over what is worn below them.
            None => (outfit, vec![worn[2], worn[1], worn[0]]),
        }
    }

    /// Another number for whoever is dressed in another way. In what he has from the beginning, and in the shirt of
    /// the story instead of his own top, it is that of the outfit.
    pub fn looks(&self) -> usize {
        match self.dressed() {
            (outfit, garments) if garments.is_empty() => outfit,
            (_, garments) => garments.iter().fold(1, |all, it| all * self.wardrobe.len() + it) + self.outfits,
        }
    }

    /// The story says which of the two outfits he has on. As a new part of it begins that only counts until he can
    /// choose for himself, but where it lets him change he does.
    pub(crate) fn told_to_wear(&mut self, outfit: usize, changes: bool) {
        self.outfit = outfit;
        let closet = &mut self.pocket.closet;
        if outfit == 0 {
            *closet = Closet { owned: std::mem::take(&mut closet.owned), ..Closet::default() };
        } else if changes || !closet.has(GIFT) {
            closet.put_on(Slot::Top, GIFT);
        }
    }

    /// The clothes of a shop that are within his reach: the closest place of the rail or the table that has them, and
    /// whose shop it is.
    fn clothes_at_hand(&self) -> Option<(Vec3, Brand)> {
        let feet = self.person.feet;
        let shops = self.around.land.settled.facts.iter().filter_map(|it| Some((it.chain?, &it.clothes)));
        let away = |at: Vec3| at.xz().distance(feet.xz());
        let near = shops.flat_map(|(brand, clothes)| clothes.iter().map(move |it| (it.closest(feet), brand)));
        let near = near.filter(|it| (it.0.y - feet.y).abs() < 1.0 && away(it.0) < REACH);
        let (at, brand) = near.min_by(|a, b| away(a.0).total_cmp(&away(b.0)))?;
        // From the street he cannot reach through the wall.
        let way = (at - feet).with_y(0.0);
        let free = clear(&self.around, feet + Vec3::Y * CHEST, way.normalize_or_zero(), way.length(), None);
        (free > way.length() - 0.05).then_some((at, brand))
    }

    /// Nothing else keeps him busy.
    pub(crate) fn free_to_shop(&self) -> bool {
        let rides = self.driving.is_some() || self.boarding.is_some() || self.is_aboard();
        let busy = rides || self.is_climbing() || self.is_down() || self.is_over() || self.carrying || self.fishing.is_busy() || self.has_a_board();
        let fights = self.streets.as_ref().is_some_and(|it| it.encounter().pose().guard > 0.0);
        !busy && !fights && !self.person.swims && !self.story.as_ref().is_some_and(|it| it.leads())
    }

    /// Opens the screen: at the clothes of a shop with all that it sells, and elsewhere with what he owns. Returns
    /// whether he can change now.
    pub fn open_closet(&mut self) -> bool {
        let stands = self.person.grounded && self.free_to_shop();
        let Some(tries) = self.wears().filter(|_| stands && self.fitting.is_none()) else { return false };
        let shop = self.clothes_at_hand();
        if let Some((clothes, _)) = shop {
            // He turns his back on them, so that one sees him from the front with the shop behind him.
            let (feet, way) = (self.person.feet, (self.person.feet - clothes).with_y(0.0));
            self.person.put(feet, if way.length() > 0.01 { heading_of(way) } else { self.person.facing });
            if let Some(body) = &mut self.body {
                body.appear(&self.person);
            }
        }
        self.pocket.phone.put_away();
        self.finder = None;
        let [_, far, at] = LOOKS[0];
        let free = |side: &f32| clear(&self.around, self.person.feet + Vec3::Y * at, way_of(self.person.facing + side), far, None);
        let side = SIDES.into_iter().find(|it| free(it) >= far).unwrap_or(0.0);
        let (turned, view, sort) = (vec2(side, 0.0), self.follow.view(), self.wardrobe[tries[0]].sort);
        // Without anything to change into he learns where there is more.
        let says = (shop.is_none() && self.pocket.closet.owned.len() <= tries.len()).then(|| (MORE.into(), f32::INFINITY));
        self.fitting = Some(Fitting { shop: shop.map(|it| it.1), sort, tries, turned, view, away: far, since: 0.0, says });
        self.look_at_clothes(Vec2::ZERO, f32::INFINITY);
        self.cuts = true;
        true
    }

    /// Opens it in a shop. Returns whether clothes are within his reach there.
    pub(crate) fn enter_shop(&mut self) -> bool {
        self.clothes_at_hand().is_some() && self.open_closet()
    }

    fn close_closet(&mut self) {
        self.fitting = None;
        self.cuts = true;
    }

    /// What there is of a sort, as places among all garments: in a shop what its chain sells, below what he has on if
    /// that is from somewhere else, and in no shop what he owns.
    fn listed(&self, sort: Sort, shop: Option<Brand>) -> Vec<usize> {
        let closet = &self.pocket.closet;
        let sold = |it: &Garment| shop.is_some_and(|shop| it.shop.as_deref() == Some(shop.name()));
        let on = |it: &Garment| sold(it) || if shop.is_some() { closet.worn.contains(&it.id) } else { closet.has(&it.id) };
        let mut list: Vec<usize> = (0..self.wardrobe.len()).filter(|&it| self.wardrobe[it].sort == sort && on(&self.wardrobe[it])).collect();
        list.sort_by_key(|&it| sold(&self.wardrobe[it]));
        list
    }

    fn sorts(&self, shop: Option<Brand>) -> Vec<Sort> {
        Sort::ALL.into_iter().filter(|it| !self.listed(*it, shop).is_empty()).collect()
    }

    /// Something is pressed while it is open.
    pub fn press_closet(&mut self, press: Press) {
        let Some(fitting) = &self.fitting else { return };
        let (shop, sort, tries) = (fitting.shop, fitting.sort, fitting.tries);
        let (list, slot) = (self.listed(sort, shop), sort.slot() as usize);
        let at = list.iter().position(|it| *it == tries[slot]);
        // What it has said was about something else.
        self.fitting.iter_mut().for_each(|it| it.says = None);
        match press {
            Press::Choose if shop.is_some() && at.is_some() => self.buy(tries[slot]),
            Press::Up | Press::Down | Press::Choose if !list.is_empty() && (press != Press::Choose || shop.is_some()) => {
                let last = list.len() - 1;
                let next = match (press, at) {
                    (Press::Up, None | Some(0)) => last,
                    (Press::Up, Some(at)) => at - 1,
                    (_, Some(at)) if at < last => at + 1,
                    _ => 0,
                };
                let next = list[next];
                let moves = next != tries[slot];
                self.fitting.iter_mut().for_each(|it| it.tries[slot] = next);
                if moves {
                    self.pocket.sound("cloth", -7.0);
                }
                // Among what is his own he has on whatever he looks at.
                if shop.is_none() {
                    let id = self.wardrobe[next].id.clone();
                    self.pocket.closet.put_on(Slot::ALL[slot], &id);
                }
            }
            Press::Left | Press::Right => {
                let sorts = self.sorts(shop);
                let step = if press == Press::Left { sorts.len() - 1 } else { 1 };
                let next = sorts.iter().position(|it| *it == sort).map_or(0, |it| (it + step) % sorts.len());
                self.fitting.iter_mut().for_each(|it| it.sort = sorts[next]);
            }
            Press::Choose | Press::Back | Press::Away => self.close_closet(),
            Press::Up | Press::Down => {}
        }
    }

    /// Pays for the garment that he sees on himself, unless it is his already, and keeps it on.
    fn buy(&mut self, garment: usize) {
        let it = self.wardrobe[garment].clone();
        let (worn, owned) = (self.pocket.closet.worn[it.slot() as usize] == it.id, self.pocket.closet.has(&it.id));
        let missing = price(&it) - self.pocket.purse.rusos();
        let says = if worn {
            "You are wearing this.".into()
        } else if owned {
            self.pocket.closet.put_on(it.slot(), &it.id);
            self.pocket.sound("cloth", -4.0);
            "You keep this on.".into()
        } else if self.pocket.purse.pay(&it.shown, price(&it)) {
            self.pocket.closet.put_on(it.slot(), &it.id);
            self.pocket.sound("bill_1", -4.0);
            format!("Bought for {}. You keep it on.", written(price(&it)))
        } else {
            format!("You need {} more for this.", written(missing))
        };
        self.fitting.iter_mut().for_each(|it| it.says = Some((says.clone(), SAYS)));
    }

    /// Moves the screen on by some seconds. `look` turns the camera around him.
    pub(crate) fn tend_closet(&mut self, look: Vec2, seconds: f32) {
        if self.fitting.is_some() && !self.free_to_shop() {
            // Somebody has run into him.
            return self.close_closet();
        }
        if let Some(it) = &mut self.fitting {
            it.since += seconds;
            it.says = it.says.take().map(|(words, left)| (words, left - seconds)).filter(|it| it.1 > 0.0);
        }
        self.look_at_clothes(look, seconds);
    }

    /// The camera looks at what he chooses.
    fn look_at_clothes(&mut self, look: Vec2, seconds: f32) {
        let Some(mut it) = self.fitting.take() else { return };
        it.turned = vec2(it.turned.x + look.x, (it.turned.y + look.y).clamp(-TILTS, TILTS));
        let [high, far, at] = LOOKS[it.sort.slot() as usize];
        let (feet, share) = (self.person.feet, smoothing(seconds, GLIDES));
        let middle = feet + Vec3::Y * at;
        // It goes around him, first in front of him.
        let out = way_of(self.person.facing + it.turned.x);
        let tilt = ((high - at) / far).atan() - it.turned.y;
        let way = out * tilt.cos() + Vec3::Y * tilt.sin();
        let free = clear(&self.around, middle, way, far + WALL, None) - WALL;
        let mut eye = middle + way * free.clamp(CLOSEST, far);
        eye.y = eye.y.max(feet.y + LOW);
        let to = middle - eye;
        let wanted = View { eye, heading: heading_of(to) - ASIDE, pitch: to.normalize_or(Vec3::NEG_Y).y.asin(), fov: LENS };
        let turn = turn_between(it.view.heading, wanted.heading);
        it.view = View {
            eye: it.view.eye.lerp(wanted.eye, share),
            heading: it.view.heading + share * turn,
            pitch: it.view.pitch + share * (wanted.pitch - it.view.pitch),
            fov: wanted.fov,
        };
        it.away = it.view.eye.distance(middle);
        self.fitting = Some(it);
    }

    /// Whether he chooses clothes right now. Then nothing else hears the keys.
    pub fn changes_clothes(&self) -> bool {
        self.fitting.is_some()
    }

    pub fn rack(&self) -> Option<Rack<'_>> {
        let it = self.fitting.as_ref()?;
        let closet = &self.pocket.closet;
        let list = self.listed(it.sort, it.shop);
        let line = |garment: &usize| {
            let own = &self.wardrobe[*garment];
            Line { shown: &own.shown, price: price(own), owned: closet.has(&own.id), worn: closet.worn.contains(&own.id) }
        };
        Some(Rack {
            shop: it.shop,
            sorts: self.sorts(it.shop),
            sort: it.sort,
            lines: list.iter().map(line).collect(),
            chosen: list.iter().position(|garment| *garment == it.tries[it.sort.slot() as usize]),
            rusos: self.pocket.purse.rusos(),
            since: it.since,
            says: it.says.as_ref().map(|(words, left)| (words.as_str(), (left / 0.3).min(1.0))),
        })
    }

    /// How the lens is set while he chooses: for how many metres, and how blurred all else is.
    pub(crate) fn sharp_on_clothes(&self) -> Option<(f32, f32)> {
        self.fitting.as_ref().map(|it| (it.away, BLUR))
    }

    /// What the screen says to somebody who stands at the clothes of a shop.
    pub fn closet_line(&self) -> Option<(String, f32)> {
        let there = !self.wardrobe.is_empty() && self.free_to_shop() && self.clothes_at_hand().is_some();
        there.then(|| ("Press [E] to try on clothes.".into(), 1.0))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::vec3;
    use studio_core::{Building, BuildingKind, HeightField, Network, Scene, Swell};
    use studio_town::Settled;

    use super::*;
    use crate::purse::Purse;
    use crate::{Controls, Land, STEP, Start};

    /// Somebody with so much money, in a clothes shop or on a field.
    fn somebody(shop: bool, rusos: i64) -> Play {
        let mut scene = Scene::new(1024.0);
        if shop {
            scene.buildings.push(Building::new(BuildingKind::ClothesShop, vec2(64.0, 64.0), 0.0, 1));
        }
        let heights = Arc::new(HeightField::level(1024.0, 513));
        let roads = Arc::new(Network::default());
        let settled = Arc::new(Settled::new(&scene, &roads, &heights, &[]));
        // In the middle of the shop, away from everything.
        let clothes = settled.facts.iter().map(|it| &it.clothes).find(|it| !it.is_empty());
        let feet = clothes.map_or(Vec3::ZERO, |all| all.iter().map(|it| it.foot).sum::<Vec3>() / all.len() as f32);
        let land = Land { heights, roads, settled, sea: None, pools: Vec::new(), swell: Swell::default() };
        let mut play = Play::new(land, Start::Standing { feet, facing: 0.0 });
        play.outfits = 2;
        play.wardrobe = [
            ("tank-top", Sort::Tee, 0, None),
            ("blue-shirt", Sort::Shirt, 0, None),
            ("other-tee", Sort::Tee, 60, Some(Brand::Arigon)),
            ("white-tee", Sort::Tee, 75, Some(Brand::NirwanaCulture)),
            ("navy-shorts", Sort::Shorts, 0, None),
            ("white-shoes", Sort::Shoes, 0, None),
            ("black-shoes", Sort::Shoes, 350, Some(Brand::NirwanaCulture)),
        ]
        .map(|(id, sort, price, shop)| Garment { id: id.into(), shown: id.into(), sort, price, shop: shop.map(|it| it.name().into()) })
        .into();
        play.pocket.purse = Purse::with(rusos);
        while !play.started || !play.person.grounded {
            play.update(STEP, &Controls::default());
            std::thread::sleep(std::time::Duration::from_micros(100));
        }
        play
    }

    fn shown(play: &Play) -> Vec<&str> {
        play.rack().unwrap().lines.iter().map(|it| it.shown).collect()
    }

    /// Where one stands so far away from each side of all rails and tables of the shop, unless something else is there.
    fn beside_the_clothes(play: &Play, away: f32) -> Vec<Vec3> {
        let clothes = play.around.land.settled.facts.iter().flat_map(|it| it.clothes.clone());
        let sides = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)];
        clothes.flat_map(|it| sides.map(|(a, b)| it.foot + (it.along * a * (it.half.x + away) + it.along.perp() * b * (it.half.y + away)).extend(0.0).xzy())).collect()
    }

    /// Puts him in front of a rail.
    fn at_the_clothes(play: &mut Play) {
        let place = beside_the_clothes(play, 0.5).into_iter().find(|&it| {
            play.person.put(it, 0.0);
            play.clothes_at_hand().is_some()
        });
        assert!(place.is_some(), "nobody gets to any clothes");
    }

    #[test]
    fn he_has_to_be_close_to_the_clothes() {
        let mut play = somebody(true, 0);
        let enters = Controls { fish: true, ..Controls::default() };
        assert!(play.closet_line().is_none());
        play.update(STEP, &enters);
        assert!(!play.changes_clothes());
        // There he can still change into what he owns.
        assert!(play.open_closet() && play.rack().unwrap().shop.is_none());
        play.press_closet(Press::Back);
        at_the_clothes(&mut play);
        assert!(play.closet_line().unwrap().0.contains("[E]"));
        play.update(STEP, &enters);
        assert!(play.rack().unwrap().shop.is_some());
    }

    #[test]
    fn nobody_reaches_the_clothes_through_the_wall_of_the_shop() {
        let mut play = somebody(true, 0);
        let clothes: Vec<_> = play.around.land.settled.facts.iter().flat_map(|it| it.clothes.clone()).collect();
        let (low, high) = clothes.iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), it| {
            let reach = (it.along * it.half.x).abs() + (it.along.perp() * it.half.y).abs();
            (low.min(it.foot - reach.extend(0.0).xzy()), high.max(it.foot + reach.extend(0.0).xzy()))
        });
        // All around the shop, right outside of its walls, which are 15 cm thick.
        for step in 0..60 {
            let along = step as f32 / 59.0;
            for x in [low.x - 0.45, high.x + 0.45] {
                play.person.put(vec3(x, low.y, low.z + along * (high.z - low.z)), 0.0);
                assert_eq!(play.clothes_at_hand(), None, "at {}", play.person.feet);
            }
        }
    }

    #[test]
    fn the_camera_sees_him_from_the_front_wherever_he_tries_something_on() {
        let mut play = somebody(true, 0);
        for place in beside_the_clothes(&play, 0.45) {
            play.person.put(place, 0.0);
            if play.clothes_at_hand().is_none() || !crate::person::Person::fits(&play.around, place, None) {
                continue;
            }
            assert!(play.open_closet());
            play.look_at_clothes(Vec2::ZERO, 10.0);
            let (away, _) = play.sharp_on_clothes().unwrap();
            assert!(away > 1.4, "at {place} it is only {away} m away from him");
            play.press_closet(Press::Back);
        }
    }

    #[test]
    fn he_sees_it_on_himself_before_he_pays_for_it() {
        let mut play = somebody(true, 100 * COIN);
        at_the_clothes(&mut play);
        let enters = Controls { fish: true, ..Controls::default() };
        play.update(STEP, &enters);
        assert_eq!(play.rack().unwrap().shop, Some(Brand::NirwanaCulture));
        assert_eq!(shown(&play), ["tank-top", "white-tee"], "what he has on, and what this chain sells");
        assert_eq!((play.dressed(), play.rack().unwrap().sorts), ((0, Vec::new()), vec![Sort::Tee, Sort::Shorts, Sort::Shoes]));
        play.press_closet(Press::Down);
        assert_eq!((play.dressed(), play.pocket.purse.rusos()), ((0, vec![5, 4, 3]), 100 * COIN));
        // He leaves without it.
        play.press_closet(Press::Back);
        assert_eq!((play.dressed(), play.changes_clothes()), ((0, Vec::new()), false));

        play.update(STEP, &enters);
        play.press_closet(Press::Down);
        play.press_closet(Press::Choose);
        assert_eq!(play.pocket.purse.rusos(), 25 * COIN);
        // What he had on before is not from here, and so no longer in the list.
        let line = play.rack().unwrap().lines[0];
        assert!(line.shown == "white-tee" && line.owned && line.worn);
        // The shoes are too dear for what is left.
        play.press_closet(Press::Left);
        play.press_closet(Press::Down);
        play.press_closet(Press::Choose);
        assert!(play.rack().unwrap().says.unwrap().0.contains(&written(325 * COIN)));
        assert_eq!(play.dressed().1, [6, 4, 3]);
        play.press_closet(Press::Back);
        assert_eq!((play.dressed().1, play.pocket.purse.rusos()), (vec![5, 4, 3], 25 * COIN));
    }

    #[test]
    fn elsewhere_he_changes_into_what_he_owns() {
        let mut play = somebody(false, 900 * COIN);
        assert!(!play.enter_shop() && play.closet_line().is_none());
        assert!(play.open_closet());
        assert_eq!((shown(&play), play.rack().unwrap().says), (vec!["tank-top"], Some((MORE, 1.0))));
        play.press_closet(Press::Choose);
        // The story gives him a shirt, and he can still put on his own top.
        play.told_to_wear(1, true);
        assert_eq!(play.dressed(), (1, Vec::new()));
        assert!(play.open_closet());
        let rack = play.rack().unwrap();
        assert_eq!((rack.sort, rack.chosen, shown(&play)), (Sort::Shirt, Some(0), vec!["blue-shirt"]));
        // Among his tees nothing is chosen as long as he has the shirt on.
        play.press_closet(Press::Left);
        assert_eq!((play.rack().unwrap().chosen, play.dressed()), (None, (1, Vec::new())));
        play.press_closet(Press::Up);
        play.press_closet(Press::Back);
        assert_eq!((play.dressed(), play.pocket.purse.rusos()), ((0, Vec::new()), 900 * COIN));
        // The next part of it leaves him in what he has chosen.
        play.told_to_wear(1, false);
        assert_eq!(play.dressed().0, 0);
    }

    #[test]
    fn whoever_is_dressed_in_another_way_looks_like_somebody_else() {
        let mut play = somebody(false, 0);
        let mut seen = vec![play.looks()];
        for (slot, id) in [(Slot::Top, "blue-shirt"), (Slot::Top, "white-tee"), (Slot::Shoes, "black-shoes"), (Slot::Top, "tank-top")] {
            play.pocket.closet.put_on(slot, id);
            assert!(!seen.contains(&play.looks()), "{id}");
            seen.push(play.looks());
        }
    }
}
