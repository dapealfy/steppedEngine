//! Officers of the police on foot. What they are to do comes from `law.rs`, which knows where he was
//! seen last. Here they do it, like everybody else in the streets: they run, look around, aim, and
//! box with whoever hits them.

use glam::Mat4;

use super::watch::sees;
use super::*;
use crate::STEP;
use crate::crowd::seat::Helmet;

/// What an officer is told to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Order {
    /// Goes there, and looks around.
    Searches(Vec2),
    /// After him, this fast in metres a second.
    Chases(f32),
    /// First to there, this fast, because something stands between them and where they want to go.
    Passes(Vec2, f32),
    /// Stands there and aims at him.
    Aims,
    /// Has got hold of him.
    Cuffs,
    /// Back to the door of their car, which is there.
    Returns(Vec2),
    /// Walks there, as whoever sells something does, and does that.
    Serves(Vec2, Serving),
}

/// What somebody does who sells something, once they are where they stand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Serving {
    Waits,
    Talks,
    /// Opens or shuts something that is there, with one hand or with both.
    Reaches(Vec2),
    Works(Vec2),
}

/// One of them, for whoever leads them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Officer {
    pub number: u32,
    pub feet: Vec3,
    /// Which way they face.
    pub heading: f32,
    /// They stand on their feet.
    pub up: bool,
    /// They will not get up any more.
    pub gone: bool,
}

/// How they are drawn who work for the police, in the order in which they come. Without them it is
/// whoever guards places.
const CAST: [&str; 3] = ["officer", "officer2", "officer3"];
const GUARD: &str = "guard";
/// So close they come to him, in metres, and so close to put him in handcuffs.
const REACHES: f32 = 0.95;
const WRISTS: f32 = 0.66;
/// They do not go into water that is deeper than that.
const WADES: f32 = 0.7;
/// Whoever sells something looks at him from so close on.
const NOTICES: f32 = 16.0;
/// So close to a shot nobody stays.
const SCARES: f32 = 48.0;
/// After so many seconds an officer shouts the same thing again.
const SHOUTS: [f32; 2] = [8.0, 15.0];

impl Streets {
    pub(crate) fn officer(&self, number: u32) -> Option<Officer> {
        let of = |it: &Passerby| Officer {
            number,
            feet: it.at(),
            heading: it.steering.heading,
            up: it.down.is_none(),
            gone: it.is_down_for_good(),
        };
        self.people.iter().find(|it| it.number == number).map(of)
    }

    /// Somebody of the police is not there any more.
    pub(crate) fn dismiss(&mut self, number: u32) {
        if let Some(index) = self.people.iter().position(|it| it.number == number) {
            let it = self.people.remove(index);
            self.leaves.extend(it.bodies());
        }
    }

    /// Whoever wants the player out of the car with that number and has got to its door, by their
    /// number, and whether they are of the police.
    pub(crate) fn at_the_door(&self, key: u32, door: Vec3, close: f32) -> Option<(u32, bool)> {
        let wants = |it: &Passerby| matches!(it.contact.order, Some(Order::Chases(_))) || it.mind.deed() == Some(Deed::Chases { car: key });
        let there = |it: &&Passerby| it.down.is_none() && wants(it) && it.at().distance(door) < close;
        self.people.iter().find(there).map(|it| (it.number, it.contact.officer))
    }

    /// They stand there and pull at a door. Returns whether they are still on their feet.
    pub(crate) fn pulls_at(&mut self, number: u32, place: Vec3, facing: f32) -> bool {
        let Some(it) = self.people.iter_mut().find(|it| it.number == number && it.down.is_none()) else { return false };
        let (steering, to) = (&mut it.steering, vec2(place.x, place.z));
        // Within reach of it nobody notices the last half step.
        steering.place += (to - steering.place).clamp_length_max(6.0 * STEP);
        steering.heading += turn_between(steering.heading, facing).clamp(-7.0 * STEP, 7.0 * STEP);
        steering.speed = 0.0;
        it.contact.holds_on();
        true
    }

    /// They wait there until they can get in.
    pub(crate) fn waits_at_the_door(&mut self, number: u32) {
        if let Some(it) = self.people.iter_mut().find(|it| it.number == number && it.down.is_none()) {
            it.contact.holds_on();
        }
    }

    /// They let go of it, and fall if it has pushed them.
    pub(crate) fn lets_go_of(&mut self, around: &mut Surroundings, number: u32, push: Option<Vec2>) {
        if let Some((it, push)) = self.people.iter_mut().find(|it| it.number == number && it.down.is_none()).zip(push) {
            it.knocked_out(around, push);
        }
    }

    /// Whether somebody boxes with him.
    pub(crate) fn is_fighting(&self) -> bool {
        self.people.iter().any(|it| it.contact.hostile() && it.down.is_none())
    }

    /// Whether that officer sees him there, no further away than that.
    pub(crate) fn officer_sees(&self, around: &Surroundings, number: u32, feet: Vec3, range: f32) -> bool {
        self.people.iter().find(|it| it.number == number).is_some_and(|it| sees(around, it, feet, range))
    }

    /// The right fist of somebody, in the world.
    pub(crate) fn fist_of(&self, number: u32) -> Option<Mat4> {
        self.people.iter().find(|it| it.number == number)?.figure.fist(1)
    }

    /// The right fists of those who aim at him, each of which holds a pistol, and of those who fight with
    /// him, which hold a baton: those say yes.
    pub(crate) fn armed(&self) -> impl Iterator<Item = (Mat4, bool)> + '_ {
        let holds = |it: &Passerby| {
            let baton = it.contact.draws_baton();
            let holds = it.down.is_none() && (baton || it.contact.order == Some(Order::Aims));
            holds.then(|| Some((it.figure.fist(1)?, baton))).flatten()
        };
        self.people.iter().filter_map(holds)
    }

    /// Somebody shoots there. Everybody close by runs from it, and nobody of the police does.
    pub(crate) fn hears_shots(&mut self, around: &Surroundings, from: Vec3, at: Vec3) {
        for it in self.people.iter_mut().filter(|it| it.down.is_none() && !it.contact.officer && it.flees <= 0.5) {
            let place = it.at();
            if place.distance(from).min(place.distance(at)) > SCARES {
                continue;
            }
            it.startled = (from, it.luck.between(2.0, 5.0));
            if it.luck.chance(0.35) {
                it.mind.say(if it.luck.chance(0.6) { Cue::Help } else { Cue::OhGod });
            }
            let seconds = it.luck.between(5.0, 10.0);
            it.run_from(&around.land, vec2(from.x, from.z), seconds);
        }
    }

    /// Whoever has just got out of the car with that number, or off that scooter, runs from what they are afraid of.
    pub(crate) fn runs_off(&mut self, around: &Surroundings, key: u32, danger: Option<Vec2>) {
        let Some(danger) = danger else { return };
        let Some(it) = self.people.iter_mut().find(|it| it.owns == Some(key) && it.down.is_none()) else { return };
        it.startled = (vec3(danger.x, it.level + 1.4, danger.y), it.luck.between(2.0, 4.0));
        let seconds = it.luck.between(8.0, 14.0);
        it.run_from(&around.land, danger, seconds);
    }

    /// Whoever drives one of the cars with these numbers has just heard shots or an explosion, and some of them cry out.
    pub(crate) fn cry_out(&mut self, keys: &[u32]) {
        for it in self.drivers.iter_mut().filter(|it| keys.contains(&it.key)) {
            if self.luck.chance(0.45) {
                it.cries(if self.luck.chance(0.5) { Cue::OhGod } else { Cue::Help });
            }
        }
    }

    /// A shot has hit him, and pushes him that way.
    pub(crate) fn flinches(&mut self, way: Vec2) {
        self.encounter.is_pushed(way * 1.3);
    }

    /// Tells somebody of the police what to do, or that there is nothing any more. They shout what goes
    /// with it, and again now and then for as long as they are at it.
    pub(crate) fn order(&mut self, number: u32, order: Option<Order>) {
        let Some(it) = self.people.iter_mut().find(|it| it.number == number) else { return };
        if it.contact.order.is_some() != order.is_some() {
            it.thinks = 0.0;
        }
        it.contact.order = order;
        let shouted = |cue: Cue| it.contact.shouts.is_some_and(|last| last.0 == cue && last.1 > 0.0);
        if let Some(cue) = order.and_then(Order::shouts).filter(|cue| it.contact.officer && !shouted(*cue)) {
            it.contact.shouts = Some((cue, it.luck.between(SHOUTS[0], SHOUTS[1])));
            it.mind.say(cue);
        }
    }

    /// They are after him, or not any more. Then those who guard places go back to that.
    pub(crate) fn is_wanted(&mut self, wanted: bool) {
        if self.watch.wanted && !wanted {
            self.people.iter_mut().for_each(|it| it.contact.order = None);
        }
        self.watch.wanted = wanted;
    }

    /// From now on an officer sits in the car with that number, the one after the last.
    pub(crate) fn enlists(&mut self, key: u32) {
        let looks: Vec<usize> = (CAST.iter()).filter_map(|name| self.looks.iter().position(|it| it.cast.as_deref() == Some(*name))).collect();
        let guard = || self.looks.iter().position(|it| it.cast.as_deref() == Some(GUARD));
        let count = self.seated_as.iter().filter(|it| it.officer).count();
        let Some(look) = looks.get(count % looks.len().max(1)).copied().or_else(guard) else { return };
        self.seated_as.retain(|it| it.key != key);
        self.seated_as.push(SeatedAs { key, look, clothes: self.looks[look].own, helmet: None, officer: true });
    }

    /// Somebody of the story sits in the car with that number from now on.
    pub(crate) fn seats(&mut self, key: u32, name: &str) {
        let Some(look) = self.looks.iter().position(|it| it.cast.as_deref() == Some(name)).or(self.street.first().copied()) else { return };
        self.seated_as.retain(|it| it.key != key);
        self.seated_as.push(SeatedAs { key, look, clothes: self.looks[look].own, helmet: None, officer: false });
    }

    /// Somebody says something that is not one of the sentences of the streets: how far their mouth is open.
    pub(crate) fn lends_a_voice(&mut self, number: u32, open: f32) {
        self.lent = Some((number, open));
    }

    /// Whoever sits in a car or has got out of it is of the police.
    pub(in crate::crowd) fn is_police(&self, key: u32) -> bool {
        self.seated_as.iter().any(|it| it.key == key && it.officer)
    }

    /// Somebody has got into the car with that number, and is not in the street any more. They still
    /// look the same there.
    pub(crate) fn gets_in(&mut self, number: u32, key: u32) -> bool {
        let Some(index) = self.people.iter().position(|it| it.number == number) else { return false };
        let it = self.people.remove(index);
        self.leaves.extend(it.bodies());
        self.watch.keeps_quiet(number);
        self.seated_as.retain(|it| it.key != key);
        self.seated_as.push(SeatedAs { key, look: it.figure.look, clothes: it.figure.clothes, helmet: it.figure.helmet, officer: it.contact.officer });
        true
    }

    /// Nobody drives those any more.
    pub(crate) fn forget_seats(&mut self, still: impl Fn(u32) -> bool) {
        self.seated_as.retain(|it| still(it.key));
        self.slain.retain(|it| still(*it));
    }

    /// The number of whoever has got out of a car last, or was thrown out of it.
    pub(crate) fn whose(&self, key: u32) -> Option<u32> {
        self.people.iter().rev().find(|it| it.owns == Some(key) && !it.is_down_for_good()).map(|it| it.number)
    }
}

/// Who it is that sits in a car, if that is not left to chance.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SeatedAs {
    pub key: u32,
    pub look: usize,
    pub clothes: Clothes,
    /// The one that they wore before.
    pub helmet: Option<Helmet>,
    pub officer: bool,
}

impl Passerby {
    /// To the door of the car that the player drives, and along with it, as long as he is close and slow.
    pub(super) fn goes_to_door(&mut self, sight: &Sight<'_>, pace: f32) -> Option<Vec2> {
        let place = self.steering.place;
        let door = sight.player.door.filter(|it| it.distance(place) < 9.0 && sight.player.velocity.length() < 0.8 * pace)?;
        self.faces = Some(vec2(sight.player.feet.x, sight.player.feet.z));
        let to = past(sight.cars, place, door) - place;
        let speed = (2.4 * (place.distance(door) - 0.1)).clamp(0.0, pace);
        Some((to.normalize_or_zero() * speed + sight.player.velocity).clamp_length_max(pace))
    }

    /// They belong to the police, or not.
    pub(in crate::crowd) fn serves(&mut self, officer: bool) {
        self.contact.officer = officer;
    }

    /// Where an order takes them, as long as their speed.
    pub(super) fn obeys(&mut self, sight: &Sight<'_>, order: Order) -> Vec2 {
        let (place, level) = (self.steering.place, self.level);
        let player = vec2(sight.player.feet.x, sight.player.feet.z);
        let toward = |at: Vec2, stops: f32, pace: f32| {
            let way = (past(sight.cars, place, at) - place).normalize_or_zero();
            let wet = is_deep(sight.around, place + way * 0.8, level) && !is_deep(sight.around, place, level);
            way * if wet { 0.0 } else { ((place.distance(at) - stops) * 2.4).clamp(0.0, pace) }
        };
        match order {
            Order::Searches(at) => {
                self.faces = Some(at);
                toward(at, 1.6, Order::SEARCHES)
            }
            Order::Chases(pace) => {
                self.faces = Some(player);
                match self.goes_to_door(sight, pace) {
                    Some(wish) => wish,
                    None => toward(player, REACHES, pace),
                }
            }
            Order::Passes(at, pace) => {
                self.faces = Some(at);
                // Nobody slows down there.
                toward(at, -2.0, pace)
            }
            Order::Aims => {
                self.faces = Some(player);
                Vec2::ZERO
            }
            Order::Cuffs => {
                self.faces = Some(player);
                toward(player, WRISTS, 2.4)
            }
            Order::Returns(at) => {
                self.faces = Some(at);
                toward(at, 0.1, Order::RETURNS)
            }
            Order::Serves(at, does) => {
                self.faces = Some(match does {
                    Serving::Reaches(what) | Serving::Works(what) if place.distance(at) < 0.6 => what,
                    _ if place.distance(at) < 0.6 && player.distance(place) < NOTICES => player,
                    _ => at,
                });
                toward(at, 0.1, Order::SERVES)
            }
        }
    }
}

/// Where somebody goes first on the way from one place to another one, around the cars that stand
/// between them.
pub(super) fn past(cars: &[Rolling], from: Vec2, to: Vec2) -> Vec2 {
    let close = |it: &&Rolling| it.place.distance(from) < 8.0 && it.velocity.length() < 3.0;
    let close: Vec<Rolling> = cars.iter().filter(close).copied().collect();
    crate::rolling::past(&close, from, to)
}

/// Whether the water is too deep there for somebody who runs and has been so high until now. On a bridge
/// it is not.
pub(crate) fn is_deep(around: &Surroundings, place: Vec2, level: f32) -> bool {
    let ground = || surface(around, vec3(place.x, level + 1.1, place.y)).unwrap_or_else(|| around.land.ground(place));
    around.land.water(place).is_some_and(|it| it - ground() > WADES)
}

impl Order {
    /// How fast they go while they look for him, and back to their car, in metres a second.
    pub(crate) const SEARCHES: f32 = 2.9;
    pub(crate) const RETURNS: f32 = 3.6;
    const SERVES: f32 = 1.45;

    /// What an officer shouts who does that.
    fn shouts(self) -> Option<Cue> {
        match self {
            Self::Chases(_) => Some(Cue::Halt),
            Self::Aims => Some(Cue::Surrender),
            Self::Searches(_) => Some(Cue::Seeks),
            Self::Cuffs => Some(Cue::Cuffs),
            Self::Returns(_) => Some(Cue::GivesUp),
            Self::Passes(..) | Self::Serves(..) => None,
        }
    }

    /// What their hands do meanwhile.
    pub(super) fn doing(self, stands: bool) -> Doing {
        match self {
            Self::Searches(_) => Doing::Around,
            Self::Aims => Doing::Aims,
            Self::Cuffs => Doing::Cuffs,
            Self::Chases(_) if stands => Doing::Halts,
            Self::Serves(_, does) if stands => match does {
                Serving::Waits => Doing::Fold,
                Serving::Talks => Doing::Talk,
                Serving::Reaches(_) => Doing::Give,
                Serving::Works(_) => Doing::Cuffs,
            },
            Self::Chases(_) | Self::Passes(..) | Self::Returns(_) | Self::Serves(..) => Doing::Nothing,
        }
    }
}
