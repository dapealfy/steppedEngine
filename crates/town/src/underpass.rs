//! Simpang Tugu Ngurah Rai, after the underpass that opened there in 2018: the
//! bypass runs in a cut between walls of carved panels, and in a tunnel below
//! the roundabout. Naga Anantaboga guard its mouths, which keeps the earth in
//! balance where the road runs below it, and its pillars carry Balinese motifs.
use std::ops::Range;

use crate::dice::Dice;
use crate::mesh::{Detail, Kit, Mesh, Paint, Plant, look};
use crate::statue::{limb, lump};
use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::structures::{PAVEMENT, TUNNEL_CLEARANCE, TUNNEL_MOUTH, TUNNEL_TOP, TUNNEL_WALL};
use studio_core::{HeightField, Lamp, Network, Oval, Scene};

const WALL: Paint = Paint::new(look::PLASTER, [206, 205, 196]).aged(0.12);
const CLAY: Paint = Paint::new(look::BRICK, crate::style::BRICKS[0]).aged(0.18);
const DARK: Paint = Paint::new(look::ROCK, [61, 65, 66]);
const STONE: Paint = Paint::new(look::PARAS, crate::style::PARAS[1]);
const PALE_STONE: Paint = Paint::new(look::PARAS, crate::style::PARAS[2]);
const CARVED: Paint = Paint::new(look::CARVED, crate::style::PARAS[0]).aged(0.2);
const GOLD: Paint = Paint::new(look::PAINT, [222, 174, 74]).with([175, 0, 0]);
const LIGHT: Paint = Paint::new(look::LAMP, [255, 226, 164]);
const BANK: Paint = Paint::new(look::LAWN, [104, 122, 64]).with([1, 0, 0]);
const PAVING: Paint = Paint::new(look::PAVERS, [150, 146, 136]).aged(0.15);
const CEILING: Paint = Paint::new(look::PLASTER, [214, 212, 204]).aged(0.08);
const BRONZE: Paint = Paint::new(look::COPPER, [104, 80, 54]).with([24, 0, 0]).aged(0.45);
const TILE: Paint = Paint::new(look::TILES, [160, 98, 72]).aged(0.25);
// Carved panels of soft grey stone, where the walls are tall.
const RELIEF: Paint = Paint::new(look::PANEL, crate::style::PARAS[0]).aged(0.3);

/// What the road through it is called in the scene.
pub const NAME: &str = "Underpass Simpang Tugu Wira";
/// Walls hold the land back where the road lies at least this deep below it.
const SHALLOWEST: f32 = 0.6;
/// Metres between the stations of the walls, and how much of them is built in
/// one piece.
const ROW: f32 = 2.0;
const PIECE: usize = 20;
/// Pillars stand between the two directions in the tunnel, so many rows apart.
const PILLARS: usize = 4;

#[derive(Clone, Debug)]
pub struct Crossing {
    /// The road through it, in the network of the scene.
    pub way: usize,
    tunnel: Range<f32>,
    /// Where the first station of the walls lies, in metres along the road.
    first: f32,
    /// At every station, on its left and on its right: how high the land behind
    /// the wall lies, and how far from the middle of the road the bank reaches,
    /// up to the pavement of the next road or the ground as it is.
    behind: Vec<[(f32, f32); 2]>,
    /// Taman Bundaran Ngurah Rai, the park in the middle of the roundabout.
    park: Park,
    /// The tops of its two mouths.
    mouths: [Mouth; 2],
}

/// The top of a mouth: paving from its parapet to the pavement of the ring, as
/// high as the land and the block of concrete below it.
#[derive(Clone, Debug)]
struct Mouth {
    along: f32,
    /// 1 where the road goes into the tunnel, -1 where it comes out.
    inward: f32,
    level: f32,
    /// How far the paving reaches into the tunnel from the parapet, at every
    /// metre across from one bank to the other, and where the first one lies.
    depths: Vec<f32>,
    first: f32,
}

impl Mouth {
    fn new(network: &Network, way: usize, heights: &HeightField, (along, inward): (f32, f32), land: f32, reach: [f32; 2]) -> Self {
        let road = &network.ways[way];
        let wall = road.half + TUNNEL_WALL;
        let at = road.course.at(along);
        let into = at.ahead * inward;
        // As high as the block that the core puts behind every mouth.
        let inside = road.course.at(along + inward * (TUNNEL_MOUTH + 0.5));
        let block = [-1.0, 0.0, 1.0]
            .map(|share| inside.place + inside.right() * share * wall)
            .map(|it| heights.height(it.x, it.y))
            .into_iter()
            .fold(at.height + TUNNEL_TOP, f32::max)
            + 0.1;
        let first = -reach[0].floor();
        let depths = (0..=(reach[0].floor() + reach[1].floor()) as usize)
            .map(|step| {
                let across = at.place + at.right() * (first + step as f32);
                let mut depth = 0.5;
                while depth < 16.0 {
                    let place = across + into * depth;
                    let near = network.at_without(place, way);
                    if near.is_some_and(|it| it.edge < PAVEMENT - 0.05) {
                        break;
                    }
                    depth += 0.25;
                }
                depth
            })
            .collect();
        Self { along, inward, level: land.max(block) + 0.03, depths, first }
    }
}

/// What stands in the park: the statue of I Gusti Ngurah Rai on its plinth,
/// facing the road from the airport, the police post on its north side, a
/// pavilion, and paved walks between them. Each with the ground below it.
#[derive(Clone, Debug)]
struct Park {
    statue: Vec3,
    faces: Vec2,
    post: Vec3,
    pavilion: Vec3,
    walk: Vec<Vec3>,
}

impl Park {
    fn new(heights: &HeightField) -> Self {
        let oval = Oval::NGURAH_RAI;
        let on_ground = |offset: Vec2| {
            let place = oval.centre + offset;
            vec3(place.x, heights.height(place.x, place.y), place.y)
        };
        let statue = on_ground(vec2(17.0, -11.0));
        // It faces the road that comes from the airport.
        let road = oval.at(287.0);
        let faces = (road - vec2(statue.x, statue.z)).normalize();
        let post = on_ground(vec2(17.0, -36.0));
        let pavilion = on_ground(vec2(-36.0, -31.0));
        // A walk from the post past the statue to the south, east of the tunnel.
        let walk = [vec2(17.0, -31.0), vec2(17.0, -20.0), vec2(17.0, -2.0), vec2(13.0, 18.0), vec2(9.0, 36.0)]
            .map(on_ground)
            .to_vec();
        Self { statue, faces, post, pavilion, walk }
    }

    /// Whether a place lies on its plaza, its paths or below its buildings.
    fn covers(&self, place: Vec2) -> bool {
        let flat = |it: Vec3| vec2(it.x, it.z);
        place.distance(flat(self.statue)) < 9.8
            || place.distance(flat(self.post)) < 4.8
            || place.distance(flat(self.pavilion)) < 9.0
            || self.walk.windows(2).any(|it| beside(place, it[0], it[1]) < 2.3)
    }

    fn bounds(&self) -> (Vec2, Vec3, Vec3) {
        let oval = Oval::NGURAH_RAI;
        let low = vec3(oval.centre.x - oval.axes.x, self.statue.y - 3.0, oval.centre.y - oval.axes.y);
        let high = vec3(oval.centre.x + oval.axes.x, self.statue.y + 14.0, oval.centre.y + oval.axes.y);
        (oval.centre, low, high)
    }
}

impl Crossing {
    pub fn find(scene: &Scene, network: &Network, heights: &HeightField) -> Option<Self> {
        let id = scene.roads.iter().find(|it| it.visible && it.name == NAME)?.id;
        let way = network.ways.iter().position(|it| it.id == id)?;
        let road = &network.ways[way];
        let tunnel = road.tunnels.first()?.clone();
        let wall = road.half + TUNNEL_WALL;
        let land = |along: f32, side: f32| {
            let at = road.course.at(along);
            let mut out = wall + 1.0;
            while out < wall + 22.0 {
                let place = at.place + at.right() * side * out;
                let near = network.at_without(place, way);
                if let Some(near) = near.filter(|it| it.edge < PAVEMENT + 0.1) {
                    return (near.station.height + 0.12, out - 0.05);
                }
                out += 0.5;
            }
            let place = at.place + at.right() * side * (wall + 13.0);
            (heights.height(place.x, place.y), wall + 13.0)
        };
        let deep = |along: f32| {
            let road = road.course.at(along).height;
            [-1.0, 1.0].map(|side| land(along, side).0 - road).into_iter().fold(f32::MIN, f32::max)
        };
        // From the mouths outwards, as long as the road lies deep enough.
        let mut first = tunnel.start;
        while first > ROW && deep(first - ROW) > SHALLOWEST {
            first -= ROW;
        }
        let mut last = tunnel.end;
        while last < road.course.length - ROW && deep(last + ROW) > SHALLOWEST {
            last += ROW;
        }
        let rows = ((last - first) / ROW).ceil() as usize;
        let behind: Vec<[(f32, f32); 2]> = (0..=rows)
            .map(|row| {
                let along = first + row as f32 * ROW;
                [-1.0, 1.0].map(|side| land(along, side))
            })
            .collect();
        let park = Park::new(heights);
        let row = |along: f32| (((along - first) / ROW).round() as usize).min(behind.len() - 1);
        let mouths = [(tunnel.start, 1.0), (tunnel.end, -1.0)].map(|(along, inward)| {
            let sides: [(f32, f32); 2] = behind[row(along)];
            let land = sides[0].0.max(sides[1].0);
            Mouth::new(network, way, heights, (along, inward), land, [sides[0].1, sides[1].1])
        });
        Some(Self { way, tunnel, first, behind, park, mouths })
    }

    /// How many pieces it is built in: those of its walls, and the park last.
    pub fn pieces(&self) -> usize {
        self.walls() + 1
    }

    fn walls(&self) -> usize {
        (self.behind.len() - 1).div_ceil(PIECE)
    }

    /// The middle of a piece and a box around it.
    pub fn bounds(&self, network: &Network, piece: usize) -> (Vec2, Vec3, Vec3) {
        if piece == self.walls() {
            return self.park.bounds();
        }
        let road = &network.ways[self.way];
        let rows = self.rows(piece);
        let reach = road.half + TUNNEL_WALL + 24.0;
        let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
        for row in rows.start..=rows.end {
            let at = road.course.at(self.along(row));
            let land = self.behind[row][0].0.max(self.behind[row][1].0);
            low = low.min(vec3(at.place.x - reach, at.height - 1.0, at.place.y - reach));
            high = high.max(vec3(at.place.x + reach, land + 2.0, at.place.y + reach));
        }
        let middle = road.course.at(self.along((rows.start + rows.end) / 2)).place;
        (middle, low, high)
    }

    fn rows(&self, piece: usize) -> Range<usize> {
        piece * PIECE..((piece + 1) * PIECE).min(self.behind.len() - 1)
    }

    fn along(&self, row: usize) -> f32 {
        self.first + row as f32 * ROW
    }

    /// Whether a place lies in the cut, between its walls or on the banks behind
    /// them, or on the plaza and paths of the park: nothing grows there that is
    /// not planted.
    pub fn covers(&self, network: &Network, place: Vec2) -> bool {
        if self.park.covers(place) {
            return true;
        }
        let road = &network.ways[self.way];
        let Some((along, across)) = road.course.nearest(place) else {
            return false;
        };
        let row = ((along - self.first) / ROW).round();
        if row < 0.0 || row as usize >= self.behind.len() {
            return false;
        }
        // Above the tunnel the park goes on, but not on the tops of its mouths.
        let deepest = |mouth: &Mouth| mouth.depths.iter().copied().fold(0.0, f32::max) + 1.0;
        let inside = (self.tunnel.start + deepest(&self.mouths[0])..self.tunnel.end - deepest(&self.mouths[1]))
            .contains(&along);
        let reach = self.behind[row as usize][usize::from(across > 0.0)].1;
        !inside && across.abs() < reach + 0.5
    }

    /// The trees of the park: a wood in its eastern half, as in the real one,
    /// and a few on the lawn in the west, none above the tunnel.
    pub fn trees(&self, network: &Network, heights: &HeightField) -> Vec<Plant> {
        let oval = Oval::NGURAH_RAI;
        let course = &network.ways[self.way].course;
        let mut dice = Dice::new(1946);
        let mut plants = Vec::new();
        let statue = vec2(self.park.statue.x, self.park.statue.z);
        let step = 6.5;
        let mut z = oval.centre.y - oval.axes.y;
        while z < oval.centre.y + oval.axes.y {
            let mut x = oval.centre.x - oval.axes.x;
            while x < oval.centre.x + oval.axes.x {
                let place = vec2(x + dice.range(-2.5, 2.5), z + dice.range(-2.5, 2.5));
                x += step;
                let inside = oval.share(place, -0.5 * oval.width - 4.5) < 1.0;
                let east = place.x > oval.centre.x + 2.0;
                let tunnel = course.nearest(place).is_some_and(|it| it.1.abs() < 13.0);
                let clear = place.distance(statue) > 13.0
                    && place.distance(vec2(self.park.post.x, self.park.post.z)) > 8.0
                    && place.distance(vec2(self.park.pavilion.x, self.park.pavilion.z)) > 11.0
                    && self.park.walk.windows(2).all(|it| beside(place, it[0], it[1]) > 4.5);
                if !inside || tunnel || !clear || (!east && !dice.chance(0.12)) {
                    continue;
                }
                let size = dice.range(0.0, 1.0);
                let (asset, low, high) = if east {
                    dice.weigh(&[(("round_tree", 0.62, 0.86), 3.0), (("canopy_tree", 0.46, 0.6), 2.0), (("slim_tree", 0.9, 1.15), 1.0)])
                } else {
                    dice.weigh(&[(("frangipani", 0.9, 1.2), 2.0), (("round_tree", 0.5, 0.7), 1.0)])
                };
                let scale = low + (high - low) * size;
                plants.push(Plant {
                    asset,
                    form: dice.range(0.0, 1000.0) as u32,
                    place: vec3(place.x, heights.height(place.x, place.y), place.y),
                    scale,
                    turn: dice.range(0.0, std::f32::consts::TAU),
                });
            }
            z += step;
        }
        plants
    }

    pub fn draw(&self, mesh: &mut Mesh, detail: Detail, piece: usize, network: &Network) {
        if piece == self.walls() {
            return self.park.draw(mesh, detail);
        }
        let road = &network.ways[self.way];
        let wall = road.half + TUNNEL_WALL;
        let mut k = Kit::new(mesh, detail, Vec3::ZERO, Vec2::NEG_Y);
        // The kit's positive z points north.
        let point = |along: f32, x: f32, y: f32| {
            let at = road.course.at(along);
            let p = at.place + at.right() * x;
            vec3(p.x, y, -p.y)
        };
        let height = |along: f32| road.course.at(along).height;
        let rows = self.rows(piece);
        for row in rows.clone() {
            let (a, b) = (self.along(row), self.along(row + 1));
            let mid = 0.5 * (a + b);
            let covered = self.tunnel.contains(&mid);
            for (index, side) in [-1.0, 1.0].into_iter().enumerate() {
                let x = side * wall;
                let normal = point(mid, 0.0, 0.0) - point(mid, x, 0.0);
                if covered {
                    tunnel_wall(&mut k, &point, &height, [a, b], x, normal);
                    continue;
                }
                let land = |row: usize| self.behind[row][index].0;
                let [top_a, top_b] = [land(row), land(row + 1)].map(|it| it + 0.15);
                let low = |along: f32| point(along, x, height(along) - 0.5);
                k.face([low(a), low(b), point(b, x, top_b), point(a, x, top_a)], normal, 0.88, WALL);
                // A skirting of dark stone, a frieze of carved panels in the middle,
                // and a cornice below the coping.
                let skirt = |along: f32, up: f32| point(along, x - side * 0.03, height(along) + up);
                k.face([skirt(a, -0.5), skirt(b, -0.5), skirt(b, 0.75), skirt(a, 0.75)], normal, 0.6, DARK);
                let foot = |along: f32| height(along) + 1.0;
                let (head_a, head_b) = (top_a - 1.1, top_b - 1.1);
                if k.sees(1.0) && head_a - foot(a) > 1.0 && head_b - foot(b) > 1.0 {
                    let face = x - side * 0.04;
                    let tiers = ((0.5 * (head_a + head_b) - foot(mid)) / 2.0).round().max(1.0);
                    k.quad(
                        [point(a, face, foot(a)), point(b, face, foot(b)), point(b, face, head_b), point(a, face, head_a)],
                        normal,
                        [vec2(0.0, tiers), vec2(1.0, tiers), vec2(1.0, 0.0), vec2(0.0, 0.0)],
                        [0.8; 4],
                        RELIEF,
                    );
                    let face = x - side * 0.1;
                    k.beam(point(a, face, head_a + 0.2), point(b, face, head_b + 0.2), 0.22, 0.16, STONE);
                    k.beam(point(a, face, foot(a) - 0.12), point(b, face, foot(b) - 0.12), 0.18, 0.12, STONE);
                }
                // The coping, a balustrade of paras and brick, and the bank behind it.
                let coping = |along: f32, top: f32| point(along, x + side * 0.1, top + 0.12);
                k.beam(coping(a, top_a), coping(b, top_b), 0.5, 0.24, STONE);
                let rail = |along: f32, top: f32| point(along, x + side * 0.1, top + 0.95);
                k.beam(rail(a, top_a), rail(b, top_b), 0.16, 0.14, CLAY);
                k.post(point(a, x + side * 0.1, top_a + 0.24), vec3(0.2, 0.86, 0.2), STONE);
                if k.sees(0.5) {
                    for step in 1..5 {
                        let along = a + step as f32 * 0.4;
                        let top = top_a + (top_b - top_a) * step as f32 * 0.2;
                        k.post(point(along, x + side * 0.1, top + 0.24), vec3(0.07, 0.65, 0.07), PALE_STONE);
                    }
                }
                let reach = |row: usize| self.behind[row][index].1;
                let bank = |along: f32, out: f32, top: f32| point(along, side * out, top - 0.03);
                k.face(
                    [bank(a, wall + 0.35, top_a), bank(b, wall + 0.35, top_b), bank(b, reach(row + 1), top_b), bank(a, reach(row), top_a)],
                    Vec3::Y,
                    1.0,
                    BANK,
                );
                // Lamps on the walls, between the panels.
                if row % 6 == 0 && top_a - height(a) > 2.5 {
                    let at = road.course.at(mid);
                    let foot = at.place + at.right() * (x - side * 0.2);
                    let mut lamp = Kit::new(&mut *k.mesh, detail, vec3(foot.x, top_a - 1.55, foot.y), at.ahead);
                    lamp.lamp(Vec3::X * (-side * 0.4), Lamp::WARM * 4.0, 9.0);
                    lamp.post(Vec3::ZERO, vec3(0.38, 0.26, 0.38), DARK);
                    lamp.post(vec3(-side * 0.18, -0.05, 0.0), vec3(0.2, 0.14, 0.2), LIGHT);
                }
            }
            if covered {
                let ceiling = |along: f32| height(along) + TUNNEL_CLEARANCE - 0.02;
                k.face(
                    [point(a, -wall, ceiling(a)), point(b, -wall, ceiling(b)), point(b, wall, ceiling(b)), point(a, wall, ceiling(a))],
                    Vec3::NEG_Y,
                    0.35,
                    CEILING,
                );
                let ceiling = |along: f32| height(along) + TUNNEL_CLEARANCE - 0.06;
                for x in [-4.3, 4.3] {
                    if row % 3 == 0 {
                        k.glows(Lamp { haze: 0.0, ..Lamp::new(point(mid, x, ceiling(mid) - 0.2), vec3(1.0, 0.86, 0.60) * 5.0, 10.0) });
                    }
                    k.beam(point(a, x, ceiling(a)), point(b - 0.4, x, ceiling(b)), 0.3, 0.08, LIGHT);
                }
                if row % PILLARS == 0 {
                    let at = road.course.at(mid);
                    pillar(&mut Kit::new(&mut *k.mesh, detail, vec3(at.place.x, at.height, at.place.y), at.ahead));
                }
            }
        }
        // The mouths, each with the piece that holds it.
        for mouth in &self.mouths {
            let row = ((mouth.along - self.first) / ROW).round() as usize;
            if !rows.contains(&row.min(self.behind.len() - 2)) {
                continue;
            }
            let at = road.course.at(mouth.along);
            let into = at.ahead * mouth.inward;
            let front = at.place - into * 0.35;
            let mut portal = Kit::new(&mut *k.mesh, detail, vec3(front.x, mouth.level - 0.03 + 0.15, front.y), into);
            facade(&mut portal, wall, mouth.level + 0.12 - at.height);
            // Paving on the top of the mouth, from the parapet to the ring.
            let top = |across: f32, depth: f32| {
                let p = at.place + at.right() * across + into * depth;
                vec3(p.x, mouth.level, -p.y)
            };
            for (step, pair) in mouth.depths.windows(2).enumerate() {
                let x = mouth.first + step as f32;
                k.face([top(x, -0.1), top(x + 1.0, -0.1), top(x + 1.0, pair[1]), top(x, pair[0])], Vec3::Y, 1.0, PAVING);
            }
        }
    }
}

/// The wall of the tunnel on one side: carved panels above a skirting of dark
/// stone, and a band of paras below the ceiling.
fn tunnel_wall(
    k: &mut Kit<'_>,
    point: &dyn Fn(f32, f32, f32) -> Vec3,
    height: &dyn Fn(f32) -> f32,
    [a, b]: [f32; 2],
    x: f32,
    normal: Vec3,
) {
    let side = x.signum();
    let face = |along: f32, out: f32, up: f32| point(along, x - side * out, height(along) + up);
    k.face([face(a, 0.03, -0.1), face(b, 0.03, -0.1), face(b, 0.03, 0.9), face(a, 0.03, 0.9)], normal, 0.5, DARK);
    if k.sees(1.0) {
        k.quad(
            [face(a, 0.04, 0.9), face(b, 0.04, 0.9), face(b, 0.04, 4.0), face(a, 0.04, 4.0)],
            normal,
            [vec2(0.0, 2.0), vec2(1.0, 2.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
            [0.55; 4],
            RELIEF,
        );
        k.beam(face(a, 0.1, 4.25), face(b, 0.1, 4.25), 0.2, 0.5, STONE);
        k.beam(face(a, 0.08, 0.95), face(b, 0.08, 0.95), 0.16, 0.1, STONE);
    }
}

/// A pillar between the two directions, of brick with bands of carved paras at
/// its foot, in its middle and under the ceiling. The kit stands on the road
/// and looks along it.
fn pillar(k: &mut Kit<'_>) {
    let tall = TUNNEL_CLEARANCE;
    k.post(Vec3::ZERO, vec3(0.9, tall, 1.5), CLAY);
    for (low, high, wide, paint) in [
        (0.0, 0.7, 1.1, STONE),
        (2.1, 2.9, 1.0, CARVED),
        (tall - 0.9, tall - 0.3, 1.05, CARVED),
        (tall - 0.3, tall, 1.25, STONE),
    ] {
        k.post(Vec3::Y * low, vec3(wide, high - low, wide + 0.55), paint);
    }
}

// The headwall of a mouth: brick between paras, with a carved panel on the pier
// between the two directions, and over each of them Naga Anantaboga with a gilt
// collar, his head raised at the outer side, and a lotus of gold above the pier.
// The kit stands on the top of the wall, its depth into the tunnel.
fn facade(k: &mut Kit<'_>, half: f32, depth: f32) {
    let lintel = depth - TUNNEL_CLEARANCE;
    k.block_shaded(
        vec3(-half - 0.3, -lintel - 0.05, -0.28),
        vec3(half + 0.3, 0.78, 0.45),
        CLAY,
        [0.82, 1.],
        true,
    );
    k.post(vec3(0., 0.78, 0.), vec3(2. * half + 0.8, 0.13, 0.78), STONE);
    k.post(vec3(0., -depth, 0.), vec3(1.62, depth - lintel, 1.), CLAY);
    k.panel(vec2(-0.53, -0.515), vec2(0.53, -0.515), 1.25 - depth, -lintel - 0.4, STONE);
    for (height, w) in [(-lintel - 0.39, 1.96), (-lintel - 0.2, 2.38), (-lintel - 0.01, 2.86)] {
        k.post(vec3(0., height, 0.), vec3(w, 0.29, 1.18), DARK);
    }
    // The band of the lintel and the body of the naga keep to its middle.
    let middle = 0.5 * (0.78 - lintel);
    for side in [-1., 1.] {
        let line: Vec<_> = (0..=40)
            .map(|i| {
                let t = i as f32 / 40.;
                vec3(
                    side * (0.22 + t * (half - 0.84)),
                    middle - 0.3 * (lintel + 0.78) * (t * std::f32::consts::TAU).cos() * 0.5,
                    -0.52,
                )
            })
            .collect();
        k.tube(&line, &[0.33; 41], 10, STONE);
        for i in 1..40 {
            let p = line[i];
            if i % 10 == 0 {
                k.tube(&[line[i - 1], line[i]], &[0.38, 0.38], 10, GOLD);
            } else if k.sees(1.) {
                k.crest(p + vec3(0., 0.2, -0.09), Vec2::NEG_Y, 0.18, STONE);
            }
        }
        let head = line[40];
        k.crest(head, Vec2::NEG_Y, 1.15, DARK);
        k.horn(head + Vec3::Y * 0.3, Vec2::X * side, 0.72, GOLD);
        k.post(head + vec3(0., 0.2, -0.36), Vec3::splat(0.16), GOLD);
        let x = side * half * 0.53;
        k.band(vec2(x - 1.35, -0.32), vec2(x + 1.35, -0.32), -lintel + 0.2, -lintel + 0.67, 0, STONE);
        for j in 0..5 {
            let u = side * (1.4 + j as f32 * 1.53);
            k.post(vec3(u, -lintel - 0.1, 0.1), vec3(0.29, 0.13, 0.39), LIGHT);
        }
    }
    k.crest(vec3(0., middle - 0.2, -0.63), Vec2::NEG_Y, 1.45, GOLD);
}

impl Park {
    fn draw(&self, mesh: &mut Mesh, detail: Detail) {
        let mut k = Kit::new(mesh, detail, self.statue, -self.faces);
        plinth(&mut k);
        let mut figure = k.at(Vec3::Y * PLINTH, 0.0);
        ngurah_rai(&mut figure);
        let mut k = Kit::new(mesh, detail, self.post, vec2(0.0, 1.0));
        police_post(&mut k);
        let mut k = Kit::new(mesh, detail, self.pavilion, vec2(0.0, 1.0));
        pavilion(&mut k);
        // The walks, four metres wide, a hand above the ground.
        let mut k = Kit::new(mesh, detail, Vec3::ZERO, Vec2::NEG_Y);
        for pair in self.walk.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let along = vec2(b.x - a.x, b.z - a.z).normalize();
            let side = vec2(-along.y, along.x) * 2.0;
            let corner = |at: Vec3, sign: f32| vec3(at.x + side.x * sign, at.y + 0.06, -(at.z + side.y * sign));
            k.face([corner(a, -1.0), corner(b, -1.0), corner(b, 1.0), corner(a, 1.0)], Vec3::Y, 1.0, PAVING);
        }
    }
}

/// How far a place lies from the line between two others.
fn beside(place: Vec2, a: Vec3, b: Vec3) -> f32 {
    let (a, b) = (vec2(a.x, a.z), vec2(b.x, b.z));
    let t = ((place - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    place.distance(a + (b - a) * t)
}

/// How high the plinth of the statue stands above its plaza.
const PLINTH: f32 = 7.1;

/// A plaza of paving, two terraces of paras, and a plinth of brick with paras at
/// its corners, a carved band below its cornice and a dark plaque in front. The
/// kit faces the road, so its front is towards negative z.
fn plinth(k: &mut Kit<'_>) {
    k.block(vec3(-9.0, -0.8, -9.0), vec3(9.0, 0.08, 9.0), PAVING);
    k.block(vec3(-6.0, -0.5, -6.0), vec3(6.0, 0.55, 6.0), STONE);
    k.block(vec3(-6.25, 0.45, -6.25), vec3(6.25, 0.6, 6.25), PALE_STONE);
    k.block(vec3(-4.2, 0.6, -4.2), vec3(4.2, 1.1, 4.2), STONE);
    k.block(vec3(-4.4, 1.0, -4.4), vec3(4.4, 1.15, 4.4), PALE_STONE);
    // Steps up the terraces in front.
    for (step, z) in [(0.0, -6.0), (0.18, -6.3), (0.36, -6.6)] {
        k.block(vec3(-2.2, -0.3, z - 0.3), vec3(2.2, 0.55 - step, z + 0.01), PALE_STONE);
    }
    k.block(vec3(-2.1, 1.15, -2.1), vec3(2.1, 6.6, 2.1), CLAY);
    for x in [-1.0, 1.0] {
        for z in [-1.0, 1.0] {
            k.post(vec3(x * 1.95, 1.15, z * 1.95), vec3(0.7, 5.45, 0.7), STONE);
        }
    }
    k.block(vec3(-2.2, 1.15, -2.2), vec3(2.2, 1.75, 2.2), STONE);
    k.block(vec3(-2.18, 5.55, -2.18), vec3(2.18, 6.25, 2.18), CARVED);
    k.block(vec3(-2.45, 6.25, -2.45), vec3(2.45, 6.6, 2.45), PALE_STONE);
    k.block(vec3(-2.3, 6.6, -2.3), vec3(2.3, 6.85, 2.3), STONE);
    k.block(vec3(-1.4, 6.85, -1.4), vec3(1.4, PLINTH, 1.4), DARK);
    // The plaque, framed in gold.
    k.block(vec3(-1.05, 2.6, -2.16), vec3(1.05, 4.0, -2.1), DARK);
    k.beam(vec3(-1.1, 4.02, -2.17), vec3(1.1, 4.02, -2.17), 0.06, 0.06, GOLD);
    k.beam(vec3(-1.1, 2.58, -2.17), vec3(1.1, 2.58, -2.17), 0.06, 0.06, GOLD);
}

/// I Gusti Ngurah Rai in bronze, four and a half metres tall: in the uniform of
/// the people's army, with a peci on his head and a keris in his belt, his right
/// arm raised towards the road. He faces negative z, so his right is towards
/// negative x.
fn ngurah_rai(k: &mut Kit<'_>) {
    for side in [-1.0, 1.0] {
        let x = side * 0.27;
        // Boots, trousers, and the hips.
        limb(k, &[vec3(x, 0.12, -0.02), vec3(x * 1.05, 0.55, 0.0), vec3(x, 1.15, 0.02), vec3(x * 0.85, 2.15, 0.0)], &[0.17, 0.19, 0.21, 0.29], 12, BRONZE);
        lump(k, vec3(x * 1.05, 0.12, -0.16), vec3(0.17, 0.12, 0.32), 10, BRONZE);
    }
    lump(k, vec3(0.0, 2.25, 0.0), vec3(0.53, 0.3, 0.34), 14, BRONZE);
    // The jacket, open at the collar, and a belt.
    lump(k, vec3(0.0, 2.95, 0.02), vec3(0.56, 0.78, 0.36), 16, BRONZE);
    limb(k, &[vec3(-0.5, 2.43, 0.0), vec3(0.0, 2.4, -0.36), vec3(0.5, 2.43, 0.0)], &[0.06, 0.07, 0.06], 6, DARK);
    lump(k, vec3(0.0, 3.52, 0.0), vec3(0.62, 0.2, 0.34), 12, BRONZE);
    limb(k, &[vec3(0.0, 3.55, 0.0), vec3(0.0, 3.86, 0.0)], &[0.13, 0.12], 10, BRONZE);
    lump(k, vec3(0.0, 4.08, -0.02), vec3(0.23, 0.29, 0.26), 14, BRONZE);
    // The peci, dark and flat on top.
    limb(k, &[vec3(0.0, 4.24, 0.0), vec3(0.0, 4.42, 0.0)], &[0.25, 0.25], 14, DARK);
    // His right arm raised, pointing the way; his left hand on the keris.
    limb(k, &[vec3(-0.6, 3.48, 0.0), vec3(-0.76, 3.72, -0.42), vec3(-0.86, 4.12, -0.92), vec3(-0.9, 4.42, -1.3)], &[0.16, 0.13, 0.11, 0.09], 10, BRONZE);
    lump(k, vec3(-0.91, 4.48, -1.38), vec3(0.09, 0.12, 0.1), 8, BRONZE);
    limb(k, &[vec3(0.6, 3.48, 0.0), vec3(0.72, 2.9, 0.06), vec3(0.55, 2.47, -0.22)], &[0.16, 0.13, 0.1], 10, BRONZE);
    lump(k, vec3(0.5, 2.43, -0.27), vec3(0.1, 0.11, 0.1), 8, BRONZE);
    limb(k, &[vec3(0.42, 2.5, -0.3), vec3(0.62, 2.05, 0.05), vec3(0.74, 1.62, 0.28)], &[0.05, 0.045, 0.03], 6, GOLD);
}

/// The police post on the north side of the statue: white walls, windows all
/// round, and a roof of tiles.
fn police_post(k: &mut Kit<'_>) {
    k.block(vec3(-3.2, -0.5, -2.3), vec3(3.2, 0.25, 2.3), STONE);
    k.block(vec3(-3.0, 0.25, -2.1), vec3(3.0, 3.0, 2.1), WALL);
    k.block(vec3(-3.02, 1.2, -2.12), vec3(3.02, 2.3, 2.12), DARK);
    k.block(vec3(-3.5, 3.0, -2.6), vec3(3.5, 3.15, 2.6), WALL);
    let top = vec3(0.0, 4.4, 0.0);
    let eaves = [vec3(-3.5, 3.15, -2.6), vec3(3.5, 3.15, -2.6), vec3(3.5, 3.15, 2.6), vec3(-3.5, 3.15, 2.6)];
    for side in 0..4 {
        let (a, b) = (eaves[side], eaves[(side + 1) % 4]);
        let out = (a + b) * 0.5;
        k.tri([a, b, top], vec3(out.x, 2.0, out.z), 1.0, TILE);
    }
}

/// An open pavilion with a flat white roof on brick pillars.
fn pavilion(k: &mut Kit<'_>) {
    k.block(vec3(-7.5, -0.5, -4.5), vec3(7.5, 0.4, 4.5), STONE);
    for x in [-6.5, -2.2, 2.2, 6.5] {
        for z in [-3.5, 3.5] {
            k.post(vec3(x, 0.4, z), vec3(0.5, 3.0, 0.5), CLAY);
        }
    }
    k.block(vec3(-8.0, 3.4, -5.0), vec3(8.0, 3.85, 5.0), CEILING);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tunnel_leaves_the_lanes_clear_and_its_walls_follow_the_road() {
        let scene = Scene::island();
        let roads = Network::of(&scene);
        let heights = HeightField::new(scene.size, 513, vec![15.5; 513 * 513]);
        let crossing = Crossing::find(&scene, &roads, &heights).unwrap();
        let road = &roads.ways[crossing.way];
        assert!(crossing.tunnel.end - crossing.tunnel.start > 120.0);
        let mut mesh = Mesh::default();
        for piece in 0..crossing.pieces() {
            crossing.draw(&mut mesh, Detail::Near, piece, &roads);
        }
        let mut inside = 0;
        for corner in &mesh.corners {
            let [x, y, z] = corner.position;
            let Some((along, across)) = road.course.nearest(vec2(x, z)) else {
                continue;
            };
            let floor = road.course.at(along).height;
            // Nothing stands in the lanes, but the pillars between the two
            // directions, and the lights hang no lower than 4.8 m.
            if crossing.tunnel.contains(&along) && across.abs() < road.half - 0.05 && across.abs() > 0.9 {
                assert!(y < floor + 0.05 || y > floor + 4.8, "in the lanes at {x}, {y}, {z}");
                inside += 1;
            }
        }
        // The lights hang in the lanes, from the ceiling.
        assert!(inside > 0);
    }
}
