//! The four who dance the story: Rama and Sita, Ravana who takes her away, and the white monkey who climbs over the gate,
//! gets caught in the ring of fire and kicks his way out of it.

use glam::{Vec2, vec2};
use studio_core::cliff_temple::ARENA;
use studio_core::right_of;

use super::clips::Clip;
use super::fire::{KICKS, ROUND, aim, how, kicked};
use super::poses::{Arms, Bend, arms, bends, perches};
use super::ways::{TO_GATE, TO_SEATS, Walk, ground, spot, step};
use super::{Body, LONG, Luck, Streets, during};
use crate::crowd::party::dance::Moment;
use crate::crowd::{Bones, Steering};

/// Seconds in which one thing that somebody does goes over into the next.
const FADES: f32 = 0.30;
/// Metres above the paving of the ledge of the gate on which he crouches, and where on it that is.
const LEDGE: f32 = 2.69;
const PERCH: Vec2 = vec2(-15.55, -1.68);
/// He jumps down from there within so many seconds, to this place.
const JUMPS: f32 = 0.95;
const LANDS: Vec2 = vec2(-13.2, -1.5);
/// When all four stand in front of the seats, and when they leave.
const BOWS: [f32; 2] = [114.2, 118.0];
const LEAVES: f32 = LONG + 13.5;

enum Act {
    /// Goes somewhere, with the arms so far as dancers carry them.
    Goes(Walk, f32),
    /// Does something that was recorded, from a second of it on and so many times as fast. He or she gets around only a part
    /// of what the recording does.
    Plays { clip: Clip, begins: f32, pace: f32, reach: f32, at: Vec2, heading: f32 },
    /// Stands in front of the seats at the end.
    Stands(Vec2),
    /// Comes up behind the gate, crouches on it and jumps down.
    Climbs,
    Perches,
    Jumps,
}

pub struct Dancer {
    /// Whom they play.
    pub name: &'static str,
    pub body: Body,
    /// What they do from which second on.
    acts: Vec<(f32, Act)>,
    /// From when to when they are there.
    there: Vec<[f32; 2]>,
    now: usize,
    last: Option<Moment>,
    fades: Option<(Moment, f32)>,
}

/// The same moment told from the middle of the stage: with ahead to the north, and left to the west.
fn put(moment: Moment, home: Vec2, heading: f32, reach: f32) -> Moment {
    let ahead = step(heading, 1.0);
    let place = home + reach * (ahead * moment.at.y - right_of(ahead) * moment.at.x);
    Moment { at: -place, facing: moment.facing - heading, held: moment.held }
}

/// Where somebody is at a second of a recording, and which way they face.
fn at(clip: Clip, second: f32, (home, heading, reach): (Vec2, f32, f32), bones: &Bones) -> (Vec2, f32) {
    let it = put(clip.at(second, bones, &mut Vec::new()), home, heading, reach);
    (-it.at, -it.facing)
}

/// In through the gate to a place beside the lamp, on its northern side (1) or on the other one (-1).
fn enters(from: f32, speed: f32, north: f32, to: Vec2) -> Walk {
    let line = vec![vec2(-21.4, 0.0), vec2(-9.0, 0.0), vec2(-2.7, -0.2 * north), vec2(-1.2, -1.5 * north), vec2(0.2, -1.75 * north), to];
    Walk::new(from, speed, line, [TO_SEATS; 2])
}

/// And out again.
fn leaves(from: f32, speed: f32, north: f32, at: Vec2, beside: f32) -> Walk {
    let line = vec![at, vec2(0.2, -1.75 * north), vec2(-1.2, -1.5 * north), vec2(-2.8, beside), vec2(-9.0, beside), vec2(-14.5, 0.5 * beside), vec2(-21.4, 0.5 * beside)];
    Walk::new(from, speed, line, [TO_SEATS, TO_GATE])
}

/// All that Rama, Sita or Ravana do. Each of them dances at a place of their own, and stands at another one in the end.
fn dances(who: usize) -> Vec<(f32, Act)> {
    let north = [1.0, -1.0, -1.0][who];
    let clip = [Clip::Rama, Clip::Sita, Clip::Ravana][who];
    let place = [spot(1.75, 0.95), spot(1.75, -0.95), vec2(-1.95, 0.0)][who];
    let comes = if who == 2 {
        Walk::new(49.4, 2.5, vec![vec2(-21.4, 0.0), place], [TO_SEATS; 2])
    } else {
        enters([34.2, 35.0][who], 2.0, north, place)
    };
    let begins = comes.until;
    let ends = [64.6, 62.0, 63.2][who];
    let reach = [0.55, 1.0, 0.45][who];
    let play = Act::Plays { clip, begins: 0.0, pace: 1.0, reach, at: place, heading: TO_SEATS };
    let goes = leaves(ends, [2.1, 1.9, 1.9][who], north, place, [0.0, 0.42, -0.42][who]);
    let last = vec2(4.3, [-0.75, 0.75, 2.3][who]);
    let mut line = vec![vec2(-21.4, 0.0), vec2(-9.0, 0.0), vec2(-3.2, -0.7 * north), vec2(-0.6, [-1.5, 1.4, 2.3][who])];
    line.push(last);
    let back = Walk::new([101.6, 102.3, 102.8][who], 2.3, line, [TO_SEATS; 2]);
    let stands = back.until;
    let gone = leaves(LEAVES + [0.0, 0.7, 1.4][who], 1.9, north, last, 0.0);
    vec![
        (0.0, Act::Goes(comes, 0.8)),
        (begins, play),
        (ends, Act::Goes(goes, 0.6)),
        (90.0, Act::Goes(back, 0.8)),
        (stands, Act::Stands(last)),
        (gone.from, Act::Goes(gone, 0.3)),
    ]
}

/// All that the monkey does.
fn plays_the_monkey(bones: &Bones) -> Vec<(f32, Act)> {
    const MIDDLE: Vec2 = vec2(1.55, -0.25);
    let runs = Walk::new(67.4, 3.3, vec![LANDS, vec2(-9.5, -0.7), vec2(-5.5, -0.7), vec2(-2.6, -1.0), vec2(-0.6, -1.8), MIDDLE], [TO_SEATS; 2]);
    let play = |clip: Clip, begins: f32, pace: f32, reach: f32| Act::Plays { clip, begins, pace, reach, at: MIDDLE, heading: TO_SEATS };
    let mut acts = vec![
        (0.0, Act::Climbs),
        (58.3, Act::Perches),
        (67.4 - JUMPS, Act::Jumps),
        (runs.from, Act::Goes(runs.clone(), 0.0)),
        (runs.until, play(Clip::Waves, 0.2, 1.0, 0.55)),
        // He sees that he is caught, and gets angry.
        (78.3, play(Clip::Beats, 0.35, 0.74, 0.45)),
        (83.7, play(Clip::Leaps, 0.9, 1.0, 0.45)),
    ];
    let (mut from, mut last) = (86.3, at(Clip::Leaps, 0.9 + 86.3 - 83.7, (MIDDLE, TO_SEATS, 0.45), bones));
    for kick in 0..KICKS {
        let (clip, hits) = (how(kick), kicked(kick));
        let out = spot(1.0, aim(kick));
        let (home, heading) = (spot(ROUND - 0.1, aim(kick)), super::ways::facing(Vec2::ZERO, out));
        let begins = hits - clip.hits();
        let (start, faces) = at(clip, 0.0, (home, heading, 1.0), bones);
        // Not through the lamp.
        let mut line = vec![last.0];
        let between = 0.5 * (last.0 + start);
        if between.length() < 1.2 {
            line.push(between.normalize_or(Vec2::X) * 1.2);
        }
        line.push(start);
        acts.push((from, Act::Goes(Walk::between([from, begins], line, [last.1, faces]), 0.0)));
        acts.push((begins, Act::Plays { clip, begins: 0.0, pace: 1.0, reach: 1.0, at: home, heading }));
        let lasts = clip.seconds().min(clip.hits() + if kick + 1 == KICKS { 1.3 } else { 0.85 });
        (from, last) = (begins + lasts, at(clip, lasts, (home, heading, 1.0), bones));
    }
    let place = vec2(4.3, -2.3);
    let joins = Walk::new(from, 2.2, vec![last.0, place], [last.1, TO_SEATS]);
    let there = joins.until;
    let gone = leaves(LEAVES + 2.2, 1.9, 1.0, place, 0.0);
    acts.extend([
        (from, Act::Goes(joins, 0.0)),
        (there, Act::Plays { clip: Clip::Waves, begins: 1.0, pace: 1.0, reach: 0.25, at: place, heading: TO_SEATS }),
        (BOWS[0] - 0.7, Act::Stands(place)),
        (gone.from, Act::Goes(gone, 0.0)),
    ]);
    acts
}

pub fn all(streets: &Streets, luck: &mut Luck) -> Vec<Dancer> {
    let names = ["rama", "sita", "ravana", "hanoman"];
    let mut one = |(who, name): (usize, &'static str)| {
        let look = *streets.cast(name).first()?;
        let start = Steering { place: vec2(-21.4, 0.0), heading: TO_SEATS, ..Steering::default() };
        let body = Body::new(streets, (look, &streets.looks[look]), start, luck);
        let bones = body.figure.bones.clone();
        let (acts, there) = if who == 3 { (plays_the_monkey(&bones), vec![[57.0, LONG + 28.0]]) } else { (dances(who), vec![[33.0, 78.0], [100.5, LONG + 28.0]]) };
        Some(Dancer { name, body, acts, there, now: 0, last: None, fades: None })
    };
    names.into_iter().enumerate().filter_map(&mut one).collect()
}

impl Dancer {
    pub fn is_there(&self, time: f32) -> bool {
        self.there.iter().any(|[from, until]| (*from..*until).contains(&time))
    }

    pub fn go_on(&mut self, time: f32, seconds: f32) {
        if !self.is_there(time) {
            (self.last, self.fades, self.body.stands) = (None, None, false);
            return;
        }
        let now = self.acts.iter().rposition(|it| it.0 <= time).unwrap_or(0);
        if now != self.now {
            self.now = now;
            self.fades = self.last.map(|it| (it, 1.0));
        }
        let (moment, level) = self.moment(time, seconds);
        let mut shown = moment;
        if let Some((from, left)) = &mut self.fades {
            *left -= seconds / FADES;
            if *left <= 0.0 || from.at.distance(moment.at) > 0.9 {
                self.fades = None;
            } else {
                let share = *left * *left * (3.0 - 2.0 * *left);
                shown = moment.toward(from, share);
            }
        }
        self.last = Some(shown);
        let steering = Steering { place: -shown.at, heading: (-shown.facing).rem_euclid(std::f32::consts::TAU), ..Steering::default() };
        self.body.hold(&shown.held, &steering, level, seconds);
    }

    /// How they hold themselves and where, and how high the ground is there.
    fn moment(&mut self, time: f32, seconds: f32) -> (Moment, f32) {
        let bones = self.body.figure.bones.clone();
        let mut placed = Vec::new();
        let (from, act) = &self.acts[self.now];
        let since = time - from;
        if !matches!(act, Act::Goes(..) | Act::Stands(_)) {
            self.body.stands = false;
        }
        let of = |steering: &Steering, held| Moment { at: -steering.place, facing: -steering.heading, held };
        let to_seats = |place: Vec2| Steering { place, heading: TO_SEATS, ..Steering::default() };
        match act {
            Act::Goes(walk, carries) => {
                let steering = walk.at(time);
                let (mut held, level) = self.body.on_feet(&steering, seconds);
                if *carries > 0.0 {
                    let to = arms(&bones, &held, Arms::Carried, time, &mut placed);
                    held.hands = [0, 1].map(|side| held.hands[side].toward(&to[side], *carries));
                }
                (of(&steering, held), level)
            }
            Act::Plays { clip, begins, pace, reach, at, heading } => {
                let moment = clip.at(begins + since * pace, &bones, &mut placed);
                let moment = put(moment, *at, *heading, *reach);
                (moment, ground(-moment.at))
            }
            Act::Stands(place) => {
                let steering = to_seats(*place);
                let (mut held, level) = self.body.on_feet(&steering, seconds);
                bends(&bones, &mut held, Bend { ahead: 36.0 * during(time, BOWS, 0.9), ..Bend::default() }, &mut placed);
                let prays = during(time, [BOWS[0] - 0.6, BOWS[1] + 0.5], 0.6);
                let waves = during(time, [BOWS[1] + 1.4, LEAVES - 0.8], 0.7);
                for (which, share) in [(Arms::Carried, 0.75 * (1.0 - prays)), (Arms::Prays, prays), (Arms::Up, 0.8 * waves * (0.5 - 0.5 * (0.9 * time).cos()))] {
                    let to = arms(&bones, &held, which, time, &mut placed);
                    held.hands = [0, 1].map(|side| held.hands[side].toward(&to[side], share));
                }
                (of(&steering, held), level)
            }
            Act::Climbs => {
                // Behind the stones first, and then over them.
                let share = ((time - 57.0) / 1.3).clamp(0.0, 1.0);
                let over = ((share - 0.72) / 0.28).clamp(0.0, 1.0);
                let steering = to_seats(PERCH - vec2(0.75 * (1.0 - over), 0.0));
                (of(&steering, perches(&bones, 0.0, &mut placed)), ARENA + 0.9 + (LEDGE - 0.9) * (share / 0.72).min(1.0))
            }
            Act::Perches => (of(&to_seats(PERCH), perches(&bones, since, &mut placed)), ARENA + LEDGE),
            Act::Jumps => {
                let share = (since / JUMPS).clamp(0.0, 1.0);
                let rises = 0.5 * 9.81 * JUMPS - LEDGE / JUMPS;
                let level = LEDGE + rises * since - 0.5 * 9.81 * since * since;
                let mut held = perches(&bones, 0.0, &mut placed);
                // He stretches as he flies, and goes down in his knees as he lands.
                let flies = during(share, [0.0, 0.97], 0.3);
                held.hips.y += 0.40 * flies * bones.measures.scale;
                held.chest = held.chest.slerp(held.pelvis, 0.6 * flies);
                let up = arms(&bones, &held, Arms::Up, time, &mut placed);
                held.hands = [0, 1].map(|side| held.hands[side].toward(&up[side], flies));
                (of(&to_seats(PERCH.lerp(LANDS, share)), held), ARENA + level.max(0.0))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::turn_between;

    /// Each act begins after the one before it, and the monkey is at every pile in time without running faster than a man can.
    #[test]
    fn one_act_follows_the_other() {
        let Some(streets) = crate::crowd::kecak::tests::streets() else { return };
        for it in all(&streets, &mut Luck::new(1)) {
            for pair in it.acts.windows(2) {
                assert!(pair[0].0 < pair[1].0, "{} after {}", pair[0].0, pair[1].0);
            }
            for (from, act) in &it.acts {
                if let Act::Goes(walk, _) = act {
                    let fastest = (0..200).map(|it| walk.at(walk.from + (walk.until - walk.from) * it as f32 / 200.0).speed).fold(0.0, f32::max);
                    assert!(fastest < 4.6, "{fastest} m/s from {from} on");
                }
            }
            // Whoever walks somewhere is there before the next act begins.
            for pair in it.acts.windows(2) {
                if let Act::Goes(walk, _) = &pair[0].1 {
                    assert!(walk.until < pair[1].0 + 0.02 || !it.is_there(pair[1].0 - 1.0), "still on the way at {}", pair[1].0);
                }
            }
        }
        assert!(turn_between(TO_SEATS, TO_GATE).abs() > 3.0);
    }
}
