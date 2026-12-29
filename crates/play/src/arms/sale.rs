//! The screen on which he chooses what he buys from the dealer. It has two tabs. On the first one there is one weapon
//! at a time, with what it does and what it costs, and on the other one the rounds for them, a box at a time.

use super::{Arm, Class, Stock};
use crate::Play;
use crate::phone::Press;
use crate::purse::written;

/// Seconds for which the screen says what has come of it.
const SAYS: f32 = 2.6;

/// The tabs of the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tab {
    #[default]
    Weapons,
    Ammo,
}

impl Tab {
    pub const ALL: [Self; 2] = [Self::Weapons, Self::Ammo];

    /// What is on it: weapons, or those of them that the rounds are for.
    pub fn arms(self) -> &'static [Arm] {
        let all: &'static [Arm] = &Arm::ALL;
        match self {
            Self::Weapons => all,
            // Nobody puts rounds into a grenade, which comes last.
            Self::Ammo => &all[..all.len() - 1],
        }
    }
}

/// Why he cannot buy something: he has it already, he can carry no more of it, or he has no weapon that these rounds
/// go into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lack {
    Has,
    Room,
    Weapon,
}

/// The screen while it is open.
pub(crate) struct Sale {
    tab: Tab,
    arm: Arm,
    /// Seconds since it was opened, and since he has gone on to this one, from which one and which way.
    since: f32,
    turned: Option<(Tab, Arm, f32, f32)>,
    said: Option<(String, bool, f32)>,
    /// He has bought something.
    sold: bool,
}

/// What it shows.
pub struct Shelf<'a> {
    pub tab: Tab,
    /// The weapon, or the one that the rounds are for.
    pub arm: Arm,
    /// Seconds since the screen was opened.
    pub since: f32,
    /// What was there before this one, whether this one came from the right (1) or from the left (-1), and seconds
    /// since then.
    pub before: Option<(Tab, Arm, f32, f32)>,
    pub stock: Stock,
    /// What he would hold instead of it now: the screen says how much better or worse this one is.
    pub against: Option<Arm>,
    /// What one buys there, for how much, and why he cannot, if he cannot.
    pub what: String,
    pub price: i64,
    pub lacks: Option<Lack>,
    pub rusos: i64,
    /// What has come of the last thing he wanted, whether that was good, and seconds since then.
    pub says: Option<(&'a str, bool, f32)>,
}

impl Play {
    /// Opens it.
    pub fn open_sale(&mut self) {
        self.pocket.phone.put_away();
        self.sale = Some(Sale { tab: Tab::Weapons, arm: Arm::ALL[0], since: 0.0, turned: None, said: None, sold: false });
    }

    /// Whether he chooses a weapon right now. Then nothing else hears the keys.
    pub fn buys_arms(&self) -> bool {
        self.sale.is_some()
    }

    /// Something is pressed while it is open: up and down go to the other tab.
    pub fn press_sale(&mut self, press: Press) {
        let Some(mut sale) = self.sale.take() else { return };
        let before = (sale.tab, sale.arm);
        let mut side = 1.0;
        match press {
            Press::Left | Press::Right => {
                let all = sale.tab.arms();
                let place = all.iter().position(|it| *it == sale.arm).unwrap_or(0);
                let by = if press == Press::Left { all.len() - 1 } else { 1 };
                side = if press == Press::Left { -1.0 } else { 1.0 };
                sale.arm = all[(place + by) % all.len()];
            }
            Press::Up | Press::Down => {
                sale.tab = if sale.tab == Tab::Weapons { Tab::Ammo } else { Tab::Weapons };
                side = if sale.tab == Tab::Ammo { 1.0 } else { -1.0 };
                sale.arm = self.first_on(sale.tab, sale.arm);
            }
            Press::Choose => self.buys(&mut sale),
            // He goes without anything more.
            Press::Back | Press::Away => return,
        }
        if (sale.tab, sale.arm) != before {
            sale.turned = Some((before.0, before.1, side, 0.0));
            sale.said = None;
            self.pocket.sound("click", -12.0);
        }
        self.sale = Some(sale);
    }

    /// What he sees first on a tab, who has just looked at that one: rounds for something that he has.
    fn first_on(&self, tab: Tab, last: Arm) -> Arm {
        let own = |it: &Arm| self.arsenal().has(*it);
        let all = tab.arms();
        let (there, held) = (all.contains(&last).then_some(last), self.arm_in_hand().filter(|it| all.contains(it)));
        if tab == Tab::Weapons {
            return there.unwrap_or(all[0]);
        }
        there.filter(own).or(held).or_else(|| all.iter().copied().find(own)).or(there).unwrap_or(all[0])
    }

    /// He pays for what he sees.
    fn buys(&mut self, sale: &mut Sale) {
        let (tab, arm) = (sale.tab, sale.arm);
        let (what, rusos, lacks) = self.offers(tab, arm);
        match lacks {
            Some(Lack::Has) => return sale.says("You have this one. Its rounds are under [Q] Ammo.", false),
            Some(Lack::Room) => return sale.says("You can't carry more of these.", false),
            Some(Lack::Weapon) => return sale.says(&format!("You need a {} for these.", arm.facts().name), false),
            None => {}
        }
        let missing = rusos - self.pocket.purse.rusos();
        if !self.pocket.purse.pay(&what, rusos) {
            return sale.says(&format!("You need {} more for this.", written(missing)), false);
        }
        self.pocket.sound("bill_1", -4.0);
        sale.sold = true;
        let arsenal = &mut self.pocket.arsenal;
        if tab == Tab::Ammo {
            arsenal.adds(arm, arm.facts().box_of.0);
            sale.says(&format!("{what} are in your bag."), true);
        } else {
            arsenal.takes(arm);
            sale.says("It's yours. Hold [Tab] to take it in your hand.", true);
        }
    }

    /// What one buys there, for how much, and why he cannot.
    fn offers(&self, tab: Tab, arm: Arm) -> (String, i64, Option<Lack>) {
        let (facts, arsenal) = (arm.facts(), self.arsenal());
        let full = (!arsenal.has_room(arm)).then_some(Lack::Room);
        match tab {
            Tab::Ammo => {
                let none = (!arsenal.has(arm)).then_some(Lack::Weapon);
                (format!("{} {}", facts.box_of.0, facts.rounds), facts.box_of.1, none.or(full))
            }
            Tab::Weapons if facts.class == Class::Grenade => (facts.name.into(), facts.price, full),
            Tab::Weapons => (facts.name.into(), facts.price, arsenal.has(arm).then_some(Lack::Has)),
        }
    }

    pub(crate) fn tend_sale(&mut self, seconds: f32) {
        let Some(sale) = &mut self.sale else { return };
        sale.since += seconds;
        if let Some(turned) = &mut sale.turned {
            turned.3 += seconds;
        }
        sale.said.iter_mut().for_each(|it| it.2 += seconds);
        sale.said.take_if(|it| it.2 > SAYS);
    }

    /// What the screen shows, while it is open.
    pub fn shelf(&self) -> Option<Shelf<'_>> {
        let sale = self.sale.as_ref()?;
        let arm = sale.arm;
        let holds = self.arm_in_hand().filter(|it| *it != arm && it.class() == arm.class());
        let best = || self.arsenal().all(arm.class()).filter(|it| *it != arm).last();
        let (what, price, lacks) = self.offers(sale.tab, arm);
        Some(Shelf {
            tab: sale.tab,
            arm,
            since: sale.since,
            before: sale.turned,
            stock: Stock { owned: self.arsenal().has(arm), ..self.arsenal().of(arm) },
            against: holds.or_else(best),
            what,
            price,
            lacks,
            rusos: self.pocket.purse.rusos(),
            says: sale.said.as_ref().map(|it| (it.0.as_str(), it.1, it.2)),
        })
    }
}

impl Sale {
    pub fn has_sold(&self) -> bool {
        self.sold
    }

    fn says(&mut self, words: &str, good: bool) {
        self.said = Some((words.into(), good, 0.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ride::tests::block;

    /// Somebody with so much money in front of the screen.
    fn shop(rusos: i64) -> Option<Play> {
        let mut play = block()?;
        play.pocket.purse = crate::purse::Purse::with(rusos);
        play.open_sale();
        Some(play)
    }

    #[test]
    fn weapons_and_rounds_are_on_tabs_of_their_own() {
        let Some(mut play) = shop(1_000_000) else { return };
        let on = |play: &Play| play.shelf().map(|it| (it.tab, it.arm, it.lacks)).unwrap();
        assert_eq!(on(&play), (Tab::Weapons, Arm::Kancil, None));
        play.press_sale(Press::Right);
        play.press_sale(Press::Choose);
        assert!(play.arsenal().has(Arm::Cakar));
        // The same key does not sell him rounds there, nor a second one.
        let (before, stock) = (play.pocket.purse.rusos(), play.arsenal().of(Arm::Cakar));
        play.press_sale(Press::Choose);
        assert_eq!((play.pocket.purse.rusos(), play.arsenal().of(Arm::Cakar), on(&play).2), (before, stock, Some(Lack::Has)));
        // On the other tab there are those for what he has just bought.
        play.press_sale(Press::Up);
        assert_eq!(on(&play), (Tab::Ammo, Arm::Cakar, None));
        play.press_sale(Press::Choose);
        assert_eq!(play.arsenal().of(Arm::Cakar).spare, stock.spare + 30);
        assert_eq!(play.pocket.purse.rusos(), before - 6_000);
        // None for a weapon that he does not have, and none for grenades.
        play.press_sale(Press::Right);
        assert_eq!(on(&play), (Tab::Ammo, Arm::Badak, Some(Lack::Weapon)));
        play.press_sale(Press::Choose);
        assert_eq!(play.arsenal().of(Arm::Badak).spare, 0);
        let seen: Vec<Arm> = (0..8).map(|_| { play.press_sale(Press::Right); on(&play).1 }).collect();
        assert!(!seen.contains(&Arm::Nanas) && seen[0] == Arm::Banteng && seen[1] == Arm::Kancil, "{seen:?}");
    }

    #[test]
    fn grenades_are_weapons_and_he_carries_only_so_many() {
        let Some(mut play) = shop(1_000_000) else { return };
        play.press_sale(Press::Left);
        (0..12).for_each(|_| play.press_sale(Press::Choose));
        let shelf = play.shelf().unwrap();
        assert_eq!((shelf.arm, shelf.stock.spare, shelf.lacks), (Arm::Nanas, 9, Some(Lack::Room)));
        // From there he comes to rounds for something else.
        play.press_sale(Press::Down);
        assert_ne!(play.shelf().unwrap().arm, Arm::Nanas);
    }

    #[test]
    fn nobody_buys_what_he_cannot_pay() {
        let Some(mut play) = shop(100) else { return };
        play.press_sale(Press::Choose);
        assert!(!play.arsenal().has(Arm::Kancil) && play.shelf().unwrap().says.is_some_and(|it| !it.1));
        play.press_sale(Press::Back);
        assert!(!play.buys_arms());
    }
}
