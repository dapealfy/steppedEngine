//! Large screens of LEDs, as they stand at the big junctions of Bali, where people call them
//! videotron. Each looks across its junction, so that whoever waits at the lights has to watch
//! its adverts. Most of them stand on two columns over a post of the police, which gets a new
//! house in return. Where there is no room for that, one post on the pavement carries them. Here
//! is what holds the lamps: a frame with carved ornaments, cabinets, and a gangway behind them
//! for those who come to repair it. The lamps themselves, and the light that they shed on the
//! street, are drawn by the renderer: see screens.rs there.

use std::collections::HashMap;
use std::f32::consts::TAU;

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::structures::PAVEMENT;
use studio_core::{HeightField, Network, Pavement, Road, Signal, Town, right_of};

use crate::dice::Dice;
use crate::layout::{Lot, town_at};
use crate::lines::{Cable, Pole};
use crate::mesh::{Detail, Facts, Kit, Paint, Plant, look};
use crate::road_signs::RoadSign;
use crate::signals::Post;

mod carved;
mod police_post;

/// How large the lit part of a screen is, in metres.
pub const SIZE: Vec2 = vec2(9.6, 4.8);
/// So many cabinets with lamps are next to each other and on top of each other.
const CABINETS: [usize; 2] = [5, 5];
/// How far in front of what carries it the cabinets end, and how much further the lamps.
const FRONT: f32 = 0.92;
const LAMPS: f32 = 0.03;
/// How wide the frame around the lamps is, and how much of it there is below them.
const RIM: f32 = 0.24;
const SILL: f32 = 0.44;
/// The radius of the post on the pavement, and that of its plinth.
const THICK: f32 = 0.36;
const PLINTH: f32 = 0.68;
/// Where the two columns stand, and half of how thick they are.
const COLUMNS: f32 = 3.0;
const COLUMN: f32 = 0.25;

/// What carries a screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stand {
    /// A post on the pavement.
    Post,
    /// Two columns over a post of the police, which has this name.
    Police(String),
}

impl Stand {
    /// How high the lowest lamps are above the ground. A post on the pavement has to lift them
    /// over trucks and traffic lights.
    fn lift(&self) -> f32 {
        if *self == Self::Post { 7.0 } else { 4.90 }
    }

    /// What it covers of the ground: from its left end to its right one, and from in front of
    /// the middle to behind it.
    fn ground(&self) -> [f32; 4] {
        if *self == Self::Post { [-PLINTH, -PLINTH, PLINTH, PLINTH] } else { police_post::GROUND }
    }
}

/// A screen that shows adverts.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    /// The ground below its middle: the pavement, or the floor of the post of the police.
    pub foot: Vec3,
    /// Which way those look who look at it.
    pub ahead: Vec2,
    pub stand: Stand,
}

impl Screen {
    /// The middle of its lamps.
    pub fn middle(&self) -> Vec3 {
        self.at(0.0, self.stand.lift() + 0.5 * SIZE.y, -FRONT - LAMPS)
    }

    /// To the right for those who look at it.
    pub fn right(&self) -> Vec3 {
        let right = right_of(self.ahead);
        vec3(right.x, 0.0, right.y)
    }

    /// Which way its lamps shine.
    pub fn out(&self) -> Vec3 {
        vec3(-self.ahead.x, 0.0, -self.ahead.y)
    }

    /// A place in the world: so far to the right of its foot, so high, and so far behind it.
    fn at(&self, across: f32, up: f32, behind: f32) -> Vec3 {
        self.foot + self.right() * across + Vec3::Y * up - self.out() * behind
    }

    /// The other way round.
    fn seen(&self, place: Vec3) -> Vec3 {
        let away = place - self.foot;
        vec3(away.dot(self.right()), away.y, -away.dot(self.out()))
    }

    /// Whether a cable would run through it.
    pub fn meets(&self, cable: &Cable) -> bool {
        let low = self.stand.lift() - 1.2;
        (0..=24).any(|step| {
            let at = self.seen(cable.at(step as f32 / 24.0));
            at.x.abs() < 0.5 * SIZE.x + 0.7 && at.z.abs() < FRONT + 0.4 && (low..self.stand.lift() + SIZE.y + 1.2).contains(&at.y)
        })
    }

    /// How far a place is from what stands on the ground, and below zero in it.
    pub fn away(&self, place: Vec2) -> f32 {
        let at = self.seen(vec3(place.x, self.foot.y, place.y));
        let [x0, z0, x1, z1] = self.stand.ground();
        let off = vec2((x0 - at.x).max(at.x - x1), (z0 - at.z).max(at.z - z1));
        off.max(Vec2::ZERO).length() + off.max_element().min(0.0)
    }

    /// The corners of the house below it, if there is one.
    pub fn house(&self) -> Option<[Vec2; 4]> {
        let [x0, z0, x1, z1] = police_post::WALLS;
        let corners = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)].map(|(x, z)| flat(self.at(x, 0.0, z)));
        (self.stand != Stand::Post).then_some(corners)
    }

    /// Low shrubs along the wall of the police, on both sides of its door.
    pub fn garden(&self) -> Vec<Plant> {
        if self.stand == Stand::Post {
            return Vec::new();
        }
        let mut dice = Dice::new((self.foot.x * 31.0).to_bits() ^ self.foot.z.to_bits());
        let beds = police_post::BEDS.iter().flat_map(|&[from, to, z]| (0..).map(move |it| (from + 0.42 * it as f32, z)).take_while(move |it| it.0 < to));
        beds.map(|(x, z)| Plant {
            asset: "shrub",
            form: dice.pick(&[0, 1, 5, 5, 6]),
            place: self.at(x + dice.range(-0.06, 0.06), 0.02, z + dice.range(-0.04, 0.04)),
            scale: dice.range(0.24, 0.38),
            turn: dice.range(0.0, TAU),
        })
        .collect()
    }

    /// Two corners of a box around all of it.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let [x0, z0, x1, z1] = self.stand.ground();
        let wide = 0.5 * SIZE.x + 0.8;
        let corners = [(x0.min(-wide), z0.min(-1.5)), (x1.max(wide), z0.min(-1.5)), (x1.max(wide), z1.max(1.5)), (x0.min(-wide), z1.max(1.5))];
        let places = corners.map(|(x, z)| self.at(x, 0.0, z));
        let low = places.into_iter().fold(Vec3::MAX, Vec3::min);
        let high = places.into_iter().fold(Vec3::MIN, Vec3::max);
        (low - Vec3::Y * 1.2, high + Vec3::Y * (self.stand.lift() + SIZE.y + 1.6))
    }
}

/// A screen, and the eyes of those who drive towards it.
pub struct Place {
    pub screen: Screen,
    eyes: Vec<Vec3>,
}

impl Place {
    /// Whether a plant stands in its way, or a tree between it and somebody who drives towards
    /// it. Whoever rents a screen has those cut.
    pub fn is_behind(&self, plant: &Plant) -> bool {
        let trunk = vec2(plant.place.x, plant.place.z);
        if self.screen.away(trunk) < 0.35 {
            return true;
        }
        let tall = match plant.asset {
            "slim_tree" | "flame_tree" | "column_tree" | "round_tree" | "mast_tree" => 11.0,
            "coconut_palm" | "broadleaf" | "broad_tree" | "rain_tree" | "banyan" => 15.0,
            _ => return false,
        } * plant.scale;
        let middle = self.screen.middle();
        if trunk.distance(vec2(middle.x, middle.z)) > 60.0 {
            return false;
        }
        let near = self.screen.seen(plant.place);
        if near.x.abs() < 0.5 * SIZE.x + 1.8 && near.z.abs() < FRONT + 1.8 {
            return true;
        }
        self.eyes.iter().any(|&eye| {
            [-0.42, 0.0, 0.42].iter().any(|share| {
                let to = middle + self.screen.right() * share * SIZE.x;
                let (from, along) = (vec2(eye.x, eye.z), vec2(to.x - eye.x, to.z - eye.z));
                let on = (trunk - from).dot(along) / along.length_squared().max(1e-3);
                let (beside, high) = (trunk.distance(from + along * on), eye.y + (to.y - eye.y) * on);
                (0.0..1.0).contains(&on) && beside < 1.9 && high < plant.place.y + tall
            })
        })
    }
}

/// What stands around a junction already.
pub struct Around<'a> {
    pub towns: &'a [Town],
    /// The roads with their names.
    pub roads: &'a [Road],
    pub lots: &'a [Lot],
    pub facts: &'a [Facts],
    pub poles: &'a [Pole],
    pub posts: &'a [Post],
    pub signs: &'a [RoadSign],
    pub cables: &'a [Cable],
}

/// Where screens stand: at the best corner of the junctions with the most traffic, and never two
/// close to each other. `network` knows the paths between the houses.
pub fn places(network: &Network, heights: &HeightField, around: &Around<'_>) -> Vec<Place> {
    let mut found: Vec<(f32, f32, Place)> = network.signals.iter().filter_map(|signal| best(network, heights, signal, around)).collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut kept: Vec<Place> = Vec::new();
    for (_, apart, place) in found {
        if kept.iter().all(|it| it.screen.foot.distance(place.screen.foot) > apart) {
            kept.push(place);
        }
    }
    kept
}

/// The best corner of a junction, how good it is, and how far away the next screen has to be.
fn best(network: &Network, heights: &HeightField, signal: &Signal, around: &Around<'_>) -> Option<(f32, f32, Place)> {
    let town = town_at(around.towns, signal.place).map(|it| it.0);
    // Villages and the old towns in the hills keep their streets free of them. Where there are
    // many banners, there are also more of these.
    if town.is_some_and(|it| it.tradition > 0.65) {
        return None;
    }
    let signs = town.map_or(0.0, |it| it.signs);
    let ways = signal.approaches.iter().map(|it| &network.ways[it.way]);
    let traffic: f32 = ways.filter(|it| it.pavement != Pavement::None).map(|it| it.half).sum();
    if traffic < 14.0 - 7.0 * signs {
        return None;
    }
    let close = around.near(signal.place);
    let drivers = drivers(network, signal);
    let name = street(network, signal, around.roads);
    let choose = |stand: &Stand| {
        let corners = corners(network, signal, stand).into_iter().filter_map(|(place, ahead, worse)| {
            let screen = stood(network, heights, place, ahead, stand)?;
            let room = room(network, &screen, &close)?;
            let seen: f32 = drivers.iter().map(|it| it.weight * close.shows(&screen, it)).sum();
            Some((seen + 0.4 * room - worse, seen, screen))
        });
        corners.max_by(|a, b| a.0.total_cmp(&b.0))
    };
    let (alone, police) = (choose(&Stand::Post), choose(&Stand::Police(name)));
    // Most of those who come have to see it, or it does better on the pavement.
    let enough = 0.6 * alone.as_ref().map_or(0.0, |it| it.1);
    let (score, _, screen) = police.filter(|it| it.1 > enough).or(alone)?;
    let eyes = drivers.iter().filter(|it| it.way.dot(screen.ahead) > 0.3).flat_map(|it| it.eyes).collect();
    Some((score + 0.2 * traffic, 400.0 - 240.0 * signs, Place { screen, eyes }))
}

/// Those who come to a junction on one of its roads.
struct Driver {
    way: Vec2,
    /// Wide roads count for more.
    weight: f32,
    eyes: [Vec3; 4],
}

fn drivers(network: &Network, signal: &Signal) -> Vec<Driver> {
    let each = signal.approaches.iter().map(|approach| {
        let road = &network.ways[approach.way];
        let way = approach.ahead(network);
        let eyes = [10.0, 22.0, 36.0, 52.0].map(|metres| {
            let along = approach.before(metres).clamp(0.0, road.course.length);
            let at = road.course.at(along);
            // People drive on the left.
            let lane = at.place - right_of(way) * 0.5 * road.half_at(along);
            vec3(lane.x, at.height + 1.9, lane.y)
        });
        Driver { way, weight: road.half, eyes }
    });
    each.collect()
}

/// The name of the road at a junction that has the fewest other ones, as it is on a sign.
fn street(network: &Network, signal: &Signal, roads: &[Road]) -> String {
    let mut crossings: HashMap<usize, usize> = HashMap::new();
    for it in network.signals.iter().flat_map(|it| &it.approaches) {
        *crossings.entry(it.way).or_default() += 1;
    }
    let names = signal.approaches.iter().filter_map(|it| {
        let road = roads.iter().find(|road| road.id == network.ways[it.way].id)?;
        Some((crossings[&it.way], called(&road.name)?))
    });
    names.min().map_or(String::from("KOTA"), |it| it.1)
}

/// What people call a road, without the words for its kind. An alley has only a number.
fn called(name: &str) -> Option<String> {
    let words: Vec<&str> = name.split_whitespace().skip_while(|it| matches!(*it, "Jalan" | "Raya" | "Bypass")).collect();
    let short = words.join(" ").to_uppercase();
    (!short.is_empty() && short.len() <= 20 && !short.contains(|it: char| it.is_ascii_digit())).then_some(short)
}

/// Places at the corners of a junction, which way those look who look at a screen there, and how
/// much worse than others a place is.
fn corners(network: &Network, signal: &Signal, stand: &Stand) -> Vec<(Vec2, Vec2, f32)> {
    let outs: Vec<Vec2> = signal.approaches.iter().map(|it| -it.ahead(network)).collect();
    let mut found = Vec::new();
    for index in 0..outs.len() {
        let (a, b) = (outs[index], outs[(index + 1) % outs.len()]);
        let angle = a.perp_dot(b).atan2(a.dot(b)).rem_euclid(TAU);
        if !(0.95..3.5).contains(&angle) {
            continue;
        }
        let across = Vec2::from_angle(0.5 * angle).rotate(a);
        if *stand == Stand::Post {
            // Not only the corner itself: a few steps along one of the roads there may be more room.
            for share in [0.5, 0.42, 0.58, 0.34, 0.66, 0.26, 0.74] {
                let to = Vec2::from_angle(share * angle).rotate(a);
                let clear = |&far: &f32| network.at(signal.place + to * far).is_none_or(|near| near.edge > PLINTH + 0.45);
                let Some(far) = (8..120).map(|step| 0.25 * step as f32).find(clear) else { continue };
                for more in [0.0, 1.0, 2.5, 4.0] {
                    found.push((signal.place + to * (far + more), across, 0.8 * more + 5.0 * (share - 0.5_f32).abs()));
                }
            }
            continue;
        }
        // A house looks across the corner, or stands beside one of the roads and faces it.
        for ahead in [across, a.perp(), -b.perp()] {
            for step in -13..=13 {
                let begins = signal.place + ahead.perp() * 2.0 * step as f32;
                let inside = |place: Vec2| {
                    let to = place - signal.place;
                    to.length() < 34.0 && a.perp_dot(to).atan2(a.dot(to)).rem_euclid(TAU) < angle
                };
                let clear = |&far: &f32| inside(begins + ahead * far) && is_beside(network, begins + ahead * far, ahead, stand.ground());
                let Some(far) = (4..32).map(|it| it as f32).find(clear) else { continue };
                for more in [0.0, 1.0, 2.0, 3.5, 5.0] {
                    let place = begins + ahead * (far + more);
                    if inside(place) && is_beside(network, place, ahead, stand.ground()) {
                        found.push((place, ahead, 0.22 * place.distance(signal.place)));
                    }
                }
            }
        }
    }
    found
}

/// Whether a piece of ground, seen by those who look `ahead`, lies beside all roads and their
/// pavements.
fn is_beside(network: &Network, place: Vec2, ahead: Vec2, [x0, z0, x1, z1]: [f32; 4]) -> bool {
    let right = right_of(ahead);
    (0..4).all(|row| {
        (0..9).all(|column| {
            let (x, z) = (x0 + (x1 - x0) * column as f32 / 8.0, z0 + (z1 - z0) * row as f32 / 3.0);
            network.at(place + right * x + ahead * z).is_none_or(|near| {
                let way = &network.ways[near.way];
                near.edge > if way.path { 0.3 } else if way.pavement == Pavement::None { 0.7 } else { PAVEMENT + 0.1 }
            })
        })
    })
}

/// Puts a screen on the ground there, unless that is too steep for it.
fn stood(network: &Network, heights: &HeightField, place: Vec2, ahead: Vec2, stand: &Stand) -> Option<Screen> {
    let kerb = |at: Vec2, reach: f32| network.at(at).filter(|it| it.edge < reach).map_or(0.0, |it| network.ways[it.way].kerb());
    let ground = |at: Vec2| heights.height(at.x, at.y);
    let height = if *stand == Stand::Post {
        // The pavement ends where it is no longer beside the road.
        ground(place) + kerb(place, PAVEMENT)
    } else {
        let [x0, z0, x1, z1] = stand.ground();
        let right = right_of(ahead);
        let all = (0..5).flat_map(|column| [z0, 0.5 * (z0 + z1), z1].map(|z| place + right * (x0 + (x1 - x0) * column as f32 / 4.0) + ahead * z));
        let (low, high) = all.fold((f32::MAX, f32::MIN), |(low, high), at| (low.min(ground(at)), high.max(ground(at))));
        if high - low > 0.8 {
            return None;
        }
        let door = place + ahead * z0;
        (high + 0.08).max(ground(door) + kerb(door, PAVEMENT + 1.5) + 0.04)
    };
    Some(Screen { foot: vec3(place.x, height, place.y), ahead, stand: stand.clone() })
}

/// Only what is close to a junction.
struct Close<'a> {
    lots: Vec<(&'a Lot, &'a Facts)>,
    poles: Vec<&'a Pole>,
    /// Where traffic lights and road signs stand, and how tall they are.
    posts: Vec<(Vec3, f32)>,
    cables: Vec<&'a Cable>,
}

fn flat(at: Vec3) -> Vec2 {
    vec2(at.x, at.z)
}

impl<'a> Around<'a> {
    fn near(&self, middle: Vec2) -> Close<'a> {
        let close = |at: Vec3| flat(at).distance(middle) < 90.0;
        Close {
            lots: self.lots.iter().zip(self.facts).filter(|it| it.0.distance(middle) < 45.0).collect(),
            poles: self.poles.iter().filter(|it| close(it.foot)).collect(),
            posts: self.posts.iter().map(|it| (it.foot, it.tall())).chain(self.signs.iter().map(|it| (it.foot, 3.0))).filter(|it| close(it.0)).collect(),
            cables: self.cables.iter().filter(|it| close(it.from) || close(it.to)).collect(),
        }
    }
}

impl Close<'_> {
    /// How much of a screen somebody sees who drives towards the junction, from 0 to 1.
    fn shows(&self, screen: &Screen, driver: &Driver) -> f32 {
        let facing = driver.way.dot(screen.ahead);
        if facing < 0.3 {
            return 0.0;
        }
        // Its lower half counts, on the left and on the right.
        let places = [-0.4, 0.4].map(|share| screen.middle() + screen.right() * share * SIZE.x - Vec3::Y * 0.25 * SIZE.y);
        let hidden = |eye: Vec3, to: Vec3| self.lots.iter().any(|(lot, facts)| is_between(lot, facts.top, eye, to));
        let seen = driver.eyes.iter().flat_map(|&eye| places.map(|to| (eye, to))).filter(|it| !hidden(it.0, it.1)).count();
        facing * seen as f32 / 8.0
    }
}

/// Whether one can't see from one place to another over a building with such a roof.
fn is_between(lot: &Lot, top: f32, from: Vec3, to: Vec3) -> bool {
    let on = |at: Vec3| {
        let off = flat(at) - lot.middle();
        vec2(off.dot(lot.right()), off.dot(lot.into))
    };
    // A house does not fill its lot, and its roof is not as high everywhere.
    let half = 0.5 * vec2(lot.width, lot.depth) - 0.8;
    let (start, along) = (on(from), on(to) - on(from) + 1e-5);
    let (one, other) = ((-half - start) / along, (half - start) / along);
    let (enters, leaves) = (one.min(other).max_element().max(0.0), one.max(other).min_element().min(1.0));
    enters < leaves && from.y + (to.y - from.y) * enters < top - 1.0
}

/// How good a corner is for what is around it, or nothing if there is no room for a screen.
fn room(network: &Network, screen: &Screen, around: &Close<'_>) -> Option<f32> {
    let foot = flat(screen.foot);
    let (half, lift) = (0.5 * SIZE.x + RIM, screen.stand.lift());
    let [x0, z0, x1, z1] = screen.stand.ground();
    let ground = |x: f32, z: f32| flat(screen.at(x0 + (x1 - x0) * x, 0.0, z0 + (z1 - z0) * z));
    // Nothing of it hangs over the lanes.
    if [-half, half].iter().any(|&x| network.at(flat(screen.at(x, 0.0, -FRONT))).is_some_and(|near| near.edge < 0.2)) {
        return None;
    }
    let (mut own, mut below) = (6.0_f32, 0.0);
    for (lot, facts) in &around.lots {
        if lot.distance(foot) > 12.0 {
            continue;
        }
        let away = (0..=12).flat_map(|x| [0.0, 0.33, 0.67, 1.0].map(|z| lot.distance(ground(x as f32 / 12.0, z)))).fold(f32::MAX, f32::min);
        own = own.min(away);
        let under = (-10..=10).any(|across| {
            [-FRONT, 0.0, 1.0].iter().any(|&behind| lot.distance(flat(screen.at(across as f32 * 0.1 * half, 0.0, behind))) < 0.25)
        });
        if under && facts.top > screen.foot.y + lift - 1.2 {
            return None;
        }
        below += f32::from(u8::from(under));
        // One still gets to the gates of others.
        let shut = |[a, b]: &[Vec3; 2]| (0..=6).any(|it| screen.away(flat(a.lerp(*b, it as f32 / 6.0))) < 0.9);
        if facts.ways_in.iter().any(shut) {
            return None;
        }
    }
    // Nothing tall goes through the cabinets, and nothing at all stands at the foot.
    let blocked = |place: Vec3, tall: f32| {
        let at = screen.seen(place);
        let through = at.x.abs() < half + 0.7 && at.z.abs() < FRONT + 0.6 && at.y + tall > lift - 1.0;
        through || screen.away(flat(place)) < 0.55
    };
    if own < 0.15 || around.poles.iter().any(|it| blocked(it.foot, it.tall)) || around.posts.iter().any(|it| blocked(it.0, it.1)) {
        return None;
    }
    let cables = around.cables.iter().filter(|it| screen.meets(it)).count() as f32;
    Some(0.5 * own - 3.0 * below - cables.min(8.0))
}

const STEEL: Paint = Paint::new(look::PAINT, [139, 143, 145]).with([75, 0, 0]).aged(0.45);
/// The columns, the girder on them, and what the cabinets hang on.
const BLUE: Paint = Paint::new(look::PAINT, [32, 42, 70]).with([85, 0, 0]).aged(0.4);
const DARK: Paint = Paint::new(look::PAINT, [52, 55, 59]).with([70, 0, 0]);
/// Between the lamps nothing shines.
const BLACK: Paint = Paint::new(look::PAINT, [9, 9, 10]).with([18, 0, 0]);
const FRAME: Paint = Paint::new(look::PAINT, [17, 20, 29]).with([80, 0, 0]).aged(0.2);
const CONCRETE: Paint = Paint::new(look::CONCRETE, [170, 167, 158]).aged(0.6);
/// The shape of a ring around it: the flat of a post, seen from above.
const BESIDE: [f32; 2] = [-1.0, 1.0];

impl Kit<'_> {
    /// Builds a screen with what carries it. The kit stands at its foot, and into it leads the
    /// way that those look who look at it.
    pub fn videotron(&mut self, stand: &Stand) {
        let lift = stand.lift();
        let (half, top) = (0.5 * SIZE.x + RIM, lift + SIZE.y);
        let back = -FRONT + 0.22;
        let steel = if let Stand::Police(name) = stand {
            self.police_post(name);
            for side in BESIDE {
                let (low, high) = (vec3(side * COLUMNS - COLUMN, -1.1, -COLUMN), vec3(side * COLUMNS + COLUMN, top - 0.45, COLUMN));
                self.block_shaded(low, high, BLUE, [0.7, 0.8], false);
            }
            BLUE
        } else {
            let tall = top - 0.55;
            self.solid(vec3(-0.25, 0.0, -0.25), vec3(0.25, tall, 0.25), false);
            self.tube(&[Vec3::NEG_Y * 0.6, Vec3::Y * tall], &[THICK, THICK - 0.03], self.round(30), STEEL);
            STEEL
        };
        self.block_shaded(vec3(-half, lift - SILL, -FRONT), vec3(half, top + RIM, back), BLACK, [0.8, 1.0], true);
        if self.detail >= Detail::Distant {
            return;
        }
        // The gangway behind the cabinets, and what carries it.
        let floor = lift - SILL - 0.08;
        self.block_shaded(vec3(-half, floor - 0.05, back + 0.04), vec3(half, floor, 1.02), STEEL.shaded(0.8), [0.6, 0.7], true);
        if *stand == Stand::Post {
            for side in BESIDE {
                self.beam(vec3(side * 0.2, lift - 2.5, 0.12), vec3(side * 3.3, floor - 0.12, 0.12), 0.14, 0.18, STEEL);
            }
            self.lathe(Vec3::ZERO, &[(PLINTH, -0.6), (PLINTH, 0.30), (PLINTH - 0.05, 0.36), (0.0, 0.36)], self.round(32), CONCRETE);
        } else {
            let end = COLUMNS + COLUMN;
            self.block_shaded(vec3(-end, floor - 0.63, -0.45), vec3(end, floor - 0.05, -0.05), BLUE, [0.6, 0.8], true);
        }
        // Around the frame there are carved ornaments, as on a temple.
        let face = -FRONT + 0.02;
        self.lotus(vec3(0.0, top + RIM, face));
        for (x, y) in [(-1.0, 1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
            self.curls(vec3(x * half, if y > 0.0 { top + RIM } else { lift - SILL }, face), vec2(x, y));
        }
        if !self.sees(0.25) {
            return;
        }
        // The frame around the lamps stands out a little, and shades their rim.
        for (from, to) in [
            (vec3(-half, lift - SILL, 0.0), vec3(half, lift, 0.0)),
            (vec3(-half, top, 0.0), vec3(half, top + RIM, 0.0)),
            (vec3(-half, lift, 0.0), vec3(-half + RIM, top, 0.0)),
            (vec3(half - RIM, lift, 0.0), vec3(half, top, 0.0)),
        ] {
            self.block_shaded(from - Vec3::Z * (FRONT + 0.07), to - Vec3::Z * FRONT, FRAME, [0.9, 1.0], true);
        }
        // What holds the cabinets: beams from one end to the other, and posts between them.
        for up in [0.75, 2.4, 4.05] {
            let y = lift + up;
            self.beam(vec3(-half + 0.1, y, -0.50), vec3(half - 0.1, y, -0.50), 0.16, 0.22, steel);
            if *stand == Stand::Post {
                self.block_shaded(vec3(-0.30, y - 0.24, -0.44), vec3(0.30, y + 0.24, -0.22), STEEL, [0.6, 0.7], true);
            } else {
                for side in BESIDE {
                    self.beam(vec3(side * COLUMNS, y, -0.46), vec3(side * COLUMNS, y, -COLUMN), 0.3, 0.3, BLUE);
                }
            }
        }
        let wide = SIZE.x / CABINETS[0] as f32;
        for post in 0..=CABINETS[0] {
            let x = -0.5 * SIZE.x + wide * post as f32;
            self.beam(vec3(x, lift - 0.08, -0.64), vec3(x, top + 0.08, -0.64), 0.09, 0.10, steel);
        }
        self.gangway(floor, half);
        if self.near() {
            // The frame below the lamps is made of pieces, and short feet lift it off its girder.
            let mut kit = self.little();
            for seam in 1..5 {
                let x = -half + 2.0 * half * seam as f32 / 5.0;
                kit.block_shaded(vec3(x - 0.006, lift - SILL, -FRONT - 0.073), vec3(x + 0.006, lift - 0.01, -FRONT - 0.069), BLACK, [0.4, 0.5], false);
            }
            kit.cabinets(lift, back);
        }
        if *stand == Stand::Post {
            self.ladder(floor);
        } else {
            self.little().feet(floor);
        }
    }

    /// What two columns need besides: caps, short feet for the frame, plates with bolts, and
    /// the box where the power comes in.
    fn feet(&mut self, floor: f32) {
        for x in [-2.6, -1.3, 0.0, 1.3, 2.6] {
            self.block_shaded(vec3(x - 0.09, floor, -0.62), vec3(x + 0.09, floor + 0.08, -0.40), BLUE, [0.5, 0.6], true);
        }
        let x = -COLUMNS;
        self.block_shaded(vec3(x - 0.42, -0.3, -0.42), vec3(x + 0.30, 0.10, 0.42), CONCRETE, [0.7, 0.9], false);
        self.block_shaded(vec3(x - 0.36, 0.10, -0.36), vec3(x + 0.28, 0.13, 0.36), BLUE, [0.8, 0.9], false);
        if self.near() {
            for (a, b) in [(-1.0, -1.0), (-1.0, 0.0), (-1.0, 1.0), (0.0, -1.0), (0.0, 1.0)] {
                self.post(vec3(x + a * 0.31, 0.13, b * 0.31), vec3(0.045, 0.05, 0.045), STEEL.shaded(0.7));
            }
        }
        // The box hangs on the left column, and a pipe leads from it to the cabinets.
        let grey = Paint::new(look::PAINT, [168, 171, 169]).with([90, 0, 0]).aged(0.5);
        let side = x - COLUMN;
        self.block_shaded(vec3(side - 0.26, 0.95, -0.20), vec3(side, 1.75, 0.20), grey, [0.8, 0.95], true);
        self.tube(&[vec3(side - 0.06, 1.75, 0.10), vec3(side - 0.06, floor - 0.05, 0.10)], &[0.03], 6, grey);
    }

    /// The rails around the gangway behind the cabinets.
    fn gangway(&mut self, floor: f32, half: f32) {
        let mut kit = self.little();
        let (back, front) = (0.98, -0.58);
        for up in [0.55, 1.08] {
            let y = floor + up;
            kit.tube(&[vec3(-half, y, front), vec3(-half, y, back)], &[0.022], 6, STEEL);
            kit.tube(&[vec3(-half, y, back), vec3(half, y, back)], &[0.022], 6, STEEL);
            kit.tube(&[vec3(half, y, back), vec3(half, y, front)], &[0.022], 6, STEEL);
        }
        for post in 0..=6 {
            let x = -half + 2.0 * half * post as f32 / 6.0;
            kit.tube(&[vec3(x, floor, back), vec3(x, floor + 1.08, back)], &[0.022], 6, STEEL);
        }
    }

    /// The ladder on a post, which leads up to the gangway, the box where the power comes in,
    /// and the foot of the post with its bolts.
    fn ladder(&mut self, floor: f32) {
        let grey = Paint::new(look::PAINT, [168, 171, 169]).with([90, 0, 0]).aged(0.5);
        self.block_shaded(vec3(-0.34, 0.62, THICK - 0.04), vec3(0.34, 1.72, THICK + 0.30), grey, [0.7, 0.95], true);
        let mut kit = self.little();
        kit.tube(&[vec3(-0.30, 1.72, THICK + 0.05), vec3(-0.30, floor, THICK + 0.05)], &[0.035], 8, grey);
        let z = THICK + 0.24;
        for side in [-0.21, 0.21] {
            kit.tube(&[vec3(side, 2.7, z), vec3(side, floor + 1.05, z)], &[0.024], 6, STEEL);
        }
        if !kit.near() {
            return;
        }
        let rungs = ((floor - 2.8) / 0.3) as usize;
        for rung in 0..=rungs {
            let y = 2.8 + 0.3 * rung as f32;
            kit.tube(&[vec3(-0.21, y, z), vec3(0.21, y, z)], &[0.013], 5, STEEL);
            if rung % 4 == 1 {
                for side in [-0.21, 0.21] {
                    kit.beam(vec3(side, y + 0.1, THICK - 0.08), vec3(side, y + 0.1, z), 0.04, 0.02, STEEL);
                }
            }
        }
        // A cage around whoever climbs.
        let on = |step: usize| {
            let way = Vec2::from_angle(-0.25 + step as f32 / 10.0 * 3.64);
            vec3(way.x * 0.37, 0.0, z + 0.08 + way.y * 0.50)
        };
        let hoops = 5;
        let (first, last) = (4.7, floor + 0.98);
        for hoop in 0..hoops {
            let y = first + (last - first) * hoop as f32 / (hoops - 1) as f32;
            let ring: Vec<Vec3> = (0..=10).map(|step| on(step) + Vec3::Y * y).collect();
            kit.tube(&ring, &[0.012], 4, STEEL);
        }
        for step in [1, 3, 5, 7, 9] {
            kit.tube(&[on(step) + Vec3::Y * first, on(step) + Vec3::Y * last], &[0.012], 4, STEEL);
        }
        kit.foot_of_post();
    }

    /// The backs of the cabinets, with their fans and the cables that hand the picture on.
    fn cabinets(&mut self, lift: f32, back: f32) {
        let wide = SIZE.x / CABINETS[0] as f32;
        let high = SIZE.y / CABINETS[1] as f32;
        let slits = DARK.shaded(0.45);
        for row in 0..CABINETS[1] {
            for column in 0..CABINETS[0] {
                let low = vec3(-0.5 * SIZE.x + wide * column as f32, lift + high * row as f32, back);
                self.block_shaded(low + vec3(0.06, 0.03, 0.0), low + vec3(wide - 0.06, high - 0.03, 0.025), DARK, [0.7, 0.8], true);
                for fan in [0.32, 0.68] {
                    let middle = low + vec3(wide * fan, 0.62 * high, 0.027);
                    let rim: Vec<Vec3> = (0..14).map(|it| middle + (Vec2::from_angle(it as f32 / 14.0 * TAU) * 0.14).extend(0.0)).collect();
                    self.fan(&rim, Vec3::Z, 0.6, slits);
                    for bar in [-0.07, 0.0, 0.07] {
                        self.beam(middle + vec3(-0.13, bar, 0.004), middle + vec3(0.13, bar, 0.004), 0.008, 0.012, DARK);
                    }
                }
                self.block_shaded(low + vec3(0.12, 0.2, 0.025), low + vec3(0.15, 0.42, 0.05), STEEL, [0.8, 0.8], true);
                // The cable that hands the picture on to the next one.
                let hangs = |step: usize| {
                    let t = step as f32 / 6.0;
                    low + vec3((0.5 + 0.5 * t) * wide, 0.17 - 0.44 * t * (1.0 - t), 0.03 + 0.2 * t * (1.0 - t))
                };
                self.tube(&std::array::from_fn::<_, 7, _>(hangs), &[0.010], 5, slits);
            }
        }
    }

    /// What one only sees from close by around the foot of a post: its plate with ribs and bolts,
    /// the colours that keep drivers away from it, and the door of the box for the power.
    fn foot_of_post(&mut self) {
        // The plate of the post, with ribs and bolts, and the stripes on its plinth.
        self.lathe(Vec3::Y * 0.36, &[(0.56, 0.0), (0.56, 0.04), (THICK, 0.04)], 32, STEEL);
        for rib in 0..12 {
            let way = Vec2::from_angle(rib as f32 / 12.0 * TAU);
            let (out, aside) = (vec3(way.x, 0.0, way.y), vec3(-way.y, 0.0, way.x));
            let [low, far, high] = [out * (THICK - 0.01) + Vec3::Y * 0.39, out * 0.54 + Vec3::Y * 0.39, out * (THICK - 0.01) + Vec3::Y * 0.80];
            for face in [-1.0, 1.0] {
                self.tri([low, far, high].map(|it| it + aside * 0.008 * face), aside * face, 0.8, STEEL);
            }
            let between = Vec2::from_angle((rib as f32 + 0.5) / 12.0 * TAU) * 0.48;
            self.post(vec3(between.x, 0.40, between.y), vec3(0.045, 0.05, 0.045), STEEL.shaded(0.7));
        }
        let yellow = Paint::new(look::PAINT, [236, 184, 26]).with([60, 0, 0]).aged(0.55);
        let dark = Paint::new(look::PAINT, [26, 26, 27]).with([60, 0, 0]).aged(0.55);
        let around = |angle: f32, y: f32| vec3(angle.cos() * (PLINTH + 0.012), y, angle.sin() * (PLINTH + 0.012));
        for piece in 0..96 {
            // In three rows, so that they follow the round of it.
            let (stripe, row) = ((piece / 3) as f32, (piece % 3) as f32);
            let paint = if piece / 3 % 2 == 0 { yellow } else { dark };
            let (from, low) = (stripe / 32.0 * TAU + 0.07 * row, 0.03 + 0.09 * row);
            let to = from + TAU / 32.0;
            let places = [around(from, low), around(to, low), around(to + 0.07, low + 0.09), around(from + 0.07, low + 0.09)];
            self.face(places, around(0.5 * (from + to), 0.0), 0.8, paint);
        }
        // A door in the box for the power, and a warning on it.
        let z = THICK + 0.304;
        let grey = Paint::new(look::PAINT, [150, 153, 152]).with([90, 0, 0]).aged(0.5);
        self.block_shaded(vec3(-0.29, 0.68, z - 0.01), vec3(0.29, 1.66, z + 0.012), grey, [0.8, 0.9], true);
        let warning = [vec3(-0.11, 1.22, z + 0.016), vec3(0.11, 1.22, z + 0.016), vec3(0.0, 1.41, z + 0.016)];
        self.tri(warning, Vec3::Z, 0.95, yellow);
        let bolt = [vec2(0.015, 1.36), vec2(-0.03, 1.295), vec2(0.0, 1.295), vec2(-0.015, 1.24), vec2(0.03, 1.31), vec2(0.002, 1.31)];
        self.tri([bolt[0], bolt[1], bolt[5]].map(|it| it.extend(z + 0.019)), Vec3::Z, 0.95, dark);
        self.tri([bolt[2], bolt[3], bolt[4]].map(|it| it.extend(z + 0.019)), Vec3::Z, 0.95, dark);
        self.block_shaded(vec3(0.21, 1.12, z + 0.012), vec3(0.24, 1.24, z + 0.035), dark, [0.9, 0.9], true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_lamps_look_at_those_who_come() {
        for stand in [Stand::Post, Stand::Police(String::from("DIPA"))] {
            let screen = Screen { foot: vec3(10.0, 2.0, 5.0), ahead: vec2(0.0, 1.0), stand };
            let middle = screen.middle();
            assert!(middle.y > 9.0 && middle.z < 5.0 - FRONT && (middle.x - 10.0).abs() < 1e-5, "{middle}");
            assert!(screen.out().z < -0.99);
            // Whoever looks along z has west, which is less x, on the right.
            assert!(screen.right().x < -0.99);
            assert!(screen.seen(middle).distance(vec3(0.0, screen.stand.lift() + 0.5 * SIZE.y, -FRONT - LAMPS)) < 1e-4);
            // What stands on the ground is inside of its box, and a step beside it is not in it.
            let (low, high) = screen.bounds();
            assert!(low.y < 1.0 && high.y > 2.0 + screen.stand.lift() + SIZE.y);
            assert!(screen.away(vec2(10.0, 5.0)) < 0.0 && screen.away(vec2(10.0, 20.0)) > 10.0);
        }
    }

    #[test]
    fn a_road_is_called_by_its_own_name() {
        assert_eq!(called("Jalan Raya Kemenangan").as_deref(), Some("KEMENANGAN"));
        assert_eq!(called("Jalan"), None);
        assert_eq!(called("Gang 1, Kutara"), None);
    }
}
