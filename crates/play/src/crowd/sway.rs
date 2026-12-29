//! Skirts and long hair. A skirt hangs on ribs all around the hips, which the legs
//! push outwards and which otherwise swing after whoever wears it. Hair does the same
//! on one bone.

use std::f32::consts::TAU;

use glam::{Quat, Vec2, Vec3, vec2, vec3};
use studio_assets::crowd::{Look, Skirt};
use studio_assets::people::Joint;
use studio_core::Wind;

use super::bones::*;

/// Something that hangs and swings: where it is, and how fast it moves.
#[derive(Clone, Copy, Debug, Default)]
struct Swing<T> {
    at: T,
    fast: T,
}

impl Swing<Vec2> {
    /// Moves on towards where it would come to rest. `stiff` is how many times a second
    /// it swings, and `soft` how soon it calms down: 1 at once, 0 never.
    fn follow(&mut self, rest: Vec2, stiff: f32, soft: f32, seconds: f32) -> Vec2 {
        let pull = TAU * stiff;
        // Exact enough for the short steps of a frame, and it never blows up.
        let steps = (seconds * 120.0).ceil().clamp(1.0, 8.0);
        let short = seconds / steps;
        for _ in 0..steps as usize {
            let gains = (rest - self.at) * pull * pull * short;
            self.fast = (self.fast + gains) / (1.0 + 2.0 * soft * pull * short + (pull * short).powi(2));
            self.at += self.fast * short;
        }
        self.at
    }
}

#[derive(Clone, Debug)]
pub struct Sway {
    skirt: Option<Skirt>,
    thigh: [f32; 2],
    shin: [f32; 2],
    /// How far each rib is turned outwards, first above its bend and then below.
    ribs: Vec<Vec2>,
    hair: Swing<Vec2>,
    /// The wind, unless they are somewhere where there is none, and how unevenly it gets to them just now.
    pub wind: Option<Wind>,
    gust: f32,
    /// How the body leans against its own movement, ahead and to the left.
    drag: Swing<Vec2>,
    before: Option<(Vec3, Vec2)>,
    /// How high the ground is, for somebody in a short cloth who sits down on it: see [`Sway::lies`].
    pub floor: Option<f32>,
}

impl Sway {
    pub fn new(look: &Look) -> Self {
        Self {
            skirt: look.skirt,
            thigh: look.thigh,
            shin: look.shin,
            ribs: vec![Vec2::ZERO; look.skirt.map_or(0, |it| it.ribs)],
            hair: Swing::default(),
            wind: None,
            gust: look.tall * 7.0,
            drag: Swing::default(),
            before: None,
            floor: None,
        }
    }

    /// The same for somebody whose place is counted from somewhere else from now on.
    pub fn goes_on(self) -> Self {
        Self { before: None, ..self }
    }

    /// Lets everything that hangs follow the body, which is at `place` in the world and
    /// turned by `level` around its height.
    pub fn follow(&mut self, bones: &Bones, posture: &mut Posture, placed: &mut [Joint], place: Vec3, level: Quat, seconds: f32) {
        if seconds > 0.0 {
            let head = place + level * placed[HEAD].place;
            let (before, was) = self.before.unwrap_or((head, Vec2::ZERO));
            // How fast the head moves in the person's own directions, and how much faster.
            let own = level.inverse() * (head - before) / seconds;
            let speed = vec2(own.z, own.x).clamp_length_max(4.0);
            let gains = ((speed - was) / seconds).clamp_length_max(14.0);
            self.before = Some((head, was + (speed - was) * crate::math::smoothing(seconds, 0.05)));
            // Hair is left behind by speed, thrown by jolts and taken along by the wind.
            self.gust = (self.gust + seconds * 1.8).rem_euclid(4.0 * TAU);
            let blows = self.wind.map_or(Vec2::ZERO, |it| it.velocity(vec2(place.x, place.z)));
            let blows = level.inverse() * vec3(blows.x, 0.0, blows.y) * (1.0 + 0.35 * self.gust.sin() + 0.2 * (self.gust * 2.75).sin());
            let wind = vec2(blows.z, blows.x);
            self.hair.follow(-0.10 * speed - 0.022 * gains + 0.045 * wind, 1.6, 0.35, seconds);
            self.drag.follow(-0.055 * speed - 0.006 * gains + 0.030 * wind, 1.3, 0.45, seconds);
        }
        let swing = self.hair.at.clamp_length_max(0.5);
        // Never into the head, only away from it.
        posture.turns[SWING] = Quat::from_rotation_x(-swing.x.min(0.06)) * Quat::from_rotation_z(swing.y);
        match (self.skirt, self.floor) {
            (Some(skirt), Some(floor)) => self.lies(bones, skirt, posture, placed, floor, seconds),
            (Some(skirt), None) => self.spread(bones, skirt, posture, placed, seconds),
            _ => {}
        }
        bones.place_again(SWING, posture, placed);
    }

    /// Turns the ribs so far outwards that both legs fit below the skirt.
    fn spread(&mut self, bones: &Bones, skirt: Skirt, posture: &mut Posture, placed: &[Joint], seconds: f32) {
        // Everything as seen from the hips.
        let hips = placed[HIPS];
        let seen = |at: Vec3| hips.turn.inverse() * (at - hips.place) + bones.at[HIPS];
        let mut legs: [(Vec3, Vec3, [f32; 2]); 4] = Default::default();
        for (side, first) in THIGH.into_iter().enumerate() {
            let [hip, knee, ankle] = [0, SHIN, FOOT].map(|it| seen(placed[first + it].place));
            // A thigh has most of its flesh in front of the line between its joints, and a
            // calf behind it.
            let ahead = |from: Vec3, to: Vec3| Vec3::Z.reject_from_normalized((to - from).normalize_or(Vec3::NEG_Y));
            let (thigh, shin) = (ahead(hip, knee) * self.thigh[0], ahead(knee, ankle) * self.shin[0]);
            legs[2 * side] = (hip + 0.36 * thigh, knee + 0.24 * thigh, self.thigh);
            legs[2 * side + 1] = (knee - 0.30 * shin, ankle - 0.30 * shin, self.shin);
        }
        let count = skirt.ribs;
        let middle = (0..count).map(|it| bones.at[RIBS + it].z).sum::<f32>() / count as f32;
        // How far out the legs reach at some heights, each time in all directions.
        let end = skirt.low.min(skirt.bend - 0.04);
        let above = [0.55, 1.0].map(|share| skirt.top + share * (skirt.bend - skirt.top));
        let below = [0.3, 0.55, 0.8, 1.0].map(|share| skirt.bend + share * (end - skirt.bend));
        let [upper_reach, lower_reach] =
            [&above[..], &below[..]].map(|it| it.iter().map(|&high| (high, Reach::new(&legs, middle, high))).collect::<Vec<_>>());
        // Where each rib is at rest: how far out at the top, and how much further for every
        // metre down.
        let far = |at: Vec3, out: Vec3| at.x * out.x + (at.z - middle) * out.z;
        let way = |index: usize| {
            let turn = (index % count) as f32 / count as f32 * TAU;
            vec3(turn.sin(), 0.0, turn.cos())
        };
        let rest: Vec<(f32, f32)> = (0..count)
            .map(|index| {
                let (top, bend) = (bones.at[RIBS + index], bones.at[RIBS + count + index]);
                let (a, b) = (far(top, way(index)), far(bend, way(index)));
                (a, (b - a) / (top.y - bend.y).max(0.01))
            })
            .collect();
        let hangs = |index: usize, high: f32| {
            let (first, more) = rest[index % count];
            first + more * (skirt.top - high)
        };
        // How far out a rib has to be at a height. It also keeps the cloth next to it off
        // the legs, half of the way to the ribs on both sides.
        let needs = |index: usize, (high, reach): &(f32, Reach)| {
            let own = hangs(index, *high);
            let mut most = f32::NEG_INFINITY;
            // Two ribs that go apart bring what hangs between them less far than themselves.
            for (step, much) in [(-0.64, 1.0), (-0.35, 1.1), (0.0, 1.0), (0.35, 1.1), (0.64, 1.0)] {
                let beside = hangs(if step < 0.0 { index + count - 1 } else { index + 1 }, *high);
                let hangs = own + (beside - own) * f32::abs(step);
                let turn = (index as f32 + step) / count as f32 * TAU;
                most = most.max((reach.toward(turn) + ROOM - hangs) * much);
            }
            own + most
        };
        let drag = self.drag.at;
        let mut wanted = [Vec2::ZERO; MOST_RIBS];
        let wanted = &mut wanted[..count.min(MOST_RIBS)];
        for (index, wanted) in wanted.iter_mut().enumerate() {
            let out = way(index);
            let (top, bend) = (bones.at[RIBS + index], bones.at[RIBS + count + index]);
            // How far it has to turn so that it passes the legs at all of the heights.
            let push = |from: Vec3, rest: f32, reaches: &[(f32, Reach)]| {
                let angles = reaches.iter().map(|it| ((needs(index, it) - far(from, out)) / (from.y - it.0).max(0.02)).atan() - rest);
                angles.fold(f32::NEG_INFINITY, f32::max)
            };
            let upper = rest[index].1.atan();
            // Cloth is left behind on the side where it is free to go.
            let trail = (drag.x * out.z + drag.y * out.x) * 0.8;
            wanted.x = push(top, upper, &upper_reach).max(trail).clamp(-0.10, 1.2);
            // Below its bend, a rib is already where the part above has brought it.
            let turned = Quat::from_axis_angle(vec3(out.z, 0.0, -out.x), -wanted.x);
            let knee = top + turned * (bend - top);
            wanted.y = push(knee, upper + wanted.x, &lower_reach).max(1.4 * trail - 0.6 * wanted.x).clamp(-0.30, 1.3);
        }
        // Cloth between two ribs pulls both of them along. A leg moves it at once, but it
        // falls back in its own time.
        let slow = crate::math::smoothing(seconds, 0.075);
        for index in 0..count {
            let beside = [index + 1, index + count - 1].map(|it| wanted[it % count]);
            let even = 0.62 * wanted[index] + 0.19 * (beside[0] + beside[1]);
            let wish = wanted[index].max(even);
            let rib = self.ribs[index];
            self.ribs[index] = wish.max(rib + (wish - rib) * slow);
            let turn = index as f32 / count as f32 * TAU;
            let axis = vec3(turn.cos(), 0.0, -turn.sin());
            posture.turns[RIBS + index] = Quat::from_axis_angle(axis, -self.ribs[index].x);
            posture.turns[RIBS + count + index] = Quat::from_axis_angle(axis, -self.ribs[index].y);
        }
    }
}

impl Sway {
    /// Lets a cloth fall that ends above the knees of somebody who stands, walks, crouches or sits on the ground, which is
    /// at that height. It lies on both thighs, wherever they are, and what hangs beside them is tucked in below whoever sits.
    fn lies(&mut self, bones: &Bones, skirt: Skirt, posture: &mut Posture, placed: &[Joint], floor: f32, seconds: f32) {
        const BALLS: usize = 6;
        /// How thick the trousers are and how far the cloth keeps from them, and from the ground.
        const ABOVE: f32 = 0.020;
        const CLEAR: f32 = 0.014;
        // Everything as seen from the hips.
        let hips = placed[HIPS];
        let back = hips.turn.inverse();
        let seen = |at: Vec3| back * (at - hips.place) + bones.at[HIPS];
        // A thigh is a row of balls. Those next to the hip are above the edge of the cloth.
        let mut balls = [(Vec3::ZERO, 0.0); 2 * BALLS];
        for (side, first) in THIGH.into_iter().enumerate() {
            let [hip, knee] = [0, SHIN].map(|it| seen(placed[first + it].place));
            // Most of its flesh is in front of the bone.
            let ahead = back * placed[first].turn * Vec3::Z;
            for step in 0..BALLS {
                let share = 0.24 + 0.80 * step as f32 / (BALLS - 1) as f32;
                let thick = self.thigh[0] + (self.thigh[1] - self.thigh[0]) * share;
                balls[side * BALLS + step] = (hip.lerp(knee, share) + (0.36 - 0.12 * share) * thick * ahead, thick + ABOVE);
            }
        }
        let up = back * Vec3::Y;
        let high = |at: Vec3| up.dot(at - bones.at[HIPS]) + hips.place.y - floor;
        let count = skirt.ribs.min(MOST_RIBS);
        let middle = (0..count).map(|it| bones.at[RIBS + it].z).sum::<f32>() / count as f32;
        let way = |index: usize| index as f32 / count as f32 * TAU;
        // How far each rib points outwards at rest, above its bend and below it.
        let mut ways = [(0.0, Vec2::ZERO); MOST_RIBS];
        for (index, it) in ways.iter_mut().enumerate().take(count) {
            let turn = way(index);
            let (out, across) = (vec3(turn.sin(), 0.0, turn.cos()), vec3(turn.cos(), 0.0, -turn.sin()));
            // How far outwards something long has to point from a place, from straight down, to lie on the thighs, if it
            // gets there. The cloth to both sides of the rib lies on them as well.
            let over = |from: Vec3, long: f32| {
                let angles = balls.iter().filter_map(|&(ball, thick)| {
                    let away = ball - from;
                    let beside = 0.4 * TAU / count as f32 * (ball.x * out.x + (ball.z - middle) * out.z).max(0.0);
                    let aside = (away.dot(across).abs() - beside).max(0.0);
                    let round = (thick * thick - aside * aside).max(0.0).sqrt();
                    let (far, rises) = (away.dot(out), away.y);
                    let distance = far.hypot(rises);
                    (round > 0.0 && far + round > 0.0 && distance - round < long).then(|| far.atan2(-rises) + (round / distance).min(1.0).asin())
                });
                angles.reduce(f32::max)
            };
            // And how far to both sides so that its end does not get into the ground.
            let lands = |from: Vec3, long: f32| {
                let (leans, steep) = (up.dot(out), up.y);
                let much = (high(from) - CLEAR) / (long * leans.hypot(steep)).max(1e-3);
                (much < 1.0).then(|| [1.0, -1.0].map(|side| side * much.max(-1.0).acos() - leans.atan2(steep)))
            };
            let (top, bend) = (bones.at[RIBS + index], bones.at[RIBS + count + index]);
            let (upper, lower) = (top.distance(bend), skirt.bend - skirt.low);
            let rest = (bend - top).dot(out).atan2(top.y - bend.y);
            let trail = 0.8 * (self.drag.at.x * out.z + self.drag.at.y * out.x);
            let mut first = over(top, upper).map_or(rest, |it| it.max(rest)).max(rest + trail);
            if let Some([least, _]) = lands(top, upper) {
                first = first.max(least);
            }
            // Whoever crouches has their thighs up, but beside and behind them the cloth still hangs.
            let sits = ((0.34 - (hips.place.y - floor)) / 0.18).clamp(0.0, 1.0);
            first = first.min(if out.z < 0.5 { 0.9 + 0.95 * sits } else { 1.85 });
            let knee = top + upper * (first.sin() * out - first.cos() * Vec3::Y);
            let second = match (over(knee, lower), lands(knee, lower)) {
                (Some(over), Some([least, _])) => over.max(least),
                (Some(over), None) => over.max(rest),
                // In front it lies on the ground below the shins, and everywhere else below whoever sits.
                (None, Some([least, _])) if out.z > 0.6 => least,
                (None, Some([_, most])) => most.min(rest),
                (None, None) => rest + 1.4 * trail,
            };
            *it = (rest, vec2(first, second));
        }
        let slow = crate::math::smoothing(seconds, 0.05);
        for index in 0..count {
            let (rest, own) = ways[index];
            // Ribs side by side never point in opposite directions, or the cloth between them would not know where to be.
            let beside = ways[(index + 1) % count].1.y.max(ways[(index + count - 1) % count].1.y);
            let wish = vec2(own.x - rest, (own.y.max(beside - 2.0) - own.x).clamp(-2.6, 1.9));
            let across = vec3(way(index).cos(), 0.0, -way(index).sin());
            let rib = self.ribs[index];
            self.ribs[index] = rib + (wish - rib) * slow;
            posture.turns[RIBS + index] = Quat::from_axis_angle(across, -self.ribs[index].x);
            posture.turns[RIBS + count + index] = Quat::from_axis_angle(across, -self.ribs[index].y);
        }
    }
}

/// How far cloth keeps from the legs, in metres.
const ROOM: f32 = 0.020;
const MOST_RIBS: usize = 16;

/// How far out something reaches that is wrapped around both legs at a height: for each
/// direction, how far the furthest place of it lies that way.
struct Reach([f32; Self::WAYS]);

impl Reach {
    const WAYS: usize = 24;

    fn new(legs: &[(Vec3, Vec3, [f32; 2])], middle: f32, high: f32) -> Self {
        let mut most = [f32::NEG_INFINITY; Self::WAYS];
        for &(a, b, [thick, thin]) in legs {
            let share = (a.y - high) / (a.y - b.y).max(0.01);
            // Whatever ends above it does not count, but knees and heels do a little.
            if !(-0.05..1.25).contains(&share) || a.y - b.y < 0.02 {
                continue;
            }
            let at = a.lerp(b, share.clamp(0.0, 1.1));
            let radius = thick + (thin - thick) * share.clamp(0.0, 1.0);
            // The cut through a leg that leans is longer that way.
            let lean = vec2(b.x - a.x, b.z - a.z) / (a.y - b.y);
            for (index, most) in most.iter_mut().enumerate() {
                let (sin, cos) = (index as f32 / Self::WAYS as f32 * TAU).sin_cos();
                let longer = (1.0 + (lean.x * sin + lean.y * cos).powi(2)).sqrt().min(1.6);
                *most = most.max(at.x * sin + (at.z - middle) * cos + radius * longer);
            }
        }
        Self(most)
    }

    /// How far it is from the middle to that wrap in a direction.
    fn toward(&self, turn: f32) -> f32 {
        let step = TAU / Self::WAYS as f32;
        let first = (turn / step).round() as i32;
        let ways = (first - 4..=first + 4).map(|index| {
            let away = (index as f32 * step - turn).cos();
            self.0[index.rem_euclid(Self::WAYS as i32) as usize] / away.max(0.3)
        });
        ways.fold(f32::INFINITY, f32::min)
    }
}
