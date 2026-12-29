//! The times between two scenes, when the player has Rafael: what he has to do then, one step after
//! the other, what is said on the way, and what he can do where he is.

use glam::{Vec2, Vec3, Vec3Swizzles, vec3};

use super::course::{Beat, Course};
use super::place::{Base, Place};
use super::script::{Cue, Day, Deed, Errand, Fragile, Load, Meeting, Number, Posts, Pulls, Step};
use super::{BARS, Marks, Now, Part, Pin, Story, What, approach, garage};
use crate::Play;
use crate::day::Clock;
use crate::math::way_of;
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
/// What he drives breaks if the speed of what he sits on changes by more than so many metres a
/// second at once, and faster than by so many in a second: no brake does that, only a kerb, a
/// wall or another car. Seconds until the next knock counts.
const KNOCK: (f32, f32) = (1.8, 30.0);
const CALMS: f32 = 2.0;
/// A wall that he can put something up on is no further than this ahead of where the script
/// has him stand for it, in metres, and he sees where it is from so far away. Without a wall it
/// hangs so far ahead, in the air. So high above his feet is its middle, and so close to it he
/// has to come.
const WALL: f32 = 9.0;
const LOOKS_FOR: f32 = 45.0;
const NO_WALL: f32 = 1.2;
const HANGS: f32 = 1.45;
const POSTS: f32 = 1.4;
/// So far from a wall he stands while he puts something up on it, and so close he has to be to
/// what he pulls at.
const BRUSHES: f32 = 0.62;
const PULLS: f32 = 1.0;
/// Seconds after the last pull until that has done what it does.
const RUNS: f32 = 2.2;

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
    /// He has just slept, until then.
    woke: Option<Clock>,
    /// How many things he has carried to where they belong, how many fell on the way, whether he
    /// has one in his hands, and seconds for which the screen still says that one fell.
    carried: usize,
    fallen: usize,
    holds: bool,
    sorry: f32,
    /// How fast he drove a moment ago, how many knocks there were, seconds since the last one,
    /// and whether he lay on the ground then.
    rode: Option<Vec3>,
    knocks: usize,
    calm: f32,
    down: bool,
    /// Where the walls are that he has seen so far, and at which of them something hangs.
    walls: Vec<Option<Vec3>>,
    posted: Vec<usize>,
    /// How often he has pulled, seconds since then, and seconds for which the screen still says
    /// that he pulled too early.
    pulled: usize,
    rested: f32,
    early: f32,
}

impl Roaming {
    /// It begins, perhaps because he has woken up then.
    pub fn begin(woke: Option<Clock>) -> Self {
        Self { woke, ..Self::default() }
    }
}

impl Story {
    /// The player has him. Whatever is written for this time happens on the way.
    pub(super) fn roam(&mut self, mut roaming: Roaming, skips: bool, play: &mut Play, seconds: f32) {
        let Some(errand) = self.film.errand(self.part.id()).cloned() else { return };
        roaming.since += seconds;
        let asks = std::mem::take(&mut play.asks);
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
        if roaming.talk.is_some() {
            self.chat.breaks_off();
        }
        self.chat_on(seconds);
        let beats: Vec<_> = errand.talks.iter().map(|it| (it.does.clone(), it.sounds.clone(), it.phone.clone())).collect();
        // A talk counts its own beats from nothing.
        let number = roaming.next.saturating_sub(1);
        self.run(due.map(|it| it.into_iter().map(|it| (number + it.0, it.1)).collect()), &beats, play);
        let over = self.takes_steps(&errand, &mut roaming, (left, asks), play, seconds);
        self.now = Now::Plays(roaming);
        self.move_set(play, seconds);
        self.offer(&errand, asks, play);
        if over && matches!(self.now, Now::Plays(_)) {
            play.pocket.counts = None;
            self.end(self.part.next());
        }
    }

    /// The clock goes on and the sun with it, or the sun goes the way that the film has for it.
    fn shine(&mut self, errand: &Errand, since: f32, seconds: f32) {
        if let (Some(Day { until, .. }), Some(clock)) = (errand.day, &mut self.clock) {
            clock.go_on(seconds, until);
            self.sun = clock.sun_over();
        } else if let Some(sun) = errand.sun {
            let share = if errand.lasts > 0.0 { (since / errand.lasts).min(1.0) } else { 0.0 };
            self.sun = sun.lerp(errand.sun_to.unwrap_or(sun), share);
        }
    }

    /// What he has to do is on the screen for a while, and once it is done comes the next step.
    /// Returns whether that was the last one.
    fn takes_steps(&mut self, errand: &Errand, roaming: &mut Roaming, (left, asks): (Option<f32>, bool), play: &mut Play, seconds: f32) -> bool {
        (self.screen.goal, self.screen.acts) = (None, false);
        let Some(step) = errand.steps.get(roaming.step) else { return false };
        if roaming.stands == 0.0 {
            for it in &step.writes {
                play.pocket.write(&it.from, None, &it.text);
            }
            if step.holds.is_some() {
                self.hear(&Deed { who: "rafael".into(), holds: step.holds.clone(), ..Deed::default() }, play);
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
        let mut says = |said: Option<String>, roaming: &mut Roaming| {
            if let Some(said) = said {
                (words, roaming.told) = (said, roaming.told.clamp(1.2, READS - 1.2));
            }
        };
        if let Some(posts) = &step.posts {
            says(self.post(posts, roaming, play), roaming);
            done = roaming.posted.len() >= posts.walls.len();
        }
        if let Some(pulls) = &step.pulls {
            says(self.pull(pulls, roaming, asks, play, seconds), roaming);
            done = roaming.pulled >= pulls.times && roaming.rested > RUNS;
        }
        if let Some(fragile) = &step.fragile {
            says(self.shake(fragile, roaming, play, seconds), roaming);
        }
        let near = left.is_none_or(|it| it < step.within.unwrap_or(ARRIVES));
        done &= near;
        let rusos = play.pocket.purse.rusos();
        let at_wheel = play.driving.is_some_and(|it| Some(play.cars[it].key) == self.garage.car());
        let rides = play.driving.is_some_and(|it| Some(play.cars[it].key) == self.garage.lent());
        let lacks = near && (step.needs.is_some_and(|it| rusos < it) || step.drives && !at_wheel || step.rides && !rides);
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
            self.hear(&Deed { who, with: load.held.clone().or_else(|| place(HELD)), ..Deed::default() }, play);
        }
        play.carrying = roaming.holds;
        if roaming.sorry > 0.0 {
            return Some(load.fallen.clone());
        }
        (roaming.carried + roaming.fallen > 0).then(|| load.counts.replace("{}", &roaming.carried.to_string()))
    }

    /// What he drives must not be shaken. Returns what the screen says for a moment after a knock.
    fn shake(&mut self, fragile: &Fragile, roaming: &mut Roaming, play: &mut Play, seconds: f32) -> Option<String> {
        let (place, velocity) = play.focus();
        let drives = play.driving.is_some();
        roaming.calm += seconds;
        let jolt = roaming.rode.filter(|_| drives).map_or(0.0, |before| (velocity - before).length());
        roaming.rode = drives.then_some(velocity);
        let fell = play.is_down() && !roaming.down;
        roaming.down = play.is_down();
        let hard = jolt > KNOCK.0 && jolt > KNOCK.1 * seconds;
        if (hard || fell) && roaming.calm > CALMS {
            (roaming.calm, roaming.knocks) = (0.0, roaming.knocks + 1);
            play.pocket.purse.pay(&fragile.what, fragile.costs.min(play.pocket.purse.rusos()));
            self.band.sound(&Cue::simple(&fragile.heard, 0.0), Some(place));
        }
        (roaming.knocks > 0 && roaming.calm < SORRY).then(|| fragile.knocked.clone())
    }

    /// He walks up to walls, and at each of them something hangs from then on. Returns what the
    /// screen says then.
    fn post(&mut self, posts: &Posts, roaming: &mut Roaming, play: &mut Play) -> Option<String> {
        let stands: Vec<_> = {
            let world = self.world(play);
            posts.walls.iter().map(|it| it.now(&world)).collect()
        };
        let feet = play.person.feet;
        let on_foot = play.driving.is_none() && !play.is_aboard() && !play.is_down();
        roaming.walls.resize(stands.len(), None);
        for (index, stand) in stands.into_iter().enumerate() {
            let Some(stand) = stand.filter(|_| !roaming.posted.contains(&index)) else { continue };
            let (from, way) = (stand.place.with_y(feet.y + HANGS), way_of(stand.heading()));
            if roaming.walls[index].is_none() && stand.place.distance(feet) < LOOKS_FOR && play.around.is_ready(stand.place) {
                // Where the wall is one only knows once it is there.
                let at = from + way * (play.wall_ahead(from, way, WALL).unwrap_or(NO_WALL) - 0.006);
                roaming.walls[index] = Some(at);
                // From here on one sees where it belongs.
                let there = |at: Vec3| Some(Place { of: Base::World(at), by: Vec3::ZERO });
                self.hear(&Deed { who: format!("{}.ghost.{}", posts.thing, index + 1), stand: there(at), face: there(at - way), ..Deed::default() }, play);
            }
            let Some(at) = roaming.walls[index].filter(|it| on_foot && it.xz().distance(feet.xz()) < POSTS) else { continue };
            let there = |at: Vec3| Some(Place { of: Base::World(at.with_y(feet.y + HANGS)), by: Vec3::ZERO });
            self.hear(&Deed { who: format!("{}.{}", posts.thing, index + 1), stand: there(at), face: there(at - way), ..Deed::default() }, play);
            if posts.act.is_some() {
                // He does it right in front of it.
                let stand = Some(Place { of: Base::World((at - way * BRUSHES).with_y(feet.y)), by: Vec3::ZERO });
                let does = Deed { who: "rafael".into(), stand, face: there(at), act: posts.act.clone(), then: Some("none".into()), ..Deed::default() };
                self.hear(&does, play);
            }
            self.hear(&Deed { who: format!("{}.ghost.{}", posts.thing, index + 1), away: true, ..Deed::default() }, play);
            self.band.sound(&Cue::simple(&posts.heard, 0.0), Some(at));
            roaming.posted.push(index);
        }
        // How far it is to the closest one that is left, as the crow flies.
        let left = posts.walls.iter().enumerate().filter(|it| !roaming.posted.contains(&it.0));
        let next = left.filter_map(|it| Some(it.1.now(&Marks(&self.marks))?.place.xz().distance(feet.xz()))).min_by(f32::total_cmp);
        let near = next.zip(posts.near.as_ref()).map(|(metres, words)| format!(" {}", words.replace("{}", &format!("{:.0}", metres.max(1.0)))));
        Some(posts.counts.replace("{}", &roaming.posted.len().to_string()) + &near.unwrap_or_default())
    }

    /// He pulls at something, and has to wait a moment before he does it again. Returns what the
    /// screen says then.
    fn pull(&mut self, pulls: &Pulls, roaming: &mut Roaming, asks: bool, play: &mut Play, seconds: f32) -> Option<String> {
        roaming.rested += seconds;
        roaming.early = (roaming.early - seconds).max(0.0);
        let at = pulls.at.now(&self.world(play))?.place;
        let near = play.driving.is_none() && !play.is_down() && at.distance(play.person.feet) < PULLS;
        self.screen.acts = near && roaming.pulled < pulls.times;
        if asks && self.screen.acts {
            if roaming.pulled > 0 && roaming.rested < pulls.apart {
                roaming.early = SORRY;
            } else {
                (roaming.pulled, roaming.rested, roaming.early) = (roaming.pulled + 1, 0.0, 0.0);
                let last = roaming.pulled == pulls.times;
                self.band.sound(&Cue::simple(&format!("{}_{}", pulls.heard, if last { 2 } else { 1 }), 0.0), Some(at));
                if pulls.act.is_some() {
                    let does = Deed { who: "rafael".into(), stand: Some(pulls.at.clone()), face: pulls.faces.clone(), act: pulls.act.clone(), then: Some("none".into()), ..Deed::default() };
                    self.hear(&does, play);
                }
                for deed in pulls.then.iter().filter(|_| last) {
                    self.hear(deed, play);
                }
            }
        }
        if roaming.early > 0.0 {
            return Some(pulls.early.clone());
        }
        if roaming.pulled == 0 {
            return self.screen.acts.then(|| pulls.how.clone());
        }
        Some(pulls.counts.replace("{}", &roaming.pulled.to_string()))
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

    /// At which walls something hangs already.
    fn posted(&self) -> Option<&[usize]> {
        let Now::Plays(roaming) = &self.now else { return None };
        Some(&roaming.posted)
    }

    /// What he has to do right now.
    fn step(&self) -> Option<&Step> {
        let Now::Plays(roaming) = &self.now else { return None };
        self.film.errand(self.part.id())?.steps.get(roaming.step)
    }

    /// What one can do where he is, and what the map shows.
    fn offer(&mut self, errand: &Errand, asks: bool, play: &mut Play) {
        let near = |name: &str, reach: f32| {
            let mark = self.marks.get(name)?.place;
            (mark.distance(play.person.feet) < reach && play.driving.is_none()).then_some(())
        };
        let pin = |mark: &str, what: What, name: &str| self.marks.get(mark).map(|it| Pin { place: it.place.xz(), what, name: name.into() });
        let goal = self.step().and_then(|it| Some(Pin { place: self.place_of(it)?, what: What::Goal, name: it.name.clone() }));
        // Every wall that still waits for him is on the map as well.
        let walls = self.step().and_then(|it| it.posts.as_ref()).zip(self.posted()).map(|(posts, posted)| {
            let left = posts.walls.iter().enumerate().filter(|it| !posted.contains(&it.0)).filter_map(|it| it.1.now(&Marks(&self.marks)));
            left.map(|it| Pin { place: it.place.xz(), what: What::Goal, name: posts.name.clone() }).collect::<Vec<_>>()
        });
        self.screen.pins = goal.into_iter().chain(walls.into_iter().flatten()).collect();
        (self.screen.rides, self.screen.sleeps) = (false, false);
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
        if let (Some(bed), Some(clock)) = (&errand.bed, self.clock) {
            let bed = bed.now(&Marks(&self.marks)).map(|it| it.place);
            if play.driving.is_none() && !play.is_down() && bed.is_some_and(|it| it.distance(play.person.feet) < LIES_DOWN) {
                self.screen.sleeps = true;
                if asks {
                    self.wakes = Some(clock.wakes());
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

    /// The scooter that Ibu Komang has given him, once he has its key.
    pub(crate) fn own_scooter(&self) -> Option<u32> {
        self.garage.scooter().filter(|_| self.part >= Part::Earn)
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

#[cfg(test)]
pub(super) mod tests {
    use std::collections::BTreeMap;
    use std::path::Path;
    use std::sync::Arc;
    use std::time::Duration;

    use studio_assets::acts::Acts;
    use studio_core::{HeightField, Network, Swell};
    use studio_town::Settled;

    use super::*;
    use crate::math::to_physics;
    use crate::story::Book;
    use crate::{Controls, Land, Make, STEP, Start};

    /// The film as it is written, on level ground with every mark at its height, and Rafael at
    /// the beginning of one of the times when the player has him. With the cars of the library,
    /// if they are there.
    fn at(part: Part) -> Play {
        with(part, None)
    }

    /// The same with so many rusos in his pocket.
    fn with(part: Part, rusos: Option<i64>) -> Play {
        told(part, rusos, |_| {})
    }

    /// The same, and with whatever has to be there before the film begins.
    pub fn told(part: Part, rusos: Option<i64>, prepare: impl FnOnce(&mut Play)) -> Play {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/story");
        let read = |name: &str| std::fs::read_to_string(folder.join(name)).expect("the film lies there");
        let marks: BTreeMap<String, [f32; 4]> = serde_json::from_str(&read("marks.json")).unwrap();
        let level: BTreeMap<&String, [f32; 4]> = marks.iter().map(|(name, [x, _, z, heading])| (name, [*x, 0.0, *z, *heading])).collect();
        let book = Book {
            film: vec![read("prologue.json"), read("chapter-1.json")],
            lines: vec![read("prologue-lines.json"), read("chapter-1-lines.json"), read("known-lines.json")],
            marks: serde_json::to_string(&level).unwrap(),
            sounds: Default::default(),
            acts: Acts::default(),
        };
        let story = Story::new(book, part).unwrap();
        let land = Land {
            heights: Arc::new(HeightField::level(8192.0, 513)),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: None,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let (place, _) = story.begins_at().unwrap();
        let mut play = Play::new(land, Start::Looking { eye: place.with_y(1.7), forward: vec3(0.3, -0.6, -0.7).normalize() });
        let library = studio_assets::library_folder();
        if let Ok(cars) = studio_assets::garage::Garage::open(&library.join(studio_assets::garage::FILE)).and_then(|mut it| it.cars()) {
            play.bring(Make::all(&cars));
        }
        if let Some(rusos) = rusos {
            play.pocket.purse = crate::purse::Purse::with(rusos);
        }
        prepare(&mut play);
        play.tell(story);
        for _ in 0..4000 {
            if !play.story().unwrap().leads() {
                return play;
            }
            go_on(&mut play, 0.1, false);
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("{} never began", part.id());
    }

    /// So many seconds go by, and the key that gets him into a car is pressed at first.
    fn go_on(play: &mut Play, seconds: f32, enter: bool) {
        for step in 0..(seconds / STEP).ceil() as usize {
            play.time += STEP;
            play.update(STEP, &Controls { enter: enter && step == 0, ..Controls::default() });
        }
    }

    /// He stands at a place of the film at once.
    fn stand_at(play: &mut Play, place: &str) {
        let story = play.story().unwrap();
        let frame = place.parse::<Place>().unwrap().now(&story.world(play)).unwrap_or_else(|| panic!("nobody knows {place}"));
        play.put_down(frame.place.xz(), frame.heading());
        go_on(play, 0.6, false);
    }

    fn part(play: &Play) -> Part {
        play.story().unwrap().part
    }

    /// Until the next part has begun, or for so many seconds.
    fn until_over(play: &mut Play, seconds: f32) -> Part {
        let before = part(play);
        for _ in 0..(seconds / 0.1) as usize {
            go_on(play, 0.1, false);
            if part(play) != before {
                break;
            }
        }
        part(play)
    }

    #[test]
    fn he_fetches_coffee_and_brings_what_the_hall_costs() {
        let mut play = at(Part::Coffee);
        assert!(play.story().unwrap().goal().unwrap().contains("iced coffees"));
        stand_at(&mut play, "komang.front");
        assert!(play.story().unwrap().goal().unwrap().starts_with("Bring the coffees"));
        assert_eq!(play.story().unwrap().set.lead.told.holds_now(), [Some("coffees"), None]);
        stand_at(&mut play, "utara.front");
        assert_eq!(until_over(&mut play, 3.0), Part::Utara);

        // Whoever has too little is told so, and whoever has it gives it to him at once.
        let mut play = with(Part::Half, Some(40_000));
        assert_eq!(until_over(&mut play, 3.0), Part::Half);
        assert!(play.story().unwrap().screen.goal.as_ref().is_some_and(|it| it.0.contains("You have 40")), "{:?}", play.story().unwrap().screen.goal);
        play.pocket.purse.earn("Test", 300_000);
        assert_eq!(until_over(&mut play, 3.0), Part::Rent);
    }

    #[test]
    fn hard_knocks_on_the_way_cost_him_money() {
        let mut play = at(Part::Gently);
        // Without the cars of the library there is no scooter.
        // Without the pickup in the library there is nothing to drive.
        let Some(key) = play.story().unwrap().garage.pickup() else { return };
        // Both loudspeakers stand on its bed, a metre above the road.
        let story = play.story().unwrap();
        let bed = story.set.thing("speaker.1").unwrap().place.y;
        assert!((0.8..1.3).contains(&bed), "{bed}");
        // On foot he does not get there.
        stand_at(&mut play, "utara.stop");
        assert_eq!(until_over(&mut play, 1.0), Part::Gently);
        assert!(play.story().unwrap().screen.goal.as_ref().is_some_and(|it| it.0.contains("on Darma's pickup")));
        stand_at(&mut play, "gadai.pickup -1.7 0 0.4");
        play.sit_in(key);
        go_on(&mut play, 3.0, false);
        let before = play.pocket.purse.rusos();
        // Something throws him forward all at once, as a kerb does.
        let body = play.cars.iter().find(|it| it.key == key).unwrap().body;
        let fast = to_physics(way_of(play.cars[play.driving.unwrap()].heading()) * 7.0);
        play.around.world.bodies.get_mut(body).unwrap().set_linvel(fast, true);
        go_on(&mut play, 0.3, false);
        assert_eq!(play.pocket.purse.rusos(), before - 50_000);
        assert!(play.story().unwrap().screen.goal.as_ref().is_some_and(|it| it.0.contains("knock")));
        let stop = play.story().unwrap().marks["utara.stop"];
        play.park(key, stop);
        assert_eq!(until_over(&mut play, 6.0), Part::Stage);
    }

    #[test]
    fn he_carries_loudspeakers_and_puts_up_posters() {
        let mut play = at(Part::Stage);
        if play.story().unwrap().garage.pickup().is_none() {
            return;
        }
        // The second one goes first, to the left end of the stage as one looks at it.
        for (speaker, right) in [("speaker.2", 4.3), ("speaker.1", -4.3)] {
            stand_at(&mut play, "pickup 0 0 -2.9");
            assert!(play.carrying);
            let story = play.story().unwrap();
            let held = story.set.thing(speaker).unwrap().place - play.person.feet;
            assert!(held.y > 0.4 && held.y < 0.6 && held.xz().length() < 0.6, "he holds it {held} from his feet");
            stand_at(&mut play, "utara.lot -0.3 0 32.5");
            assert!(!play.carrying);
            if part(&play) == Part::Stage {
                let story = play.story().unwrap();
                let stands = story.set.thing(speaker).unwrap().place.distance(story.marks["utara.stage"].at(vec3(right, 0.0, 0.3)));
                assert!(stands < 0.05, "{stands} m from where it belongs");
            }
        }
        assert!(matches!(until_over(&mut play, 3.0), Part::Poster | Part::Walls));

        // In any order.
        let mut play = at(Part::Walls);
        assert_eq!(play.story().unwrap().screen.pins.len(), 6);
        for (count, wall) in [4, 1, 6, 2, 5, 3].into_iter().enumerate() {
            assert!(play.story().unwrap().goal().unwrap().starts_with("Put up six posters"));
            stand_at(&mut play, &format!("poster.{wall}"));
            let story = play.story().unwrap();
            let hangs = story.set.thing(&format!("poster.{wall}")).unwrap().place;
            assert!((hangs.y - HANGS).abs() < 0.3 && hangs.xz().distance(story.marks[&format!("poster.{wall}")].place.xz()) < NO_WALL + 0.1, "{hangs}");
            assert_eq!(story.screen.pins.len(), (5 - count).max(1), "what is left is on the map");
            // One sees where the others belong before they hang, and reads how far the next one is.
            assert!(story.set.thing(&format!("poster.ghost.{wall}")).is_none());
            // After the last one the words of the next step are only on their way in.
            let words = story.screen.goal.as_ref().map_or("", |it| it.0.as_str());
            assert_eq!(words.contains("nearest wall"), count < 5, "{words}");
        }
        assert!(play.story().unwrap().goal().unwrap().starts_with("Go back"));
        stand_at(&mut play, "utara.front");
        assert_eq!(until_over(&mut play, 3.0), Part::Pot);
    }

    #[test]
    fn he_finds_the_fuse_box_in_the_dark() {
        let mut play = at(Part::Fuse);
        assert_eq!(play.story().unwrap().share("garland"), Some(0.0));
        assert_eq!(until_over(&mut play, 1.0), Part::Fuse);
        stand_at(&mut play, "utara.fuse");
        assert_eq!(until_over(&mut play, 3.0), Part::Rice);
    }
}
