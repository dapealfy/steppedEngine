//! The weapons that he can buy and carry: what each of them is and does, which of them he owns, and how many
//! rounds he has for them. How he aims and shoots is in `arms/`, and whoever sells them in `dealer.rs`.

mod aim;
mod grenade;
mod lock;
#[cfg(test)]
mod range;
mod sale;
mod shot;

use serde::{Deserialize, Serialize};

pub use aim::{Sight, Trigger};
pub use sale::{Lack, Shelf, Tab};

pub(crate) use aim::Aim;
pub(crate) use grenade::Grenade;
pub(crate) use sale::Sale;
pub(crate) use shot::Traces;

/// One of them, in the order in which the dealer shows them. No maker in the world has these names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Arm {
    Kancil,
    Cakar,
    Badak,
    Banteng,
    Nanas,
}

/// How one holds it, and where on the wheel it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Pistol,
    Long,
    Grenade,
}

/// What there is to know about one.
#[derive(Clone, Copy, Debug)]
pub struct Facts {
    pub name: &'static str,
    pub kind: &'static str,
    /// What goes into it, as it stands on a box of that.
    pub rounds: &'static str,
    pub class: Class,
    /// What it costs in rusos, and how many rounds for it one buys at once, and for how much.
    pub price: i64,
    pub box_of: (u32, i64),
    /// Rounds that are in it at most, and that he can carry besides.
    pub holds: u32,
    pub most: u32,
    /// From 0 to 10: how much a hit does, how close to where he aims it goes, how quickly one is ready with it
    /// again, and how far away it still does all that. The dealer's screen shows these numbers.
    pub damage: f32,
    pub accuracy: f32,
    pub handling: f32,
    pub range: f32,
    /// Seconds between two shots, and in which he has reloaded it, or one shell into it.
    pub rests: f32,
    pub loads: f32,
    /// How many balls fly out of it at once.
    pub balls: u32,
    /// So many hits are the end of anybody, wherever these go and whatever somebody wears or sits behind. The harm
    /// above can only make that fewer.
    pub kills: u32,
}

impl Class {
    /// What a shelf with these is called.
    pub fn title(self) -> &'static str {
        match self {
            Self::Pistol => "Pistols",
            Self::Long => "Long arms",
            Self::Grenade => "Grenades",
        }
    }
}

impl Arm {
    pub const ALL: [Self; 5] = [Self::Kancil, Self::Cakar, Self::Badak, Self::Banteng, Self::Nanas];

    pub const fn facts(self) -> Facts {
        match self {
            Self::Kancil => Facts {
                name: "Kancil 38",
                kind: "Pocket revolver",
                rounds: ".38 rounds",
                class: Class::Pistol,
                price: 95_000,
                box_of: (10, 3_000),
                holds: 5,
                most: 60,
                damage: 4.8,
                accuracy: 4.6,
                handling: 7.4,
                range: 2.9,
                rests: 0.34,
                loads: 2.4,
                balls: 1,
                kills: 2,
            },
            Self::Cakar => Facts {
                name: "Cakar 9",
                kind: "Service pistol",
                rounds: "9 mm rounds",
                class: Class::Pistol,
                price: 180_000,
                box_of: (30, 6_000),
                holds: 15,
                most: 180,
                damage: 3.7,
                accuracy: 6.5,
                handling: 8.1,
                range: 4.4,
                rests: 0.15,
                loads: 1.7,
                balls: 1,
                kills: 2,
            },
            Self::Badak => Facts {
                name: "Badak 45",
                kind: "Heavy pistol",
                rounds: ".45 rounds",
                class: Class::Pistol,
                price: 290_000,
                box_of: (16, 7_000),
                holds: 8,
                most: 96,
                damage: 6.2,
                accuracy: 5.6,
                handling: 5.5,
                range: 5.0,
                rests: 0.24,
                loads: 1.9,
                balls: 1,
                kills: 2,
            },
            Self::Banteng => Facts {
                name: "Banteng 12",
                kind: "Pump shotgun",
                rounds: "12 gauge shells",
                class: Class::Long,
                price: 420_000,
                box_of: (12, 9_000),
                holds: 6,
                most: 48,
                damage: 9.4,
                accuracy: 2.8,
                handling: 3.1,
                range: 2.4,
                rests: 0.86,
                loads: 0.62,
                balls: 7,
                kills: 1,
            },
            Self::Nanas => Facts {
                name: "Nanas",
                kind: "Hand grenade",
                rounds: "",
                class: Class::Grenade,
                price: 35_000,
                box_of: (1, 35_000),
                holds: 1,
                most: 9,
                damage: 10.0,
                accuracy: 3.4,
                handling: 4.0,
                range: 3.2,
                rests: 1.4,
                loads: 0.0,
                balls: 0,
                kills: 1,
            },
        }
    }

    pub fn class(self) -> Class {
        self.facts().class
    }
}

/// What he has of one of them: whether it is his, the rounds in it, and those in his bag.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stock {
    pub owned: bool,
    pub loaded: u32,
    pub spare: u32,
}

/// All that he has.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arsenal(Vec<(Arm, Stock)>);

impl Arsenal {
    pub fn of(&self, arm: Arm) -> Stock {
        self.0.iter().find(|it| it.0 == arm).map_or_else(Stock::default, |it| it.1)
    }

    fn of_mut(&mut self, arm: Arm) -> &mut Stock {
        let place = self.0.iter().position(|it| it.0 == arm).unwrap_or_else(|| {
            self.0.push((arm, Stock::default()));
            self.0.len() - 1
        });
        &mut self.0[place].1
    }

    /// He has it. Of grenades there is one less with each that he throws.
    pub fn has(&self, arm: Arm) -> bool {
        let stock = self.of(arm);
        if arm.class() == Class::Grenade { stock.spare > 0 } else { stock.owned }
    }

    /// All that he has of a class.
    pub fn all(&self, class: Class) -> impl Iterator<Item = Arm> + '_ {
        Arm::ALL.into_iter().filter(move |it| it.class() == class && self.has(*it))
    }

    /// It is his from now on, and loaded.
    pub fn takes(&mut self, arm: Arm) {
        if arm.class() == Class::Grenade {
            return self.adds(arm, 1);
        }
        let holds = arm.facts().holds;
        let stock = self.of_mut(arm);
        (stock.owned, stock.loaded) = (true, holds);
    }

    /// Whether he can carry another box of rounds for it.
    pub fn has_room(&self, arm: Arm) -> bool {
        self.of(arm).spare < arm.facts().most
    }

    pub fn adds(&mut self, arm: Arm, rounds: u32) {
        let most = arm.facts().most;
        let stock = self.of_mut(arm);
        stock.spare = (stock.spare + rounds).min(most);
    }

    /// One round leaves it. Returns whether there was one.
    pub fn fires(&mut self, arm: Arm) -> bool {
        let stock = self.of_mut(arm);
        let store = if arm.class() == Class::Grenade { &mut stock.spare } else { &mut stock.loaded };
        let had = *store > 0;
        *store = store.saturating_sub(1);
        had
    }

    /// How many rounds would go into it now, `most` at once.
    pub fn takes_in(&self, arm: Arm, most: u32) -> u32 {
        let stock = self.of(arm);
        (arm.facts().holds.saturating_sub(stock.loaded)).min(stock.spare).min(most)
    }

    /// He puts so many of them into it.
    pub fn loads(&mut self, arm: Arm, most: u32) {
        let rounds = self.takes_in(arm, most);
        let stock = self.of_mut(arm);
        (stock.loaded, stock.spare) = (stock.loaded + rounds, stock.spare - rounds);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_buys_one_has_it_loaded_and_reloads_from_his_bag() {
        let mut arsenal = Arsenal::default();
        assert!(Arm::ALL.iter().all(|it| !arsenal.has(*it)) && !arsenal.fires(Arm::Cakar));
        arsenal.takes(Arm::Cakar);
        assert_eq!(arsenal.of(Arm::Cakar), Stock { owned: true, loaded: 15, spare: 0 });
        for _ in 0..6 {
            assert!(arsenal.fires(Arm::Cakar));
        }
        assert_eq!(arsenal.takes_in(Arm::Cakar, 99), 0, "there is nothing in his bag");
        arsenal.adds(Arm::Cakar, 4);
        arsenal.loads(Arm::Cakar, 99);
        assert_eq!(arsenal.of(Arm::Cakar), Stock { owned: true, loaded: 13, spare: 0 });
        arsenal.adds(Arm::Cakar, 1000);
        assert!(!arsenal.has_room(Arm::Cakar) && arsenal.of(Arm::Cakar).spare == 180);
    }

    #[test]
    fn a_grenade_is_gone_once_it_is_thrown() {
        let mut arsenal = Arsenal::default();
        arsenal.takes(Arm::Nanas);
        arsenal.takes(Arm::Nanas);
        assert_eq!(arsenal.all(Class::Grenade).collect::<Vec<_>>(), [Arm::Nanas]);
        assert!(arsenal.fires(Arm::Nanas) && arsenal.has(Arm::Nanas));
        assert!(arsenal.fires(Arm::Nanas) && !arsenal.has(Arm::Nanas) && !arsenal.fires(Arm::Nanas));
    }

    #[test]
    fn what_he_has_is_there_again_another_day() {
        let mut arsenal = Arsenal::default();
        arsenal.takes(Arm::Banteng);
        arsenal.adds(Arm::Badak, 16);
        let kept = serde_json::to_string(&arsenal).unwrap();
        assert_eq!(serde_json::from_str::<Arsenal>(&kept).unwrap(), arsenal);
    }

    #[test]
    fn a_better_one_costs_more() {
        let pistols: Vec<Facts> = Arm::ALL.into_iter().map(Arm::facts).filter(|it| it.class == Class::Pistol).collect();
        assert!(pistols.windows(2).all(|it| it[0].price < it[1].price));
        for it in Arm::ALL.map(Arm::facts) {
            assert!([it.damage, it.accuracy, it.handling, it.range].iter().all(|bar| (0.0..=10.0).contains(bar)));
            assert!(it.price % 1000 == 0 && it.box_of.1 % 1000 == 0 && it.name.len() < 14);
        }
    }
}
