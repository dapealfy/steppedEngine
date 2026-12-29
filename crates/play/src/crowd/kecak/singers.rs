//! The men who sing. They run in through the gate in two files with their hands up, sit down around the lamp in three rings,
//! and move as one: they sway, stretch out their hands, and lean back one ring after the other like a flower that opens.
//! For the fire they sit at the edge of the stage, and in the end they stand and leave the way they came.

use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use glam::{Vec2, vec2};

use super::clips::chant;
use super::fire::{KICKS, LAID, LAYS, QUARTERS, ROUND, aim, kicked};
use super::poses::{Arms, Bend, arms, bends, crossed, sits_down};
use super::ways::{Course, Walk, arc, facing, ground, long, spot, to_the_gate};
use super::{Body, LONG, Luck, Streets, during};
use crate::crowd::Bones;
use crate::math::turn_between;

/// How far the three rings are from the middle, how many sit in each of them on each side of the gate, and how far they leave
/// room there, in radians.
const RINGS: [(f32, usize, f32); 3] = [(3.0, 7, 0.38), (3.9, 10, 0.29), (4.8, 13, 0.235)];
/// The same of the large ring, in which every second one sits a little further out.
const LARGE: ([f32; 2], f32) = ([8.0, 8.55], 0.17);
/// How many of them come from each side.
const SIDE: usize = 30;
/// Who of the innermost ring lays out which quarter of the husks.
const LAYERS: [usize; 2] = [3, 6];
/// Metres between two of them who run in behind each other, and how fast they do that.
const APART: f32 = 0.85;
const RUNS: f32 = 2.15;
/// How bright their skin is, compared to the pictures of their heads: they are out in the sun all day.
const TANNED: [f32; 2] = [0.56, 0.74];
/// Seconds that sitting down and getting up take.
const DOWN: f32 = 1.15;
const UP: f32 = 0.95;
/// When they get up for the ring of fire, for the end, and when the first of them goes.
const MOVES: f32 = 66.0;
const RISES: f32 = 107.6;
const LEAVES: f32 = LONG + 3.0;

pub struct Singer {
    pub body: Body,
    course: Course,
    /// When they sit down and when they get up, twice.
    sits: [[f32; 2]; 2],
    ring: usize,
    /// Where they sit in the large ring, in radians to the north of the seats.
    turn: f32,
    chance: f32,
    /// They lay out the husks, bent over.
    lays: Option<[f32; 2]>,
}

/// Where they all sit and when they go where.
pub fn all(streets: &Streets, luck: &mut Luck) -> Vec<Singer> {
    let looks = streets.cast("singer");
    if looks.is_empty() {
        return Vec::new();
    }
    let supple: Vec<Arc<Bones>> = looks.iter().map(|it| Arc::new(streets.bones[*it].as_ref().clone().supple())).collect();
    let mut all = Vec::new();
    for north in [1.0, -1.0f32] {
        // Whoever goes furthest around comes first, and the innermost ring before the others.
        let places: Vec<(usize, usize, f32)> = RINGS
            .iter()
            .enumerate()
            .flat_map(|(ring, &(_, count, gate))| (0..count).map(move |it| (ring, it, (it as f32 + 0.5) / count as f32 * (PI - gate))))
            .collect();
        // In the large ring everybody goes on to the place that is closest to where they are by then.
        let quarter = |ring: usize, own: usize| LAYERS.iter().position(|it| ring == 0 && *it == own).map(|it| QUARTERS[it]);
        let ends = |index: usize| quarter(places[index].0, places[index].1).map_or(places[index].2, |it| it[1]);
        let mut order: Vec<usize> = (0..places.len()).collect();
        order.sort_by(|a, b| ends(*a).total_cmp(&ends(*b)));
        let mut side = Vec::new();
        for (index, &(ring, own, turn)) in places.iter().enumerate() {
            let away = RINGS[ring].0;
            let rank = order.iter().position(|it| *it == index).unwrap_or(0);
            let large = (rank as f32 + 0.5) / SIDE as f32 * (PI - LARGE.1);
            let (first, second) = (spot(away, north * turn), spot(LARGE.0[rank % 2], north * large));
            let inwards = |at: Vec2| facing(at, Vec2::ZERO);
            // In through the gate and around on their own ring.
            let mut line = to_the_gate(north, 0.7 + APART * index as f32);
            line.push(vec2(-away - 1.4, -0.36 * north));
            line.extend(arc(away, north * (PI - RINGS[ring].2), north * turn));
            let comes = Walk::new(0.0, RUNS, line.clone(), [facing(line[0], line[1]), inwards(first)]);
            let seated = comes.until + 0.05;
            let mut walks = vec![comes];
            // The outermost make room first. Two of the innermost on each side lay out the husks before they sit down again.
            let rises = MOVES + 0.6 * (2 - ring) as f32 + 0.3 * (own % 3) as f32 / 3.0;
            let lays = quarter(ring, own).map(|[from, to]| {
                let round: Vec<Vec2> = arc(ROUND, north * from, north * to).collect();
                let (begins, ends) = (round[0], round[round.len() - 1]);
                let faces = [facing(begins, round[1]), facing(round[round.len() - 2], ends)];
                let until = LAID + (from - to).abs() / LAYS;
                walks.push(Walk::between([rises + UP, LAID - 0.1], vec![first, begins], [inwards(first), faces[0]]));
                walks.push(Walk::between([LAID, until], round, faces));
                walks.push(Walk::new(until + 0.1, 2.0, vec![ends, second], [faces[1], inwards(second)]));
                [LAID - 0.6, until + 0.3]
            });
            if lays.is_none() {
                walks.push(Walk::new(rises + UP, 1.35, vec![first, second], [inwards(first), inwards(second)]));
            }
            let seated_again = walks.last().map_or(0.0, |it| it.until) + 0.05;
            let who = (looks.len() as f32 * luck.share()) as usize % looks.len();
            let mut body = Body::new(streets, (looks[who], &streets.looks[looks[who]]), walks[0].at(0.0), luck);
            body.figure.bones = supple[who].clone();
            // Their cloth lies on their thighs when they sit.
            body.figure.sway.floor = Some(0.0);
            body.figure.clothes.skin = luck.between(TANNED[0], TANNED[1]);
            side.push(Singer {
                body,
                course: Course(walks),
                sits: [[seated, rises], [seated_again, RISES + luck.between(0.0, 0.35)]],
                ring,
                turn: north * large,
                chance: luck.share(),
                lays,
            });
        }
        leave(&mut side, north);
        all.extend(side);
    }
    all
}

/// Those of one side go out through the gate behind each other, the closest ones first.
fn leave(side: &mut [Singer], north: f32) {
    side.sort_by(|a, b| b.turn.abs().total_cmp(&a.turn.abs()));
    let mut gate = 0.0f32;
    let lines: Vec<Vec<Vec2>> = (side.iter().enumerate())
        .map(|(index, it)| {
            let (from, _) = it.course.ends();
            let mut line = vec![from];
            // Inside of the ring, where nobody stands.
            line.extend(arc(7.1, it.turn, north * (PI - 0.16)));
            line.push(vec2(-9.6, -0.5 * north));
            let mut out = to_the_gate(north, 0.7 + APART * (SIDE - index) as f32);
            out.reverse();
            line.extend(out);
            line
        })
        .collect();
    let to_gate = |index: usize| long(&lines[index]) - 0.7 - APART * (SIDE - index) as f32;
    for index in 0..side.len() {
        gate = gate.max(LEAVES + to_gate(index) / 1.75 - 0.52 * index as f32);
    }
    for (index, (it, line)) in side.iter_mut().zip(&lines).enumerate() {
        let from = gate + 0.52 * index as f32 - to_gate(index) / 1.75;
        let (last, before) = (line[line.len() - 1], line[line.len() - 2]);
        let faces = it.course.ends().1;
        it.course.0.push(Walk::new(from, 1.75, line.clone(), [faces, facing(before, last)]));
    }
}

impl Singer {
    /// How far down they are: 0 on their feet and 1 on the ground.
    fn down(&self, time: f32) -> f32 {
        let one = |[from, until]: [f32; 2]| ((time - from) / DOWN).clamp(0.0, 1.0).min(1.0 - ((time - until) / UP).clamp(0.0, 1.0));
        one(self.sits[0]).max(one(self.sits[1]))
    }

    /// How they move together with all the others while they sit.
    fn sways(&self, time: f32, [loud, pulses]: [f32; 2]) -> Bend {
        // To the left and to the right again in eight pulses, and a nod with each of them.
        let bar = TAU * pulses / 8.0;
        let nod = 0.5 - 0.5 * (TAU * pulses).cos();
        let mut bend = Bend { left: 8.5 * loud * bar.sin(), ahead: 3.0 * loud * nod, turn: 5.0 * loud * bar.sin() };
        // Like a flower that opens: one ring after the other leans back.
        let flower = during(time, [28.0, 34.4], 0.9);
        let opens = 0.5 - 0.5 * (TAU * (time - 28.0) / 3.2 - 0.95 * self.ring as f32).cos();
        bend.ahead += flower * (6.0 - 34.0 * opens);
        bend.left *= 1.0 - flower;
        // All of them stir with their bodies in circles.
        let round = during(time, [34.6, 41.0], 0.9) + during(time, [96.5, 103.0], 1.2);
        let (sin, cos) = (0.5 * bar).sin_cos();
        bend.left = bend.left * (1.0 - round) + 13.0 * round * sin;
        bend.ahead += round * (9.0 + 12.0 * cos);
        // They bow to the ones who dance.
        bend.ahead += 15.0 * during(time, [46.4, 51.0], 1.0);
        bend.ahead -= 21.0 * self.fears(time);
        bend
    }

    /// Whoever has burning husks coming at them leans away from them.
    fn fears(&self, time: f32) -> f32 {
        let of = |kick: usize| {
            let near = 1.0 - turn_between(aim(kick), self.turn).abs() / 0.62;
            during(time, [kicked(kick) + 0.05, kicked(kick) + 1.25], 0.28) * near.clamp(0.0, 1.0)
        };
        (0..KICKS).map(of).fold(0.0, f32::max)
    }

    /// What they do with their arms, and how much of it.
    fn reaches(&self, time: f32) -> [(Arms, f32); 3] {
        let own = time - 0.22 * self.chance;
        let kicks = (0..KICKS).map(|it| during(own, [kicked(it) + 0.12, kicked(it) + 1.35], 0.3)).fold(0.0, f32::max);
        let runs = during(time, [0.3 + 0.1 * self.chance, self.sits[0][0] + 0.5], 0.5);
        let up = [[24.0, 27.6], [43.6, 46.2], [52.4, 54.6], [60.6, 63.0], [80.6, 85.2], [RISES + 0.9, 113.6]];
        let up = up.map(|it| during(own, it, 0.4)).into_iter().fold(runs.max(0.85 * kicks), f32::max);
        let out = [[28.2, 41.0], [56.2, 60.0], [97.0, 103.0]].map(|it| during(own, it, 0.5)).into_iter().fold(0.0, f32::max);
        [(Arms::Out, out), (Arms::Up, up), (Arms::Prays, during(own, [114.0, 118.6], 0.6))]
    }

    pub fn go_on(&mut self, time: f32, seconds: f32) {
        let steering = self.course.at(time);
        let sound = chant(time);
        let bones = self.body.figure.bones.clone();
        let mut placed = Vec::new();
        let down = self.down(time);
        let sitting = crossed(&bones, self.chance);
        let (mut held, level) = if down < 1.0 {
            let (up, level) = self.body.on_feet(&steering, seconds);
            (if down > 0.0 { sits_down(&bones, &up, &sitting, down) } else { up }, level)
        } else {
            self.body.stands = false;
            (sitting, ground(steering.place))
        };
        let mut bend = self.sways(time, sound);
        if down < 1.0 {
            // On their feet they only bow, or bend over what they lay down.
            let lays = self.lays.map_or(0.0, |it| during(time, it, 0.6));
            let bows = 34.0 * during(time, [114.6, 117.6], 0.8) + 42.0 * lays;
            bend = Bend { left: bend.left * down, ahead: bend.ahead * down + bows * (1.0 - down), turn: bend.turn * down };
        }
        bends(&bones, &mut held, bend, &mut placed);
        if down >= 1.0 {
            held.hands = arms(&bones, &held, Arms::Knees, 0.0, &mut placed);
        }
        let shakes = time + 7.0 * self.chance;
        for (which, share) in self.reaches(time) {
            if share > 0.0 {
                let to = arms(&bones, &held, which, shakes, &mut placed);
                held.hands = [0, 1].map(|side| held.hands[side].toward(&to[side], share));
                held.curl += (0.06 - held.curl) * share;
            }
        }
        // Each quarter of them has its own place in the pulse, so that together they sound like many.
        let own = sound[1] + (4.0 * self.chance).floor() / 4.0;
        self.body.figure.mien.gape = sound[0] * (0.12 + 0.62 * (0.5 - 0.5 * (TAU * own).cos()));
        self.body.hold(&held, &steering, level, seconds);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everybody sits in time for the first dance, is back in time for the fire, and is gone when the evening is over.
    #[test]
    fn they_are_on_time() {
        let Some(streets) = crate::crowd::kecak::tests::streets() else { return };
        let all = all(&streets, &mut Luck::new(3));
        assert_eq!(all.len(), 2 * SIDE);
        for it in &all {
            let [first, second] = it.sits;
            assert!(first[0] + DOWN < 22.5, "sits at {}", first[0]);
            assert!(second[0] + DOWN < if it.lays.is_some() { 82.0 } else { 77.0 }, "sits again at {}", second[0]);
            let ends = it.course.0.last().map_or(0.0, |it| it.until);
            assert!(ends < LONG + super::super::LATE, "still there at {ends}");
            // They face the lamp while they sit.
            for time in [30.0, 90.0] {
                let at = it.course.at(time);
                assert!(turn_between(at.heading, facing(at.place, Vec2::ZERO)).abs() < 0.02);
            }
        }
        // Nobody sits where the dancers come in.
        let gate = |time: f32| all.iter().map(|it| it.course.at(time).place).filter(|it| it.x < 0.0).map(|it| it.y.abs()).fold(f32::MAX, f32::min);
        assert!(gate(30.0) > 0.95 && gate(90.0) > 1.2, "{} and {}", gate(30.0), gate(90.0));
    }
}
