//! What comes of what the player does where others see it. Whoever is there calls the police, who
//! get to know what it was, where, and how he looked at that moment, or films it. Only people who
//! were there can call it in or film it. What the police do about it is in `law.rs`. Here are also
//! the quarrels that people have with each other, and the small jobs that somebody tells him of after
//! a friendly talk.

use glam::Vec3Swizzles;

use super::officers::Order;
use super::*;
use crate::crowd::{Shot, Subject};

/// From so far away people see what happens, and him, in metres.
const SEES: f32 = 24.0;
const KNOWS_HIM: f32 = 27.0;
/// Between so many seconds pass until somebody who has seen it gets over it and takes out their phone.
const HESITATES: [f32; 2] = [5.0, 10.0];
/// Seconds that a call to the police takes, and that somebody films for.
const CALLS: f32 = 2.6;
const FILMS: f32 = 5.0;
/// From so close the place of a job counts as reached, in metres.
const REACHED: f32 = 10.0;

/// Something that people call the police for, or film.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Incident {
    Fight,
    Shove,
    Theft,
    Collision,
    Argument,
    Trespass,
    /// He aims at somebody, or shoots.
    Shooting,
    /// Something explodes that he has thrown.
    Blast,
}

impl Incident {
    /// How bad it is, for the police. They do not come for less than 1.
    fn weighs(self, player: &Player) -> f32 {
        match self {
            Self::Theft => 1.5,
            Self::Fight | Self::Trespass => 1.0,
            Self::Shooting | Self::Blast => 3.0,
            // Whose fault it was depends on who drove.
            Self::Collision if player.car.is_some() => 1.5,
            Self::Collision | Self::Shove | Self::Argument => 0.0,
        }
    }
}

/// How bad it is to hit an officer, to run one over, to take their car, and to shoot at one.
const FORBIDDEN: [f32; 4] = [2.5, 4.0, 3.0, 6.0];

/// What the police get to know of him: how bad it was, to whom, where, how he looked, and whether
/// one of them has seen it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Report {
    pub weighs: f32,
    pub whom: u32,
    pub at: Vec2,
    pub who: Description,
    pub seen: bool,
}

/// How the player looks to whoever tells the police.
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub(crate) struct Description {
    outfit: usize,
    /// His face is covered, his hair is dyed, and he has a weapon in his hands or on his back.
    covered: bool,
    dyed: bool,
    armed: bool,
    /// What he drives: its number, and its make.
    vehicle: Option<(u32, &'static str)>,
}

impl Description {
    /// Whether somebody who looks like this is the one who was described: by what he drives if
    /// he drove, and else by his clothes, his face and his gun.
    pub fn matches(self, other: Self) -> bool {
        if self.vehicle.is_some() || other.vehicle.is_some() {
            return self.vehicle == other.vehicle;
        }
        self.outfit == other.outfit && self.covered == other.covered && self.armed == other.armed && (self.covered || self.dyed == other.dyed)
    }
}

/// Somebody is about to call the police, or on the phone to them: who, in how many seconds they
/// begin, how many the call still takes after that, and what they tell.
struct Call {
    caller: u32,
    waits: f32,
    left: f32,
    tells: Report,
}

/// Somebody films what happened: who, where, what, and for how many seconds.
struct Video {
    witness: u32,
    at: Vec3,
    what: Incident,
    age: f32,
}

/// Something to do for somebody: what it is called, where, which of the four it is, and how
/// many seconds are left for it.
struct Job {
    name: &'static str,
    goal: Vec2,
    kind: u32,
    left: f32,
}

#[derive(Default)]
pub(super) struct Watch {
    /// How he looks right now.
    pub(super) current: Description,
    call: Option<Call>,
    /// Cars that he has taken, and that their owners have reported so many seconds after they have
    /// given up running after them, unless somebody else has done that.
    missing: Vec<(f32, Report)>,
    /// What the police have yet to hear of.
    reports: Vec<Report>,
    /// They are after him, and `law.rs` tells their officers what to do.
    pub(super) wanted: bool,
    video: Option<Video>,
    /// Somebody was hit by a car: who, where, whether it was his, and whether it was so fast that
    /// hardly anybody gets up after that.
    pending: Option<(u32, Vec2, bool, bool)>,
    /// Seconds until the police look around again, and until two people quarrel again.
    patrol: f32,
    pub(super) argument: f32,
    /// How often in a row he was seen inside the gate of the airport, and with a gun in his hands.
    gate: f32,
    wary: f32,
    job: Option<Job>,
    /// The job that he has just done, and which of the four he has done so far. And what he has to say
    /// about it, as his lines for that are called.
    reward: Option<&'static str>,
    finished: [bool; 4],
    remark: Option<&'static str>,
}

impl Watch {
    /// Whether somebody is on the phone to the police because of him.
    pub(super) fn is_called(&self) -> bool {
        self.call.as_ref().is_some_and(|it| it.waits <= 0.0) || self.missing.iter().any(|it| it.0 < CALLS)
    }

    /// Somebody has got their car back, or cannot tell anybody any more.
    pub(super) fn keeps_quiet(&mut self, owner: u32) {
        self.missing.retain(|it| it.1.whom != owner);
    }

    /// What he has taken on for somebody, and how many seconds are left for it.
    pub(super) fn lead(&self) -> Option<String> {
        let job = self.job.as_ref()?;
        Some(format!("{}   {:.0}s", job.name, job.left.ceil()))
    }
}

/// Whether somebody sees a place that is not further away than that: nothing firm stands
/// between, and it is not behind their back unless it is close.
pub(super) fn sees(around: &Surroundings, it: &Passerby, at: Vec3, range: f32) -> bool {
    let to = at - it.at();
    if it.down.is_some() || it.gone || to.length() > range || to.y.abs() > 4.0 {
        return false;
    }
    if to.length() > 4.0 && way_of(it.steering.heading).dot(to.normalize_or_zero()) < -0.18 {
        return false;
    }
    clear_between(around, it.at() + Vec3::Y * 1.5, at + Vec3::Y * 1.2)
}

impl Streets {
    /// What the police have heard of him since the last time.
    pub(crate) fn reports(&mut self) -> Vec<Report> {
        std::mem::take(&mut self.watch.reports)
    }

    /// How he looks right now, for them.
    pub(crate) fn described(&self) -> Description {
        self.watch.current
    }

    /// How the player looks right now: which of his outfits he wears, whether his face is covered, what he
    /// drives, whether his hair is dyed, and whether one sees a weapon on him.
    pub(crate) fn describe(&mut self, outfit: usize, covered: bool, vehicle: Option<(u32, &'static str)>, dyed: bool, armed: bool) {
        self.watch.current = Description { outfit, covered, vehicle, dyed, armed };
    }

    /// A car has hit somebody there: `own` if it was the player's, and `hard` if hardly anybody gets
    /// up after that.
    pub(super) fn hit_report(&mut self, number: u32, place: Vec2, own: bool, hard: bool) {
        self.watch.pending = Some((number, place, own, hard));
    }

    /// The job that he has just done, once.
    pub(crate) fn reward(&mut self) -> Option<&'static str> {
        self.watch.reward.take()
    }

    /// Somebody has given him a parcel for the docks.
    pub(crate) fn has_parcel(&self) -> bool {
        self.watch.job.as_ref().is_some_and(|it| it.kind == 0)
    }

    /// Where the job that he has taken on is to be done, and what it is called.
    pub(crate) fn lead_pin(&self) -> Option<(Vec2, &'static str)> {
        self.watch.job.as_ref().map(|it| (it.goal, it.name))
    }

    /// The picture that somebody who films it takes, once they have held their phone up for a
    /// moment and still see the place.
    pub(crate) fn footage(&mut self, around: &Surroundings) -> Option<Shot> {
        let video = self.watch.video.as_ref()?;
        if video.age < 0.72 {
            return None;
        }
        let witness = self.people.iter().find(|it| it.number == video.witness && it.down.is_none() && it.contact.film > 0.0)?;
        let eye = witness.at() + Vec3::Y * 1.55;
        let target = video.at + Vec3::Y * 0.95;
        if !sees(around, witness, video.at, 28.0) {
            return None;
        }
        let shot = Shot {
            eye: eye + 0.55 * (target - eye).normalize_or(Vec3::Z),
            target,
            fov: 0.8,
            subject: Subject::Incident(video.what, self.day.raining),
            woman: witness.woman,
            person: self.looks[witness.figure.look].person,
        };
        self.watch.video = None;
        Some(shot)
    }

    /// Something has happened there to somebody with that number. Whoever sees it looks, an
    /// officer among them knows at once, one of the others calls the police if it is bad
    /// enough, and one films it.
    pub(super) fn record(&mut self, around: &Surroundings, what: Incident, number: u32, at: Vec3, player: &Player) {
        self.record_as(around, what, number, at, player, what.weighs(player));
    }

    /// The same for something that is as bad as `weighs`.
    pub(super) fn record_as(&mut self, around: &Surroundings, what: Incident, number: u32, at: Vec3, player: &Player, weighs: f32) {
        // Whoever has done something to an officer has done that in front of the police.
        let officer = self.people.iter().any(|it| it.number == number && it.contact.officer) || self.is_seated_officer(number);
        let mut known = weighs > 0.0 && officer;
        let weighs = match what {
            Incident::Fight if known => FORBIDDEN[0],
            Incident::Collision if known => FORBIDDEN[1],
            Incident::Theft if known => FORBIDDEN[2],
            Incident::Shooting if known => FORBIDDEN[3],
            _ => weighs,
        };
        let grave = weighs > 0.0;
        let mut reporters = Vec::new();
        for (index, it) in self.people.iter_mut().enumerate() {
            let own = it.number == number && what != Incident::Theft;
            if own || it.contact.hostile() || it.contact.quarrel.is_some() || !sees(around, it, at, SEES) {
                continue;
            }
            let distance = at.distance(it.at());
            it.happened = at.xz();
            it.startled = (at + Vec3::Y, 4.0);
            if grave && !sees(around, it, player.feet, KNOWS_HIM) {
                continue;
            }
            if it.contact.officer {
                known |= grave;
            } else if it.flees <= 0.0 {
                // Those with a heart call, and those close by first.
                reporters.push((index, it.mind.nature.heart - distance * 0.015, distance));
            }
        }
        reporters.sort_by(|a, b| b.1.total_cmp(&a.1));
        let tells = Report { weighs, whom: number, at: at.xz(), who: self.watch.current, seen: known };
        if what == Incident::Theft && !known {
            let waits = self.luck.between(HESITATES[0], HESITATES[1]);
            self.watch.missing.push((waits + CALLS, tells));
        }
        if known {
            self.watch.reports.push(tells);
        } else if grave && let Some(&(index, ..)) = reporters.first() {
            match &mut self.watch.call {
                // Something worse has happened before anybody has called: they tell that instead.
                Some(call) if call.waits > 0.0 && weighs > call.tells.weighs => call.tells = tells,
                Some(_) => {}
                None => {
                    let waits = self.luck.between(HESITATES[0], HESITATES[1]);
                    self.watch.call = Some(Call { caller: self.people[index].number, waits, left: CALLS, tells });
                }
            }
        }
        // Whoever cares least films it, from not too close.
        if self.watch.video.is_none()
            && let Some(&(index, ..)) = reporters.iter().rev().find(|it| it.2 > 2.2 && it.2 < 19.0)
        {
            let witness = &mut self.people[index];
            (witness.contact.film, witness.thinks) = (FILMS, 0.0);
            self.watch.video = Some(Video { witness: witness.number, at, what, age: 0.0 });
        }
    }

    /// Lets calls come through, guards mind the airport, and now and then two people quarrel. If he is
    /// not `free` nothing comes of what he does.
    pub(super) fn street_events(&mut self, around: &Surroundings, player: &Player, view: &View, free: bool, seconds: f32) {
        if self.stay_away {
            (self.watch.call, self.watch.video) = (None, None);
            return;
        }
        if let Some((number, place, own, hard)) = self.watch.pending.take() {
            let at = vec3(place.x, around.land.ground(place), place.y);
            let mut seen = *player;
            if !own {
                seen.car = None;
            }
            let weighs = if hard { 2.0 } else { 1.0 } * Incident::Collision.weighs(&seen);
            self.record_as(around, Incident::Collision, number, at, &seen, weighs);
        }
        if let Some(video) = &mut self.watch.video {
            video.age += seconds;
            if video.age > FILMS {
                self.watch.video = None;
            }
        }
        if let Some(call) = &mut self.watch.call {
            // Whoever is not there any more, since he has gone away, calls all the same.
            let caller = self.people.iter_mut().find(|it| it.number == call.caller);
            let stopped = caller.as_ref().is_some_and(|it| it.down.is_some() || it.contact.hostile());
            if call.waits > 0.0 {
                call.waits -= seconds;
                if call.waits <= 0.0
                    && !stopped
                    && let Some(it) = caller
                {
                    (it.contact.phone, it.thinks) = (4.5, 0.0);
                }
            } else {
                call.left -= seconds;
            }
            if stopped {
                // They never got to the end of it.
                self.watch.call = None;
            } else if call.left <= 0.0 {
                let whom = call.tells.whom;
                self.watch.reports.push(call.tells);
                self.watch.call = None;
                self.watch.keeps_quiet(whom);
            }
        }
        for (left, tells) in std::mem::take(&mut self.watch.missing) {
            // Whoever is not there any more has gone to call them.
            let owner = self.people.iter().find(|it| it.number == tells.whom);
            let busy = owner.is_some_and(|it| it.down.is_some() || it.contact.busy() || matches!(it.mind.deed(), Some(Deed::Chases { .. } | Deed::Pants)));
            if owner.is_some_and(Passerby::is_down_for_good) {
                continue;
            }
            let left = if busy { left.max(CALLS) } else { left - seconds };
            if left > 0.0 {
                self.watch.missing.push((left, tells));
            } else {
                self.watch.reports.push(tells);
            }
        }
        self.watch.patrol -= seconds;
        self.watch.argument -= seconds;
        if free && self.watch.patrol <= 0.0 {
            self.watch.patrol = 1.0;
            self.patrol(around, player, view);
        }
        if free {
            self.go_on_with_job(player, seconds);
        }
        if self.watch.argument <= 0.0 && !self.watch.wanted && self.encounter.focus.is_none() {
            self.watch.argument = 7.0;
            // Two who stand close to each other, and have nothing else to do.
            let free = |it: &Passerby| !it.contact.busy() && !it.heed.talks() && it.down.is_none() && !it.contact.officer;
            let pair = self.people.iter().enumerate().find_map(|(first, a)| {
                if a.at().distance(player.feet) > 24.0 || !free(a) {
                    return None;
                }
                let fits = |b: &Passerby| free(b) && (1.0..3.2).contains(&a.at().distance(b.at())) && encounter::clear(around, a.at(), b.at());
                self.people.iter().enumerate().skip(first + 1).find(|it| fits(it.1)).map(|(second, _)| (first, second))
            });
            if let Some((first, second)) = pair {
                self.watch.argument = self.luck.between(42.0, 95.0);
                let (one, two) = (self.people[first].at(), self.people[second].at());
                self.people[first].contact.quarrel = Some((two.xz(), 6.0, Doing::Scold));
                self.people[second].contact.quarrel = Some((one.xz(), 6.5, Doing::Shrug));
                // One has run into the other, who does not take that from anybody.
                self.people[first].mind.say(Cue::Shoved);
                self.people[second].replies = Some((Cue::Dares, 1.7));
                self.people[first].replies = Some((Cue::Scolds, 4.0));
                self.record(around, Incident::Argument, 0, one.lerp(two, 0.5), player);
            }
        }
    }

    /// Nobody is about to call the police or to film him any more, and they have heard of nothing.
    pub(crate) fn forget_him(&mut self) {
        (self.watch.call, self.watch.video) = (None, None);
        self.watch.missing.clear();
        self.watch.reports.clear();
    }

    /// Once a second: a guard comes to the gate of the airport, and minds who is inside of it, and a
    /// gun.
    fn patrol(&mut self, around: &Surroundings, player: &Player, view: &View) {
        let here = player.feet.xz();
        let gate = around.land.settled.lots.iter().find(|it| it.kind == BuildingKind::Airport && it.front.distance(here) < it.width.max(60.0));
        let restricted = gate.is_some_and(|it| {
            let to = here - it.front;
            (5.0..it.depth).contains(&to.dot(it.into)) && to.dot(right_of(it.into)).abs() < it.width * 0.5
        });
        let guarded = self.people.iter().any(|it| it.contact.officer && it.down.is_none());
        if gate.is_some()
            && !guarded
            && let Some(index) = self.looks.iter().position(|it| it.cast.as_deref() == Some("guard"))
        {
            // Where nobody sees them come.
            for step in 0..24 {
                let place = here + Vec2::from_angle(step as f32 * 2.4) * (12.0 + step as f32 * 0.7);
                let Some(spot) = self.spot(around, place, false) else { continue };
                if visible(around, view, vec3(spot.place.x, spot.level + 1.3, spot.place.y)) {
                    continue;
                }
                self.appear(around, spot, (index, self.looks[index].own), false);
                if let Some(it) = self.people.last_mut() {
                    it.contact.officer = true;
                }
                break;
            }
        }
        if self.watch.wanted {
            return;
        }
        let mut observer = None;
        for it in self.people.iter_mut().filter(|it| it.contact.officer && it.down.is_none()) {
            it.contact.order = gate.map(|it| Order::Searches(it.front));
            if restricted && sees(around, it, player.feet, 28.0) {
                observer.get_or_insert(it.number);
            }
        }
        let contraband = self.watch.current.armed || self.watch.job.as_ref().is_some_and(|it| it.kind == 0);
        let wary = |it: &&mut Passerby| (it.contact.order.is_some() || !it.contact.busy()) && sees(around, it, player.feet, 9.0);
        if self.watch.current.armed
            && let Some(it) = self.people.iter_mut().find(wary)
        {
            (it.stares, it.happened) = (2.0, here);
            it.mind.feels.fear = it.mind.feels.fear.max(0.18);
            if self.watch.wary == 0.0 {
                it.tells(&[Cue::Gun], Doing::Shrug, &mut self.voices);
            }
            self.watch.wary += 1.0;
            if self.watch.wary == 6.0 {
                self.record(around, Incident::Trespass, 0, player.feet, player);
            }
        } else {
            self.watch.wary = 0.0;
        }
        if let Some(it) = observer.and_then(|number| self.people.iter_mut().find(|it| it.number == number)) {
            if self.watch.gate == 0.0 {
                it.says(&[Cue::Restricted], &mut self.voices);
            }
            self.watch.gate += 1.0;
            if self.watch.gate > if contraband { 1.0 } else { 4.0 } {
                self.record(around, Incident::Trespass, 0, player.feet, player);
            }
        } else {
            self.watch.gate = 0.0;
        }
    }

    /// Whether somebody would tell him of work if he asked: they have talked, he has none, and theirs is
    /// not done yet.
    pub(super) fn knows_of_work(&self, it: &Passerby) -> bool {
        self.watch.job.is_none() && !self.watch.finished[it.number as usize % 4] && it.contact.greeted >= 2 && !it.contact.officer
    }

    /// Counts down the job that he has taken on, and pays it once he is where it is to be done in the
    /// way that it asks for.
    fn go_on_with_job(&mut self, player: &Player, seconds: f32) {
        let Some(job) = &mut self.watch.job else { return };
        job.left -= seconds;
        let rides_stolen = self.taken.is_some() && self.people.iter().any(|it| it.owns == player.car && player.car.is_some());
        let arrived = player.feet.xz().distance(job.goal) < REACHED
            && match job.kind {
                1 => rides_stolen,
                2 => player.car.is_some(),
                _ => player.on_foot,
            };
        if job.left <= 0.0 {
            (self.watch.job, self.watch.remark) = (None, Some("late"));
        } else if arrived {
            (self.watch.reward, self.watch.remark) = (Some(job.name), Some("paid"));
            self.watch.finished[job.kind as usize] = true;
            self.watch.job = None;
        }
    }

    /// What he has to say to himself, once.
    pub(crate) fn remark(&mut self) -> Option<&'static str> {
        self.watch.remark.take()
    }

    /// He has a job, and so many seconds are left for it.
    #[cfg(test)]
    pub(crate) fn has_job(&mut self, left: f32) {
        self.watch.job = Some(Job { name: "Beat the clock in a vehicle", goal: Vec2::splat(1.0e4), kind: 2, left });
    }

    /// He has asked somebody with whom he has talked for work. They mark it on his map if there is any.
    pub(crate) fn asks_for_work(&mut self, around: &Surroundings, feet: Vec3, number: u32) {
        let Some(index) = self.people.iter().position(|it| it.number == number && self.knows_of_work(it)) else { return };
        let (here, kind) = (feet.xz(), number % 4);
        use BuildingKind::*;
        let name = ["Deliver parcel to docks on foot", "Bring a stolen vehicle to the lot", "Beat the clock in a vehicle", "Find the waterfront stash on foot"][kind as usize];
        let fits = |lot: BuildingKind| match kind {
            0 => matches!(lot, Harbour | Slipway),
            1 => matches!(lot, Parking | GasStation | Rental),
            2 => matches!(lot, Square | Cinema | Monument | GasStation),
            _ => matches!(lot, Slipway | Harbour),
        };
        // The closest such place that is not right here.
        let places = around.land.settled.lots.iter().filter(|it| fits(it.kind)).map(|it| it.front - it.into * it.verge);
        let goal = places.filter(|it| it.distance(here) > 55.0).min_by(|a, b| a.distance_squared(here).total_cmp(&b.distance_squared(here)));
        self.watch.job = goal.map(|goal| {
            let left = if kind == 2 { 32.0 + goal.distance(here) / 9.0 } else { 180.0 + goal.distance(here) / 3.0 };
            Job { name, goal, kind, left }
        });
        let lasts = self.people[index].tells(&[if goal.is_some() { Cue::Job } else { Cue::Busy }], Doing::Talk, &mut self.voices);
        self.listens_to(number, lasts);
    }
}
