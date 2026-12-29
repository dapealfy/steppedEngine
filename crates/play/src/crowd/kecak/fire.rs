//! The ring of fire. Four of the singers lay out the husks of coconuts in piles around the lamp, the fire runs around them,
//! and the white monkey, who sits caught in the middle, kicks one after the other of them off the stage: burning husks fly
//! off, jump over the floor and glow there for a while, in a rain of sparks.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::cliff_temple::{ARENA, RAISED};
use studio_town::mesh::{Kit, Paint, look};

use super::clips::Clip;
use super::ways::{middle, spot};
use crate::crowd::Luck;
use crate::fire::Flame;

/// So many piles lie that far from the lamp.
pub const PILES: usize = 14;
pub const ROUND: f32 = 3.2;
/// He kicks so often, with two piles each time, first at that second and then every so many seconds.
pub const KICKS: usize = PILES / 2;
const FIRST: f32 = 88.0;
const EVERY: f32 = 2.85;
/// The kicks one after the other.
const HOW: [Clip; KICKS] = [Clip::Runs, Clip::High, Clip::Steps, Clip::High, Clip::Runs, Clip::Steps, Clip::High];
/// When the four begin to lay out the husks, and how many radians each of them goes in a second. On each side one goes from the
/// middle to the seats and one from the gate to the middle: from and to where, in radians from the seats on.
pub const LAID: f32 = 70.0;
pub const LAYS: f32 = 0.31;
pub const QUARTERS: [[f32; 2]; 2] = [[1.46, 0.12], [3.02, 1.50]];
/// From here on the fire runs around the ring, from the gate to the seats, in so many seconds.
const LIT: f32 = 77.0;
const RUNS: f32 = 3.2;
/// What is left of a pile burns on for so many seconds.
const LEFT: f32 = 7.0;
/// Keys that no other fire has.
const KEYS: u32 = 0x0200_0000;
/// How far a pile reaches along the ring and across it, to both sides of its middle, in metres.
const SPREAD: [f32; 2] = [0.56, 0.16];
/// Husks of each pile that fly off, how many of them burn, and how thick they are, in metres.
const HUSKS: usize = 9;
const BURN: usize = 3;
const THICK: f32 = 0.07;
const GRAVITY: f32 = 9.81;
/// Sparks of each kick, and those that each burning husk loses on its way.
const SPARKS: usize = 95;
const TRAIL: usize = 9;
/// What the air does to a spark, and how fast it falls: it is light.
const DRAGS: f32 = 1.35;
const FALLS: f32 = 5.2;

/// The second of the show at which one of the kicks hits, and how he does that.
pub fn kicked(kick: usize) -> f32 {
    FIRST + EVERY * kick as f32
}

pub fn how(kick: usize) -> Clip {
    HOW[kick]
}

/// Which way a pile lies from the lamp, in radians to the north of the seats.
fn turn_of(pile: usize) -> f32 {
    (pile as f32 + 0.5) * TAU / PILES as f32
}

/// Where his foot hits a pile, and which way that lies from the lamp. He goes around so that the next pile to his left is
/// already gone, or goes with the same kick.
pub fn aim(kick: usize) -> f32 {
    turn_of(PILES - 2 - 2 * kick)
}

/// When a pile is kicked: the second one of each pair right after the first.
fn gone(pile: usize) -> f32 {
    kicked((PILES - 1 - pile) / 2) + if pile % 2 == 1 { 0.09 } else { 0.0 }
}

/// When it has been laid out, and when it catches fire.
fn laid(pile: usize) -> f32 {
    let turn = turn_of(pile).min(TAU - turn_of(pile));
    LAID + (QUARTERS[usize::from(turn > QUARTERS[0][0])][0] - turn) / LAYS
}

fn lit(pile: usize) -> f32 {
    LIT + RUNS * (turn_of(pile) - PI).abs() / PI
}

/// Where the foot hits the husks, in the world.
pub fn contact(kick: usize) -> Vec3 {
    on_floor(spot(ROUND - 0.1, aim(kick)), 0.2)
}

fn on_floor(at: Vec2, high: f32) -> Vec3 {
    let at = at + middle();
    vec3(at.x, ARENA + RAISED + high, at.y)
}

fn ease(from: f32, to: f32, at: f32) -> f32 {
    let share = ((at - from) / (to - from)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// Something that glows and flies: where, how fast, how thick in metres, how hot, and how much of it is left, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spark {
    pub place: Vec3,
    pub velocity: Vec3,
    pub wide: f32,
    pub hot: f32,
    pub there: f32,
}

/// A piece of the shell of a coconut in one of the piles.
struct Husk {
    pile: usize,
    /// From the middle of the pile, which way its long side points, and how long it is.
    lies: Vec3,
    along: Vec3,
    long: f32,
    velocity: Vec3,
    /// Radians a second that it turns in the air.
    spins: f32,
    /// How high its flames are, and for how many seconds.
    burns: f32,
    lasts: f32,
}

impl Husk {
    /// Where it is so many seconds after the kick, and how fast it goes. It jumps some times, and rolls to a stop.
    fn after(&self, since: f32) -> (Vec3, Vec3) {
        const SLOWS: f32 = 3.4;
        let floor = 0.5 * THICK;
        let (mut at, mut velocity, mut left) = (self.lies, self.velocity, since.max(0.0));
        for _ in 0..3 {
            let lands = (velocity.y + (velocity.y * velocity.y + 2.0 * GRAVITY * (at.y - floor).max(0.0)).sqrt()) / GRAVITY;
            if left < lands {
                return (at + velocity * left - Vec3::Y * 0.5 * GRAVITY * left * left, velocity - Vec3::Y * GRAVITY * left);
            }
            at = (at + velocity * lands).with_y(floor);
            velocity = vec3(0.55 * velocity.x, 0.34 * (GRAVITY * lands - velocity.y), 0.55 * velocity.z);
            left -= lands;
        }
        let speed = velocity.with_y(0.0).length();
        let rolls = left.min(speed / SLOWS);
        let way = velocity.with_y(0.0) / speed.max(1e-3);
        (at + way * (speed * rolls - 0.5 * SLOWS * rolls * rolls), way * (speed - SLOWS * rolls))
    }
}

/// A spark on its way: when it was born and where, how fast, how thick, when it lands and how long it glows.
struct Flies {
    born: f32,
    from: Vec3,
    velocity: Vec3,
    wide: f32,
    lands: f32,
    lasts: f32,
}

impl Flies {
    fn new(born: f32, from: Vec3, velocity: Vec3, luck: &mut Luck) -> Self {
        let mut it = Self { born, from, velocity, wide: luck.between(0.004, 0.009), lands: 0.0, lasts: 0.0 };
        while it.air(it.lands).0.y > 0.012 && it.lands < 6.0 {
            it.lands += 0.02;
        }
        // Many burn out in the air, and the others glow on where they have come to lie.
        it.lasts = if luck.chance(0.45) { luck.between(0.35, 1.0) * it.lands.max(0.3) } else { it.lands + luck.between(0.4, 4.5) };
        it
    }

    fn air(&self, since: f32) -> (Vec3, Vec3) {
        let falls = Vec3::Y * FALLS / DRAGS;
        let left = (-DRAGS * since).exp();
        (self.from + (self.velocity + falls) * (1.0 - left) / DRAGS - falls * since, (self.velocity + falls) * left - falls)
    }

    fn at(&self, time: f32) -> Option<Spark> {
        let since = time - self.born;
        if !(0.0..self.lasts).contains(&since) {
            return None;
        }
        let (place, velocity) = self.air(since.min(self.lands));
        let flies = since < self.lands;
        let age = since / self.lasts;
        let flickers = 0.75 + 0.25 * (time * 23.0 + self.wide * 9000.0).sin();
        let there = (1.0 - ease(0.55, 1.0, age)) * flickers;
        Some(Spark { place, velocity: if flies { velocity } else { Vec3::ZERO }, wide: self.wide, hot: 1.0 - 0.65 * age, there })
    }
}

pub struct Fire {
    husks: Vec<Husk>,
    sparks: Vec<Flies>,
}

impl Fire {
    /// Every evening the husks fly the same way: how they do that is known from the beginning.
    pub fn new() -> Self {
        let mut luck = Luck::new(0x4005_0c05);
        let mut it = Self { husks: Vec::new(), sparks: Vec::new() };
        for pile in 0..PILES {
            let out = spot(1.0, turn_of(pile));
            let aside = vec2(-out.y, out.x);
            for index in 0..HUSKS {
                let first = pile % 2 == 0;
                // How far off it lands for the first time, and how high it flies until then.
                let (far, up) = if index == 0 { (luck.between(2.4, 2.9), luck.between(3.0, 3.8)) } else { (luck.between(0.7, 2.7), luck.between(1.7, 4.2)) };
                let flies = 2.0 * up / GRAVITY;
                let way = out * far * if first { 1.0 } else { 0.8 } / flies + aside * luck.between(-1.5, 1.5);
                let turn = luck.between(0.0, TAU);
                let burns = index < BURN;
                it.husks.push(Husk {
                    pile,
                    lies: {
                        let at = aside * SPREAD[0] * luck.between(-1.0, 1.0) + out * SPREAD[1] * luck.between(-1.0, 1.0);
                        vec3(at.x, THICK * (0.5 + (index % 3) as f32 * 0.8), at.y)
                    },
                    along: vec3(turn.cos(), luck.between(-0.3, 0.3), turn.sin()).normalize(),
                    long: luck.between(0.17, 0.27),
                    velocity: vec3(way.x, up, way.y),
                    spins: luck.between(-14.0, 14.0),
                    burns: if burns { luck.between(0.10, 0.17) + if index == 0 { 0.10 } else { 0.0 } } else { 0.0 },
                    lasts: luck.between(2.2, 4.6),
                });
            }
        }
        for kick in 0..KICKS {
            let out = spot(1.0, aim(kick));
            let aside = vec2(-out.y, out.x);
            for _ in 0..SPARKS {
                let way = out * luck.between(1.0, 7.5) + aside * luck.between(-2.8, 2.8);
                let from = spot(ROUND, aim(kick)) + vec2(luck.between(-0.25, 0.25), luck.between(-0.25, 0.25));
                let velocity = vec3(way.x, luck.between(0.8, 6.2), way.y);
                let spark = Flies::new(kicked(kick) + luck.between(0.0, 0.12), vec3(from.x, luck.between(0.05, 0.35), from.y), velocity, &mut luck);
                it.sparks.push(spark);
            }
        }
        for husk in it.husks.iter().filter(|it| it.burns > 0.0) {
            let pile = spot(ROUND, turn_of(husk.pile));
            for _ in 0..TRAIL {
                let since = luck.between(0.03, 0.9);
                let (at, velocity) = husk.after(since);
                let wild = vec3(luck.between(-0.9, 0.9), luck.between(0.0, 1.6), luck.between(-0.9, 0.9));
                let from = vec3(pile.x + at.x, at.y + 0.04, pile.y + at.z);
                it.sparks.push(Flies::new(gone(husk.pile) + since, from, 0.35 * velocity + wild, &mut luck));
            }
        }
        it
    }

    pub fn flames(&self, time: f32) -> impl Iterator<Item = Flame> {
        let piles = (0..2 * PILES).filter_map(move |it| {
            let (pile, half) = (it / 2, it % 2);
            let burns = time - lit(pile);
            let left = time - gone(pile);
            if burns <= 0.0 || left > LEFT {
                return None;
            }
            let own = (it as f32 * 0.618).fract();
            let high = (0.20 + 0.10 * own) * ease(0.0, 1.6, burns) * (1.0 - 0.80 * ease(0.0, 0.25, left)) * (1.0 - ease(0.4 * LEFT, LEFT, left));
            // Together they are one ring, until he gets there.
            let out = spot(1.0, turn_of(pile));
            let along = vec3(-out.y, 0.0, out.x);
            let [long, wide] = if left > 0.0 { [0.11, 0.14] } else { [0.5 * SPREAD[0], SPREAD[1]] };
            Some(Flame {
                key: KEYS + (2 * pile + half) as u32,
                place: on_floor(spot(ROUND, turn_of(pile)), 0.05) + along * long * if half == 0 { 1.0 } else { -1.0 },
                along: along * long,
                across: vec3(out.x, 0.0, out.y) * wide,
                velocity: Vec3::ZERO,
                high,
                // A few of them give off all the smoke.
                smoke: if it % 8 == 0 { 0.9 * high } else { 0.0 },
                dark: 0.25,
                tall: 0.0,
                loud: 0.17 * high,
            })
        });
        let flying = (0..).zip(&self.husks).filter(|(_, it)| it.burns > 0.0).filter_map(move |(index, it)| {
            let since = time - gone(it.pile);
            if !(0.0..it.lasts).contains(&since) {
                return None;
            }
            let (at, velocity) = it.after(since);
            let high = it.burns * (1.0 - ease(0.35 * it.lasts, it.lasts, since));
            Some(Flame {
                key: KEYS + 100 + index,
                place: on_floor(spot(ROUND, turn_of(it.pile)), 0.0) + at,
                along: Vec3::X * 0.06,
                across: Vec3::Z * 0.06,
                velocity,
                high,
                smoke: 0.0,
                dark: 0.0,
                tall: 0.0,
                // The rush of air around them as they fly.
                loud: 0.5 * (1.0 - ease(0.1, 0.8, since)) + 0.1 * high,
            })
        });
        piles.chain(flying)
    }

    pub fn sparks(&self, time: f32) -> impl Iterator<Item = Spark> {
        self.sparks.iter().filter_map(move |it| it.at(time)).map(|it| Spark { place: on_floor(vec2(it.place.x, it.place.z), it.place.y), ..it })
    }

    /// The husks themselves, once somebody has laid them there.
    pub fn show(&self, time: f32, kit: &mut Kit<'_>) {
        const HUSK: Paint = Paint::new(look::THATCH, [104, 72, 44]).aged(0.4);
        const CHARRED: Paint = Paint::new(look::THATCH, [30, 24, 20]).aged(0.6);
        for it in self.husks.iter().filter(|it| time > laid(it.pile)) {
            let since = (time - gone(it.pile)).max(0.0);
            let (at, velocity) = it.after(since);
            // It turns for as long as it flies, and lies flat in the end.
            let turns = it.spins * since.min(1.1);
            let along = glam::Quat::from_axis_angle(it.along.any_orthonormal_vector(), turns) * it.along;
            let along = if velocity.y.abs() < 0.01 && since > 0.0 { along.with_y(0.0).normalize_or(Vec3::X) } else { along };
            let place = on_floor(spot(ROUND, turn_of(it.pile)), 0.0) + at;
            let paint = if time > lit(it.pile) + 2.0 { CHARRED } else { HUSK };
            // A quarter of the shell around a nut: pointed at both ends, and bent.
            let bent = along.any_orthonormal_vector() * 0.12 * it.long;
            let line = [-0.5, -0.28, 0.04, 0.33, 0.5].map(|at: f32| place + along * it.long * at + bent * (1.0 - 4.0 * at * at));
            kit.tube(&line, &[0.10, 0.44, 0.56, 0.38, 0.08].map(|it| it * THICK), 6, paint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pile_is_laid_lit_and_kicked_in_this_order() {
        for pile in 0..PILES {
            assert!(laid(pile) >= LAID && laid(pile) + 1.0 < lit(pile), "{pile}: laid at {}, lit at {}", laid(pile), lit(pile));
            assert!(lit(pile) < LIT + RUNS + 0.01 && lit(pile) + 3.0 < gone(pile), "{pile}: lit at {}, gone at {}", lit(pile), gone(pile));
        }
        // The fire begins at the gate, and arrives at the seats last.
        assert!(lit(6) < lit(3) && lit(3) < lit(0));
        for kick in 0..KICKS {
            let own = (0..PILES).filter(|it| (gone(*it) - kicked(kick)).abs() < 0.2).count();
            assert_eq!(own, 2);
        }
        assert!(kicked(KICKS - 1) < 106.0);
    }

    /// Whatever he kicks stays on the stage, in front of the feet of those who sit around it, and the seats are far from it.
    #[test]
    fn the_husks_stay_on_the_stage() {
        let fire = Fire::new();
        let mut furthest: f32 = 0.0;
        for it in &fire.husks {
            let mut before = it.after(0.0).0;
            for tick in 1..=300 {
                let at = it.after(tick as f32 * 0.02).0;
                assert!(at.y > 0.0 && at.distance(before) < 0.25, "from {before} to {at}");
                before = at;
            }
            assert!(it.after(6.0).1.length() < 1e-3);
            let ends = spot(ROUND, turn_of(it.pile)) + vec2(before.x, before.z);
            furthest = furthest.max(ends.length());
        }
        assert!((6.0..7.7).contains(&furthest), "one flies {furthest:.2} m far");
        let sparks = |time: f32| fire.sparks(time).count();
        assert!(sparks(kicked(0) - 0.1) == 0 && sparks(kicked(0) + 0.3) > 60, "{}", sparks(kicked(0) + 0.3));
        assert!(fire.flames(80.0).count() >= 10 && fire.flames(119.0).count() == 0);
    }
}
