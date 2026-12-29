//! Fishing. At the fish market in the harbour he buys a rod, and from then on he casts it wherever he
//! stands at the sea, at a river or at a lake. After a while something pulls the float under, and
//! whoever answers that in time has a fish. The market buys all of them, and so do the convenience
//! stores, for a little less. One key does all of it, whichever is possible where he is. Only the rod
//! he buys from the seller, once he has turned to them: see [`Play::wares`].
//!
//! A fish is only seen once it comes out of the water. None live in the rice fields: what stands there
//! is no water that [`Land::water`](crate::Land::water) knows.

#[cfg(test)]
mod island;
mod show;

pub(crate) use show::pushed_together;

use std::f32::consts::{PI, TAU};

use glam::{Mat4, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use serde::{Deserialize, Serialize};
use studio_assets::cars::Class;
use studio_core::BuildingKind;
use studio_town::fish::{DRAWN, FISH, Fish, PUSHED, ROD};

use crate::body::{Angling, Follow};
use crate::car::Car;
use crate::crowd::{Does, Luck};
use crate::door::ease;
use crate::kecak::PRICE;
use crate::math::{dangle, heading_of, turn_between, way_of};
use crate::person::Person;
use crate::purse::{COIN, coins, written};
use crate::{Play, STEP, water};

/// How far ahead of him the float comes down, in metres, the best places first, and so far to the right
/// of where the player looks, in radians. Straight ahead he would stand in front of it himself. Farther
/// than `USUAL` he only casts over water that is too shallow, from a flat beach.
const CASTS: [f32; 16] = [9.0, 10.0, 8.0, 11.0, 7.0, 12.0, 6.0, 13.0, 5.0, 4.0, 3.5, 16.0, 19.0, 22.0, 26.0, 30.0];
const USUAL: f32 = 13.0;
const ASIDE: [f32; 10] = [0.17, 0.3, 0.0, -0.3, 0.65, -0.65, 1.0, -1.0, 1.45, -1.45];
/// The water is at least so deep there, and lies between so far below his feet and above them, in metres.
const DEEP: f32 = 0.3;
const LEVELS: [f32; 2] = [-8.0, 0.6];
/// Seconds for taking out the rod, for swinging it back, until the line runs out, for lifting a fish out
/// of the water, for looking at it, for putting the rod away, and until he does that by himself.
const TAKES: f32 = 1.05;
const SWINGS: f32 = 0.50;
const RELEASES: f32 = 0.61;
const LIFTS: f32 = 0.80;
const SHOWS: f32 = 4.2;
const STOWS: f32 = 0.35;
const PUTS_AWAY: f32 = 0.5;
const RESTS: f32 = 20.0;
/// Between so many seconds pass until something bites, and then he has so many to answer that.
const BITES: [f32; 2] = [4.5, 13.0];
const ANSWERS: f32 = 1.8;
/// A fish that only tries the hook pulls at the float for so many seconds, and so far, in metres.
const NIBBLES: (f32, f32) = (0.42, 0.05);
/// Whoever wants to go away for so many seconds puts the rod away, and with a fish on it for so many.
const LEAVES: [f32; 2] = [0.1, 0.4];
/// So far a boat that he stands on may drift from the float, in metres.
const DRIFTS: f32 = 40.0;
/// He never has more fish than that with him.
const BAG: usize = 30;
/// What a store pays, as a share of what the market does.
const STORE: f32 = 0.8;
/// He can trade so close to where one stands at the market, and to the cash register of a store.
const CLOSE: [f32; 2] = [1.7, 2.2];
/// With a seller he has turned to he trades over the counter if their head is so close to his.
const OVER: f32 = 4.0;
/// So often the screen says what to do with a rod.
const TOLD: u32 = 3;
/// How long the line is that hangs from the end of the rod before he casts it, in metres.
const HANGS: f32 = 0.55;

/// A fish that he has caught: which of all kinds, and how many kilos it weighs.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Caught {
    pub kind: usize,
    pub kilos: f32,
}

impl Caught {
    pub fn fish(&self) -> &'static Fish {
        &FISH[self.kind % FISH.len()]
    }

    /// What the market pays for it, in rusos.
    pub fn worth(&self) -> i64 {
        coins(1000.0 * self.fish().kilo * self.kilos).max(COIN)
    }

    /// How long it is, in metres.
    pub(crate) fn long(&self) -> f32 {
        self.fish().prop.size().z * self.fish().size(self.kilos)
    }

    /// One that lives in the sea, or in the rivers and lakes. Most of them are small.
    fn by_chance(sea: bool, luck: &mut Luck) -> Self {
        let mut share = luck.share();
        let lives = |it: &(usize, &Fish)| it.1.sea == sea;
        let (kind, fish) = (FISH.iter().enumerate().filter(lives))
            .find(|(_, it)| {
                share -= it.share;
                share <= 0.0
            })
            .or(FISH.iter().enumerate().rfind(lives))
            .expect("something lives everywhere");
        let kilos = fish.weighs[0] + (fish.weighs[1] - fish.weighs[0]) * luck.share().powf(2.2);
        Self { kind, kilos: (10.0 * kilos).round() / 10.0 }
    }
}

/// What he has for it, which is still there when he comes back another day.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tackle {
    pub rod: bool,
    /// What he has caught and not sold yet.
    pub catch: Vec<Caught>,
    /// How often he has cast it.
    pub casts: u32,
}

/// Where one buys and sells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Counter {
    Market,
    Store,
    /// Only for the show at the temple on the cliff.
    Tickets,
}

impl Counter {
    /// Who buys fish at the register of a building of that kind.
    pub(crate) fn behind_register(kind: BuildingKind) -> Option<Self> {
        matches!(kind, BuildingKind::MiniMart | BuildingKind::GasStation).then_some(Self::Store)
    }

    /// What it pays for all of them together.
    fn pays(self, catch: &[Caught]) -> i64 {
        let all: i64 = catch.iter().map(Caught::worth).sum();
        if self == Self::Market { all } else { coins(STORE * all as f32).max(COIN) }
    }
}

/// Where the float goes: a place on the water, which is that of the sea or not, and the way there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Spot {
    place: Vec3,
    sea: bool,
    heading: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Doing {
    /// The rod is in his bag.
    #[default]
    Nothing,
    /// He draws it out, and turns to the water.
    TakesOut,
    /// He swings it, and the float flies.
    Casts,
    /// The float lies on the water.
    Waits,
    /// Something has pulled it under.
    Bites,
    /// He winds in what has bitten, or only the line.
    Reels(Option<Caught>),
    /// It comes out of the water and into his hand.
    Lifts(Caught),
    /// He turns around with it and holds it up.
    Shows(Caught),
    /// He could cast again.
    Stands,
    PutsAway,
}

/// How he stands there with the rod: where his right fist is in his own frame, how far the rod points up
/// from there and to his left, in radians, how much of his left arm is at it at all, at its reel and at a
/// fish, and how far his chest turns to the left and bows.
type Held = [f32; 10];
const AT_HIP: Held = [-0.27, 0.92, -0.08, -0.45, 0.10, 0.0, 0.0, 0.0, -0.12, 0.02];
const READY: Held = [-0.15, 1.05, 0.27, 0.62, 0.05, 1.0, 0.0, 0.0, 0.06, 0.02];
const BACK: Held = [-0.25, 1.46, 0.03, 2.15, 0.25, 0.0, 0.0, 0.0, -0.30, -0.06];
const AHEAD: Held = [-0.13, 1.28, 0.43, 0.32, 0.04, 0.0, 0.0, 0.0, 0.16, 0.12];
const STRIKES: Held = [-0.17, 1.24, 0.15, 1.18, 0.0, 1.0, 0.3, 0.0, 0.02, -0.12];
const REELS: Held = [-0.15, 1.07, 0.25, 0.90, 0.05, 1.0, 1.0, 0.0, 0.05, -0.05];
const RAISES: Held = [-0.21, 1.20, 0.24, 1.28, -0.05, 1.0, 0.0, 1.0, 0.0, -0.05];
const PRESENTS: Held = [-0.27, 1.02, 0.20, 1.22, -0.45, 1.0, 0.0, 1.0, 0.0, -0.02];

/// What he does with his rod, and what he and the screen know of it.
#[derive(Default)]
pub struct Fishing {
    doing: Doing,
    since: f32,
    spot: Spot,
    /// The float in the last two steps, and from where it comes, with the seconds that it takes.
    float: [Vec3; 2],
    from: (Vec3, f32),
    /// The water in front of his feet, where a fish comes out of it.
    lands: Vec3,
    /// When something bites, and when it has only tried before that.
    bite: f32,
    nibbles: [f32; 2],
    /// Which way he faces while he fishes.
    faces: f32,
    held: [Follow; 10],
    /// How far his arms are at the rod, whether that is in his hand, and how far it is drawn out.
    share: f32,
    out: bool,
    long: f32,
    /// How far it is bent at its end by what pulls at the line and by how he swings it, in metres, and
    /// how far the handle of its reel has turned.
    pull: Follow,
    whip: Follow,
    turned: f32,
    /// For how many seconds he has wanted to go away.
    leaves: f32,
    /// Seconds until a fish that is pulled in beats the water again.
    beats: f32,
    /// What the screen says, and for how many seconds more.
    says: Option<(String, f32)>,
    /// Seconds since he has traded something over a counter.
    trades: Option<f32>,
    /// Whether he is at a counter, and at water, and seconds until he looks again.
    near: Option<Counter>,
    at_water: bool,
    looks: f32,
    luck: Luck,
    drawn: [Option<Mat4>; 2],
}

impl Fishing {
    /// He stands there with it and goes nowhere.
    pub(crate) fn is_busy(&self) -> bool {
        !matches!(self.doing, Doing::Nothing | Doing::PutsAway)
    }

    /// His arms are at the rod, also while he puts it away.
    pub(crate) fn has_hands(&self) -> bool {
        self.doing != Doing::Nothing
    }

    /// The rod is in his hands.
    pub(crate) fn is_out(&self) -> bool {
        self.out
    }

    /// How fast he turns to the water, or to whoever shall see his fish, in radians a second to the right.
    /// That is a lot for a small angle, because his feet hold his chest back.
    pub(crate) fn turns(&self, person: &Person) -> Option<f32> {
        self.is_busy().then(|| (9.0 * turn_between(person.facing, self.faces)).clamp(-3.4, 3.4))
    }

    /// What the camera looks at while he turns around and holds up a fish: it comes a little closer, and
    /// goes on looking where it does. What it attends to is always a little to the right of its middle.
    pub(crate) fn admires(&self, camera: &crate::follow::Follow) -> Option<Vec3> {
        let aim = camera.aim;
        matches!(self.doing, Doing::Shows(_)).then(|| camera.view().eye + way_of(aim.x + 0.1) * aim.y.cos() + Vec3::Y * aim.y.sin())
    }

    /// How hard something pulls at his line, from 0 to 1. A fish does not do that evenly.
    pub(crate) fn tugs(&self) -> f32 {
        match self.doing {
            Doing::Bites => 0.6 + 0.4 * (19.0 * self.since).sin(),
            Doing::Reels(Some(_)) => 0.35 + 0.25 * (8.0 * self.since).sin(),
            _ => 0.0,
        }
    }

    fn turn_to(&mut self, doing: Doing) {
        (self.doing, self.since) = (doing, 0.0);
    }

    fn say(&mut self, words: impl Into<String>, seconds: f32) {
        self.says = Some((words.into(), seconds));
    }

    pub(crate) fn puts_away(&mut self) {
        if matches!(self.doing, Doing::Bites | Doing::Reels(Some(_))) {
            self.say("It got away.", 3.0);
        }
        self.turn_to(Doing::PutsAway);
    }

    /// The key for it has gone down.
    fn press(&mut self, play: &mut Play) {
        match self.doing {
            Doing::Nothing | Doing::PutsAway => match self.near {
                Some(Counter::Market) if !play.pocket.tackle.rod && play.pocket.tackle.catch.is_empty() => {
                    self.say("You have no rod yet. Hold [Right mouse] on the seller to buy one.", 5.0);
                }
                Some(counter) => _ = self.trade(play, counter),
                None => self.begin(play),
            },
            Doing::Stands => self.cast(play),
            Doing::Shows(_) if self.since > 0.8 => self.cast(play),
            Doing::Waits => self.reel(play, None),
            Doing::Bites => {
                let caught = Caught::by_chance(self.spot.sea, &mut self.luck);
                self.reel(play, Some(caught));
            }
            _ => {}
        }
    }

    /// He takes out his rod, if he has one and there is water.
    fn begin(&mut self, play: &mut Play) {
        let spot = play.fishing_spot();
        let tackle = &play.pocket.tackle;
        match spot {
            _ if play.pocket.shift.has_bag() => self.say("Deliver the order first.", 3.0),
            Some(_) if !tackle.rod => self.say("You need a fishing rod. The fish market in the harbour sells them.", 5.0),
            Some(_) if tackle.catch.len() >= BAG => self.say("Your bag is full. Sell some fish first.", 4.0),
            Some(spot) => {
                (self.spot, self.faces) = (spot, spot.heading);
                play.pocket.phone.put_away();
                self.turn_to(Doing::TakesOut);
            }
            None if play.is_at_rice() => self.say("No fish live in a rice field.", 3.5),
            None if tackle.rod && play.is_at_water() => self.say("There is no deep water in reach here.", 3.5),
            None if tackle.rod => self.say("Fishing needs the sea, a river or a lake.", 3.5),
            None => {}
        }
    }

    fn cast(&mut self, play: &Play) {
        if play.pocket.tackle.catch.len() >= BAG {
            return self.say("Your bag is full. Sell some fish first.", 4.0);
        }
        match play.fishing_spot() {
            Some(spot) => {
                (self.spot, self.faces) = (spot, spot.heading);
                self.turn_to(Doing::Casts);
            }
            None => self.say("There is no water that way.", 3.0),
        }
    }

    fn reel(&mut self, play: &Play, caught: Option<Caught>) {
        let far = self.float[1].xz().distance(play.person.feet.xz());
        let seconds = caught.map_or(0.6 + 0.09 * far, |it| (2.0 + 0.55 * it.kilos).min(4.6).max(0.17 * far));
        (self.from, self.beats) = ((self.float[1], seconds), 0.35);
        self.lands = play.shallows(self.spot);
        self.turn_to(Doing::Reels(caught));
    }

    /// Fish for money, or money for a rod. Says whether anything has gone over the counter.
    fn trade(&mut self, play: &mut Play, counter: Counter) -> bool {
        let (purse, tackle) = (&mut play.pocket.purse, &mut play.pocket.tackle);
        if !tackle.catch.is_empty() {
            let rusos = counter.pays(&tackle.catch);
            purse.earn(if counter == Counter::Market { "Fish market" } else { "Fish" }, rusos);
            self.says = Some((format!("Sold {} for {}.", many(tackle.catch.len()), written(rusos)), 4.0));
            tackle.catch.clear();
        } else if counter == Counter::Store {
            self.say("You have no fish to sell.", 3.0);
            return false;
        } else if tackle.rod {
            self.say("You already have a rod, and no fish to sell.", 3.5);
            return false;
        } else if purse.pay("Fishing rod", ROD) {
            tackle.rod = true;
            self.say("The rod is yours. Fish at the sea, at a river or at a lake.", 6.0);
        } else {
            self.say(format!("A fishing rod costs {}. You have {}.", written(ROD), written(purse.rusos())), 4.0);
            return false;
        }
        self.trades = Some(0.0);
        play.pocket.sound("bill_1", -4.0);
        true
    }

    /// One step of the physics.
    fn go_on(&mut self, play: &mut Play, pressed: bool, go: Vec2) {
        self.since += STEP;
        self.says = self.says.take().map(|(words, left)| (words, left - STEP)).filter(|it| it.1 > 0.0);
        self.trades = self.trades.map(|it| it + STEP).filter(|it| *it < 1.2);
        if !play.has_free_hands() {
            if self.doing != Doing::Nothing {
                play.lets_go_of_fish();
            }
            (self.doing, self.share, self.out, self.near) = (Doing::Nothing, 0.0, false, None);
            return;
        }
        self.look(play);
        if pressed {
            self.press(play);
        }
        self.leaves = if go.length() > 0.3 && self.is_busy() { self.leaves + STEP } else { 0.0 };
        let leaves = self.leaves > LEAVES[usize::from(matches!(self.doing, Doing::Reels(Some(_))))];
        let drifts = matches!(self.doing, Doing::Waits | Doing::Bites) && self.float[1].distance(play.person.feet) > DRIFTS;
        if leaves || drifts || self.is_busy() && play.pocket.phone.is_out() {
            self.puts_away();
        }
        // He only throws towards the water.
        if self.doing == Doing::Casts && self.since < SWINGS && turn_between(play.person.facing, self.faces).abs() > 0.4 {
            self.since = 0.0;
        }
        self.move_on(play);
        self.hold(play);
    }

    /// Notices counters and, as long as he has to be told, water.
    fn look(&mut self, play: &Play) {
        self.looks -= STEP;
        if self.looks > 0.0 {
            return;
        }
        self.looks = 0.3;
        self.near = play.counter();
        let tackle = &play.pocket.tackle;
        self.at_water = tackle.rod && tackle.casts < TOLD && self.doing == Doing::Nothing && play.person.pace < 0.3 && play.fishing_spot().is_some();
    }

    /// What comes after what, and where the float is.
    fn move_on(&mut self, play: &mut Play) {
        let (since, tip) = (self.since, self.tip(play));
        let surface = |play: &Play, at: Vec3| at.with_y(water::surface(&play.around.land, at, play.time - play.behind).unwrap_or(at.y));
        let float = match self.doing {
            Doing::Nothing => return,
            Doing::PutsAway => {
                if since > PUTS_AWAY {
                    self.turn_to(Doing::Nothing);
                    play.lets_go_of_fish();
                }
                None
            }
            Doing::TakesOut => {
                if since > TAKES {
                    self.turn_to(Doing::Casts);
                }
                None
            }
            Doing::Stands => {
                if since > RESTS {
                    self.puts_away();
                }
                None
            }
            Doing::Casts if since < RELEASES => {
                let far = self.float[1].distance(self.spot.place);
                self.from = (self.float[1], 0.55 + 0.05 * far);
                None
            }
            Doing::Casts => {
                if since - STEP < RELEASES {
                    if let Some(hearing) = &mut play.hearing {
                        hearing.casts();
                    }
                }
                let (from, seconds) = self.from;
                let (flown, high) = ((since - RELEASES) / seconds, 0.6 + 0.09 * from.distance(self.spot.place));
                let goal = surface(play, self.spot.place);
                if flown >= 1.0 {
                    play.pocket.tackle.casts += 1;
                    self.begin_to_wait();
                    play.drips(goal, 9, 1.5, (-3.0, 1.25));
                }
                let flown = flown.min(1.0);
                Some(from.lerp(goal, flown) + Vec3::Y * 4.0 * high * flown * (1.0 - flown))
            }
            Doing::Waits => {
                let place = surface(play, self.spot.place) - Vec3::Y * self.nibbled();
                if since > self.bite {
                    self.turn_to(Doing::Bites);
                    play.drips(place, 12, 1.7, (0.0, 0.95));
                }
                Some(place)
            }
            Doing::Bites => {
                if since > ANSWERS {
                    self.say("It got away.", 3.0);
                    self.begin_to_wait();
                }
                let aside = 0.35 * vec2((2.3 * since).sin(), (3.1 * since).cos() - 1.0);
                Some(surface(play, self.spot.place) + vec3(aside.x, -0.24 * ease(0.0, 0.12, since) - 0.03 * (17.0 * since).sin(), aside.y))
            }
            Doing::Reels(caught) => {
                let (from, seconds) = self.from;
                let share = (since / seconds).min(1.0);
                if share >= 1.0 {
                    match caught {
                        Some(it) => self.land(play, it),
                        None => self.turn_to(Doing::Stands),
                    }
                }
                let way = (self.lands - from).with_y(0.0).normalize_or(Vec3::Z);
                let on = if caught.is_some() { (share - 0.05 * (TAU * 2.0 * share).sin()).clamp(0.0, 1.0) } else { (share / 0.8).min(1.0) };
                let swims = if caught.is_some() { 0.75 * (2.7 * since).sin() * (1.0 - share) * (4.0 * share).min(1.0) } else { 0.0 };
                let place = surface(play, from.lerp(self.lands, on) + vec3(-way.z, 0.0, way.x) * swims);
                if caught.is_some() {
                    self.beats -= STEP;
                    if self.beats < 0.0 {
                        self.beats = self.luck.between(0.22, 0.6);
                        play.drips(place, 7 + (14.0 * share) as usize, 1.4 + 1.2 * share, (-4.0 + 4.0 * share, 0.85));
                    }
                    Some(place - Vec3::Y * 0.10 * (1.0 - share))
                } else {
                    // The float leaves the water in the end, and hangs from the rod again.
                    Some(place.lerp(tip - Vec3::Y * HANGS, ease(0.8, 1.0, share)))
                }
            }
            Doing::Lifts(caught) | Doing::Shows(caught) => {
                let hand = play.left_fist();
                let lifts = matches!(self.doing, Doing::Lifts(_));
                let up = if lifts { ease(0.0, LIFTS, since) } else { 1.0 };
                self.lands = self.from.0.lerp(hand, up) + Vec3::Y * 0.3 * (PI * up).sin();
                if lifts && self.luck.chance(0.6) {
                    let along = self.luck.between(0.0, 0.4);
                    play.drops(self.lands - Vec3::Y * along);
                }
                if lifts && since > LIFTS {
                    self.turn_to(Doing::Shows(caught));
                    self.faces = heading_of(play.follow.view().eye - play.person.feet) + 0.35;
                    play.smile(0.6);
                } else if !lifts && since > SHOWS {
                    self.turn_to(Doing::Stands);
                    self.faces = self.spot.heading;
                    play.smile(0.0);
                }
                Some(self.lands + (tip - self.lands).normalize_or(Vec3::Y) * 0.42)
            }
        };
        self.float = match float {
            Some(it) => [self.float[1], it],
            None => dangle(self.float, tip, HANGS),
        };
        if self.is_busy() {
            let looks = if matches!(self.doing, Doing::Shows(_)) { self.lands - Vec3::Y * 0.2 } else { self.float[1] };
            play.watch_with_eyes(Some(looks));
        }
    }

    fn begin_to_wait(&mut self) {
        self.bite = self.luck.between(BITES[0], BITES[1]);
        let late = self.luck.between(1.2, 2.6);
        self.nibbles = [self.bite - late, self.bite - late - self.luck.between(1.0, 3.5)];
        self.turn_to(Doing::Waits);
    }

    /// It comes out of the water, and is his.
    fn land(&mut self, play: &mut Play, caught: Caught) {
        self.from.0 = self.lands;
        play.pocket.tackle.catch.push(caught);
        play.drips(self.lands, 26, 2.4, (3.0, 0.8));
        self.say(format!("{}, {} kg. Worth {}.", caught.fish().name, caught.kilos, written(caught.worth())), 5.5);
        self.turn_to(Doing::Lifts(caught));
    }

    /// How far something that only tries the hook pulls the float down right now.
    fn nibbled(&self) -> f32 {
        let (seconds, far) = NIBBLES;
        self.nibbles.iter().map(|it| (self.since - it) / seconds).filter(|it| (0.0..1.0).contains(it)).map(|it| far * (PI * it).sin()).sum()
    }

    /// Where his hands are now, and how far the rod is drawn out and bent.
    fn hold(&mut self, play: &mut Play) {
        let since = self.since;
        let (goal, half) = match self.doing {
            Doing::Nothing | Doing::PutsAway => (AT_HIP, 0.09),
            Doing::TakesOut if since < 0.34 => (AT_HIP, 0.06),
            Doing::Casts if since < SWINGS => (BACK, 0.09),
            Doing::Casts if since < RELEASES + 0.35 => (AHEAD, 0.045),
            Doing::Reels(Some(_)) if since < 0.35 => (STRIKES, 0.05),
            Doing::Reels(caught) => {
                let mut held = REELS;
                // With something on the line he pumps: up with the rod, and down again as he winds.
                held[3] += if caught.is_some() { 0.16 * (3.4 * since).sin() } else { -0.15 };
                (held, 0.11)
            }
            Doing::Lifts(_) => (RAISES, 0.09),
            Doing::Shows(_) if since < SHOWS => (PRESENTS, 0.12),
            _ => (READY, 0.13),
        };
        let up = self.held[3].now;
        for (held, goal) in self.held.iter_mut().zip(goal) {
            if self.share <= 0.0 {
                *held = Follow::at(goal);
            }
            held.go(goal, half);
        }
        (self.share, self.out, self.long) = match self.doing {
            Doing::Nothing => (0.0, false, PUSHED),
            Doing::TakesOut => (ease(0.0, 0.30, since), since > 0.28, PUSHED + (DRAWN - PUSHED) * ease(0.36, 0.95, since)),
            Doing::PutsAway => (1.0 - ease(0.22, PUTS_AWAY, since), since < 0.36, DRAWN + (PUSHED - DRAWN) * ease(0.0, 0.26, since)),
            _ => (1.0, true, DRAWN),
        };
        let pull = match self.doing {
            Doing::Waits => 0.02 + 1.6 * self.nibbled(),
            Doing::Bites => 0.24 + 0.05 * (21.0 * since).sin(),
            Doing::Reels(Some(it)) => (0.42 + 0.10 * it.kilos).min(0.85) * (1.0 + 0.16 * (5.3 * since).sin()),
            Doing::Reels(None) => 0.10,
            Doing::Lifts(it) => (0.12 + 0.10 * it.kilos).min(0.6),
            _ => 0.0,
        };
        self.pull.go(pull, 0.06);
        // The end of it comes a little later than his hand.
        let whip = if self.share < 1.0 { 0.0 } else { (-0.034 * (self.held[3].now - up) / STEP).clamp(-0.45, 0.45) };
        self.whip.go(whip, 0.03);
        self.turned += match self.doing {
            Doing::Reels(_) => STEP * (10.0 + 3.0 * (5.0 * since).sin()),
            _ => 0.0,
        };
        let trades = self.trades;
        let angling = (self.share > 0.0).then(|| self.angling());
        let Some(body) = &mut play.body else { return };
        body.angles = angling;
        if let Some(since) = trades {
            body.gives = Some((vec3(0.10, 1.10, 0.52), ease(0.0, 0.35, since) * (1.0 - ease(0.65, 1.1, since))));
        }
    }

    fn angling(&self) -> Angling {
        let [x, y, z, up, left, at, cranks, raises, twist, bows] = self.held.map(|it| it.now);
        let prize = match self.doing {
            Doing::Lifts(it) | Doing::Shows(it) => {
                let high = vec3(0.28, 1.22 + 0.34 * it.long().min(0.7), 0.37);
                // Down behind his hip in the end: there his bag is.
                let stows = if matches!(self.doing, Doing::Shows(_)) { ease(SHOWS - STOWS, SHOWS, self.since) } else { 0.0 };
                high.lerp(vec3(0.33, 0.86, -0.14), stows)
            }
            _ => vec3(0.33, 0.95, 0.05),
        };
        Angling {
            arms: [at.clamp(0.0, 1.0) * self.share, self.share],
            fist: vec3(x, y, z),
            way: vec3(left.sin() * up.cos(), up.sin(), left.cos() * up.cos()),
            cranks: cranks.clamp(0.0, 1.0),
            turned: self.turned,
            raises: raises.clamp(0.0, 1.0),
            prize,
            twist: twist * self.share,
            bows: bows * self.share,
        }
    }
}

/// So many fish, in words.
fn many(count: usize) -> String {
    // One says "3 fish".
    if count == 1 { "your fish".into() } else { format!("{count} fish") }
}

impl Play {
    /// One step of the physics of all that. `pressed` says that the key for it has just gone down, and
    /// `go` where he wants to go.
    pub(crate) fn tend_fishing(&mut self, pressed: bool, go: Vec2) {
        let mut fishing = std::mem::take(&mut self.fishing);
        fishing.go_on(self, pressed, go);
        self.fishing = fishing;
    }

    /// What there is to trade with the seller he has turned to, and whether he can right now: his fish,
    /// or else a rod, which is on the list at the market even if he has one already.
    pub(crate) fn wares(&self) -> Option<(Does, bool)> {
        let (counter, close) = self.seller()?;
        if counter == Counter::Tickets {
            return self.wants_ticket().map(|open| (Does::Books(PRICE), close && open));
        }
        let tackle = &self.pocket.tackle;
        if !tackle.catch.is_empty() {
            return Some((Does::Sells(counter.pays(&tackle.catch)), close));
        }
        (counter == Counter::Market).then_some((Does::Buys(ROD), close && !tackle.rod && self.pocket.purse.rusos() >= ROD))
    }

    /// The counter of the seller he has turned to, and whether they are close enough to trade.
    fn seller(&self) -> Option<(Counter, bool)> {
        let counter = self.streets.as_ref()?.counter_of(self.talk.whom()?)?;
        Some((counter, self.talk.toward()?.distance(self.person.feet + Vec3::Y * 1.6) < OVER))
    }

    /// He takes the seller he has turned to up on that.
    pub(crate) fn trade_with_seller(&mut self) {
        let Some((counter, close)) = self.seller() else { return };
        if !close {
            return self.fishing.say("Go up to the counter first.", 3.0);
        }
        let trades = if counter == Counter::Tickets { self.buys_ticket() } else { self.trade(counter) };
        if trades
            && let (Some(streets), Some(number)) = (&mut self.streets, self.talk.whom())
        {
            streets.hand_over(number);
        }
    }

    fn trade(&mut self, counter: Counter) -> bool {
        let mut fishing = std::mem::take(&mut self.fishing);
        let trades = fishing.trade(self, counter);
        self.fishing = fishing;
        trades
    }

    /// He is on his own two feet and has his hands free.
    pub(crate) fn has_free_hands(&self) -> bool {
        let rides = self.driving.is_some() || self.boarding.is_some() || self.is_aboard();
        let busy = rides || self.is_climbing() || self.is_down() || self.carrying || self.finder.is_some();
        let fights = self.streets.as_ref().is_some_and(|it| it.encounter().pose().guard > 0.0);
        !busy && !fights && !self.person.swims && !self.has_a_board() && !self.is_filmed()
    }

    fn lets_go_of_fish(&mut self) {
        self.watch_with_eyes(None);
        self.smile(0.0);
        if let Some(body) = &mut self.body {
            body.angles = None;
        }
    }

    fn smile(&mut self, share: f32) {
        self.expression.mien.smile = share;
    }

    /// The best water that he can cast to from where he stands, closest to where the player looks.
    fn fishing_spot(&self) -> Option<Spot> {
        let (feet, land) = (self.person.feet, &self.around.land);
        let from = feet + Vec3::Y * 1.9;
        let ways = ASIDE.iter().map(|it| (self.follow.aim.x + it).rem_euclid(TAU));
        ways.flat_map(|heading| CASTS.iter().map(move |far| (heading, way_of(heading) * *far))).find_map(|(heading, way)| {
            let at = (feet + way).xz();
            let level = land.water(at)?;
            let place = vec3(at.x, level, at.y);
            let wet = || way.length() < USUAL + 0.1 || land.water((feet + 0.4 * way).xz()).is_some();
            let fits = level - land.ground(at) > DEEP && (LEVELS[0]..LEVELS[1]).contains(&(level - feet.y)) && wet();
            let free = || self.wall_ahead(from, place - from, from.distance(place) - 0.8).is_none() && !self.is_boat_at(place);
            (fits && free()).then_some(Spot { place, sea: land.sea == Some(level), heading })
        })
    }

    /// There is water around him, however deep it is and however far below him.
    fn is_at_water(&self) -> bool {
        let ways = ASIDE.iter().map(|it| way_of(self.follow.aim.x + it));
        ways.flat_map(|way| CASTS.map(|far| self.person.feet + way * far)).any(|at| self.around.land.water(at.xz()).is_some())
    }

    /// A boat is there, the one that he stands on or another.
    fn is_boat_at(&self, place: Vec3) -> bool {
        let close = |it: &&Car| it.kind.class == Class::Boat && it.now.0.distance(place) < 1.5 + it.kind.body.length();
        self.cars.iter().filter(close).any(|it| crate::deck::top(it, place).is_some())
    }

    /// The water closest to his feet on the way to a spot.
    fn shallows(&self, spot: Spot) -> Vec3 {
        let (feet, land, way) = (self.person.feet, &self.around.land, way_of(spot.heading));
        let far = feet.xz().distance(spot.place.xz());
        let places = (0..).map(|it| 1.7 + 0.4 * it as f32).take_while(|it| *it < far).map(|it| (feet + way * it).xz());
        let mut wet = places.filter_map(|at| Some(vec3(at.x, land.water(at).filter(|it| it - land.ground(at) > 0.15)?, at.y)));
        wet.find(|it| (it.y - spot.place.y).abs() < 0.5 && !self.is_boat_at(*it)).unwrap_or(spot.place)
    }

    /// At which counter he stands, if any.
    fn counter(&self) -> Option<Counter> {
        let (feet, settled) = (self.person.feet, &self.around.land.settled);
        settled.lots.iter().zip(&settled.facts).find_map(|(lot, facts)| {
            if facts.market.is_some_and(|it| it.distance(feet) < CLOSE[0]) {
                return Some(Counter::Market);
            }
            let counter = Counter::behind_register(lot.kind)?;
            (facts.register?.distance(feet + Vec3::Y * 1.05) < CLOSE[1]).then_some(counter)
        })
    }

    /// Rice grows where he stands or right ahead of him.
    fn is_at_rice(&self) -> bool {
        let (feet, ahead) = (self.person.feet, way_of(self.follow.aim.x));
        let grows = |far: f32| self.hearing.as_ref().is_some_and(|it| it.grows_rice(&self.around.land, (feet + ahead * far).xz()));
        [0.0, 2.0, 4.0, 7.0].into_iter().any(grows)
    }

    /// Where his left hand is after the last step.
    fn left_fist(&self) -> Vec3 {
        let (feet, facing) = (self.person.feet, self.person.facing);
        let fist = self.body.as_ref().and_then(|it| Some(it.frame(feet, facing) * it.fist(None, 0)?));
        fist.map_or(feet + way_of(facing) * 0.35 + Vec3::Y * 1.35, |it| it.w_axis.truncate())
    }

    /// He turns the handle of his reel.
    pub(crate) fn winds_in(&self) -> bool {
        matches!(self.fishing.doing, Doing::Reels(_))
    }

    /// Something beats the water there: so many drops, as fast as that, and how loud and how high it sounds.
    fn drips(&mut self, place: Vec3, drops: usize, speed: f32, (level, pitch): (f32, f32)) {
        for _ in 0..drops {
            let (turn, up) = (self.splasher.between(0.0, TAU), speed * self.splasher.between(0.5, 1.0));
            let (out, size) = (Vec2::from_angle(turn) * 0.35 * up, self.splasher.between(0.02, 0.05));
            self.splasher.toss(place + vec3(0.1 * out.x, 0.0, 0.1 * out.y), vec3(out.x, up, out.y), size, place.y);
        }
        if let Some(hearing) = &mut self.hearing {
            hearing.drips(place, level, pitch);
        }
    }

    /// Water runs off a fish that comes out of it.
    fn drops(&mut self, place: Vec3) {
        let level = self.around.land.water(place.xz()).unwrap_or(self.person.feet.y);
        let out = vec3(self.splasher.between(-0.2, 0.2), -0.3, self.splasher.between(-0.2, 0.2));
        self.splasher.toss(place, out, 0.018, level.min(place.y));
    }

    /// A hint about fishing, if there is something to say, and how much of it is seen. The keys in it
    /// stand in brackets.
    pub fn fishing_line(&self) -> Option<(String, f32)> {
        if self.story.as_ref().is_some_and(|it| it.leads()) {
            return None;
        }
        let (it, tackle) = (&self.fishing, &self.pocket.tackle);
        if let Some((words, left)) = &it.says {
            return Some((words.clone(), (left / 0.4).min(1.0)));
        }
        let new = tackle.casts <= TOLD;
        let words = match (it.doing, it.near) {
            (Doing::Bites, _) => "Something bites! Press [E|RT] to pull it in.".into(),
            (Doing::Waits, _) if new => "Wait until the float goes under.".into(),
            (Doing::Stands, _) if new => "Press [E|RT] to cast again. Walk away to put the rod back.".into(),
            (Doing::Nothing, Some(counter)) if !tackle.catch.is_empty() => {
                let better = if counter == Counter::Store { " The fish market pays more." } else { "" };
                format!("Press [E] to sell {} for {}.{better}", many(tackle.catch.len()), written(counter.pays(&tackle.catch)))
            }
            // Once he has turned to the seller it is on the list of what he can do.
            (Doing::Nothing, Some(Counter::Market)) if !tackle.rod && self.talk.whom().is_none() => {
                "Hold [Right mouse] on the seller to buy a fishing rod.".into()
            }
            (Doing::Nothing, None) if it.at_water => "Press [E] to fish.".into(),
            _ => return None,
        };
        Some((words, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use studio_core::{Building, HeightField, Network, Scene, Swell};
    use studio_town::Settled;

    use super::*;
    use crate::deck::tests::{at_sea, waves};
    use crate::purse::Purse;
    use crate::{Controls, Land, Start};

    fn play_on(scene: &Scene, sea: Option<f32>, heights: HeightField, feet: Vec3) -> Play {
        let (heights, roads) = (Arc::new(heights), Arc::new(Network::default()));
        let settled = Arc::new(Settled::new(scene, &roads, &heights, &[]));
        let land = Land { heights, roads, settled, sea, pools: Vec::new(), swell: Swell::default() };
        Play::new(land, Start::Standing { feet, facing: 0.0 })
    }

    /// Somebody who looks to the north from a bank one metre above the bed of the sea, if there is one.
    fn on_a_bank(sea: Option<f32>) -> Play {
        let row = |index: usize| (index / 257) as f32 * 2.0 - 256.0;
        let heights = (0..257 * 257).map(|it| (0.9 * row(it)).clamp(-2.0, 1.0)).collect();
        let mut play = play_on(&Scene::new(512.0), sea, HeightField::new(512.0, 257, heights), vec3(0.0, 1.0, 3.0));
        go_on(&mut play, 1.0, Controls::default());
        play
    }

    fn go_on(play: &mut Play, seconds: f32, controls: Controls) {
        for _ in 0..(seconds / STEP) as usize {
            play.time += STEP;
            play.update(STEP, &controls);
            std::thread::sleep(std::time::Duration::from_micros(100));
        }
    }

    fn press(play: &mut Play) {
        go_on(play, 1.5 * STEP, Controls { fish: true, ..Controls::default() });
        go_on(play, 2.5 * STEP, Controls::default());
    }

    fn says(play: &Play, words: &str) -> bool {
        play.fishing_line().is_some_and(|it| it.0.contains(words))
    }

    /// Lets time go by until he does that, and says whether he ever did.
    fn until(play: &mut Play, seconds: f32, doing: impl Fn(Doing) -> bool) -> bool {
        (0..(10.0 * seconds) as usize).any(|_| {
            go_on(play, 0.1, Controls::default());
            doing(play.fishing.doing)
        })
    }

    #[test]
    fn every_water_has_fish_of_its_own_and_they_are_worth_catching() {
        let mut luck = Luck::new(5);
        for sea in [true, false] {
            let all: Vec<Caught> = (0..4000).map(|_| Caught::by_chance(sea, &mut luck)).collect();
            for (kind, fish) in FISH.iter().enumerate() {
                let those: Vec<f32> = all.iter().filter(|it| it.kind == kind).map(|it| it.kilos).collect();
                let share = those.len() as f32 / all.len() as f32;
                assert!((share - if fish.sea == sea { fish.share } else { 0.0 }).abs() < 0.04, "{} is {share} of all", fish.name);
                assert!(those.iter().all(|it| (fish.weighs[0] - 0.05..=fish.weighs[1] + 0.05).contains(it)));
            }
            assert!(all.iter().all(|it| it.worth() >= COIN && it.worth() % COIN == 0));
            let usual = all.iter().map(Caught::worth).sum::<i64>() / all.len() as i64;
            assert!((4 * COIN..9 * COIN).contains(&usual), "a fish brings {usual}");
        }
    }

    #[test]
    fn whoever_answers_a_bite_has_a_fish() {
        let mut play = on_a_bank(Some(0.0));
        press(&mut play);
        assert!(says(&play, "You need a fishing rod") && !play.fishing.is_busy());
        play.pocket.tackle.rod = true;
        press(&mut play);
        assert!(until(&mut play, 4.0, |it| it == Doing::Waits));
        let float = play.fishing.float[1];
        assert!(float.z < -4.0 && float.y.abs() < 0.4 && play.fishing.spot.sea, "it swims at {float}");
        // Who doesn't answer it gets nothing, and the float waits for the next one.
        assert!(until(&mut play, 15.0, |it| it == Doing::Bites));
        go_on(&mut play, ANSWERS + 0.2, Controls::default());
        assert!(says(&play, "It got away") && play.fishing.doing == Doing::Waits && play.pocket.tackle.catch.is_empty());
        assert!(until(&mut play, 15.0, |it| it == Doing::Bites));
        press(&mut play);
        assert!(until(&mut play, 8.0, |it| matches!(it, Doing::Shows(_))));
        let [caught] = *play.pocket.tackle.catch.as_slice() else { panic!("one fish") };
        assert!(caught.fish().sea && says(&play, caught.fish().name));
        // It is still there tomorrow, and who walks away has put the rod back.
        let kept = play.pocket.kept();
        go_on(&mut play, 1.2, Controls { go: vec2(0.0, -1.0), ..Controls::default() });
        assert!(play.fishing.doing == Doing::Nothing && play.person.pace > 0.5);
        let mut other = on_a_bank(None);
        other.pocket.restore(kept);
        assert_eq!(other.pocket.tackle, play.pocket.tackle);
    }

    /// Out at sea, on the deck of any boat, and nothing of it is in the way.
    #[test]
    fn he_fishes_from_a_boat() {
        for make in crate::car::tests::all(&[Class::Boat]) {
            let name = make.kind.name;
            let Some(mut play) = at_sea(make, waves()) else { return };
            (0..240).for_each(|step| play.update(STEP, &Controls { enter: step == 0, ..Controls::default() }));
            play.pocket.tackle.rod = true;
            press(&mut play);
            assert!(until(&mut play, 4.0, |it| it == Doing::Waits), "{name}: {:?}", play.fishing_line());
            assert!(!play.is_boat_at(play.fishing.float[1]) && until(&mut play, 15.0, |it| it == Doing::Bites), "{name}");
            assert!(turn_between(play.person.facing, play.fishing.spot.heading).abs() < 0.1, "{name}: he looks elsewhere");
            press(&mut play);
            assert!(!play.is_boat_at(play.fishing.lands), "{name}: it comes out of the boat");
            assert!(until(&mut play, 8.0, |it| matches!(it, Doing::Shows(_))) && play.stands_on().is_some(), "{name}");
        }
    }

    #[test]
    fn nobody_fishes_on_dry_land_or_in_rice() {
        let mut play = on_a_bank(None);
        play.pocket.tackle.rod = true;
        press(&mut play);
        assert!(says(&play, "Fishing needs the sea") && !play.fishing.is_busy());
        play.set_rice(Some(Arc::new((8, vec![true; 64]))));
        press(&mut play);
        assert!(says(&play, "rice field") && !play.fishing.is_busy());
    }

    #[test]
    fn the_market_and_the_stores_buy_fish_and_only_the_market_sells_rods() {
        for kind in [BuildingKind::Harbour, BuildingKind::MiniMart, BuildingKind::GasStation] {
            let mut scene = Scene::new(1024.0);
            scene.buildings.push(Building::new(kind, vec2(64.0, 64.0), 0.0, 1));
            let mut play = play_on(&scene, None, HeightField::level(1024.0, 513), Vec3::ZERO);
            let facts = play.around.land.settled.facts[0].clone();
            let market = kind == BuildingKind::Harbour;
            assert_eq!(facts.market.is_some(), market);
            let at = facts.market.unwrap_or_else(|| facts.register.expect("a store has one") - vec3(0.6, 1.05, 0.6));
            play.person.put(at, 0.0);
            play.pocket.purse = Purse::with(200_000);
            let trade = |play: &mut Play| {
                (play.fishing.looks, play.fishing.near) = (0.0, None);
                while play.fishing.near.is_none() {
                    play.person.put(at, 0.0);
                    go_on(play, 2.0 * STEP + 1e-3, Controls::default());
                }
                press(play);
                play.pocket.purse.rusos()
            };
            // The key alone buys no rod: that is for whoever has turned to the seller.
            assert_eq!(trade(&mut play), 200_000, "{kind:?}");
            assert!(says(&play, if market { "seller" } else { "no fish to sell" }) && !play.pocket.tackle.rod);
            if market {
                assert!(play.trade(Counter::Market) && play.pocket.tackle.rod);
                assert!(!play.trade(Counter::Market) && says(&play, "already have a rod"));
                assert_eq!(play.pocket.purse.rusos(), 200_000 - ROD);
            }
            let caught = [Caught { kind: 1, kilos: 2.0 }, Caught { kind: 0, kilos: 0.5 }];
            assert_eq!(caught.map(|it| it.worth()), [18_000, 3_000]);
            play.pocket.tackle.catch = caught.into();
            let before = play.pocket.purse.rusos();
            assert_eq!(trade(&mut play) - before, if market { 21_000 } else { 17_000 }, "{kind:?}");
            assert!(play.pocket.tackle.catch.is_empty() && says(&play, "Sold 2 fish"));
        }
    }
}
