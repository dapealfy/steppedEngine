//! Those who watch the dance. From five o'clock on they come down between the seats, some together, and leave again when it is
//! over. Far more seats stay empty than are taken. A few have been there since the morning, for the view.

use std::collections::HashMap;
use std::f32::consts::TAU;

use glam::{Mat3, Quat, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use studio_assets::crowd::{InHand, Sex, phone_in_hand};
use studio_core::cliff_temple::{AISLES, ARRIVE, SEATS, TIER};

use super::fire::{KICKS, kicked};
use super::poses::{Arms, arms};
use super::ways::{Course, DEEP, OWN, ROOM, Walk, arc, facing, ground, middle, spot};
use super::{Body, LONG, Luck, Streets, during};
use crate::crowd::bones::{NECK, SHIN, THIGH};
use crate::crowd::party::manners::{self, Act, Chair, Mood, Seat, ease};
use crate::crowd::rise::End;
use crate::crowd::Bones;
use crate::math::{heading_of, smoothing, turn_between};

/// So many of them there are, and so many of those come in the morning.
const COUNT: usize = 66;
const EARLY: usize = 13;
/// When those do, in seconds before the show, and when the first and the last of the others come.
const MORNING: f32 = -1230.0;
const COMES: [f32; 2] = [-118.0, -44.0];
/// What it is where the sun stands still: after the morning, and long before the others come.
pub const STILL: f32 = -600.0;
/// From when to when they get up.
const LEAVES: [f32; 2] = [LONG + 8.0, LONG + 42.0];
/// Metres a second, and seconds that sitting down takes.
const WALKS: f32 = 1.15;
const DOWN: f32 = 1.2;
/// The ways to the walk behind the seats, from where nobody sees who sets out there.
const WAYS: [[Vec2; 2]; 2] = [[vec2(40.5, 27.0), vec2(18.8, 18.6)], [vec2(50.0, -2.0), vec2(26.2, -0.4)]];

pub struct Guest {
    pub body: Body,
    course: Course,
    /// When they sit down and when they get up.
    sits: [f32; 2],
    /// Where they sit, and how high the floor below their feet is.
    seat: Vec2,
    level: f32,
    /// Whether it is a woman, and whether her skirt ends below the knees.
    wears: [bool; 2],
    chance: f32,
    act: Act,
    since: f32,
    lasts: f32,
    time: f32,
    gaze: Vec2,
    /// How a phone lies in the right hand of those who film it.
    films: Option<InHand>,
    luck: Luck,
}

/// A place in a row for each of them, side by side for those who belong together: the row, and radians to the north.
fn seats(luck: &mut Luck) -> Vec<Vec<(usize, f32)>> {
    let mut groups: Vec<Vec<(usize, f32)>> = Vec::new();
    let mut count = 0;
    for _ in 0..4000 {
        if count >= COUNT {
            break;
        }
        // Most want to sit in the middle, and not too far up.
        let row = 1 + (11.5 * luck.share().powf(1.25)) as usize;
        let away = SEATS[0] + DEEP * row as f32;
        let first = 1.45 * (luck.share() - luck.share());
        let group: Vec<(usize, f32)> = (0..1 + (3.6 * luck.share()) as usize).map(|it| (row, first + 0.70 * it as f32 / away)).collect();
        let free = |&(row, turn): &(usize, f32)| {
            let others = groups.iter().flatten().all(|it| it.0 != row || (it.1 - turn).abs() * away > 1.05);
            let taken = (OWN.0 - 1..=OWN.0 + 1).contains(&row) && (turn - OWN.1).abs() * away < ROOM;
            others && !taken && turn.abs() < 1.55 && AISLES.iter().all(|it| (turn.abs() - it).abs() * away > 1.05)
        };
        if group.iter().all(free) {
            count += group.len();
            groups.push(group);
        }
    }
    groups
}

pub fn all(streets: &Streets, luck: &mut Luck) -> Vec<Guest> {
    let mut used = HashMap::new();
    let mut all: Vec<Guest> = Vec::new();
    for group in seats(luck) {
        let comes = if all.len() < EARLY { MORNING } else { luck.between(COMES[0], COMES[1]) };
        let goes = luck.between(LEAVES[0], LEAVES[1]);
        let (way, arrive) = if group[0].1 < -0.35 { (WAYS[0], ARRIVE[0]) } else { (WAYS[1], ARRIVE[1]) };
        for (index, &(row, turn)) in group.iter().enumerate() {
            let Some((look, clothes)) = streets.a_visitor(&mut used, luck) else { return all };
            let about = &streets.looks[look];
            // Down between the seats, and along the row to their own.
            let near = SEATS[0] + DEEP * row as f32;
            let (stands, seat) = (spot(near - 0.28, turn), spot(near + 0.22, turn));
            let aisle = AISLES.iter().flat_map(|it| [*it, -*it]).min_by(|a, b| (a - turn).abs().total_cmp(&(b - turn).abs())).unwrap_or(0.0);
            let mut line = way.to_vec();
            line.extend(arc(25.6, arrive, aisle));
            line.extend(arc(near - 0.28, aisle, turn));
            let faces = facing(stands, Vec2::ZERO);
            let own = 1.3 * index as f32;
            let back: Vec<Vec2> = line.iter().rev().copied().collect();
            let comes = Walk::new(comes + own, WALKS, line.clone(), [facing(line[0], line[1]), faces]);
            let sits = [comes.until + 0.05, goes + own];
            let ends = facing(back[back.len() - 2], back[back.len() - 1]);
            let leaves = Walk::new(goes + own + DOWN, WALKS, back, [faces, ends]);
            let mut body = Body::new(streets, (look, about), comes.at(-1e4), luck);
            body.figure.clothes = clothes;
            let woman = about.sex == Sex::Female;
            all.push(Guest {
                body,
                course: Course(vec![comes, leaves]),
                sits,
                seat,
                level: ground(stands),
                wears: [woman, about.skirt.is_some_and(|it| it.low < about.bones[THIGH[0] + SHIN].at.y)],
                chance: luck.share(),
                act: Act::Rests,
                since: 0.0,
                lasts: luck.between(0.3, 5.0),
                time: luck.between(0.0, 60.0),
                gaze: Vec2::ZERO,
                films: luck.chance(0.2).then(|| phone_in_hand(&about.bones, 1)).flatten(),
                luck: Luck::new(luck.draw()),
            });
        }
    }
    all
}

/// The right hand of somebody who holds up a phone like that, with its screen towards the eyes.
fn holding_up(bones: &Bones, hand: &InHand, neck: Vec3) -> End {
    let size = bones.measures.scale;
    let (up, out) = (vec3(0.0, 0.985, 0.17), vec3(0.0, 0.17, -0.985));
    let wants = Mat3::from_cols(up.cross(out), up, out);
    let is = Mat3::from_cols(hand.up.cross(hand.out), hand.up, hand.out);
    let turn = Quat::from_mat3(&(wants * is.transpose()));
    let at = neck + vec3(-0.05, 0.075, 0.40) * size - turn * (hand.middle - bones.at[hand.bone]);
    End { at, turn, bends: vec3(-0.62, -0.75, -0.15) }
}

impl Guest {
    pub fn is_there(&self, clock: f32) -> bool {
        let walks = &self.course.0;
        walks[0].from <= clock && clock < walks[1].until
    }

    /// Goes on, and looks at something while they sit.
    pub fn go_on(&mut self, clock: f32, looks: Vec3, seconds: f32) {
        if !self.is_there(clock) {
            self.body.stands = false;
            return;
        }
        self.time += seconds;
        let steering = self.course.at(clock);
        let down = ((clock - self.sits[0]) / DOWN).clamp(0.0, 1.0).min(1.0 - ((clock - self.sits[1]) / DOWN).clamp(0.0, 1.0));
        let show = (-1.0..LONG + 6.0).contains(&clock);
        self.body.figure.mien.smile = if show { 0.35 + 0.5 * self.chance } else { 0.15 };
        if down <= 0.0 {
            let (held, level) = self.body.on_feet(&steering, seconds);
            self.body.hold(&held, &steering, level, seconds);
            return;
        }
        self.look(clock, looks, seconds);
        let bones = self.body.figure.bones.clone();
        let mut placed = Vec::new();
        let mood = Mood { act: self.act, since: self.since, lasts: self.lasts, time: self.time, beat: 0.0, feels: 0.0, gaze: self.gaze, chance: self.chance, glass: None };
        let bench = Seat { chair: Chair::Table, high: TIER, arms: [None; 2], back: [None; 2] };
        let mut held = manners::sits(&bones, &bench, &mood, self.wears, &mut placed);
        if self.act != Act::Talks {
            held.hands = arms(&bones, &held, Arms::Thighs, 0.0, &mut placed);
        }
        let films = self.films.map_or(0.0, |_| self.films_now(clock));
        if let Some(hand) = &self.films
            && films > 0.0
        {
            held.trunk(&bones, 0.0, &mut placed);
            held.hands[1] = held.hands[1].toward(&holding_up(&bones, hand, placed[NECK].place), films);
        }
        let claps = self.claps(clock) * (1.0 - films);
        if claps > 0.0 {
            let fast = 3.0 + 1.3 * self.chance;
            let to = arms(&bones, &held, Arms::Claps(0.5 - 0.5 * (TAU * fast * self.time).cos()), 0.0, &mut placed);
            held.hands = [0, 1].map(|side| held.hands[side].toward(&to[side], claps));
            held.curl *= 1.0 - 0.7 * claps;
        }
        let (mut place, mut level) = (steering, self.level);
        if down < 1.0 {
            let (up, own) = self.body.on_feet(&steering, seconds);
            held = up.toward(&held, ease(down));
            level = own + (level - own) * down;
        } else {
            self.body.stands = false;
        }
        place.place = steering.place.lerp(self.seat, ease(down));
        self.body.hold(&held, &place, level, seconds);
        if films > 0.5 {
            self.body.figure.phone = Some(1);
        }
    }

    /// How far a phone is up. Nobody films all of it.
    fn films_now(&self, clock: f32) -> f32 {
        let own = 6.0 * self.chance;
        [[3.0, 21.0], [43.0, 58.0], [66.0, 79.0], [84.0, 105.0]].map(|[from, until]| during(clock, [from + own, until - own], 0.6)).into_iter().fold(0.0, f32::max)
    }

    /// How much they clap: a few after every kick, and all of them at the end.
    fn claps(&self, clock: f32) -> f32 {
        let own = 2.2 * self.chance;
        let kicks = (0..KICKS).filter(|it| (self.chance * 7.0 + *it as f32 * 0.37).fract() < 0.22).map(|it| during(clock, [kicked(it) + 0.4, kicked(it) + 2.3], 0.4));
        let whole = [[61.6 + own, 66.0 + own], [106.0 + own, 109.4 + own], [112.4 + 0.5 * own, LONG + 5.0 + 1.5 * own]].map(|it| during(clock, it, 0.5));
        whole.into_iter().chain(kicks).fold(0.0, f32::max)
    }

    /// Before it begins they talk and look around. Then they follow what happens on the stage.
    fn look(&mut self, clock: f32, looks: Vec3, seconds: f32) {
        let show = (0.0..LONG + 4.0).contains(&clock);
        self.since += seconds;
        if self.since > self.lasts || show && self.act == Act::Talks {
            self.since = 0.0;
            self.act = if !show && self.act == Act::Rests && self.luck.chance(0.4) { Act::Talks } else { Act::Rests };
            self.lasts = self.luck.between(2.5, 7.0);
        }
        let at = self.seat + middle();
        let eyes = vec3(at.x, self.level + TIER + 0.76, at.y);
        let way = looks - eyes;
        let turn = turn_between(facing(self.seat, Vec2::ZERO), heading_of(way));
        let wander = vec2(0.55 * (self.time * 0.31 + self.chance * 9.0).sin(), 0.06 * (self.time * 0.61).sin());
        let wants = if show { vec2(-turn, (way.y / way.xz().length().max(1.0)).atan()) + 0.12 * wander } else { wander };
        self.gaze += (wants.clamp(vec2(-1.0, -0.7), vec2(1.0, 0.4)) - self.gaze) * smoothing(seconds, 0.35);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crowd::Steering;

    /// They come in time and leave, sit beside each other but not on each other's laps, and leave many seats empty.
    #[test]
    fn they_find_their_seats_in_time() {
        let Some(streets) = crate::crowd::kecak::tests::streets() else { return };
        let all = all(&streets, &mut Luck::new(7));
        assert!((60..=72).contains(&all.len()), "{} of them", all.len());
        for (index, it) in all.iter().enumerate() {
            assert!(it.sits[0] + DOWN < 0.0, "sits at {}", it.sits[0]);
            assert!(it.course.0[1].until < 0.45 * 720.0, "gone at {}", it.course.0[1].until);
            assert!((ground(it.seat) - it.level - TIER).abs() < 0.01, "a seat {} above the floor", ground(it.seat) - it.level);
            for other in &all[index + 1..] {
                assert!(it.seat.distance(other.seat) > 0.6, "{} and {}", it.seat, other.seat);
            }
            // Nobody walks through the air, or up a wall.
            let walk = &it.course.0[0];
            let steps: Vec<Steering> = (0..=600).map(|step| walk.at(walk.from + (walk.until - walk.from) * step as f32 / 600.0)).collect();
            for pair in steps.windows(2) {
                let rises = (ground(pair[1].place) - ground(pair[0].place)).abs();
                assert!(rises < 0.47, "{rises} m at {}", pair[1].place);
            }
        }
        assert!(all.iter().filter(|it| it.is_there(STILL)).count() >= EARLY);
        assert!(all.iter().all(|it| it.is_there(20.0) && !it.is_there(500.0)));
    }
}
