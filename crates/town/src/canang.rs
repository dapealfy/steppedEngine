//! Canang sari: small trays of palm leaf with flowers, pandan and a stick of incense. Somebody puts
//! them down every morning in front of each shop and each gate, in every shrine, at the kerb and
//! wherever roads meet. Those of yesterday often still lie beside them.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::{HeightField, Network, Pavement, right_of};

use crate::dice::Dice;
use crate::layout::Lot;
use crate::mesh::Kit;
use crate::props::Prop;

/// A few of them at a road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Offering {
    pub foot: Vec3,
    pub ahead: Vec2,
    pub count: usize,
    pub seed: u32,
}

/// Those along the streets of the towns: on the pavement beside the kerb, on the asphalt at its
/// edge, and at the corners where two streets meet.
pub fn at_roads(network: &Network, heights: &HeightField) -> Vec<Offering> {
    let mut found: Vec<Offering> = Vec::new();
    for (index, way) in network.ways.iter().enumerate() {
        if way.river || way.path || way.pavement == Pavement::None {
            continue;
        }
        let mut dice = Dice::new(way.id.0 ^ 0x000c_a7a6);
        // How far along it, on which side, and how far from the kerb: beside it on the pavement is more than nothing.
        let mut places: Vec<(f32, f32, f32, usize)> = Vec::new();
        for junction in network.junctions(index) {
            for (at, step) in [(junction.from as f32, -3.2), (junction.to as f32, 3.2)] {
                if dice.chance(0.62) {
                    places.push((at + step, dice.sign(), -0.38, 1 + dice.below(3)));
                }
            }
        }
        let mut along = dice.range(8.0, 30.0);
        while along < way.course.length - 6.0 {
            let on_road = dice.chance(0.4);
            places.push((along, dice.sign(), if on_road { -0.30 } else { dice.range(0.32, 0.55) }, 1 + dice.below(2)));
            along += dice.range(22.0, 58.0);
        }
        for (along, side, out, count) in places {
            let seed = dice.fork(along as u32).seed();
            if !(3.0..way.course.length - 3.0).contains(&along) || way.bridges.iter().chain(&way.tunnels).any(|it| it.contains(&along)) {
                continue;
            }
            let station = way.course.at(along);
            let place = station.place + right_of(station.ahead) * side * (way.half_at(along) + out);
            // Another road is there, or other offerings.
            let crossed = network.at_without(place, index).is_some_and(|it| it.edge < 0.8);
            if crossed || found.iter().rev().take(40).any(|it| vec2(it.foot.x, it.foot.z).distance(place) < 5.0) {
                continue;
            }
            let height = heights.height(place.x, place.y) + if out > 0.0 { way.kerb() } else { 0.0 };
            found.push(Offering { foot: vec3(place.x, height + 0.004, place.y), ahead: station.ahead, count, seed });
        }
    }
    found
}

impl Kit<'_> {
    /// So many of them side by side on whatever is there.
    pub(crate) fn canang(&mut self, foot: Vec3, count: usize, dice: &Dice) {
        if !self.near() {
            return;
        }
        let mut dice = dice.fork(910);
        let way = dice.range(0.0, TAU);
        for one in 0..count {
            let apart = if one == 0 { 0.0 } else { dice.range(0.165, 0.21) };
            let at = Vec2::from_angle(way + 1.9 * one as f32 + dice.range(-0.25, 0.25)) * apart;
            let old = dice.chance(if one == 0 { 0.1 } else { 0.35 });
            let prop = if old { Prop::CanangOld } else { Prop::Canang };
            self.prop(prop, foot + vec3(at.x, 0.0, at.y), dice.range(-PI, PI));
        }
    }

    /// Those at a gate or a door between `from` and `to`, on the pavement before it, for most of all owners.
    pub(crate) fn canang_at_gate(&mut self, lot: &Lot, from: f32, to: f32) {
        let mut dice = Dice::new(lot.seed).fork(911 + (10.0 * from).abs() as u32);
        if !dice.chance(0.7) {
            return;
        }
        // At one side of the way in, where nobody steps on them.
        let side = if dice.chance(0.5) { from + 0.18 } else { to - 0.18 };
        let count = 1 + usize::from(dice.chance(0.45)) + usize::from(dice.chance(0.2));
        self.canang(vec3(side, lot.rise(side) + 0.004, -dice.range(0.72, 0.86)), count, &dice);
    }
}

#[cfg(test)]
mod tests {
    use studio_core::{HeightField, Scene};

    use super::*;

    #[test]
    fn they_lie_along_the_streets_of_the_towns_and_beside_each_other() {
        let scene = Scene::island();
        let network = Network::of(&scene);
        let heights = HeightField::level(scene.size, 513);
        let found = at_roads(&network, &heights);
        assert!((600..9000).contains(&found.len()), "{} of them", found.len());
        assert!(found.iter().all(|it| it.foot.is_finite() && (1..=3).contains(&it.count)));
        assert_eq!(found, at_roads(&network, &heights));
    }
}
