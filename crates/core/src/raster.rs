//! Maps that people paint.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

/// A square map of numbers, zero wherever nobody has painted. Only painted
/// tiles take up memory, and copies share the tiles they have in common. That
/// makes it cheap to keep old versions for undo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Raster {
    side: usize,
    tiles: Vec<Option<Arc<Tile>>>,
}

/// A square piece of a map, [`Raster::TILE`] samples a side.
#[derive(Clone, PartialEq)]
pub struct Tile(pub Box<[f32]>);

// They never hold NaN. Saying so lets shared tiles compare by address.
impl Eq for Tile {}
impl Eq for Raster {}

impl Tile {
    /// Tells tiles apart that are in use at the same time.
    pub(crate) fn address(self: &Arc<Self>) -> usize {
        Arc::as_ptr(self).addr()
    }
}

impl fmt::Debug for Tile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Sixteen thousand numbers help nobody.
        f.write_str("Tile")
    }
}

/// A rectangle of samples: from `low`, up to but without `high`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub low: [usize; 2],
    pub high: [usize; 2],
}

impl Area {
    pub fn size(&self) -> [usize; 2] {
        [self.high[0] - self.low[0], self.high[1] - self.low[1]]
    }

    /// The smallest area that holds both.
    pub fn join(self, other: Self) -> Self {
        Self {
            low: [0, 1].map(|axis| self.low[axis].min(other.low[axis])),
            high: [0, 1].map(|axis| self.high[axis].max(other.high[axis])),
        }
    }

    /// Adds a margin on every side, as far as a map with `side` samples goes.
    pub fn grow(self, margin: usize, side: usize) -> Self {
        Self {
            low: self.low.map(|at| at.saturating_sub(margin)),
            high: self.high.map(|at| (at + margin).min(side)),
        }
    }

    /// Cuts it along the borders of the tiles.
    pub fn by_tile(self) -> impl Iterator<Item = Self> {
        const TILE: usize = Raster::TILE;
        let starts = move |axis: usize| {
            (self.low[axis] / TILE..self.high[axis].div_ceil(TILE)).map(|tile| tile * TILE)
        };
        starts(1).flat_map(move |z| {
            starts(0).map(move |x| Self {
                low: [x.max(self.low[0]), z.max(self.low[1])],
                high: [(x + TILE).min(self.high[0]), (z + TILE).min(self.high[1])],
            })
        })
    }
}

impl Raster {
    /// Samples along each side of a tile.
    pub const TILE: usize = 128;

    /// An empty map with `side` samples along each side.
    pub fn new(side: usize) -> Self {
        let across = side.div_ceil(Self::TILE);
        Self {
            side,
            tiles: vec![None; across * across],
        }
    }

    pub fn side(&self) -> usize {
        self.side
    }

    pub fn tiles_across(&self) -> usize {
        self.side.div_ceil(Self::TILE)
    }

    /// Every tile in rows from the north-west, `None` where nothing is painted.
    pub fn tiles(&self) -> &[Option<Arc<Tile>>] {
        &self.tiles
    }

    /// The number of the tile that holds a sample.
    pub fn tile_at(&self, [x, z]: [usize; 2]) -> usize {
        z / Self::TILE * self.tiles_across() + x / Self::TILE
    }

    pub fn set_tile(&mut self, index: usize, tile: Tile) {
        assert_eq!(tile.0.len(), Self::TILE * Self::TILE);
        self.tiles[index] = Some(Arc::new(tile));
    }

    pub fn get(&self, x: usize, z: usize) -> f32 {
        let tile = &self.tiles[self.tile_at([x, z])];
        tile.as_ref().map_or(0.0, |tile| {
            tile.0[z % Self::TILE * Self::TILE + x % Self::TILE]
        })
    }

    /// Changes the samples in an area. `change` gets the position and the old
    /// number. Tiles in which nothing changes stay shared.
    pub fn edit(&mut self, area: Area, mut change: impl FnMut(usize, usize, f32) -> f32) {
        for piece in area.by_tile() {
            let index = self.tile_at(piece.low);
            let slot = &mut self.tiles[index];
            let mut changed: Option<Box<[f32]>> = None;
            for z in piece.low[1]..piece.high[1] {
                for x in piece.low[0]..piece.high[0] {
                    let at = z % Self::TILE * Self::TILE + x % Self::TILE;
                    let old = match (&changed, slot.as_ref()) {
                        (Some(new), _) => new[at],
                        (None, Some(tile)) => tile.0[at],
                        (None, None) => 0.0,
                    };
                    let new = change(x, z, old);
                    if new != old {
                        changed.get_or_insert_with(|| match slot {
                            Some(tile) => tile.0.clone(),
                            None => vec![0.0; Self::TILE * Self::TILE].into(),
                        })[at] = new;
                    }
                }
            }
            if let Some(new) = changed {
                *slot = Some(Arc::new(Tile(new)));
            }
        }
    }

    /// Tiles that hold the same number everywhere take up memory only once from now on.
    pub fn share_plain_tiles(&mut self) {
        let mut plain: HashMap<u32, Arc<Tile>> = HashMap::new();
        for tile in self.tiles.iter_mut().flatten() {
            let first = tile.0[0];
            if tile.0.iter().all(|&it| it == first) {
                *tile = plain.entry(first.to_bits()).or_insert_with(|| tile.clone()).clone();
            }
        }
    }

    /// Where something is painted, in whole tiles.
    pub fn painted(&self) -> Option<Area> {
        self.area_of(|index| self.tiles[index].is_some())
    }

    /// Where two versions of a map differ, in whole tiles.
    pub fn difference(&self, other: &Self) -> Option<Area> {
        assert_eq!(self.side, other.side);
        self.area_of(|index| self.tiles[index] != other.tiles[index])
    }

    fn area_of(&self, belongs: impl Fn(usize) -> bool) -> Option<Area> {
        let across = self.tiles_across();
        (0..self.tiles.len())
            .filter(|&index| belongs(index))
            .map(|index| {
                let low = [index % across * Self::TILE, index / across * Self::TILE];
                let high = low.map(|at| (at + Self::TILE).min(self.side));
                Area { low, high }
            })
            .reduce(Area::join)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Area = Area {
        low: [100, 120],
        high: [300, 130],
    };

    #[test]
    fn edits_stay_inside_their_area() {
        let mut raster = Raster::new(1025);
        raster.edit(AREA, |x, z, old| old + (x + z) as f32);
        for (x, z, expected) in [
            (100, 120, 220.0),
            (299, 129, 428.0),
            (99, 120, 0.0),
            (300, 120, 0.0),
            (100, 130, 0.0),
            (1024, 1024, 0.0),
        ] {
            assert_eq!(raster.get(x, z), expected, "at {x}, {z}");
        }
        // Three tiles wide and two high out of 81.
        assert_eq!(raster.tiles().iter().flatten().count(), 6);
        let corner = Area {
            low: [1000, 1000],
            high: [1025, 1025],
        };
        raster.edit(corner, |_, _, _| 5.0);
        assert_eq!(raster.get(1024, 1024), 5.0);
    }

    #[test]
    fn versions_share_what_they_have_in_common() {
        let mut first = Raster::new(1025);
        assert_eq!(first.painted(), None);
        first.edit(AREA, |_, _, _| 1.0);
        let mut second = first.clone();
        assert_eq!(second.difference(&first), None);
        let spot = Area {
            low: [130, 121],
            high: [140, 122],
        };
        second.edit(spot, |_, _, old| old * 2.0);
        let shared = first.tiles().iter().zip(second.tiles());
        let shared = shared.filter(|(a, b)| match (a, b) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        });
        assert_eq!(shared.count(), 5);
        assert_eq!(first.get(135, 121), 1.0, "the old version is untouched");
        let changed = Area {
            low: [128, 0],
            high: [256, 128],
        };
        assert_eq!(second.difference(&first), Some(changed));
        let painted = Area {
            low: [0, 0],
            high: [384, 256],
        };
        assert_eq!(second.painted(), Some(painted));

        // Painting nothing changes nothing.
        let before = second.clone();
        second.edit(AREA, |_, _, old| old);
        assert_eq!(second, before);
    }

    #[test]
    fn plain_tiles_take_up_memory_only_once() {
        let mut raster = Raster::new(1025);
        // Two rows of nine tiles are ones all over. A third one is not.
        raster.edit(Area { low: [0, 0], high: [1025, 300] }, |_, _, _| 1.0);
        let before = raster.clone();
        raster.share_plain_tiles();
        assert_eq!(raster, before);
        // In the last column nobody painted beyond the edge of the map.
        let addresses: std::collections::HashSet<usize> = raster.tiles().iter().flatten().map(Tile::address).collect();
        assert_eq!(addresses.len(), 1 + 2 + 9);
        // Painting on one of them leaves the others as they are.
        raster.edit(Area { low: [5, 5], high: [6, 6] }, |_, _, _| 0.5);
        assert_eq!((raster.get(5, 5), raster.get(133, 5)), (0.5, 1.0));
    }
}
