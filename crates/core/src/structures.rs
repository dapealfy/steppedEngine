//! What roads need besides the ground: kerbs and pavements in towns, and
//! bridges on pillars with their parapets. They are made on the processor, so
//! that an export can take them along as they are drawn.

use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, vec2, vec3};

use crate::{CORNER, HeightField, Network, RoadKind, Way, right_of};

/// A corner of a triangle. Matches structures.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Corner {
    pub position: [f32; 3],
    /// What it is made of: one of [`material`].
    pub material: u32,
    pub normal: [f32; 3],
    /// How far along its road it lies, for paint that changes along it.
    pub along: f32,
}

/// What a corner can be made of.
pub mod material {
    /// The road on a bridge, which looks like the road on the ground.
    pub const DECK: u32 = 0;
    pub const CONCRETE: u32 = 1;
    /// Painted black and white by turns.
    pub const KERB: u32 = 2;
    pub const PAVING: u32 = 3;
}

/// A part of the world, and what lies in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub low: Vec3,
    pub high: Vec3,
    pub indices: Range<u32>,
    /// Further away than this it is too small to draw, in metres.
    pub reach: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Structures {
    pub corners: Vec<Corner>,
    pub indices: Vec<u32>,
    pub parts: Vec<Part>,
}

/// How high a kerb stands above the road, and how wide the pavement behind it is.
pub const KERB: f32 = 0.15;
pub const PAVEMENT: f32 = 1.75;

/// Metres between the places where the outline of streets is looked for.
const GRID: f32 = 1.0;

impl Structures {
    /// `ground` is the terrain that the roads have shaped.
    pub fn new(network: &Network, ground: &HeightField) -> Self {
        let mut made = Self::default();
        for way in &network.ways {
            for bridge in &way.bridges {
                made.bridge(way, bridge.clone(), ground);
            }
        }
        made.kerbs(network, ground);
        made
    }

    fn add(&mut self, corners: &[Corner], triangles: &[[u32; 3]]) {
        let first = self.corners.len() as u32;
        self.corners.extend_from_slice(corners);
        let shifted = triangles
            .iter()
            .flat_map(|it| it.map(|index| index + first));
        self.indices.extend(shifted);
    }

    /// Closes everything added since `from` into a part.
    fn part(&mut self, from: usize, reach: f32) {
        let indices = from as u32..self.indices.len() as u32;
        if indices.is_empty() {
            return;
        }
        let places = self.indices[from..]
            .iter()
            .map(|&index| Vec3::from(self.corners[index as usize].position));
        let (low, high) = places.fold((Vec3::MAX, Vec3::MIN), |(low, high), at| {
            (low.min(at), high.max(at))
        });
        self.parts.push(Part {
            low,
            high,
            indices,
            reach,
        });
    }

    /// Runs a cross-section along a road. `outline` goes round it anticlockwise,
    /// seen in the direction of the road, as metres to the right and up, with the
    /// material of the side that ends there.
    fn sweep(&mut self, stations: &[Frame], outline: &[(Vec2, u32)], closed: bool) {
        let sides = if closed {
            outline.len()
        } else {
            outline.len() - 1
        };
        for side in 0..sides {
            let (a, b) = (outline[side].0, outline[(side + 1) % outline.len()].0);
            let material = outline[(side + 1) % outline.len()].1;
            let across = b - a;
            let out = vec2(across.y, -across.x).normalize_or_zero();
            let mut corners = Vec::with_capacity(stations.len() * 2);
            for frame in stations {
                let normal = frame.right * out.x + Vec3::Y * out.y;
                for at in [a, b] {
                    corners.push(Corner {
                        position: (frame.place + frame.right * at.x + Vec3::Y * at.y).to_array(),
                        material,
                        normal: normal.to_array(),
                        along: frame.along,
                    });
                }
            }
            let triangles: Vec<[u32; 3]> = (0..stations.len() as u32 - 1)
                .flat_map(|step| {
                    let (a, b, c, d) = (2 * step, 2 * step + 1, 2 * step + 2, 2 * step + 3);
                    [[a, c, b], [b, c, d]]
                })
                .collect();
            self.add(&corners, &triangles);
        }
    }

    /// A box that stands upright, turned to face along a road.
    fn block(&mut self, middle: Vec3, ahead: Vec3, size: Vec3, along: f32) {
        let right = vec3(-ahead.z, 0.0, ahead.x);
        let axes = [
            right * size.x * 0.5,
            Vec3::Y * size.y * 0.5,
            ahead * size.z * 0.5,
        ];
        for (axis, normal) in [(0, right), (2, ahead)] {
            for sign in [-1.0, 1.0] {
                let face = middle + axes[axis] * sign;
                let other = axes[2 - axis];
                let corners =
                    [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(u, v)| Corner {
                        position: (face + other * u + axes[1] * v).to_array(),
                        material: material::CONCRETE,
                        normal: (normal * sign).to_array(),
                        along,
                    });
                self.add(&corners, &[[0, 1, 2], [1, 3, 2]]);
            }
        }
        // Only the bottom is never seen.
        let top = middle + axes[1];
        let corners = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(u, v)| Corner {
            position: (top + axes[0] * u + axes[2] * v).to_array(),
            material: material::CONCRETE,
            normal: [0.0, 1.0, 0.0],
            along,
        });
        self.add(&corners, &[[0, 1, 2], [1, 3, 2]]);
    }

    /// A bridge: its deck with parapets, a girder below it, and the pillars it
    /// stands on.
    fn bridge(&mut self, way: &Way, range: Range<f32>, ground: &HeightField) {
        const LONGEST: f32 = 120.0;
        let half = way.half;
        let highway = way.kind == RoadKind::Highway;
        // The deck reaches a little onto the ground at both ends.
        let range = (range.start - 1.5).max(0.0)..(range.end + 1.5).min(way.course.length);
        let camber = |x: f32| 0.02 * ((x * x + 0.25).sqrt() - 0.5);
        let mut top: Vec<(Vec2, u32)> = Vec::new();
        for step in (0..=8).rev() {
            let x = half * (step as f32 / 4.0 - 1.0);
            top.push((vec2(x, -camber(x)), material::DECK));
        }
        let edge = -camber(half);
        let rim = half + 0.55;
        let thick = if highway { 1.1 } else { 0.8 };
        let mut slab = vec![
            (vec2(-rim, edge - thick), material::CONCRETE),
            (vec2(rim, edge - thick), material::CONCRETE),
            (vec2(rim, edge), material::CONCRETE),
            (vec2(half, edge), material::CONCRETE),
        ];
        slab.extend(&top[1..]);
        slab.push((vec2(-rim, edge), material::CONCRETE));
        // A parapet on the right, as wide at its foot as the rim of the deck.
        let parapet = |sign: f32| {
            let mut points = vec![
                vec2(half + 0.02, edge),
                vec2(rim, edge),
                vec2(rim, edge + 1.0),
                vec2(half + 0.33, edge + 1.0),
                vec2(half + 0.2, edge + 0.32),
            ];
            if sign < 0.0 {
                points.reverse();
                for point in &mut points {
                    point.x = -point.x;
                }
            }
            points
                .into_iter()
                .map(|it| (it, material::CONCRETE))
                .collect::<Vec<_>>()
        };
        let girder = 0.62 * half;
        let below = edge - thick;
        let depth = if highway { 1.9 } else { 1.2 };
        let beam = [
            (vec2(-girder, below), material::CONCRETE),
            (vec2(-girder * 0.8, below - depth), material::CONCRETE),
            (vec2(girder * 0.8, below - depth), material::CONCRETE),
            (vec2(girder, below), material::CONCRETE),
        ];
        let barrier = [
            (vec2(-0.34, 0.0), material::CONCRETE),
            (vec2(0.34, 0.0), material::CONCRETE),
            (vec2(0.13, 0.30), material::CONCRETE),
            (vec2(0.09, 0.86), material::CONCRETE),
            (vec2(-0.09, 0.86), material::CONCRETE),
            (vec2(-0.13, 0.30), material::CONCRETE),
        ];

        let mut from = range.start;
        while from < range.end - 0.5 {
            let to = (from + LONGEST).min(range.end);
            let first = self.indices.len();
            let stations = frames(way, from..to);
            self.sweep(&stations, &slab, true);
            self.sweep(&stations, &parapet(1.0), false);
            self.sweep(&stations, &parapet(-1.0), false);
            self.sweep(&stations, &beam, false);
            if highway {
                self.sweep(&stations, &barrier, false);
            }
            self.part(first, 6000.0);
            from = to;
        }

        // Pillars as far apart as a span of the bridge, and a wall at each end.
        let first = self.indices.len();
        let long = range.end - range.start;
        let spans = (long / if highway { 36.0 } else { 26.0 }).round().max(1.0);
        let span = long / spans;
        for index in 0..=spans as usize {
            let along = range.start + index as f32 * span;
            let at = way.course.at(along);
            let ahead = vec3(at.ahead.x, 0.0, at.ahead.y);
            let right = vec3(-ahead.z, 0.0, ahead.x);
            let deck = at.height + below - depth;
            let end = index == 0 || index == spans as usize;
            let place = vec3(at.place.x, 0.0, at.place.y);
            if end {
                let low = ground.height(at.place.x, at.place.y) - 3.0;
                let tall = deck + depth - low;
                let middle = place + Vec3::Y * (low + 0.5 * tall);
                let size = vec3(2.0 * rim, tall, 1.2);
                self.block(middle, ahead, size, along);
                continue;
            }
            // The cap that carries the girder.
            let cap = vec3(1.8 * girder, 1.3, 1.8);
            self.block(place + Vec3::Y * (deck - 0.65), ahead, cap, along);
            let columns: &[f32] = if highway { &[-0.6, 0.6] } else { &[0.0] };
            for &share in columns {
                let foot = place + right * share * girder;
                let low = ground.height(foot.x, foot.z) - 1.5;
                if deck - 1.3 - low < 0.5 {
                    continue;
                }
                let tall = deck - 1.3 - low;
                let size = if highway {
                    vec3(1.6, tall, 1.6)
                } else {
                    vec3(1.1 * girder, tall, 0.9)
                };
                self.block(foot + Vec3::Y * (low + 0.5 * tall), ahead, size, along);
            }
        }
        self.part(first, 6000.0);
    }

    /// Kerbs and pavements along the outline of all streets, where it lies on
    /// the ground. The outline is found where the edges of the roads cross a
    /// grid, and then moved exactly onto them. Parts of the world are worked
    /// out side by side.
    fn kerbs(&mut self, network: &Network, ground: &HeightField) {
        const PART: f32 = 128.0;
        // Every square of the grid near the edge of a street. Where streets
        // meet, the outline leaves their edges by up to a round corner.
        let band = CORNER + 2.0 * GRID;
        let mut cells: Vec<(i32, i32)> = Vec::new();
        let streets = network
            .ways
            .iter()
            .filter(|way| way.kind == RoadKind::Street);
        for way in streets {
            for piece in &way.course.pieces {
                let (low, high) = piece.bounds();
                let (low, high) = (low - way.half - band, high + way.half + band);
                let cell = |at: f32| (at / GRID).floor() as i32;
                for z in cell(low.y)..=cell(high.y) {
                    for x in cell(low.x)..=cell(high.x) {
                        let middle = (vec2(x as f32, z as f32) + 0.5) * GRID;
                        let (along, across) = piece.locate(middle);
                        let beside = (-band..piece.length + band).contains(&along);
                        if beside && (across.abs() - way.half).abs() < band {
                            cells.push((x, z));
                        }
                    }
                }
            }
        }
        let per_part = (PART / GRID) as i32;
        let part_of = |&(x, z): &(i32, i32)| (z.div_euclid(per_part), x.div_euclid(per_part));
        cells.sort_by_key(|cell| (part_of(cell), cell.1, cell.0));
        cells.dedup();
        let mut parts: Vec<&[(i32, i32)]> = Vec::new();
        let mut rest = &cells[..];
        while let Some(first) = rest.first() {
            let count = rest
                .iter()
                .take_while(|it| part_of(it) == part_of(first))
                .count();
            parts.push(&rest[..count]);
            rest = &rest[count..];
        }
        let workers = std::thread::available_parallelism()
            .map_or(4, |it| it.get())
            .min(8);
        let shares = parts.chunks(parts.len().div_ceil(workers).max(1));
        let made: Vec<Self> = std::thread::scope(|scope| {
            let jobs: Vec<_> = shares
                .map(|share| {
                    scope.spawn(move || {
                        let mut made = Self::default();
                        for cells in share {
                            let first = made.indices.len();
                            made.outline(network, ground, cells);
                            made.part(first, 420.0);
                        }
                        made
                    })
                })
                .collect();
            jobs.into_iter()
                .map(|job| job.join().expect("kerbs are made"))
                .collect()
        });
        for other in made {
            let shift = self.indices.len() as u32;
            let first = self.corners.len() as u32;
            self.corners.extend(other.corners);
            self.indices
                .extend(other.indices.iter().map(|index| index + first));
            self.parts.extend(other.parts.into_iter().map(|part| Part {
                indices: part.indices.start + shift..part.indices.end + shift,
                ..part
            }));
        }
    }

    /// Kerbs wherever the outline of the streets crosses the given squares.
    fn outline(&mut self, network: &Network, ground: &HeightField, cells: &[(i32, i32)]) {
        let edge = |at: Vec2| {
            let near = network.at(at)?;
            let kind = network.ways[near.way].kind;
            (!near.bridge).then_some((near.edge, kind == RoadKind::Street, near.along))
        };
        // Each corner of the grid is shared by four squares.
        let mut known: std::collections::HashMap<(i32, i32), f32> = Default::default();
        let mut value = |x: i32, z: i32| {
            *known
                .entry((x, z))
                .or_insert_with(|| edge(vec2(x as f32, z as f32) * GRID).map_or(1e3, |it| it.0))
        };
        for &(x, z) in cells {
            let steps = [(0, 0), (1, 0), (1, 1), (0, 1)];
            let corners = steps.map(|(dx, dz)| vec2((x + dx) as f32, (z + dz) as f32) * GRID);
            let values = steps.map(|(dx, dz)| value(x + dx, z + dz));
            // Where the outline crosses each side of the square.
            let mut crossings = Vec::new();
            for side in 0..4 {
                let (a, b) = (values[side], values[(side + 1) % 4]);
                if (a < 0.0) != (b < 0.0) && a.abs() < 100.0 && b.abs() < 100.0 {
                    let t = a / (a - b);
                    crossings.push(corners[side].lerp(corners[(side + 1) % 4], t));
                }
            }
            for pair in crossings.chunks_exact(2) {
                let ends = [pair[0], pair[1]].map(|at| onto_outline(&edge, at));
                let [Some(a), Some(b)] = ends else { continue };
                let middle = edge(0.5 * (a.0 + b.0));
                if middle.is_some_and(|it| it.1) {
                    self.kerb(ground, [a, b]);
                }
            }
        }
    }

    /// A short piece of kerb and pavement between two places on the outline,
    /// each with the way out of the road and how far along the road it is.
    fn kerb(&mut self, ground: &HeightField, ends: [(Vec2, Vec2, f32); 2]) {
        let outline = [
            (vec2(0.0, -0.04), material::KERB),
            (vec2(0.0, KERB), material::KERB),
            (vec2(0.18, KERB), material::KERB),
            (vec2(PAVEMENT, KERB + 0.03), material::PAVING),
            (vec2(PAVEMENT, -0.35), material::CONCRETE),
        ];
        // The outline is found in no particular direction. Seen along the kerb,
        // the road has to lie on the left.
        let [mut a, mut b] = ends;
        if right_of(b.0 - a.0).dot(a.1 + b.1) < 0.0 {
            (a, b) = (b, a);
        }
        let stations = [a, b].map(|(place, out, along)| Frame {
            place: vec3(place.x, ground.height(place.x, place.y), place.y),
            right: vec3(out.x, 0.0, out.y),
            along,
        });
        self.sweep(&stations, &outline, false);
    }
}

/// A place along a road with the way to its right.
struct Frame {
    place: Vec3,
    right: Vec3,
    along: f32,
}

/// Places along a road, closer together in bends.
fn frames(way: &Way, range: Range<f32>) -> Vec<Frame> {
    let mut stations = Vec::new();
    let mut along = range.start;
    loop {
        let at = way.course.at(along);
        let right = right_of(at.ahead);
        stations.push(Frame {
            place: vec3(at.place.x, at.height, at.place.y),
            right: vec3(right.x, 0.0, right.y),
            along,
        });
        if along >= range.end {
            return stations;
        }
        let ahead = way.course.at(along + 1.0);
        let turn = at.ahead.angle_to(ahead.ahead).abs();
        let step = (0.05 / turn.max(1e-4)).clamp(1.0, 12.0);
        along = (along + step).min(range.end);
    }
}

/// Moves a place onto the outline of the roads, and tells which way leads out
/// of them there, and how far along the road it lies.
fn onto_outline(
    edge: &dyn Fn(Vec2) -> Option<(f32, bool, f32)>,
    mut at: Vec2,
) -> Option<(Vec2, Vec2, f32)> {
    const STEP: f32 = 0.05;
    let mut out = Vec2::ZERO;
    for _ in 0..4 {
        let here = edge(at)?.0;
        let slope = vec2(
            edge(at + vec2(STEP, 0.0))?.0 - edge(at - vec2(STEP, 0.0))?.0,
            edge(at + vec2(0.0, STEP))?.0 - edge(at - vec2(0.0, STEP))?.0,
        ) / (2.0 * STEP);
        if slope.length_squared() < 1e-6 {
            return None;
        }
        at -= slope * here / slope.length_squared();
        out = slope.normalize();
    }
    Some((at, out, edge(at)?.2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Id, Road, RoadPoint};

    fn road(id: u32, kind: RoadKind, points: &[(f32, f32, f32, bool)]) -> Road {
        let points = points.iter().map(|&(x, z, height, bridge)| RoadPoint {
            place: vec2(x, z),
            height,
            bridge,
        });
        Road {
            id: Id(id),
            ..Road::new(kind, points.collect())
        }
    }

    #[test]
    fn kerbs_follow_the_streets_round_their_corners() {
        let roads = [
            road(
                1,
                RoadKind::Street,
                &[(-100.0, 0.0, 0.0, false), (100.0, 0.0, 0.0, false)],
            ),
            road(
                2,
                RoadKind::Street,
                &[(0.0, -100.0, 0.0, false), (0.0, 100.0, 0.0, false)],
            ),
        ];
        let network = Network::new(&roads, 1024.0);
        let level = HeightField::level(1024.0, 1025);
        let made = Structures::new(&network, &level);
        assert!(!made.parts.is_empty() && made.indices.len().is_multiple_of(3));
        let tops: Vec<Vec2> = made
            .corners
            .iter()
            .filter(|it| it.material == material::KERB && it.position[1] == KERB)
            .map(|it| vec2(it.position[0], it.position[2]))
            .collect();
        // The kerb stands exactly on the edge of the road, round the dead ends too.
        for top in &tops {
            let edge = network.at(*top).unwrap().edge;
            assert!(
                edge.abs() < 0.02 || (edge - 0.18).abs() < 0.02,
                "{top}: {edge}"
            );
        }
        // Along a straight street it goes on without a break.
        let along = tops
            .iter()
            .filter(|it| (it.y - 3.8).abs() < 0.01 && it.x > 20.0);
        let mut along: Vec<f32> = along.map(|it| it.x).collect();
        along.sort_by(f32::total_cmp);
        let gaps = along.windows(2).map(|it| it[1] - it[0]);
        assert!(gaps.fold(0.0, f32::max) < 1.01);
        // Round the corner it stays close to its circle.
        let corner = Vec2::splat(3.8 + CORNER);
        // Only the quarter circle, without the straight kerbs on either side.
        let quarter = |it: &&Vec2| it.cmplt(corner).all() && it.min_element() > 0.0;
        let mut round = tops.iter().filter(quarter);
        assert!(round.clone().count() > 6);
        // Its face on the circle, and the back of its top 18 cm further out.
        let on = |it: &Vec2, radius: f32| (it.distance(corner) - radius).abs() < 0.05;
        assert!(round.all(|it| on(it, CORNER) || on(it, CORNER - 0.18)));
    }

    #[test]
    fn bridges_stand_on_pillars_down_to_the_ground() {
        let roads = [road(
            1,
            RoadKind::Main,
            &[
                (-200.0, 0.0, 5.0, false),
                (-100.0, 0.0, 5.0, true),
                (100.0, 0.0, 5.0, false),
                (200.0, 0.0, 5.0, false),
            ],
        )];
        let network = Network::new(&roads, 1024.0);
        let valley = HeightField::new(1024.0, 1025, (0..1025 * 1025).map(|_| -20.0).collect());
        let made = Structures::new(&network, &valley);
        let lowest = made
            .corners
            .iter()
            .map(|it| it.position[1])
            .fold(f32::MAX, f32::min);
        assert!(lowest < -21.0, "{lowest}");
        let deck = made
            .corners
            .iter()
            .filter(|it| it.material == material::DECK);
        let deck: Vec<&Corner> = deck.collect();
        assert!(deck.iter().all(|it| (it.position[1] - 5.0).abs() < 0.1));
        let xs = deck.iter().map(|it| it.position[0]);
        let (low, high) = xs.fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)));
        assert!(low < -100.0 && high > 100.0 && low > -103.0 && high < 103.0);
    }
}
