//! The times between two scenes, when the player has Rafael: what he has to do then, one step after
//! the other, what is said on the way, and what he can do where he is.

use glam::{Vec2, Vec3, Vec3Swizzles, vec3};

use super::course::{Beat, Course};
use super::place::Place;
use super::script::{Cue, Day, Deed, Errand, Load, Meeting, Number, Step};
use super::{BARS, Marks, Now, Part, Pin, Story, What, approach, day, garage};
use crate::Play;
use crate::person::{RUN, WALK};
use crate::phone::App;
use crate::purse::written;

/// Seconds that something to do stays on the screen, and that he is told that he has slept.
const READS: f32 = 11.0;
const SLEPT: f32 = 6.0;
/// How close one has to come, if the script says nothing else: to where a way ends, to somebody
/// behind a counter, to the middle of something that they rent, to where one waits for a ride, and
/// to a bed.
const ARRIVES: f32 = 16.0;
/// So close to things he takes one of them, or puts down the one that he has, in metres. Where he
/// holds it, in front of him, and where it lies if it falls. And for so many seconds the screen says
/// that it fell.
const TAKES: f32 = 1.7;
const HELD: &str = "rafael 0 0.86 0.37";
const FELL: &str = "rafael 0.1 0.02 0.6";
const SORRY: f32 = 4.0;
const TALKS: f32 = 2.4;
const LOOKS_AT: f32 = 1.45;
const CALLS: f32 = 3.5;
const LIES_DOWN: f32 = 1.9;
/// Whoever waits for him comes so far away from him, in metres, where he can't see it, or so far
/// that he hardly could. They talk to him once he is so close and no faster than that, until he is
/// so far away again, and are gone after that.
const COMES: [f32; 2] = [26.0, 110.0];
const UNSEEN: f32 = 75.0;
const GREETS: (f32, f32) = (11.5, 2.0);
const HEARS: f32 = 30.0;
const GONE: f32 = 90.0;

#[derive(Default)]
pub struct Roaming {
    pub since: f32,
    /// Metres that he has come, and where he was a moment ago.
    driven: f32,
    before: Option<Vec3>,
    /// Which of the talks comes next, and the one that is going on.
    pub next: usize,
    pub talk: Option<Course>,
    /// Who waits for him somewhere, for which of the talks, and where.
    waits: Option<(usize, String, Vec3)>,
    /// What he has to do now, seconds since then, and since one has been told so.
    step: usize,
    stands: f32,
    told: f32,
    /// What he had earned for it as one was told so.
    earned: i64,
    /// He has just slept, until that hour.
    woke: Option<f32>,
    /// How many things he has carried to where they belong, how many fell on the way, whether he
    /// has one in his hands, and seconds for which the screen still says that one fell.
    carried: usize,
    fallen: usize,
    holds: bool,
    sorry: f32,
}

impl Roaming {
    /// It begins, perhaps because he has woken up at that hour.
    pub fn begin(woke: Option<f32>) -> Self {
        Self { woke, ..Self::default() }
    }
}

impl Story {
    /// The player has him. Whatever is written for this time happens on the way.
    pub(super) fn roam(&mut self, mut roaming: Roaming, skips: bool, play: &mut Play, seconds: f32) {
        let Some(errand) = self.film.errand(self.part.id()).cloned() else { return };
        roaming.since += seconds;
        self.screen.dark = approach(self.screen.dark, 0.0, seconds / 0.8);
        self.screen.bars = approach(self.screen.bars, 0.0, seconds / BARS);
        (self.screen.dissolve, self.screen.sharp, self.screen.framed) = (0.0, None, false);
        let title = errand.title.as_ref().filter(|_| roaming.woke.is_none());
        self.screen.title = title.and_then(|it| Some((it.clone(), it.since(roaming.since)?)));
        (self.screen.stops, self.screen.clear) = (0.0, 0.0);
        self.shine(&errand, roaming.since, seconds);
        let place = play.focus().0;
        roaming.driven += roaming.before.map_or(0.0, |it| it.distance(place)).min(5.0);
        roaming.before = Some(place);
        self.wait_for_him(&errand, &mut roaming, play);
        let left = errand.steps.get(roaming.step).and_then(|it| self.place_of(it)).map(|it| it.distance(place.xz()));
        let due = self.talks(&errand, &mut roaming, left, skips, play, seconds);
        let beats: Vec<_> = errand.talks.iter().map(|it| (it.does.clone(), it.sounds.clone(), it.phone.clone())).collect();
        // A talk counts its own beats from nothing.
        let number = roaming.next.saturating_sub(1);
        self.run(due.map(|it| it.into_iter().map(|it| (number + it.0, it.1)).collect()), &beats, play);
        let over = self.takes_steps(&errand, &mut roaming, left, play, seconds);
        self.now = Now::Plays(roaming);
        self.move_set(play, seconds);
        self.offer(&errand, play);
        if over && matches!(self.now, Now::Plays(_)) {
            play.pocket.counts = None;
            self.end(self.part.next());
        }
    }

    /// The sun goes its way, or stands where it does at this hour.
    fn shine(&mut self, errand: &Errand, since: f32, seconds: f32) {
        if let (Some(Day { pace, until, .. }), Some(hour)) = (errand.day, &mut self.hour) {
            let later = *hour + pace * seconds / 60.0;
            *hour = until.map_or(later.rem_euclid(24.0), |it| later.min(it.max(*hour)));
            self.sun = day::sun(*hour);
        } else if let Some(sun) = errand.sun {
            let share = if errand.lasts > 0.0 { (since / errand.lasts).min(1.0) } else { 0.0 };
            self.sun = sun.lerp(errand.sun_to.unwrap_or(sun), share);
        }
    }

    /// What he has to do is on the screen for a while, and once it is done comes the next step.
    /// Returns whether that was the last one.
    fn takes_steps(&mut self, errand: &Errand, roaming: &mut Roaming, left: Option<f32>, play: &mut Play, seconds: f32) -> bool {
        self.screen.goal = None;
        let Some(step) = errand.steps.get(roaming.step) else { return false };
        if roaming.stands == 0.0 {
            for it in &step.writes {
                play.pocket.write(&it.from, None, &it.text);
            }
        }
        (roaming.stands, roaming.told) = (roaming.stands + seconds, roaming.told + seconds);
        let mut words = step.goal.clone();
        let mut done = step.earns.is_some() || step.to.is_some();
        if let Some(wants) = step.earns {
            let earned = play.pocket.earned_since();
            if earned != roaming.earned && earned < wants {
                // After every job one sees how far that is.
                (roaming.earned, roaming.told) = (earned, 0.0);
            }
            if earned > 0 {
                words = format!("{} of {} earned.", written(earned), written(wants));
            }
            done &= earned >= wants;
        }
        if let Some(load) = &step.carries {
            if let Some(said) = self.carry(load, roaming, play, seconds) {
                (words, roaming.told) = (said, roaming.told.clamp(1.2, READS - 1.2));
            }
            done = roaming.carried + roaming.fallen >= load.stacks.len() && !roaming.holds;
        }
        let near = left.is_none_or(|it| it < step.within.unwrap_or(ARRIVES));
        done &= near;
        let rusos = play.pocket.purse.rusos();
        let at_wheel = play.driving.is_some_and(|it| Some(play.cars[it].key) == self.garage.car());
        let lacks = near && (step.needs.is_some_and(|it| rusos < it) || step.drives && !at_wheel);
        if lacks && let Some(without) = &step.without {
            words = without.replace("{}", &written(rusos));
            roaming.told = roaming.told.clamp(1.2, READS - 1.2);
        }
        if roaming.woke.is_some() && roaming.since < SLEPT {
            words = "You have slept. Your game is saved.".into();
            roaming.told = roaming.since;
        }
        let ends = if roaming.woke.is_some() { SLEPT } else { READS };
        let seen = ((ends - roaming.told) / 0.6).min((roaming.told - 0.6) / 0.6).clamp(0.0, 1.0);
        self.screen.goal = (seen > 0.0 && !words.is_empty()).then_some((words, seen));
        // What is said comes first, and so does what he hands over.
        if !done || lacks || roaming.talk.is_some() || play.pocket.is_handing_over() {
            return false;
        }
        (roaming.step, roaming.stands, roaming.told) = (roaming.step + 1, 0.0, 0.0);
        roaming.step == errand.steps.len()
    }

    /// He takes one thing after the other where they stand, and puts each of them down where it
    /// belongs. What he runs or jumps with falls, and is lost. Returns what the screen says then.
    fn carry(&mut self, load: &Load, roaming: &mut Roaming, play: &mut Play, seconds: f32) -> Option<String> {
        let (from, to) = {
            let world = self.world(play);
            (load.from.now(&world)?.place, load.to.now(&world)?.place)
        };
        let feet = play.person.feet;
        let on_foot = play.driving.is_none() && !play.is_aboard() && !play.is_down();
        let (all, handled) = (load.stacks.len(), roaming.carried + roaming.fallen);
        let place = |text: &str| text.parse::<Place>().ok();
        // The one on top goes first.
        let who = format!("{}.{}", load.thing, all.saturating_sub(handled));
        roaming.sorry = (roaming.sorry - seconds).max(0.0);
        if roaming.holds {
            let hurries = play.person.pace > 0.5 * (WALK + RUN) || play.person.aloft > 0.25;
            if !on_foot || hurries {
                (roaming.holds, roaming.fallen, roaming.sorry) = (false, roaming.fallen + 1, SORRY);
                self.hear(&Deed { who, stand: place(FELL), ..Deed::default() }, play);
                play.pocket.purse.pay(&load.what, load.costs.min(play.pocket.purse.rusos()));
                self.band.sound(&Cue::simple(&format!("{}_2", load.heard), 0.0), Some(feet));
            } else if feet.distance(to) < TAKES {
                (roaming.holds, roaming.carried) = (false, roaming.carried + 1);
                self.hear(&Deed { who, stand: load.stacks.get(roaming.carried - 1).cloned(), ..Deed::default() }, play);
                self.band.sound(&Cue::simple(&format!("{}_1", load.heard), 0.0), Some(to));
            }
            if roaming.carried + roaming.fallen == all {
                play.pocket.purse.earn(&load.what, load.pays * roaming.carried as i64);
            }
        } else if on_foot && handled < all && feet.distance(from) < TAKES {
            roaming.holds = true;
            self.hear(&Deed { who, with: place(HELD), ..Deed::default() }, play);
        }
        play.carrying = roaming.holds;
        if roaming.sorry > 0.0 {
            return Some(load.fallen.clone());
        }
        (roaming.carried + roaming.fallen > 0).then(|| load.counts.replace("{}", &roaming.carried.to_string()))
    }

    /// Somebody comes to where he has to go, before he can see that.
    fn wait_for_him(&mut self, errand: &Errand, roaming: &mut Roaming, play: &mut Play) {
        let place = play.focus().0;
        if let Some((number, who, _)) = roaming.waits.take_if(|it| it.2.distance(place) > GONE && roaming.next > it.0) {
            debug_assert!(number < roaming.next);
            self.set.hear(&Deed { who, away: true, ..Deed::default() }, super::Where::default(), &self.film.moods, play);
            self.garage.take_back(play);
        }
        let Some(Meeting { who, at, act, scooter }) = errand.talks.get(roaming.next).and_then(|it| it.meets.as_ref()) else { return };
        if roaming.waits.is_some() {
            return;
        }
        let world = self.world(play);
        // Further on than where he stops, whichever way he comes from: there he sees them.
        let sides = [1.0, -1.0].map(|side| {
            let on = |it: &Place| Place { by: it.by * vec3(side, 1.0, 1.0), ..it.clone() };
            Some((on(at), on(at).now(&world)?, scooter.as_ref().and_then(|it| on(it).now(&world))))
        });
        let away = |it: &(Place, super::place::Frame, Option<super::place::Frame>)| it.1.place.distance(place);
        let further = sides.into_iter().flatten().max_by(|a, b| away(a).total_cmp(&away(b)));
        let Some((at, there, ridden)) = further else { return };
        let away = there.place.distance(place);
        if !(COMES[0]..=COMES[1]).contains(&away) || !play.around.is_ready(there.place) {
            return;
        }
        let fits = [Some(there), ridden].into_iter().flatten().all(|it| crate::crowd::free(&play.around, it.place.xz(), it.place.y));
        if !fits || away < UNSEEN && crate::crowd::visible(&play.around, &play.view(), there.place + 1.2 * Vec3::Y) {
            return;
        }
        let looks: Option<Place> = "rafael.head".parse().ok();
        let deed = Deed { who: who.clone(), stand: Some(at), act: act.clone(), gaze: looks, ..Deed::default() };
        self.hear(&deed, play);
        if let Some(frame) = ridden {
            self.garage.lend(frame, play);
        }
        roaming.waits = Some((roaming.next, who.clone(), there.place));
    }

    /// Begins what is said on the way, and goes on with it.
    fn talks(&mut self, errand: &Errand, roaming: &mut Roaming, left: Option<f32>, skips: bool, play: &mut Play, seconds: f32) -> [Vec<(usize, usize)>; 3] {
        let (place, velocity) = play.focus();
        let away = |waits: &Option<(usize, String, Vec3)>| waits.as_ref().map_or(f32::MAX, |it| it.2.distance(place));
        if let Some(talk) = &mut roaming.talk {
            let due = talk.go_on(seconds);
            let told = &errand.talks[roaming.next - 1];
            let leaves = told.meets.is_some() && away(&roaming.waits) > HEARS;
            if talk.is_over() || skips || leaves {
                roaming.talk = None;
                self.band.stop();
                self.screen.phone = None;
                for Number { name, about } in &told.knows {
                    if play.pocket.meets(name, about) {
                        play.pocket.note(App::Contacts, format!("{name} is in your contacts now."));
                    }
                }
            }
            return due;
        }
        let Some(talk) = errand.talks.get(roaming.next) else { return Default::default() };
        let far = talk.driven.is_none_or(|it| roaming.driven >= it);
        let close = talk.left.is_none_or(|it| left.is_some_and(|left| left <= it));
        let slow = velocity.length() < GREETS.1;
        let meets = talk.meets.is_none() || slow && !play.is_down() && away(&roaming.waits) < GREETS.0;
        if !far || !close || !meets {
            return Default::default();
        }
        roaming.next += 1;
        talk.music.iter().for_each(|it| self.band.play(it, 0.0));
        let mut course = Course::of([Beat::from(talk)].into_iter(), &self.lines, &self.names);
        let due = course.go_on(0.0);
        roaming.talk = Some(course);
        due
    }

    /// Where a step leads him.
    fn place_of(&self, step: &Step) -> Option<Vec2> {
        Some(step.to.as_ref()?.now(&Marks(&self.marks))?.place.xz())
    }

    /// What he has to do right now.
    fn step(&self) -> Option<&Step> {
        let Now::Plays(roaming) = &self.now else { return None };
        self.film.errand(self.part.id())?.steps.get(roaming.step)
    }

    /// What one can do where he is, and what the map shows.
    fn offer(&mut self, errand: &Errand, play: &mut Play) {
        let near = |name: &str, reach: f32| {
            let mark = self.marks.get(name)?.place;
            (mark.distance(play.person.feet) < reach && play.driving.is_none()).then_some(())
        };
        let pin = |mark: &str, what: What, name: &str| self.marks.get(mark).map(|it| Pin { place: it.place.xz(), what, name: name.into() });
        let goal = self.step().and_then(|it| Some(Pin { place: self.place_of(it)?, what: What::Goal, name: it.name.clone() }));
        self.screen.pins = goal.into_iter().collect();
        (self.screen.rides, self.screen.sleeps) = (false, false);
        let asks = std::mem::take(&mut play.asks);
        if self.part == Part::ToMerak && !self.rented {
            self.screen.pins.extend(pin("airport.rental", What::Scooters, "Nyoman Rental"));
            self.screen.pins.extend(pin("airport.pickup", What::RydeGo, "RydeGo pick-up"));
            self.screen.rides = near("airport.pickup", CALLS).is_some();
            // Whoever goes up to one of his scooters is seen at once.
            let looks_at = |it: usize| near(&format!("airport.scooter.{it}"), LOOKS_AT).is_some();
            if asks || near("airport.nyoman", TALKS).is_some() || (1..=garage::SCOOTERS).any(looks_at) {
                let (purse, scooter) = (&play.pocket.purse, self.costs(Part::Rental));
                if purse.has(scooter) {
                    self.rented = true;
                    return self.end(Part::Rental);
                }
                let costs = format!("A scooter costs {} a day. You have {}: RydeGo Driver on your phone has work.", written(scooter), written(purse.rusos()));
                self.screen.goal = Some((costs, 1.0));
            }
        }
        if let (Some(bed), Some(hour)) = (&errand.bed, self.hour) {
            let bed = bed.now(&Marks(&self.marks)).map(|it| it.place);
            if play.driving.is_none() && !play.is_down() && bed.is_some_and(|it| it.distance(play.person.feet) < LIES_DOWN) {
                self.screen.sleeps = true;
                if asks {
                    self.wakes = Some(day::wakes(hour));
                    self.end(self.part);
                }
            }
        }
    }

    /// Whose numbers he has by now, in the order in which he got them.
    pub(super) fn numbers(&self) -> Vec<Number> {
        let past = Part::all().filter(|it| *it <= self.part).filter_map(|it| Some((it, self.film.errand(it.id())?)));
        let of = |(part, errand): (Part, &Errand)| {
            let talks = errand.talks.iter().filter(move |_| part < self.part).flat_map(|it| &it.knows);
            errand.knows.iter().chain(talks).cloned().collect::<Vec<_>>()
        };
        past.flat_map(of).collect()
    }

    /// What he pays in the scene of this part, in rusos, or of any other.
    pub fn owes(&self) -> i64 {
        self.costs(self.part)
    }

    fn costs(&self, part: Part) -> i64 {
        self.film.scene(part.id()).map_or(0, |it| it.pays.iter().map(|it| it.rusos).sum())
    }

    /// What the player has to do right now.
    pub fn goal(&self) -> Option<&str> {
        self.step().map(|it| it.goal.as_str()).filter(|it| !it.is_empty())
    }

    /// The weather is what it always is, and not what a scene needs.
    pub fn has_weather(&self) -> bool {
        matches!(self.now, Now::Plays(_)) && self.film.errand(self.part.id()).is_some_and(|it| it.weather)
    }

    /// How many hours of the game go by in a minute, where its day goes by the clock.
    pub fn pace(&self) -> Option<f32> {
        self.film.errand(self.part.id()).and_then(|it| it.day).map(|it| it.pace)
    }

    /// The player orders a ride. Returns whether the story shows it.
    pub fn takes_ride(&mut self, bike: bool) -> bool {
        let takes = self.screen.rides;
        if takes {
            self.end(if bike { Part::Bike } else { Part::Car });
        }
        takes
    }

    /// He is where the player had to bring him, for looking at the film without playing it. That
    /// is how he gets to Merak.
    pub fn arrives(&mut self, by: Part) {
        if matches!(self.now, Now::Plays(_)) {
            let asks = self.part == Part::ToMerak && !self.rented;
            self.rented |= asks && by == Part::Rental;
            self.end(if asks { by } else { self.part.next() });
        }
    }
}
