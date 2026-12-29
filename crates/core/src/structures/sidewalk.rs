//! Kerbs and pavements beside streets. Main roads have tidy ones. Beside all
//! others many blocks of the kerb are chopped and crumbling, some are a little
//! off their place or lean over as if they were about to fall, and the pavement
//! is slightly bumpy.

use std::collections::HashMap;

use glam::{Quat, Vec2, Vec3, vec2, vec3};

use super::{Corner, DECK, Frame, PAVEMENT, Part, Structures, material, packed, rounded_edge};
use crate::{CORNER, HeightField, Network, Pavement, right_of};

/// Metres between the places where the outline of streets is looked for.
const GRID: f32 = 1.0;

/// How long a block of a kerb is, in metres. Every stripe of its paint is as long.
const BLOCK: f32 = 0.6;

/// How deep the front of a kerb reaches into the ground, in metres.
const FOOT: f32 = -0.05;

/// A place on the outline of the roads.
#[derive(Clone, Copy)]
struct End {
    place: Vec2,
    /// Which way leads out of the road there.
    out: Vec2,
    /// How far along its road it lies.
    along: f32,
    way: usize,
    /// On the right side of that road.
    right: bool,
}

/// What became of a block of the kerb.
#[derive(Clone, Copy, PartialEq)]
enum Block {
    Whole,
    /// Its edge broke off between two shares of its length.
    Chopped { from: f32, to: f32 },
    /// It moved a few centimetres towards the road.
    Shifted { aside: f32, lean: f32, drop: f32 },
    /// It tips over its foot, by so many radians, and will fall one day.
    Leaning(f32),
}

/// The kerbs and pavements in a part of the world, some of them worn. They are
/// made in detail when somebody comes close.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Worn {
    /// The squares of the grid that the outline of streets crosses there.
    cells: Vec<(i32, i32)>,
    /// A box around all of it.
    pub low: Vec3,
    pub high: Vec3,
}

impl Worn {
    /// All of it, block by block.
    pub fn made(&self, network: &Network, ground: &HeightField) -> Structures {
        let mut made = Structures::default();
        let mut crumbs = Vec::new();
        made.outline(network, ground, &self.cells, Some(&mut crumbs));
        made.part(0, 420.0);
        // Nobody sees crumbs from far away.
        let first = made.indices.len();
        for it in &crumbs {
            made.scatter(it);
        }
        made.part(first, 45.0);
        made
    }
}

/// A few crumbs of concrete, to be made after the kerbs.
struct Crumbs {
    at: Vec3,
    out: Vec2,
    seed: u32,
}

/// Numbers from 0 to 1, always the same ones for a seed.
struct Luck(u32);

impl Luck {
    fn next(&mut self) -> f32 {
        self.0 = mixed(self.0.wrapping_add(0x9e37_79b9));
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    fn range(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.next()
    }
}

fn mixed(mut value: u32) -> u32 {
    value = (value ^ value >> 16).wrapping_mul(0x7feb_352d);
    value = (value ^ value >> 15).wrapping_mul(0x846c_a68b);
    value ^ value >> 16
}

/// Smooth hills and hollows a metre apart, from 0 to 1.
fn patches(at: Vec2, salt: u32) -> f32 {
    let cell = at.floor();
    let f = at - cell;
    let f = f * f * (3.0 - 2.0 * f);
    let corner = |x: f32, y: f32| {
        let (x, y) = ((cell.x + x) as i32 as u32, (cell.y + y) as i32 as u32);
        let hash = mixed(x.wrapping_mul(0x9e37_79b1) ^ mixed(y.wrapping_add(salt)));
        (hash >> 8) as f32 / (1 << 24) as f32
    };
    let low = corner(0.0, 0.0) + (corner(1.0, 0.0) - corner(0.0, 0.0)) * f.x;
    let high = corner(0.0, 1.0) + (corner(1.0, 1.0) - corner(0.0, 1.0)) * f.x;
    low + (high - low) * f.y
}

/// How far roots, rain and scooters have lifted or lowered a pavement at a place.
fn bump(at: Vec2, damage: f32) -> f32 {
    let wide = (patches(at / 1.7, 3) - 0.5) * 0.034;
    let small = (patches(at / 0.55, 5) - 0.5) * 0.013;
    let sunk = ((patches(at / 2.6, 7) - 0.60) / 0.22).clamp(0.0, 1.0) * -0.020;
    (wide + small + sunk) * (1.7 * damage).min(1.15)
}

/// What happened to a block of a road's kerb.
fn fate(way: u32, right: bool, index: i32, damage: f32) -> Block {
    let mut luck = Luck(mixed(way.wrapping_mul(7919) ^ index as u32) ^ if right { 0x51de } else { 0 });
    // Where something heavy drove over it, the neighbours suffered too.
    let around = patches(vec2(index as f32 * 0.16, way as f32 * 3.7), if right { 11 } else { 13 });
    let damage = damage * (0.35 + 1.3 * around);
    let mut left = luck.next();
    let shifted = Block::Shifted {
        aside: luck.range(0.010, 0.036),
        lean: luck.range(0.01, 0.075),
        drop: luck.range(0.0, 0.013),
    };
    // Every other time a whole corner is gone.
    let (long, corner) = (luck.range(0.22, 0.62), luck.next());
    let from = match corner {
        0.0..0.3 => 0.0,
        0.3..0.6 => 1.0 - long,
        _ => luck.range(0.12, 0.88 - long),
    };
    let chopped = Block::Chopped { from, to: from + long };
    for (share, what) in [(0.15, Block::Leaning(luck.range(0.30, 0.62))), (0.14, shifted), (0.46, chopped)] {
        left -= share * damage;
        if left < 0.0 {
            return what;
        }
    }
    Block::Whole
}

impl Structures {
    /// Kerbs and pavements along the outline of all streets, where it lies on
    /// the ground. The outline is found where the edges of the roads cross a
    /// grid, and then moved exactly onto them. Parts of the world are worked
    /// out side by side.
    pub(super) fn kerbs(&mut self, network: &Network, ground: &HeightField) {
        const PART: f32 = 128.0;
        // Every square of the grid near the edge of a street. Where streets
        // meet, the outline leaves their edges by up to a round corner.
        let band = CORNER + 2.0 * GRID;
        let mut cells: Vec<(i32, i32)> = Vec::new();
        let streets = network.ways.iter().filter(|way| way.pavement != Pavement::None);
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
                            let worn = made.outline(network, ground, cells, None);
                            made.part(first, 420.0);
                            if let Some(part) = made.parts.last_mut().filter(|_| worn) {
                                part.worn = Some(made.worn.len() as u32);
                                let (low, high) = (part.low, part.high);
                                made.worn.push(Worn { cells: cells.to_vec(), low, high });
                            }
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
            let worn = self.worn.len() as u32;
            self.worn.extend(other.worn);
            self.corners.extend(other.corners);
            self.indices
                .extend(other.indices.iter().map(|index| index + first));
            self.parts.extend(other.parts.into_iter().map(|part| Part {
                indices: part.indices.start + shift..part.indices.end + shift,
                worn: part.worn.map(|it| it + worn),
                ..part
            }));
        }
    }

    /// Kerbs wherever the outline of the streets crosses the given squares. With
    /// a list for `crumbs` worn ones are made in detail. Returns whether there
    /// are any.
    fn outline(
        &mut self,
        network: &Network,
        ground: &HeightField,
        cells: &[(i32, i32)],
        mut crumbs: Option<&mut Vec<Crumbs>>,
    ) -> bool {
        let mut worn = false;
        let edge = |at: Vec2| {
            let near = network.at(at)?;
            // Bridges have parapets instead.
            let bridges = &network.ways[near.way].bridges;
            let decked = bridges.iter().any(|it| (it.start - DECK..it.end + DECK).contains(&near.along));
            (!decked).then_some((near.edge, near.way, near.along, near.across > 0.0))
        };
        // Each corner of the grid is shared by four squares.
        let mut known: HashMap<(i32, i32), f32> = HashMap::new();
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
                let Some(middle) = edge(0.5 * (a.place + b.place)) else {
                    continue;
                };
                if network.ways[middle.1].pavement == Pavement::None {
                    continue;
                }
                // It slopes down to where there is none.
                let high = [a, b].map(|end| network.ways[end.way].kerb());
                // Between two roads the metres of one of them count for all of it.
                if a.way != b.way || a.right != b.right {
                    let long = 0.5 * a.place.distance(b.place);
                    let first = a.way == middle.1 && a.right == middle.3;
                    let known = if first { a.along } else { b.along };
                    let sign = if (middle.2 >= known) == first { long } else { -long };
                    (a.along, b.along) = (middle.2 - sign, middle.2 + sign);
                    (a.way, b.way, a.right, b.right) = (middle.1, middle.1, middle.3, middle.3);
                }
                worn |= network.ways[a.way].damage > 0.0;
                self.kerb(network, ground, [a, b], high, crumbs.as_deref_mut());
            }
        }
        worn
    }

    /// A short piece of kerb and pavement between two places on the outline.
    fn kerb(
        &mut self,
        network: &Network,
        ground: &HeightField,
        [mut a, mut b]: [End; 2],
        [mut high, mut other]: [f32; 2],
        crumbs: Option<&mut Vec<Crumbs>>,
    ) {
        let way = &network.ways[a.way];
        // A kerb stands beside its road. Where the ground lies far off it, as
        // above the mouth of a tunnel, there is none.
        let off = |end: &End| (ground.height(end.place.x, end.place.y) - way.course.at(end.along).height).abs();
        if off(&a) > 1.5 || off(&b) > 1.5 {
            return;
        }
        let damage = way.damage;
        let own = (((damage * 255.0) as u32) << 8) | ((a.way as u32 & 0xffff) << 16);
        let (stone, wide) = match way.pavement {
            _ if damage > 0.0 => (material::KERB, 0.21),
            Pavement::Bricks => (material::EDGE, 0.12),
            Pavement::Patterned => (material::EDGE, 0.15),
            _ => (material::KERB, 0.21),
        };
        let walk = match way.pavement {
            Pavement::Bricks => material::BRICKS,
            Pavement::Patterned => material::ORNATE,
            _ => material::PAVING,
        };
        let (stone, walk) = (stone | own, walk | own);
        // The outline is found in no particular direction. Seen along the kerb,
        // the road has to lie on the left.
        if right_of(b.place - a.place).dot(a.out + b.out) < 0.0 {
            (a, b) = (b, a);
            (high, other) = (other, high);
        }
        let long = a.place.distance(b.place);
        let station = |t: f32| {
            let place = a.place.lerp(b.place, t);
            let out = a.out.lerp(b.out, t).normalize_or(a.out);
            let frame = Frame {
                place: vec3(place.x, ground.height(place.x, place.y), place.y),
                right: vec3(out.x, 0.0, out.y),
                along: a.along + (b.along - a.along) * t,
            };
            (frame, high + (other - high) * t)
        };
        let outline = |high: f32| -> Vec<(Vec2, u32)> {
            let mut points = rounded_edge(high, wide);
            points.push(vec2(0.0, FOOT));
            points.into_iter().map(|it| (it, stone)).collect()
        };
        let Some(crumbs) = crumbs.filter(|_| damage > 0.0) else {
            let (stations, highs): (Vec<Frame>, Vec<f32>) = [0.0, 1.0].map(station).into_iter().unzip();
            let whole = |high: f32| {
                let mut points = vec![
                    (vec2(PAVEMENT, -0.35), material::CONCRETE),
                    (vec2(PAVEMENT, high + 0.03), material::CONCRETE),
                    (vec2(wide, high), walk),
                ];
                points.extend(outline(high).into_iter().skip(1));
                points
            };
            self.loft(&stations, &[&whole(highs[0]), &whole(highs[1])], false);
            return;
        };
        self.bumpy(&station, long, wide, walk, damage);
        self.blocks(&station, [a, b], &outline, (stone, way.id.0), damage, crumbs);
    }

    /// A pavement that has seen better days, from the back of its kerb on.
    fn bumpy(&mut self, station: &dyn Fn(f32) -> (Frame, f32), long: f32, wide: f32, walk: u32, damage: f32) {
        const STEP: f32 = 0.45;
        let columns = [wide, 0.50, 0.82, 1.14, 1.47, PAVEMENT];
        let rows = (long / STEP).ceil().max(1.0) as u32;
        let count = columns.len() as u32;
        let mut corners = Vec::with_capacity(((rows + 1) * count) as usize);
        let mut wall = Vec::new();
        for row in 0..=rows {
            let (frame, high) = station(row as f32 / rows as f32);
            let out = vec2(frame.right.x, frame.right.z);
            for x in columns {
                let at = vec2(frame.place.x, frame.place.z) + out * x;
                let lift = |at: Vec2| bump(at, damage);
                // It lies flat against the kerb, and where it slopes down to a
                // road without pavement.
                let share = (high / 0.13).min(1.0) * ((x - wide) / 0.4).min(1.0);
                let y = high + 0.03 * (x - wide) / (PAVEMENT - wide) + lift(at) * share;
                const SPAN: f32 = 0.1;
                let slope = vec2(
                    lift(at + Vec2::X * SPAN) - lift(at - Vec2::X * SPAN),
                    lift(at + Vec2::Y * SPAN) - lift(at - Vec2::Y * SPAN),
                ) / (2.0 * SPAN) * share;
                corners.push(Corner {
                    position: [at.x, frame.place.y + y, at.y],
                    material: walk,
                    normal: packed(vec3(-slope.x, 1.0, -slope.y).normalize()),
                    along: frame.along,
                    across: x,
                });
            }
            let edge = *corners.last().expect("there are columns");
            for low in [frame.place.y - 0.35, edge.position[1]] {
                wall.push(Corner {
                    position: [edge.position[0], low, edge.position[2]],
                    material: material::CONCRETE,
                    normal: packed(frame.right),
                    ..edge
                });
            }
        }
        let cells = (0..rows).flat_map(|row| (0..count - 1).map(move |column| row * count + column));
        let triangles: Vec<[u32; 3]> = cells
            .flat_map(|it| [[it, it + 1, it + count], [it + 1, it + count + 1, it + count]])
            .collect();
        self.add(&corners, &triangles);
        let triangles: Vec<[u32; 3]> = (0..rows)
            .flat_map(|row| [[2 * row, 2 * row + 2, 2 * row + 1], [2 * row + 1, 2 * row + 2, 2 * row + 3]])
            .collect();
        self.add(&wall, &triangles);
    }

    /// The kerb of a worn street, block by block.
    fn blocks(
        &mut self,
        station: &dyn Fn(f32) -> (Frame, f32),
        [a, b]: [End; 2],
        outline: &dyn Fn(f32) -> Vec<(Vec2, u32)>,
        (stone, way): (u32, u32),
        damage: f32,
        crumbs: &mut Vec<Crumbs>,
    ) {
        let span = b.along - a.along;
        let long = a.place.distance(b.place);
        let wide = outline(0.1)[0].0.x;
        // Round the end of a road its metres stand still, and so does its luck.
        let runs = span.abs() > 0.3 * long;
        let mut cuts = vec![0.0];
        if runs {
            let (low, high) = (a.along.min(b.along), a.along.max(b.along));
            let first = (low / BLOCK).floor() as i32 + 1;
            let last = (high / BLOCK).ceil() as i32 - 1;
            let mut inner: Vec<f32> = (first..=last)
                .map(|it| (it as f32 * BLOCK - a.along) / span)
                .filter(|it| (0.01..0.99).contains(it))
                .collect();
            inner.sort_by(f32::total_cmp);
            cuts.extend(inner);
        }
        cuts.push(1.0);
        let index_at = |t: f32| ((a.along + span * t) / BLOCK).floor() as i32;
        let state = |index: i32| if runs { fate(way, a.right, index, damage) } else { Block::Whole };
        let sections: Vec<(f32, f32, i32, Block)> = cuts
            .windows(2)
            .map(|it| {
                let index = index_at(0.5 * (it[0] + it[1]));
                (it[0], it[1], index, state(index))
            })
            .collect();
        let mut from = 0;
        while from < sections.len() {
            let (start, mut end, index, block) = sections[from];
            let mut to = from + 1;
            // Whole blocks are made in one piece.
            while block == Block::Whole && to < sections.len() && sections[to].3 == Block::Whole {
                end = sections[to].1;
                to += 1;
            }
            let mut luck = Luck(mixed(index as u32) ^ way);
            match block {
                Block::Whole => {
                    let ends = [start, end].map(station);
                    let outlines = [&ends[0], &ends[1]].map(|it| outline(it.1));
                    let [first, second] = ends;
                    self.loft(&[first.0, second.0], &[&outlines[0], &outlines[1]], false);
                }
                Block::Chopped { from, to } => {
                    let along = |share: f32| start + (end - start) * share;
                    for (a, b) in [(0.0, from), (to, 1.0)] {
                        if b - a > 0.01 {
                            let ends = [along(a), along(b)].map(station);
                            let outlines = [&ends[0], &ends[1]].map(|it| outline(it.1));
                            let [first, second] = ends;
                            self.loft(&[first.0, second.0], &[&outlines[0], &outlines[1]], false);
                        }
                    }
                    // Between them it is cut off at an angle, never quite straight.
                    let count = 3 + (luck.next() * 3.0) as usize;
                    let (deep, low) = (luck.range(0.075, 0.165), luck.range(0.015, 0.075));
                    let mut row = Vec::new();
                    for step in 0..=count {
                        let share = step as f32 / count as f32;
                        let (frame, high) = station(along(from + (to - from) * share));
                        // At an end inside of the block the cut runs out steeply.
                        let inner = (step == 0 && from > 0.0) || (step == count && to < 1.0);
                        let strength = if inner { 0.35 } else { 1.0 };
                        let back = (deep * strength * luck.range(0.75, 1.25)).min(wide - 0.02);
                        let front = high - (high - low) * strength * luck.range(0.8, 1.1);
                        let kink = vec2(0.5 * back + luck.range(-0.012, 0.012), 0.5 * (high + front) + luck.range(-0.016, 0.010));
                        row.push((frame, [vec2(wide, high), vec2(back, high), kink, vec2(0.004, front.max(0.0)), vec2(0.0, FOOT)]));
                    }
                    self.facets(&row, stone);
                    let at = station(along(0.5 * (from + to))).0;
                    let out = vec2(at.right.x, at.right.z);
                    crumbs.push(Crumbs { at: at.place, out, seed: luck.0 });
                }
                Block::Shifted { .. } | Block::Leaning(_) => {
                    let twist = luck.range(-0.010, 0.010);
                    let moved = |t: f32, twist: f32| {
                        let (frame, high) = station(t);
                        let mut points = vec![(vec2(wide, FOOT), material::CONCRETE)];
                        let back = outline(high).into_iter().enumerate();
                        points.extend(back.map(|(index, (at, stuff))| (at, if index == 0 { material::CONCRETE } else { stuff })));
                        for (at, _) in &mut points {
                            *at = match block {
                                Block::Leaning(lean) => {
                                    // Over the edge of its foot.
                                    let (sin, cos) = (lean + 2.0 * twist).sin_cos();
                                    vec2(at.x * cos - at.y * sin - 0.012, at.x * sin + at.y * cos - 0.010)
                                }
                                Block::Shifted { aside, lean, drop } => {
                                    let (sin, cos) = lean.sin_cos();
                                    let x = at.x - wide;
                                    let turned = vec2(x * cos - at.y * sin, x * sin + at.y * cos);
                                    turned + vec2(wide - (aside + twist).max(0.0), -drop)
                                }
                                _ => *at,
                            };
                        }
                        (frame, points)
                    };
                    let (first, one) = moved(start, twist);
                    let (second, two) = moved(end, -twist);
                    self.stop(&first, &one, -1.0);
                    self.stop(&second, &two, 1.0);
                    self.loft(&[first, second], &[&one, &two], false);
                    self.joint(station, start, end, wide);
                    if luck.next() < 0.6 {
                        let at = station(0.5 * (start + end)).0;
                        let out = vec2(at.right.x, at.right.z);
                        crumbs.push(Crumbs { at: at.place, out, seed: luck.0 });
                    }
                }
            }
            // Next to one that broke or moved one sees where a block ends.
            if matches!(block, Block::Whole | Block::Chopped { .. }) {
                let open = |index: i32| state(index) != Block::Whole;
                let before = if span > 0.0 { -1 } else { 1 };
                for (t, side) in [(start, -1.0), (end, 1.0)] {
                    let cut = t > 0.0 && t < 1.0;
                    let this = index_at((t - side * 0.02).clamp(0.0, 1.0));
                    let next = this + if side < 0.0 { before } else { -before };
                    if cut && open(next) {
                        let (frame, high) = station(t);
                        self.stop(&frame, &outline(high), side);
                    }
                }
            }
            from = to;
        }
    }

    /// What one sees behind a block that moved: the edge of the pavement, and the
    /// earth below it.
    fn joint(&mut self, station: &dyn Fn(f32) -> (Frame, f32), start: f32, end: f32, wide: f32) {
        let ends = [start, end].map(station);
        let outlines = [&ends[0], &ends[1]].map(|(_, high)| {
            [
                (vec2(wide, *high), material::EDGE),
                (vec2(wide - 0.004, 0.30 * high), material::EDGE),
                (vec2(wide - 0.11, 0.24 * high), material::RUBBLE),
            ]
        });
        let [first, second] = ends;
        self.loft(&[first.0, second.0], &[&outlines[0], &outlines[1]], false);
    }

    /// Closes the end of a block. `side` is 1 at its far end and -1 at its start.
    fn stop(&mut self, frame: &Frame, outline: &[(Vec2, u32)], side: f32) {
        let ahead = vec3(frame.right.z, 0.0, -frame.right.x) * side;
        // Closed at the bottom of its back, if that is not part of the outline.
        let (top, foot) = (outline[0].0, outline[outline.len() - 1].0);
        let back = if top.y > 0.02 { vec2(top.x, FOOT) } else { 0.5 * (top + foot) };
        let corners: Vec<Corner> = std::iter::once(back)
            .chain(outline.iter().map(|it| it.0))
            .map(|at| Corner {
                position: (frame.place + frame.right * at.x + Vec3::Y * at.y).to_array(),
                material: material::CONCRETE,
                normal: packed(ahead),
                along: frame.along,
                across: at.x,
            })
            .collect();
        let count = corners.len() as u32;
        let fan: Vec<[u32; 3]> = (1..count - 1).map(|it| [0, it, it + 1]).collect();
        self.add(&corners, &fan);
    }

    /// What fell off a block and nobody swept up.
    fn scatter(&mut self, it: &Crumbs) {
        let mut luck = Luck(it.seed);
        let out = vec3(it.out.x, 0.0, it.out.y);
        let ahead = vec3(out.z, 0.0, -out.x);
        for _ in 0..3 + (luck.next() * 5.0) as u32 {
            // Close to its foot, the small ones a little further.
            let size = 0.008 + 0.026 * luck.next().powi(2);
            let far = luck.range(0.02, 0.26 - 4.0 * size);
            let at = it.at - out * far + ahead * luck.range(-0.34, 0.34);
            self.stone(at + Vec3::Y * 0.3 * size, size, &mut luck);
        }
    }

    /// The faces of a break, each of them flat: from place to place along a kerb,
    /// and from its back to its foot. The first and the last ones are what is
    /// left of the paint, the others bare concrete.
    fn facets(&mut self, row: &[(Frame, [Vec2; 5])], paint: u32) {
        let place = |(frame, points): &(Frame, [Vec2; 5]), index: usize| {
            frame.place + frame.right * points[index].x + Vec3::Y * points[index].y
        };
        for pair in row.windows(2) {
            for side in 0..4 {
                let [a, b] = [side, side + 1].map(|it| place(&pair[0], it));
                let [c, d] = [side, side + 1].map(|it| place(&pair[1], it));
                let bare = side == 1 || side == 2;
                for (corners, order) in [([a, c, b], 0), ([b, c, d], 1)] {
                    let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or(Vec3::Y);
                    let out = Vec3::Y - pair[0].0.right;
                    let normal = if normal.dot(out) < 0.0 { -normal } else { normal };
                    let along = [pair[0].0.along, pair[1].0.along][order];
                    let corners = corners.map(|it| Corner {
                        position: it.to_array(),
                        material: if bare { material::CONCRETE } else { paint },
                        normal: packed(normal),
                        along,
                        across: 0.0,
                    });
                    self.add(&corners, &[[0, 1, 2]]);
                }
            }
        }
    }

    /// A lump of concrete with worn corners: a ball of twenty triangles that
    /// somebody has kicked.
    fn stone(&mut self, middle: Vec3, size: f32, luck: &mut Luck) {
        let turn = Quat::from_rotation_y(luck.range(0.0, std::f32::consts::TAU)) * Quat::from_rotation_x(luck.range(-0.6, 0.6));
        let flat = vec3(luck.range(0.8, 1.3), luck.range(0.5, 0.85), luck.range(0.75, 1.1));
        // The corners of an icosahedron: two poles, and two rings of five.
        let mut corners = Vec::with_capacity(12);
        for index in 0..12 {
            let way = match index {
                0 => Vec3::Y,
                11 => Vec3::NEG_Y,
                _ => {
                    let upper = index <= 5;
                    let angle = ((index - 1) % 5) as f32 * 1.2566 + if upper { 0.0 } else { 0.6283 };
                    vec3(angle.cos() * 0.894, if upper { 0.447 } else { -0.447 }, angle.sin() * 0.894)
                }
            };
            let at = turn * (way * flat * size * luck.range(0.72, 1.22));
            corners.push(Corner {
                position: (middle + at).to_array(),
                material: material::CONCRETE,
                normal: packed((turn * (way / flat)).normalize()),
                along: 0.0,
                across: 0.0,
            });
        }
        let ring = |row: u32, step: u32| 1 + 5 * row + step % 5;
        let triangles: Vec<[u32; 3]> = (0..5)
            .flat_map(|it| {
                let (a, b) = (ring(0, it), ring(0, it + 1));
                let (c, d) = (ring(1, it), ring(1, it + 1));
                [[0, b, a], [a, b, c], [b, d, c], [11, c, d]]
            })
            .collect();
        self.add(&corners, &triangles);
    }
}

type Edge = (f32, usize, f32, bool);

/// Moves a place onto the outline of the roads.
fn onto_outline(edge: &dyn Fn(Vec2) -> Option<Edge>, mut at: Vec2) -> Option<End> {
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
    let (_, way, along, right) = edge(at)?;
    Some(End { place: at, out, along, way, right })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Id, Road, RoadKind, RoadPoint};

    /// The kerbs of one straight street that is so worn, as seen from close by.
    fn street(wear: f32) -> Structures {
        let points = [-150.0, 150.0].map(|x| RoadPoint { place: vec2(x, 0.0), height: 0.0, bridge: false, tunnel: false });
        let road = Road { id: Id(5), wear, ..Road::new(RoadKind::Street, points.to_vec()) };
        let network = Network::new(&[road], 1024.0);
        let ground = HeightField::level(1024.0, 1025);
        let mut made = Structures::new(&network, &ground, None);
        assert_eq!(made.worn.is_empty(), wear == 0.0);
        let parts: Vec<Structures> = made.worn.iter().map(|it| it.made(&network, &ground)).collect();
        if !parts.is_empty() {
            // Far away it takes a fraction of the corners.
            let close: usize = parts.iter().map(|it| it.corners.len()).sum();
            assert!(close > 3 * made.corners.len(), "{close} {}", made.corners.len());
            made.corners = parts.into_iter().flat_map(|it| it.corners).collect();
        }
        made
    }

    #[test]
    fn blocks_of_worn_streets_are_a_little_off_and_those_of_new_ones_are_not() {
        let kinds = |made: &Structures, stuff: u32| made.corners.iter().filter(|it| it.material & 255 == stuff).count();
        let (fresh, worn) = (street(0.0), street(0.6));
        assert_eq!(kinds(&fresh, material::RUBBLE), 0);
        assert!(kinds(&worn, material::RUBBLE) > 30);
        assert!(kinds(&worn, material::KERB) > 1000);
        // None of them lies in the road.
        let beside = |it: &&Corner| it.material & 255 == material::KERB && it.position[0].abs() < 149.0;
        for it in worn.corners.iter().filter(beside) {
            assert!(it.position[2].abs() > 3.8 - 0.12, "{:?}", it.position);
        }
        // What one walks on stays above the road and below knees, and faces up.
        for it in worn.corners.iter().filter(|it| it.material & 255 == material::BRICKS) {
            assert!((0.04..0.26).contains(&it.position[1]), "{}", it.position[1]);
            assert!(it.normal[1] > 100);
        }
        assert!(worn.corners.iter().flat_map(|it| it.position).all(f32::is_finite));
        // The same street breaks in the same way every time.
        assert_eq!(worn, street(0.6));
    }
}
