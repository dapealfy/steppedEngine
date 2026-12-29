use std::sync::Arc;

use glam::Vec3;

use crate::Area;

/// Which ground a copy of the heights shows. It stays the same when that ground is levelled for buildings.
#[derive(Clone, Debug, Default)]
pub struct Origin(Arc<()>);

impl PartialEq for Origin {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// A copy of the terrain's heights that the processor can read.
#[derive(Clone)]
pub struct HeightField {
    size: f32,
    resolution: usize,
    /// Rows run from north to south, and each row from west to east. Whoever
    /// works with them in the background shares them.
    heights: Arc<Vec<f32>>,
    /// The lowest and highest point of every tile: the finest tiles first, then
    /// tiles twice as wide, up to a single one.
    bounds: Vec<Vec<(f32, f32)>>,
    origin: Origin,
    /// The samples that were levelled for buildings, the lowest index first, and how high they were before.
    before: Arc<Vec<(u32, f32)>>,
}

impl std::fmt::Debug for HeightField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{0} x {0} heights of {1} m, {2} of them levelled", self.resolution, self.size, self.before.len())
    }
}

impl HeightField {
    /// Width of the finest tiles, in metres.
    pub const TILE: f32 = 16.0;

    pub fn new(size: f32, resolution: usize, heights: Vec<f32>) -> Self {
        let tiles = (size / Self::TILE) as usize;
        assert!(tiles.is_power_of_two() && tiles as f32 * Self::TILE == size);
        assert_eq!(heights.len(), resolution * resolution);
        assert_eq!((resolution - 1) % tiles, 0);
        let step = (resolution - 1) / tiles;
        let finest = (0..tiles * tiles).map(|tile| {
            let (x, z) = (tile % tiles * step, tile / tiles * step);
            // Neighbouring tiles share the samples along their edge.
            let rows = (z..=z + step).map(|row| &heights[row * resolution + x..][..=step]);
            rows.flatten()
                .fold((f32::MAX, f32::MIN), |(low, high), &height| {
                    (low.min(height), high.max(height))
                })
        });
        let bounds = vec![finest.collect::<Vec<_>>()];
        let mut field = Self {
            size,
            resolution,
            heights: Arc::new(heights),
            bounds,
            origin: Origin::default(),
            before: Arc::default(),
        };
        field.join_bounds();
        field
    }

    /// Ground at height zero.
    pub fn level(size: f32, resolution: usize) -> Self {
        Self::new(size, resolution, vec![0.0; resolution * resolution])
    }

    /// Works out the bounds of all coarser tiles from the finest ones.
    fn join_bounds(&mut self) {
        self.bounds.truncate(1);
        let mut side = self.bounds[0].len().isqrt() / 2;
        while side > 0 {
            let finer = &self.bounds[self.bounds.len() - 1];
            let coarser = (0..side * side).map(|tile| {
                let (x, z) = (tile % side * 2, tile / side * 2);
                let quarters = [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)];
                quarters
                    .map(|(x, z)| finer[z * side * 2 + x])
                    .into_iter()
                    .fold((f32::MAX, f32::MIN), |a, b| (a.0.min(b.0), a.1.max(b.1)))
            });
            let coarser = coarser.collect();
            self.bounds.push(coarser);
            side /= 2;
        }
    }

    /// Samples along each side.
    pub fn resolution(&self) -> usize {
        self.resolution
    }

    /// Takes new heights for an area from rows of `row` bytes each.
    pub(super) fn replace(&mut self, area: Area, bytes: &[u8], row: usize) {
        let width = area.size()[0];
        let resolution = self.resolution;
        let inside = |at: u32| {
            let at = [at as usize % resolution, at as usize / resolution];
            [0, 1].into_iter().all(|axis| (area.low[axis]..area.high[axis]).contains(&at[axis]))
        };
        let levelled: Vec<(u32, f32)> = self.before.iter().map(|it| (it.0, self.heights[it.0 as usize])).filter(|it| inside(it.0)).collect();
        for (line, z) in bytes.chunks(row).zip(area.low[1]..area.high[1]) {
            let heights = line[..width * size_of::<f32>()].as_chunks::<4>().0;
            let old = &mut Arc::make_mut(&mut self.heights)[z * self.resolution + area.low[0]..][..width];
            for (old, new) in old.iter_mut().zip(heights) {
                *old = f32::from_le_bytes(*new);
            }
        }
        // Where the ground was made anew, nothing is levelled any more.
        let anew: Vec<u32> = levelled.into_iter().filter(|it| self.heights[it.0 as usize] != it.1).map(|it| it.0).collect();
        if !anew.is_empty() {
            Arc::make_mut(&mut self.before).retain(|at| anew.binary_search(&at.0).is_err());
        }
        self.origin = Origin::default();
        self.update_bounds(area);
    }

    /// Which ground this is, however it was levelled since.
    pub fn origin(&self) -> &Origin {
        &self.origin
    }

    /// Whether it is the very same copy.
    pub fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.heights, &other.heights)
    }

    /// The same ground levelled for buildings: with other heights at some samples, of which the one with the
    /// lowest index comes first. What was levelled before is as it had been.
    pub fn levelled(&self, heights: &[(u32, f32)]) -> Self {
        let mut field = self.natural();
        if !heights.is_empty() {
            field.before = Arc::new(heights.iter().map(|&(at, _)| (at, field.heights[at as usize])).collect());
            field.set(heights);
        }
        field
    }

    /// The ground as it was before anything was levelled.
    pub fn natural(&self) -> Self {
        let mut field = self.clone();
        let before = std::mem::take(&mut field.before);
        if !before.is_empty() {
            field.set(&before);
        }
        field
    }

    /// The samples that were levelled, by their index.
    pub(super) fn changed(&self) -> impl Iterator<Item = u32> + '_ {
        self.before.iter().map(|it| it.0)
    }

    fn set(&mut self, samples: &[(u32, f32)]) {
        let heights = Arc::make_mut(&mut self.heights);
        for &(at, height) in samples {
            heights[at as usize] = height;
        }
        let tiles = self.bounds[0].len().isqrt();
        let step = (self.resolution - 1) / tiles;
        let mut touched = vec![false; tiles * tiles];
        for &(at, _) in samples {
            let (x, z) = (at as usize % self.resolution, at as usize / self.resolution);
            // Samples on an edge belong to the tiles on both sides.
            for tile_z in z.saturating_sub(1) / step..=(z / step).min(tiles - 1) {
                for tile_x in x.saturating_sub(1) / step..=(x / step).min(tiles - 1) {
                    touched[tile_z * tiles + tile_x] = true;
                }
            }
        }
        for (tile, _) in touched.into_iter().enumerate().filter(|it| it.1) {
            self.bounds[0][tile] = self.measured(tile % tiles, tile / tiles, step);
        }
        self.join_bounds();
    }

    /// The bounds of one of the finest tiles.
    fn measured(&self, tile_x: usize, tile_z: usize, step: usize) -> (f32, f32) {
        let mut bounds = (f32::MAX, f32::MIN);
        for z in tile_z * step..=(tile_z + 1) * step {
            for &height in &self.heights[z * self.resolution + tile_x * step..][..=step] {
                bounds = (bounds.0.min(height), bounds.1.max(height));
            }
        }
        bounds
    }

    /// Adjusts the bounds after heights in an area have changed.
    fn update_bounds(&mut self, area: Area) {
        let tiles = self.bounds[0].len().isqrt();
        let step = (self.resolution - 1) / tiles;
        // Samples on an edge belong to the tiles on both sides.
        let range = |axis: usize| {
            area.low[axis].saturating_sub(1) / step..(area.high[axis] / step + 1).min(tiles)
        };
        for tile_z in range(1) {
            for tile_x in range(0) {
                self.bounds[0][tile_z * tiles + tile_x] = self.measured(tile_x, tile_z, step);
            }
        }
        self.join_bounds();
    }

    pub fn size(&self) -> f32 {
        self.size
    }

    /// Metres between samples.
    pub fn spacing(&self) -> f32 {
        self.size / (self.resolution - 1) as f32
    }

    pub fn heights(&self) -> &[f32] {
        &self.heights
    }

    /// The level at which one tile covers the world.
    pub fn coarsest(&self) -> usize {
        self.bounds.len() - 1
    }

    /// The lowest and highest point of a tile. Tiles are [`HeightField::TILE`]
    /// metres wide at level 0, and twice as wide at each level above.
    pub fn bounds(&self, level: usize, x: usize, z: usize) -> (f32, f32) {
        let side = 1 << (self.coarsest() - level);
        self.bounds[level][z * side + x]
    }

    /// How low and how high the ground is between two corners. It may look a
    /// little further around.
    pub fn range_between(&self, low: glam::Vec2, high: glam::Vec2) -> (f32, f32) {
        let wide = (high - low).max_element();
        let mut level = 0;
        while level < self.coarsest() && Self::TILE * (1 << level) as f32 <= wide {
            level += 1;
        }
        let last = (1 << (self.coarsest() - level)) - 1;
        let tile = |metres: f32| {
            let at = (metres + 0.5 * self.size) / (Self::TILE * (1 << level) as f32);
            (at.max(0.0) as usize).min(last)
        };
        let mut range = (f32::MAX, f32::MIN);
        for z in tile(low.y)..=tile(high.y) {
            for x in tile(low.x)..=tile(high.x) {
                let (low, high) = self.bounds(level, x, z);
                range = (range.0.min(low), range.1.max(high));
            }
        }
        range
    }

    /// The lowest and highest point of all.
    pub fn range(&self) -> (f32, f32) {
        self.bounds[self.bounds.len() - 1][0]
    }

    /// Rise per metre to the east and to the south.
    pub fn rise(&self, x: f32, z: f32) -> glam::Vec2 {
        let step = self.spacing();
        glam::vec2(
            self.height(x + step, z) - self.height(x - step, z),
            self.height(x, z + step) - self.height(x, z - step),
        ) / (2.0 * step)
    }

    /// The bounds of all the finest tiles, in rows from the north-west.
    pub fn finest_bounds(&self) -> &[(f32, f32)] {
        &self.bounds[0]
    }

    pub fn contains(&self, x: f32, z: f32) -> bool {
        x.abs().max(z.abs()) <= self.size * 0.5
    }

    /// Height at any place, along the same smooth curve that the renderer
    /// draws up close. It stays between the four samples around the place, so
    /// that it does not ring beside a step, as at the mouth of a tunnel. Outside
    /// the world it continues the edge.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let last = (self.resolution - 1) as f32;
        let locate = |metres: f32| {
            let at = ((metres / self.size + 0.5) * last).clamp(0.0, last);
            (at.floor() as isize, weights(at.fract()))
        };
        let ((ix, across), (iz, down)) = (locate(x), locate(z));
        let sample = |x: isize, z: isize| {
            let last = self.resolution as isize - 1;
            self.heights[z.clamp(0, last) as usize * self.resolution + x.clamp(0, last) as usize]
        };
        let curve: f32 = (0..4)
            .map(|j| {
                let row: f32 = (0..4)
                    .map(|i| across[i as usize] * sample(ix + i - 1, iz + j - 1))
                    .sum();
                down[j as usize] * row
            })
            .sum();
        let around = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| sample(ix + i, iz + j));
        let low = around.into_iter().fold(f32::MAX, f32::min);
        let high = around.into_iter().fold(f32::MIN, f32::max);
        curve.clamp(low, high)
    }

    /// Where a ray first meets the ground, if it does within `reach` metres.
    pub fn raycast(&self, from: Vec3, direction: Vec3, reach: f32) -> Option<Vec3> {
        let direction = direction.normalize_or_zero();
        let spacing = self.spacing();
        let (start, end) = self.crossing(from, direction, reach)?;
        let above = |distance: f32| {
            let at = from + direction * distance;
            at.y - self.height(at.x, at.z)
        };
        let (mut before, mut distance) = (start, start);
        loop {
            let gap = above(distance);
            if gap <= 0.0 {
                // It went under somewhere since the last step: close in on where.
                let (mut over, mut under) = (before, distance);
                for _ in 0..24 {
                    let middle = 0.5 * (over + under);
                    if above(middle) > 0.0 {
                        over = middle;
                    } else {
                        under = middle;
                    }
                }
                return Some(from + direction * under);
            }
            if distance >= end {
                return None;
            }
            before = distance;
            // High above the ground it is safe to take longer steps.
            distance = (distance + (gap * 0.3).max(spacing * 0.5)).min(end);
        }
    }

    /// The stretch of a ray that is over the world and low enough to meet the ground.
    fn crossing(&self, from: Vec3, direction: Vec3, reach: f32) -> Option<(f32, f32)> {
        let half = self.size * 0.5;
        let (low, high) = self.range();
        let slabs = [
            (from.x, direction.x, -half, half),
            (from.y, direction.y, low - 1.0, high + 1.0),
            (from.z, direction.z, -half, half),
        ];
        let mut span = (0.0_f32, reach);
        for (from, direction, low, high) in slabs {
            if direction.abs() < 1e-9 {
                if !(low..=high).contains(&from) {
                    return None;
                }
            } else {
                let (a, b) = ((low - from) / direction, (high - from) / direction);
                span = (span.0.max(a.min(b)), span.1.min(a.max(b)));
            }
        }
        (span.0 < span.1).then_some(span)
    }
}

/// How much the four samples around a place count (a Catmull-Rom spline).
fn weights(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [
        0.5 * (-t3 + 2.0 * t2 - t),
        0.5 * (3.0 * t3 - 5.0 * t2 + 2.0),
        0.5 * (-3.0 * t3 + 4.0 * t2 + t),
        0.5 * (t3 - t2),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec3;

    /// A plane that rises to the east and, more steeply, to the south.
    fn incline() -> HeightField {
        let resolution = 257;
        let heights = (0..resolution * resolution)
            .map(|i| (i % resolution) as f32 * 1.0 + (i / resolution) as f32 * 2.0)
            .collect();
        HeightField::new(2048.0, resolution, heights)
    }

    #[test]
    fn heights_are_read_where_they_belong() {
        let field = incline();
        // Samples are 8 m apart, so the ground rises 1/8 to the east and 2/8 to the south.
        for (x, z) in [(0.0, 0.0), (500.0, -300.0), (-701.3, 222.2)] {
            let expected = (x + 1024.0) / 8.0 + (z + 1024.0) / 4.0;
            assert!((field.height(x, z) - expected).abs() < 1e-2, "at {x}, {z}");
        }
    }

    #[test]
    fn bounds_cover_their_tiles() {
        let field = incline();
        assert_eq!(field.range(), (0.0, 768.0));
        assert_eq!(field.bounds(0, 0, 0), (0.0, 6.0));
        // The north-east quarter.
        assert_eq!(field.bounds(6, 1, 0), (128.0, 512.0));
    }

    #[test]
    fn levelled_ground_finds_back_to_what_it_was() {
        let field = incline();
        let row = field.resolution as u32;
        let levelled = field.levelled(&[(0, -5.0), (3 * row + 7, 900.0)]);
        assert_eq!(levelled.range(), (-5.0, 900.0));
        assert_eq!((levelled.heights()[0], levelled.heights()[1]), (-5.0, 1.0));
        assert!(levelled.origin() == field.origin() && !levelled.is(&field));
        // Levelled once more, only the new places are different.
        let again = levelled.levelled(&[(5, 40.0)]);
        assert_eq!((again.heights()[0], again.heights()[5]), (0.0, 40.0));
        assert_eq!(again.natural().heights(), field.heights());
        assert_eq!(again.natural().range(), field.range());
    }

    #[test]
    fn rays_meet_level_ground_between_distant_samples() {
        let level = HeightField::new(2048.0, 129, vec![0.0; 129 * 129]);
        for target in [-20.0, -300.0, 0.0] {
            let from = vec3(900.0, 1500.0, 2300.0);
            let hit = level.raycast(from, vec3(0.0, target, 0.0) - from, 9000.0);
            assert!(hit.unwrap().y.abs() < 0.01);
        }
    }

    #[test]
    fn rays_stop_at_the_ground() {
        let field = incline();
        let from = vec3(300.0, 2000.0, 100.0);
        let down = field.raycast(from, Vec3::NEG_Y, 5000.0).unwrap();
        assert!((down.y - field.height(300.0, 100.0)).abs() < 0.01);

        let slanted = field.raycast(from, vec3(-1.0, -1.5, 0.4), 5000.0).unwrap();
        assert!((slanted.y - field.height(slanted.x, slanted.z)).abs() < 0.01);

        assert!(field.raycast(from, Vec3::Y, 5000.0).is_none());
        assert!(field.raycast(from, Vec3::NEG_Y, 100.0).is_none(), "too far");
        // Starts outside the world and passes over it.
        let outside = vec3(-3000.0, 900.0, 0.0);
        assert!(field.raycast(outside, Vec3::X, 9000.0).is_none());
        let hit = field
            .raycast(outside, vec3(1.0, -0.25, 0.0), 9000.0)
            .unwrap();
        assert!(field.contains(hit.x, hit.z));
    }
}
