//! The police. Somebody calls them, or they see it themselves, and they come to where it was. They look
//! for him around there, and once one of them sees him all of them are after him. How badly they want him
//! goes from 1 to 5: with that more of them come, they drive faster, they look for him further around the
//! place where he was seen last, and for longer. Whoever keeps out of their sight for that long is free.

mod air;
mod cover;
pub(crate) mod shots;
mod trail;
mod units;

use glam::{Vec2, Vec3, Vec3Swizzles};
use studio_assets::cars::Class;

use crate::crowd::{Description, Luck, Report, clear_between};
use crate::math::heading_of;
use crate::Play;

use cover::Bushes;
use units::Unit;
pub(crate) use units::EVERY;

pub use cover::{BUSHES_REACH, Bush};

/// How they go about it, from the first level to the last one.
struct Means {
    /// So bad is all that he has done together, at least.
    weighs: f32,
    /// So far around the place where he was seen last they look for him, in metres, and for so many
    /// seconds.
    reach: f32,
    lasts: f32,
    /// For so many seconds he can be in plain view far away from them before one of them notices him.
    notices: f32,
    /// How many of them come on two wheels and on four, and how fast they drive after him, in metres a
    /// second.
    comes: [usize; 2],
    speed: f32,
    /// How fast they run after him.
    pace: f32,
    /// They drive into his car.
    rams: bool,
}

const MEANS: [Means; 5] = [
    Means { weighs: 1.0, reach: 60.0, lasts: 9.0, notices: 1.8, comes: [1, 0], speed: 14.0, pace: 3.3, rams: false },
    Means { weighs: 3.0, reach: 100.0, lasts: 15.0, notices: 1.5, comes: [1, 1], speed: 19.0, pace: 3.7, rams: false },
    Means { weighs: 6.0, reach: 160.0, lasts: 23.0, notices: 1.2, comes: [1, 2], speed: 25.0, pace: 4.0, rams: true },
    Means { weighs: 10.0, reach: 240.0, lasts: 33.0, notices: 1.0, comes: [1, 3], speed: 31.0, pace: 4.2, rams: true },
    Means { weighs: 15.0, reach: 340.0, lasts: 45.0, notices: 0.8, comes: [0, 5], speed: 38.0, pace: 4.3, rams: true },
];
/// How bad it is to drive into a car of theirs.
const RAMMED: f32 = 1.5;
/// Whatever he does to the same person counts once in so many seconds.
const ONCE: f32 = 9.0;
/// They look out for him every so many seconds, and he counts as seen for so many after that.
const LOOKS: f32 = 0.15;
const SEEN: f32 = 0.7;
/// From so far away they see him out of a car, and an officer on foot, in metres. If he drives they see
/// him from so much further away for every level after the first one. If he looks different by then, they
/// only know him from so close.
const SEES: [f32; 2] = [48.0, 34.0];
/// So close they notice him at once, and from so far away only after a while. A helicopter always counts as
/// that far away. Out of their sight they forget what they have noticed within so many seconds.
const NOTICES: [f32; 2] = [5.0, 40.0];
const ABOVE: f32 = 25.0;
const FORGETS: f32 = 1.0;
const FURTHER: f32 = 8.0;
const KNOWS: f32 = 8.0;
/// While he is still where they look for him their time runs so much slower, and so much faster once he
/// looks different.
const WITHIN: f32 = 0.3;
const CHANGED: f32 = 2.0;
/// Seconds that they take at most until the first of them is there. Before that their time does not run.
const COMES: f32 = 24.0;
/// Whoever has not been seen for so many seconds by then can hide.
const SLIPS: f32 = 0.3;
/// Seconds between two of them that set off.
const APART: f32 = 1.6;
/// Whoever stands still for so many seconds gives himself up, and the same for whoever sits in a car.
const GIVES_UP: [f32; 2] = [2.2, 3.4];
/// An officer who is so close to him arrests him within so many seconds, as long as he is no faster than
/// that on foot, or with what he drives: whoever only walks does not get away.
const HOLDS: f32 = 1.55;
const ARRESTS: f32 = 2.3;
const SLOWEST: [f32; 2] = [2.4, 1.3];

/// What is known of him right now.
#[derive(Clone, Copy)]
struct Known {
    /// One of them sees him, or he hides where nobody finds him.
    seen: bool,
    hides: bool,
    place: Vec3,
    velocity: Vec2,
    /// He sits in something that he drives, and that has walls around him.
    drives: bool,
    walled: bool,
    /// He is in the air with a helicopter.
    flies: bool,
    /// He lies on the ground, and the seconds for which he has stood still.
    lies: bool,
    still: f32,
    /// Where they look for him, which way and how fast he went when they saw him there, and how far around
    /// that they do.
    middle: Vec2,
    fled: Vec2,
    reach: f32,
    level: usize,
    /// Nobody looks for him any more, and all of them leave.
    over: bool,
}

impl Known {
    fn means(&self) -> &'static Means {
        &MEANS[self.level.clamp(1, 5) - 1]
    }

    fn is_slow(&self) -> bool {
        self.velocity.length() < 2.5
    }

    /// Whether an officer beside him can hold him.
    fn can_be_held(&self) -> bool {
        self.velocity.length() < SLOWEST[usize::from(self.drives)]
    }

    /// Whether he stands there and waits for them, or lies there, so that nobody has to shoot.
    fn gives_up(&self) -> bool {
        self.lies || self.still > GIVES_UP[usize::from(self.drives)]
    }
}

pub(crate) struct Police {
    /// How badly they want him, from 1 to 5, or 0, and all that he has done since they do.
    level: usize,
    weighs: f32,
    /// How he looked when they heard of him last or saw him, and where that was.
    who: Description,
    middle: Vec2,
    fled: Vec2,
    /// How close they are to noticing him, from 0 to 1. For so many seconds he still counts as seen, and
    /// nobody has seen him since. Whether one of them has seen him at all.
    noticed: f32,
    sees: f32,
    unseen: f32,
    met: bool,
    /// He is where nobody finds him, and the bushes around him.
    hides: bool,
    wild: Bushes,
    planted: Bushes,
    /// Seconds until the first of them is there at the latest.
    awaited: f32,
    /// Seconds until they look out for him again, and until the next one of them sets off.
    looks: f32,
    rest: f32,
    units: Vec<Unit>,
    /// Cars of theirs that nobody drives any more.
    left: Vec<u32>,
    /// What he has done to somebody lately: to whom, how bad it was, and for how many seconds more
    /// it does not count again.
    lately: Vec<(u32, f32, f32)>,
    /// Cars of theirs that he has just driven into.
    rammed: Vec<u32>,
    /// How far they have got with arresting him, from 0 to 1, and for how many seconds he has stood still.
    held: f32,
    still: f32,
    /// Bullets that are on their way.
    shots: Vec<shots::Shot>,
    /// The helicopter, and for how many seconds it has been called.
    flight: Option<air::Flight>,
    takes_off: f32,
    /// The helicopter of somebody else that he sits in, and seconds until they are told of that.
    stolen: Option<(u32, f32)>,
    luck: Luck,
}

impl Default for Police {
    fn default() -> Self {
        Self {
            level: 0,
            weighs: 0.0,
            who: Description::default(),
            middle: Vec2::ZERO,
            fled: Vec2::ZERO,
            noticed: 0.0,
            sees: 0.0,
            unseen: 0.0,
            met: false,
            hides: false,
            wild: Bushes::default(),
            planted: Bushes::default(),
            awaited: 0.0,
            looks: 0.0,
            rest: 0.0,
            units: Vec::new(),
            left: Vec::new(),
            lately: Vec::new(),
            rammed: Vec::new(),
            held: 0.0,
            still: 0.0,
            shots: Vec::new(),
            flight: None,
            takes_off: 0.0,
            stolen: None,
            luck: Luck::new(0x90_11ce),
        }
    }
}

/// How badly the police want him, for whoever shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wanted {
    /// From 1 to 5.
    pub level: usize,
    /// One of them sees him right now, and one has seen him before.
    pub seen: bool,
    pub met: bool,
    /// He hides where nobody finds him.
    pub hides: bool,
    /// How much of the time is left for which they go on looking for him, from 1 to 0.
    pub left: f32,
    /// Where they look for him, and how far around that, in metres.
    pub middle: Vec2,
    pub reach: f32,
    /// How far they have got with arresting him, from 0 to 1.
    pub held: f32,
}

/// What the police are out with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    Car,
    Scooter,
    OnFoot,
    Helicopter,
}

/// One of the police, for the map: where, and which way they face.
#[derive(Clone, Copy, Debug)]
pub struct Patrol {
    pub out: Out,
    pub place: Vec2,
    pub heading: f32,
}

impl Police {
    fn means(&self) -> &'static Means {
        &MEANS[self.level.clamp(1, 5) - 1]
    }

    pub fn is_after_him(&self) -> bool {
        self.level > 0
    }

    /// Where all of them are who are on foot.
    pub fn officers(&self) -> impl Iterator<Item = Vec3> {
        self.units.iter().filter(|it| it.is_on_foot()).map(|it| it.place)
    }

    /// He has driven into the car with that number.
    pub fn feels(&mut self, key: u32) {
        if self.units.iter().any(|it| it.key() == Some(key)) && !self.rammed.contains(&key) {
            self.rammed.push(key);
        }
    }

    /// Whether the car with that number is one of theirs, and has its blue lights on.
    pub fn flashes(&self, key: u32) -> bool {
        self.level > 0 && self.units.iter().any(|it| it.key() == Some(key))
    }

    /// They hear of something that he has done.
    fn hears(&mut self, it: Report, feet: Vec2) {
        let old = self.lately.iter().position(|old| old.0 == it.whom && it.whom != 0).map(|at| self.lately.remove(at).1).unwrap_or(0.0);
        self.lately.push((it.whom, old.max(it.weighs), ONCE));
        let fresh = self.level == 0;
        self.weighs += (it.weighs - old).max(0.0);
        let level = MEANS.iter().rposition(|means| self.weighs >= means.weighs).map_or(0, |it| it + 1);
        if level == 0 {
            // Nobody comes for that alone, and it does not make less of what he does to them next.
            self.weighs = 0.0;
            self.lately.pop();
            return;
        }
        self.level = self.level.max(level);
        if it.seen {
            (self.sees, self.middle, self.who) = (SEEN, feet, it.who);
        } else if fresh || self.sees <= 0.0 {
            (self.middle, self.who) = (it.at, it.who);
        }
        self.unseen = 0.0;
        if fresh {
            (self.awaited, self.rest, self.fled) = (COMES, 0.0, Vec2::ZERO);
        }
    }

    /// Nobody looks for him any more, for whatever he has done.
    fn gives_up(&mut self) {
        (self.level, self.weighs, self.held, self.sees, self.unseen) = (0, 0.0, 0.0, 0.0, 0.0);
        (self.noticed, self.met, self.hides) = (0.0, false, false);
        self.units.iter_mut().for_each(Unit::is_dismissed);
        self.lately.clear();
    }

    /// One more level, whatever he has done.
    fn raise(&mut self, feet: Vec2, who: Description) {
        let next = (self.level + 1).min(5);
        let weighs = (MEANS[next - 1].weighs - self.weighs).max(0.0);
        self.hears(Report { weighs, whom: 0, at: feet, who, seen: false }, feet);
    }
}

impl Play {
    /// Lets the police go on with it, once a frame.
    pub(crate) fn move_police(&mut self, seconds: f32) {
        let mut police = std::mem::take(&mut self.police);
        police.go_on(self, seconds);
        self.police = police;
    }

    /// How badly the police want him, if they do.
    pub fn wanted(&self) -> Option<Wanted> {
        let it = &self.police;
        let means = it.means();
        let left = 1.0 - it.unseen / means.lasts;
        (it.level > 0).then_some(Wanted { level: it.level, seen: it.sees > 0.0, met: it.met, hides: it.hides, left, middle: it.middle, reach: means.reach, held: it.held })
    }

    /// Everybody who is out to look for him.
    pub fn patrols(&self) -> Vec<Patrol> {
        if !self.police.is_after_him() {
            return Vec::new();
        }
        self.police.units.iter().map(Unit::shown).chain(self.police.flown()).collect()
    }

    /// For finding faults: the bushes around him while they look for him, what each of them is up to, and all
    /// others who drive somewhere of their own.
    pub fn tell_of_police(&self) -> Vec<String> {
        let bushes = self.police.is_after_him().then(|| self.police.tell_of_bushes(self.player().feet));
        let own = self.driving.map(|it| &self.cars[it]).map(|car| format!("he sits in {} at {:.1}, faces {:.2}", car.kind.name, car.now.0, car.heading()));
        let units = self.police.units.iter().map(Unit::tell);
        bushes.into_iter().chain(own).chain(units).chain(self.traffic.iter().flat_map(|it| it.drivers.tell(&self.cars))).collect()
    }

    /// Whether they have got hold of him for long enough to arrest him.
    pub(crate) fn is_held_fast(&self) -> bool {
        self.police.level > 0 && self.police.held >= 1.0
    }

    /// Where the officer stands who has got hold of him.
    pub(crate) fn captor(&self) -> Option<Vec3> {
        let feet = self.player().feet;
        let near = self.police.officers().filter(|it| it.distance(feet) < 2.0 * HOLDS);
        near.min_by(|a, b| a.distance_squared(feet).total_cmp(&b.distance_squared(feet)))
    }

    /// The police want him one level more than they do, for trying it out.
    pub(crate) fn alert_police(&mut self) {
        let who = self.streets.as_ref().map(|it| it.described()).unwrap_or_default();
        let feet = self.player().feet.xz();
        self.police.raise(feet, who);
    }

    /// The police see him do something for which they want him at least so badly, from 1 to 5.
    pub(crate) fn wanted_for(&mut self, level: usize) {
        let who = self.streets.as_ref().map(|it| it.described()).unwrap_or_default();
        let feet = self.player().feet.xz();
        let weighs = (MEANS[level - 1].weighs - self.police.weighs).max(0.0);
        self.police.hears(Report { weighs, whom: 0, at: feet, who, seen: true }, feet);
    }

    /// They want nothing from him any more.
    pub(crate) fn lose_the_police(&mut self) {
        self.police.gives_up();
        if let Some(streets) = &mut self.streets {
            streets.forget_him();
        }
    }

    /// The sirens that one hears from there, the closest ones first: where they are, and how fast.
    pub(crate) fn sirens_around(&self, eye: Vec3) -> Vec<(Vec3, Vec3)> {
        if !self.police.is_after_him() {
            return Vec::new();
        }
        let mut found: Vec<_> = self.police.units.iter().filter_map(|it| it.wails(self)).collect();
        found.sort_by(|a, b| a.0.distance_squared(eye).total_cmp(&b.0.distance_squared(eye)));
        found
    }

    /// The make of a vehicle of the police, or of an ordinary one as long as they have none.
    fn patrol_make(&self, class: Class) -> Option<usize> {
        let fits = |own: bool| (1..self.makes.len()).find(|it| self.makes[*it].kind.class == class && self.makes[*it].kind.police == own);
        fits(true).or_else(|| fits(false))
    }

    /// Whether nothing firm stands between two places, a little above both.
    fn is_clear(&self, from: Vec3, to: Vec3) -> bool {
        clear_between(&self.around, from + Vec3::Y * 1.3, to + Vec3::Y * 1.1)
    }
}

impl Police {
    fn go_on(&mut self, play: &mut Play, seconds: f32) {
        let away = play.story.as_ref().is_some_and(|it| it.leads() || it.is_empty());
        let player = play.player();
        let feet = player.feet.xz();
        let Some(streets) = &mut play.streets else { return };
        let (reports, looks) = (streets.reports(), streets.described());
        if away {
            // A scene of the story has the streets for itself.
            if self.level > 0 || !self.units.is_empty() {
                self.gives_up();
                self.units.drain(..).for_each(|it| it.vanishes(play));
            }
            self.shots.clear();
            self.flight = None;
            return;
        }
        for it in reports {
            self.hears(it, feet);
        }
        if let Some(key) = self.misses_helicopter(play, seconds) {
            self.hears(Report { weighs: air::STOLEN, whom: u32::MAX - key, at: feet, who: looks, seen: false }, feet);
        }
        for key in std::mem::take(&mut self.rammed) {
            if self.level > 0 {
                self.hears(Report { weighs: RAMMED, whom: u32::MAX - key, at: feet, who: looks, seen: true }, feet);
            }
        }
        self.lately.iter_mut().for_each(|it| it.2 -= seconds);
        self.lately.retain(|it| it.2 > 0.0);
        if let Some(streets) = &mut play.streets {
            streets.is_wanted(self.level > 0);
        }
        if self.level > 0 {
            self.looks_out(play, (player.feet, player.velocity), looks, seconds);
        }
        // Whoever staggers for a moment because something has hit him still stands there.
        let flies = play.flies();
        let stands = player.velocity.length() < 0.4 && !flies;
        self.still = (self.still + if stands { seconds } else { -4.0 * seconds }).clamp(0.0, GIVES_UP[usize::from(!player.on_foot)] + 0.8);
        let known = Known {
            seen: self.level > 0 && self.sees > 0.0,
            hides: self.hides,
            place: player.feet,
            velocity: player.velocity,
            drives: !player.on_foot,
            walled: play.driving.is_some_and(|it| matches!(play.cars[it].kind.class, Class::Car | Class::Aircraft)),
            flies,
            lies: play.is_down(),
            still: self.still,
            middle: self.middle,
            fled: self.fled,
            reach: self.means().reach,
            level: self.level,
            over: self.level == 0,
        };
        self.sends_out(play, &known, seconds);
        self.tend_shots(seconds);
        let mut held = false;
        let mut units = std::mem::take(&mut self.units);
        let mut tries = trail::AT_ONCE;
        for unit in &mut units {
            unit.go_on(play, &known, &mut self.luck, &mut tries, seconds);
            held |= unit.holds(play, &known);
            if let Some(from) = unit.fires.take() {
                self.shoots(play, from, &known);
            }
            self.left.extend(unit.lost.take());
        }
        units.retain_mut(|it| {
            let gone = it.is_gone(play, &known);
            if gone && let Some(key) = it.key() {
                self.left.push(key);
            }
            !gone
        });
        self.units = units;
        self.tend_flight(play, &known, seconds);
        self.held = (self.held + if held { seconds / ARRESTS } else { -seconds / 0.8 }).clamp(0.0, 1.0);
        self.clears_away(play);
    }

    /// Looks whether one of them sees him, and counts down for how long they still look for him.
    fn looks_out(&mut self, play: &Play, (feet, velocity): (Vec3, Vec2), looks: Description, seconds: f32) {
        self.looks -= seconds;
        self.sees -= seconds;
        if self.looks <= 0.0 {
            self.looks = LOOKS;
            let walks = play.driving.is_none();
            if walks && !self.planted.are_known(feet.xz()) {
                self.planted = Bushes::planted(&play.land().settled, feet.xz());
            }
            let leaves = walks && self.is_in_leaves(feet);
            self.hides = self.sees < -SLIPS && play.hides_him(feet, velocity.length(), leaves, self.middle);
            let same = self.who.matches(looks);
            let further = if play.driving.is_some() { FURTHER * self.level.saturating_sub(1) as f32 } else { 0.0 };
            let sees = |unit: &Unit| {
                let (from, range) = unit.watches(play)?;
                let range = if same { range + further } else { KNOWS };
                let range = if self.hides { cover::BUMPS } else { range.min(if leaves { cover::LEAVES } else { f32::MAX }) };
                let far = from.distance(feet);
                (far < range && (from.y - feet.y).abs() < 9.0).then_some(())?;
                match unit.officer {
                    Some(number) if unit.is_on_foot() => play.streets.as_ref()?.officer_sees(&play.around, number, feet, range).then_some(far),
                    _ => play.is_clear(from, feet).then_some(far),
                }
            };
            let above = || (!self.hides && !leaves && self.sees_from_above(play, feet)).then_some(ABOVE);
            let close = self.units.iter().filter_map(sees).min_by(f32::total_cmp).or_else(above);
            let takes = |far: f32| ((far - NOTICES[0]) / (NOTICES[1] - NOTICES[0])).clamp(0.0, 1.0) * self.means().notices;
            self.noticed = match close {
                Some(_) if self.sees > 0.0 => 1.0,
                Some(far) => (self.noticed + LOOKS / takes(far).max(LOOKS)).min(1.0),
                None => (self.noticed - LOOKS / FORGETS).max(0.0),
            };
            if close.is_some() && self.noticed >= 1.0 {
                (self.sees, self.met, self.hides) = (SEEN, true, false);
            }
        }
        if self.sees > 0.0 {
            if self.sees > SEEN - LOOKS - seconds {
                // Not where he has run to since they lost sight of him.
                (self.middle, self.fled, self.who) = (feet.xz(), velocity, looks);
            }
            (self.unseen, self.awaited) = (0.0, 0.0);
            return;
        }
        let near = |it: &Unit| it.place.xz().distance(self.middle) < 0.6 * self.means().reach;
        self.awaited = if self.units.iter().any(near) { 0.0 } else { self.awaited - seconds };
        if self.awaited > 0.0 {
            return;
        }
        let within = feet.xz().distance(self.middle) < self.means().reach;
        let pace = if within && !self.hides { WITHIN } else { 1.0 } * if self.who.matches(looks) { 1.0 } else { CHANGED };
        self.unseen += pace * seconds;
        if self.unseen > self.means().lasts {
            self.gives_up();
        }
    }

    /// Sends out another one of them if there are too few.
    fn sends_out(&mut self, play: &Play, known: &Known, seconds: f32) {
        self.rest -= seconds;
        if known.over || self.rest > 0.0 {
            return;
        }
        self.rest = APART;
        let count = |bike: bool| self.units.iter().filter(|it| it.bike == bike).count();
        let [bikes, cars] = self.means().comes;
        let bike = if count(false) < cars {
            false
        } else if count(true) < bikes {
            true
        } else {
            return;
        };
        self.units.extend(Unit::sets_off(play, known, bike, &mut self.luck));
    }

    /// Cars that nobody of them drives any more go once nobody would notice.
    fn clears_away(&mut self, play: &mut Play) {
        let feet = play.focus().0;
        let mut left = std::mem::take(&mut self.left);
        left.retain(|&key| {
            let Some(index) = play.cars.iter().position(|it| it.key == key) else { return false };
            let far = play.cars[index].now.0.distance(feet);
            if play.driving == Some(index) || far < 70.0 || far < 160.0 && play.is_in_sight(play.cars[index].now.0) {
                return true;
            }
            play.take_away(key);
            false
        });
        self.left = left;
    }
}

impl Play {
    /// Whether the player could see something that is as high as a car there.
    pub(crate) fn is_in_sight(&self, place: Vec3) -> bool {
        crate::crowd::visible(&self.around, &self.view(), place + Vec3::Y)
    }

    /// The places on the lanes from somewhere to somewhere else, a few metres apart.
    pub(crate) fn lanes_between(&self, from: Vec3, to: Vec2) -> Option<Vec<Vec3>> {
        let line = self.way_between(from, to)?.lanes(&self.around.land.roads, units::EVERY);
        (line.len() > 1).then_some(line)
    }
}

/// The heading from one place to another one.
fn heads(from: Vec3, to: Vec3) -> f32 {
    heading_of((to - from).with_y(0.0).normalize_or(Vec3::NEG_Z))
}

#[cfg(test)]
mod tests;
