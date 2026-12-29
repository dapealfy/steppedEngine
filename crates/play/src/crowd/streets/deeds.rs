//! What people do about what happens to them, to their friends and in front of them. Their
//! [`Mind`] decides; here is what they get to know, where that takes them, and what they say.

use super::*;
use crate::crowd::mind::{Cue, Deed, Scene, Wrong};
use crate::crowd::voice::{Speech, babble};

/// From so far away people notice that somebody loses their car, and that a friend is hit, in
/// metres.
const SEES: f32 = 28.0;
const FRIENDS: f32 = 50.0;
/// So close people go to whomever they shout at, and to whoever lies on the ground.
const FACES: f32 = 1.30;
const TENDS: f32 = 0.80;
/// Whoever stands closer than that in front of them for no reason bothers them.
const CLOSE: f32 = 1.9;
const BESIDE: f32 = 1.6;
/// So many people talk to each other at most where the player can hear it, and so many shout.
const CHATS: usize = 2;
const SHOUTS: usize = 4;
/// So close friends are to each other who have something to say to what one of them tells, in
/// metres, and how many of them go on with something of their own after that.
const LISTENS: f32 = 2.6;
const GOES_ON: f32 = 0.6;
/// From closer than that one sees whether the lips of somebody go with what one hears.
const LIPS: f32 = 6.0;
/// Nobody runs after a car that is further away.
const LOST: f32 = 70.0;

/// Somebody who speaks, for the ears.
#[derive(Clone, Copy, Debug)]
pub struct Said {
    pub key: u64,
    pub line: usize,
    pub place: Vec3,
    /// From 0 for a chat to 1 for a scream.
    pub loud: f32,
    pub pitch: f32,
    /// They sit in a car.
    pub inside: bool,
    /// They are at the club, where walls keep out everything else.
    pub at_club: bool,
    /// They drive the player, who sits right beside or behind them.
    pub drives_him: bool,
}

impl Said {
    /// What is heard of a speech, if there is a recording of it.
    pub(crate) fn of(speech: &Speech, place: Vec3, inside: bool) -> Option<Self> {
        let Speech { key, cue, line, pitch, .. } = *speech;
        Some(Self { key, line: line?, place, loud: cue.loud(), pitch, inside, at_club: false, drives_him: false })
    }
}

impl Streets {
    /// Notices when the player takes a car that belongs to somebody here.
    pub(super) fn mind_theft(&mut self, around:&Surroundings, player: &Player) {
        if self.taken == player.car {
            return;
        }
        self.taken = player.car;
        let Some(key) = player.car else { return };
        if player.parked && !self.people.iter().any(|it| it.owns == Some(key)) {
            // It may belong to somebody who stands around there.
            let feet = vec2(player.feet.x, player.feet.z);
            let far = |it: &Passerby| it.steering.place.distance(feet);
            let near = self.people.iter_mut().filter(|it| it.down.is_none() && it.owns.is_none() && !it.contact.officer && far(it) < 24.0);
            let owner = near.min_by(|a, b| far(a).total_cmp(&far(b)));
            if let Some(it) = owner
                && it.luck.chance(0.5)
            {
                it.owns = Some(key);
            }
        }
        let owner = self.people.iter().find(|it| it.owns == Some(key)).map(|it| (it.number, it.steering.place));
        let Some((owner, place)) = owner else { return };
        self.record(around, Incident::Theft, owner, player.feet, player);
        for it in &mut self.people {
            let away = it.steering.place.distance(place);
            if it.number == owner {
                it.mind.learns(Wrong::TookMyCar, true, 1.0);
            } else if away < SEES && it.down.is_none() {
                it.happens(Wrong::TookACar, true, place, 1.0 - 0.6 * away / SEES);
            }
        }
    }

    /// Somebody has been hit. Whoever sees it takes it in their own way, and friends the hardest.
    pub(super) fn mind_hit(&mut self, number: u32, place: Vec2, speed: f32, by_player: bool) {
        let friends = self.people.iter().find(|it| it.number == number).map_or_else(Vec::new, |it| it.friends.clone());
        for it in &mut self.people {
            if it.number == number {
                it.mind.learns(Wrong::HitMe, by_player, 1.0);
                continue;
            }
            let friend = friends.contains(&it.number);
            let reach = if friend { FRIENDS } else { 12.0 + speed };
            let away = it.steering.place.distance(place);
            if away < reach && it.down.is_none() {
                let wrong = if friend { Wrong::HitMyFriend } else { Wrong::HitSomebody };
                it.happens(wrong, by_player, place, 1.0 - if friend { 0.3 } else { 0.7 } * away / reach);
            }
        }
    }

    /// Whoever rode the scooter with this number has come off it, because something has hit it so
    /// fast.
    pub fn mind_crash(&mut self, key: u32, speed: f32) {
        let by_player = self.rammed.contains(&key);
        let Some((number, place)) = self.people.iter().rev().find(|it| it.owns == Some(key)).map(|it| (it.number, it.steering.place)) else { return };
        self.hits += 1;
        self.mind_hit(number, place, speed, by_player);
    }

    /// The player has driven into a car.
    pub fn is_rammed(&mut self, key: u32) {
        if !self.rammed.contains(&key) {
            // Only those whose drivers have yet to get out matter.
            if self.rammed.len() > 11 {
                self.rammed.remove(0);
            }
            self.rammed.push(key);
        }
        for it in self.people.iter_mut().filter(|it| it.owns == Some(key) && !it.mind.holds(Wrong::WreckedMyCar)) {
            it.mind.learns(Wrong::WreckedMyCar, true, 1.0);
        }
    }

    /// How many of them the player has driven into so far, as their drivers know. For finding
    /// faults.
    #[cfg(test)]
    pub fn rams(&self) -> usize {
        self.rammed.len()
    }

    /// Whoever sits in a car that cannot drive on, because the player stands in front of it.
    pub(super) fn mind_drivers(&mut self, player: &Player, cars: &[Rolling], seconds: f32) {
        let feet = vec2(player.feet.x, player.feet.z);
        let own = player.car.and_then(|key| cars.iter().find(|it| it.key == key));
        for driver in &mut self.drivers {
            let Some(car) = cars.iter().find(|it| it.key == driver.key) else { continue };
            let blocks = |place: Vec2, half: f32| {
                let apart = place - car.place;
                let (ahead, aside) = (apart.dot(car.ahead) - car.half.y - half, apart.perp_dot(car.ahead).abs());
                ahead > -1.0 && ahead < 4.0 && aside < car.half.x + 0.6
            };
            let blocked = car.velocity.length() < 0.5
                && (player.on_foot && blocks(feet, 0.0) || own.is_some_and(|it| it.velocity.length() < 0.5 && blocks(it.place, 2.0)));
            driver.is_blocked(blocked, seconds);
        }
    }

    /// Lets everybody say what they want to, as long as not too many talk at once where the
    /// player is.
    pub(super) fn converse(&mut self, player: &Player, seconds: f32) {
        self.voices.go_on(seconds);
        let ears = player.feet;
        let near = |it: &Passerby| it.at().distance(ears) < 22.0;
        let count = |urgent: bool| {
            let talks = |it: &&Passerby| near(it) && it.speech.is_some_and(|it| it.cue.is_urgent() == urgent);
            self.people.iter().filter(talks).count()
        };
        let mut talking = [count(false), count(true)];
        let (mut minded, mut told) = (None, Vec::new());
        for it in &mut self.people {
            if let Some(speech) = &mut it.speech {
                speech.since += seconds;
            }
            let ends = it.speech.take_if(|it| it.is_over()).is_some_and(|it| it.cue.is_reply());
            it.turn -= seconds;
            it.replies = it.replies.map(|(cue, left)| (cue, left - seconds));
            if let Some((cue, _)) = it.replies.take_if(|it| it.1 <= 0.0) {
                it.mind.say(cue);
            } else if ends && it.listens() && it.luck.chance(GOES_ON) {
                // Now it is their turn to tell something.
                (it.doing, it.chance, it.since, it.turn) = (Doing::Talk, it.luck.share(), 0.0, 0.0);
            }
            let away = it.at().distance(ears);
            let (voices, speech, luck, throat, heed) = (&mut self.voices, &mut it.speech, &mut it.luck, it.throat, &mut it.heed);
            it.mind.speaks(|cue| {
                let urgent = cue.is_urgent();
                // An answer only comes once something else is over.
                let full = talking[usize::from(urgent)] >= if urgent { SHOUTS } else { CHATS } && !cue.is_reply();
                // Whoever has to do with the player speaks for that, but for officers and for those who
                // quarrel with somebody else.
                let hushed = it.contact.busy() && it.contact.quarrel.is_none() && !cue.is_of_police();
                if hushed || away > 11.0 + 45.0 * cue.loud() || full || !urgent && speech.is_some() {
                    return None;
                }
                let said = voices.speak(throat, cue, luck)?;
                talking[usize::from(urgent)] += 1;
                if matches!(cue, Cue::WhatAreYouDoing | Cue::WhatDoYouWant | Cue::LeaveMe) {
                    minded = Some((it.number, cue));
                }
                told.extend(cue.reply().map(|reply| (it.number, reply, said.lasts)));
                if it.contact.quarrel.is_none() {
                    heed.tells(cue);
                }
                *speech = Some(said);
                Some(said.lasts)
            });
            let mien = &mut it.figure.mien;
            mien.voice = match &it.speech {
                Some(speech) => self.voices.mouth(speech),
                None if self.lent.is_some_and(|lent| lent.0 == it.number) => self.lent.map_or(0.0, |lent| lent.1),
                // Too far away to be understood, and not too far to be seen.
                None if it.doing.talks() && it.down.is_none() && (LIPS..40.0).contains(&away) => babble(it.since + 40.0 * it.chance),
                None => 0.0,
            };
            [mien.brows, mien.gape] = it.mind.shows();
            mien.lids = match it.down {
                Some(_) if it.gone => 1.0,
                Some(Down::Lies { .. }) => 0.7,
                _ => 0.0,
            };
        }
        for it in &mut self.drivers {
            it.speak(&mut self.voices, ears, seconds);
        }
        told.into_iter().for_each(|(number, reply, lasts)| self.takes_turns(number, reply, lasts));
        // One of them says it for all whom the player bothers. Their friends look round, each in
        // their time, and if one leaves, they all do.
        let Some((minded, cue)) = minded else { return };
        for it in &mut self.people {
            let friends = it.friends.contains(&minded);
            if it.number == minded {
                it.rounds = (0.0, it.luck.between(2.8, 4.0));
            } else if friends || it.mind.bothered > 0.0 {
                it.mind.agrees(cue);
            }
            if friends {
                it.rounds = (it.luck.between(0.25, 0.9), it.luck.between(2.8, 4.0));
                it.stares = it.stares.max(2.6);
                if cue == Cue::LeaveMe && let Plan::Stand { left, .. } = &mut it.plan {
                    *left = left.min(it.luck.between(0.6, 2.8));
                }
            }
        }
    }

    /// Somebody tells their friends something, which takes so many seconds. The closest of them has
    /// something to say to that, and until then nobody begins with anything else.
    fn takes_turns(&mut self, number: u32, reply: Cue, lasts: f32) {
        let Some(it) = self.people.iter_mut().find(|it| it.number == number) else { return };
        (it.told, it.turn) = (it.told + 1, lasts + it.luck.between(5.0, 11.0));
        // The hands talk for as long as the sentence takes.
        it.chance = it.luck.share();
        it.since = (it.doing.lasts(it.chance) - lasts - 0.4).max(0.0);
        let place = it.steering.place;
        let far = |it: &Passerby| it.steering.place.distance(place);
        let listens = |it: &&mut Passerby| it.friends.contains(&number) && far(it) < LISTENS && it.listens();
        let mut friends: Vec<&mut Passerby> = self.people.iter_mut().filter(listens).collect();
        friends.sort_by(|a, b| far(a).total_cmp(&far(b)));
        for (index, it) in friends.into_iter().enumerate() {
            it.turn = lasts + it.luck.between(3.5, 8.0);
            if it.doing == Doing::Talk {
                (it.doing, it.chance, it.since) = (Doing::Listen, it.luck.share(), 0.0);
            }
            if index == 0 {
                it.replies = Some((reply, lasts + it.luck.between(0.15, 0.55)));
            }
        }
    }

    /// Everything that is being said right now, and from where.
    pub fn said(&self) -> impl Iterator<Item = Said> {
        let of = Said::of;
        let people = self.people.iter().filter_map(move |it| of(it.speech.as_ref()?, it.at() + Vec3::Y * 1.55, false));
        let drivers = self.drivers.iter().filter_map(move |it| {
            let (speech, place) = it.says()?;
            of(speech, place, it.sits_inside())
        });
        let guests = self.party.iter().flat_map(|it| it.said());
        let guests = guests.filter_map(move |(speech, place)| Some(Said { at_club: true, ..of(speech, place, false)? }));
        let shop = self.shops.iter().flatten().flat_map(|it| it.says());
        people.chain(drivers).chain(guests).chain(shop.filter_map(move |(speech, place)| of(speech, place, false)))
    }

    /// Who says what right now, people by their numbers and drivers by those of their cars. For
    /// finding faults.
    pub fn talk(&self) -> impl Iterator<Item = (String, &Speech)> {
        let people = self.people.iter().filter_map(|it| Some((it.number.to_string(), it.speech.as_ref()?)));
        let guests = self.party.iter().flat_map(|it| it.said()).map(|it| ("guest".to_owned(), it.0));
        people.chain(self.drivers.iter().filter_map(|it| Some((format!("car {}", it.key), it.says()?.0)))).chain(guests)
    }

    /// The closest person who stands somewhere, or walks: their number, where they are and
    /// which way they face. For trying it out.
    pub fn someone(&self, close: Vec3, stands: bool) -> Option<(u32, Vec3, f32)> {
        let fits = |it: &&Passerby| {
            let still = matches!(it.plan, Plan::Stand { left, .. } if left > 20.0);
            it.down.is_none() && it.mind.deed().is_none() && if stands { still } else { it.steering.speed > 0.8 && it.plan == Plan::Stroll }
        };
        let near = |it: &&Passerby| it.at().distance(close);
        let it = self.people.iter().filter(fits).min_by(|a, b| near(a).total_cmp(&near(b)))?;
        Some((it.number, it.at(), it.steering.heading))
    }

    /// A guest of the night club who talks to others, in the same way.
    pub fn guest(&self, close: Vec3) -> Option<(Vec3, f32)> {
        self.party.as_ref()?.someone(close)
    }

    /// The numbers of somebody's friends, for finding faults.
    pub fn friends_of(&self, number: u32) -> &[u32] {
        self.people.iter().find(|it| it.number == number).map_or(&[], |it| &it.friends)
    }
}

impl Passerby {
    /// Something has happened over there, which they see.
    fn happens(&mut self, wrong: Wrong, by_player: bool, place: Vec2, near: f32) {
        self.happened = place;
        self.startled = (vec3(place.x, self.level + 0.6, place.y), self.luck.between(3.0, 7.0));
        self.mind.learns(wrong, by_player, near);
    }

    /// Lets the mind go on with what they see. Tells what they do about it, if anything.
    pub(super) fn consider(&mut self, sight: &Sight<'_>, seconds: f32) -> Option<Deed> {
        let (player, place) = (sight.player, self.steering.place);
        let feet = vec2(player.feet.x, player.feet.z);
        let same = (player.feet.y - self.level).abs() < 2.2;
        let apart = feet - place;
        let away = apart.length();
        let own_car = self.owns.and_then(|key| {
            let car = sight.cars.iter().find(|it| it.key == key)?;
            Some((key, car.place.distance(place), player.car == Some(key)))
        });
        let closest = |friends: bool| {
            let lies = |it: &&Other| it.lies && (it.level - self.level).abs() < 3.0 && (!friends || self.friends.contains(&it.number));
            let far = |it: &Other| (it.number, it.place.distance(place));
            sight.others.iter().filter(lies).map(far).min_by(|a, b| a.1.total_cmp(&b.1))
        };
        let scene = Scene {
            player: if same { away } else { away + 40.0 },
            on_foot: player.on_foot,
            speed: player.velocity.length(),
            own_car,
            friend_down: closest(true),
            down: closest(false),
        };
        let before = self.mind.deed();
        self.mind.go_on(&scene, seconds);
        if player.on_foot && same && !self.contact.busy() && !self.contact.officer {
            self.mind_manners(sight, apart, seconds);
        }
        self.mind_scare(seconds);
        let deed = self.mind.deed();
        if deed != before {
            // Their hands do something else at once.
            (self.since, self.stuck) = (100.0, 0.0);
            if before == Some(Deed::Flees) {
                self.flees = 0.0;
            }
            match deed {
                Some(Deed::Flees) => {
                    let from = if self.mind.holds(Wrong::HitMe) { feet } else { self.happened };
                    let seconds = self.luck.between(5.0, 9.0);
                    self.run_from(sight.land, from, seconds);
                    self.since = 100.0;
                }
                None if before == Some(Deed::Confronts) => self.leaves(sight.land, feet),
                // Back to those they were talking to, or on.
                None if matches!(self.plan, Plan::Stand { .. }) && self.circle.is_none_or(|it| it.distance(place) > 1.2) => {
                    self.circle = None;
                    self.resume(sight.land);
                }
                _ => {}
            }
        }
        deed
    }

    /// What they make of how the player behaves: stands in front of them, follows them, or only
    /// comes along.
    fn mind_manners(&mut self, sight: &Sight<'_>, apart: Vec2, seconds: f32) {
        let player = sight.player;
        let heading = way_of(self.steering.heading);
        let heading = vec2(heading.x, heading.z);
        let away = apart.length();
        // 1 right in front of them, and -1 behind their back.
        let ahead = apart.dot(heading) / away.max(0.05);
        let feet = self.steering.place + apart;
        // Among friends they turn to whoever talks, and somebody right beside them who does not
        // belong there bothers them as well, only later.
        let beside = away < BESIDE && ahead > -0.5 && matches!(self.plan, Plan::Stand { .. });
        let in_front = ahead > 0.35;
        // Whoever talks with him does not mind that he stands there, nor for a while after that.
        let stands = away < CLOSE && player.velocity.length() < 0.8 && self.steering.speed < 0.7 && (in_front || beside) && !self.heed.is_at_ease();
        if self.mind.is_stared_at(stands, if stands && !in_front { 0.6 * seconds } else { seconds }) {
            self.leaves(sight.land, feet);
        } else if self.mind.bothered > 0.8 {
            // They look back.
            self.stares = self.stares.max(0.6);
        }
        let follows = (0.9..5.5).contains(&away) && ahead < -0.55 && self.steering.speed > 0.6 && player.velocity.dot(heading) > 0.5;
        if self.mind.is_followed(follows, seconds) {
            let seconds = self.luck.between(4.0, 7.0);
            self.run_from(sight.land, feet, seconds);
        }
        if !self.greeted && away < 3.8 && ahead > 0.6 && self.mind.deed().is_none() {
            self.greeted = true;
            let glad = !self.mind.holds_a_grudge() && self.mind.feels.fear < 0.1 && self.flees <= 0.0;
            if glad && player.velocity.length() > 0.3 && self.luck.chance(0.10 + 0.7 * self.mind.nature.talks) {
                self.mind.say(if self.luck.chance(0.35) { Cue::HowAreYou } else { Cue::Hello });
                self.stares = 2.2;
                if away > 1.6 && !self.doing.talks() && self.luck.chance(0.6) {
                    (self.doing, self.chance, self.since) = (Doing::Wave, self.luck.share(), 0.0);
                }
            }
        }
    }

    /// Whether they have nothing else to do than to listen to a friend.
    fn listens(&self) -> bool {
        let busy = self.contact.busy() || self.heed.talks() || self.mind.deed().is_some() || self.speech.is_some();
        self.down.is_none() && !self.gone && self.flees <= 0.0 && !busy
    }

    /// Whoever stands there turns to the player while they complain, or while a friend does, and
    /// back to the others after that.
    pub(super) fn turns_round(&mut self, player: &Player, seconds: f32) -> Option<Vec2> {
        let (waits, lasts) = self.rounds;
        self.rounds = (waits - seconds, if waits > 0.0 { lasts } else { lasts - seconds });
        let feet = vec2(player.feet.x, player.feet.z);
        let turns = waits <= 0.0 && lasts > 0.0 && matches!(self.plan, Plan::Stand { .. });
        (turns && feet.distance(self.steering.place) < 6.0).then_some(feet)
    }

    /// Enough of that. They go somewhere else, and not slowly.
    pub(super) fn leaves(&mut self, land: &Land, from: Vec2) {
        self.circle = None;
        if matches!(self.plan, Plan::Stand { .. } | Plan::Along { .. }) {
            self.resume(land);
        }
        self.turn_from(land, from);
        self.hastes = self.luck.between(5.0, 9.0);
    }

    /// The player has almost run them over a moment ago.
    fn mind_scare(&mut self, seconds: f32) {
        if self.scare <= 0.0 {
            return;
        }
        self.scare -= seconds;
        if self.scare > 0.0 {
            return;
        }
        self.mind.learns(Wrong::AlmostHitMe, true, 1.0);
        if self.flees <= 0.0 && self.mind.deed().is_none() && self.luck.chance(0.8) {
            self.mind.say(Cue::AlmostHit);
            let doing = if self.mind.nature.nerve > 0.42 { Doing::Fist } else { Doing::Shrug };
            (self.doing, self.chance, self.since) = (doing, self.luck.share(), 0.0);
            self.startled.1 = self.startled.1.max(2.4);
        }
    }

    /// The player has walked into them, at a speed in metres a second.
    pub(super) fn is_shoved(&mut self, speed: f32) {
        self.stares = self.stares.max(2.2);
        if speed > 0.9 && self.shoved <= 0.0 {
            self.shoved = 2.6;
            self.mind.learns(Wrong::ShovedMe, true, (speed / 3.0).min(1.0));
            self.mind.say(Cue::Shoved);
        }
    }

    /// Where a deed takes them, as long as their speed. Without an answer they go where they
    /// were going anyway.
    pub(super) fn does(&mut self, sight: &Sight<'_>, deed: Deed) -> Option<Vec2> {
        let (player, place) = (sight.player, self.steering.place);
        let feet = vec2(player.feet.x, player.feet.z);
        self.faces = Some(self.happened);
        let wish = match deed {
            Deed::Flees => return None,
            Deed::Freezes | Deed::Pants => Vec2::ZERO,
            Deed::Wonders => {
                self.faces = Some(feet);
                Vec2::ZERO
            }
            Deed::Gapes { .. } => match self.off_the_road(sight.land) {
                Some(out) => out,
                // Around a fire they stand in a wider circle.
                None => self.toward(self.happened, if self.saw.is_some() { 17.0 } else { 5.0 } + 9.0 * self.aside, 1.3),
            },
            Deed::Calls { .. } => self.off_the_road(sight.land).unwrap_or(Vec2::ZERO),
            Deed::Confronts => {
                let away = feet.distance(place);
                // Whoever is brave enough does not only talk to the one who has taken their car.
                if away < 2.2 && player.on_foot && self.mind.nature.nerve > 0.34 && self.mind.holds(Wrong::TookMyCar) {
                    self.contact.attacks();
                }
                let speed = if away > 7.0 { 3.1 } else if away > 3.0 { 2.0 } else { 1.25 };
                // Beside the door of their car.
                self.toward(feet, if player.on_foot { FACES } else { 2.1 }, speed)
            }
            Deed::Chases { car } => match sight.cars.iter().find(|it| it.key == car) {
                Some(car) if car.place.distance(place) < LOST => {
                    let pace = self.runs + 0.7;
                    self.goes_to_door(sight, pace).unwrap_or_else(|| self.toward(car.place, 2.1, pace))
                }
                _ => {
                    self.mind.is_done();
                    Vec2::ZERO
                }
            },
            Deed::Helps { whom } => match sight.others.iter().find(|it| it.number == whom) {
                Some(it) => {
                    let away = it.place.distance(place);
                    self.toward(it.place, TENDS, if away > 3.5 { 3.2 } else { 1.4 })
                }
                None => Vec2::ZERO,
            },
        };
        Some(wish)
    }

    /// Up to so many metres from a place, slower and slower.
    pub(super) fn toward(&mut self, at: Vec2, stops: f32, speed: f32) -> Vec2 {
        self.faces = Some(at);
        let apart = at - self.steering.place;
        let far = apart.length();
        // Whoever stands does not mind half a step.
        let room = if self.steering.speed < 0.15 { 0.45 } else { 0.08 };
        if far < 0.55 * stops {
            return -apart.normalize_or(Vec2::X) * 0.5;
        }
        if far < stops + room {
            return Vec2::ZERO;
        }
        apart / far * speed.min(0.45 + 1.7 * (far - stops))
    }

    /// To the edge of the road, if they stand on it.
    fn off_the_road(&self, land: &Land) -> Option<Vec2> {
        let (near, out) = edge_and_way(land, self.steering.place, self.level)?;
        (near.edge < 0.3 && !near.bridge).then_some(out * 1.6)
    }

    /// What to do with the hands while they are at it. Returns whether they are.
    pub(super) fn pick_deed(&mut self, sight: &Sight<'_>) -> bool {
        if self.mind.deed().is_none() {
            return false;
        }
        let stands = self.steering.speed < 0.4;
        let goes_on = self.since < self.doing.lasts(self.chance)
            && (self.doing != Doing::Nothing || !stands)
            && (stands || self.doing.while_walking());
        if !goes_on {
            let feet = vec2(sight.player.feet.x, sight.player.feet.z);
            let close = feet.distance(self.steering.place) < 3.4;
            self.doing = self.mind.doing(stands, close).unwrap_or_default();
            (self.chance, self.since) = (self.luck.share(), 0.0);
        }
        true
    }
}
