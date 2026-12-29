//! Bike races through three towns: once around the middle of Denpura, through the rice of Canggala, and in a figure of
//! eight through the lanes of Nusa Tiga. A black and white banner hangs over the road where each of them starts, and four
//! riders wait there beside it. Whoever joins them gets a bike like theirs, and everybody lines up. The first one who is
//! back under the banner, after as many laps as there are, takes the prize. The others get nothing.
//!
//! The others are people on bikes like everybody else in the streets: they can fall off, get stuck and be pushed. Only far
//! away from the player, where there is no ground below them, they are nothing but a number that grows. No cars are on
//! the roads as long as a race goes on.

mod course;

use glam::{Vec2, Vec3, Vec3Swizzles, vec2};
use rapier3d::prelude::RigidBodyHandle;
use serde::{Deserialize, Serialize};
use studio_town::Mesh;

use crate::car::Car;
use crate::kinds::Make;
use crate::land::Land;
use crate::math::{approach, to_physics, way_of};
use crate::purse::{COIN, written};
use crate::traffic::{Goal, is_lost};
use crate::{Class, PI, Play};
use course::{COUNT, Course};

/// What the winner gets, in rusos.
const PRIZE: i64 = 100 * COIN;
/// Whoever is so close to a banner can take part, and from so far away one sees it, in metres.
const JOINS: f32 = 13.0;
const SEEN: f32 = 320.0;
/// Whoever comes past a banner faster than that, in metres a second, is on his way to somewhere else.
const PASSES: f32 = 9.0;
/// The others wait at the banner once the player is so close to it, in metres, if he does not see them come. From the
/// second distance on they come even if he does, and beyond the third one they go home.
const WAITS: [f32; 3] = [130.0, 88.0, 175.0];
/// Whoever has nothing to do any more is gone as soon as the player does not see it, but not closer to him than this.
const CLOSE: f32 = 45.0;
/// Seconds in which it gets dark before everybody lines up, for which it stays like that at least and at most until
/// everything is there, and in which it gets light again.
const DARKENS: f32 = 0.30;
const DARK: [f32; 2] = [0.25, 9.0];
const LIGHTENS: f32 = 0.55;
/// Seconds from there until they may go. The last three are counted.
const COUNTS: f32 = 3.6;
/// For so many seconds somebody may be off the bike, or away from the course, before the race is over for him.
const LOSES: f32 = 30.0;
/// Seconds for which it says how a race has ended. For so long he can start all over from wherever he is, and sees the
/// table. As long as he has not raced so often it also says what this is about.
const SAYS: f32 = 10.0;
const LEARNS: u32 = 2;
/// The others are there for real within the first distance from the player, in metres, and not any more beyond the
/// second one. Nobody sees them come, unless they are further away than the third one, for that many seconds.
const NEAR: f32 = 122.0;
const BACK: f32 = 230.0;
const COMES: (f32, f32) = (85.0, 0.7);
/// Whoever has got no further than that many metres in so many seconds is stuck, and goes on where nobody sees it.
const STUCK: (f32, f32) = (5.0, 7.0);
/// Where they are not there for real, the bends take so much of their speed.
const ABSENT: f32 = 0.72;
/// Whoever is ahead of the player takes it easier: from the first distance on, in metres, up to the second one, where
/// they are slower by that share. Whoever is behind him tries harder in the same way.
const EASES: (f32, f32, f32) = (14.0, 170.0, 0.24);
const TRIES: (f32, f32, f32) = (14.0, 130.0, 0.16);
/// How fast they roll out behind the finish, in metres a second.
const ROLLS: f32 = 11.0;
/// Every so many metres it is written down when somebody came past there.
const MARKS: f32 = 10.0;
/// The bikes of those who wait beside the road are turned so far towards it, in radians, and so far apart, in metres.
const TURNED: f32 = 0.75;
const APART: f32 = 1.35;
/// Where they line up nothing else may stand: so far behind the banner and past it, in metres.
const FREE: [f32; 2] = [-34.0, 16.0];

/// One of the others.
struct Rider {
    name: &'static str,
    bike: [u8; 3],
    helmet: [u8; 3],
    /// How fast they are compared to each other, and so many metres to the right of the middle of the lane they ride.
    skill: f32,
    side: f32,
}

const RIDERS: [Rider; 4] = [
    Rider { name: "Galang", bike: [188, 28, 34], helmet: [204, 36, 40], skill: 1.02, side: -0.6 },
    Rider { name: "Satria", bike: [26, 76, 168], helmet: [226, 226, 221], skill: 1.0, side: 0.5 },
    Rider { name: "Reza", bike: [40, 138, 74], helmet: [32, 33, 37], skill: 0.975, side: -0.2 },
    Rider { name: "Bayu", bike: [226, 228, 230], helmet: [222, 112, 30], skill: 0.955, side: 0.7 },
];
/// How the player is called, and the colour of his bike.
const YOU: &str = "You";
const HIS: [u8; 3] = [238, 176, 30];

/// What he has done in races so far, which is still there when he comes back another day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Records {
    /// How many he has ridden to their end.
    pub rides: u32,
    /// How often he has won each of them, and how fast he was at best, in seconds.
    pub won: [u32; COUNT],
    pub best: [f32; COUNT],
}

/// Somebody in the table of a race.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub name: &'static str,
    /// Of their bike.
    pub colour: [u8; 3],
    pub his: bool,
    /// How many seconds they are behind whoever leads, and how many they have needed, once they are back.
    pub gap: Option<f32>,
    pub time: Option<f32>,
    /// They have fallen off, and do not go on.
    pub out: bool,
}

/// What the screen shows of a race.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub name: &'static str,
    /// Seconds since they may go, below zero as long as they have to wait.
    pub since: f32,
    /// Which lap he is in, of how many.
    pub lap: [usize; 2],
    /// Everybody, whoever leads first, and his own place among them, from 1 on.
    pub lines: Vec<Line>,
    pub place: usize,
    /// The fastest that he has been here so far, in seconds.
    pub best: Option<f32>,
    /// He is back.
    pub over: bool,
}

/// When somebody came to where, every few metres.
#[derive(Default)]
struct Splits(Vec<f32>);

impl Splits {
    fn note(&mut self, metres: f32, since: f32) {
        while self.0.len() as f32 * MARKS <= metres {
            self.0.push(since);
        }
    }

    fn at(&self, metres: f32) -> Option<f32> {
        self.0.get((metres / MARKS).max(0.0) as usize).copied()
    }
}

/// One of the others in a race.
struct Rival {
    /// Which one of them, by their place among all.
    rider: usize,
    /// The number of their bike, as long as it is there for real.
    bike: Option<u32>,
    /// How far along the course they are, in metres.
    along: f32,
    splits: Splits,
    time: Option<f32>,
    out: bool,
    /// Where they were as they last got any further, and for how many seconds they have not since then.
    stood: (f32, f32),
    /// For how many seconds they have been close enough to the player to be there for real.
    waits: f32,
}

struct Race {
    /// Its place among the courses.
    course: usize,
    since: f32,
    /// The number of his bike.
    bike: u32,
    along: f32,
    splits: Splits,
    time: Option<f32>,
    rivals: Vec<Rival>,
    /// He is not on a bike that still goes, and for how many seconds he has not got on with the course.
    walks: bool,
    off: f32,
}

/// He is about to race somewhere, seconds since it began to get dark or since he is there.
struct Goes {
    course: usize,
    there: bool,
    since: f32,
}

/// A race is over for him.
struct Ends {
    course: usize,
    /// What there is to say about that, and how it stood, if he has come so far.
    words: String,
    table: Option<Table>,
    /// For so many seconds more.
    left: f32,
}

/// Only away while it moves on.
#[derive(Default)]
pub struct Racing {
    /// Nothing as long as nobody has looked for them.
    courses: Option<Vec<Course>>,
    /// The bike that they ride.
    make: Option<Make>,
    race: Option<Race>,
    goes: Option<Goes>,
    /// The banner that he is at.
    near: Option<usize>,
    /// Those who wait at a banner: at which one, and the numbers of their bikes.
    crew: Option<(usize, Vec<u32>)>,
    /// The bikes of all others who have nothing to do any more, and the one that he had in the last race.
    leave: Vec<u32>,
    bike: Option<u32>,
    /// How the last race has ended.
    ends: Option<Ends>,
    /// From 0 to 1.
    dark: f32,
}

/// Where the races of this island start, and in which town that is, for the map.
pub fn spots(land: &Land) -> Vec<(Vec2, &'static str)> {
    Course::all(&land.roads).iter().map(|it| (it.gate.place.xz(), it.plan.name)).collect()
}

/// How much faster or slower somebody goes who is so many metres ahead of the player.
fn eagerness(ahead: f32) -> f32 {
    let share = |over: f32, (from, to, most): (f32, f32, f32)| ((over - from) / (to - from)).clamp(0.0, 1.0) * most;
    1.0 - share(ahead, EASES) + share(-ahead, TRIES)
}

/// The place that somebody took, as one says it.
fn ranked(place: usize) -> &'static str {
    ["1st", "2nd", "3rd", "4th", "5th"][place.clamp(1, 5) - 1]
}

/// Minutes and seconds, with nothing rounded up, as a clock shows them.
fn clock(seconds: f32) -> String {
    let tenths = (10.0 * seconds.max(0.0)) as u32;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

impl Rival {
    fn new(rider: usize, bike: Option<u32>, along: f32) -> Self {
        Self { rider, bike, along, splits: Splits::default(), time: None, out: false, stood: (along, 0.0), waits: 0.0 }
    }

    /// Along the course from where they are, to where it ends.
    fn goal(&self, course: &Course) -> Goal {
        let rider = &RIDERS[self.rider];
        Goal::Road { line: course.lane(self.along, rider.side), most: course.plan.pace * rider.skill }
    }

    /// One frame. The player is `his` metres along the course, and they may go since so many seconds.
    fn go_on(&mut self, play: &mut Play, course: &Course, make: &Make, (his, since): (f32, f32), seconds: f32) {
        let pace = match self.time {
            Some(_) => ROLLS,
            None => course.plan.pace * RIDERS[self.rider].skill * eagerness(self.along - his),
        };
        match self.bike {
            Some(key) => self.rides(play, course, key, pace, seconds),
            None if self.time.is_none() => self.is_far(play, course, make, pace, seconds),
            None => {}
        }
        self.splits.note(self.along - course.start(), since);
        if self.time.is_none() && !self.out && self.along >= course.finish() {
            self.time = Some(since);
        }
    }

    /// They are there for real, on the bike with that number.
    fn rides(&mut self, play: &mut Play, course: &Course, key: u32, pace: f32, seconds: f32) {
        let car = play.cars.iter().find(|it| it.key == key);
        let sits = play.is_let_drive(key) && !play.is_slain(key);
        let Some(car) = car.filter(|it| sits && !is_lost(it)) else {
            // They lie there, or somebody has their bike now.
            self.out = true;
            return;
        };
        let place = car.now.0;
        play.paces(key, pace);
        self.along = course.follow(self.along, place.xz()).unwrap_or(self.along);
        self.stood = if (self.along - self.stood.0).abs() > STUCK.0 { (self.along, 0.0) } else { (self.stood.0, self.stood.1 + seconds) };
        let away = place.distance(play.focus().0);
        let stuck = self.stood.1 > STUCK.1 && (away > COMES.0 || away > CLOSE && !play.is_in_sight(place));
        // There is only ground around the player.
        let falls = away > NEAR && !play.around.carries(course.at(self.along + 12.0).0);
        if away > BACK || falls || stuck {
            play.let_go_of(key);
            play.take_away(key);
            (self.bike, self.waits, self.stood) = (None, 0.0, (self.along, 0.0));
        }
    }

    /// They are far away, and only get on.
    fn is_far(&mut self, play: &mut Play, course: &Course, make: &Make, pace: f32, seconds: f32) {
        self.along += pace * ABSENT * seconds;
        let (place, heading) = course.at(self.along);
        let away = place.distance(play.focus().0);
        if away > NEAR || !play.around.carries(place) || !play.around.is_ready(place) {
            self.waits = 0.0;
            return;
        }
        self.waits += seconds;
        let unseen = !play.is_in_sight(place) || away > COMES.0 && self.waits > COMES.1;
        if !unseen || !play.is_free_road(place) {
            return;
        }
        let Some(ground) = play.road_at(place) else { return };
        let Some(key) = play.seats_rival(make, self.rider, ground, heading) else { return };
        let body = play.cars.iter().find(|it| it.key == key).map(|it| it.body);
        if let Some(body) = body.and_then(|it| play.around.world.bodies.get_mut(it)) {
            body.set_linvel(to_physics(way_of(heading) * 0.7 * pace), true);
        }
        play.sends(key, self.goal(course));
        (self.bike, self.stood) = (Some(key), (self.along, 0.0));
    }
}

/// Somebody in a race, the player as well.
struct Stands<'a> {
    line: Line,
    along: f32,
    splits: &'a Splits,
}

impl Race {
    /// How everybody stands. Whoever is back is ahead of all who are not, and whoever is out is the last.
    fn table(&self, course: &Course, best: f32) -> Table {
        let line = |name, colour, his, time, out| Line { name, colour, his, gap: None, time, out };
        let own = Stands { line: line(YOU, HIS, true, self.time, false), along: self.along, splits: &self.splits };
        let others = self.rivals.iter().map(|it| {
            let rider = &RIDERS[it.rider];
            Stands { line: line(rider.name, rider.bike, false, it.time, it.out), along: it.along, splits: &it.splits }
        });
        let mut all: Vec<Stands<'_>> = std::iter::once(own).chain(others).collect();
        let rank = |it: &Stands<'_>| match it.line.time {
            Some(time) => (0, time),
            None => (1 + i32::from(it.line.out), -it.along),
        };
        all.sort_by(|a, b| {
            let (a, b) = (rank(a), rank(b));
            a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
        });
        let first = &all[0];
        let gap = |it: &Stands<'_>| match (it.line.time, first.line.time) {
            (Some(time), Some(least)) => Some(time - least),
            _ => first.splits.at(it.along - course.start()).map(|there| (self.since - there).max(0.0)),
        };
        let lines: Vec<Line> = all.iter().enumerate().map(|(index, it)| Line { gap: gap(it).filter(|_| index > 0 && !it.line.out), ..it.line }).collect();
        let place = 1 + lines.iter().position(|it| it.his).unwrap_or(0);
        let lap = [course.lap(self.along), course.plan.laps];
        Table { name: course.plan.name, since: self.since, lap, lines, place, best: Some(best).filter(|it| *it > 0.0), over: self.time.is_some() }
    }
}

impl Racing {
    fn is_on(&self) -> bool {
        self.race.is_some() || self.goes.is_some()
    }

    /// Whether everybody still has to wait, and nobody can do anything with his bike.
    pub(crate) fn holds(&self) -> bool {
        self.goes.is_some() || self.race.as_ref().is_some_and(|it| it.since < 0.0)
    }

    /// Whether one of the others rides that one in a race.
    pub(crate) fn has(&self, key: u32) -> bool {
        self.race.as_ref().is_some_and(|it| it.rivals.iter().any(|it| it.bike == Some(key)))
    }

    /// The banners over the roads that are not far from a place.
    pub(crate) fn show(&self, mesh: &mut Mesh, around: Vec2, time: f32) {
        for it in self.courses.iter().flatten().filter(|it| it.gate.place.xz().distance(around) < SEEN) {
            it.gate.show(mesh, time);
        }
    }

    /// Finds the courses on the roads of this island, and the bike for them.
    fn finds(&mut self, play: &mut Play) {
        let scooter = play.makes.iter().find(|it| it.kind.class == Class::Scooter && !it.kind.police);
        self.make = scooter.map(|it| Make { kind: it.kind.tuned(), ..it.clone() });
        let courses = if self.make.is_some() { Course::all(&play.around.land.roads) } else { Vec::new() };
        for it in &courses {
            it.gate.stands(&mut play.around);
        }
        self.courses = Some(courses);
    }

    /// The race is over at once, and everybody goes home. Returns which one it was.
    fn calls_off(&mut self) -> Option<usize> {
        self.goes = None;
        let race = self.race.take()?;
        self.leave.extend(race.rivals.iter().filter_map(|it| it.bike));
        self.bike = Some(race.bike);
        Some(race.course)
    }

    fn go_on(&mut self, play: &mut Play, seconds: f32) {
        self.ends = self.ends.take().map(|it| Ends { left: it.left - seconds, ..it }).filter(|it| it.left > 0.0);
        if self.goes.is_none() {
            self.dark = approach(self.dark, 0.0, seconds / LIGHTENS);
        }
        if self.courses.is_none() {
            // Without people and cars in the streets there is nobody to race against.
            if play.traffic.is_none() || play.streets.is_none() {
                return;
            }
            self.finds(play);
        }
        self.near = None;
        let leave = std::mem::take(&mut self.leave);
        self.leave = leave.into_iter().filter(|it| !play.is_rid_of(*it)).collect();
        if play.is_filmed() || play.is_over() {
            self.calls_off();
            self.ends = None;
            self.leave.extend(self.crew.take().into_iter().flat_map(|it| it.1));
            return;
        }
        if let Some(goes) = self.goes.take() {
            self.lines_up(play, goes, seconds);
        } else if let Some(race) = self.race.take() {
            self.race = self.rides(play, race, seconds);
        } else {
            self.waits(play);
        }
    }

    /// Nobody races. The others wait at the banner that the player is close to.
    fn waits(&mut self, play: &mut Play) {
        let (feet, velocity) = play.focus();
        let courses = self.courses.as_deref().unwrap_or_default();
        let gates = courses.iter().enumerate().map(|(index, it)| (index, it.gate.place, it.gate.place.distance(feet)));
        let Some((index, place, away)) = gates.min_by(|a, b| a.2.total_cmp(&b.2)) else { return };
        self.near = (away < JOINS && velocity.length() < PASSES).then_some(index);
        if self.crew.as_ref().is_some_and(|it| it.0 != index || away > WAITS[2]) {
            self.leave.extend(self.crew.take().into_iter().flat_map(|it| it.1));
        }
        let comes = away < WAITS[0] && (away > WAITS[1] || away > CLOSE && !play.is_in_sight(place));
        // As long as those of the last race are still around, they would be there twice.
        let comes = comes && self.crew.is_none() && self.leave.is_empty();
        if comes && play.around.carries(place) && play.around.is_ready(place) && play.wanted().is_none() {
            self.crew = Some((index, self.gathers(play, index)));
        }
    }

    /// Puts the others beside the road behind a banner, each on their bike. Returns the numbers of those.
    fn gathers(&self, play: &mut Play, index: usize) -> Vec<u32> {
        let (Some(course), Some(make)) = (self.courses.as_deref().and_then(|it| it.get(index)), &self.make) else { return Vec::new() };
        let mut taken: Vec<Vec3> = Vec::new();
        let mut bikes = Vec::new();
        for rider in 0..RIDERS.len() {
            let Some((ground, heading)) = play.roadside(course, &taken) else { break };
            taken.push(ground);
            bikes.extend(play.seats_rival(make, rider, ground, heading));
        }
        bikes
    }

    /// It gets dark. Then he is at the start, if he was somewhere else, and as soon as everything is there they line up.
    fn lines_up(&mut self, play: &mut Play, mut goes: Goes, seconds: f32) {
        goes.since += seconds;
        self.dark = approach(self.dark, 1.0, seconds / DARKENS);
        let Some(course) = self.courses.as_deref().and_then(|it| it.get(goes.course)) else { return };
        let place = course.gate.place;
        if self.dark < 1.0 {
            self.goes = Some(goes);
            return;
        }
        if !goes.there {
            // Whoever was there before is gone, and so is the bike of the last race.
            let crew = self.crew.take().into_iter().flat_map(|it| it.1);
            let gone: Vec<u32> = crew.chain(self.leave.drain(..)).collect();
            for key in gone.into_iter().filter(|it| !play.has_taken(*it)).collect::<Vec<_>>() {
                play.let_go_of(key);
                play.take_away(key);
            }
            if let Some(own) = self.bike.take() {
                play.take_away(own);
            }
            if play.focus().0.distance(place) > 2.0 * JOINS {
                play.stand_up();
                (play.deck, play.climb) = (None, None);
                let (beside, heading) = course.verge(7.0, 0.8);
                play.put_down(beside.xz(), heading);
            }
            self.goes = Some(Goes { there: true, since: 0.0, ..goes });
            return;
        }
        let ready = play.around.carries(place) && play.around.is_ready(place);
        if goes.since < DARK[0] || !ready && goes.since < DARK[1] {
            self.goes = Some(goes);
            return;
        }
        self.race = self.begins(play, goes.course);
        self.ends = None;
        play.cuts = true;
    }

    /// Everybody stands behind the banner, the player last.
    fn begins(&self, play: &mut Play, index: usize) -> Option<Race> {
        let (course, make) = (self.courses.as_deref()?.get(index)?, self.make.as_ref()?);
        play.clears_the_start(course);
        let mut rivals = Vec::new();
        for rider in 0..RIDERS.len() {
            let (place, heading) = course.grid(rider);
            let there = play.road_at(place).unwrap_or(place);
            let bike = play.seats_rival(make, rider, there, heading);
            let along = course.follow(0.0, place.xz()).unwrap_or(0.0);
            rivals.push(Rival::new(rider, bike, along));
        }
        let (place, heading) = course.grid(RIDERS.len());
        let there = play.road_at(place).unwrap_or(place);
        let bike = play.puts_racer(make, there, heading, HIS);
        play.mounts(bike, there, heading);
        let along = course.follow(0.0, place.xz()).unwrap_or(0.0);
        Some(Race { course: index, since: -COUNTS, bike, along, splits: Splits::default(), time: None, rivals, walks: false, off: 0.0 })
    }

    /// One frame of a race. Returns it as long as it goes on.
    fn rides(&mut self, play: &mut Play, mut race: Race, seconds: f32) -> Option<Race> {
        let course = self.courses.as_deref()?.get(race.course)?;
        let make = self.make.as_ref()?;
        let before = race.since;
        race.since += seconds;
        if race.since < 0.0 {
            if race.since > -3.0 && before.ceil() != race.since.ceil() {
                play.pocket.signals("click", -2.0);
            }
            return Some(race);
        }
        if before < 0.0 {
            play.pocket.signals("click", 3.0);
            for it in &race.rivals {
                if let Some(key) = it.bike {
                    play.sends(key, it.goal(course));
                }
            }
        }
        let place = play.focus().0.xz();
        race.walks = !play.driving.is_some_and(|it| play.cars[it].kind.class == Class::Scooter && !is_lost(&play.cars[it]));
        match course.follow(race.along, place).filter(|_| !race.walks) {
            Some(along) => (race.along, race.off) = (along, 0.0),
            None => race.off += seconds,
        }
        race.splits.note(race.along - course.start(), race.since);
        let (words, table) = if race.along >= course.finish() {
            let best = play.pocket.races.best[course.number];
            race.time = Some(race.since);
            let place = 1 + race.rivals.iter().filter(|it| it.time.is_some()).count();
            (comes_in(play, course, place, race.since), Some(race.table(course, best)))
        } else if race.off > LOSES {
            ("The others are gone. Press [E] to start all over.".into(), None)
        } else {
            let (his, since) = (race.along, race.since);
            for it in race.rivals.iter_mut().filter(|it| !it.out) {
                it.go_on(play, course, make, (his, since), seconds);
            }
            return Some(race);
        };
        self.ends = Some(Ends { course: race.course, words, table, left: SAYS });
        self.leave.extend(race.rivals.iter().filter_map(|it| it.bike));
        self.bike = Some(race.bike);
        None
    }
}

/// He is back under the banner, and gets what there is for that place. Returns how one tells him so.
fn comes_in(play: &mut Play, course: &Course, place: usize, time: f32) -> String {
    let records = &mut play.pocket.races;
    records.rides += 1;
    let best = &mut records.best[course.number];
    let faster = *best > 0.0 && time < *best;
    if *best <= 0.0 || faster {
        *best = time;
    }
    let time = clock(time);
    let time = if faster { format!("{time}, your best time here") } else { time };
    if place > 1 {
        return format!("You came in {} after {time}. Only the winner gets the {}. Press [E] to try again.", ranked(place), written(PRIZE));
    }
    records.won[course.number] += 1;
    play.earns("Bike race", PRIZE);
    play.pocket.sound("kecak_applause", -3.0);
    format!("You won after {time}. The {} is yours. Press [E] to race again.", written(PRIZE))
}

impl Play {
    /// Once a frame.
    pub(crate) fn tend_races(&mut self, seconds: f32) {
        let mut racing = std::mem::take(&mut self.racing);
        racing.go_on(self, seconds);
        self.racing = racing;
    }

    /// Whether he is in a race, or about to begin one.
    pub fn is_racing(&self) -> bool {
        self.racing.is_on()
    }

    /// How dark it is while everybody lines up, from 0 to 1.
    pub fn race_dark(&self) -> f32 {
        self.racing.dark
    }

    /// The keys at a banner: one takes part, or starts all over after a race. Whoever gets off with the other one while
    /// it counts down does not want to race. Returns what is left of both for everything else.
    pub(crate) fn tend_start(&mut self, [enter, fish]: [bool; 2]) -> [bool; 2] {
        if self.racing.goes.is_some() {
            return [false; 2];
        }
        if self.racing.holds() {
            if enter && let Some(course) = self.racing.calls_off() {
                let words = "You have left the race. Press [E] to start all over.".into();
                self.racing.ends = Some(Ends { course, words, table: None, left: SAYS });
            }
            return [enter, false];
        }
        if !fish || self.racing.is_on() || !self.may_race() || self.comes_first().is_some() {
            return [enter, fish];
        }
        let Some(course) = self.racing.near.or(self.racing.ends.as_ref().map(|it| it.course)) else { return [enter, fish] };
        self.racing.goes = Some(Goes { course, there: false, since: 0.0 });
        [false; 2]
    }

    /// Takes him straight to one of the races, from wherever he is. Tells why not, if that does not work.
    pub(crate) fn goes_racing(&mut self, number: usize) -> Option<&'static str> {
        if self.racing.is_on() || !self.may_race() {
            return Some("You cannot race right now.");
        }
        if let Some(words) = self.comes_first() {
            return Some(words);
        }
        let courses = self.racing.courses.as_deref().unwrap_or_default();
        let Some(course) = courses.iter().position(|it| it.number == number) else { return Some("There is no such race on this island.") };
        self.racing.goes = Some(Goes { course, there: false, since: 0.0 });
        None
    }

    /// Whether he is where he could get on a bike, and has nothing else in his hands.
    fn may_race(&self) -> bool {
        let rolls = self.driving.is_none_or(|it| !matches!(self.cars[it].kind.class, Class::Boat | Class::Aircraft));
        let moves = self.boarding.is_some() || self.is_aboard() || self.is_climbing() || self.is_down() || self.person.swims;
        let busy = self.carrying || self.has_a_board() || self.finder.is_some() || self.fishing.is_busy() || self.talk.whom().is_some() || self.autopilot.is_some();
        let shops = self.menu.is_some() || self.fitting.is_some() || self.buys_arms();
        rolls && !moves && !busy && !shops && !self.is_over() && !self.is_filmed()
    }

    /// What he has to do before anybody races against him.
    fn comes_first(&self) -> Option<&'static str> {
        if self.wanted().is_some() {
            return Some("Nobody races here as long as the police are after you.");
        }
        self.pocket.shift.goal().map(|_| "Finish your job for RydeGo first. Then you can race here.")
    }

    /// What there is to tell him about it.
    pub fn race_line(&self) -> Option<(String, f32)> {
        let it = &self.racing;
        if it.goes.is_some() || self.is_filmed() || self.is_over() {
            return None;
        }
        if let Some(race) = &it.race {
            let left = (LOSES - race.off).ceil().max(0.0) as u32;
            let words = if race.since < 0.0 {
                return None;
            } else if race.walks && race.off > 1.5 {
                format!("Get on a bike again, or the race is over in {left} seconds.")
            } else if !race.walks && race.off > 0.5 {
                format!("Go back to where the line on the small map begins. The race is over in {left} seconds.")
            } else if race.since < 9.0 && self.pocket.races.rides < LEARNS {
                format!("Follow the line on the small map. Whoever is back at the banner first gets {}.", written(PRIZE))
            } else {
                return None;
            };
            return Some((words, 1.0));
        }
        if let Some(ends) = &it.ends {
            return Some((ends.words.clone(), (ends.left / 0.4).min(1.0)));
        }
        let course = it.courses.as_deref()?.get(it.near?).filter(|_| self.may_race())?;
        let words = match self.comes_first() {
            Some(words) => words.into(),
            None => format!("Bike race through {}: {}. Press [E] to take part. The winner gets {}.", course.plan.name, course.plan.about, written(PRIZE)),
        };
        Some((words, 1.0))
    }

    /// How the race stands, and for a while how the last one has ended.
    pub fn race_table(&self) -> Option<Table> {
        let it = &self.racing;
        let Some(race) = &it.race else { return it.ends.as_ref()?.table.clone() };
        let course = it.courses.as_deref()?.get(race.course)?;
        Some(race.table(course, self.pocket.races.best[course.number]))
    }

    /// What he still has to ride of the course.
    pub fn race_way(&self) -> Option<Vec<Vec2>> {
        let race = self.racing.race.as_ref()?;
        let course = self.racing.courses.as_deref()?.get(race.course)?;
        Some(course.rest(race.along))
    }

    /// Where the others are who are still in the race, and the colours of their bikes.
    pub fn race_dots(&self) -> Vec<(Vec2, [u8; 3])> {
        let Some(race) = &self.racing.race else { return Vec::new() };
        let Some(course) = self.racing.courses.as_deref().and_then(|it| it.get(race.course)) else { return Vec::new() };
        let place = |it: &Rival| {
            let car = self.cars.iter().find(|car| Some(car.key) == it.bike);
            car.map_or_else(|| course.at(it.along).0, |it| it.now.0).xz()
        };
        race.rivals.iter().filter(|it| !it.out).map(|it| (place(it), RIDERS[it.rider].bike)).collect()
    }

    /// The road below a place, if there is ground there that is about as high.
    fn road_at(&self, place: Vec3) -> Option<Vec3> {
        self.surface_below(place + Vec3::Y * 2.5).filter(|it| (it.y - place.y).abs() < 2.0)
    }

    /// Room for a bike beside the road behind a banner, away from everything and from those places, and which way it
    /// faces there.
    fn roadside(&self, course: &Course, taken: &[Vec3]) -> Option<(Vec3, f32)> {
        let mut spots = (0..26).flat_map(|back| [1.15, 1.8, -0.5].map(|outside| (2.0 + 0.9 * back as f32, outside)));
        spots.find_map(|(back, outside)| {
            let (place, heading) = course.verge(back, outside);
            let heading = heading + TURNED;
            let ahead = way_of(heading);
            let stands = [-0.75, 0.0, 0.75].map(|it| self.free_spot(place + ahead * it, RigidBodyHandle::invalid()));
            let [Some(low), Some(middle), Some(high)] = stands else { return None };
            let even = (low.y - middle.y).abs() < 0.13 && (high.y - middle.y).abs() < 0.13;
            let alone = taken.iter().all(|it| it.distance(middle) > APART) && self.cars.iter().all(|it| it.now.0.distance(middle) > APART + it.kind.body.z);
            (even && alone).then_some((middle, heading))
        })
    }

    /// Puts a bike for a race somewhere, and returns its number.
    fn puts_racer(&mut self, make: &Make, ground: Vec3, heading: f32, paint: [u8; 3]) -> u32 {
        let mut car = Car::new(&mut self.around, make, ground, heading, paint);
        self.keys += 1;
        (car.key, car.ridden) = (self.keys, true);
        self.cars.push(car);
        self.keys
    }

    /// The same with one of the others on it.
    fn seats_rival(&mut self, make: &Make, rider: usize, ground: Vec3, heading: f32) -> Option<u32> {
        if self.traffic.is_none() || self.streets.is_none() {
            return None;
        }
        let it = &RIDERS[rider];
        let key = self.puts_racer(make, ground, heading, it.bike);
        self.traffic.as_mut()?.drivers.add(key);
        self.streets.as_mut()?.seats_racer(key, (rider, RIDERS.len()), it.helmet);
        Some(key)
    }

    /// Whoever rides that one goes no faster than so many metres a second from now on.
    fn paces(&mut self, key: u32, most: f32) {
        if let Some(traffic) = &mut self.traffic {
            traffic.drivers.paces(key, most);
        }
    }

    /// Everybody else leaves the streets, and what stands where they line up is at the other side of the road.
    fn clears_the_start(&mut self, course: &Course) {
        if let Some(traffic) = &mut self.traffic {
            traffic.clears(&mut self.around);
        }
        let gate = course.gate;
        let (ahead, right) = (way_of(gate.heading), way_of(gate.heading + 0.5 * PI));
        let stands = |car: &&Car| {
            let to = car.now.0 - gate.place;
            let on_wheels = !matches!(car.kind.class, Class::Boat | Class::Aircraft);
            on_wheels && (FREE[0]..FREE[1]).contains(&to.dot(ahead)) && to.dot(right).abs() < gate.half + 0.6 && to.y.abs() < 3.0
        };
        let those: Vec<(u32, Vec2)> = self.cars.iter().filter(stands).map(|it| (it.key, vec2(it.kind.body.x, it.kind.body.z))).collect();
        let mut back = 5.0;
        for (key, half) in those {
            back += half.y;
            let place = gate.place - ahead * back + right * (gate.half - half.x - 0.2);
            back += half.y + 1.2;
            let ground = self.road_at(place).unwrap_or(place);
            // That is the left side for whoever comes the other way.
            self.park_at(key, ground, (gate.heading + PI).rem_euclid(2.0 * PI));
        }
    }

    /// He sits on the bike with that number at once, whatever he has been doing.
    fn mounts(&mut self, key: u32, ground: Vec3, heading: f32) {
        self.stand_up();
        self.carry(None);
        (self.boarding, self.deck, self.climb) = (None, None, None);
        self.person.put(ground, heading);
        self.person.dry = false;
        self.driving = self.cars.iter().position(|it| it.key == key);
        self.follow.aim = vec2(heading, -0.2);
    }

    /// Takes a bike away that nobody needs any more, together with whoever sits on it, as soon as the player does not see
    /// that. Returns whether there is nothing left to do about it.
    fn is_rid_of(&mut self, key: u32) -> bool {
        let his = self.has_taken(key) || self.boarding.as_ref().is_some_and(|it| it.key == key);
        let Some(car) = self.cars.iter().find(|it| it.key == key).filter(|_| !his) else { return true };
        let place = car.now.0;
        let away = place.distance(self.focus().0);
        if away < CLOSE || away < WAITS[2] && self.is_in_sight(place) {
            return false;
        }
        self.let_go_of(key);
        self.take_away(key);
        true
    }
}
