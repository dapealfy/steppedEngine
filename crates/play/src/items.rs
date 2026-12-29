//! What he has with him, in eight places around a wheel. Each place is for one sort of things and never
//! changes, so that the player finds it without looking, even while it is empty. What he chooses there he
//! puts on, takes out, or carries in his right hand from then on: his rod, his fish on a cord, or a weapon.
//! While he needs that hand for something else they are in his bag or on his back, and after that he has
//! them in it again.

use std::f32::consts::FRAC_PI_2;

use glam::{Mat4, Quat, Vec3};
use studio_town::fish::{self, FISH};
use studio_town::{Mesh, Prop};

use crate::arms::{Arm, Class};
use crate::body::{Follow, Grasp};
use crate::door::ease;
use crate::fishing::{self, Caught};
use crate::math::{approach, dangle, way_of};
use crate::purse::written;
use crate::{Mover, Play, STEP};

/// Seconds that he takes to reach for his bag and come back, and after which something is in his hand
/// instead of in the bag, or the other way round.
const REACHES: f32 = 0.56;
const GRABS: f32 = 0.26;
/// Seconds in which his fingers close, and in which he turns something long so that it points ahead of him.
const CLOSES: f32 = 0.12;
const LEVELS: f32 = 0.28;
/// So many fish hang from his hand at most, and so far each of them is turned away from the first one,
/// in radians.
const MOST: usize = 3;
const APART: [f32; MOST] = [0.0, 0.62, -0.55];
/// How long and how thick their cord is, and from the middle of his fist to where it comes out of that,
/// in metres.
const CORD: f32 = 0.10;
const THICK: f32 = 0.0034;
const FIST: f32 = 0.043;
/// So high above the ground his fist hangs, and so far above it a fish ends at least, in metres.
const HIGH: f32 = 0.80;
const ABOVE: f32 = 0.10;

/// A place on the wheel, for one sort of things.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Pistols,
    Masks,
    Rods,
    /// Whatever he brings along, such as fish.
    Bag,
    /// His hands, without anything in them.
    Empty,
    /// What else he can change about how he looks.
    Looks,
    LongGuns,
    Grenades,
}

impl Place {
    /// All of them, clockwise from the top.
    pub const ALL: [Self; 8] = [Self::Pistols, Self::Masks, Self::Rods, Self::Bag, Self::Empty, Self::Looks, Self::LongGuns, Self::Grenades];

    /// What stands there while he has nothing for it, what sort of things it is for, and what there is to
    /// know about that.
    pub fn without(self) -> [&'static str; 3] {
        match self {
            Self::Pistols => ["No pistol", "Pistols", SOLD],
            Self::LongGuns => ["No long gun", "Long arms", SOLD],
            Self::Rods => ["No fishing rod", "Tools", "The fish market in the harbour sells them"],
            Self::Grenades => ["No grenades", "Grenades", SOLD],
            _ => ["Nothing", "Bag", "What you catch or deliver is in here"],
        }
    }
}

/// Where weapons come from.
const SOLD: &str = "Alvaro sells them. His number is in your phone";

/// Something that he has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Thing {
    Rod,
    /// All of his fish of a kind, which is this one of [`FISH`].
    Fish(usize),
    /// What he brings somebody for RydeGo: food, or else a parcel.
    Order {
        food: bool,
    },
    /// What somebody in the street has given him for the docks.
    Parcel,
    /// Nothing in his hands.
    Nothing,
    Mask,
    Clothes,
    Hair,
    Arm(Arm),
}

/// The one that he carries on his back.
pub(crate) const LONG_GUN: Thing = Thing::Arm(Arm::Banteng);

/// How something stands on the wheel.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub thing: Thing,
    pub name: &'static str,
    /// What sort of thing it is.
    pub kind: &'static str,
    /// What there is to know about it, or what happens if he chooses it.
    pub about: String,
    /// He has it in his hand already, or on.
    pub used: bool,
    /// He can choose it right now.
    pub open: bool,
}

/// What he carries in his right hand.
#[derive(Default)]
pub(crate) struct Items {
    /// What he wants to have there, and what he has put away last.
    wants: Option<Thing>,
    last: Option<Thing>,
    /// What is in it, and seconds since he has begun to reach for something else, while he does.
    holds: Option<Thing>,
    reaches: Option<f32>,
    /// He reaches over his shoulder for that, where the long gun hangs, and not into his bag.
    over: bool,
    closed: f32,
    levels: f32,
    lifts: Follow,
    /// The lower end of what hangs from it, in the last two steps.
    swings: [Vec3; 2],
    drawn: [Option<Mat4>; MOST + 1],
    slung: Option<Mat4>,
}

impl Items {
    /// One step of the physics.
    fn go_on(&mut self, play: &mut Play) {
        // The last grenade is gone while his arm still throws it.
        let has = |it: &Thing| (play.owns(*it) || play.weapon.is_throwing()) && (*it != LONG_GUN || play.long_gun);
        (self.wants, self.holds) = (self.wants.filter(has), self.holds.filter(has));
        let fishes = play.fishing.has_hands();
        if fishes && self.wants == Some(Thing::Rod) {
            // It goes from one hand into both of them, and back.
            (self.holds, self.reaches) = (self.wants, None);
        } else if fishes || !play.has_free_hands() || play.pocket.phone.is_out() || play.pocket.phone.up() > 0.0 {
            (self.holds, self.reaches) = (None, None);
        } else if self.reaches.is_none() && self.wants != self.holds {
            self.reaches = Some(0.0);
            self.over = [self.wants, self.holds].contains(&Some(LONG_GUN));
            play.pocket.sound("cloth", -4.0);
        }
        if let Some(since) = &mut self.reaches {
            if (*since..*since + STEP).contains(&GRABS) {
                self.holds = self.wants;
            }
            *since += STEP;
        }
        self.reaches = self.reaches.filter(|it| *it < REACHES);
        let reaches = self.reaches.map_or(0.0, |it| ease(0.0, GRABS, it) * (1.0 - ease(GRABS, REACHES, it)));
        self.closed = approach(self.closed, f32::from(self.holds.is_some()), STEP / CLOSES);
        self.levels = approach(self.levels, f32::from(self.holds == Some(Thing::Rod)), STEP / LEVELS);
        // A long fish would drag along the ground.
        let long = self.hanging(play).first().map_or(0.0, |it| CORD + it.long());
        self.lifts.go((long + ABOVE - HIGH).max(0.0), 0.08);
        let Some(body) = &mut play.body else { return };
        body.grasps = Grasp { closed: self.closed, reaches, over: self.over, lifts: self.lifts.now, levels: ease(0.0, 1.0, self.levels) };
        let (feet, facing) = (play.person.feet, play.person.facing);
        if let Some(fist) = body.fist(None, 1) {
            self.swings = dangle(self.swings, (body.frame(feet, facing) * fist).w_axis.truncate(), 0.3);
        }
    }

    /// The fish that hang from his hand, the heaviest one first.
    fn hanging(&self, play: &Play) -> Vec<Caught> {
        let Some(Thing::Fish(kind)) = self.holds else { return Vec::new() };
        let mut fish: Vec<Caught> = play.pocket.tackle.catch.iter().filter(|it| it.kind == kind).copied().collect();
        fish.sort_by(|a, b| b.kilos.total_cmp(&a.kilos));
        fish.truncate(MOST);
        fish
    }

    /// He has it in his hand right now, where one sees it.
    pub(crate) fn shows(&self, thing: Thing) -> bool {
        self.holds == Some(thing)
    }

    /// Draws what is in his right fist, while that is there, and the gun on his back if it is `slung`. A weapon in
    /// his fists is up to `arms/aim.rs`.
    pub(crate) fn build(&mut self, play: &Play, fist: Option<Mat4>, slung: Option<Mat4>, mesh: &mut Mesh, movers: &mut Vec<Mover>) {
        let before = std::mem::replace(&mut self.slung, slung);
        if let Some(now) = slung {
            for part in [Prop::LongGun, Prop::LongGunPump] {
                mesh.prop(part, now, before.unwrap_or(now));
            }
        }
        let Some((thing, fist)) = self.holds.zip(fist).filter(|_| !play.fishing.is_out()) else {
            self.drawn = Default::default();
            return;
        };
        let mut own = Mesh::default();
        match thing {
            Thing::Rod => fishing::pushed_together(&mut own, &fist),
            Thing::Fish(_) => self.hang(play, &fist, mesh, &mut own),
            _ => {}
        }
        Mover::show(&own, fist, &mut self.drawn[0], mesh, movers);
    }

    /// Hangs his fish from there. Their cord goes into a mesh of its own.
    fn hang(&mut self, play: &Play, fist: &Mat4, mesh: &mut Mesh, cord: &mut Mesh) {
        let share = play.share();
        let [along, at] = [fist.y_axis, fist.w_axis].map(|it| it.truncate());
        let up = (at - self.swings[0].lerp(self.swings[1], share)).normalize_or(Vec3::Y);
        // One side of them lies against his leg.
        let side = way_of(play.person.shown(share).1 + FRAC_PI_2);
        for (place, fish) in self.hanging(play).into_iter().enumerate() {
            let up = Quat::from_axis_angle(side, 0.12 * APART[place]) * up;
            let out = (Quat::from_axis_angle(up, APART[place]) * side).reject_from(up).normalize_or(Vec3::Z);
            let mouth = at - up * CORD;
            let now = fish.hung(mouth, up, out);
            mesh.prop(fish.fish().prop, now, self.drawn[place + 1].replace(now).unwrap_or(now));
            for end in [-FIST, FIST] {
                fish::line(cord, &[at + along * end, mouth], [THICK; 2]);
            }
        }
    }
}

impl Play {
    /// What he has for a place, in the order in which the player goes through it.
    pub fn items(&self, place: Place) -> Vec<Item> {
        let things = match place {
            Place::Pistols => self.arsenal().all(Class::Pistol).map(Thing::Arm).collect(),
            Place::Grenades => self.arsenal().all(Class::Grenade).map(Thing::Arm).collect(),
            Place::LongGuns => self.arsenal().all(Class::Long).map(Thing::Arm).collect(),
            Place::Masks => vec![Thing::Mask],
            Place::Rods => vec![Thing::Rod],
            Place::Bag => {
                let brings = [Thing::Order { food: true }, Thing::Order { food: false }, Thing::Parcel];
                brings.into_iter().chain((0..FISH.len()).map(Thing::Fish)).collect()
            }
            Place::Empty => vec![Thing::Nothing],
            Place::Looks => vec![Thing::Clothes, Thing::Hair],
        };
        things.into_iter().filter(|it| self.owns(*it)).map(|it| self.item(it)).collect()
    }

    fn owns(&self, thing: Thing) -> bool {
        let tackle = &self.pocket.tackle;
        match thing {
            Thing::Rod => tackle.rod,
            Thing::Fish(kind) => tackle.catch.iter().any(|it| it.kind == kind),
            Thing::Order { food } => self.pocket.shift.brings().is_some_and(|it| it.0 == food),
            Thing::Parcel => self.streets.as_ref().is_some_and(|it| it.has_parcel()),
            Thing::Clothes => !self.wardrobe.is_empty(),
            Thing::Arm(arm) => self.arsenal().has(arm),
            _ => true,
        }
    }

    fn item(&self, thing: Thing) -> Item {
        let carries = self.items.wants == Some(thing);
        let either = |is: bool, on: &str, off: &str| if is { on.to_owned() } else { off.to_owned() };
        let (name, about, used) = match thing {
            Thing::Rod => ("Fishing rod", "For the sea, rivers and lakes".into(), carries),
            Thing::Fish(kind) => {
                let all = self.pocket.tackle.catch.iter().filter(|it| it.kind == kind);
                let (count, kilos, rusos) = all.fold((0, 0.0, 0), |(count, kilos, rusos), it| (count + 1, kilos + it.kilos, rusos + it.worth()));
                let many = if count > 1 { format!("{count} fish, ") } else { String::new() };
                (FISH[kind].name, format!("{many}{kilos:.1} kg\nWorth {}", written(rusos)), carries)
            }
            Thing::Order { .. } => ("Order", self.pocket.shift.brings().map_or(String::new(), |it| it.1), true),
            Thing::Parcel => ("Parcel", "For the docks".into(), true),
            Thing::Nothing => ("Empty hands", "Put everything away".into(), self.items.wants.is_none() && !self.long_gun),
            Thing::Mask => ("Mask", either(self.masked, "Take it off", "Put it on"), self.masked),
            Thing::Clothes => ("Clothes", "Change into others".into(), false),
            Thing::Hair => ("Hair dye", either(self.dyed, "Wash it out", "Dye it copper"), self.dyed),
            Thing::Arm(arm) => {
                let stock = self.arsenal().of(arm);
                let about = match arm.class() {
                    Class::Grenade => format!("{} left", stock.spare),
                    _ => format!("{} loaded, {} more", stock.loaded, stock.spare),
                };
                (arm.facts().name, about, carries || arm == Arm::Banteng && self.long_gun)
            }
        };
        let kind = match thing {
            Thing::Rod => "Tools",
            Thing::Fish(_) => "Fish",
            Thing::Order { .. } | Thing::Parcel => "Delivery",
            Thing::Nothing => "Unarmed",
            Thing::Mask => "Disguise",
            Thing::Clothes | Thing::Hair => "Looks",
            Thing::Arm(arm) => arm.facts().kind,
        };
        // From a saddle or a seat he doesn't get at his bag.
        let open = matches!(thing, Thing::Nothing | Thing::Order { .. } | Thing::Parcel) || self.is_on_his_feet();
        Item { thing, name, kind, about: if open { about } else { "Only on your feet".into() }, used, open }
    }

    pub(crate) fn is_on_his_feet(&self) -> bool {
        self.driving.is_none() && self.boarding.is_none() && !self.is_aboard() && !self.is_down() && !self.has_a_board()
    }

    /// Where on the wheel he finds what he has in his hand.
    pub fn place_in_hand(&self) -> Place {
        match self.items.wants {
            Some(Thing::Rod) => Place::Rods,
            Some(Thing::Fish(_)) => Place::Bag,
            Some(Thing::Arm(arm)) => match arm.class() {
                Class::Pistol => Place::Pistols,
                Class::Long => Place::LongGuns,
                Class::Grenade => Place::Grenades,
            },
            _ => Place::Empty,
        }
    }

    /// He takes that, puts it on, or puts it away. Returns what there is to say about it, because one
    /// hardly sees that from behind him.
    pub fn choose(&mut self, thing: Thing) -> Option<&'static str> {
        match thing {
            Thing::Rod | Thing::Fish(_) | Thing::Arm(_) => self.carry(Some(thing)),
            Thing::Nothing => {
                self.carry(None);
                self.long_gun = false;
            }
            Thing::Mask => {
                self.masked = !self.masked;
                return Some(if self.masked { "Mask on" } else { "Mask off" });
            }
            Thing::Hair => {
                self.dyed = !self.dyed;
                return Some(if self.dyed { "Copper hair" } else { "Dark hair" });
            }
            Thing::Clothes => return (!self.open_closet()).then_some("Not right now"),
            Thing::Order { .. } | Thing::Parcel => {}
        }
        None
    }

    /// He slings the shotgun over his back, or puts it away altogether.
    pub fn sling(&mut self) -> &'static str {
        if !self.arsenal().has(Arm::Banteng) {
            return "You have no long gun";
        }
        self.long_gun = !self.long_gun;
        if self.long_gun { "Carrying shotgun" } else { "Shotgun put away" }
    }

    /// He puts away what he carries, or takes it into his hand again. False if there has been nothing.
    pub fn swap_hands(&mut self) -> bool {
        let next = self.items.last.filter(|it| self.items.wants.is_none() && self.owns(*it));
        let swaps = self.is_on_his_feet() && (self.items.wants.is_some() || next.is_some());
        if swaps {
            self.carry(next);
        }
        swaps
    }

    pub(crate) fn carry(&mut self, thing: Option<Thing>) {
        if self.items.wants != thing {
            self.items.last = self.items.wants.or(self.items.last);
        }
        self.items.wants = thing;
        self.long_gun |= thing == Some(LONG_GUN);
        self.pocket.phone.put_away();
        if thing != Some(Thing::Rod) && self.fishing.is_busy() {
            self.fishing.puts_away();
        }
    }

    /// One step of the physics of what he carries.
    pub(crate) fn tend_items(&mut self) {
        let mut items = std::mem::take(&mut self.items);
        items.go_on(self);
        self.items = items;
    }

    /// What he has in his right hand at the moment, so that he can't do anything else with it.
    pub fn in_hand(&self) -> Option<Thing> {
        if self.fishing.has_hands() { Some(Thing::Rod) } else { self.items.holds }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use studio_assets::people::wardrobe::{Garment, Sort};
    use studio_core::{HeightField, Network, Swell};
    use studio_town::Settled;

    use super::*;
    use crate::{Controls, Land, Start};

    fn on_foot() -> Play {
        let land = Land {
            heights: Arc::new(HeightField::level(1024.0, 129)),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: None,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let mut play = Play::new(land, Start::Standing { feet: Vec3::ZERO, facing: 0.0 });
        while !play.started {
            go_on(&mut play, 0.1);
        }
        play.pocket.tackle.catch = [(4, 1.0), (1, 2.0), (4, 0.5)].map(|(kind, kilos)| Caught { kind, kilos }).into();
        play
    }

    fn go_on(play: &mut Play, seconds: f32) {
        for _ in 0..(seconds / STEP).ceil() as usize {
            play.time += STEP;
            play.update(STEP, &Controls::default());
            std::thread::sleep(std::time::Duration::from_micros(100));
        }
    }

    #[test]
    fn a_place_holds_only_what_he_has() {
        let mut play = on_foot();
        let things = |play: &Play, place| play.items(place).iter().map(|it| it.thing).collect::<Vec<_>>();
        assert!([Place::Pistols, Place::Grenades, Place::LongGuns, Place::Rods].iter().all(|it| play.items(*it).is_empty()));
        assert_eq!(things(&play, Place::Looks), [Thing::Hair]);
        [Arm::Badak, Arm::Kancil, Arm::Nanas, Arm::Nanas].into_iter().for_each(|it| play.pocket.arsenal.takes(it));
        assert_eq!(things(&play, Place::Pistols), [Thing::Arm(Arm::Kancil), Thing::Arm(Arm::Badak)]);
        assert_eq!(play.items(Place::Grenades)[0].about, "2 left");
        assert_eq!(play.items(Place::Pistols)[1].about, "8 loaded, 0 more");
        play.pocket.tackle.rod = true;
        play.wardrobe = vec![Garment { id: "tank-top".into(), shown: "Tank Top".into(), sort: Sort::Tee, price: 0, shop: None }];
        assert_eq!((things(&play, Place::Looks), things(&play, Place::Rods)), (vec![Thing::Clothes, Thing::Hair], vec![Thing::Rod]));
        // The two of a kind are one thing.
        assert_eq!(things(&play, Place::Bag), [Thing::Fish(1), Thing::Fish(4)]);
        let both = &play.items(Place::Bag)[1];
        assert!(both.open && both.about.starts_with("2 fish, 1.5 kg"), "{both:?}");
    }

    #[test]
    fn he_carries_it_whenever_he_has_a_hand_free() {
        let mut play = on_foot();
        assert!(!play.swap_hands(), "he has had nothing yet");
        play.choose(Thing::Fish(1));
        go_on(&mut play, 0.1);
        assert_eq!(play.in_hand(), None, "he still reaches for it");
        let mut after = |change: &dyn Fn(&mut Play)| {
            change(&mut play);
            go_on(&mut play, 1.5);
            (play.in_hand(), play.place_in_hand())
        };
        let fish = (Some(Thing::Fish(1)), Place::Bag);
        assert_eq!(after(&|_| {}), fish);
        assert_eq!(after(&|it| assert!(it.swap_hands())), (None, Place::Empty));
        assert_eq!(after(&|it| assert!(it.swap_hands())), fish);
        assert_eq!(after(&|it| it.pocket.phone.toggle()), (None, Place::Bag));
        assert_eq!(after(&|it| it.pocket.phone.toggle()), fish);
        // Whatever he has sold is gone, and so is the shotgun once he has put that away.
        assert_eq!(after(&|it| it.pocket.tackle.catch.clear()), (None, Place::Empty));
        assert_eq!(after(&|it| assert!(!it.swap_hands())), (None, Place::Empty));
        assert_eq!(after(&|it| assert_eq!(it.sling(), "You have no long gun")), (None, Place::Empty));
        assert_eq!(after(&|it| it.pocket.arsenal.takes(Arm::Banteng)), (None, Place::Empty));
        assert_eq!(after(&|it| assert!(it.choose(LONG_GUN).is_none() && it.long_gun)), (Some(LONG_GUN), Place::LongGuns));
        assert_eq!(after(&|it| assert_eq!(it.sling(), "Shotgun put away")), (None, Place::Empty));
    }
}
