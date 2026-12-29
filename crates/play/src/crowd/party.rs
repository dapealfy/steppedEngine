//! Everybody at a night club: who dances, sits, talks and drinks there, who works behind
//! its bars, who plays the music and who stands at the gate. scripts/club/plan.py has laid
//! out the places for them, of which chance leaves some empty. They are all there as long
//! as somebody is close, but only those whom one can see are moved and drawn.

pub(super) mod dance;
pub(super) mod manners;
mod words;

use std::collections::HashMap;
use std::f32::consts::TAU;

use glam::camera::rh;
use glam::{Vec2, Vec3, vec2, vec3};
use studio_assets::crowd::{Glass, Look, Passers, Sex};
use studio_assets::people::Joint;
use studio_core::{BuildingKind, right_of};
use studio_town::Lot;
use studio_town::club::{CINEMA, HALL, OUTSIDE, Part, Place, ROOMS, Stand, plan, seen_from};

use super::bones::{SHIN, THIGH};
use super::rise::Held;
use super::streets::Player;
use super::wardrobe::{suits_staff, uniform};
use super::voice::Voices;
use super::{Doing, Figure, Gesture, Luck, Manner, Steering, Streets, dress};
use crate::follow::View;
use crate::land::Surroundings;
use crate::math::{approach, heading_of, smoothing, turn_between, way_of};
use dance::{COUPLES, Groove, Moment};
use manners::{Act, Chair, Mood, Seat, ease, is_railing};
use words::Words;

/// Whoever is this close to a club finds people in it, and whoever is this far away does
/// not any more, in metres.
const COMES: f32 = 130.0;
const GOES: f32 = 180.0;
/// How far one sees those outside of its rooms, and those in them, in metres.
const SEEN: [f32; 2] = [55.0, 42.0];
/// So many of them are drawn at most, the closest ones.
const MOST: usize = 46;
/// How far the desk of whoever plays the music is ahead of them, and how high above their
/// feet, in metres.
const DESK: (f32, f32) = (1.10, 0.40);

/// What brings somebody to the club.
#[derive(Clone, Copy, Debug)]
enum Role {
    /// On their own, or in a ring of friends.
    Dances { now: Dance, gusto: f32, late: f32 },
    /// One of two who dance salsa together: which of the recorded dances they do, which of
    /// both they are, and how many beats after the others they began.
    Pairs { dance: usize, who: usize, late: f32 },
    Plays,
    /// Behind a bar. They go to a place so many metres to the right of their own next.
    Serves { goes: f32 },
    Guards { doing: Doing },
    Sits { seat: Seat },
    /// Some lean on a bar or a railing that is so high.
    Stands { leans: Option<f32> },
    /// In front of a mirror.
    Grooms,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Dance {
    Recorded(usize),
    Groove(Groove),
}

struct Guest {
    figure: Figure,
    role: Role,
    room: usize,
    woman: bool,
    /// Whether their skirt ends below the knees.
    long: bool,
    /// Where they belong, which way they face there, and how high the floor is.
    home: Vec2,
    heading: f32,
    level: f32,
    steering: Steering,
    luck: Luck,
    chance: f32,
    act: Act,
    since: f32,
    lasts: f32,
    time: f32,
    /// How much the music moves them where they are.
    feels: f32,
    /// How far somebody has pushed them aside, and how fast they go there.
    shift: Vec2,
    push: Vec2,
    /// Seconds for which they look at the player.
    stares: f32,
    gaze: Vec2,
    /// In which hand they hold a glass, and which one.
    glass: Option<(usize, Glass)>,
    /// Those they talk to, by the number of their group.
    group: Option<usize>,
    /// How they held themselves before they began something else, and how much of that is
    /// left.
    last: Option<Moment>,
    fades: Option<(Moment, f32)>,
    words: Words,
    drawn: bool,
}

/// People who talk to each other. One of them speaks at a time.
struct Group {
    members: Vec<usize>,
    speaks: usize,
    left: f32,
}

pub struct Party {
    club: studio_core::Id,
    stand: Stand,
    guests: Vec<Guest>,
    groups: Vec<Group>,
    luck: Luck,
    /// The player is in one of its rooms.
    pub indoors: bool,
}

/// What everybody at the club sees.
struct Sight<'a> {
    player: &'a Player,
    beat: f32,
    /// The faces of all guests, and who speaks in each group.
    faces: &'a [Vec3],
    speakers: &'a [usize],
}

impl Party {
    /// Those who are at the club on this lot tonight.
    fn new(lot: &Lot, streets: &Streets) -> Self {
        let mut party =
            Self { club: lot.owner, stand: Stand::of(lot), guests: Vec::new(), groups: Vec::new(), luck: Luck::new(0x5a15a ^ u64::from(lot.seed)), indoors: false };
        let mut used: HashMap<(usize, usize), usize> = HashMap::new();
        let mut couples = 0;
        for place in &plan().places {
            let comes = match place.what.as_str() {
                "stool" => 0.70,
                "sit" | "dine" => 0.55,
                "talk" | "lean" => 0.80,
                _ => 1.0,
            };
            if !party.luck.chance(comes) {
                continue;
            }
            let count = if place.what == "pair" { 2 } else { 1 };
            let late = 8.0 * party.luck.between(0.0, 4.0).floor();
            for who in 0..count {
                let role = party.role(place, (couples % COUPLES, who, late));
                let sex = (count == 2).then_some(if who == 0 { Sex::Male } else { Sex::Female });
                party.arrive(streets, place, role, sex, &mut used);
            }
            couples += usize::from(count == 2);
        }
        party.meet();
        party
    }

    fn role(&mut self, place: &Place, (dance, who, late): (usize, usize, f32)) -> Role {
        let high = place.at.y - floor(place);
        let sits = |chair| Role::Sits { seat: Seat { chair, high, arms: place.arms, back: place.back } };
        match place.what.as_str() {
            "pair" => Role::Pairs { dance, who, late },
            "dj" => Role::Plays,
            "serve" => Role::Serves { goes: 0.0 },
            "guard" => Role::Guards { doing: Doing::Fold },
            "sit" if place.reach > 0.0 => sits(Chair::Sofa),
            "sit" => sits(Chair::Armchair),
            "dine" if high < 0.6 => sits(Chair::Table),
            "dine" | "stool" => sits(Chair::Stool),
            "mirror" => Role::Grooms,
            "talk" => Role::Stands { leans: None },
            "lean" => Role::Stands { leans: Some(if place.reach > 0.0 { place.reach } else { manners::COUNTER }) },
            _ => {
                let gusto = self.luck.between(0.75, 1.2);
                let late = 2.0 * self.luck.between(0.0, 16.0).floor() + self.luck.between(0.0, 0.07);
                Role::Dances { now: Dance::Groove(Groove::Steps), gusto, late }
            }
        }
    }

    /// Somebody comes to a place who looks like few others in the same room.
    fn arrive(&mut self, streets: &Streets, place: &Place, role: Role, sex: Option<Sex>, used: &mut HashMap<(usize, usize), usize>) {
        let room = usize::from(place.room);
        let score = |it: usize| {
            let times = |room: usize| used.get(&(it, room)).copied().unwrap_or(0);
            // The last one counts all rooms together.
            times(ROOMS) + 6 * times(room)
        };
        let fits = |it: &&usize| {
            let look: &Look = &streets.looks[**it];
            let staff = matches!(role, Role::Serves { .. } | Role::Guards { .. } | Role::Plays);
            let dressed = !staff || suits_staff(look);
            dressed && sex.is_none_or(|sex| look.sex == sex) && (!matches!(role, Role::Guards { .. }) || look.sex == Sex::Male)
        };
        let from: Vec<usize> = streets.street.iter().filter(fits).copied().collect();
        let least = from.iter().map(|&it| score(it)).min().unwrap_or(0);
        let few: Vec<usize> = from.into_iter().filter(|&it| score(it) <= least + 1).collect();
        if few.is_empty() {
            return;
        }
        let index = *self.luck.pick(&few);
        *used.entry((index, room)).or_default() += 1;
        *used.entry((index, ROOMS)).or_default() += 1;
        let mut luck = Luck::new(self.luck.draw());
        let look = &streets.looks[index];
        let mut clothes = dress(look, &mut luck);
        if matches!(role, Role::Serves { .. } | Role::Guards { .. }) {
            clothes = uniform(clothes);
        }
        let woman = look.sex == Sex::Female;
        let chance = luck.share();
        let at = self.stand.matrix().transform_point3(place.at);
        let level = self.stand.origin.y + floor(place);
        let (sin, cos) = place.turn.sin_cos();
        let heading = heading_of(self.stand.into * cos + self.stand.right * sin);
        let home = vec2(at.x, at.z);
        let steering = Steering { place: home, heading, ..Steering::default() };
        let manner = Manner {
            arms: luck.between(0.7, 1.1),
            hips: if woman { luck.between(1.2, 1.8) } else { luck.between(0.6, 1.0) },
            width: if woman { 0.034 } else { 0.056 },
            seed: chance,
            ..Manner::default()
        };
        let mut figure = Figure::new((index, look), streets.bones[index].clone(), clothes, manner, &steering, |_| level);
        figure.blow(None);
        let glass = match role {
            Role::Sits { .. } if room == CINEMA => None,
            Role::Sits { seat } if matches!(seat.chair, Chair::Table | Chair::Stool) => luck.chance(0.8).then_some(()),
            Role::Sits { .. } | Role::Stands { .. } => luck.chance(0.7).then_some(()),
            Role::Dances { .. } => luck.chance(0.22).then_some(()),
            _ => None,
        };
        let side = usize::from(luck.chance(0.75));
        let glass = glass.map(|()| (side, *luck.pick(&Glass::DRINKS)));
        let feels = match room {
            HALL => 1.0,
            CINEMA => 0.0,
            2 | 8 => 0.55,
            _ => 0.25,
        };
        self.guests.push(Guest {
            figure,
            role,
            room,
            woman,
            long: look.skirt.is_some_and(|it| it.low < look.bones[THIGH[0] + SHIN].at.y),
            home,
            heading,
            level,
            steering,
            chance,
            act: Act::Rests,
            since: 0.0,
            lasts: luck.between(0.3, 5.0),
            time: luck.between(0.0, 100.0),
            feels,
            shift: Vec2::ZERO,
            push: Vec2::ZERO,
            stares: 0.0,
            gaze: Vec2::ZERO,
            glass,
            group: None,
            last: None,
            fades: None,
            words: Words::new(&streets.voices, look, &mut luck),
            drawn: false,
            luck,
        });
    }

    /// Those who stand or sit close together talk to each other.
    fn meet(&mut self) {
        let talks = |it: &Guest| matches!(it.role, Role::Sits { .. } | Role::Stands { .. }) && it.room != CINEMA;
        for index in 0..self.guests.len() {
            let own = &self.guests[index];
            if own.group.is_some() || !talks(own) {
                continue;
            }
            // Whoever is close to one of them joins, up to five.
            let mut members = vec![index];
            let mut next = 0;
            while next < members.len() && members.len() < 5 {
                let from = &self.guests[members[next]];
                for (other, it) in self.guests.iter().enumerate() {
                    let close = it.home.distance(from.home) < 1.75 && (it.level - from.level).abs() < 0.5;
                    if close && members.len() < 5 && it.group.is_none() && talks(it) && !members.contains(&other) {
                        members.push(other);
                    }
                }
                next += 1;
            }
            if members.len() > 1 {
                for &it in &members {
                    self.guests[it].group = Some(self.groups.len());
                }
                let speaks = *self.luck.pick(&members);
                self.groups.push(Group { members, speaks, left: self.luck.between(1.0, 6.0) });
            }
        }
    }

    /// Moves on by `seconds` everybody whom one sees. `beat` counts those of the music.
    fn update(&mut self, player: &Player, view: &View, voices: &mut Voices, beat: f32, seconds: f32) {
        self.choose(view);
        for group in &mut self.groups {
            group.left -= seconds;
            if group.left < 0.0 {
                group.speaks = *self.luck.pick(&group.members);
                group.left = self.luck.between(2.8, 7.5);
            }
        }
        let faces: Vec<Vec3> = self.guests.iter().map(Guest::face).collect();
        let speakers: Vec<usize> = self.groups.iter().map(|it| it.speaks).collect();
        let sight = Sight { player, beat, faces: &faces, speakers: &speakers };
        let mut poses: Vec<Option<(Steering, Held)>> = Vec::with_capacity(self.guests.len());
        for (index, it) in self.guests.iter_mut().enumerate() {
            it.time += seconds;
            poses.push(it.drawn.then(|| it.pose(index, &sight, seconds)));
        }
        // Couples hold hands.
        for first in 1..self.guests.len() {
            if matches!(self.guests[first].role, Role::Pairs { who: 1, .. })
                && let [Some(a), Some(b)] = &mut poses[first - 1..=first]
            {
                let frames = [&*a, &*b].map(|(steering, _)| super::frame(steering));
                let mut hands = [0, 1].map(|it| [&a.1, &b.1][it].hands.map(|hand| frames[it].transform_point3(hand.at)));
                dance::join(&mut hands);
                for (it, (_, held)) in [a, b].into_iter().enumerate() {
                    let back = frames[it].inverse();
                    held.hands.iter_mut().zip(hands[it]).for_each(|(hand, at)| hand.at = back.transform_point3(at));
                }
            }
        }
        self.converse(player, voices, seconds);
        for (it, pose) in self.guests.iter_mut().zip(poses) {
            if let Some((steering, held)) = pose {
                it.hold(&steering, &held, seconds);
            }
        }
    }

    /// Finds out whom one can see through the doors between the rooms.
    fn choose(&mut self, view: &View) {
        let ahead = way_of(view.heading) * view.pitch.cos() + Vec3::Y * view.pitch.sin();
        // As wide as any screen, and a little more.
        let lens = rh::proj::directx::perspective((1.12 * view.fov).min(2.6), 2.4, 0.05, 400.0);
        let into = lens * rh::view::look_to_mat4(view.eye, ahead, Vec3::Y) * self.stand.matrix();
        let eye = self.stand.own(view.eye);
        let rooms = seen_from(eye, &into);
        self.indoors = !OUTSIDE.contains(&studio_town::club::room_of(eye));
        let mut near: Vec<(f32, usize)> = Vec::new();
        for (index, it) in self.guests.iter().enumerate() {
            let at = self.stand.own(vec3(it.home.x, it.level, it.home.y));
            let away = eye.distance(at + Vec3::Y);
            let far = SEEN[usize::from(!OUTSIDE.contains(&it.room))];
            // Couples get around, and are seen together.
            let wide = if matches!(it.role, Role::Pairs { .. }) { 1.9 } else { 0.75 };
            let (low, high) = (at - vec3(wide, 0.0, wide), at + vec3(wide, 2.2, wide));
            let corners: [Vec3; 8] = std::array::from_fn(|it| Vec3::select(glam::bvec3(it & 1 == 0, it & 2 == 0, it & 4 == 0), low, high));
            let shows = rooms[it.room].and_then(|room| Part::around(&corners, &into)?.both(room));
            if away < far && shows.is_some() {
                near.push((away, index));
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut seen = vec![false; self.guests.len()];
        near.iter().take(MOST).for_each(|&(_, index)| seen[index] = true);
        for (index, it) in self.guests.iter_mut().enumerate() {
            let other = match it.role {
                Role::Pairs { who: 0, .. } => index + 1,
                Role::Pairs { .. } => index - 1,
                _ => index,
            };
            let now = seen[index] || seen.get(other) == Some(&true);
            if now && !it.drawn {
                it.appears();
            }
            it.drawn = now;
        }
    }

    pub(super) fn photographers(&self) -> impl Iterator<Item = (&Figure, studio_core::Id)> {
        self.guests.iter().filter(|it| it.drawn && matches!(it.role, Role::Stands { .. } | Role::Dances { .. } | Role::Pairs { .. }))
            .map(|it| (&it.figure, self.club))
    }

    pub fn count(&self) -> usize {
        self.guests.iter().filter(|it| it.drawn).count()
    }

    pub fn show(&self, passers: &mut Passers) {
        for it in self.guests.iter().filter(|it| it.drawn) {
            it.figure.show(passers);
            it.holds(|side, glass| {
                let at = it.figure.now * manners::in_hand(&it.figure.bones, side, it.figure.joints());
                passers.glasses.push((at, glass));
            });
        }
    }

    /// Takes from the way that somebody goes what would lead them into the guests, who give
    /// way a little if they stand or dance.
    pub fn bump(&mut self, feet: Vec3, wish: &mut Vec2, velocity: &mut Vec3) {
        let place = vec2(feet.x, feet.z);
        for it in self.guests.iter_mut().filter(|it| (feet.y - it.level).abs() < 1.3) {
            let sits = matches!(it.role, Role::Sits { .. });
            let away = place - it.steering.place;
            let far = away.length();
            if far > if sits { 0.40 } else { 0.50 } {
                continue;
            }
            let way = away / far.max(1e-3);
            *wish += way * (-wish.dot(way)).max(0.0);
            let toward = -(velocity.x * way.x + velocity.z * way.y);
            if toward > 0.0 {
                velocity.x += way.x * toward;
                velocity.z += way.y * toward;
                if !sits {
                    it.push = (it.push - way * (0.20 + 0.30 * toward)).clamp_length_max(1.2);
                }
                it.stares = it.stares.max(1.8);
                it.words.is_shoved(toward);
            }
        }
    }
}

/// How somebody holds themselves at a beat who dances without having learned it, and is no guest
/// of a club: one of four dances, with so much `gusto`, and `left` as for [`dance::groove`].
pub(super) fn grooving(bones: &super::Bones, which: usize, beat: f32, gusto: f32, left: f32) -> studio_assets::people::Posture {
    let which = [Groove::Steps, Groove::Sways, Groove::Bounces, Groove::Reaches][which % 4];
    let mut placed = Vec::new();
    let posture = dance::groove(which, bones, beat, gusto, left, &mut placed).posture(bones, 0.0, &mut placed);
    studio_assets::people::Posture { turns: posture.turns, hips: posture.hips }
}

/// How high the floor is below a place, in the club's own axes. Whoever stands is on it.
fn floor(place: &Place) -> f32 {
    if !matches!(place.what.as_str(), "sit" | "dine" | "stool") {
        return place.at.y;
    }
    [4.70, 0.30, 0.06, 0.0].into_iter().find(|it| place.at.y - it > 0.30).unwrap_or(0.0)
}

impl Guest {
    /// Where their eyes are, more or less.
    fn face(&self) -> Vec3 {
        let high = match self.role {
            Role::Sits { seat } => seat.high + 0.76,
            _ => 1.58,
        };
        vec3(self.steering.place.x, self.level + high, self.steering.place.y)
    }

    /// They come into view, and forget how they moved when one saw them last.
    fn appears(&mut self) {
        (self.last, self.fades) = (None, None);
        self.shift = Vec2::ZERO;
        self.push = Vec2::ZERO;
    }

    fn mood(&self, beat: f32) -> Mood {
        Mood {
            act: self.act,
            since: self.since,
            lasts: self.lasts,
            time: self.time,
            beat,
            feels: self.feels,
            gaze: self.gaze,
            chance: self.chance,
            glass: self.glass,
        }
    }

    /// Where they are and how they hold themselves, `seconds` after the last time.
    fn pose(&mut self, index: usize, sight: &Sight<'_>, seconds: f32) -> (Steering, Held) {
        self.since += seconds;
        self.look(index, sight, seconds);
        self.give_way(sight, seconds);
        let speaks = self.group.is_some_and(|it| sight.speakers[it] == index);
        if self.since >= self.lasts || speaks && matches!(self.act, Act::Rests | Act::Nods) {
            self.go_on(speaks);
        }
        let bones = self.figure.bones.clone();
        let mut placed = Vec::new();
        let home = self.home + self.shift;
        let mut steering = Steering { place: home, heading: self.heading, ..Steering::default() };
        let mood = self.mood(sight.beat);
        let held = match self.role {
            Role::Pairs { dance, who, late } => {
                let moment = dance::recorded(dance, who, sight.beat - late, &bones, &mut placed);
                self.dances(moment, &mut steering, seconds)
            }
            Role::Dances { now, gusto, late, .. } => {
                let beat = sight.beat - late;
                let mut moment = match now {
                    Dance::Recorded(which) => dance::recorded(which, 0, beat, &bones, &mut placed),
                    Dance::Groove(which) => {
                        let left = match (which, self.glass) {
                            // Nobody lifts a full glass over their head.
                            (Groove::Bounces, Some((side, _))) => super::bones::SIDES[1 - side],
                            _ if self.chance > 0.5 => 1.0,
                            _ => -1.0,
                        };
                        let held = dance::groove(which, &bones, beat, gusto, left, &mut placed);
                        Moment { at: Vec2::ZERO, facing: 0.0, held }
                    }
                };
                if let Some((side, glass)) = self.glass {
                    let own = super::bones::SIDES[side];
                    moment.held.trunk(&bones, 0.0, &mut placed);
                    let shoulder = placed[super::bones::SHOULDER[side] + super::bones::ARM].place;
                    let rests = shoulder + vec3(0.01 * own, -0.20 + 0.02 * dance::pulse(beat + 0.4), 0.30) * bones.measures.scale;
                    manners::drinks(&bones, &mut moment.held, (side, glass), rests, 0.0, &mut placed);
                }
                self.dances(moment, &mut steering, seconds)
            }
            Role::Plays => manners::plays(&bones, &mood, DESK, &mut placed),
            Role::Sits { seat } => manners::sits(&bones, &seat, &mood, [self.woman, self.long], &mut placed),
            Role::Serves { goes } => {
                let mut held = self.walks(goes, seconds);
                steering = self.steering;
                if self.steering.speed < 0.05 {
                    manners::serves(&bones, &mut held, &mood, &mut placed);
                }
                held
            }
            Role::Stands { leans } => {
                let mut held = self.stays(&mut steering, &Gesture::default(), seconds);
                manners::stands(&bones, &mut held, &mood, leans, &mut placed);
                held
            }
            Role::Grooms => {
                let mut held = self.stays(&mut steering, &Gesture::default(), seconds);
                manners::grooms(&bones, &mut held, &mood, &mut placed);
                held
            }
            Role::Guards { doing } => {
                let gesture = doing.at(self.since, self.chance);
                self.stays(&mut steering, &gesture, seconds)
            }
        };
        self.steering = steering;
        (steering, held)
    }

    /// Puts a moment of a dance in its place, and fades over from what they danced before.
    fn dances(&mut self, moment: Moment, steering: &mut Steering, seconds: f32) -> Held {
        let mut shown = moment;
        if let Some((from, left)) = &mut self.fades {
            *left -= seconds / 0.6;
            shown = moment.toward(from, ease(left.clamp(0.0, 1.0)));
            if *left <= 0.0 {
                self.fades = None;
            }
        }
        self.last = Some(shown);
        let ahead = way_of(self.heading);
        let ahead = vec2(ahead.x, ahead.z);
        steering.place += ahead * shown.at.y - right_of(ahead) * shown.at.x;
        steering.heading = (self.heading - shown.facing).rem_euclid(TAU);
        shown.held
    }

    /// Stands on their own feet, which make a step where somebody pushes them.
    fn stays(&mut self, steering: &mut Steering, gesture: &Gesture, seconds: f32) -> Held {
        steering.gaze = self.gaze;
        steering.drift = self.push;
        self.stand_with(steering, gesture, seconds)
    }

    fn stand_with(&mut self, steering: &Steering, gesture: &Gesture, seconds: f32) -> Held {
        let figure = &mut self.figure;
        let level = self.level;
        figure.gait.update(&figure.bones, steering, gesture, |_| level, seconds, &mut figure.placed);
        Held::of(&figure.bones, &figure.placed, figure.gait.level())
    }

    /// Goes along behind the bar to a place so many metres to the right of their own, and
    /// turns to the guests once they are there.
    fn walks(&mut self, goes: f32, seconds: f32) -> Held {
        let ahead = way_of(self.heading);
        let goal = self.home + right_of(vec2(ahead.x, ahead.z)) * goes;
        let mut steering = self.steering;
        let way = goal - steering.place;
        let far = way.length();
        let walks = far > if steering.speed > 0.05 { 0.10 } else { 0.35 };
        let facing = if walks { heading_of(vec3(way.x, 0.0, way.y)) } else { self.heading };
        let turn = turn_between(steering.heading, facing);
        steering.turning += ((turn * 3.6).clamp(-3.0, 3.0) - steering.turning) * smoothing(seconds, 0.12);
        steering.heading = (steering.heading + steering.turning * seconds).rem_euclid(TAU);
        let speed = if walks { (0.4 + far).min(1.0) * (1.15 - turn.abs() / 1.2).clamp(0.0, 1.0) } else { 0.0 };
        steering.speed = approach(steering.speed, speed, 2.2 * seconds);
        steering.gaze = if walks { Vec2::ZERO } else { self.gaze };
        steering.drift = Vec2::ZERO;
        steering.place += steering.velocity() * seconds;
        self.steering = steering;
        if walks {
            // What they do next begins when they are there.
            self.since = 0.0;
        }
        self.stand_with(&steering, &Gesture::default(), seconds)
    }

    /// What somebody does next.
    fn go_on(&mut self, speaks: bool) {
        self.since = 0.0;
        let luck = &mut self.luck;
        let (act, [low, high]) = match &mut self.role {
            Role::Pairs { .. } | Role::Grooms => (Act::Rests, [20.0, 40.0]),
            Role::Dances { now, .. } => {
                // Another dance after a while, faded over from the last one.
                let grooves = if self.woman {
                    [Groove::Sways, Groove::Sways, Groove::Steps, Groove::Reaches]
                } else {
                    [Groove::Steps, Groove::Bounces, Groove::Steps, Groove::Sways]
                };
                let recorded = if self.glass.is_some() { 0.0 } else { 0.5 };
                *now = if luck.chance(recorded) {
                    Dance::Recorded(COUPLES + luck.between(0.0, 3.0) as usize % 3)
                } else {
                    Dance::Groove(*luck.pick(&grooves))
                };
                self.fades = self.last.map(|it| (it, 1.0));
                (Act::Rests, [8.0, 20.0])
            }
            Role::Plays => match self.act {
                Act::Mixes if luck.chance(0.6) => (Act::Lifts, [4.0, 8.0]),
                Act::Mixes => (Act::Cues, [3.5, 6.5]),
                _ => (Act::Mixes, [6.0, 13.0]),
            },
            Role::Serves { goes } => {
                if luck.chance(0.45) {
                    *goes = luck.between(-1.3, 1.3);
                }
                match luck.share() {
                    it if it < 0.22 => (Act::Wipes, [4.0, 7.0]),
                    it if it < 0.44 => (Act::Shakes, [3.2, 4.8]),
                    it if it < 0.64 => (Act::Pours, [3.0, 3.8]),
                    it if it < 0.80 => (Act::Hands, [2.6, 3.2]),
                    _ => (Act::Rests, [3.0, 6.0]),
                }
            }
            Role::Guards { doing } => {
                *doing = if *doing == Doing::Fold { *luck.pick(&[Doing::Nothing, Doing::Around, Doing::Watch]) } else { Doing::Fold };
                let lasts = doing.lasts(self.chance);
                (Act::Rests, [lasts, lasts])
            }
            Role::Sits { .. } | Role::Stands { .. } => {
                if speaks {
                    (Act::Talks, [3.0, 6.5])
                } else if self.glass.is_some() && self.act != Act::Drinks && luck.chance(0.33) {
                    (Act::Drinks, [3.3, 4.2])
                } else if luck.chance(0.75 * self.feels) {
                    (Act::Nods, [5.0, 12.0])
                } else {
                    (Act::Rests, [2.5, 7.0])
                }
            }
        };
        self.act = act;
        self.lasts = luck.between(low, high + 1e-3);
    }

    /// Steps aside for the player, and back again once they are gone.
    fn give_way(&mut self, sight: &Sight<'_>, seconds: f32) {
        self.shift += self.push * seconds;
        self.shift = self.shift.clamp_length_max(0.55);
        self.push *= 1.0 - smoothing(seconds, 0.22);
        let feet = sight.player.feet;
        let close = vec2(feet.x, feet.z).distance(self.home) < 0.95 && (feet.y - self.level).abs() < 1.5;
        if !close && self.push.length() < 0.05 && self.shift != Vec2::ZERO {
            let back = self.shift.clamp_length_max(1.0) * (-1.6);
            self.push = back.clamp_length_max(0.5);
            if self.shift.length() < 0.01 {
                (self.shift, self.push) = (Vec2::ZERO, Vec2::ZERO);
            }
        }
    }

    /// At whoever speaks, at the player who comes close, or just ahead.
    fn look(&mut self, index: usize, sight: &Sight<'_>, seconds: f32) {
        let eyes = self.face();
        let own = vec2(eyes.x, eyes.z);
        let toward = |at: Vec3, most: f32| {
            let way = vec2(at.x, at.z) - own;
            let turn = turn_between(self.steering.heading, heading_of(vec3(way.x, 0.0, way.y)));
            (turn.abs() < most).then(|| vec2(-turn.clamp(-1.1, 1.1), ((at.y - eyes.y) / way.length().max(0.3)).atan().clamp(-0.6, 0.45)))
        };
        let player = sight.player.feet + Vec3::Y * 1.56;
        let away = player.distance(eyes);
        let (reach, often) = match self.role {
            Role::Guards { .. } => (7.0, 1.0),
            Role::Serves { .. } => (3.2, 0.5),
            Role::Plays => (6.0, 0.02),
            Role::Grooms | Role::Pairs { .. } => (0.0, 0.0),
            _ => (3.0, 0.12),
        };
        self.stares -= seconds;
        if away < reach && self.stares <= 0.0 && sight.player.on_foot && self.luck.chance(often * seconds) {
            self.stares = self.luck.between(0.9, 2.6);
        }
        let wander = vec2(0.30 * (self.time * 0.37 + self.chance * 9.0).sin(), 0.05 * (self.time * 0.61).sin());
        let speaker = self.group.map(|it| sight.speakers[it]);
        let wants = if self.stares > 0.0 {
            toward(player, 1.5)
        } else if let Some(speaker) = speaker.filter(|&it| it != index) {
            toward(sight.faces[speaker], 1.7).map(|it| it + 0.25 * wander)
        } else if speaker.is_some() {
            // Whoever speaks looks from one to the other.
            Some(1.6 * wander)
        } else {
            None
        };
        // From a railing they look down.
        let down = if matches!(self.role, Role::Stands { leans: Some(high) } if is_railing(high)) { -0.42 } else { -0.04 };
        let wants = wants.unwrap_or(wander + vec2(0.0, down));
        self.gaze += (wants - self.gaze) * smoothing(seconds, 0.20);
    }

    fn hold(&mut self, steering: &Steering, held: &Held, seconds: f32) {
        let bones = self.figure.bones.clone();
        let mut placed: Vec<Joint> = Vec::new();
        let posture = held.posture(&bones, self.level, &mut placed);
        self.figure.hold(posture, steering, self.level, false, seconds);
    }

    /// Tells what they hold, and in which hand.
    fn holds(&self, mut tell: impl FnMut(usize, Glass)) {
        if let Some((side, glass)) = self.glass {
            tell(side, glass);
        }
        if let Role::Serves { .. } = self.role
            && self.steering.speed < 0.05
            && self.since > 0.12
            && self.lasts - self.since > 0.12
        {
            let side = usize::from(self.chance > 0.15);
            match self.act {
                Act::Shakes => tell(side, Glass::Shaker),
                Act::Pours => {
                    tell(side, Glass::Bottle);
                    tell(1 - side, Glass::Tumbler);
                }
                Act::Hands => tell(side, *Glass::DRINKS.get((self.chance * 97.0) as usize % Glass::DRINKS.len()).unwrap_or(&Glass::Tumbler)),
                _ => {}
            }
        }
    }
}

impl Streets {
    /// Whether anybody at the club can be seen.
    pub fn is_watched(&self) -> bool {
        self.party.as_ref().is_some_and(|it| it.count() > 0)
    }

    /// Fills a club with guests as long as the player is close to it, and lets them dance.
    pub fn celebrate(&mut self, around: &Surroundings, player: &Player, view: &View, beat: f32, seconds: f32) {
        if self.street.is_empty() {
            return;
        }
        if self.party.as_ref().is_some_and(|it| it.stand.away(player.feet) > GOES) {
            self.party = None;
        }
        // Clubs are few, and nobody moves fast enough to miss one in a second.
        self.looks_around -= seconds;
        if self.party.is_none() && self.looks_around <= 0.0 {
            self.looks_around = 0.7;
            let clubs = around.land.settled.lots.iter().filter(|it| it.kind == BuildingKind::NightClub);
            let close = clubs.map(|it| (Stand::of(it).away(player.feet), it)).filter(|it| it.0 < COMES);
            if let Some((_, lot)) = close.min_by(|a, b| a.0.total_cmp(&b.0)) {
                self.party = Some(Party::new(lot, self));
            }
        }
        if let Some(party) = &mut self.party {
            party.update(player, view, &mut self.voices, beat, seconds);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use studio_core::{Building, HeightField, Network, Scene, Swell};
    use studio_town::Settled;

    use crate::land::Land;

    /// Those of the library, once it has been prepared.
    pub(super) fn looks() -> Option<Vec<Look>> {
        let file = studio_assets::library_folder().join(studio_assets::crowd::FILE);
        studio_assets::crowd::wardrobe(&file).ok().map(|it| it.looks(1))
    }

    fn club() -> Surroundings {
        let mut scene = Scene::new(1024.0);
        scene.buildings.push(Building::new(BuildingKind::NightClub, vec2(64., 64.), 0., 1));
        let heights = Arc::new(HeightField::level(1024.0, 513));
        let roads = Arc::new(Network::default());
        let settled = Arc::new(Settled::new(&scene, &roads, &heights, &[]));
        let land = Land { heights, roads, settled, sea: None, pools: Vec::new(), swell: Swell::default() };
        Surroundings::new(Arc::new(land))
    }

    /// A minute in the middle of every room: feet stay on the floor, nobody leaves their
    /// place, and nobody jumps.
    #[test]
    fn a_minute_with_the_guests() {
        let Some(looks) = looks() else { return };
        let around = club();
        let stand = Stand::of(&around.land.settled.lots[0]);
        let mut streets = Streets::new(looks, 7);
        let mut drawn = 0;
        for (room, sight) in plan().views.iter().enumerate() {
            let eye = stand.matrix().transform_point3(sight.eye);
            let feet = eye - Vec3::Y * 1.6;
            let player = Player { feet, velocity: Vec2::ZERO, on_foot: true, car: None, door: None, parked: false };
            let mut before: HashMap<usize, (Vec3, f32)> = HashMap::new();
            for step in 0..240 {
                let seconds = 1.0 / 30.0;
                let view = View { eye, heading: step as f32 / 240.0 * TAU, pitch: -0.1, fov: 1.0 };
                streets.celebrate(&around, &player, &view, step as f32 * seconds * 2.0, seconds);
                let party = streets.party.as_ref().expect("the club is close");
                for (index, it) in party.guests.iter().enumerate().filter(|it| it.1.drawn) {
                    drawn += 1;
                    assert!(it.steering.place.distance(it.home) < 1.9, "room {room}: guest {index} is {} from home", it.steering.place - it.home);
                    let joints = it.figure.joints();
                    let lowest = joints.iter().map(|it| it.place.y).fold(f32::MAX, f32::min) - it.level;
                    assert!((-0.06..0.5).contains(&lowest), "room {room}: the lowest bone of guest {index} is at {lowest}, {:?}", it.role);
                    let head = it.figure.now.transform_point3(joints[super::super::bones::HEAD].place);
                    if let Some((at, when)) = before.insert(index, (head, step as f32))
                        && (step as f32 - when - 1.0).abs() < 0.1
                    {
                        assert!(at.distance(head) < 0.16, "room {room}: the head of guest {index} jumps by {}, {:?} {:?}", at.distance(head), it.role, it.act);
                    }
                }
            }
        }
        assert!(drawn > 20_000, "only {drawn} guests in all pictures");
    }

    /// Also right in front of the shoulder, where the arm is folded up. Nobody reaches their own armpit
    /// from behind.
    #[test]
    fn hands_get_where_they_are_told_to_go() {
        use super::super::bones::{ARM, HAND, SHOULDER, SIDES};
        let Some(looks) = looks() else { return };
        for look in looks.iter().step_by(5) {
            let bones = super::super::Bones::new(look);
            let mut placed = Vec::new();
            bones.placed(&bones.relaxed(), &mut placed);
            let stands = Held::of(&bones, &placed, 0.0);
            let shoulders = SHOULDER.map(|it| placed[it + ARM].place);
            for (side, own) in SIDES.into_iter().enumerate() {
                for away in [0.13, 0.20, 0.30, 0.42] {
                    for way in [vec3(0.1 * own, -1.0, 0.0), vec3(0.1 * own, -0.9, -0.3), vec3(0.0, -0.7, 0.7), vec3(-0.4 * own, 0.1, 0.9)] {
                        if away < 0.2 && way.z < 0.0 {
                            continue;
                        }
                        let at = shoulders[side] + way.normalize() * away * bones.measures.scale;
                        let mut held = stands;
                        held.hands[side].at = at;
                        held.hands[side].bends = vec3(0.60 * own, -0.75, -0.40);
                        held.posture(&bones, 0.0, &mut placed);
                        let hand = placed[SHOULDER[side] + HAND].place;
                        assert!(hand.distance(at) < 0.03, "side {side}, {away} m towards {way}: the hand is {:.2} m away", hand.distance(at));
                    }
                }
            }
        }
    }

    #[test]
    fn a_glass_that_stands_upright_is_upright_in_the_hand() {
        let Some(looks) = looks() else { return };
        for look in looks.iter().step_by(5) {
            manners::check_glass(&super::super::Bones::new(look));
        }
    }
}
