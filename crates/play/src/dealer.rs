//! Alvaro, who sells guns out of his pickup. Rafael has his number: he calls, and the pickup comes along the roads to
//! him, with three crates on its bed. Alvaro gets out, lowers the tailgate, opens the crate behind that, and waits
//! beside it until Rafael thanks him or says goodbye, or is gone. Then he shuts all of it and drives away again. The
//! first time they get to know each other on the phone, and after that he only says that he is coming.
//!
//! As with the police nobody sees more of him than a dot on the map as long as he is far away, and close by he drives a
//! car as real as that of the player. What both of them say is written down in `assets/story/dealer-lines.json`.

use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::ops::Range;

use glam::{Mat4, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use studio_assets::cars::{CarPose, Class, Part, Role};
use studio_assets::story::{Line, StoryIndex, lines};
use studio_assets::voices::MOUTH;
use studio_town::{Mesh, Prop};

use crate::crowd::{Luck, Order, Prompt, Serving, clear_between};
use crate::door::ease;
use crate::follow::View;
use crate::hearing::Heard;
use crate::kinds::Relief;
use crate::math::{heading_of, to_physics, way_of};
use crate::story::{Pin, Tale, What, opens, spoken};
use crate::traffic::Goal;
use crate::{Play, STEP, Speech};

/// How he is saved in the phone, and what stands below that.
pub const NAME: &str = "Alvaro";
pub const ABOUT: &str = "Gun dealer";
/// Which of the people of the story he is, and what he drives: whichever of these there is first.
const CAST: &str = "alvaro";
const DRIVES: [&str; 3] = ["Kitamori Tagaya", "Kitamori Iwao", "Tolliver Bluestem"];
const PAINT: [u8; 3] = [44, 47, 44];
/// What both of them say.
const WRITTEN: &str = include_str!("../../../assets/story/dealer-lines.json");
/// The keys of that for the ears, after those of what Rafael says in the streets, and how much quieter it is than in a
/// film, in decibels.
const KEYS: u64 = 1 << 37;
const QUIETER: f32 = 2.0;

/// It rings for so many seconds before he answers.
pub(crate) const PICKS_UP: f32 = 2.7;
/// So long after the call he sets off, from so far away along the roads, and that fast.
const SETS_OFF: f32 = 5.0;
const FROM: [f32; 2] = [170.0, 290.0];
const TRAVELS: f32 = 15.0;
/// So close he is there for real if nobody sees him appear, or from here on even then.
const THERE: f32 = 125.0;
const SHOWS: f32 = 92.0;
/// He drives so fast to him, and away from him.
const COMES: f32 = 10.5;
const GOES: f32 = 13.0;
/// A road further away than that from where Rafael is does not help him.
const OFF_THE_ROAD: f32 = 60.0;
/// He stops so many metres past him, over to the kerb in the last so many metres.
const PAST: f32 = 2.6;
const PULLS_OVER: f32 = 15.0;
/// So far away Rafael has moved when he looks for another way to him, and when he has had enough of that.
const MOVED: f32 = 22.0;
const LOST: f32 = 420.0;
/// He gets out as soon as Rafael is so close, waits for him in his car for so many seconds, and beside it for so many.
const SEES: f32 = 34.0;
const WAITS: [f32; 2] = [80.0, 150.0];
/// So far away from him Rafael does not want anything any more, after so many seconds.
const LEAVES: (f32, f32) = (17.0, 7.0);
/// Once Rafael has bought something he does not wait for a goodbye for longer than so many seconds, and no more than so
/// many from so far away on.
const GOES_HOME: (f32, f32, f32) = (22.0, 6.5, 3.5);
/// He shuts all of it from wherever he stands, or gets in without a door that opens, after so many seconds without
/// getting any further. So many later he is gone as soon as nobody sees it.
const STUCK: (f32, f32) = (5.0, 9.0);
/// So close one can look into his crates.
const CLOSE: f32 = 4.2;
/// He says something about a gun that points at him after so many seconds, and has had enough after so many.
const AIMED_AT: [f32; 2] = [0.5, 4.0];
/// Shots closer than that chase him away.
const HEARS: f32 = 45.0;
/// For so long he does not answer after somebody has shot at him or taken his car.
const SULKS: f32 = 150.0;
/// The crates are drawn up to so far away.
const DRAWN: f32 = 130.0;

/// Half of a crate to both sides with its handles, half as deep as it is, how high it is, and how high the foam in it.
const CRATE: Vec3 = vec3(0.600, 0.300, 0.238);
const HINGE: Vec3 = vec3(0.0, 0.300, -0.220);
const FOAM: f32 = 0.232;
/// How far its lid opens, in radians.
const OPENS: f32 = 1.86;
/// When the tailgate comes down and when the lid goes up, in seconds since he has begun with that.
const FLAP: Range<f32> = 0.45..1.15;
const LID: Range<f32> = 1.75..2.6;
/// So much faster he shuts all of it again, and that if he is in a hurry.
const SHUTS: [f32; 2] = [1.3, 3.2];
/// What one hears of it as it opens and as it is shut: when that is, and how it sounds.
const HEARD: [[(f32, &str); 3]; 2] = [
    [(FLAP.start, "latch"), (FLAP.end, "flap"), (LID.start, "lid")],
    [(LID.start, "lid"), (FLAP.start + 0.05, "flap"), (FLAP.start, "latch")],
];

/// The crates on the bed of a pickup, in the frame of its body. The first one is the one that he opens.
struct Load {
    /// The number of the pickup.
    key: u32,
    crates: [Mat4; 3],
    /// How far he is with opening the tailgate and that one, in seconds.
    open: f32,
}

impl Load {
    /// How far the tailgate is down and the lid is up, from 0 to 1.
    fn flap(&self) -> f32 {
        ease(FLAP.start, FLAP.end, self.open)
    }

    fn lid(&self) -> f32 {
        ease(LID.start, LID.end, self.open)
    }
}

enum Stage {
    /// Somewhere along the roads, so many metres from the beginning of the line, and for so many seconds close enough
    /// to be there. Below zero he has not set off yet.
    Far { line: Vec<Vec3>, along: f32, waits: f32 },
    /// At the wheel of the pickup.
    Drives,
    /// Out of it, with that number in the streets, and where he stands there.
    Out { number: u32, stand: Vec2 },
}

struct Visit {
    stage: Stage,
    /// The number of the pickup, once it is there.
    key: Option<u32>,
    place: Vec3,
    heading: f32,
    /// Where Rafael was when he looked for the way, and seconds until he thinks about that again.
    planned: Vec2,
    thinks: f32,
    /// For how many seconds he has not moved, has been there, and has not been needed.
    stood: f32,
    there: f32,
    idle: f32,
    /// He stops because somebody stands in his way.
    blocked: bool,
    greeted: bool,
    /// Rafael looks at what he has, and has bought something.
    shows: bool,
    sold: bool,
    /// He wants to go, and in a hurry, and for how many seconds he has got no further with that.
    leaves: bool,
    runs: bool,
    stuck: f32,
}

pub(crate) struct Dealer {
    lines: Vec<Line>,
    lips: Vec<Speech>,
    visit: Option<Visit>,
    load: Option<Load>,
    /// What is still to be said, the first one for so many seconds already, and whether that is on the phone.
    talk: VecDeque<usize>,
    since: f32,
    phone: bool,
    count: u64,
    last: usize,
    /// Rafael's mouth moves for one of these lines.
    opens: bool,
    /// For so many seconds a gun has pointed at him, and for so many more he does not want to hear from him.
    aimed_at: f32,
    sulks: f32,
    /// A shot has just been heard so close to him.
    heard: Option<f32>,
    luck: Luck,
}

/// The way to where he can stop beside somebody, along the lanes and at its end over to the kerb.
fn way_to(play: &Play, from: Vec3, feet: Vec3) -> Option<Vec<Vec3>> {
    let first = play.lanes_between(from, feet.xz())?;
    // A little further, so that what he has on the bed is right there.
    let [before, last] = [first[first.len() - 2], first[first.len() - 1]];
    let ahead = (last - before).xz().normalize_or(Vec2::Y);
    let on = play.lanes_between(from, last.xz() + PAST * ahead).filter(|it| it.len().abs_diff(first.len()) < 4);
    let mut line = on.unwrap_or(first);
    let end = line[line.len() - 1];
    let (_, middle) = play.closest_stop(end.xz())?;
    let roads = &play.land().roads;
    let half = roads.ways.iter().filter(|it| !it.river && !it.path).filter_map(|it| Some((it.course.nearest(end.xz())?.1.abs(), it.half))).min_by(|a, b| a.0.total_cmp(&b.0))?.1;
    let aside = (half - end.xz().distance(middle) - 1.15).clamp(0.0, 2.4);
    let mut left = 0.0;
    for index in (1..line.len()).rev() {
        let way = (line[index] - line[index - 1]).xz();
        let over = 1.0 - left / PULLS_OVER;
        if over <= 0.0 {
            break;
        }
        // To the left of where he drives.
        let to = vec2(way.y, -way.x).normalize_or_zero() * aside * over * over * (3.0 - 2.0 * over);
        line[index] += vec3(to.x, 0.0, to.y);
        left += way.length();
    }
    Some(line)
}

/// How high the floor of the bed of a pickup is, and from where to where it goes, in the frame of its body: from its
/// tailgate to its cab.
fn bed(relief: &Relief, parts: &[Part]) -> Option<(f32, Range<f32>)> {
    const STEP: f32 = 0.04;
    let back = parts.iter().find(|it| it.role == Role::Flap)?.high.z;
    let floor = relief.at(vec2(0.0, back + 0.4))?;
    let flat = |z: f32| relief.at(vec2(0.0, z)).is_some_and(|it| (it - floor).abs() < 0.07);
    let steps = (3..80).take_while(|it| flat(back + STEP * *it as f32)).count();
    Some((floor, back..back + STEP * (steps + 2) as f32))
}

/// How the crates stand there, all of them with their fronts to the tailgate: the one that he opens right behind that,
/// and two on top of each other behind the cab.
fn stowed(relief: &Relief, parts: &[Part]) -> Option<[Mat4; 3]> {
    let (floor, along) = bed(relief, parts)?;
    let at = |x: f32, layer: f32, z: f32, turn: f32| Mat4::from_translation(vec3(x, floor + layer * CRATE.y, z)) * Mat4::from_rotation_y(PI + turn);
    let front = along.end - CRATE.z - 0.02;
    Some([at(0.0, 0.0, along.start + CRATE.z + 0.02, 0.0), at(0.0, 0.0, front, 0.0), at(0.02, 1.0, front, 0.025)])
}

/// What lies in the open one, on the foam: each of them on its left side, with its muzzle to the right of whoever looks in.
fn wares() -> impl Iterator<Item = (Prop, Mat4)> {
    let lies = |of: Prop, x: f32, z: f32, turn: f32| {
        let shape = of.shape();
        let (middle, thick) = (0.5 * (shape.low + shape.high), 0.5 * (shape.high.x - shape.low.x));
        Mat4::from_translation(vec3(x, FOAM + thick, z)) * Mat4::from_rotation_y(FRAC_PI_2 + turn) * Mat4::from_rotation_z(-FRAC_PI_2) * Mat4::from_translation(-middle)
    };
    let own = |all: &[Prop], x: f32, z: f32, turn: f32| {
        let at = lies(all[0], x, z, turn);
        all.iter().map(|it| (*it, at)).collect::<Vec<_>>()
    };
    let mut there = own(&[Prop::LongGun, Prop::LongGunPump], 0.0, -0.105, 0.0);
    there.extend(own(&[Prop::Kancil, Prop::KancilDrum], -0.37, 0.075, 0.05));
    there.extend(own(&[Prop::Cakar, Prop::CakarSlide, Prop::CakarClip], -0.10, 0.08, -0.03));
    there.extend(own(&[Prop::Badak, Prop::BadakSlide, Prop::BadakClip], 0.19, 0.08, 0.02));
    there.extend(own(&[Prop::Nanas, Prop::NanasPin], 0.38, 0.05, 1.3));
    there.extend(own(&[Prop::Nanas, Prop::NanasPin], 0.46, 0.11, 1.8));
    there.into_iter()
}

impl Default for Dealer {
    fn default() -> Self {
        let mut dealer = Self {
            lines: Vec::new(),
            lips: Vec::new(),
            visit: None,
            load: None,
            talk: VecDeque::new(),
            since: 0.0,
            phone: false,
            count: 0,
            last: usize::MAX,
            opens: false,
            aimed_at: 0.0,
            sulks: 0.0,
            heard: None,
            luck: Luck::new(0x9a07),
        };
        dealer.learn(&StoryIndex::default());
        dealer
    }
}

impl Dealer {
    /// What they say, with the recordings as far as the library has them.
    pub fn learn(&mut self, library: &StoryIndex) {
        self.lines = lines(WRITTEN, library).unwrap_or_default();
        self.lips = self.lines.iter().map(|it| Speech::of(&it.shown, &it.mouth, MOUTH)).collect();
    }

    /// One of the lines for that comes next. Whatever else was to be said is not said any more, unless it follows.
    fn say(&mut self, what: &str, follows: bool) {
        let fits = |line: &Line| line.id.strip_prefix("dealer_").and_then(|it| it.rsplit_once('_')).is_some_and(|it| it.0 == what);
        let all: Vec<usize> = (0..self.lines.len()).filter(|&it| fits(&self.lines[it])).collect();
        let fresh: Vec<usize> = all.iter().copied().filter(|it| *it != self.last || all.len() == 1).collect();
        if fresh.is_empty() {
            return;
        }
        if !follows {
            self.talk.clear();
        }
        if self.talk.is_empty() {
            (self.since, self.count) = (0.0, self.count + 1);
        }
        self.last = *self.luck.pick(&fresh);
        self.talk.push_back(self.last);
    }

    /// Who says what right now.
    pub fn says(&self) -> Option<(&str, &str)> {
        let line = &self.lines[*self.talk.front()?];
        Some((&line.name, &line.shown))
    }

    /// He himself speaks, and Rafael sees him do that.
    fn speaks(&self) -> Option<usize> {
        self.talk.front().copied().filter(|it| !self.phone && self.lines[*it].who == CAST)
    }

    /// Somebody calls him. Returns for how many seconds they talk, or nothing if he does not answer. Whoever he `knows`
    /// already needs no more than one sentence.
    fn picks_up(&mut self, play: &Play, knows: bool) -> Option<f32> {
        if self.sulks > 0.0 {
            return None;
        }
        self.talk.clear();
        if !knows {
            self.say("yes", false);
        }
        self.phone = true;
        let place = play.focus().0;
        let near = play.closest_stop(place.xz()).filter(|it| it.1.distance(place.xz()) < OFF_THE_ROAD);
        let set = near.and_then(|_| self.sets_off(play));
        match (&self.visit, set) {
            (Some(it), _) if !it.leaves => self.say(if matches!(it.stage, Stage::Out { .. }) { "here" } else { "already" }, true),
            _ if play.police.is_after_him() => self.say("police", true),
            (_, None) => self.say("road", true),
            (_, Some(visit)) => {
                for what in if knows { &["coming"][..] } else { &["first", "comes"][..] } {
                    self.say(what, true);
                }
                (self.visit, self.aimed_at) = (Some(visit), 0.0);
            }
        }
        Some(self.talk.iter().map(|it| self.lines[*it].seconds).sum())
    }

    /// He is somewhere on the roads around him, and has a way to him.
    fn sets_off(&mut self, play: &Play) -> Option<Visit> {
        let feet = play.focus().0;
        for _ in 0..10 {
            let away = self.luck.between(FROM[0], FROM[1]);
            let from = feet.xz() + Vec2::from_angle(self.luck.between(0.0, TAU)) * away;
            let Some((_, start)) = play.closest_stop(from).filter(|it| it.1.distance(feet.xz()) > THERE + 10.0) else { continue };
            let Some(line) = way_to(play, vec3(start.x, play.land().ground(start), start.y), feet) else { continue };
            // Not all around the mountain.
            if line.len() as f32 * crate::law::EVERY > 5.0 * FROM[1] {
                continue;
            }
            return Some(Visit {
                place: line[0],
                heading: heading_of(line[1] - line[0]),
                stage: Stage::Far { line, along: -SETS_OFF * TRAVELS, waits: 0.0 },
                key: None,
                planned: feet.xz(),
                thinks: 0.0,
                stood: 0.0,
                there: 0.0,
                idle: 0.0,
                blocked: false,
                greeted: false,
                shows: false,
                sold: false,
                leaves: false,
                runs: false,
                stuck: 0.0,
            });
        }
        None
    }

    fn go_on(&mut self, play: &mut Play, seconds: f32) {
        self.sulks = (self.sulks - seconds).max(0.0);
        if let Some(line) = self.talk.front() {
            self.since += seconds;
            if self.since > self.lines[*line].seconds + 0.25 {
                self.talk.pop_front();
                (self.since, self.count) = (0.0, self.count + 1);
                self.phone &= !self.talk.is_empty();
            }
        }
        self.load.take_if(|load| !play.cars.iter().any(|it| it.key == load.key));
        let heard = self.heard.take();
        let Some(mut visit) = self.visit.take() else { return };
        if play.story.as_ref().is_some_and(|it| it.leads()) {
            // A scene of the story has the streets for itself.
            return visit.vanishes(play);
        }
        if visit.go_on(self, play, heard, seconds) {
            self.visit = Some(visit);
        }
    }

    /// He does not come any more for a while.
    fn has_enough(&mut self) {
        self.sulks = SULKS;
    }
}

impl Visit {
    /// All of it is gone at once.
    fn vanishes(self, play: &mut Play) {
        if let (Stage::Out { number, .. }, Some(streets)) = (&self.stage, play.streets.as_mut()) {
            streets.dismiss(*number);
        }
        if let Some(key) = self.key.filter(|key| !play.has_taken(*key)) {
            play.let_go_of(key);
            play.take_away(key);
        }
    }

    /// Returns whether he still has anything to do here.
    fn go_on(&mut self, dealer: &mut Dealer, play: &mut Play, heard: Option<f32>, seconds: f32) -> bool {
        self.thinks -= seconds;
        let feet = play.focus().0;
        let far = self.place.distance(feet);
        if play.police.is_after_him() && !self.leaves && self.key.is_some() && far < 60.0 {
            dealer.say("sirens", false);
            (self.leaves, self.runs) = (true, true);
        }
        if matches!(self.stage, Stage::Far { .. }) {
            return self.travels(dealer, play, seconds);
        }
        let Some(key) = self.key else { return false };
        if play.has_taken(key) {
            // It is not his any more, and he wants it back like everybody else.
            if let (Stage::Out { number, .. }, Some(streets)) = (&self.stage, play.streets.as_mut()) {
                streets.order(*number, None);
            }
            dealer.has_enough();
            return false;
        }
        let Some(index) = play.cars.iter().position(|it| it.key == key) else { return false };
        self.stood = if play.cars[index].speed.abs() < 0.4 { self.stood + seconds } else { 0.0 };
        if crate::traffic::is_lost(&play.cars[index]) {
            dealer.has_enough();
            return false;
        }
        match self.stage {
            Stage::Out { number, stand } => self.waits(dealer, play, (key, index), (number, stand), heard, seconds),
            _ => self.drives(dealer, play, (key, index), far, seconds),
        }
    }

    /// Far away, along the roads. Once he is close enough he is there.
    fn travels(&mut self, dealer: &mut Dealer, play: &mut Play, seconds: f32) -> bool {
        let feet = play.focus().0;
        if self.planned.distance(feet.xz()) > MOVED && self.thinks <= 0.0 {
            self.thinks = 2.0;
            if let Some(way) = way_to(play, self.place, feet) {
                self.planned = feet.xz();
                let Stage::Far { line, along, .. } = &mut self.stage else { return false };
                (*line, *along) = (way, along.min(0.0));
            }
        }
        let Stage::Far { line, along, waits } = &mut self.stage else { return false };
        let far = self.place.distance(feet);
        if far > LOST {
            // He is too far away by now, and nobody has seen anything of it.
            play.pocket.write(NAME, None, "You're gone. Call me when you have time.");
            return false;
        }
        let near = far < THERE && *along > 0.0;
        let seen = near && play.is_in_sight(self.place);
        if near && (!seen || far > SHOWS && *waits > 1.0) && play.around.carries(self.place) && play.around.is_ready(self.place) && play.is_free_road(self.place) {
            let rest: Vec<Vec2> = line.iter().skip((*along / crate::law::EVERY) as usize).map(|it| it.xz()).collect();
            if let Some(key) = play.puts_pickup(self.place, self.heading) {
                (self.stage, self.key) = (Stage::Drives, Some(key));
                let car = &play.cars[play.cars.len() - 1];
                dealer.load = stowed(&car.relief, &car.damage.parts).map(|crates| Load { key, crates, open: 0.0 });
                play.sends(key, Goal::Road { line: rest, most: COMES });
                return true;
            }
        }
        *waits = if near { *waits + seconds } else { 0.0 };
        if far > 0.5 * THERE || !near {
            *along += TRAVELS * seconds;
        }
        let at = along.max(0.0) / crate::law::EVERY;
        let index = (at as usize).min(line.len() - 2);
        let (from, to) = (line[index], line[index + 1]);
        (self.place, self.heading) = (from.lerp(to, (at - index as f32).min(1.0)), heading_of(to - from));
        true
    }

    /// At the wheel: to him, or away from him.
    fn drives(&mut self, dealer: &mut Dealer, play: &mut Play, (key, index): (u32, usize), far: f32, seconds: f32) -> bool {
        let car = &play.cars[index];
        (self.place, self.heading) = (car.now.0 - Vec3::Y * car.kind.ride(), car.heading());
        let (body, speed) = (car.kind.body, car.speed);
        if play.is_slain(key) {
            // He lies over the wheel, and nobody sells anything any more.
            dealer.has_enough();
            return false;
        }
        if !play.is_let_drive(key) {
            // He has got out, or somebody has dragged him out of it.
            let Some(number) = play.streets.as_ref().and_then(|it| it.whose(key)) else {
                dealer.has_enough();
                return false;
            };
            self.stage = Stage::Out { number, stand: self.stand(play, index) };
            return true;
        }
        if play.boards(key) {
            return true;
        }
        let feet = play.focus().0;
        if self.leaves {
            if far > THERE && !play.is_in_sight(self.place) || far > 2.0 * THERE {
                play.let_go_of(key);
                play.take_away(key);
                return false;
            }
            if self.thinks <= 0.0 {
                self.thinks = 4.0;
                let here = self.place.xz();
                let away = here + (way_of(self.heading).xz() + (here - feet.xz()).normalize_or_zero()).normalize_or(Vec2::Y) * 400.0;
                if let Some(line) = play.lanes_between(self.place, away) {
                    // Once he is on his way he stays on it.
                    self.thinks = 25.0;
                    play.sends(key, Goal::Road { line: line.into_iter().map(|it| it.xz()).collect(), most: GOES });
                }
            }
            return true;
        }
        let there = play.traffic.as_ref().and_then(|it| it.drivers.of(key)).is_some_and(|it| it.is_there(&play.cars[index]));
        // Nobody drives over somebody who wants to buy something.
        let to = (feet - self.place).xz();
        let ahead = way_of(self.heading).xz();
        let before = to.dot(ahead) > 0.0 && to.dot(ahead) < body.z + 2.6 + 0.12 * speed * speed && to.perp_dot(ahead).abs() < body.x + 0.55;
        let blocked = play.driving.is_none() && before && (feet.y - self.place.y).abs() < 2.0;
        if blocked && !self.blocked {
            play.sends(key, Goal::Stops);
        }
        let again = self.blocked && !blocked && far > 9.0;
        self.blocked = blocked;
        if self.thinks <= 0.0 && !blocked && (again || self.planned.distance(feet.xz()) > MOVED) {
            self.thinks = 2.5;
            if let Some(line) = way_to(play, self.place, feet) {
                (self.planned, self.there) = (feet.xz(), 0.0);
                play.sends(key, Goal::Road { line: line.into_iter().map(|it| it.xz()).collect(), most: COMES });
                return true;
            }
        }
        // There, or as close as the others on the road let him.
        let arrived = self.stood > 0.4 && (there || blocked) || self.stood > 5.0;
        self.there = if arrived { self.there + seconds } else { 0.0 };
        if arrived && far < SEES {
            play.gets_somebody_out(key, self.there > 2.0);
        } else if arrived && !self.greeted {
            self.greeted = true;
            play.pocket.write(NAME, None, "I'm here. Where are you?");
        }
        self.leaves = self.there > WAITS[0];
        true
    }

    /// Where he stands beside the tailgate: at the side of the kerb if there is room, or on the road, or behind it.
    fn stand(&self, play: &Play, index: usize) -> Vec2 {
        let car = &play.cars[index];
        let body = car.kind.body;
        let world = |x: f32, z: f32| car.now.0 + car.now.1 * vec3(x, 0.0, z);
        let spots = [(body.x + 0.08, -body.z - 0.38), (-body.x - 0.08, -body.z - 0.38), (0.3 * body.x, -body.z - 1.05)];
        let free = |(x, z): &(f32, f32)| {
            let at = world(*x, *z);
            let level = play.surface_below(at + Vec3::Y * 0.9)?;
            let out = world(1.35 * x, *z) + Vec3::Y * 0.5;
            ((level.y - self.place.y).abs() < 0.5 && clear_between(&play.around, at + Vec3::Y * 0.5, out)).then_some(at.xz())
        };
        spots.iter().find_map(free).unwrap_or_else(|| world(spots[1].0, spots[1].1).xz())
    }

    /// Out of the pickup, and behind it.
    fn waits(&mut self, dealer: &mut Dealer, play: &mut Play, (key, index): (u32, usize), (number, stand): (u32, Vec2), heard: Option<f32>, seconds: f32) -> bool {
        let car = &play.cars[index];
        (self.place, self.heading) = (car.now.0 - Vec3::Y * car.kind.ride(), car.heading());
        let Some(own) = play.streets.as_ref().and_then(|it| it.officer(number)).filter(|it| !it.gone) else {
            // Nobody sells anything any more.
            dealer.has_enough();
            return false;
        };
        if !own.up {
            return true;
        }
        let far = own.feet.distance(play.focus().0);
        // What chases him away.
        if heard.is_some() && !self.runs {
            dealer.say("shots", false);
            (self.leaves, self.runs) = (true, true);
        }
        let aimed_at = std::mem::take(&mut dealer.aimed_at);
        if aimed_at > AIMED_AT[1] {
            (self.leaves, self.runs) = (true, true);
        } else if aimed_at > 0.0 {
            // It is forgotten slowly.
            dealer.aimed_at = aimed_at - 0.4 * seconds;
            if aimed_at > AIMED_AT[0] && dealer.talk.is_empty() && aimed_at < AIMED_AT[0] + 0.6 {
                dealer.say("careful", false);
            }
        }
        let shows = play.buys_arms();
        if self.shows && !shows && !self.leaves {
            dealer.say(if self.sold { "sold" } else { "none" }, false);
            self.idle = 0.0;
        }
        self.shows = shows;
        self.sold |= shows && play.has_bought();
        // Whoever has what he wanted needs him no longer.
        let (waits, close, soon) = if self.sold { GOES_HOME } else { (WAITS[1], LEAVES.0, LEAVES.1) };
        self.idle = if shows { 0.0 } else { self.idle + if far > close { waits / soon } else { 1.0 } * seconds };
        self.leaves |= self.idle > waits;
        self.stuck = if self.leaves { self.stuck + seconds } else { 0.0 };
        if self.stuck > STUCK.1 + STUCK.0 && !play.is_in_sight(self.place) {
            let gone = Visit { stage: Stage::Out { number, stand }, ..*self };
            gone.vanishes(play);
            return false;
        }
        let there = own.feet.xz().distance(stand) < 0.5 || self.stuck > STUCK.0;
        // He opens all of it once he is there, and shuts it before he goes.
        let mut does = if dealer.speaks().is_some() { Serving::Talks } else { Serving::Waits };
        let mut shut = true;
        if let Some(load) = &mut dealer.load {
            let behind = play.cars[index].now.0 + play.cars[index].now.1 * load.crates[0].w_axis.truncate();
            let before = load.open;
            if there {
                let speed = if self.leaves { -SHUTS[usize::from(self.runs)] } else { 1.0 };
                load.open = (before + speed * seconds).clamp(0.0, LID.end);
            }
            if load.open != before {
                self.stuck = 0.0;
            }
            let passed = |it: &&(f32, &str)| (before.min(load.open)..before.max(load.open)).contains(&it.0);
            for (_, what) in HEARD[usize::from(self.leaves)].iter().filter(passed) {
                play.hears_pickup(behind, what);
            }
            play.cars[index].damage.lower_flap(load.flap());
            shut = load.open == 0.0;
            let busy = if self.leaves { !shut } else { load.open < LID.end };
            if busy {
                does = if load.open < 0.5 * (FLAP.end + LID.start) { Serving::Reaches(behind.xz()) } else { Serving::Works(behind.xz()) };
            } else if !self.greeted && !self.leaves && far < 9.0 {
                self.greeted = true;
                dealer.say("hello", false);
            }
        }
        let order = match play.way_into(key).filter(|_| self.leaves && shut) {
            Some(door) if door.xz().distance(own.feet.xz()) < 0.45 && (door.y - own.feet.y).abs() < 1.5 => {
                if play.gets_somebody_in(key, number, None) {
                    (self.stage, self.thinks) = (Stage::Drives, 0.0);
                }
                return true;
            }
            Some(door) if self.runs => Order::Returns(door.xz()),
            Some(door) => Order::Serves(door.xz(), Serving::Waits),
            None => {
                // Something stands in front of both doors: then he slips in anyway.
                if self.leaves && shut && self.stuck > STUCK.0 && play.slips_in(key, number) {
                    (self.stage, self.thinks) = (Stage::Drives, 0.0);
                    return true;
                }
                Order::Serves(stand, does)
            }
        };
        if let Some(streets) = &mut play.streets {
            streets.order(number, Some(order));
        }
        true
    }
}

impl Play {
    /// What he and Rafael say, with the recordings as far as the library has them.
    pub(crate) fn learn_dealer(&mut self, library: &StoryIndex) {
        self.dealer.learn(library);
    }

    /// Rafael has called him, and it has rung for long enough. Returns for how many seconds they talk.
    pub(crate) fn calls_dealer(&mut self) -> Option<f32> {
        let mut dealer = std::mem::take(&mut self.dealer);
        let lasts = dealer.picks_up(self, self.pocket.known);
        // Once he has set off for him he knows who that is.
        self.pocket.known |= dealer.visit.is_some();
        self.dealer = dealer;
        lasts
    }

    /// How Rafael lets him go, while he waits: with thanks if he has bought something.
    pub(crate) fn parts_with_dealer(&self) -> Option<Prompt> {
        let visit = self.dealer.visit.as_ref().filter(|it| matches!(it.stage, Stage::Out { .. }) && !it.leaves)?;
        Some(if visit.sold { Prompt::Thanks } else { Prompt::Goodbye })
    }

    /// Rafael says so, he answers, and goes. Returns whether he does.
    pub(crate) fn lets_dealer_go(&mut self) -> bool {
        let Some(parts) = self.parts_with_dealer() else { return false };
        let words = if parts == Prompt::Thanks { ["thanks", "welcome"] } else { ["bye", "parts"] };
        self.dealer.talk.clear();
        words.into_iter().for_each(|it| self.dealer.say(it, true));
        self.dealer.visit.iter_mut().for_each(|it| it.leaves = true);
        true
    }

    pub(crate) fn tend_dealer(&mut self, seconds: f32) {
        let mut dealer = std::mem::take(&mut self.dealer);
        dealer.go_on(self, seconds);
        let open = |(open, lips): (f32, Option<Vec2>)| open * lips.map_or(1.0, |lips| 1.0 - lips.y * lips.y);
        let says = |line: usize| (opens(&dealer.lines[line], dealer.since), dealer.lips[line].at(dealer.since));
        let mouth = dealer.speaks().map(says);
        // Rafael's own lips, as long as a line of his lasts, and once more to shut them.
        let own = dealer.talk.front().copied().filter(|it| dealer.lines[*it].who != CAST).map(says);
        let moves = own.is_some() || dealer.opens;
        dealer.opens = own.is_some();
        let number = dealer.stands();
        self.dealer = dealer;
        if let (Some(streets), Some(number)) = (&mut self.streets, number) {
            streets.lends_a_voice(number, mouth.map_or(0.0, open));
        }
        if moves {
            self.form_lips(own.and_then(|it| it.1));
            if let Some(mien) = self.face_mut() {
                mien.voice = own.map_or(0.0, open);
            }
        }
    }

    /// Whether he has bought something since the screen with the weapons is open.
    fn has_bought(&self) -> bool {
        self.sale.as_ref().is_some_and(|it| it.has_sold())
    }

    /// The pickup, on its way already, and him at its wheel. Returns its number.
    fn puts_pickup(&mut self, place: Vec3, heading: f32) -> Option<u32> {
        let named = |name: &str| self.makes.iter().position(|it| it.kind.name == name);
        let any = || (1..self.makes.len()).find(|it| self.makes[*it].kind.class == Class::Car && !self.makes[*it].kind.police);
        let make = DRIVES.iter().find_map(|it| named(it)).or_else(any)?;
        let ground = self.surface_below(place + Vec3::Y * 2.5).filter(|it| (it.y - place.y).abs() < 2.0)?;
        let key = self.put(make, ground, heading, PAINT);
        let body = self.cars.last()?.body;
        if let Some(body) = self.around.world.bodies.get_mut(body) {
            body.set_linvel(to_physics(way_of(heading) * 0.8 * COMES), true);
        }
        self.traffic.as_mut()?.drivers.add(key);
        self.streets.as_mut()?.seats(key, CAST);
        Some(key)
    }

    /// Whether whoever has that number in the streets is the dealer, and whether Rafael is close enough to see what
    /// he has.
    pub(crate) fn sells_arms(&self, number: u32) -> Option<bool> {
        let place = self.streets.as_ref()?.officer(number).filter(|it| it.up)?.feet;
        (self.dealer.stands() == Some(number)).then(|| place.distance(self.person.feet) < CLOSE && self.dealer.load.as_ref().is_some_and(|it| it.open == LID.end))
    }

    /// The number and the head of the dealer while he waits for Rafael, who is right there.
    fn waiting_dealer(&self) -> Option<(u32, Vec3)> {
        let number = self.dealer.stands().filter(|_| self.dealer.visit.as_ref().is_some_and(|it| !it.leaves))?;
        let head = self.streets.as_ref()?.head_of(number)?;
        (head.distance(self.person.feet) < CLOSE + 2.0).then_some((number, head))
    }

    /// He looks at the dealer: then he turns to him, whatever he has in his hand.
    pub fn is_with_dealer(&self) -> bool {
        let view = self.follow.view();
        let ahead = crate::follow::look_way(view.heading, view.pitch);
        self.waiting_dealer().is_some_and(|(_, head)| (head - view.eye).normalize_or_zero().dot(ahead) > 0.93)
    }

    /// The number of the dealer whom he means when he turns to somebody, whoever else walks past there.
    pub(crate) fn dealer_at_hand(&self) -> Option<u32> {
        self.waiting_dealer().map(|it| it.0)
    }

    /// Where he is, for the map, while he comes and while he waits.
    pub(crate) fn dealer_pin(&self) -> Option<Pin> {
        let visit = self.dealer.visit.as_ref().filter(|it| !it.leaves)?;
        Some(Pin { place: visit.place.xz(), what: What::Dealer, name: NAME.into() })
    }

    /// A shot is fired there.
    pub(crate) fn dealer_hears(&mut self, at: Vec3) {
        let near = self.dealer.visit.as_ref().filter(|it| it.key.is_some()).map(|it| it.place.distance(at));
        self.dealer.heard = near.filter(|it| *it < HEARS).or(self.dealer.heard);
    }

    /// He aims at whoever has that number.
    pub(crate) fn dealer_sees_aim(&mut self, number: u32) {
        if self.dealer.stands() == Some(number) {
            self.dealer.aimed_at += STEP;
        }
    }

    /// What is heard of what both of them say.
    pub(crate) fn hear_dealer(&self, heard: &mut Heard, view: &View) {
        let dealer = &self.dealer;
        let Some(line) = dealer.talk.front().map(|it| &dealer.lines[*it]) else { return };
        let Some(track) = line.track else { return };
        let own = || self.head().map_or(self.person.feet + Vec3::Y * 1.6, |it| it.0);
        let his = || dealer.stands().and_then(|number| self.streets.as_ref()?.head_of(number));
        let place = if line.who != CAST { Some(own()) } else if dealer.phone { None } else { his() };
        let placing = spoken(view, place);
        heard.tales.push(Tale { key: KEYS + dealer.count, track, since: dealer.since, placing: crate::Placing { level: placing.level - QUIETER, ..placing } });
    }

    /// The crates on his pickup, and what lies in the open one.
    pub(crate) fn show_dealer(&self, cars: &[CarPose], mesh: &mut Mesh) {
        let Some(load) = &self.dealer.load else { return };
        let Some(car) = cars.iter().find(|it| it.key == load.key) else { return };
        if car.now.w_axis.truncate().distance(self.view().eye) > DRAWN {
            return;
        }
        let mut put = |prop: Prop, at: Mat4| mesh.prop(prop, car.now * at, car.before * at);
        for (index, own) in load.crates.iter().enumerate() {
            let lid = if index == 0 { load.lid() } else { 0.0 };
            put(Prop::GunCrate, *own);
            // Whatever stands on another one has its lid below it.
            put(Prop::CrateLid, *own * Mat4::from_translation(HINGE) * Mat4::from_rotation_x(-OPENS * lid));
            if lid > 0.0 {
                wares().for_each(|(prop, at)| put(prop, *own * at));
            }
        }
    }
}

impl Dealer {
    /// His number in the streets, while he is out of his pickup.
    fn stands(&self) -> Option<u32> {
        match self.visit.as_ref()?.stage {
            Stage::Out { number, .. } => Some(number),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Controls;
    use crate::arms::Arm;
    use crate::phone::Press;
    use crate::ride::tests::block;

    /// Goes on until that is so, for so many seconds at most, and tells after how many that was.
    fn until(play: &mut Play, seconds: f32, there: impl Fn(&Play) -> bool) -> Option<f32> {
        (0..(seconds / STEP) as usize).find_map(|step| {
            play.time += STEP;
            play.update(STEP, &Controls::default());
            there(play).then_some(step as f32 * STEP)
        })
    }

    fn is_open(play: &Play) -> bool {
        play.dealer.load.as_ref().is_some_and(|it| it.open == LID.end)
    }

    #[test]
    fn both_have_words_for_everything() {
        let mut dealer = Dealer::default();
        assert!(dealer.lines.iter().all(|it| it.seconds < 6.0 && (!it.phone || it.who == CAST)));
        for what in ["yes", "first", "comes", "coming", "already", "here", "police", "road", "hello", "sold", "none", "thanks", "welcome", "bye", "parts", "careful", "shots", "sirens"] {
            dealer.say(what, false);
            assert!(dealer.says().is_some_and(|it| !it.1.is_empty()), "nobody has a line for {what:?}");
        }
        dealer.say("yes", false);
        dealer.say("first", true);
        assert_eq!(dealer.talk.len(), 2);
    }

    #[test]
    fn there_is_room_for_the_crates_on_every_pickup() {
        let Some(play) = block() else { return };
        for name in DRIVES {
            let make = play.makes.iter().find(|it| it.kind.name == name).unwrap_or_else(|| panic!("there is no {name}"));
            let (floor, along) = bed(&make.relief, &make.parts).unwrap_or_else(|| panic!("{name} has no bed"));
            let crates = stowed(&make.relief, &make.parts).unwrap();
            println!("{name}: floor {floor:.2}, from {along:.2?}");
            assert!(along.end - along.start > 4.0 * CRATE.z + 0.4, "{name}: nobody could open a lid there");
            for corner in crates.iter().flat_map(|it| [-1.0, 1.0].map(|x| [-1.0, 1.0].map(|z| it.transform_point3(CRATE * vec3(x, 0.0, z)))).concat()) {
                assert!(corner.x.abs() < make.kind.body.x && (along.start..along.end).contains(&corner.z), "{name}: a crate is at {corner:.2}");
            }
            // Between the wheels it is a little narrower than a crate is long, and these stand before and behind them.
            for at in [&crates[0], &crates[1]].map(|it| it.w_axis.z) {
                let high = [-0.52, 0.52].map(|x| make.relief.at(vec2(x, at)).unwrap());
                assert!(high.iter().all(|it| (it - floor).abs() < 0.1), "{name}: something is in the way at {at:.2}, {high:.2?} high");
            }
        }
    }

    #[test]
    fn he_comes_sells_something_and_drives_away_again() {
        let Some(mut play) = block() else { return };
        assert!(play.dealer_pin().is_none());
        assert!(play.calls_dealer().is_some_and(|it| it > 4.0), "nobody answers");
        assert!(play.dealer_pin().is_some(), "{:?}", play.dealer.says());
        let out = until(&mut play, 100.0, |it| it.dealer.stands().is_some());
        assert!(out.is_some_and(|it| it > 10.0), "he does not get out: {out:?}, {:?}", play.dealer_pin());
        let opens = until(&mut play, 25.0, is_open);
        let (car, feet) = (play.dealer_pin().unwrap().place, play.person.feet);
        println!("out after {out:?} s, and open {opens:?} s later, {:.1} m away", car.distance(feet.xz()));
        assert!(opens.is_some() && car.distance(feet.xz()) < 9.0, "he stops {:.1} m away", car.distance(feet.xz()));
        let number = play.dealer.stands().unwrap();
        let place = play.streets.as_ref().unwrap().officer(number).unwrap().feet;
        assert_eq!(play.sells_arms(number), Some(place.distance(feet) < CLOSE));
        play.person.put(place + (feet - place).with_y(0.0).normalize_or(Vec3::X) * 1.6, 0.0);
        assert_eq!(play.sells_arms(number), Some(true));
        play.open_sale();
        play.pocket.purse.earn("a test", 1_000_000);
        play.press_sale(Press::Choose);
        assert!(play.pocket.arsenal.has(Arm::ALL[0]) && play.buys_arms());
        let flap = |play: &Play| play.cars.iter().find(|it| Some(it.key) == play.dealer.load.as_ref().map(|it| it.key)).map(|it| it.damage.states.iter().zip(&*it.damage.parts).find(|it| it.1.role == Role::Flap).unwrap().0.swing);
        assert!(flap(&play).is_some_and(|it| it > 1.5), "the tailgate is shut: {:?}", flap(&play));
        until(&mut play, 1.0, |_| false);
        play.press_sale(Press::Back);
        assert!(!play.buys_arms());
        until(&mut play, 0.1, |_| false);
        assert!(play.dealer.says().is_some(), "he says nothing to that");
        // He goes as soon as he has been thanked, although Rafael still stands there.
        assert_eq!(play.parts_with_dealer(), Some(Prompt::Thanks));
        assert!(play.lets_dealer_go() && !play.lets_dealer_go());
        let goes = until(&mut play, 25.0, |it| it.dealer.stands().is_none());
        assert!(goes.is_some(), "he stays there");
        assert_eq!(flap(&play), Some(0.0), "he leaves the tailgate open");
        let gone = until(&mut play, 90.0, |it| it.dealer.visit.is_none() && it.dealer.load.is_none());
        println!("gets in after {goes:?} s, and is gone {gone:?} s later");
        assert!(gone.is_some(), "he does not drive away");
        // From now on he knows who calls.
        assert!(play.pocket.known && play.calls_dealer().is_some());
        assert_eq!(play.dealer.says(), Some(("Alvaro", "Alright Rafael, I'm coming to you. Hang on.")));
        assert_eq!(play.dealer.talk.len(), 1);
    }

    /// He waits beside his open crate, and Rafael stands in front of that.
    fn waiting() -> Option<Play> {
        let mut play = block()?;
        play.calls_dealer();
        until(&mut play, 125.0, is_open).expect("he does not come");
        let place = play.streets.as_ref().unwrap().officer(play.dealer.stands().unwrap()).unwrap().feet;
        let feet = play.person.feet;
        play.person.put(place + (feet - place).with_y(0.0).normalize_or(Vec3::X) * 1.6, 0.0);
        Some(play)
    }

    #[test]
    fn after_a_sale_he_goes_home_by_himself() {
        let Some(mut play) = waiting() else { return };
        assert_eq!(play.parts_with_dealer(), Some(Prompt::Goodbye), "he has bought nothing yet");
        play.dealer.visit.as_mut().unwrap().sold = true;
        let goes = until(&mut play, GOES_HOME.0 + 20.0, |it| it.dealer.stands().is_none());
        println!("he gets in {goes:?} s after the sale");
        assert!(goes.is_some_and(|it| it > GOES_HOME.0 - 1.0), "{goes:?}");
    }

    #[test]
    fn he_drives_off_even_if_both_doors_are_blocked() {
        let Some(mut play) = waiting() else { return };
        let key = play.dealer.load.as_ref().unwrap().key;
        let car = play.cars.iter().find(|it| it.key == key).unwrap();
        let (place, turn, body, heading) = (car.now.0, car.now.1, car.kind.body, car.heading());
        for side in [-1.0, 1.0] {
            let at = place + turn * vec3(side * (body.x + 1.12), 0.0, 0.3 * body.z);
            play.put(1, at.with_y(play.land().ground(at.xz())), heading, PAINT);
        }
        until(&mut play, 1.0, |_| false);
        assert!(play.way_into(key).is_none(), "there is still room");
        assert!(play.lets_dealer_go());
        let goes = until(&mut play, 25.0, |it| it.dealer.stands().is_none());
        println!("he gets in after {goes:?} s");
        assert!(goes.is_some() && play.is_let_drive(key), "he stays there");
    }

    #[test]
    fn a_shot_chases_him_away() {
        let Some(mut play) = block() else { return };
        play.calls_dealer();
        assert!(until(&mut play, 120.0, is_open).is_some());
        let place = play.person.feet;
        play.dealer_hears(place);
        assert!(until(&mut play, 14.0, |it| it.dealer.stands().is_none()).is_some(), "he stays there");
    }
}
