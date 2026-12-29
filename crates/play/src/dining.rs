//! Kilat's tills and self-service screens share the prices on the boards in scripts/banners/fastfood.py.
use crate::{Play, follow::clear, phone::Press, purse::COIN};
use glam::Vec3;

pub struct Dish {
    pub name: &'static str,
    pub price: i64,
    pub health: u8,
    pub drink: bool,
}

const fn dish(name: &'static str, coins: i64, health: u8) -> Dish {
    Dish { name, price: coins * COIN, health, drink: false }
}

pub const PAGES: [(&str, &[Dish]); 4] = [
    (
        "Burgers",
        &[dish("Kilat Burger", 28, 35), dish("Petir Dobel", 39, 50), dish("Burger Ayam Kriuk", 30, 40), dish("Kentang Goreng", 18, 20), dish("Onion Ring", 17, 20)],
    ),
    ("Chicken", &[dish("Ayam Kriuk", 14, 20), dish("Ayam + Nasi", 32, 45), dish("Sayap Badai", 26, 30), dish("Ember Kilat", 115, 100)]),
    ("Combos", &[dish("Burger + Es Kopi", 38, 55), dish("Ayam + Nasi + Es Teh", 34, 50), dish("Paket Rame", 139, 100)]),
    (
        "Extras",
        &[
            Dish { drink: true, ..dish("Es Teh Jumbo", 8, 10) },
            Dish { drink: true, ..dish("Es Kopi Susu", 16, 20) },
            Dish { drink: true, ..dish("Jus Buah", 18, 25) },
            dish("Donat", 9, 10),
            dish("Es Krim", 12, 15),
        ],
    ),
];

#[derive(Default)]
pub struct Menu {
    pub page: usize,
    pub row: usize,
    pub receipt: Option<String>,
    elapsed: f32,
}

impl Menu {
    /// A short sip or a few chews while the receipt is up.
    pub(crate) fn eat(&self, pose: &mut studio_assets::people::PersonPose) {
        if self.receipt.is_none() {
            return;
        }
        let phase = self.elapsed * std::f32::consts::PI;
        if PAGES[self.page].1[self.row].drink {
            pose.lips = -0.55 * (phase * 0.5).sin();
        } else {
            pose.face.open = 0.18 * (2.0 * phase).sin().powi(2);
        }
    }
}

impl Play {
    pub fn menu(&self) -> Option<&Menu> {
        self.menu.as_ref()
    }

    fn at_kilat(&self) -> bool {
        let feet = self.person.feet;
        self.person.grounded
            && self.free_to_shop()
            && self.has_left() > 0.0
            && self.around.land.settled.facts.iter().flat_map(|lot| &lot.orders).any(|&at| {
                let way = at - feet;
                way.y.abs() < 0.65
                    && way.length_squared() < 1.45 * 1.45
                    && clear(&self.around, feet + Vec3::Y * 1.2, way.normalize_or_zero(), way.length(), None) >= way.length() - 0.05
            })
    }

    pub fn dining_line(&self) -> Option<(String, f32)> {
        (self.menu.is_none() && self.at_kilat()).then(|| ("Press [E] to order at Kilat.".into(), 1.0))
    }

    pub(crate) fn open_menu(&mut self) -> bool {
        if !self.at_kilat() {
            return false;
        }
        self.pocket.phone.put_away();
        self.finder = None;
        self.menu = Some(Menu::default());
        true
    }

    pub(crate) fn tend_menu(&mut self, seconds: f32) {
        let Some(menu) = &mut self.menu else { return };
        if menu.receipt.is_some() {
            menu.elapsed += seconds;
        }
        if menu.elapsed >= 2.0 || !self.at_kilat() {
            self.menu = None;
        }
    }

    pub fn press_menu(&mut self, key: Press) {
        if matches!(key, Press::Back | Press::Away) || !self.at_kilat() {
            self.menu = None;
            return;
        }
        let before = self.has_left();
        let Some(menu) = self.menu.as_mut().filter(|it| it.receipt.is_none()) else { return };
        let dishes = PAGES[menu.page].1;
        match key {
            Press::Left | Press::Right => {
                let step = if key == Press::Left { PAGES.len() - 1 } else { 1 };
                menu.page = (menu.page + step) % PAGES.len();
                menu.row = 0;
            }
            Press::Up => menu.row = (menu.row + dishes.len() - 1) % dishes.len(),
            Press::Down => menu.row = (menu.row + 1) % dishes.len(),
            Press::Choose => {
                let item = &dishes[menu.row];
                if !self.pocket.purse.pay(item.name, item.price) {
                    return;
                }
                if let Some(streets) = &mut self.streets {
                    streets.nourish(f32::from(item.health) / 100.0);
                }
                let gain = f32::from(item.health).min((1.0 - before) * 100.0);
                let verb = if item.drink { "Drank" } else { "Ate" };
                let effect = if gain < 0.5 { "Full health".into() } else { format!("+{gain:.0}% health") };
                menu.receipt = Some(format!("{verb} {}   •   {effect}", item.name));
            }
            Press::Back | Press::Away => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Controls, Land, STEP, Start, crowd::Streets, purse::Purse};
    use glam::vec2;
    use std::sync::Arc;
    use studio_core::{Building, BuildingKind, HeightField, Network, Scene, Swell};
    use studio_town::Settled;

    #[test]
    fn order_at_screens_and_tills() {
        let mut scene = Scene::new(1024.0);
        scene.buildings.push(Building::new(BuildingKind::FastFood, vec2(64., 64.), 0.7, 1));
        let heights = Arc::new(HeightField::level(1024.0, 513));
        let roads = Arc::new(Network::default());
        let settled = Arc::new(Settled::new(&scene, &roads, &heights, &[]));
        let points: Vec<_> = settled.facts.iter().flat_map(|it| it.orders.iter().copied()).collect();
        assert_eq!(points.len(), 5);
        for feet in points {
            let land = Land { heights: heights.clone(), roads: roads.clone(), settled: settled.clone(), sea: None, pools: Vec::new(), swell: Swell::default() };
            let mut play = Play::new(land, Start::Standing { feet, facing: 0.0 });
            for _ in 0..10_000 {
                play.update(STEP, &Controls::default());
                if play.started && play.person.grounded {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_micros(100));
            }
            assert!(play.dining_line().is_some(), "{feet:?} from {:?}", play.person.feet);
            play.update(STEP, &Controls { fish: true, ..Controls::default() });
            assert!(play.menu().is_some());
            play.pocket.purse = Purse::with(8 * COIN);
            play.streets = Some(Streets::new(vec![], 0));
            play.hurts(0.15);
            play.press_menu(Press::Choose);
            assert_eq!(play.has_left(), 0.85);
            assert!(play.pocket.purse.changes().is_empty());
            play.press_menu(Press::Left);
            play.press_menu(Press::Choose);
            play.press_menu(Press::Choose);
            assert_eq!(play.pocket.purse.rusos(), 0);
            assert!((play.has_left() - 0.95).abs() < 0.001);
            play.tend_menu(2.1);
            assert!(play.menu().is_none());
            assert!(play.open_menu());
            play.pocket.purse = Purse::with(80 * COIN);
            play.press_menu(Press::Choose);
            play.press_menu(Press::Choose);
            assert_eq!(play.has_left(), 1.0);
            assert_eq!(play.pocket.purse.rusos(), 52 * COIN);
            play.press_menu(Press::Back);
            assert!(play.open_menu());
            play.person.feet = Vec3::ZERO;
            play.press_menu(Press::Choose);
            assert!(play.menu().is_none());
            assert_eq!(play.pocket.purse.rusos(), 52 * COIN);
        }
    }
}
