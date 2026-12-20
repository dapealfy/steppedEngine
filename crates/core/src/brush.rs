//! Brushes that shape the ground and paint masks.

use glam::{Vec2, vec2};

use crate::{Area, Gpu, HeightField, Layer, LayerKind, Raster, Terrain, Tile};
use crate::{Crater, Mountain, Noise, NoiseStyle, Plateau, Ridge};

/// A round brush, pressed down along a path.
#[derive(Clone, Copy, Debug)]
pub struct Touch<'a> {
    /// Where its middle goes. A single place makes a dab.
    pub path: &'a [Vec2],
    /// From the middle to the rim, in metres.
    pub radius: f32,
    /// Share of the radius over which it fades out.
    pub softness: f32,
}

impl Touch<'_> {
    /// Changes a map of a world `size` metres wide, wherever the brush reaches.
    /// `change` gets the sample, how hard the brush presses there, from 0 to 1,
    /// and the old number.
    pub fn press(
        &self,
        map: &mut Raster,
        size: f32,
        mut change: impl FnMut([usize; 2], f32, f32) -> f32,
    ) {
        let Some(area) = self.area(map.side(), size) else {
            return;
        };
        let place = places(map.side(), size);
        let line = |index: usize| {
            [
                self.path[index],
                self.path[(index + 1).min(self.path.len() - 1)],
            ]
        };
        for piece in area.by_tile() {
            // Long paths have many lines, but few of them come near one tile.
            let (low, high) = (
                place(piece.low) - self.radius,
                place(piece.high) + self.radius,
            );
            let near: Vec<[Vec2; 2]> = (0..(self.path.len() - 1).max(1))
                .map(line)
                .filter(|[a, b]| a.max(*b).cmpge(low).all() && a.min(*b).cmple(high).all())
                .collect();
            if near.is_empty() {
                continue;
            }
            map.edit(piece, |x, z, old| {
                let at = place([x, z]);
                let distance = near
                    .iter()
                    .map(|line| distance_squared(at, *line))
                    .fold(f32::MAX, f32::min)
                    .sqrt();
                let weight = self.weight(distance);
                if weight > 0.0 {
                    change([x, z], weight, old)
                } else {
                    old
                }
            });
        }
    }

    /// The samples it reaches on a map with `side` samples a side.
    pub fn area(&self, side: usize, size: f32) -> Option<Area> {
        let first = *self.path.first()?;
        let (low, high) = self.path.iter().fold((first, first), |(low, high), &at| {
            (low.min(at), high.max(at))
        });
        let sample = |at: f32| (at / size + 0.5) * (side - 1) as f32;
        let reach = |axis: usize| {
            let from = sample(low[axis] - self.radius).ceil().max(0.0);
            let to = sample(high[axis] + self.radius).floor() + 1.0;
            // Numbers outside the range of `usize` end up at its limits.
            (from as usize, (to as usize).min(side))
        };
        let ((x0, x1), (z0, z1)) = (reach(0), reach(1));
        (x0 < x1 && z0 < z1).then_some(Area {
            low: [x0, z0],
            high: [x1, z1],
        })
    }

    fn weight(&self, distance: f32) -> f32 {
        let t = ((1.0 - distance / self.radius) / self.softness.max(0.01)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
}

/// Where the samples of a map are in the world.
fn places(side: usize, size: f32) -> impl Fn([usize; 2]) -> Vec2 {
    let spacing = size / (side - 1) as f32;
    move |[x, z]| vec2(x as f32, z as f32) * spacing - 0.5 * size
}

fn distance_squared(at: Vec2, [from, to]: [Vec2; 2]) -> f32 {
    let line = to - from;
    let along = ((at - from).dot(line) / line.length_squared().max(1e-9)).clamp(0.0, 1.0);
    at.distance_squared(from + line * along)
}

/// One stroke over the ground, from setting the brush down to lifting it.
///
/// Heights come back from the GPU a few frames late. So a stroke remembers the
/// ground as it was before, and works out what it has become by itself.
pub struct Stroke {
    size: f32,
    before: Raster,
    map: Raster,
    /// The ground without what is painted on it, wherever the stroke has been.
    bare: Raster,
}

impl Stroke {
    /// A stroke on top of what is already sculpted in a world `size` metres wide.
    pub fn new(sculpted: &Raster, size: f32) -> Self {
        Self {
            size,
            before: sculpted.clone(),
            map: sculpted.clone(),
            bare: Raster::new(sculpted.side()),
        }
    }

    /// What is sculpted by now.
    pub fn map(&self) -> &Raster {
        &self.map
    }

    /// Lifts the ground by some metres, or lowers it if they are negative.
    pub fn lift(&mut self, ground: &HeightField, touch: &Touch<'_>, metres: f32) {
        self.look(ground, touch.area(self.map.side(), self.size));
        touch.press(&mut self.map, self.size, |_, weight, old| {
            old + metres * weight
        });
    }

    /// Pulls the ground to a height, by a share from 0 to 1.
    pub fn flatten(&mut self, ground: &HeightField, touch: &Touch<'_>, height: f32, share: f32) {
        self.look(ground, touch.area(self.map.side(), self.size));
        let bare = &self.bare;
        touch.press(&mut self.map, self.size, |[x, z], weight, old| {
            old + (height - (bare.get(x, z) + old)) * weight * share
        });
    }

    /// Evens the ground out, by a share from 0 to 1. Features smaller than
    /// about a quarter of the brush disappear.
    pub fn smooth(&mut self, ground: &HeightField, touch: &Touch<'_>, share: f32) {
        let side = self.map.side();
        let Some(area) = touch.area(side, self.size) else {
            return;
        };
        let spacing = self.size / (side - 1) as f32;
        let reach = ((0.12 * touch.radius / spacing).round() as usize).clamp(1, 64);
        // The average is taken twice, so it sees twice as far.
        let region = area.grow(2 * reach, side);
        self.look(ground, Some(region));
        let width = region.size()[0];
        let now: Vec<f32> = (region.low[1]..region.high[1])
            .flat_map(|z| (region.low[0]..region.high[0]).map(move |x| (x, z)))
            .map(|(x, z)| self.bare.get(x, z) + self.map.get(x, z))
            .collect();
        let even = average(&average(&now, width, reach), width, reach);
        touch.press(&mut self.map, self.size, |[x, z], weight, old| {
            let at = (z - region.low[1]) * width + x - region.low[0];
            old + (even[at] - now[at]) * weight * share
        });
    }

    /// Presses a shape into the ground, in place of whatever this stroke did so
    /// far. `turn` is in degrees, clockwise seen from above.
    pub fn stamp(&mut self, shape: &HeightField, touch: &Touch<'_>, turn: f32, metres: f32) {
        let (lowest, highest) = shape.range();
        let scale = metres / highest.max(-lowest).max(1e-6);
        let zoom = 0.5 * shape.size() / touch.radius;
        let (sin, cos) = turn.to_radians().sin_cos();
        let place = places(self.map.side(), self.size);
        let centre = touch.path[0];
        self.map = self.before.clone();
        touch.press(&mut self.map, self.size, |sample, weight, old| {
            let offset = (place(sample) - centre) * zoom;
            let (x, z) = (
                cos * offset.x + sin * offset.y,
                cos * offset.y - sin * offset.x,
            );
            old + shape.height(x, z) * scale * weight
        });
    }

    /// Takes note of the bare ground, where the stroke gets to for the first time.
    fn look(&mut self, ground: &HeightField, area: Option<Area>) {
        const TILE: usize = Raster::TILE;
        let side = self.map.side();
        assert_eq!(ground.resolution(), side);
        for piece in area.into_iter().flat_map(Area::by_tile) {
            let index = self.bare.tile_at(piece.low);
            if self.bare.tiles()[index].is_some() {
                continue;
            }
            let corner = piece.low.map(|at| at / TILE * TILE);
            let mut tile = vec![0.0; TILE * TILE];
            for (row, z) in tile.chunks_mut(TILE).zip(corner[1]..side) {
                for (bare, x) in row.iter_mut().zip(corner[0]..side) {
                    *bare = ground.heights()[z * side + x] - self.map.get(x, z);
                }
            }
            self.bare.set_tile(index, Tile(tile.into()));
        }
    }
}

/// The average of each number and those up to `reach` places away in both directions.
pub(crate) fn average(values: &[f32], width: usize, reach: usize) -> Vec<f32> {
    let height = values.len() / width;
    let mut across = vec![0.0; values.len()];
    for (row, out) in values.chunks(width).zip(across.chunks_mut(width)) {
        // Adding up many heights needs more digits than storing them.
        let mut sum: f64 = row.iter().take(reach).map(|&v| f64::from(v)).sum();
        let mut count = reach.min(width);
        for (x, out) in out.iter_mut().enumerate() {
            if let Some(&next) = row.get(x + reach) {
                sum += f64::from(next);
                count += 1;
            }
            if x > reach {
                sum -= f64::from(row[x - reach - 1]);
                count -= 1;
            }
            *out = (sum / count as f64) as f32;
        }
    }
    let row = |z: usize| &across[z * width..][..width];
    let mut sums = vec![0.0_f64; width];
    let add = |sums: &mut Vec<f64>, z: usize, sign: f64| {
        for (sum, &value) in sums.iter_mut().zip(row(z)) {
            *sum += sign * f64::from(value);
        }
    };
    let mut count = reach.min(height);
    (0..count).for_each(|z| add(&mut sums, z, 1.0));
    let mut down = Vec::with_capacity(values.len());
    for z in 0..height {
        if z + reach < height {
            add(&mut sums, z + reach, 1.0);
            count += 1;
        }
        if z > reach {
            add(&mut sums, z - reach - 1, -1.0);
            count -= 1;
        }
        down.extend(sums.iter().map(|sum| (sum / count as f64) as f32));
    }
    down
}

/// A ready-made shape to press into the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stamp {
    Peak,
    Hill,
    Ridge,
    Mesa,
    Crater,
    Crags,
}

impl Stamp {
    pub const ALL: [Self; 6] = [
        Self::Peak,
        Self::Hill,
        Self::Ridge,
        Self::Mesa,
        Self::Crater,
        Self::Crags,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Peak => "Peak",
            Self::Hill => "Hill",
            Self::Ridge => "Ridge",
            Self::Mesa => "Mesa",
            Self::Crater => "Crater",
            Self::Crags => "Crags",
        }
    }

    /// Its heights, on a square as wide as the brush. A layer makes them, so
    /// stamps look as natural as the rest of the ground.
    pub fn shape(self, gpu: &Gpu) -> HeightField {
        const SIZE: f32 = 1024.0;
        let kind = match self {
            Self::Peak => LayerKind::Mountain(Mountain {
                radius: 500.0,
                height: 420.0,
                steepness: 0.8,
                ruggedness: 0.8,
                ..Default::default()
            }),
            Self::Hill => LayerKind::Mountain(Mountain {
                radius: 500.0,
                height: 120.0,
                steepness: 0.1,
                ruggedness: 0.25,
                ..Default::default()
            }),
            Self::Ridge => LayerKind::Ridge(Ridge {
                start: vec2(-300.0, 0.0),
                end: vec2(300.0, 0.0),
                width: 200.0,
                height: 200.0,
                ruggedness: 0.7,
            }),
            Self::Mesa => LayerKind::Plateau(Plateau {
                radius: 420.0,
                height: 180.0,
                edge: 0.25,
                ruggedness: 0.6,
                ..Default::default()
            }),
            Self::Crater => LayerKind::Crater(Crater {
                radius: 250.0,
                ..Default::default()
            }),
            Self::Crags => LayerKind::Noise(Noise {
                height: 90.0,
                size: 260.0,
                ..Noise::new(NoiseStyle::Ridges)
            }),
        };
        let mut terrain = Terrain::new(gpu, SIZE, 513);
        terrain.build(gpu, &[Layer::new(kind)]);
        terrain.heights_now(gpu).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: f32 = 1024.0;
    const SIDE: usize = 1025;

    /// Ground that rises to the east, with bumps every few metres.
    fn rough() -> HeightField {
        let heights = (0..SIDE * SIDE)
            .map(|i| {
                let (x, z) = ((i % SIDE) as f32, (i / SIDE) as f32);
                0.1 * x + 2.0 * (x * 0.8).sin() * (z * 0.7).cos()
            })
            .collect();
        HeightField::new(SIZE, SIDE, heights)
    }

    fn touch(path: &[Vec2]) -> Touch<'_> {
        Touch {
            path,
            radius: 40.0,
            softness: 0.5,
        }
    }

    /// The sample at a place.
    fn at(map: &Raster, x: f32, z: f32) -> f32 {
        map.get((x + 512.0) as usize, (z + 512.0) as usize)
    }

    /// The ground with what is sculpted on it.
    fn sum(ground: &HeightField, map: &Raster, x: f32, z: f32) -> f32 {
        ground.height(x, z) + at(map, x, z)
    }

    #[test]
    fn lifting_follows_the_path_and_fades_at_the_rim() {
        let ground = HeightField::level(SIZE, SIDE);
        let path = [vec2(-100.0, 50.0), vec2(0.0, 50.0), vec2(0.0, -200.0)];
        let mut stroke = Stroke::new(&Raster::new(SIDE), SIZE);
        stroke.lift(&ground, &touch(&path), 6.0);
        let map = stroke.map();
        for (x, z) in [
            (-100.0, 50.0),
            (-50.0, 50.0),
            (0.0, 50.0),
            (0.0, -120.0),
            (15.0, 0.0),
        ] {
            assert!((at(map, x, z) - 6.0).abs() < 1e-4, "at {x}, {z}");
        }
        let halfway = at(map, 30.0, -100.0);
        assert!((halfway - 3.0).abs() < 0.1, "{halfway}");
        for (x, z) in [
            (41.0, -100.0),
            (-141.0, 50.0),
            (-50.0, 91.0),
            (300.0, 300.0),
        ] {
            assert_eq!(at(map, x, z), 0.0, "at {x}, {z}");
        }
    }

    #[test]
    fn brushes_may_reach_over_the_edge_of_the_world() {
        let ground = HeightField::level(SIZE, SIDE);
        let mut stroke = Stroke::new(&Raster::new(SIDE), SIZE);
        for path in [
            [vec2(-512.0, -512.0)],
            [vec2(530.0, 0.0)],
            [vec2(900.0, 9e9)],
        ] {
            stroke.lift(&ground, &touch(&path), 1.0);
            stroke.smooth(&ground, &touch(&path), 0.5);
            stroke.flatten(&ground, &touch(&path), 1.0, 1.0);
        }
        assert_eq!(at(stroke.map(), -512.0, -512.0), 1.0);
        assert!(at(stroke.map(), 512.0, 0.0) > 0.5);
    }

    /// The heights that a stroke gets to see are from before it began. It must
    /// not matter.
    #[test]
    fn flattening_reaches_its_height_without_fresh_heights() {
        let ground = rough();
        let mut stroke = Stroke::new(&Raster::new(SIDE), SIZE);
        let path = [vec2(20.0, 30.0)];
        stroke.lift(&ground, &touch(&path), 25.0);
        for _ in 0..40 {
            stroke.flatten(&ground, &touch(&path), 60.0, 0.3);
        }
        for (x, z) in [(20.0, 30.0), (30.0, 25.0), (10.0, 40.0)] {
            assert!((sum(&ground, stroke.map(), x, z) - 60.0).abs() < 0.01);
        }
        assert_eq!(at(stroke.map(), 70.0, 30.0), 0.0);
    }

    #[test]
    fn smoothing_removes_bumps_but_not_slopes() {
        let ground = rough();
        let mut stroke = Stroke::new(&Raster::new(SIDE), SIZE);
        for _ in 0..20 {
            stroke.smooth(&ground, &touch(&[Vec2::ZERO]), 0.5);
        }
        for x in [-15.0_f32, -8.0, 0.0, 7.0, 15.0] {
            let slope = 0.1 * (x + 512.0);
            let now = sum(&ground, stroke.map(), x, 0.0);
            assert!((now - slope).abs() < 0.2, "{now} instead of {slope}");
        }
    }

    #[test]
    fn a_stroke_adds_to_what_is_already_there() {
        // The ground that comes back from the GPU includes what is sculpted.
        let mut old = Raster::new(SIDE);
        touch(&[Vec2::ZERO]).press(&mut old, SIZE, |_, weight, _| 10.0 * weight);
        let heights = (0..SIDE * SIDE)
            .map(|i| old.get(i % SIDE, i / SIDE))
            .collect();
        let ground = HeightField::new(SIZE, SIDE, heights);
        let mut stroke = Stroke::new(&old, SIZE);
        stroke.flatten(&ground, &touch(&[Vec2::ZERO]), 4.0, 1.0);
        assert!((at(stroke.map(), 0.0, 0.0) - 4.0).abs() < 1e-4);
    }

    #[test]
    fn a_stamp_is_turned_and_moves_with_the_pointer() {
        // A wall that runs east and west through the middle.
        let wall = (0..129 * 129)
            .map(|i| {
                if (i / 129_i32 - 64).abs() < 12 {
                    50.0
                } else {
                    0.0
                }
            })
            .collect();
        let wall = HeightField::new(1024.0, 129, wall);
        let mut stroke = Stroke::new(&Raster::new(SIDE), SIZE);
        let there = [vec2(-300.0, 0.0)];
        stroke.stamp(&wall, &touch(&there), 0.0, 8.0);
        assert!((at(stroke.map(), -280.0, 0.0) - 8.0).abs() < 0.5);
        assert!(at(stroke.map(), -300.0, 20.0).abs() < 0.5);

        let here = [vec2(100.0, 100.0)];
        let here = touch(&here);
        stroke.stamp(&wall, &here, 90.0, 8.0);
        assert!((at(stroke.map(), 100.0, 120.0) - 8.0).abs() < 0.5);
        assert!(at(stroke.map(), 120.0, 100.0).abs() < 0.5);
        assert_eq!(at(stroke.map(), -300.0, 0.0), 0.0, "it has moved on");

        // Clockwise from above: its eastern end now points south-east.
        stroke.stamp(&wall, &here, 45.0, 8.0);
        assert!(at(stroke.map(), 112.0, 112.0) > 7.0);
        assert!(at(stroke.map(), 112.0, 88.0) < 1.0);
    }

    #[test]
    fn averages_keep_level_ground_level() {
        let flat = average(&vec![7.5; 40 * 30], 40, 6);
        assert!(flat.iter().all(|v| (v - 7.5).abs() < 1e-5));
        let mut spike = vec![0.0; 21 * 21];
        spike[10 * 21 + 10] = 25.0;
        let spread = average(&spike, 21, 2);
        assert!((spread[10 * 21 + 10] - 1.0).abs() < 1e-5);
        assert!((spread[8 * 21 + 12] - 1.0).abs() < 1e-5);
        assert_eq!(spread[10 * 21 + 13], 0.0);
    }
}
