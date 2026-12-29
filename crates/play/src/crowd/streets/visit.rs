//! Those who have come to see the temple on the cliff. They stay on its paths, and stop again and again to look at the sea or at
//! the gates, and to film them.

use glam::{Vec2, vec3};
use studio_core::BuildingKind;
use studio_core::cliff_temple::{self as plan, OUTER_COURT};

use super::{Land, Passerby, Plan, Spot, Surroundings, district, right_of, surface};
use crate::crowd::gesture::Doing;
use crate::math::{heading_of, way_of};

/// In the courts one looks at the gates, and everywhere else out to sea. That far around these ways one turns, in radians.
const TURNS: f32 = 0.7;
/// How often they stop, for each time that they think, and for how many seconds.
const STOPS: f32 = 0.011;
const STAYS: [f32; 2] = [7.0, 32.0];

/// Whether whoever walks there has come for the temple.
pub(super) fn is_visit(land: &Land, place: Vec2) -> bool {
    district(land, place) == Some(BuildingKind::CliffTemple)
}

/// Which way somebody looks who stops there, as a heading. `luck` goes from 0 to 1.
pub(super) fn view(place: Vec2, luck: f32) -> f32 {
    let at = plan::plan(place);
    let within = at.x.abs() < OUTER_COURT[2] && at.y > OUTER_COURT[1];
    // Along the cliffs the sea is rather in the west than beside the path.
    let toward = if within { Vec2::new(-0.3 * at.x, 158.0 - at.y) } else { Vec2::new(at.x.signum() * 0.5, 1.0) };
    let way = plan::world(at + toward) - place;
    heading_of(vec3(way.x, 0.0, way.y)) + (2.0 * luck - 1.0) * TURNS
}

/// Where somebody stands who looks at something from the edge of the path, close to its balustrade, and how high that is.
pub(super) fn beside(around: &Surroundings, spot: &Spot, facing: f32) -> (Vec2, f32) {
    /// So far from the edge.
    const APART: f32 = 0.5;
    let Plan::Alley { way, .. } = spot.plan else { return (spot.place, spot.level) };
    let (along, toward) = (way_of(spot.heading), way_of(facing));
    let right = right_of(Vec2::new(along.x, along.z));
    let side = right.dot(Vec2::new(toward.x, toward.z)).signum();
    let place = spot.place + right * side * (around.land.roads.ways[way].half - APART).max(0.0);
    let level = surface(around, vec3(place.x, spot.level + 1.0, place.y)).filter(|it| (it - spot.level).abs() < 0.3);
    level.map_or((spot.place, spot.level), |level| (place, level))
}

impl Passerby {
    /// Stops for a while on a path of the temple, but not on its stairs. `steep` is how much the path rises for every metre.
    pub(super) fn looks_about(&mut self, steep: f32) -> bool {
        if !self.visits || steep.abs() > 0.08 || !self.luck.chance(STOPS) {
            return false;
        }
        let facing = view(self.steering.place, self.luck.share());
        self.plan = Plan::Stand { facing, left: self.luck.between(STAYS[0], STAYS[1]) };
        self.since = 100.0;
        true
    }

    /// What a visitor does with their hands who stands there on their own.
    pub(super) fn admires(luck: f32) -> Doing {
        match luck {
            it if it < 0.40 => Doing::Film,
            it if it < 0.52 => Doing::Phone,
            it if it < 0.74 => Doing::Around,
            it if it < 0.84 => Doing::Hip,
            it if it < 0.92 => Doing::Fold,
            _ => Doing::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_looks_out_to_sea_from_the_cliffs() {
        for at in [Vec2::new(-72.0, 94.0), Vec2::new(60.0, 101.6)] {
            let way = way_of(view(plan::world(at), 0.5));
            assert!(way.x < -0.7, "{at}: {way}");
        }
        // And from the outer court at the gate to the next one.
        let way = way_of(view(plan::world(Vec2::new(4.0, 118.0)), 0.5));
        assert!(way.x < -0.9, "{way}");
    }
}
