//! The window in the harbour of Macanraja where tickets are sold. Its shutter rolls up at six in
//! the morning, so it is drawn anew in every frame instead of with the hall around it.

use glam::Vec2;
use studio_core::BuildingKind;
use studio_town::{Mesh, harbour};

use crate::land::Land;

/// From this far away one sees no more whether it is open.
const SEEN: f32 = 130.0;

/// Adds the shutter to what is drawn around a place: `open` goes from 0 for shut to 1.
pub(crate) fn shutter(mesh: &mut Mesh, land: &Land, around: Vec2, open: f32) {
    let harbour = land.settled.lots.iter().find(|it| it.kind == BuildingKind::Harbour);
    if let Some(lot) = harbour.filter(|it| it.distance(around) < SEEN) {
        harbour::shutter(mesh, lot, open);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::vec2;
    use studio_core::harbour::SIZE;
    use studio_core::{Building, HeightField, Network, Scene};
    use studio_town::Settled;

    use super::*;

    #[test]
    fn the_shutter_rolls_up_and_is_only_there_close_by() {
        let mut scene = Scene::new(1024.0);
        scene.buildings.push(Building::new(BuildingKind::Harbour, vec2(0.0, -0.5 * SIZE.y), 180.0, 1));
        let heights = Arc::new(HeightField::level(1024.0, 65));
        let roads = Arc::new(Network::default());
        let settled = Arc::new(Settled::new(&scene, &roads, &heights, &[]));
        let land = Land { heights, roads, settled, sea: None, pools: Vec::new(), swell: Default::default() };
        // Where its lower edge is.
        let edge = |open: f32| {
            let mut mesh = Mesh::default();
            shutter(&mut mesh, &land, Vec2::ZERO, open);
            assert!(!mesh.is_empty());
            mesh.corners.iter().map(|it| it.position[1]).fold(f32::MAX, f32::min)
        };
        assert!(edge(0.0) < edge(0.5) - 0.4 && edge(0.5) < edge(1.0) - 0.4);
        let mut far = Mesh::default();
        shutter(&mut far, &land, vec2(400.0, 0.0), 0.0);
        assert!(far.is_empty());
    }
}
