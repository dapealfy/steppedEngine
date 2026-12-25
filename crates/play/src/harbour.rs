//! Boats that lie at anchor off the beaches, so that there is always one to take. Where they
//! lie follows from the island alone: one at most in every square of so many metres.

use std::collections::HashMap;

use glam::{IVec2, Vec2, Vec3, ivec2, vec2, vec3};
use studio_assets::cars::Class;
use studio_core::BuildingKind;

use crate::crowd::Luck;
use crate::land::Land;
use crate::math::heading_of;
use crate::{Play, STEP};

/// How large these squares are, in metres.
const SQUARE: f32 = 230.0;
/// Boats are there once the player is this close, and leave beyond the second distance.
const THERE: [f32; 2] = [330.0, 430.0];
/// Closer than this none appears that was not there from the beginning.
const SEEN: f32 = 90.0;
/// The sea is this deep where they lie: enough for any of them, but one can wade there.
const DEPTH: [f32; 2] = [0.74, 0.90];
/// Seconds from one look around to the next.
const LOOK: f32 = 0.5;

/// Where one lies: on the bed of the sea, with its bow to the open sea.
#[derive(Clone, Copy, Debug)]
struct Berth {
    place: Vec2,
    heading: f32,
    luck: Luck,
}

#[derive(Default)]
pub struct Harbour {
    /// What is known about each square so far.
    berths: HashMap<IVec2, Option<Berth>>,
    /// The boats that are out there by their keys, and where they came from.
    out: HashMap<IVec2, u32>,
    rest: f32,
    begun: bool,
    /// How far the middle of the wake is behind the boat that the player steers.
    pub(crate) trail: Vec2,
}

/// How far the ground rises to the east and to the south, for every metre.
fn slope(land: &Land, at: Vec2) -> Vec2 {
    const APART: f32 = 2.5;
    let rises = |way: Vec2| (land.ground(at + APART * way) - land.ground(at - APART * way)) / (2.0 * APART);
    vec2(rises(Vec2::X), rises(Vec2::Y))
}

impl Berth {
    /// The one in a square, if a boat can lie there and somebody can get to it.
    fn find(land: &Land, square: IVec2) -> Option<Self> {
        let sea = land.sea?;
        let mut luck = Luck::new((u64::from(square.x as u32) << 32 | u64::from(square.y as u32)) ^ 0xb0a7);
        (0..10).find_map(|_| {
            let mut at = (square.as_vec2() + vec2(luck.share(), luck.share())) * SQUARE;
            // Up or down the beach until the water is as deep as it should be.
            for _ in 0..12 {
                let away = sea - land.ground(at) - 0.5 * (DEPTH[0] + DEPTH[1]);
                let slope = slope(land, at);
                if slope.length() < 0.003 {
                    break;
                }
                at += (slope * away / slope.length_squared()).clamp_length_max(24.0);
            }
            let up = slope(land, at);
            let (steep, up) = (up.length(), up.normalize_or_zero());
            let depth = |far: f32| sea - land.ground(at + far * up);
            let turned = Vec2::from_angle(luck.between(-0.7, 0.7)).rotate(-up);
            let fits = (at / SQUARE).floor().as_ivec2() == square
                && land.heights.contains(at.x, at.y)
                && land.water(at) == Some(sea)
                && (DEPTH[0]..DEPTH[1]).contains(&depth(0.0))
                && (0.006..0.14).contains(&steep)
                // A beach close by, but no cliff, and the open sea on the other side.
                && (4..12).any(|it| (-2.5..-0.3).contains(&depth(5.0 * it as f32)))
                && depth(12.0) > -2.0
                && depth(-35.0) > 1.4
                && [4.0, -4.0].iter().all(|it| sea - land.ground(at + *it * turned) > 0.5)
                && land.roads.at(at).is_none_or(|it| it.edge > 6.0)
                && !land.settled.lots.iter().any(|it| it.kind == BuildingKind::Harbour && it.distance(at) < 12.0);
            fits.then(|| Self { place: at, heading: heading_of(vec3(turned.x, 0.0, turned.y)), luck })
        })
    }
}

impl Play {
    /// Lets boats come and go with the player.
    pub(crate) fn tend_boats(&mut self) {
        let boat = self.driving.map(|it| &self.cars[it]).filter(|it| it.kind.class == Class::Boat);
        let wake = boat.map_or(Vec2::ZERO, |it| {
            let ahead = it.now.1 * Vec3::Z;
            vec2(ahead.x, ahead.z).normalize_or_zero() * (0.55 * it.speed).clamp(0.0, 11.0)
        });
        let trail = &mut self.harbour.trail;
        *trail += (wake - *trail).clamp_length_max(9.0 * STEP);
        self.harbour.rest -= STEP;
        let Some(sea) = self.around.land.sea.filter(|_| self.harbour.rest <= 0.0) else { return };
        let boats: Vec<usize> = (0..self.makes.len()).filter(|&it| self.makes[it].kind.class == Class::Boat).collect();
        if boats.is_empty() {
            return;
        }
        self.harbour.rest = LOOK;
        let middle = self.focus().0;
        let middle = vec2(middle.x, middle.z);
        let boards = self.boarding.as_ref().map(|it| it.key);
        let driven = self.driving.map(|it| self.cars[it].key);
        let away = |it: Vec3| vec2(it.x, it.z).distance(middle);
        // Whatever is far away goes, wherever somebody has left it.
        let leaves = |play: &Self, key: u32| {
            let boat = play.cars.iter().find(|it| it.key == key);
            boat.is_none_or(|it| away(it.now.0) > THERE[1] && ![boards, driven].contains(&Some(key)))
        };
        let gone: Vec<(IVec2, u32)> = self.harbour.out.iter().map(|it| (*it.0, *it.1)).filter(|it| leaves(self, it.1)).collect();
        for (square, key) in gone {
            self.harbour.out.remove(&square);
            self.take_away(key);
        }
        let land = self.around.land.clone();
        let reach = (THERE[0] / SQUARE).ceil() as i32;
        let home = (middle / SQUARE).floor().as_ivec2();
        let begun = std::mem::replace(&mut self.harbour.begun, true);
        for square in (-reach..=reach).flat_map(|x| (-reach..=reach).map(move |y| home + ivec2(x, y))) {
            let berth = *self.harbour.berths.entry(square).or_insert_with(|| Berth::find(&land, square));
            let Some(mut berth) = berth.filter(|_| !self.harbour.out.contains_key(&square)) else { continue };
            let far = berth.place.distance(middle);
            let taken = self.cars.iter().any(|it| vec2(it.now.0.x, it.now.0.z).distance(berth.place) < 14.0);
            if far > THERE[0] || (begun && far < SEEN) || taken {
                continue;
            }
            // The canoes of the fishermen are the most common ones.
            let own = |it: usize| self.makes[it].kind.hull.map_or(0.0, |it| it.common);
            let mut pick = berth.luck.share() * boats.iter().map(|&it| own(it)).sum::<f32>();
            let make = boats.iter().copied().find(|&it| {
                pick -= own(it);
                pick <= 0.0
            });
            let make = make.unwrap_or(boats[0]);
            let kind = self.makes[make].kind;
            let paint = *berth.luck.pick(kind.paints);
            let deep = kind.hull.map_or(0.0, |it| it.draft);
            let key = self.put(make, vec3(berth.place.x, sea - deep, berth.place.y), berth.heading, paint);
            self.harbour.out.insert(square, key);
        }
    }

    /// The closest place to lie at anchor around another one, and which way the bow points.
    pub(crate) fn closest_berth(&self, middle: Vec2) -> Option<(Vec3, f32)> {
        const REACH: i32 = 20;
        let land = &self.around.land;
        let home = (middle / SQUARE).floor().as_ivec2();
        let squares = (-REACH..=REACH).flat_map(|x| (-REACH..=REACH).map(move |y| home + ivec2(x, y)));
        let closest = squares.filter_map(|it| Berth::find(land, it)).min_by(|a, b| a.place.distance(middle).total_cmp(&b.place.distance(middle)))?;
        Some((vec3(closest.place.x, land.sea?, closest.place.y), closest.heading))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use studio_core::{HeightField, Network, Swell};
    use studio_town::Settled;

    use super::*;

    /// A beach that rises by 4 % to the north, with the shore in the middle.
    fn beach() -> Land {
        let side = 513;
        let far = 1024.0;
        let heights = (0..side).flat_map(|row| (0..side).map(move |_| (0.5 - row as f32 / (side - 1) as f32) * far * 0.04));
        Land {
            heights: Arc::new(HeightField::new(far, side, heights.collect())),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: Some(0.0),
            pools: Vec::new(),
            swell: Swell::default(),
        }
    }

    #[test]
    fn boats_lie_off_the_beach_where_one_can_wade_to_them() {
        let land = beach();
        let found: Vec<Berth> = (-3..3).flat_map(|x| (-3..3).map(move |y| ivec2(x, y))).filter_map(|it| Berth::find(&land, it)).collect();
        println!("{} berths: {found:.1?}", found.len());
        assert!(found.len() >= 3);
        for it in &found {
            let deep = -land.ground(it.place);
            assert!((DEPTH[0]..DEPTH[1]).contains(&deep) && deep < crate::person::DEEP - 0.15, "{deep} m deep");
            // With the bow to the south, to the open sea.
            assert!(it.heading.cos() < -0.6, "heading {}", it.heading);
        }
    }
}
