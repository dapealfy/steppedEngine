//! Places so large that they are built in pieces. Each piece stands in a square of its own, so that what is far away from the
//! eye is drawn coarsely though the rest of the place is close.

use glam::{Vec2, Vec3, vec3};
use studio_core::BuildingKind;

use crate::layout::Lot;
use crate::mesh::{Detail, Kit, Mesh};
use crate::{cliff_temple, harbour};

pub(crate) struct Site {
    /// What it is built from. All of them stand on the origin of its lot, and are not much wider than a square.
    pub pieces: &'static [fn(&mut Kit<'_>)],
    /// How far a place in the world is from what is paved there. It is below zero on the paving.
    pub distance: fn(&Lot, Vec2) -> f32,
}

impl Site {
    /// What a building of some kind consists of, if it is that large.
    pub fn of(kind: BuildingKind) -> Option<Self> {
        match kind {
            BuildingKind::Harbour => Some(Self { pieces: &harbour::PIECES, distance: harbour::distance }),
            BuildingKind::CliffTemple => Some(Self { pieces: &cliff_temple::PIECES, distance: cliff_temple::distance }),
            _ => None,
        }
    }

    pub fn draw(&self, mesh: &mut Mesh, detail: Detail, lot: &Lot, piece: usize) {
        self.pieces[piece](&mut Kit::new(mesh, detail, vec3(lot.front.x, lot.level, lot.front.y), lot.into));
    }

    /// All of it.
    pub fn build(&self, kit: &mut Kit<'_>) {
        for piece in self.pieces {
            piece(kit);
        }
    }

    /// The corners of a box around a piece, and around what is solid of it.
    pub fn bounds(&self, lot: &Lot, piece: usize) -> (Vec3, Vec3) {
        let mut mesh = Mesh::default();
        self.draw(&mut mesh, Detail::Far, lot, piece);
        let solid = mesh.firm.iter().flat_map(|it| it.places);
        let (low, high) = solid.fold(mesh.bounds(), |(low, high), at| (low.min(at), high.max(at)));
        if low.cmpgt(high).any() {
            // Nothing but plants, which are drawn with those of the streets.
            let at = vec3(lot.front.x, lot.level, lot.front.y);
            return (at, at);
        }
        (low - 0.5, high + 0.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::some_lot;

    #[test]
    fn no_piece_is_much_wider_than_a_square() {
        for kind in BuildingKind::ALL {
            let Some(site) = Site::of(kind) else { continue };
            let size = kind.size();
            let lot = Lot { width: size.x, depth: size.y, ..some_lot(kind, 1) };
            for piece in 0..site.pieces.len() {
                let (low, high) = site.bounds(&lot, piece);
                let size = high - low;
                assert!(size.x.max(size.z) < 75.0, "piece {piece} of {kind:?} is {size} m large");
            }
        }
    }
}
