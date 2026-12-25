//! What there may be on every part of the ground besides nature. Patches without
//! roads or rice fields, and those far below water, are drawn with shorter
//! shaders. That takes the GPU half the time and looks the same.

use std::sync::Arc;

use glam::{UVec2, Vec2};
use studio_core::{HeightField, Network, Pool};

use crate::World;

pub const ROADS: u8 = 1;
pub const FIELDS: u8 = 2;
/// Nobody sees details of the ground so far below water.
pub const DEEP: u8 = 4;
const DEPTH: f32 = 4.0;

/// Where rice grows, as a map of the world with this many squares a side.
pub type Tilled = Arc<(usize, Vec<bool>)>;

struct Known {
    roads: Arc<Network>,
    tilled: Option<Tilled>,
    pools: Vec<Pool>,
    sea: Option<f32>,
}

#[derive(Clone, Copy)]
struct Square {
    kind: u8,
    /// How high the water stands that covers all of it, or less than any ground.
    water: f32,
}

/// For squares of [`Network::NEAR_TILE`], and then for ever larger ones.
#[derive(Default)]
pub struct Kinds {
    levels: Vec<Vec<Square>>,
    size: f32,
    known: Option<Known>,
}

impl Kinds {
    /// `tilled` is `None` while nobody knows where rice grows.
    pub fn follow(&mut self, world: &World<'_>, tilled: Option<&Tilled>) {
        let same = |it: &Known| {
            let fields = match (&it.tilled, tilled) {
                (Some(one), Some(two)) => Arc::ptr_eq(one, two),
                (one, two) => one.is_none() && two.is_none(),
            };
            fields && Arc::ptr_eq(&it.roads, world.roads) && it.pools == world.pools && it.sea == world.scene.sea
        };
        if self.size == world.heights.size() && self.known.as_ref().is_some_and(same) {
            return;
        }
        self.size = world.heights.size();
        self.known = Some(Known {
            roads: world.roads.clone(),
            tilled: tilled.cloned(),
            pools: world.pools.to_vec(),
            sea: world.scene.sea,
        });
        let side = (self.size / Network::NEAR_TILE).round() as usize;
        let sea = world.scene.sea.unwrap_or(f32::MIN);
        let mut squares = vec![Square { kind: 0, water: sea }; side * side];
        road_squares(world.roads, side, &mut squares);
        field_squares(tilled, side, &mut squares);
        lake_squares(world.pools, self.size, side, &mut squares);
        self.levels = vec![squares];
        let mut across = side;
        while across > 1 {
            let finer = self.levels.last().expect("there is one already");
            let half = across / 2;
            let coarser = (0..half * half).map(|index| {
                let (x, z) = (index % half * 2, index / half * 2);
                let four = [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)].map(|(x, z)| finer[z * across + x]);
                Square {
                    kind: four.iter().fold(0, |all, it| all | it.kind),
                    water: four.iter().map(|it| it.water).fold(f32::MAX, f32::min),
                }
            });
            self.levels.push(coarser.collect());
            across = half;
        }
    }

    /// What there may be on a square, by its corner in the north-west. At level 0
    /// it is as wide as [`Network::NEAR_TILE`], and twice as wide at each level above.
    pub fn at(&self, field: &HeightField, level: usize, corner: Vec2) -> u8 {
        const EVERYTHING: u8 = ROADS | FIELDS;
        let Some(squares) = self.levels.get(level) else {
            return EVERYTHING;
        };
        let across = self.levels[0].len().isqrt() >> level;
        let wide = self.size / across as f32;
        let UVec2 { x, y: z } = ((corner + 0.5 * self.size) / wide).round().as_uvec2();
        let (x, z) = (x as usize, z as usize);
        if x.max(z) >= across {
            return EVERYTHING;
        }
        let square = squares[z * across + x];
        // The tiles of the ground are twice as wide as these squares at level 0.
        let (_, high) = if level == 0 { field.bounds(0, x / 2, z / 2) } else { field.bounds(level - 1, x, z) };
        if square.kind & ROADS == 0 && high + DEPTH < square.water {
            return DEEP;
        }
        square.kind
    }
}

fn road_squares(roads: &Network, side: usize, squares: &mut [Square]) {
    if roads.pieces.is_empty() {
        return;
    }
    // The shader draws what belongs to a road up to 3.5 m from its edge, and a little
    // further where the round corner between two roads moves that edge.
    let beside = roads.squares_beside_roads(4.3);
    if beside.len() != side * side {
        squares.iter_mut().for_each(|it| it.kind |= ROADS);
        return;
    }
    for (square, _) in squares.iter_mut().zip(beside).filter(|it| it.1) {
        square.kind |= ROADS;
    }
}

fn field_squares(tilled: Option<&Tilled>, side: usize, squares: &mut [Square]) {
    let Some((across, tilled)) = tilled.map(|it| (it.0, &it.1)) else {
        squares.iter_mut().for_each(|it| it.kind |= FIELDS);
        return;
    };
    for (index, _) in tilled.iter().enumerate().filter(|(_, it)| **it) {
        let under = |at: usize| (at * side / across)..((at + 1) * side).div_ceil(across);
        for z in under(index / across) {
            for x in under(index % across) {
                squares[z * side + x].kind |= FIELDS;
            }
        }
    }
}

fn lake_squares(pools: &[Pool], size: f32, side: usize, squares: &mut [Square]) {
    let wide = size / side as f32;
    for pool in pools {
        let mut covered = std::collections::HashMap::<usize, f32>::new();
        for [low, high] in &pool.strips {
            let (low, high) = ((*low + 0.5 * size) / wide, (*high + 0.5 * size) / wide);
            let range = |low: f32, high: f32| (low.max(0.0) as usize)..(high.ceil().max(0.0) as usize).min(side);
            for z in range(low.y, high.y) {
                let deep = high.y.min(z as f32 + 1.0) - low.y.max(z as f32);
                for x in range(low.x, high.x) {
                    let long = high.x.min(x as f32 + 1.0) - low.x.max(x as f32);
                    *covered.entry(z * side + x).or_default() += deep * long;
                }
            }
        }
        for (index, share) in covered {
            squares[index].water = if share > 0.999 { pool.surface } else { f32::MIN };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec2;

    #[test]
    fn a_lake_only_counts_where_it_covers_a_whole_square() {
        let pool = Pool {
            surface: 30.0,
            brim: 31.0,
            depth: 20.0,
            extent: 0.0,
            strips: vec![[vec2(-32.0, -32.0), vec2(-10.0, -28.0)], [vec2(-32.0, -28.0), vec2(-10.0, -24.0)]],
        };
        let mut squares = vec![Square { kind: 0, water: 0.0 }; 64];
        lake_squares(&[pool], 64.0, 8, &mut squares);
        assert_eq!([0, 1, 2, 3].map(|x| squares[x].water), [30.0, 30.0, f32::MIN, 0.0]);
        assert_eq!(squares[8].water, 0.0);
    }

    #[test]
    fn rice_has_a_say_about_all_squares_that_it_reaches() {
        let mut tilled = vec![false; 16];
        tilled[5] = true;
        let mut squares = vec![Square { kind: 0, water: 0.0 }; 64];
        field_squares(Some(&Arc::new((4, tilled))), 8, &mut squares);
        let grown: Vec<usize> = (0..64).filter(|&it| squares[it].kind == FIELDS).collect();
        assert_eq!(grown, [18, 19, 26, 27]);
        field_squares(None, 8, &mut squares);
        assert!(squares.iter().all(|it| it.kind == FIELDS));
    }
}
