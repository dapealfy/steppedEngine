//! What roads need besides the ground: kerbs and pavements in towns, and
//! bridges on pillars with their parapets. They are made on the processor, so
//! that an export can take them along as they are drawn.

use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, vec2, vec3};

use crate::{
    CORNER, HeightField, Network, PackedFall, Pavement, Road, RoadKind, STOREY, Way, right_of,
};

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
    /// How far from the edge of the road, on a pavement.
    pub across: f32,
}

/// What a corner can be made of.
pub mod material {
    /// The road on a bridge, which looks like the road on the ground.
    pub const DECK: u32 = 0;
    pub const CONCRETE: u32 = 1;
    /// Painted black and white by turns.
    pub const KERB: u32 = 2;
    pub const PAVING: u32 = 3;
    /// Pale concrete, as that of the parapets of a highway.
    pub const PALE: u32 = 4;
    pub const STEEL: u32 = 5;
    /// The glass of a street lamp.
    pub const LAMP: u32 = 6;
    /// A kerb without paint.
    pub const EDGE: u32 = 7;
    /// The other kinds of pavement: see `Pavement` in road.rs.
    pub const BRICKS: u32 = 8;
    pub const ORNATE: u32 = 9;
    /// The earth between the two directions of a road, where things grow.
    pub const EARTH: u32 = 10;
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

/// A corner of flowing water. Matches `Flowing` in rivers.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Flow {
    pub position: [f32; 3],
    /// How far downstream, in metres.
    pub along: f32,
    /// Which way the water flows, as east and south, times its speed in metres a second.
    pub velocity: [f32; 2],
    /// From -1 at the left bank to 1 at the right one.
    pub across: f32,
    /// How much white water there is, from 0 to 1.
    pub foam: f32,
}

/// A corner of a falling sheet of water. Matches `Sheet` in falls.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Sheet {
    pub position: [f32; 3],
    /// How far it has fallen, in metres.
    pub fallen: f32,
    /// From 0 on the left to 1 on the right.
    pub across: f32,
    /// 0 for the sheet in front, more for those behind it.
    pub layer: f32,
    /// Which waterfall it belongs to.
    pub fall: u32,
    pub height: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Structures {
    pub corners: Vec<Corner>,
    pub indices: Vec<u32>,
    pub parts: Vec<Part>,
    /// Rivers and the pools below waterfalls.
    pub water: Vec<Flow>,
    pub water_indices: Vec<u32>,
    /// The sheets of water that fall.
    pub sheets: Vec<Sheet>,
    pub sheet_indices: Vec<u32>,
    /// How many waterfalls there are.
    pub falls: u32,
}

/// How wide the pavement beside a road is, with its kerb.
pub const PAVEMENT: f32 = 1.75;
/// How high the kerb around a planted middle stands above the road.
pub const MEDIAN: f32 = 0.27;

/// Metres between the places where the outline of streets is looked for.
const GRID: f32 = 1.0;

impl Structures {
    /// `ground` is the terrain that the roads have shaped, and `sea` the height
    /// of the water around it.
    pub fn new(network: &Network, ground: &HeightField, sea: Option<f32>) -> Self {
        let mut made = Self::default();
        for index in 0..network.ways.len() {
            for bridge in &network.ways[index].bridges {
                made.bridge(network, index, bridge.clone(), ground, sea);
            }
            made.barrier(network, index);
            made.boulevard(network, index);
            made.lamps(network, index);
        }
        made.kerbs(network, ground);
        for way in network.ways.iter().filter(|way| way.river) {
            made.river(network, way);
        }
        for (index, fall) in network.falls.iter().enumerate() {
            made.pool(fall);
            made.falling(fall, index as u32);
        }
        made.falls = network.falls.len() as u32;
        made
    }

    /// The surface of a river, from a little under one bank to the other.
    fn river(&mut self, network: &Network, way: &Way) {
        const ACROSS: usize = 6;
        let first = self.water.len() as u32;
        let stations = frames(way, 0.0..way.course.length);
        for frame in &stations {
            let at = way.course.at(frame.along);
            let piece = way
                .course
                .pieces
                .partition_point(|it| it.from <= frame.along);
            let packed = &network.pieces[way.pieces.start + piece.saturating_sub(1)];
            let half = packed.half + 1.2;
            // Steep stretches flow fast and turn white.
            let fall = (-at.grade).max(0.0);
            let speed = (0.5 + 10.0 * fall.sqrt()).min(7.0);
            let near_fall = network.falls.iter().map(|it| {
                let lip = Vec2::from(it.lip);
                1.0 - ((at.place.distance(lip) - 0.5 * it.width) / 25.0).clamp(0.0, 1.0)
            });
            let lip = near_fall.fold(0.0, f32::max);
            let foam = (0.55 * ((fall - 0.05) / 0.15).clamp(0.0, 1.0)).max(lip);
            for step in 0..=ACROSS {
                let across = 2.0 * step as f32 / ACROSS as f32 - 1.0;
                let place = frame.place + frame.right * across * half;
                self.water.push(Flow {
                    position: place.to_array(),
                    along: frame.along,
                    velocity: (at.ahead * speed).to_array(),
                    across: across * half / packed.half,
                    foam,
                });
            }
        }
        let row = ACROSS as u32 + 1;
        for station in 0..stations.len() as u32 - 1 {
            for step in 0..ACROSS as u32 {
                let a = first + station * row + step;
                let (b, c, d) = (a + 1, a + row, a + row + 1);
                self.water_indices.extend([a, c, b, b, c, d]);
            }
        }
    }

    /// The pool at the foot of a waterfall, white where the water lands.
    fn pool(&mut self, fall: &PackedFall) {
        const RINGS: usize = 8;
        const SPOKES: usize = 32;
        let ahead = Vec2::from(fall.ahead);
        let middle = Vec2::from(fall.lip) + ahead * (fall.reach + 0.45 * fall.pool);
        let landing = Vec2::from(fall.lip) + ahead * fall.reach;
        let level = pool_level(fall);
        let first = self.water.len() as u32;
        for ring in 0..=RINGS {
            let radius = (fall.pool + 1.5) * ring as f32 / RINGS as f32;
            for spoke in 0..SPOKES {
                let angle = spoke as f32 / SPOKES as f32 * std::f32::consts::TAU;
                let place = middle + Vec2::from_angle(angle) * radius;
                let out = (place - landing).normalize_or(ahead);
                let close = place.distance(landing) / (0.5 * fall.width + 0.35 * fall.pool + 2.0);
                self.water.push(Flow {
                    position: [place.x, level, place.y],
                    along: place.distance(landing),
                    velocity: (out * (0.6 + 1.5 * fall.flow)).to_array(),
                    across: 0.0,
                    foam: (1.0 - close).clamp(0.0, 1.0),
                });
            }
        }
        let spokes = SPOKES as u32;
        for ring in 0..RINGS as u32 {
            for spoke in 0..spokes {
                let next = (spoke + 1) % spokes;
                let (a, b) = (first + ring * spokes + spoke, first + ring * spokes + next);
                let (c, d) = (a + spokes, b + spokes);
                self.water_indices.extend([a, c, b, b, c, d]);
            }
        }
    }

    /// Sheets of water from the lip down to the pool, one behind the other, each
    /// on the arc that its own speed gives it.
    fn falling(&mut self, fall: &PackedFall, index: u32) {
        const ACROSS: u32 = 14;
        const DOWN: u32 = 28;
        let ahead = Vec2::from(fall.ahead);
        let right = right_of(ahead);
        let lip = Vec2::from(fall.lip);
        let speed = fall.reach / (2.0 * fall.height / 9.81).sqrt();
        let drop = fall.top - pool_level(fall);
        for layer in 0..3 {
            let first = self.sheets.len() as u32;
            let (fast, wide, back) =
                [(1.0, 1.0, 0.0), (0.82, 0.9, 0.35), (1.15, 0.78, -0.25)][layer];
            for row in 0..=DOWN {
                let share = row as f32 / DOWN as f32;
                let fallen = drop * share;
                let time = (2.0 * fallen / 9.81).sqrt();
                let out = speed * fast * time + back;
                // It spreads as it falls, more so when it breaks up.
                let width = fall.width * wide * (1.0 + share * (0.15 + 0.35 * fall.turbulence));
                for column in 0..=ACROSS {
                    let across = column as f32 / ACROSS as f32;
                    let place = lip + ahead * out + right * (across - 0.5) * width;
                    self.sheets.push(Sheet {
                        position: [place.x, fall.top + 0.05 - fallen, place.y],
                        fallen,
                        across,
                        layer: layer as f32,
                        fall: index,
                        height: drop,
                    });
                }
            }
            let row = ACROSS + 1;
            for down in 0..DOWN {
                for column in 0..ACROSS {
                    let a = first + down * row + column;
                    let (b, c, d) = (a + 1, a + row, a + row + 1);
                    self.sheet_indices.extend([a, c, b, b, c, d]);
                }
            }
        }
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
        self.loft(stations, &vec![outline; stations.len()], closed);
    }

    /// The same with an outline for every station. They have the same number of
    /// points, and the first one tells the materials.
    fn loft(&mut self, stations: &[Frame], outlines: &[&[(Vec2, u32)]], closed: bool) {
        let count = outlines[0].len();
        let sides = if closed { count } else { count - 1 };
        for side in 0..sides {
            let next = (side + 1) % count;
            let material = outlines[0][next].1;
            let mut corners = Vec::with_capacity(stations.len() * 2);
            for (frame, outline) in stations.iter().zip(outlines) {
                let (a, b) = (outline[side].0, outline[next].0);
                let out = vec2(b.y - a.y, a.x - b.x).normalize_or_zero();
                let normal = frame.right * out.x + Vec3::Y * out.y;
                for at in [a, b] {
                    corners.push(Corner {
                        position: (frame.place + frame.right * at.x + Vec3::Y * at.y).to_array(),
                        material,
                        normal: normal.to_array(),
                        along: frame.along,
                        across: at.x,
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
                        across: 0.0,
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
            across: 0.0,
        });
        self.add(&corners, &[[0, 1, 2], [1, 3, 2]]);
    }

    /// Runs a wall along a road, `aside` metres to the right of its middle. It
    /// is open wherever it would stand in the way of another road, and closed
    /// at both of its ends.
    fn wall(
        &mut self,
        network: &Network,
        index: usize,
        range: Range<f32>,
        aside: f32,
        outline: &[(Vec2, u32)],
    ) {
        let way = &network.ways[index];
        let blocked = |frame: &Frame| {
            let place = frame.place + frame.right * aside;
            let other = network.at_level(vec2(place.x, place.z), frame.place.y, index);
            other.is_some_and(|near| near.edge < 0.3)
        };
        let coarse = frames(way, range.clone());
        // Far from other roads there is no need to look closely.
        let alone = coarse.iter().all(|frame| {
            let place = frame.place + frame.right * aside;
            let near = network.at_without(vec2(place.x, place.z), index);
            near.is_none_or(|near| near.edge > 6.0)
        });
        let runs = if alone {
            vec![coarse]
        } else {
            let mut runs: Vec<Vec<Frame>> = vec![Vec::new()];
            let mut before: Option<(f32, bool)> = None;
            for frame in frames_every(way, range, 1.5) {
                let (along, shut) = (frame.along, blocked(&frame));
                // Exactly where the other road begins or ends.
                if let Some((last, was)) = before.filter(|it| it.1 != shut) {
                    let (mut open, mut closed) = if was { (along, last) } else { (last, along) };
                    for _ in 0..6 {
                        let middle = 0.5 * (open + closed);
                        if blocked(&frame_at(way, middle)) {
                            closed = middle;
                        } else {
                            open = middle;
                        }
                    }
                    if was {
                        runs.push(vec![frame_at(way, open)]);
                    } else {
                        runs.last_mut().expect("there is one").push(frame_at(way, open));
                    }
                }
                if !shut {
                    runs.last_mut().expect("there is one").push(frame);
                }
                before = Some((along, shut));
            }
            runs
        };
        for run in runs.iter().filter(|run| run.len() > 1) {
            self.sweep(run, outline, false);
            self.cap(&run[0], outline, -1.0);
            self.cap(&run[run.len() - 1], outline, 1.0);
        }
    }

    /// Closes the end of a wall. `side` is 1 at its far end and -1 at its start.
    fn cap(&mut self, frame: &Frame, outline: &[(Vec2, u32)], side: f32) {
        let foot = outline.iter().filter(|it| it.0.y <= 1e-3).map(|it| it.0);
        let count = foot.clone().count().max(1) as f32;
        let middle = foot.sum::<Vec2>() / count;
        let ahead = vec3(frame.right.z, 0.0, -frame.right.x) * side;
        let corner = |at: Vec2| Corner {
            position: (frame.place + frame.right * at.x + Vec3::Y * at.y).to_array(),
            material: material::CONCRETE,
            normal: ahead.to_array(),
            along: frame.along,
            across: 0.0,
        };
        let mut corners = vec![corner(middle)];
        corners.extend(outline.iter().map(|it| corner(it.0)));
        let count = outline.len() as u32;
        let triangles: Vec<[u32; 3]> = (0..count)
            .map(|index| [0, index + 1, (index + 1) % count + 1])
            .collect();
        self.add(&corners, &triangles);
    }

    /// The barrier between the carriageways of a highway, where it lies on the
    /// ground. On bridges it belongs to them.
    fn barrier(&mut self, network: &Network, index: usize) {
        /// Metres that stay open where the highway begins and ends.
        const OPEN: f32 = 8.0;
        let way = &network.ways[index];
        if way.kind != RoadKind::Highway || way.river || way.half < Road::TWO_WAY {
            return;
        }
        let mut from = OPEN;
        let last = way.course.length - OPEN;
        let bridges = way.bridges.iter().map(|it| it.start - 1.5..it.end + 1.5);
        for bridge in bridges.chain([last..last]) {
            if bridge.start.min(last) - from > 4.0 {
                let first = self.indices.len();
                let range = from..bridge.start.min(last);
                self.wall(network, index, range, 0.0, &BARRIER);
                self.part(first, 1500.0);
            }
            from = from.max(bridge.end);
        }
    }

    /// A bridge: its deck with parapets, a girder below it, and the pillars it
    /// stands on.
    fn bridge(
        &mut self,
        network: &Network,
        index: usize,
        range: Range<f32>,
        ground: &HeightField,
        sea: Option<f32>,
    ) {
        const LONGEST: f32 = 120.0;
        let way = &network.ways[index];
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
        // A short one is a slab with low beams, which leaves room for the water.
        let short = !highway && range.end - range.start < 48.0;
        let thick = if highway || short { 0.45 } else { 0.8 };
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
            // The side that is missing is its bottom.
            let mut points = vec![
                vec2(rim, edge),
                vec2(rim, edge + 1.0),
                vec2(half + 0.33, edge + 1.0),
                vec2(half + 0.2, edge + 0.32),
                vec2(half + 0.02, edge),
            ];
            if sign < 0.0 {
                points.reverse();
                for point in &mut points {
                    point.x = -point.x;
                }
            }
            let stuff = if highway { material::PALE } else { material::CONCRETE };
            points.into_iter().map(|it| (it, stuff)).collect::<Vec<_>>()
        };
        // Beams side by side under a highway, and a box under other roads.
        let girder = if highway { half - 0.9 } else { 0.62 * half };
        let narrow = if highway { 1.0 } else { 0.8 };
        let below = edge - thick;
        let depth = match (highway, short) {
            (true, _) => 1.55,
            (_, true) => 0.6,
            _ => 1.2,
        };
        let beam = [
            (vec2(-girder, below), material::CONCRETE),
            (vec2(-girder * narrow, below - depth), material::CONCRETE),
            (vec2(girder * narrow, below - depth), material::CONCRETE),
            (vec2(girder, below), material::CONCRETE),
        ];
        // An end may lie on another bridge, as that of a ramp does.
        let joins = |along: f32| {
            let at = way.course.at(along);
            [0.0, 0.5, -0.5].iter().any(|share| {
                let place = at.place + at.right() * share * half;
                let other = network.at_level(place, at.height, index);
                other.is_some_and(|near| near.bridge && near.edge < -1.0)
            })
        };

        let mut from = range.start;
        while from < range.end - 0.5 {
            let to = (from + LONGEST).min(range.end);
            let first = self.indices.len();
            let stations = frames(way, from..to);
            self.sweep(&stations, &slab, true);
            for side in [1.0, -1.0] {
                let aside = side * (half + 0.3);
                self.wall(network, index, from..to, aside, &parapet(side));
            }
            self.sweep(&stations, &beam, false);
            if highway && half >= Road::TWO_WAY {
                self.wall(network, index, from..to, 0.0, &BARRIER);
            }
            self.part(first, 6000.0);
            from = to;
        }

        // Pillars as far apart as a span of the bridge, and a wall at each end.
        let first = self.indices.len();
        let long = range.end - range.start;
        // The ramps of a highway stand on many slender ones.
        let usual = match highway {
            true if half < Road::TWO_WAY => 11.0,
            true => 20.0,
            false => 26.0,
        };
        let spans = (long / usual).round().max(1.0);
        let span = long / spans;
        for number in 0..=spans as usize {
            let along = range.start + number as f32 * span;
            let end = number == 0 || number == spans as usize;
            if end && joins(along) {
                continue;
            }
            if highway && !end {
                self.pier(network, index, (along, span), below - depth, girder, ground, sea);
                continue;
            }
            let at = way.course.at(along);
            let ahead = vec3(at.ahead.x, 0.0, at.ahead.y);
            let deck = at.height + below - depth;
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
            let low = ground.height(place.x, place.z) - 1.5;
            let tall = deck - 1.3 - low;
            if tall > 0.5 {
                let size = vec3(1.1 * girder, tall, 0.9);
                self.block(place + Vec3::Y * (low + 0.5 * tall), ahead, size, along);
            }
        }
        self.part(first, 6000.0);
    }

    /// A pier of a highway: a round column under each carriageway, with a head
    /// that spreads out below the beams. It moves aside where another road
    /// passes below. `drop` is how far the beams reach below the road.
    #[allow(clippy::too_many_arguments)]
    fn pier(
        &mut self,
        network: &Network,
        index: usize,
        (wanted, span): (f32, f32),
        drop: f32,
        girder: f32,
        ground: &HeightField,
        sea: Option<f32>,
    ) {
        const HEAD: f32 = 1.45;
        const RADIUS: f32 = 0.85;
        let way = &network.ways[index];
        // Each carriageway has a column of its own.
        let (columns, wide): (&[f32], f32) = if way.half < Road::TWO_WAY {
            (&[0.0], girder + 0.25)
        } else {
            (&[-1.0, 1.0], 0.5 * girder)
        };
        let middle = 0.5 * girder + 0.1;
        let free = |along: f32| {
            let at = way.course.at(along);
            columns.iter().all(|side| {
                let foot = at.place + at.right() * side * middle;
                let below = f32::MIN..at.height - STOREY;
                network.room(foot, below) > RADIUS + 1.1
            })
        };
        let steps = (0..=(0.8 * span) as usize * 2).map(|step| step as f32 * 0.5);
        let shifts = steps.flat_map(|step| [step, -step]);
        let mut places = shifts.map(|shift| (wanted + shift).clamp(0.0, way.course.length));
        let Some(along) = places.find(|&along| free(along)) else {
            return;
        };
        let at = way.course.at(along);
        let ahead = vec3(at.ahead.x, 0.0, at.ahead.y);
        let right = vec3(-ahead.z, 0.0, ahead.x);
        let top = at.height + drop;
        for side in columns {
            let foot = vec3(at.place.x, 0.0, at.place.y) + right * side * middle;
            let outline = [
                vec2(-wide, 0.0),
                vec2(-wide, -0.6),
                vec2(-1.05, -HEAD),
                vec2(1.05, -HEAD),
                vec2(wide, -0.6),
                vec2(wide, 0.0),
            ];
            self.slab(foot + Vec3::Y * top, right, &outline, 1.7, along);
            let low = ground.height(foot.x, foot.z) - 1.5;
            let tall = top - HEAD - low;
            if tall < 0.3 {
                continue;
            }
            self.column(foot + Vec3::Y * low, tall, [RADIUS; 2], material::PALE, along);
            // In the water it stands on a block that shows above the waves.
            if let Some(sea) = sea.filter(|sea| low < sea - 2.0) {
                let size = vec3(3.6, 1.5, 3.6);
                self.block(foot + Vec3::Y * (sea + 0.15), ahead, size, along);
            }
        }
    }

    /// A plate that stands across a road, `thick` metres along it. `outline` goes
    /// round it anticlockwise, seen in the direction of the road, as metres to
    /// the right and up, and has to be convex.
    fn slab(&mut self, at: Vec3, right: Vec3, outline: &[Vec2], thick: f32, along: f32) {
        let ahead = vec3(right.z, 0.0, -right.x);
        let place = |it: Vec2, side: f32| at + right * it.x + Vec3::Y * it.y + ahead * side * 0.5 * thick;
        for side in [-1.0, 1.0] {
            let corners: Vec<Corner> = outline
                .iter()
                .map(|&it| Corner {
                    position: place(it, side).to_array(),
                    material: material::PALE,
                    normal: (ahead * side).to_array(),
                    along,
                    across: 0.0,
                })
                .collect();
            let count = corners.len() as u32;
            let fan: Vec<[u32; 3]> = (1..count - 1).map(|it| [0, it, it + 1]).collect();
            self.add(&corners, &fan);
        }
        for (index, &a) in outline.iter().enumerate() {
            let b = outline[(index + 1) % outline.len()];
            let out = vec2(b.y - a.y, a.x - b.x).normalize_or_zero();
            let normal = right * out.x + Vec3::Y * out.y;
            let corners = [(a, -1.0), (b, -1.0), (a, 1.0), (b, 1.0)].map(|(it, side)| Corner {
                position: place(it, side).to_array(),
                material: material::PALE,
                normal: normal.to_array(),
                along,
                across: 0.0,
            });
            self.add(&corners, &[[0, 1, 2], [1, 3, 2]]);
        }
    }

    /// A round column without its ends, that may get thinner towards its top.
    fn column(&mut self, foot: Vec3, tall: f32, radii: [f32; 2], stuff: u32, along: f32) {
        const SIDES: u32 = 12;
        let corners: Vec<Corner> = (0..=SIDES)
            .flat_map(|side| {
                let way = Vec2::from_angle(side as f32 / SIDES as f32 * std::f32::consts::TAU);
                let out = vec3(way.x, 0.0, way.y);
                [0, 1].map(|end| Corner {
                    position: (foot + out * radii[end] + Vec3::Y * tall * end as f32).to_array(),
                    material: stuff,
                    normal: out.to_array(),
                    along,
                    across: 0.0,
                })
            })
            .collect();
        let triangles: Vec<[u32; 3]> = (0..SIDES)
            .flat_map(|side| {
                let (a, b, c, d) = (2 * side, 2 * side + 1, 2 * side + 2, 2 * side + 3);
                [[a, b, c], [b, d, c]]
            })
            .collect();
        self.add(&corners, &triangles);
    }

    /// The planted strip between the two directions of a road: earth inside a
    /// kerb that is painted black and white, round at both ends. What grows on
    /// it comes with the towns.
    fn boulevard(&mut self, network: &Network, index: usize) {
        const LONGEST: f32 = 120.0;
        const TURNS: usize = 8;
        let way = &network.ways[index];
        let half = way.median;
        // From its right edge to its middle.
        let mut outline = vec![
            (vec2(half, -0.05), material::KERB),
            (vec2(half, MEDIAN), material::KERB),
            (vec2(half - 0.17, MEDIAN), material::KERB),
            (vec2(half - 0.18, MEDIAN - 0.06), material::KERB),
            (vec2(0.0, MEDIAN), material::EARTH),
        ];
        let quarter = outline.clone();
        for index in (0..4).rev() {
            let stuff = if index == 3 { material::EARTH } else { material::KERB };
            outline.push((quarter[index].0 * vec2(-1.0, 1.0), stuff));
        }
        for run in network.islands(index) {
            let (first, last) = (run.start + half, run.end - half);
            let mut from = first;
            while from < last {
                let to = if last - from < 1.5 * LONGEST { last } else { from + LONGEST };
                let start = self.indices.len();
                let stations = frames(way, from..to);
                self.sweep(&stations, &outline, false);
                for (end, side) in [(first, -1.0), (last, 1.0)] {
                    if (from..=to).contains(&end) {
                        let at = frame_at(way, end);
                        let ahead = vec3(at.right.z, 0.0, -at.right.x) * side;
                        let round: Vec<Frame> = (0..=TURNS)
                            .map(|turn| {
                                let angle = turn as f32 / TURNS as f32 * std::f32::consts::PI;
                                Frame {
                                    place: at.place,
                                    right: at.right * angle.cos() + ahead * angle.sin(),
                                    along: end + side * angle * half,
                                }
                            })
                            .collect();
                        self.sweep(&round, &quarter, false);
                    }
                }
                self.part(start, 900.0);
                from = to;
            }
        }
    }

    /// Street lamps along a highway: with two arms on the barrier between its
    /// carriageways, or with one beside a ramp. Those of a boulevard stand on its
    /// planted middle.
    fn lamps(&mut self, network: &Network, index: usize) {
        const TALL: f32 = 8.6;
        let way = &network.ways[index];
        let first = self.indices.len();
        for along in median_lamps(network, index) {
            let at = way.course.at(along);
            let right = vec3(at.right().x, 0.0, at.right().y);
            let foot = vec3(at.place.x, at.height + MEDIAN - 0.05, at.place.y);
            self.column(foot, TALL, [0.10, 0.055], material::STEEL, along);
            for side in [-1.0, 1.0] {
                self.arm(foot + Vec3::Y * TALL, right * side, along);
            }
        }
        self.part(first, 1100.0);
        if way.kind != RoadKind::Highway || way.river {
            return;
        }
        let ramp = way.half < Road::TWO_WAY;
        let first = self.indices.len();
        let mut along = LAMPS.start;
        while along < way.course.length - 10.0 {
            let at = way.course.at(along);
            let right = vec3(at.right().x, 0.0, at.right().y);
            // Beside a ramp it stands where no other road is in the way.
            let sides: &[f32] = if ramp { &[1.0, -1.0] } else { &[0.0] };
            let side = sides.iter().copied().find(|side| {
                let foot = at.place + at.right() * side * (way.half + 0.42);
                let other = network.at_level(foot, at.height, index);
                let beside = !ramp || other.is_none_or(|near| near.edge > 0.7);
                let above = at.height + STOREY..f32::MAX;
                beside && network.room(foot, above) > 3.0
            });
            if let Some(side) = side {
                let rise = if ramp { 0.9 } else { 0.8 };
                let middle = vec3(at.place.x, at.height + rise, at.place.y);
                let foot = middle + right * side * (way.half + 0.42);
                self.column(foot, TALL, [0.11, 0.06], material::STEEL, along);
                let arms: &[f32] = if ramp { &[-side][..] } else { &[-1.0, 1.0] };
                for &arm in arms {
                    self.arm(foot + Vec3::Y * TALL, right * arm, along);
                }
            }
            along += LAMPS.end;
        }
        self.part(first, 1100.0);
    }

    /// The arm of a street lamp with its light, reaching out from the top of the pole.
    fn arm(&mut self, top: Vec3, out: Vec3, along: f32) {
        let side = vec3(-out.z, 0.0, out.x);
        let tip = top + out * 1.9 + Vec3::Y * 0.28;
        let mut bar = |from: Vec3, to: Vec3, wide: f32, tall: f32, stuff: u32, under: u32| {
            let corner = |end: Vec3, x: f32, y: f32| end + side * x * wide + Vec3::Y * y * tall;
            let ring = [(-0.5, 0.5), (0.5, 0.5), (0.5, -0.5), (-0.5, -0.5)];
            for face in 0..4 {
                let ((ax, ay), (bx, by)) = (ring[face], ring[(face + 1) % 4]);
                let normal = side * (ax + bx) * 0.7 + Vec3::Y * (ay + by) * 0.7;
                let corners = [(from, ax, ay), (from, bx, by), (to, ax, ay), (to, bx, by)].map(
                    |(end, x, y)| Corner {
                        position: corner(end, x, y).to_array(),
                        material: if face == 2 { under } else { stuff },
                        normal: normal.normalize_or(Vec3::Y).to_array(),
                        along,
                        across: 0.0,
                    },
                );
                self.add(&corners, &[[0, 1, 2], [1, 3, 2]]);
            }
        };
        bar(top - Vec3::Y * 0.05, tip, 0.07, 0.07, material::STEEL, material::STEEL);
        bar(tip - out * 0.15, tip + out * 0.55, 0.24, 0.10, material::STEEL, material::LAMP);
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
            .filter(|way| way.pavement != Pavement::None);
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
            (!near.bridge).then_some((near.edge, near.way, near.along))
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
                let [Some(mut a), Some(mut b)] = ends else { continue };
                let Some(middle) = edge(0.5 * (a.0 + b.0)) else {
                    continue;
                };
                // Between two roads the metres of one of them count for all of it.
                if a.3 != b.3 {
                    let long = 0.5 * a.0.distance(b.0);
                    let known = if a.3 == middle.1 { a.2 } else { b.2 };
                    let sign = if middle.2 >= known { 1.0 } else { -1.0 };
                    let (first, second) = if a.3 == middle.1 { (-long, long) } else { (long, -long) };
                    (a.2, b.2) = (middle.2 + sign * first, middle.2 + sign * second);
                }
                let pavement = |way: usize| network.ways[way].pavement;
                if pavement(middle.1) != Pavement::None {
                    // It slopes down to where there is none.
                    let high = [a, b].map(|end| pavement(end.3).kerb());
                    self.kerb(ground, [a, b].map(|end| (end.0, end.1, end.2)), high, pavement(middle.1));
                }
            }
        }
    }

    /// A short piece of kerb and pavement between two places on the outline,
    /// each with the way out of the road, how far along the road it is, and how
    /// high the kerb is there.
    fn kerb(
        &mut self,
        ground: &HeightField,
        ends: [(Vec2, Vec2, f32); 2],
        [mut high, mut other]: [f32; 2],
        pavement: Pavement,
    ) {
        let (stone, wide, walk) = match pavement {
            Pavement::Bricks => (material::EDGE, 0.12, material::BRICKS),
            Pavement::Patterned => (material::EDGE, 0.15, material::ORNATE),
            _ => (material::KERB, 0.18, material::PAVING),
        };
        let outline = |high: f32| {
            [
                (vec2(PAVEMENT, -0.35), material::CONCRETE),
                (vec2(PAVEMENT, high + 0.03), material::CONCRETE),
                (vec2(wide, high), walk),
                (vec2(0.0, high), stone),
                (vec2(0.0, -0.04), stone),
            ]
        };
        // The outline is found in no particular direction. Seen along the kerb,
        // the road has to lie on the left.
        let [mut a, mut b] = ends;
        if right_of(b.0 - a.0).dot(a.1 + b.1) < 0.0 {
            (a, b) = (b, a);
            (high, other) = (other, high);
        }
        let stations = [a, b].map(|(place, out, along)| Frame {
            place: vec3(place.x, ground.height(place.x, place.y), place.y),
            right: vec3(out.x, 0.0, out.y),
            along,
        });
        self.loft(&stations, &[&outline(high), &outline(other)], false);
    }
}

/// Where street lamps stand on the planted middle of a road, in metres from its
/// beginning.
pub fn median_lamps(network: &Network, index: usize) -> Vec<f32> {
    let way = &network.ways[index];
    let runs = network.islands(index);
    if runs.is_empty() {
        return Vec::new();
    }
    let free = |along: &f32| {
        let inside = runs.iter().any(|run| (run.start + 2.5..run.end - 2.5).contains(along));
        inside && {
            let at = way.course.at(*along);
            network.room(at.place, at.height + STOREY..f32::MAX) > 3.0
        }
    };
    let count = (way.course.length / LAMPS.end) as usize;
    let wanted = (0..=count).map(|number| LAMPS.start + number as f32 * LAMPS.end);
    // One that would stand in an opening moves to its edge.
    let near = |wanted: f32| (0..10).flat_map(move |step| [wanted + step as f32, wanted - step as f32]);
    wanted.filter_map(|wanted| near(wanted).find(free)).collect()
}

/// The water in the pool below a waterfall stands this high.
pub fn pool_level(fall: &PackedFall) -> f32 {
    fall.top - fall.height + 0.6
}

/// The cross-section of the barrier between the carriageways of a highway. The
/// side that is missing is its bottom.
const BARRIER: [(Vec2, u32); 6] = [
    (vec2(0.34, 0.0), material::PALE),
    (vec2(0.13, 0.30), material::PALE),
    (vec2(0.09, 0.86), material::PALE),
    (vec2(-0.09, 0.86), material::PALE),
    (vec2(-0.13, 0.30), material::PALE),
    (vec2(-0.34, 0.0), material::PALE),
];

/// How far from its beginning a highway has its first street lamp, and how far
/// apart they stand, in metres.
pub const LAMPS: Range<f32> = 26.0..36.0;

/// A place along a road with the way to its right.
struct Frame {
    place: Vec3,
    right: Vec3,
    along: f32,
}

fn frame_at(way: &Way, along: f32) -> Frame {
    let at = way.course.at(along);
    let right = right_of(at.ahead);
    Frame {
        place: vec3(at.place.x, at.height, at.place.y),
        right: vec3(right.x, 0.0, right.y),
        along,
    }
}

/// Places along a road, evenly spaced and at most `step` apart.
fn frames_every(way: &Way, range: Range<f32>, step: f32) -> Vec<Frame> {
    let long = range.end - range.start;
    let count = (long / step).ceil().max(1.0) as usize;
    (0..=count)
        .map(|index| frame_at(way, range.start + long * index as f32 / count as f32))
        .collect()
}

/// Places along a road, closer together in bends.
fn frames(way: &Way, range: Range<f32>) -> Vec<Frame> {
    let mut stations = Vec::new();
    let mut along = range.start;
    loop {
        stations.push(frame_at(way, along));
        if along >= range.end {
            return stations;
        }
        let (at, ahead) = (way.course.at(along), way.course.at(along + 1.0));
        let turn = at.ahead.angle_to(ahead.ahead).abs();
        let step = (0.05 / turn.max(1e-4)).clamp(1.0, 12.0);
        along = (along + step).min(range.end);
    }
}

/// Moves a place onto the outline of the roads, and tells which way leads out
/// of them there, how far along the road it lies, and which road that is.
fn onto_outline(
    edge: &dyn Fn(Vec2) -> Option<(f32, usize, f32)>,
    mut at: Vec2,
) -> Option<(Vec2, Vec2, f32, usize)> {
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
    let (_, way, along) = edge(at)?;
    Some((at, out, along, way))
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
        let mut roads = [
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
        for road in &mut roads {
            road.pavement = Some(Pavement::Blocks);
        }
        let high = Pavement::Blocks.kerb();
        let network = Network::new(&roads, 1024.0);
        let level = HeightField::level(1024.0, 1025);
        let made = Structures::new(&network, &level, None);
        assert!(!made.parts.is_empty() && made.indices.len().is_multiple_of(3));
        let tops: Vec<Vec2> = made
            .corners
            .iter()
            .filter(|it| it.material == material::KERB && it.position[1] == high)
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
        // One walks on top of it, and its face looks at the road.
        for it in made.corners.iter().filter(|it| it.material == material::PAVING) {
            assert!(it.normal[1] > 0.9, "{:?}", it.normal);
        }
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
    fn planted_middles_open_for_streets_but_not_for_alleys() {
        let avenue = Road {
            width: 16.0,
            median: 2.4,
            ..road(1, RoadKind::Street, &[(-200.0, 0.0, 0.0, false), (200.0, 0.0, 0.0, false)])
        };
        let street = road(2, RoadKind::Street, &[(0.0, -100.0, 0.0, false), (0.0, 100.0, 0.0, false)]);
        let alley = road(3, RoadKind::Lane, &[(120.0, 0.0, 0.0, false), (120.0, 90.0, 0.0, false)]);
        let network = Network::new(&[avenue, street, alley], 1024.0);
        let runs = network.islands(0);
        // It lies on both sides of the street, and passes the alley.
        assert_eq!(runs.len(), 2, "{runs:?}");
        let at = |x: f32| runs.iter().any(|run| run.contains(&(x + 200.0)));
        assert!(!at(0.0) && !at(6.0) && at(30.0) && at(-30.0) && at(120.0));
        assert!(network.islands(1).is_empty() && network.islands(2).is_empty());
        let lamps = median_lamps(&network, 0);
        assert!((8..=11).contains(&lamps.len()), "{lamps:?}");
        assert!(lamps.iter().all(|it| at(it - 200.0)));
        // The kerb stands around all of it, also at its ends.
        let made = Structures::new(&network, &HeightField::level(1024.0, 1025), None);
        let earth = made.corners.iter().filter(|it| it.material == material::EARTH);
        let widest = earth.fold(0.0_f32, |wide, it| wide.max(it.position[2].abs()));
        assert!(widest < 1.2 && widest > 0.9, "{widest}");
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
        let made = Structures::new(&network, &valley, None);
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
