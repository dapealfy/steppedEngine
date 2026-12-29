//! Works out everything that follows from where the roads of a scene run: which
//! of them lie near any place, where they meet, and what is painted on them.
//! The terrain, the renderer and the tools all ask the same network, and the
//! shaders read the same numbers (see pieces.wgsl).

use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, vec2};

use crate::signals::{self, Approach, Signal};
use crate::structures::pool_level;
use crate::{
    BuildingKind, Course, Id, Lines, Pavement, Piece, River, Road, RoadKind, Scene, Station, Surface, Trees, Waterfall,
};

/// One piece of a road for the GPU. Matches `Piece` in pieces.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct PackedPiece {
    pub start: [f32; 2],
    pub ahead: [f32; 2],
    pub bend: f32,
    pub length: f32,
    /// Metres from the beginning of the road.
    pub from: f32,
    /// Half its width at its start.
    pub half: f32,
    pub heights: [f32; 2],
    pub grades: [f32; 2],
    /// Which road it belongs to, counted from 0.
    pub way: u32,
    pub flags: u32,
    /// Where the marks of its road begin.
    pub marks: u32,
    pub wear: f32,
    /// How much half its width grows with every metre.
    pub widen: f32,
    /// Half the width of the planted strip in its middle.
    pub median: f32,
}

impl PackedPiece {
    /// The road begins or ends here, and does not go on in another piece or in
    /// another road.
    pub const FIRST: u32 = 4;
    pub const LAST: u32 = 8;
    pub const BRIDGE: u32 = 16;
    /// A bridge and the ground meet at its start or at its end.
    pub const AFTER_BRIDGE: u32 = 32;
    pub const BEFORE_BRIDGE: u32 = 64;
    /// Water, not a road. Its heights are those of the water, and `wear` is its depth.
    pub const RIVER: u32 = 128;
    /// From this bit on, two bits for the kind of its pavement.
    pub const PAVEMENT: u32 = 8;
    /// It is made of paving blocks instead of asphalt.
    pub const BLOCKS: u32 = 1024;
    /// Somebody looks after its pavement.
    pub const CARED: u32 = 2048;
    /// It is a path between houses. With `BLOCKS` it is made of those, with
    /// `BARE_EARTH` of nothing at all, and else of concrete.
    pub const PATH: u32 = 4096;
    pub const BARE_EARTH: u32 = 8192;
    /// In a tunnel: it has no say about the ground, which lies above it.
    pub const TUNNEL: u32 = 16384;
    /// All of its lanes lead the same way, from its start to its end.
    pub const ONE_WAY: u32 = 32768;

    /// Half its width, so many metres from its start.
    pub fn half_at(&self, along: f32) -> f32 {
        self.half + self.widen * along.clamp(0.0, self.length)
    }
}

/// A waterfall for the GPU. Matches `Fall` in pieces.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct PackedFall {
    pub lip: [f32; 2],
    pub ahead: [f32; 2],
    pub top: f32,
    pub height: f32,
    pub width: f32,
    pub flow: f32,
    pub turbulence: f32,
    /// The radius of the pool at its foot.
    pub pool: f32,
    /// How far from the lip the water lands.
    pub reach: f32,
    pub seed: u32,
}

impl PackedFall {
    pub fn new(fall: &Waterfall) -> Self {
        let (_, pool) = fall.pool();
        Self {
            lip: fall.lip.to_array(),
            ahead: fall.ahead().to_array(),
            top: fall.top,
            height: fall.height,
            width: fall.width,
            flow: fall.flow,
            turbulence: fall.turbulence,
            pool,
            reach: fall.reach(),
            seed: fall.id.0,
        }
    }

    /// Where the middle of its pool is.
    pub fn pool_middle(&self) -> Vec2 {
        Vec2::from(self.lip) + Vec2::from(self.ahead) * (self.reach + 0.45 * self.pool)
    }

    /// How far around its lip it changes the ground.
    pub fn radius(&self) -> f32 {
        self.reach + 2.5 * self.pool + 0.5 * self.height + 20.0
    }
}

/// What is painted on one metre of a road, as bits.
pub mod mark {
    /// Broken line in the middle.
    pub const DASHED: u32 = 1;
    pub const SOLID: u32 = 2;
    pub const ZEBRA: u32 = 4;
    /// Where traffic that follows the road stops, and where oncoming traffic does.
    pub const STOP: u32 = 8;
    pub const STOP_BACK: u32 = 16;
    /// Inside a junction.
    pub const JUNCTION: u32 = 32;
    /// Beside its planted middle.
    pub const ISLAND: u32 = 64;
}

/// What a path is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Footing {
    Concrete,
    /// Paving blocks.
    Blocks,
    /// Trodden earth.
    Earth,
}

/// A narrow way between houses, for people on foot and on motorbikes. It lies on
/// the ground as it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Pathway {
    /// Places with the height of the ground there.
    pub points: Vec<(Vec2, f32)>,
    /// Half its width, in metres.
    pub half: f32,
    pub footing: Footing,
    /// From 0 for a new one to 1 for one that is falling apart.
    pub wear: f32,
}

/// Where a road goes on in a wider one, it widens towards that end.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Taper {
    /// Half the width that it has at the very end.
    pub half: f32,
    /// Over so many metres it gets there, or 0 if its width stays the same.
    pub over: f32,
}

/// A road of the network.
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    pub id: Id,
    pub kind: RoadKind,
    pub half: f32,
    /// At its beginning and at its end.
    pub tapers: [Taper; 2],
    /// Where its middle runs. Where its end meets that of another road it leads
    /// into that through a bend, so it is not quite the course of the road alone.
    pub course: Course,
    /// Its pieces and its marks among those of all roads.
    pub pieces: Range<usize>,
    pub marks: Range<usize>,
    /// The stretches on pillars, in metres from its beginning.
    pub bridges: Vec<Range<f32>>,
    /// The stretches in tunnels, in metres from its beginning.
    pub tunnels: Vec<Range<f32>>,
    /// Water, not a road.
    pub river: bool,
    /// A path between houses, see [`Network::with_paths`].
    pub path: bool,
    /// Poles and cables beside it.
    pub lines: Lines,
    pub pavement: Pavement,
    pub surface: Surface,
    /// Half the width of the planted strip in its middle, or 0.
    pub median: f32,
    /// What grows on both sides of it.
    pub trees: Trees,
    /// How broken its pavement is, from 0 to 1. Main roads and the finest streets
    /// are looked after.
    pub damage: f32,
    /// All of its lanes lead from its start to its end.
    pub one_way: bool,
}

impl Way {
    /// How high the kerb beside it stands, in metres.
    pub fn kerb(&self) -> f32 {
        match self.pavement {
            Pavement::None => 0.0,
            // Side streets have a high one, or had it once.
            _ if self.damage > 0.0 => 0.13,
            pavement => pavement.kerb(),
        }
    }

    /// Half its width, so many metres from its beginning.
    pub fn half_at(&self, along: f32) -> f32 {
        let ends = [along, self.course.length - along];
        let wide = self.tapers.iter().zip(ends).map(|(taper, away)| {
            let near = (1.0 - away / taper.over.max(1e-3)).clamp(0.0, 1.0);
            self.half + (taper.half - self.half) * near
        });
        wide.fold(self.half, f32::max)
    }
}

/// Lists which pieces lie near each square of the world. It starts with one
/// number for each square: where its list begins, and how long it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tiles {
    /// Squares along each side of the world.
    pub across: usize,
    pub words: Vec<u32>,
}

impl Tiles {
    /// The list for a place in a world of a size, with squares of a size.
    fn at(&self, place: Vec2, size: f32, tile: f32) -> &[u32] {
        let cell = ((place + 0.5 * size) / tile).floor();
        let last = self.across as f32 - 1.0;
        if self.across == 0 || cell.min_element() < 0.0 || cell.max_element() > last {
            return &[];
        }
        let entry = self.words[cell.y as usize * self.across + cell.x as usize];
        let first = (entry & 0xff_ffff) as usize;
        &self.words[first..first + (entry >> 24) as usize]
    }
}

/// The closest place of one road.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Close {
    /// Metres to its edge, negative on it.
    pub edge: f32,
    pub way: usize,
    pub along: f32,
    /// How far to the right of its middle.
    pub across: f32,
    /// Before its beginning or behind its end.
    pub beyond: bool,
}

/// What the nearest roads have to say about a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near {
    /// Metres to the edge of the asphalt, negative on it. Corners are rounded
    /// where roads meet.
    pub edge: f32,
    /// The closest road, and the place on it.
    pub way: usize,
    pub along: f32,
    /// How far to the right of its middle the place lies.
    pub across: f32,
    pub station: Station,
    pub bridge: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Network {
    pub size: f32,
    pub ways: Vec<Way>,
    pub pieces: Vec<PackedPiece>,
    /// For looks and plants: everything within a few metres of a road.
    pub near: Tiles,
    /// For cutting and filling, which reaches much further.
    pub wide: Tiles,
    /// One number for each metre of every road. See [`mark`].
    pub marks: Vec<u32>,
    pub falls: Vec<PackedFall>,
    /// Where each road meets others, in order.
    junctions: Vec<Vec<Junction>>,
    /// The junctions with traffic lights.
    pub signals: Vec<Signal>,
}

/// Where the edges of two roads meet, they are joined by a circle, whose radius is
/// this at most. Narrow roads have smaller corners, see [`corner`].
pub const CORNER: f32 = 6.0;

/// Where people on foot cross a road, in metres before a junction.
pub(crate) const CROSSING: Range<usize> = CORNER as usize - 1..CORNER as usize + 2;

/// Roads whose heights differ by more than this pass above each other, in
/// metres. Matches lookup.wgsl.
pub const STOREY: f32 = 2.5;

impl Network {
    /// Side of the squares of `near` and `wide`, in metres.
    pub const NEAR_TILE: f32 = 8.0;
    pub const WIDE_TILE: f32 = 32.0;
    /// How far beyond the edge of a road each of them reaches.
    pub const NEAR_REACH: f32 = 9.0;
    pub const WIDE_REACH: f32 = 46.0;

    pub fn new(roads: &[Road], size: f32) -> Self {
        Self::with_water(roads, &[], &[], size)
    }

    /// Everything in a scene that shapes the ground besides its layers.
    pub fn of(scene: &Scene) -> Self {
        let mut network = Self::with_water(&scene.roads, &scene.rivers, &scene.waterfalls, scene.size);
        // Whoever arrives by air walks from the terminal over the boulevard in front of it.
        for airport in scene.buildings.iter().filter(|it| it.kind == BuildingKind::Airport) {
            network.let_cross(airport.place - airport.inward() * 0.5 * airport.depth);
        }
        network
    }

    /// Paints a wide crossing on the boulevard that passes a place, and opens its planted middle there.
    fn let_cross(&mut self, place: Vec2) {
        /// How far away it may be, and how much of the crossing lies before and behind its middle.
        const REACH: f32 = 30.0;
        const HALF: usize = 3;
        let boulevards = self.ways.iter().enumerate().filter(|(_, way)| way.median > 0.0 && !way.river);
        let near = boulevards.filter_map(|(index, way)| way.course.nearest(place).map(|(along, across)| (index, along, across.abs())));
        let Some((index, along, _)) = near.filter(|it| it.2 < REACH).min_by(|a, b| a.2.total_cmp(&b.2)) else { return };
        let (first, metres) = (self.ways[index].marks.start, self.ways[index].marks.len());
        let middle = along.round() as usize;
        if middle < 2 * HALF || middle + 2 * HALF > metres {
            return;
        }
        for mark in &mut self.marks[first + middle - HALF - 1..first + middle + HALF + 1] {
            *mark &= !(mark::DASHED | mark::SOLID);
        }
        for mark in &mut self.marks[first + middle - HALF..first + middle + HALF] {
            *mark |= mark::ZEBRA;
        }
        self.edge_islands(index);
    }

    pub fn with_water(roads: &[Road], rivers: &[River], falls: &[Waterfall], size: f32) -> Self {
        let mut network = Self {
            size,
            ..Self::default()
        };
        let mut shown: Vec<(&Road, Course)> = (roads.iter().filter(|road| road.visible))
            .map(|road| (road, road.course()))
            .filter(|(_, course)| course.length >= 0.5)
            .collect();
        let joints = joints(&mut shown);
        let tapers = tapers(&shown);
        for (((road, course), tapers), joints) in shown.into_iter().zip(tapers).zip(joints) {
            network.add(road, course, tapers, joints);
        }
        for river in rivers.iter().filter(|river| river.visible) {
            network.add_river(river);
        }
        let shown = falls.iter().filter(|fall| fall.visible);
        network.falls = shown.map(PackedFall::new).collect();
        let halves = |piece: &PackedPiece| piece.half.max(piece.half_at(piece.length));
        network.near = network.tiles(Self::NEAR_TILE, &Self::near_reach);
        network.wide = network.tiles(Self::WIDE_TILE, &|it| halves(it) + Self::WIDE_REACH);
        network.junctions = (0..network.ways.len()).map(|index| network.meetings(index)).collect();
        network.signals = signals::signals(&network);
        network.paint();
        network
    }

    pub fn is_empty(&self) -> bool {
        self.ways.is_empty() && self.falls.is_empty()
    }

    /// The same network with paths between houses, for everything that only needs
    /// to know what lies on the ground: they do not shape it, and roads take no
    /// notice of them.
    pub fn with_paths(&self, paths: &[Pathway]) -> Self {
        let mut network = self.clone();
        for path in paths {
            let course = Course::through(&path.points);
            if course.length < 0.5 {
                continue;
            }
            let first = network.pieces.len();
            let marks = network.marks.len();
            let last = course.pieces.len() - 1;
            for (index, piece) in course.pieces.iter().enumerate() {
                let mut flags = RoadKind::Lane as u32 | PackedPiece::PATH;
                for (bit, here) in [
                    (PackedPiece::FIRST, index == 0),
                    (PackedPiece::LAST, index == last),
                    (PackedPiece::BLOCKS, path.footing == Footing::Blocks),
                    (PackedPiece::BARE_EARTH, path.footing == Footing::Earth),
                ] {
                    flags |= if here { bit } else { 0 };
                }
                network.pieces.push(PackedPiece {
                    start: piece.start.to_array(),
                    ahead: piece.ahead.to_array(),
                    bend: piece.bend,
                    length: piece.length,
                    from: piece.from,
                    half: path.half,
                    heights: piece.heights,
                    grades: piece.grades,
                    way: network.ways.len() as u32,
                    flags,
                    marks: marks as u32,
                    wear: path.wear,
                    widen: 0.0,
                    median: 0.0,
                });
            }
            network.marks.resize(marks + course.length.ceil() as usize + 1, 0);
            network.ways.push(Way {
                id: Id::default(),
                kind: RoadKind::Lane,
                half: path.half,
                tapers: Default::default(),
                pieces: first..first + course.pieces.len(),
                marks: marks..network.marks.len(),
                course,
                bridges: Vec::new(),
                tunnels: Vec::new(),
                river: false,
                path: true,
                lines: Lines::None,
                pavement: Pavement::None,
                surface: Surface::Asphalt,
                median: 0.0,
                trees: Trees::None,
                damage: 0.0,
                one_way: false,
            });
        }
        network.near = network.tiles(Self::NEAR_TILE, &Self::near_reach);
        network
    }

    fn near_reach(piece: &PackedPiece) -> f32 {
        // Paths hardly change what is beside them, and have small corners.
        let beside = if piece.flags & PackedPiece::PATH != 0 { 2.3 } else { Self::NEAR_REACH };
        piece.half.max(piece.half_at(piece.length)) + beside
    }

    fn add(&mut self, road: &Road, mut course: Course, tapers: [Taper; 2], joints: [bool; 2]) {
        let half = 0.5 * road.width;
        // The ramps of a highway are painted for one direction, and nobody drives against it.
        let one_way = road.one_way || (road.kind == RoadKind::Highway && half < Road::TWO_WAY);
        let [first, last] = tapers;
        course.cut(first.over);
        course.cut(course.length - last.over);
        let on_bridge = |piece: &Piece| road.points[piece.span].bridge;
        let in_tunnel = |piece: &Piece| road.points[piece.span].tunnel;
        let stretches = |chosen: &dyn Fn(&Piece) -> bool| {
            let mut found: Vec<Range<f32>> = Vec::new();
            for piece in course.pieces.iter().filter(|piece| chosen(piece)) {
                let end = piece.from + piece.length;
                match found.last_mut() {
                    Some(last) if piece.from - last.end < 0.01 => last.end = end,
                    _ => found.push(piece.from..end),
                }
            }
            found
        };
        let bridges = stretches(&on_bridge);
        let tunnels = stretches(&|piece: &Piece| in_tunnel(piece) && !on_bridge(piece));
        let first = self.pieces.len();
        let marks = self.marks.len();
        let last = course.pieces.len() - 1;
        let metres = course.length.ceil() as usize + 1;
        let cared = road.kind == RoadKind::Main
            || road.width > 10.0
            || road.middle() > 0.0
            || road.pavement() == Pavement::Patterned;
        let way = Way {
            id: road.id,
            kind: road.kind,
            half,
            tapers,
            pieces: first..first + course.pieces.len(),
            marks: marks..marks + metres,
            course,
            bridges,
            tunnels,
            river: false,
            path: false,
            lines: road.lines,
            pavement: road.pavement(),
            surface: road.surface,
            median: 0.5 * road.middle(),
            trees: road.trees(),
            damage: if cared { 0.0 } else { (1.25 * road.wear).min(1.0) },
            one_way,
        };
        for (index, piece) in way.course.pieces.iter().enumerate() {
            let course = &way.course;
            let (from, to) = (way.half_at(piece.from), way.half_at(piece.from + piece.length));
            let mut flags = road.kind as u32 | (way.pavement as u32) << PackedPiece::PAVEMENT;
            if way.surface == Surface::Blocks {
                flags |= PackedPiece::BLOCKS;
            }
            if way.damage <= 0.0 {
                flags |= PackedPiece::CARED;
            }
            if one_way {
                flags |= PackedPiece::ONE_WAY;
            }
            if in_tunnel(piece) && !on_bridge(piece) {
                flags |= PackedPiece::TUNNEL;
            }
            let bridge = on_bridge(piece);
            let beside = |other: usize| bridge != on_bridge(&course.pieces[other]);
            for (bit, here) in [
                (PackedPiece::FIRST, index == 0 && !joints[0]),
                (PackedPiece::LAST, index == last && !joints[1]),
                (PackedPiece::BRIDGE, bridge),
                (PackedPiece::AFTER_BRIDGE, index > 0 && beside(index - 1)),
                (
                    PackedPiece::BEFORE_BRIDGE,
                    index < last && beside(index + 1),
                ),
            ] {
                flags |= if here { bit } else { 0 };
            }
            self.pieces.push(PackedPiece {
                start: piece.start.to_array(),
                ahead: piece.ahead.to_array(),
                bend: piece.bend,
                length: piece.length,
                from: piece.from,
                half: from,
                heights: piece.heights,
                grades: piece.grades,
                way: self.ways.len() as u32,
                flags,
                marks: marks as u32,
                wear: road.wear,
                widen: (to - from) / piece.length,
                median: way.median,
            });
        }
        self.marks.resize(marks + metres, 0);
        self.ways.push(way);
    }

    fn add_river(&mut self, river: &River) {
        let course = river.course();
        if course.length < 0.5 {
            return;
        }
        let first = self.pieces.len();
        let last = course.pieces.len() - 1;
        for (index, piece) in course.pieces.iter().enumerate() {
            let middle = piece.from + 0.5 * piece.length;
            let mut flags = PackedPiece::RIVER;
            flags |= if index == 0 { PackedPiece::FIRST } else { 0 };
            flags |= if index == last { PackedPiece::LAST } else { 0 };
            self.pieces.push(PackedPiece {
                start: piece.start.to_array(),
                ahead: piece.ahead.to_array(),
                bend: piece.bend,
                length: piece.length,
                from: piece.from,
                half: 0.5 * river.width_at(middle, course.length),
                heights: piece.heights,
                grades: piece.grades,
                way: self.ways.len() as u32,
                flags,
                marks: self.marks.len() as u32,
                wear: river.depth,
                widen: 0.0,
                median: 0.0,
            });
        }
        self.marks.push(0);
        self.ways.push(Way {
            id: river.id,
            kind: RoadKind::Lane,
            half: 0.5 * river.widths[0].max(river.widths[1]),
            tapers: Default::default(),
            course,
            pieces: first..self.pieces.len(),
            marks: self.marks.len() - 1..self.marks.len(),
            bridges: Vec::new(),
            tunnels: Vec::new(),
            river: true,
            path: false,
            lines: Lines::None,
            pavement: Pavement::None,
            surface: Surface::Asphalt,
            median: 0.0,
            trees: Trees::None,
            damage: 0.0,
            one_way: false,
        });
    }

    /// The water of a river at a place: its height, and how far inside it the
    /// place lies.
    pub fn river_at(&self, place: Vec2) -> Option<(f32, f32)> {
        self.stream_at(place).map(|(station, inside)| (station.height, inside))
    }

    /// The same, with the way it flows there.
    pub fn stream_at(&self, place: Vec2) -> Option<(Station, f32)> {
        let mut best: Option<(Station, f32)> = None;
        for &index in self.around(place) {
            let packed = &self.pieces[index as usize];
            if packed.flags & PackedPiece::RIVER == 0 {
                continue;
            }
            let way = &self.ways[packed.way as usize];
            let piece = &way.course.pieces[index as usize - way.pieces.start];
            let Some(Reach { edge, along, .. }) = reach(piece, packed, place) else {
                continue;
            };
            if edge < best.map_or(0.5, |it| -it.1) {
                best = Some((piece.at(along), -edge));
            }
        }
        best
    }

    /// How high the water stands in the pool below a waterfall, at a place in it.
    pub fn pool_at(&self, place: Vec2) -> Option<f32> {
        self.falls.iter().find(|fall| place.distance(fall.pool_middle()) < fall.pool).map(pool_level)
    }

    /// How high the ground may be at a place because of the rivers around it:
    /// their banks rise from the water. Matches `river_bounds` in roads.wgsl.
    pub fn bank(&self, place: Vec2) -> Option<f32> {
        let mut lowest: Option<f32> = None;
        for &index in self.wide.at(place, self.size, Self::WIDE_TILE) {
            let packed = &self.pieces[index as usize];
            if packed.flags & PackedPiece::RIVER == 0 {
                continue;
            }
            let way = &self.ways[packed.way as usize];
            let piece = &way.course.pieces[index as usize - way.pieces.start];
            let Some(Reach { edge, along, .. }) = reach(piece, packed, place) else {
                continue;
            };
            let away = edge.max(0.0);
            let surface = piece.at(along).height;
            let most = surface + 0.25 + 0.7 * away + 0.03 * away * away;
            let most = if edge < 0.0 { surface - 0.3 } else { most };
            lowest = Some(lowest.map_or(most, |it| it.min(most)));
        }
        lowest
    }

    /// Whether a river flows within so many metres of a place, up to
    /// [`Self::NEAR_REACH`].
    pub fn river_within(&self, place: Vec2, metres: f32) -> bool {
        self.around(place).iter().any(|&index| {
            let packed = &self.pieces[index as usize];
            if packed.flags & PackedPiece::RIVER == 0 {
                return false;
            }
            let way = &self.ways[packed.way as usize];
            let piece = &way.course.pieces[index as usize - way.pieces.start];
            reach(piece, packed, place).is_some_and(|it| it.edge < metres)
        })
    }

    /// Sorts the pieces into squares, by how far around themselves they matter.
    fn tiles(&self, tile: f32, reach: &dyn Fn(&PackedPiece) -> f32) -> Tiles {
        let across = (self.size / tile).round().max(1.0) as usize;
        let mut found: Vec<(u32, u32)> = Vec::new();
        let corner = -0.5 * self.size;
        let last = across as i64 - 1;
        let cell = |metres: f32| ((metres - corner) / tile).floor() as i64;
        for way in &self.ways {
            for (piece, index) in way.course.pieces.iter().zip(way.pieces.clone()) {
                let reach = reach(&self.pieces[index]);
                // Bends are looked at as a few straight lines.
                let parts = ((piece.bend * piece.length).abs() / 0.3).ceil().max(1.0) as usize;
                let step = piece.length / parts as f32;
                let bow = 0.125 * step * step * piece.bend.abs();
                for part in 0..parts {
                    let (a, b) = (piece.at(part as f32 * step).place, piece.at((part + 1) as f32 * step).place);
                    let (low, high) = (a.min(b) - reach, a.max(b) + reach);
                    for y in cell(low.y).max(0)..=cell(high.y).min(last) {
                        for x in cell(low.x).max(0)..=cell(high.x).min(last) {
                            let square = vec2(x as f32, y as f32) * tile + corner;
                            if apart(a, b, square, square + tile) < reach + bow {
                                found.push(((y * across as i64 + x) as u32, index as u32));
                            }
                        }
                    }
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        let mut words = vec![0; across * across];
        for (tile, index) in found {
            let entry = &mut words[tile as usize];
            let count = *entry >> 24;
            if count == 255 {
                continue;
            }
            let first = if count == 0 {
                words.len() as u32
            } else {
                *entry & 0xff_ffff
            };
            words[tile as usize] = (count + 1) << 24 | first;
            words.push(index);
        }
        Tiles { across, words }
    }

    /// Which squares of [`Self::NEAR_TILE`] come this close to the edge of a road or
    /// a path that lies on the ground, row by row.
    pub fn squares_beside_roads(&self, metres: f32) -> Vec<bool> {
        const APART: u32 = PackedPiece::BRIDGE | PackedPiece::RIVER | PackedPiece::TUNNEL;
        let reach = |piece: &PackedPiece| {
            if piece.flags & APART != 0 {
                return f32::NEG_INFINITY;
            }
            let half = piece.half.max(piece.half_at(piece.length));
            half + metres.min(Self::near_reach(piece) - half)
        };
        let Tiles { across, words } = self.tiles(Self::NEAR_TILE, &reach);
        words[..across * across].iter().map(|entry| entry >> 24 > 0).collect()
    }

    /// The pieces near a place.
    fn around(&self, place: Vec2) -> &[u32] {
        self.near.at(place, self.size, Self::NEAR_TILE)
    }

    /// The closest place of every road near a place.
    pub(crate) fn roads_at(&self, place: Vec2) -> impl Iterator<Item = Close> {
        let mut found: Vec<Close> = Vec::new();
        for &index in self.around(place) {
            let packed = &self.pieces[index as usize];
            // Rivers are no roads, and nothing on the ground knows of tunnels.
            if packed.flags & (PackedPiece::RIVER | PackedPiece::TUNNEL) != 0 {
                continue;
            }
            let way = packed.way as usize;
            let piece = &self.ways[way].course.pieces[index as usize - self.ways[way].pieces.start];
            let Some(Reach { edge, along, across, beyond }) = reach(piece, packed, place) else {
                continue;
            };
            let along = piece.from + along;
            let here = Close { edge, way, along, across, beyond };
            match found.last_mut() {
                Some(last) if last.way == way => {
                    if edge < last.edge {
                        *last = here;
                    }
                }
                _ => found.push(here),
            }
        }
        found.into_iter()
    }

    /// What lies at a place, if there is a road within a few metres.
    pub fn at(&self, place: Vec2) -> Option<Near> {
        self.at_without(place, usize::MAX)
    }

    /// The same, as if one of the roads were not there.
    pub fn at_without(&self, place: Vec2, left_out: usize) -> Option<Near> {
        self.nearest(self.roads_at(place).filter(|it| it.way != left_out))
    }

    /// The same, for someone at a height: roads that pass above or below do not
    /// count.
    pub fn at_level(&self, place: Vec2, height: f32, left_out: usize) -> Option<Near> {
        let level = |it: &Close| {
            let there = self.ways[it.way].course.at(it.along).height;
            it.way != left_out && (there - height).abs() < STOREY
        };
        self.nearest(self.roads_at(place).filter(level))
    }

    /// The same, as if there were no paths between houses: what somebody on a pavement
    /// goes by.
    pub fn at_streets(&self, place: Vec2, height: f32) -> Option<Near> {
        let level = |it: &Close| {
            let way = &self.ways[it.way];
            !way.path && (way.course.at(it.along).height - height).abs() < STOREY
        };
        self.nearest(self.roads_at(place).filter(level))
    }

    /// How many metres a place lies outside of all roads whose heights are in a
    /// range. Those further away than a few metres are not known.
    pub fn room(&self, place: Vec2, heights: Range<f32>) -> f32 {
        self.roads_at(place)
            .filter(|it| heights.contains(&self.ways[it.way].course.at(it.along).height))
            .fold(f32::MAX, |room, it| room.min(it.edge))
    }

    /// Of the closest places of several roads, what the nearest ones say.
    fn nearest(&self, roads: impl Iterator<Item = Close>) -> Option<Near> {
        let mut nearest: Option<Close> = None;
        // Only two roads that pass a place have a corner there. The end of a road
        // has none. The corners of a path are its own.
        let mut beside: [Option<Close>; 2] = [None; 2];
        let mut path: Option<Close> = None;
        for it in roads {
            if nearest.is_none_or(|nearest| it.edge < nearest.edge) {
                nearest = Some(it);
            }
            if it.beyond {
                continue;
            }
            if self.ways[it.way].path {
                path = Some(path.filter(|path| path.edge < it.edge).unwrap_or(it));
            } else if beside[0].is_none_or(|first| it.edge < first.edge) {
                beside = [Some(it), beside[0]];
            } else if beside[1].is_none_or(|second| it.edge < second.edge) {
                beside[1] = Some(it);
            }
        }
        let nearest = nearest?;
        let mut edge = nearest.edge;
        for (first, second) in [(beside[0], beside[1]), (beside[0], path)] {
            if let (Some(first), Some(second)) = (first, second)
                && second.edge < CORNER
            {
                let [a, b] = [first, second].map(|it| (&self.ways[it.way], it.along));
                let angle = a.0.course.at(a.1).ahead.perp_dot(b.0.course.at(b.1).ahead);
                let radius = corner(a.0.half_at(a.1).min(b.0.half_at(b.1)));
                edge = edge.min(rounded(first.edge, second.edge, angle, radius));
            }
        }
        let way = &self.ways[nearest.way];
        Some(Near {
            edge,
            way: nearest.way,
            along: nearest.along,
            across: nearest.across,
            station: way.course.at(nearest.along),
            bridge: way.bridges.iter().any(|it| it.contains(&nearest.along)),
        })
    }

    /// The closest point of any road's middle within `reach` metres of a place,
    /// however far its edge is. Rivers are not roads.
    pub fn closest(&self, place: Vec2, reach: f32) -> Option<Vec2> {
        let ways = self.ways.iter().filter(|way| !way.river);
        let points = ways.filter_map(|way| {
            let (along, across) = way.course.nearest(place)?;
            Some((across.abs(), way.course.at(along).place))
        });
        let closest = points.min_by(|a, b| a.0.total_cmp(&b.0));
        closest.filter(|it| it.0 < reach).map(|it| it.1)
    }

    /// Finds the junctions, and paints the roads accordingly.
    fn paint(&mut self) {
        for index in 0..self.ways.len() {
            let marks = self.painted(index);
            let range = self.ways[index].marks.clone();
            self.marks[range].copy_from_slice(&marks);
            self.edge_islands(index);
        }
    }

    /// Paints a line on both sides of its planted middle.
    fn edge_islands(&mut self, index: usize) {
        let range = self.ways[index].marks.clone();
        let first = range.start;
        self.marks[range].iter_mut().for_each(|mark| *mark &= !mark::ISLAND);
        for run in self.islands(index) {
            for mark in &mut self.marks[first + run.start.ceil() as usize..first + run.end as usize] {
                *mark |= mark::ISLAND;
            }
        }
    }

    fn painted(&self, index: usize) -> Vec<u32> {
        let way = &self.ways[index];
        let metres = way.marks.len();
        if way.river {
            return vec![0; metres];
        }
        let usual = match way.kind {
            RoadKind::Lane => 0,
            // A street needs room for two lanes before they are marked.
            RoadKind::Street if way.half < 3.0 => 0,
            _ => mark::DASHED,
        };
        let mut marks = vec![usual; metres];
        for junction in self.junctions(index) {
            let &Junction {
                from, to, yields, ..
            } = junction;
            let lit = self.lit(index, from).is_some();
            for mark in &mut marks[from..=to.min(metres - 1)] {
                *mark |= mark::JUNCTION;
                if yields || junction.crossed {
                    *mark &= !(mark::DASHED | mark::SOLID);
                }
            }
            if usual == 0 {
                continue;
            }
            // What lies before and behind it, as steps away from the junction.
            let (before, behind) = (from, metres.saturating_sub(to + 1));
            for (room, forward) in [(before, false), (behind, true)] {
                let at = |step: usize| {
                    if forward {
                        to + 1 + step
                    } else {
                        from - 1 - step
                    }
                };
                // Where all lanes lead away from it, nobody waits.
                if room < 12 || (way.one_way && forward) {
                    continue;
                }
                // Nor between the halves of one junction with lights.
                let lights = self.approaches(index).find(|it| it.forward != forward && it.last == at(0));
                if lit && lights.is_none() {
                    continue;
                }
                let stop = if forward { mark::STOP_BACK } else { mark::STOP };
                let solid = if lit { 30 } else { 22 }.min(room);
                if yields || junction.crossed || lit {
                    for step in 0..solid {
                        marks[at(step)] &= !mark::DASHED;
                        marks[at(step)] |= mark::SOLID;
                    }
                }
                // Nobody paints one where only an alley joins.
                let alley = self.ways[junction.with].kind == RoadKind::Lane;
                // Nor round a roundabout.
                let zebra = way.kind == RoadKind::Street
                    && junction.zebra
                    && !alley
                    && !way.one_way
                    && room > 26;
                // At lights everybody waits, and leaves room for them.
                let zebra = lights.map_or(zebra, |it| it.crossing);
                if zebra || lit {
                    let line = lights.map_or(CROSSING.end + 1, Approach::line);
                    // No line runs on beyond the one where traffic stops.
                    for step in 0..=line {
                        marks[at(step)] &= !(mark::DASHED | mark::SOLID);
                    }
                    for step in CROSSING.filter(|_| zebra) {
                        marks[at(step)] |= mark::ZEBRA;
                    }
                    marks[at(line)] |= stop;
                } else if yields {
                    for step in 0..2 {
                        marks[at(step)] &= !(mark::DASHED | mark::SOLID);
                    }
                    marks[at(2)] |= stop;
                }
            }
        }
        marks
    }

    /// Where roads end without touching another one: which of them, and the place.
    pub fn dead_ends(&self) -> Vec<(usize, Vec2)> {
        /// How far from the edge of another road one still ends on it, in metres.
        const CLOSE: f32 = 1.0;
        let roads = self.ways.iter().enumerate().filter(|(_, way)| !way.river && !way.path);
        let ends = roads.flat_map(|(index, way)| [0.0, way.course.length].map(|along| (index, way.course.at(along))));
        let alone = ends.filter(|(index, end)| {
            let other = self.at_level(end.place, end.height, *index);
            other.is_none_or(|it| it.edge > CLOSE)
        });
        alone.map(|(index, end)| (index, end.place)).collect()
    }

    /// Where a road meets others, in order. Paths between houses are no roads.
    pub fn junctions(&self, index: usize) -> &[Junction] {
        self.junctions.get(index).map_or(&[], Vec::as_slice)
    }

    /// Looks for them metre by metre.
    fn meetings(&self, index: usize) -> Vec<Junction> {
        let way = &self.ways[index];
        let metres = if way.river { 0 } else { way.marks.len() };
        let mut found: Vec<Junction> = Vec::new();
        for metre in 0..metres {
            let along = (metre as f32 + 0.5).min(way.course.length);
            let here = way.course.at(along);
            for Close { edge, way: other, along: there, .. } in self.roads_at(here.place) {
                if other == index || edge > 0.0 {
                    continue;
                }
                let partner = &self.ways[other];
                let on_partner = partner.course.at(there);
                if (on_partner.height - here.height).abs() > STOREY {
                    continue;
                }
                let angle = here.ahead.perp_dot(on_partner.ahead).abs();
                // One that goes on in the same direction is no junction.
                if angle < 0.35 {
                    continue;
                }
                let reach = way.half + 4.0;
                let ends =
                    along < partner.half + 4.0 || way.course.length - along < partner.half + 4.0;
                let passes = there > reach && partner.course.length - there > reach;
                let rank = |way: &Way| (way.kind.rank(), (way.half * 10.0) as u32);
                let junction = Junction {
                    from: metre,
                    to: metre,
                    with: other,
                    ends,
                    crossed: passes && !ends,
                    yields: ends || (passes && rank(partner) > rank(way)),
                    zebra: scramble(way.id.0, metre as u32 / 8) % 100 < 55 || way.half > 5.0,
                };
                match found.last_mut() {
                    Some(last) if metre - last.to <= 3 => {
                        last.to = metre;
                        last.yields |= junction.yields;
                        last.crossed |= junction.crossed;
                        last.ends |= junction.ends;
                    }
                    _ => found.push(junction),
                }
            }
        }
        found
    }

    /// Where the planted middle of a road runs, in metres from its beginning. It
    /// is open where other streets join and where people cross. Alleys only lead
    /// to the near side. Where a junction has traffic lights it reaches right up
    /// to the crossing, since they stand on its end.
    pub fn islands(&self, index: usize) -> Vec<Range<f32>> {
        /// How far it ends before the edge of a road that joins, and the
        /// shortest piece that is worth planting, in metres.
        const CLEAR: usize = 4;
        const SHORTEST: f32 = 9.0;
        let way = &self.ways[index];
        if way.median <= 0.0 || way.river {
            return Vec::new();
        }
        let metres = way.marks.len();
        let mut open = vec![false; metres];
        for junction in self.junctions(index) {
            let partner = &self.ways[junction.with];
            if partner.kind == RoadKind::Lane && !junction.crossed && !junction.ends {
                continue;
            }
            let from = junction.from.saturating_sub(CLEAR);
            open[from..=(junction.to + CLEAR).min(metres - 1)].fill(true);
        }
        for (metre, mark) in self.marks[way.marks.clone()].iter().enumerate() {
            if mark & mark::ZEBRA != 0 {
                open[metre.saturating_sub(1)..=(metre + 1).min(metres - 1)].fill(true);
            }
        }
        let tips: Vec<f32> = self.approaches(index).map(Approach::tip).collect();
        let tip = |end: f32| tips.iter().copied().find(|it| (it - end).abs() < 1.0);
        let mut found = Vec::new();
        let mut from: Option<usize> = None;
        for (metre, open) in open.into_iter().chain([true]).enumerate() {
            match (!open, from) {
                (true, None) => from = Some(metre),
                (false, Some(start)) => {
                    let (start, end) = (start as f32, metre as f32);
                    let lit = tip(start).or(tip(end)).is_some();
                    let last = (end - 1.0).min(way.course.length - 1.0);
                    let run = tip(start).unwrap_or(start + 1.0)..tip(end).unwrap_or(last);
                    if run.end - run.start > if lit { signals::SHORTEST } else { SHORTEST } {
                        found.push(run);
                    }
                    from = None;
                }
                _ => {}
            }
        }
        found
    }

    /// The height of the road in the tunnel that a place lies in, between that
    /// road and its ceiling, if it lies in one.
    pub fn tunnel_at(&self, place: glam::Vec3) -> Option<f32> {
        use crate::structures::{TUNNEL_CLEARANCE, TUNNEL_WALL};
        let flat = vec2(place.x, place.z);
        for way in self.ways.iter().filter(|way| !way.tunnels.is_empty()) {
            let Some((along, across)) = way.course.nearest(flat) else {
                continue;
            };
            let covered = way.tunnels.iter().any(|it| (it.start - 1.0..it.end + 1.0).contains(&along));
            let road = way.course.at(along).height;
            if covered && across.abs() < way.half + TUNNEL_WALL && (road - 1.0..road + TUNNEL_CLEARANCE).contains(&place.y) {
                return Some(road);
            }
        }
        None
    }

    /// Where the ground may have to open for tunnels, as boxes seen from above:
    /// their lowest and highest corners, a few metres beyond each mouth.
    pub fn tunnel_boxes(&self) -> Vec<(Vec2, Vec2)> {
        /// How far beyond its ends and edges, and how long a box is at most.
        const AROUND: f32 = 6.0;
        const LONGEST: f32 = 32.0;
        let mut boxes = Vec::new();
        for way in &self.ways {
            for tunnel in &way.tunnels {
                let (from, to) = (tunnel.start - AROUND, tunnel.end + AROUND);
                let parts = ((to - from) / LONGEST).ceil().max(1.0) as usize;
                for part in 0..parts {
                    let start = from + (to - from) * part as f32 / parts as f32;
                    let end = from + (to - from) * (part + 1) as f32 / parts as f32;
                    let steps = ((end - start) / 2.0).ceil().max(1.0) as usize;
                    let places = (0..=steps).map(|step| {
                        way.course.at(start + (end - start) * step as f32 / steps as f32).place
                    });
                    let (low, high) = places.fold((Vec2::MAX, Vec2::MIN), |(low, high), at| {
                        (low.min(at), high.max(at))
                    });
                    let reach = way.half + AROUND;
                    boxes.push((low - reach, high + reach));
                }
            }
        }
        boxes
    }

    /// Where two networks differ, as boxes that hold everything their roads
    /// change about the ground.
    pub fn changed(&self, other: &Self) -> Option<(Vec2, Vec2)> {
        let same = |way: &Way, network: &Self| {
            let mut ways = network.ways.iter();
            ways.any(|it| {
                it.id == way.id
                    && it.half == way.half
                    && it.tapers == way.tapers
                    && it.course == way.course
                    && it.bridges == way.bridges
                    && it.tunnels == way.tunnels
            })
        };
        let mine = self.ways.iter().filter(|way| !same(way, other));
        let theirs = other.ways.iter().filter(|way| !same(way, self));
        let boxes = mine.chain(theirs).flat_map(|way| {
            let reach = way.half + Self::WIDE_REACH;
            way.course.pieces.iter().map(move |piece| {
                let (low, high) = piece.bounds();
                (low - reach, high + reach)
            })
        });
        let mine = self.falls.iter().filter(|fall| !other.falls.contains(fall));
        let theirs = other.falls.iter().filter(|fall| !self.falls.contains(fall));
        let falls = mine.chain(theirs).map(|fall| {
            let lip = Vec2::from(fall.lip);
            (lip - fall.radius(), lip + fall.radius())
        });
        boxes
            .chain(falls)
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }
}

/// Where a road meets another one, in metres from its beginning.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Junction {
    pub from: usize,
    pub to: usize,
    /// The other road.
    pub with: usize,
    /// It ends here.
    pub ends: bool,
    /// Both of them go on behind it.
    pub crossed: bool,
    /// The other one has the right of way.
    pub yields: bool,
    zebra: bool,
}

/// How far a place lies outside a piece, and where on it.
struct Reach {
    edge: f32,
    along: f32,
    across: f32,
    /// Before the beginning of its road or behind its end.
    beyond: bool,
}

/// Pieces only speak for what lies beside them, except at the two ends of a road.
/// Those are straight, but the ends of rivers are round. Matches `reach_of` in
/// pieces.wgsl.
fn reach(piece: &Piece, packed: &PackedPiece, place: Vec2) -> Option<Reach> {
    const SEAM: f32 = 0.01;
    let (along, across) = piece.locate(place);
    let ends = |bit: u32| packed.flags & bit != 0;
    if along >= -SEAM && along <= piece.length + SEAM {
        let mut edge = across.abs() - packed.half_at(along);
        if !ends(PackedPiece::RIVER) {
            if ends(PackedPiece::FIRST) {
                edge = edge.max(-along);
            }
            if ends(PackedPiece::LAST) {
                edge = edge.max(along - piece.length);
            }
        }
        return Some(Reach { edge, along, across, beyond: false });
    }
    let end = if along < 0.0 { PackedPiece::FIRST } else { PackedPiece::LAST };
    if !ends(end) {
        return None;
    }
    let along = along.clamp(0.0, piece.length);
    let on = piece.at(along);
    let offset = place - on.place;
    let across = offset.dot(on.right());
    let half = packed.half_at(along);
    let edge = if ends(PackedPiece::RIVER) {
        offset.length() - half
    } else {
        offset.dot(on.ahead).hypot((across.abs() - half).max(0.0))
    };
    Some(Reach { edge, along, across, beyond: true })
}

/// Joins the roads whose ends meet: each goes on in the other one through a bend,
/// as if they were a single road. Where a third road comes along, they stay as
/// they are, because that is a junction. Returns which ends of each were joined.
fn joints(roads: &mut [(&Road, Course)]) -> Vec<[bool; 2]> {
    /// How close two ends have to be.
    const CLOSE: f32 = 1.0;
    /// No road turns back so sharply, as an angle.
    const SHARP: f32 = 2.6;
    let mut result = vec![[false; 2]; roads.len()];
    // Where each end lies, and which way leads out of the road there.
    let ends: Vec<(usize, bool, Vec2, Vec2)> = roads
        .iter()
        .enumerate()
        .flat_map(|(index, (_, course))| {
            let (first, last) = (course.at(0.0), course.at(course.length));
            [(index, false, first.place, -first.ahead), (index, true, last.place, last.ahead)]
        })
        .collect();
    for (number, &(one, one_last, place, out)) in ends.iter().enumerate() {
        let mut others = ends.iter().enumerate().filter(|(other, it)| *other != number && it.2.distance(place) < CLOSE);
        let Some((other, &(two, two_last, _, back))) = others.next() else {
            continue;
        };
        // Each pair once, and never more than two.
        if others.next().is_some() || other < number || one == two {
            continue;
        }
        let half = |index: usize| 0.5 * roads[index].0.width;
        let passes = roads.iter().enumerate().any(|(index, (_, course))| {
            index != one
                && index != two
                && course.nearest(place).is_some_and(|(_, across)| across.abs() < half(index) + 0.5)
        });
        let turn = out.angle_to(-back).abs();
        if passes || turn > SHARP {
            continue;
        }
        let wide = half(one).max(half(two));
        let highway = [one, two].iter().any(|&it| roads[it].0.kind == RoadKind::Highway);
        if highway && turn > 0.35 {
            continue;
        }
        if turn > 0.01 {
            // The inner edge has the same radius as the corners of a junction.
            // Slight bends are wider.
            let radius = corner(half(one).min(half(two))) + wide;
            let tight = (0.5 * turn).tan();
            let short = (radius * tight).max(7.0 * (turn / 0.2).min(1.0));
            // Bridges stay where they are.
            let free = |index: usize, last: bool| {
                let (road, course) = &roads[index];
                let on_bridge = |piece: &&Piece| road.points[piece.span].bridge;
                let away = if last {
                    let after = course.pieces.iter().rev().find(on_bridge);
                    after.map_or(course.length, |it| course.length - it.from - it.length)
                } else {
                    course.pieces.iter().find(on_bridge).map_or(course.length, |it| it.from)
                };
                (away - 0.5).min(0.45 * course.length)
            };
            let short = short.min(free(one, one_last)).min(free(two, two_last));
            if short < 0.5 || short < 0.9 * wide * tight {
                continue;
            }
            let (low, high) = roads.split_at_mut(one.max(two));
            let (a, b) = (&mut low[one.min(two)].1, &mut high[0].1);
            let (first, second) = if one < two { (a, b) } else { (b, a) };
            if !first.bend_into(second, [one_last, two_last], short) {
                continue;
            }
        }
        result[one][usize::from(one_last)] = true;
        result[two][usize::from(two_last)] = true;
    }
    result
}

/// How far a straight line is from a square between two corners.
fn apart(a: Vec2, b: Vec2, low: Vec2, high: Vec2) -> f32 {
    let along = b - a;
    // The part of the line between both pairs of sides.
    let (one, other) = ((low - a) / along, (high - a) / along);
    let (enter, leave) = (one.min(other), one.max(other));
    let between = |axis: usize| along[axis].abs() > 1e-6 || (low[axis]..=high[axis]).contains(&a[axis]);
    let from = (0..2).filter(|&axis| along[axis].abs() > 1e-6).fold(0.0_f32, |from, axis| from.max(enter[axis]));
    let to = (0..2).filter(|&axis| along[axis].abs() > 1e-6).fold(1.0_f32, |to, axis| to.min(leave[axis]));
    if between(0) && between(1) && from <= to {
        return 0.0;
    }
    let outside = |place: Vec2| (low - place).max(place - high).max(Vec2::ZERO).length();
    let beside = |corner: Vec2| {
        let t = ((corner - a).dot(along) / along.length_squared().max(1e-9)).clamp(0.0, 1.0);
        (a + along * t).distance(corner)
    };
    let corners = [low, high, vec2(low.x, high.y), vec2(high.x, low.y)];
    corners.into_iter().map(beside).fold(outside(a).min(outside(b)), f32::min)
}

/// Finds the ends of roads that go on in another road of another width. The
/// narrower one widens there, over the longer the more it has to.
fn tapers(roads: &[(&Road, Course)]) -> Vec<[Taper; 2]> {
    /// How close two ends have to be, and how straight one road goes on in the other.
    const CLOSE: f32 = 1.0;
    const STRAIGHT: f32 = -0.94;
    /// Metres of road for each metre that it gets wider on one side.
    const LONG: f32 = 13.0;
    // Where each end lies, and which way leads out of the road there.
    let ends: Vec<[(Vec2, Vec2); 2]> = roads
        .iter()
        .map(|(_, course)| {
            let (first, last) = (course.at(0.0), course.at(course.length));
            [(first.place, -first.ahead), (last.place, last.ahead)]
        })
        .collect();
    let widest = |index: usize, end: usize| {
        let (place, out) = ends[index][end];
        let others = ends.iter().enumerate().flat_map(|(other, both)| {
            both.iter()
                .filter(move |it| it.0.distance(place) < CLOSE && it.1.dot(out) < STRAIGHT)
                .map(move |it| (other, it.1.dot(out)))
        });
        let others = others.filter(|(other, _)| *other != index);
        let best = others.min_by(|a, b| a.1.total_cmp(&b.1))?;
        Some(0.5 * roads[best.0].0.width)
    };
    let mut result = Vec::with_capacity(roads.len());
    for (index, (road, course)) in roads.iter().enumerate() {
        let half = 0.5 * road.width;
        // Bridges keep their width.
        let bridge = |piece: &&Piece| road.points[piece.span].bridge;
        let mut pieces = course.pieces.iter();
        let before = pieces.find(bridge).map_or(course.length, |it| it.from);
        let after = course.pieces.iter().rev().find(bridge);
        let after = after.map_or(course.length, |it| course.length - it.from - it.length);
        let taper = |end: usize, free: f32| {
            let wide = widest(index, end).filter(|wide| wide - half > 0.1);
            let Some(wide) = wide else {
                return Taper::default();
            };
            let over = (LONG * (wide - half)).max(8.0);
            let over = over.min(0.45 * course.length).min(free - 2.0);
            if over < 2.0 {
                return Taper::default();
            }
            Taper { half: wide, over }
        };
        result.push([taper(0, before), taper(1, after)]);
    }
    result
}

/// The radius of the round corner where two roads meet, from half the width of the
/// narrower one. Matches `corner` in lookup.wgsl.
pub fn corner(half: f32) -> f32 {
    CORNER * (half / 3.6).clamp(0.2, 1.0)
}

/// Joins two edges with a round corner of a radius, if the roads meet at an angle.
/// `angle` is the sine between them. Matches lookup.wgsl.
pub fn rounded(a: f32, b: f32, angle: f32, radius: f32) -> f32 {
    let t = ((angle.abs() - 0.35) / 0.4).clamp(0.0, 1.0);
    let radius = radius * t * t * (3.0 - 2.0 * t);
    if radius < 0.01 {
        return a.min(b);
    }
    let corner = vec2(radius - a, radius - b).max(Vec2::ZERO);
    radius.max(a.min(b)) - corner.length()
}

pub(crate) fn scramble(a: u32, b: u32) -> u32 {
    let mut value = a.wrapping_mul(0x9e37_79b9) ^ b.wrapping_mul(0x85eb_ca6b);
    value = (value ^ value >> 15).wrapping_mul(0x2c1b_3c6d);
    value ^ value >> 12
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RoadPoint;

    fn road(id: u32, kind: RoadKind, places: &[(f32, f32)]) -> Road {
        let points = places.iter().map(|&place| RoadPoint {
            place: place.into(),
            height: 5.0,
            bridge: false,
            tunnel: false,
        });
        Road {
            id: Id(id),
            ..Road::new(kind, points.collect())
        }
    }

    /// A street that crosses another one, and a lane that ends on the first.
    fn crossing() -> Network {
        let roads = [
            road(1, RoadKind::Street, &[(-200.0, 0.0), (200.0, 0.0)]),
            road(2, RoadKind::Street, &[(0.0, -150.0), (0.0, 150.0)]),
            road(3, RoadKind::Lane, &[(100.0, 0.0), (100.0, 90.0)]),
        ];
        Network::new(&roads, 1024.0)
    }

    #[test]
    fn every_place_knows_the_roads_around_it() {
        let network = crossing();
        let near = network.at(vec2(-60.0, 2.0)).unwrap();
        assert_eq!((near.way, near.across), (0, 2.0));
        assert!((near.edge + 1.8).abs() < 1e-3 && (near.along - 140.0).abs() < 1e-3);
        assert!(network.at(vec2(-60.0, 40.0)).is_none());
        // A lane has a straight end.
        for across in [0.0, 2.0] {
            let end = network.at(vec2(100.0 + across, 92.0)).unwrap();
            assert!((end.edge - 2.0).abs() < 1e-3, "{end:?}");
        }
        // Where it ends on a street, that is as wide as everywhere.
        let behind = network.at(vec2(100.0, -3.9)).unwrap();
        assert!((behind.edge - 0.1).abs() < 1e-3, "{behind:?}");
    }

    #[test]
    fn corners_are_round() {
        let network = crossing();
        let half = RoadKind::Street.width() * 0.5;
        // On the diagonal the circle passes closest to the corner.
        let gap = CORNER * (1.0 - 0.5_f32.sqrt());
        let place = Vec2::splat(-half - gap);
        let near = network.at(place).unwrap();
        assert!(near.edge.abs() < 1e-3, "{near:?}");
        // Along the edge further away nothing has changed.
        let straight = network.at(vec2(-40.0, -half)).unwrap();
        assert!(straight.edge.abs() < 1e-3);
        // Roads that go on in the same direction have no corner.
        assert_eq!(rounded(0.5, 0.5, 0.0, CORNER), 0.5);
    }

    #[test]
    fn squares_list_every_road_that_matters_in_them() {
        let network = crossing();
        let mut listed = 0;
        for y in 0..128 {
            for x in 0..128 {
                let place = (vec2(x as f32, y as f32) + 0.37) * Network::NEAR_TILE - 512.0;
                let known: Vec<u32> = network.around(place).to_vec();
                listed += known.len();
                for (index, packed) in network.pieces.iter().enumerate() {
                    let way = &network.ways[packed.way as usize];
                    let piece = &way.course.pieces[index - way.pieces.start];
                    let near = reach(piece, packed, place).is_some_and(|it| it.edge < Network::NEAR_REACH);
                    assert!(!near || known.contains(&(index as u32)), "{place} {index}");
                }
            }
        }
        // And hardly any others.
        assert!(listed < 2700, "{listed}");
        let square = (vec2(0.0, 0.0), vec2(8.0, 8.0));
        let away = |a: (f32, f32), b: (f32, f32)| apart(a.into(), b.into(), square.0, square.1);
        assert_eq!(away((-5.0, 4.0), (20.0, 4.0)), 0.0);
        assert_eq!(away((-5.0, -3.0), (20.0, -3.0)), 3.0);
        assert_eq!(away((11.0, 12.0), (30.0, 40.0)), 5.0);
        assert!((away((-4.0, 0.0), (0.0, -4.0)) - 8.0_f32.sqrt()).abs() < 1e-5);
    }

    #[test]
    fn two_ends_that_meet_become_a_bend() {
        let roads = [
            road(1, RoadKind::Street, &[(-200.0, 0.0), (0.0, 0.0)]),
            road(2, RoadKind::Street, &[(0.0, 0.0), (0.0, 150.0)]),
        ];
        let network = Network::new(&roads, 1024.0);
        assert!(network.junctions(0).is_empty() && network.junctions(1).is_empty());
        let marks = &network.marks;
        assert!(marks.iter().all(|it| *it == mark::DASHED), "nobody stops in a bend");
        let (one, two) = (&network.ways[0].course, &network.ways[1].course);
        let (end, start) = (one.at(one.length), two.at(0.0));
        assert!(end.place.distance(start.place) < 1e-3 && end.ahead.dot(start.ahead) > 0.9999);
        // Its middle cuts the corner, and its inner edge is a circle around the
        // place where the straight edges would meet a corner of a junction.
        let half = 0.5 * RoadKind::Street.width();
        let centre = vec2(-half - CORNER, half + CORNER);
        for step in 0..=9 {
            let way = Vec2::from_angle(-0.1 * step as f32 * std::f32::consts::FRAC_PI_2);
            for (radius, edge) in [(CORNER, 0.0), (CORNER + half, -half), (CORNER + 2.0 * half, 0.0)] {
                let near = network.at(centre + vec2(way.x, way.y) * radius).unwrap();
                assert!((near.edge - edge).abs() < 0.02, "{step} {radius}: {near:?}");
            }
        }
        // With a third road it is a junction again.
        let third = road(3, RoadKind::Street, &[(0.0, 0.0), (0.0, -150.0)]);
        let [one, two] = roads;
        let network = Network::new(&[one, two, third], 1024.0);
        assert_eq!(network.junctions(0).len(), 1);
    }

    #[test]
    fn roads_that_end_in_nothing_are_found() {
        let network = crossing();
        // The lane begins on the first street. Every other end leads nowhere.
        let ends = network.dead_ends();
        let places = [(-200.0, 0.0), (200.0, 0.0), (0.0, -150.0), (0.0, 150.0), (100.0, 90.0)];
        assert_eq!(ends, [0, 0, 1, 1, 2].into_iter().zip(places.map(Vec2::from)).collect::<Vec<_>>());
        // One that passes far above it does not count.
        let mut high = road(4, RoadKind::Street, &[(60.0, 90.0), (140.0, 90.0)]);
        let low = road(3, RoadKind::Lane, &[(100.0, 0.0), (100.0, 90.0)]);
        let lane = |high: &Road| Network::new(&[low.clone(), high.clone()], 1024.0).dead_ends();
        assert!(!lane(&high).contains(&(0, vec2(100.0, 90.0))));
        high.points.iter_mut().for_each(|it| it.height += 6.0);
        assert!(lane(&high).contains(&(0, vec2(100.0, 90.0))));
    }

    #[test]
    fn junctions_are_found_and_painted() {
        let network = crossing();
        let junctions = network.junctions(0);
        let places: Vec<_> = junctions.iter().map(|it| (it.from, it.to)).collect();
        assert_eq!(places, [(196, 203), (298, 301)]);
        assert!(junctions[0].crossed && !junctions[0].yields);
        assert!(!junctions[1].crossed && !junctions[1].yields);
        let lane = network.junctions(2);
        assert!(lane.len() == 1 && lane[0].ends && lane[0].yields);

        let marks = &network.marks[network.ways[0].marks.clone()];
        assert_eq!(marks[50], mark::DASHED);
        assert_eq!(
            marks[200],
            mark::JUNCTION,
            "no line runs through a crossing"
        );
        assert_eq!(
            marks[300] & mark::DASHED,
            mark::DASHED,
            "but it passes a lane"
        );
        let lane = &network.marks[network.ways[2].marks.clone()];
        assert!(lane.iter().all(|it| it & (mark::DASHED | mark::ZEBRA) == 0));
        let zebras: u32 = network.marks.iter().map(|it| it & mark::ZEBRA).sum();
        assert_eq!(zebras % (3 * mark::ZEBRA), 0);
    }

    #[test]
    fn a_crossing_opens_the_planted_middle() {
        let mut boulevard = road(1, RoadKind::Street, &[(-200.0, 0.0), (200.0, 0.0)]);
        (boulevard.width, boulevard.median) = (16.6, 2.4);
        let mut network = Network::new(&[boulevard], 1024.0);
        assert_eq!(network.islands(0).len(), 1);
        network.let_cross(vec2(20.0, 400.0));
        assert_eq!(network.islands(0).len(), 1, "it is too far away");
        network.let_cross(vec2(20.0, 9.0));
        let islands = network.islands(0);
        assert!(islands.len() == 2 && islands[0].end < 217.0 && islands[1].start > 223.0, "{islands:?}");
        let marked = |what: u32| network.marks.iter().filter(|it| *it & what != 0).count();
        assert_eq!(marked(mark::ZEBRA), 6);
        assert_eq!(network.marks[220] & (mark::ISLAND | mark::DASHED), 0);
        assert_ne!(network.marks[100] & mark::ISLAND, 0);
    }

    #[test]
    fn only_what_changed_is_rebuilt() {
        let before = crossing();
        assert_eq!(before.changed(&before.clone()), None);
        let mut roads = vec![road(1, RoadKind::Street, &[(-200.0, 0.0), (200.0, 0.0)])];
        let one = Network::new(&roads, 1024.0);
        roads.push(road(9, RoadKind::Lane, &[(300.0, 300.0), (340.0, 300.0)]));
        let two = Network::new(&roads, 1024.0);
        let (low, high) = one.changed(&two).unwrap();
        assert!(low.x > 240.0 && high.y < 360.0, "{low} {high}");
    }

    #[test]
    fn one_way_roads_wait_only_where_they_arrive() {
        let ring = Road { width: 14.5, one_way: true, ..road(1, RoadKind::Street, &[(-200.0, 0.0), (200.0, 0.0)]) };
        // One road leads onto the ring, the other one away from it.
        let onto = Road { width: 8.0, one_way: true, ..road(2, RoadKind::Street, &[(-50.0, -150.0), (-50.0, 0.0)]) };
        let away = Road { width: 8.0, one_way: true, ..road(3, RoadKind::Street, &[(50.0, 0.0), (50.0, -150.0)]) };
        let network = Network::new(&[ring, onto, away], 1024.0);
        let marks = |way: usize| &network.marks[network.ways[way].marks.clone()];
        assert!(network.pieces.iter().all(|it| it.flags & PackedPiece::ONE_WAY != 0));
        assert!(marks(1).iter().any(|it| it & mark::STOP != 0));
        assert!(marks(2).iter().all(|it| it & (mark::STOP | mark::STOP_BACK) == 0));
        // Nobody crosses a roundabout on foot.
        assert!(network.marks.iter().all(|it| it & mark::ZEBRA == 0));
        assert!(marks(0).iter().all(|it| it & (mark::STOP | mark::STOP_BACK) == 0));
    }

    #[test]
    fn the_ramps_of_a_highway_lead_one_way() {
        let highway = |id: u32, width: f32| Road { width, ..road(id, RoadKind::Highway, &[(-200.0, 60.0 * id as f32), (200.0, 60.0 * id as f32)]) };
        let network = Network::new(&[highway(1, 19.0), highway(2, 8.6)], 1024.0);
        assert_eq!(network.ways.iter().map(|it| it.one_way).collect::<Vec<_>>(), [false, true]);
    }

    #[test]
    fn nothing_on_the_ground_knows_of_tunnels() {
        let mut deep = road(1, RoadKind::Main, &[(-200.0, 0.0), (-40.0, 0.0), (40.0, 0.0), (200.0, 0.0)]);
        deep.points[1].tunnel = true;
        let network = Network::new(std::slice::from_ref(&deep), 1024.0);
        assert_eq!(network.ways[0].tunnels, [160.0..240.0]);
        let flagged = network.pieces.iter().filter(|it| it.flags & PackedPiece::TUNNEL != 0);
        assert!(flagged.map(|it| it.length).sum::<f32>() > 79.0);
        assert!(network.at(vec2(0.0, 1.0)).is_none() && network.at(vec2(-60.0, 1.0)).is_some());
        assert_eq!(network.tunnel_at(glam::vec3(0.0, 7.0, 1.0)), Some(5.0));
        assert_eq!(network.tunnel_at(glam::vec3(0.0, 12.0, 1.0)), None);
        assert_eq!(network.tunnel_at(glam::vec3(-60.0, 7.0, 1.0)), None);
        let boxes = network.tunnel_boxes();
        assert!(boxes.iter().any(|(low, high)| low.x < -40.0 && high.x > -40.0));
        assert!(boxes.iter().all(|(low, high)| low.x > -60.0 && high.x < 60.0));
        // A street on the ground above it meets nothing there.
        let above = road(2, RoadKind::Street, &[(0.0, -150.0), (0.0, 150.0)]);
        let network = Network::new(&[deep, above], 1024.0);
        assert!(network.junctions(1).is_empty());
    }
}
