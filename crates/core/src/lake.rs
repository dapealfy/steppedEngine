//! Still water in hollows of the ground.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};

use crate::{HeightField, Id};

/// A lake. It fills a hollow up to its level, or up to where it would run over.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lake {
    pub id: Id,
    pub name: String,
    /// A place in it, where it is deep.
    pub place: Vec2,
    /// Height of the surface, as far as the hollow holds that much.
    pub level: f32,
}

/// The water of a lake, on a certain ground.
#[derive(Clone, Debug, PartialEq)]
pub struct Pool {
    /// Height of the surface.
    pub surface: f32,
    /// The highest that water can stand here before it runs over.
    pub brim: f32,
    /// Where it is deepest.
    pub depth: f32,
    /// In square metres.
    pub extent: f32,
    /// Rectangles that cover the water, from their north-western to their
    /// south-eastern corner. They reach a little under the shore.
    pub strips: Vec<[Vec2; 2]>,
}

impl Pool {
    /// Whether there is water above a place, or just below its shore.
    pub fn covers(&self, place: Vec2) -> bool {
        let inside = |[low, high]: &[Vec2; 2]| place.cmpge(*low).all() && place.cmple(*high).all();
        self.strips.iter().any(inside)
    }
}

impl Lake {
    /// Higher than any brim, to find out how much a hollow holds.
    pub const BRIM: f32 = f32::INFINITY;

    /// Pours water in. `None` if the place stays dry.
    pub fn fill(&self, ground: &HeightField, sea: Option<f32>) -> Option<Pool> {
        let side = ground.resolution();
        let heights = ground.heights();
        let start = lowest_near(ground, self.place)?;

        // The lowest ground that water can reach always goes under next. The water
        // stands as high as the highest ground it had to cross so far.
        let outlet = |index: usize, highest: f32| {
            let (x, z) = (index % side, index / side);
            let edge = x == 0 || z == 0 || x == side - 1 || z == side - 1;
            // A bed may lie below the sea, but beyond a rim above it is the sea itself.
            edge || sea.is_some_and(|sea| heights[index] <= sea && highest > sea)
        };
        let mut queue = BinaryHeap::from([Reverse((order(heights[start]), start as u32))]);
        let mut known = vec![0_u64; (side * side).div_ceil(64)];
        known[start / 64] |= 1 << (start % 64);
        let mut wet: Vec<u32> = Vec::new();
        let mut highest = f32::MIN;
        // How much was wet before the water last had to rise, and before it
        // rose to its level.
        let (mut below, mut at_level) = (0, None);
        while let Some(Reverse((_, index))) = queue.pop() {
            let at = index as usize;
            if heights[at] > highest {
                highest = heights[at];
                below = wet.len();
                if highest >= self.level {
                    at_level.get_or_insert(below);
                }
            }
            if outlet(at, highest) {
                // Whatever came after the brim only ran down the other side.
                break;
            }
            wet.push(index);
            // Never outside the map, because that would have been an outlet.
            for next in [at - 1, at + 1, at - side, at + side] {
                let (word, bit) = (next / 64, 1 << (next % 64));
                if known[word] & bit == 0 {
                    known[word] |= bit;
                    queue.push(Reverse((order(heights[next]), next as u32)));
                }
            }
        }
        wet.truncate(at_level.unwrap_or(below));
        let brim = highest;
        let surface = self.level.min(brim);
        let depth = surface - heights[start];
        if wet.is_empty() || depth <= 0.0 || sea.is_some_and(|sea| surface <= sea) {
            return None;
        }
        wet.sort_unstable();
        Some(Pool {
            surface,
            brim,
            depth,
            extent: wet.len() as f32 * ground.spacing() * ground.spacing(),
            strips: strips(&wet, ground),
        })
    }
}

/// The lowest sample within a few metres, so that a bump in the ground does not
/// keep a lake dry.
fn lowest_near(ground: &HeightField, place: Vec2) -> Option<usize> {
    const NEAR: f32 = 12.0;
    if !ground.contains(place.x, place.y) {
        return None;
    }
    let side = ground.resolution();
    let reach = (NEAR / ground.spacing()).ceil() as usize;
    let sample = |at: f32| ((at / ground.size() + 0.5) * (side - 1) as f32).round() as usize;
    let range = |at: usize| at.saturating_sub(reach)..(at + reach + 1).min(side);
    range(sample(place.y))
        .flat_map(|z| range(sample(place.x)).map(move |x| z * side + x))
        .min_by(|&a, &b| ground.heights()[a].total_cmp(&ground.heights()[b]))
}

/// Turns a height into a number that sorts the same way.
fn order(height: f32) -> u32 {
    let bits = height.to_bits();
    if bits >> 31 == 1 {
        !bits
    } else {
        bits | 1 << 31
    }
}

/// Covers wet samples, which are sorted, with rectangles one sample high. Each
/// sample counts for the squares around it, because the shore lies in between.
fn strips(wet: &[u32], ground: &HeightField) -> Vec<[Vec2; 2]> {
    let side = ground.resolution() as u32;
    // For each row of squares, the runs of samples above and below it.
    let mut rows: std::collections::BTreeMap<u32, Vec<(u32, u32)>> = Default::default();
    for run in wet.chunk_by(|a, b| a + 1 == *b) {
        let (row, from, to) = (run[0] / side, run[0] % side, run[run.len() - 1] % side);
        for row in [row - 1, row] {
            rows.entry(row).or_default().push((from - 1, to + 1));
        }
    }
    let place = |x: u32, z: u32| vec2(x as f32, z as f32) * ground.spacing() - 0.5 * ground.size();
    let mut strips = Vec::new();
    for (row, mut runs) in rows {
        runs.sort_unstable();
        let mut joined: Vec<(u32, u32)> = Vec::new();
        for (from, to) in runs {
            match joined.last_mut() {
                Some(last) if from <= last.1 => last.1 = last.1.max(to),
                _ => joined.push((from, to)),
            }
        }
        strips.extend(
            joined
                .into_iter()
                .map(|(from, to)| [place(from, row), place(to, row + 1)]),
        );
    }
    strips
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: usize = 129;

    /// Ground 1 km wide with samples 8 m apart, whose height follows from the place.
    fn ground(height: impl Fn(Vec2) -> f32) -> HeightField {
        let heights = (0..SIDE * SIDE)
            .map(|i| height(vec2((i % SIDE) as f32, (i / SIDE) as f32) * 8.0 - 512.0))
            .collect();
        HeightField::new(1024.0, SIDE, heights)
    }

    fn lake(x: f32, z: f32, level: f32) -> Lake {
        Lake {
            id: Id(1),
            name: "Lake".into(),
            place: vec2(x, z),
            level,
        }
    }

    /// A bowl 200 m wide and 50 m deep in a plain at 100 m, with a notch in its
    /// rim to the east, 20 m below the plain. From there the ground falls away.
    fn notched(p: Vec2) -> f32 {
        let bowl = 100.0 - 50.0 * (1.0 - p.length() / 200.0).max(0.0);
        if p.x > 100.0 && p.y.abs() < 20.0 {
            bowl.min(80.0 - (p.x - 200.0).max(0.0) * 0.2)
        } else {
            bowl
        }
    }

    fn covers(pool: &Pool, x: f32, z: f32) -> bool {
        let at = vec2(x, z);
        let mut strips = pool.strips.iter();
        strips.any(|[low, high]| at.cmpge(*low).all() && at.cmple(*high).all())
    }

    #[test]
    fn water_stands_at_its_level() {
        let pool = lake(10.0, -20.0, 75.0)
            .fill(&ground(notched), None)
            .unwrap();
        assert_eq!(pool.surface, 75.0);
        assert!((pool.brim - 80.0).abs() < 0.1, "{}", pool.brim);
        assert_eq!(pool.depth, 25.0);
        // The bowl is 100 m wide at that height.
        let expected = std::f32::consts::PI * 100.0 * 100.0;
        assert!(
            (pool.extent / expected - 1.0).abs() < 0.05,
            "{}",
            pool.extent
        );
        assert!(covers(&pool, 0.0, 0.0) && covers(&pool, 98.0, 0.0) && covers(&pool, 0.0, -98.0));
        assert!(!covers(&pool, 120.0, 0.0) && !covers(&pool, 80.0, 80.0));
    }

    #[test]
    fn water_never_stands_higher_than_the_lowest_place_in_the_rim() {
        for level in [90.0, Lake::BRIM] {
            let pool = lake(0.0, 0.0, level).fill(&ground(notched), None).unwrap();
            assert_eq!(pool.surface, pool.brim);
            assert!((pool.surface - 80.0).abs() < 0.1, "{}", pool.surface);
            assert!(!covers(&pool, 300.0, 0.0), "it ran down the other side");
        }
        // The sea takes the water as well as the edge of the world does. That the
        // bed of the lake is lower than the sea doesn't matter.
        let pool = lake(0.0, 0.0, 90.0).fill(&ground(notched), Some(60.0));
        let pool = pool.unwrap();
        assert!((pool.surface - 80.0).abs() < 0.1 && !covers(&pool, 300.0, 0.0));
        assert_eq!(
            lake(0.0, 0.0, 70.0).fill(&ground(notched), Some(75.0)),
            None
        );
    }

    #[test]
    fn slopes_and_summits_stay_dry() {
        let slope = ground(|p| 100.0 + p.x * 0.1);
        assert_eq!(lake(0.0, 0.0, Lake::BRIM).fill(&slope, None), None);
        let hill = ground(|p| 100.0 - 0.1 * p.length());
        assert_eq!(lake(0.0, 0.0, 500.0).fill(&hill, None), None);
        // Below the ground, and outside the world.
        assert_eq!(lake(0.0, 0.0, 40.0).fill(&ground(notched), None), None);
        assert_eq!(lake(900.0, 0.0, 75.0).fill(&ground(notched), None), None);
    }

    #[test]
    fn heights_sort_by_their_order() {
        let heights = [-900.0, -1.5, -0.0, 0.0, 1e-9, 2.5, 3000.0];
        assert!(heights.map(order).is_sorted());
    }
}
