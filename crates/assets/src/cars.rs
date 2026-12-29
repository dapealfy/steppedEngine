//! Models of cars: triangles, the parts they belong to, and what each part does in
//! a car. They count in the car's own frame: z ahead, y up and x to the left, from
//! the middle of its body. Also how a car stands in the world and how it is bent,
//! which the physics tells and the renderer draws.

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec2, Vec3, Vec4, vec3};
use serde::{Deserialize, Serialize};

/// A corner of a triangle. Matches `CarCorner` in cars.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Corner {
    pub position: [f32; 3],
    /// Which way the surface faces, and how much of its surroundings it sees, each
    /// as a part of 32767. With fewer bits the paint would mirror things crookedly.
    pub normal: [i16; 4],
    /// Its place in the pictures, or for glass how far it is to its frame, in metres.
    /// Both as a part of 65535.
    pub uv: [u16; 2],
    /// Its colour in sRGB, and the page of its pictures, or [`NO_PICTURE`].
    pub tint: [u8; 4],
    /// One of [`stuff`], the number of its part, how rough it is, and how much of a
    /// metal.
    pub look: [u8; 4],
}

pub const NO_PICTURE: u8 = 255;

/// What a surface is made of. The numbers match cars.wgsl.
pub mod stuff {
    /// The paint of the car, in the colour that each car has of its own.
    pub const PAINT: u8 = 0;
    /// Anything else, in the colour that it has.
    pub const PLAIN: u8 = 1;
    pub const GLASS: u8 = 2;
    /// The glass of lamps: in front, behind, for going backwards, and at the corners.
    pub const HEAD: u8 = 3;
    pub const TAIL: u8 = 4;
    pub const BACK: u8 = 5;
    pub const BLINK: u8 = 6;
    /// The blue lights of the police. Its roughness says in whose turn it flashes: see [`TURNS`].
    pub const SIREN: u8 = 7;
    /// A rotor that turns too fast for anybody to see its blades. Its `uv` says where a place is on
    /// its disc, from 0 to 1 across it and along it.
    pub const WHIRL: u8 = 8;
    /// What stands for how rough a blue light is: those on the left, those on the right, and one
    /// that flashes along with both.
    pub const TURNS: [u8; 3] = [0, 1, 2];
}

/// What something is, which decides how it moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Class {
    #[default]
    Car,
    /// Has two wheels, leans into bends, and one sits on it.
    Scooter,
    /// Floats, and never breaks.
    Boat,
    /// Flies. That of the police goes where whoever flies it says, and no physics moves it.
    Aircraft,
}

/// What a part does, which decides how it moves and how it breaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    /// All that stays together.
    Body,
    /// Hinged below the windscreen.
    Bonnet,
    /// Hinged above or below the window at the back.
    Boot,
    /// Hinged at its lower edge, at the back of a pickup.
    Flap,
    FrontBumper,
    BackBumper,
    Mirror,
    /// One sheet of glass.
    Pane,
    Lamp,
    /// Hinged at its front edge.
    Door,
    /// Front left, front right, back left, back right.
    Wheel(u8),
    /// For a scooter all that turns with its handlebars, but not the wheel below them. The stick of
    /// a helicopter.
    SteeringWheel,
    /// The outboard motor of a boat, which turns when that is steered, and the lever that lifts a
    /// helicopter.
    Motor,
    /// What turns above or at the tail of an aircraft, around its middle and its axis. There are
    /// two for each: its blades, and the disc that one sees of them once they are fast, which is
    /// on its blades. See [`rotors`].
    Rotor,
    /// Closes an open boat at its rim. Nobody sees it, but it keeps the sea from being
    /// drawn inside the boat.
    Lid,
}

/// Triangles that move and break together.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub role: Role,
    /// A box around it.
    pub low: Vec3,
    pub high: Vec3,
    /// Where its triangles begin in the list of indices, and how many indices it has.
    pub first: u32,
    pub count: u32,
    /// The part that it is fixed to and goes along with, such as a door for its
    /// window, or [`NOTHING`].
    pub on: u8,
    /// What it turns around: which way that points for a wheel, a steering wheel or a rotor, and
    /// where it is for a motor, a lever and a stick.
    pub axis: Vec3,
}

/// Stands for no part at all.
pub const NOTHING: u8 = 255;

impl Part {
    pub fn middle(&self) -> Vec3 {
        0.5 * (self.low + self.high)
    }
}

/// The most parts that a car may have.
pub const PARTS: usize = 255;

/// Nodes of the grid that bends a car: across it, up and along. Matches cars.wgsl.
pub const NODES: [usize; 3] = [16, 10, 36];

/// How far every place of a car was pushed: a grid around it, between whose nodes
/// everything follows.
#[derive(Clone, Debug, PartialEq)]
pub struct Dents {
    /// The lowest corner of the grid, and how far its nodes are apart.
    pub low: Vec3,
    pub step: Vec3,
    /// How far each node was pushed, in metres, and how worn the paint is there, from
    /// 0 to 1. They run across first, then up, then along.
    pub nodes: Arc<Vec<Vec4>>,
    /// Another number whenever a node has changed. While it is 0, nothing is bent.
    pub version: u32,
}

impl Dents {
    /// None yet, for a car that fits between two corners.
    pub fn none(low: Vec3, high: Vec3) -> Self {
        let count = Vec3::from(NODES.map(|it| it as f32 - 1.0));
        let nodes = vec![Vec4::ZERO; NODES.iter().product()].into();
        Self { low, step: (high - low) / count, nodes, version: 0 }
    }

    /// How far a place was pushed, and how worn the paint is there.
    pub fn at(&self, place: Vec3) -> Vec4 {
        if self.version == 0 {
            return Vec4::ZERO;
        }
        let most = Vec3::from(NODES.map(|it| it as f32 - 1.0));
        let at = ((place - self.low) / self.step).clamp(Vec3::ZERO, most);
        let first = at.floor().min(most - 1.0);
        let f = at - first;
        let [x, y, z] = first.to_array().map(|it| it as usize);
        let mut sum = Vec4::ZERO;
        for corner in 0..8 {
            let [i, j, k] = [corner & 1, corner >> 1 & 1, corner >> 2];
            let share = |far: usize, f: f32| if far == 1 { f } else { 1.0 - f };
            sum += self.nodes[node(x + i, y + j, z + k)] * (share(i, f.x) * share(j, f.y) * share(k, f.z));
        }
        sum
    }
}

/// The number of a node of the grid.
pub fn node(x: usize, y: usize, z: usize) -> usize {
    (z * NODES[1] + y) * NODES[0] + x
}

/// Where a part is now, compared to the new car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartPose {
    /// From its place in the new car to where it is, both in the car's frame.
    pub moved: Mat4,
    /// From 0 for whole to 1 for gone.
    pub broken: f32,
    /// How high it buckles in the middle of its length, in metres.
    pub fold: f32,
}

/// A car as it is drawn in a frame, or some of its parts that have come off.
#[derive(Clone, Debug, PartialEq)]
pub struct CarPose {
    /// The same number for the same thing in every frame.
    pub key: u32,
    /// Which model it is, in the order in which the renderer has them.
    pub model: usize,
    /// In sRGB.
    pub paint: [u8; 3],
    /// From its own frame into the world, now and in the frame before.
    pub now: Mat4,
    pub before: Mat4,
    /// `None` for a part that is not there.
    pub parts: Vec<Option<PartPose>>,
    pub dents: Dents,
    /// How bright its lamps are: ahead, behind, for going backwards, at the corners.
    pub lamps: [f32; 4],
    /// How much it shades the ground below, from 0 to 1 while it stands on its wheels.
    pub shades: f32,
    /// How little is left of the tint of its windows, from 0 to 1.
    pub clear: f32,
    /// How black a fire has burnt it, and how much its metal still glows from that, from 0 to 1.
    pub burnt: Vec2,
    /// How bright its blue lights flash, from 0 to 1, if it has some.
    pub siren: f32,
}

/// Where each part of an aircraft is while its rotors have turned this far, the one above it and
/// the one at its tail, in radians. As long as both are 0 they stand still and show their blades.
pub fn rotors(parts: &[Part], angle: f32, tail: f32) -> Vec<Option<PartPose>> {
    let turns = angle != 0.0 || tail != 0.0;
    let pose = |part: &Part| {
        let moved = match part.role {
            Role::Rotor if (part.on == NOTHING) == turns => return None,
            Role::Rotor => {
                let turned = Quat::from_axis_angle(part.axis, if part.axis.y.abs() > 0.5 { angle } else { tail });
                Mat4::from_rotation_translation(turned, part.middle()) * Mat4::from_translation(-part.middle())
            }
            _ => Mat4::IDENTITY,
        };
        Some(PartPose { moved, broken: 0.0, fold: 0.0 })
    };
    parts.iter().map(pose).collect()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    pub name: String,
    pub corners: Vec<Corner>,
    /// The triangles of one part after the other.
    pub indices: Vec<u32>,
    pub parts: Vec<Part>,
}

impl Model {
    /// Adds a part made of these triangles. Glass has no pictures: instead its `uv`
    /// says how far it is to the frame that holds it, in metres.
    pub fn add(&mut self, role: Role, corners: &[Corner], indices: &[u32]) {
        let number = self.parts.len();
        assert!(number < PARTS, "a car has at most {PARTS} parts");
        let mut corners = corners.to_vec();
        if corners.first().is_some_and(|it| it.look[0] == stuff::GLASS) {
            measure_borders(&mut corners, indices);
        }
        let (first, start) = (self.indices.len() as u32, self.corners.len() as u32);
        self.corners.extend(corners.iter().map(|it| Corner {
            look: [it.look[0], number as u8, it.look[2], it.look[3]],
            ..*it
        }));
        self.indices.extend(indices.iter().map(|it| it + start));
        let places = corners.iter().map(|it| Vec3::from(it.position));
        let (low, high) = places.fold((Vec3::MAX, Vec3::MIN), |(low, high), at| (low.min(at), high.max(at)));
        self.parts.push(Part { role, low, high, first, count: indices.len() as u32, on: NOTHING, axis: Vec3::X });
    }

    /// Finds out which door, tailgate or bumper each window, lamp and mirror is on.
    pub fn fix(&mut self) {
        let holders: Vec<(u8, Part)> = (0..)
            .zip(&self.parts)
            .filter(|(_, it)| matches!(it.role, Role::Door | Role::Boot | Role::Flap | Role::FrontBumper | Role::BackBumper))
            .map(|(number, it)| (number, *it))
            .collect();
        for part in &mut self.parts {
            // Mirrors stick out of the door that they are on.
            let around = match part.role {
                Role::Pane | Role::Lamp => vec3(0.03, 0.03, 0.03),
                Role::Mirror => vec3(0.25, 0.05, 0.1),
                _ => continue,
            };
            let middle = part.middle();
            let inside = |it: &Part| (middle - it.low + around).min(it.high + around - middle).min_element() > 0.0;
            let holds = holders.iter().filter(|(_, it)| inside(it));
            let size = |it: &Part| (it.high - it.low).element_product();
            part.on = holds.min_by(|a, b| size(&a.1).total_cmp(&size(&b.1))).map_or(NOTHING, |it| it.0);
        }
    }

    /// Two corners of a box around everything.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.parts.iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), it| (low.min(it.low), high.max(it.high)))
    }
}

/// Divides triangles until none of their edges is longer than `most`, so that
/// they can bend. Corners that two triangles share stay shared.
pub fn divide(corners: &mut Vec<Corner>, indices: &mut Vec<u32>, most: f32) {
    let mut halves = std::collections::HashMap::<(u32, u32), u32>::new();
    let mut open: Vec<[u32; 3]> = indices.chunks_exact(3).map(|it| [it[0], it[1], it[2]]).collect();
    let mut done = Vec::with_capacity(indices.len());
    while let Some(triangle) = open.pop() {
        let place = |at: u32| Vec3::from(corners[at as usize].position);
        let edges = [0, 1, 2].map(|it| place(triangle[it]).distance(place(triangle[(it + 1) % 3])));
        let longest = (0..3).max_by(|&a, &b| edges[a].total_cmp(&edges[b])).unwrap_or(0);
        if edges[longest] <= most {
            done.extend(triangle);
            continue;
        }
        let [a, b, c] = [0, 1, 2].map(|it| triangle[(longest + it) % 3]);
        let half = *halves.entry((a.min(b), a.max(b))).or_insert_with(|| {
            corners.push(between(&corners[a as usize], &corners[b as usize]));
            corners.len() as u32 - 1
        });
        open.extend([[a, half, c], [half, b, c]]);
    }
    *indices = done;
}

/// Writes into every corner how far it is from the border of the sheet.
fn measure_borders(corners: &mut [Corner], indices: &[u32]) {
    let place = |at: u32| Vec3::from(corners[at as usize].position);
    let key = |at: u32| place(at).to_array().map(|it| (it * 5e3).round() as i32);
    // An edge that only one triangle has lies on the border.
    let mut edges = std::collections::HashMap::<_, (u32, Vec3, Vec3)>::new();
    for triangle in indices.chunks_exact(3) {
        for (a, b) in [(0, 1), (1, 2), (2, 0)].map(|(a, b)| (triangle[a], triangle[b])) {
            let (one, two) = (key(a).min(key(b)), key(a).max(key(b)));
            edges.entry((one, two)).or_insert((0, place(a), place(b))).0 += 1;
        }
    }
    let border: Vec<(Vec3, Vec3)> = edges.into_values().filter(|it| it.0 == 1).map(|it| (it.1, it.2)).collect();
    for corner in corners {
        let at = Vec3::from(corner.position);
        let away = border.iter().map(|&(a, b)| {
            let t = ((at - a).dot(b - a) / (b - a).length_squared().max(1e-12)).clamp(0.0, 1.0);
            at.distance(a.lerp(b, t))
        });
        corner.uv = [share(away.fold(f32::MAX, f32::min)), 0];
    }
}

/// A number from 0 to 1 as a part of 65535.
pub fn share(value: f32) -> u16 {
    (value.clamp(0.0, 1.0) * 65_535.0).round() as u16
}

/// A direction and how open its place is, each as a part of 32767.
pub fn facing(normal: Vec3, open: f32) -> [i16; 4] {
    normal.extend(open).to_array().map(|it| (it.clamp(-1.0, 1.0) * 32_767.0).round() as i16)
}

fn between(a: &Corner, b: &Corner) -> Corner {
    let mean = |a: u8, b: u8| (u16::from(a) + u16::from(b)).div_ceil(2) as u8;
    let half = |a: u16, b: u16| (u32::from(a) + u32::from(b)).div_ceil(2) as u16;
    let way = |it: &Corner| vec3(it.normal[0].into(), it.normal[1].into(), it.normal[2].into());
    let normal = (way(a) + way(b)).normalize_or(way(a).normalize_or(Vec3::Y));
    let open = (f32::from(a.normal[3]) + f32::from(b.normal[3])) / 65_534.0;
    Corner {
        position: (0.5 * (Vec3::from(a.position) + Vec3::from(b.position))).to_array(),
        normal: facing(normal, open),
        uv: [half(a.uv[0], b.uv[0]), half(a.uv[1], b.uv[1])],
        tint: [mean(a.tint[0], b.tint[0]), mean(a.tint[1], b.tint[1]), mean(a.tint[2], b.tint[2]), a.tint[3]],
        look: a.look,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_knows_how_far_its_frame_is() {
        let corner = |x: f32, y: f32| Corner {
            position: [x, y, 0.0],
            normal: facing(Vec3::Z, 1.0),
            look: [stuff::GLASS, 0, 0, 0],
            ..Corner::default()
        };
        let mut corners = vec![corner(0.0, 0.0), corner(1.2, 0.0), corner(1.2, 0.8), corner(0.0, 0.8)];
        let mut indices = vec![0, 1, 2, 0, 2, 3];
        divide(&mut corners, &mut indices, 0.11);
        let mut model = Model::default();
        model.add(Role::Pane, &corners, &indices);
        for it in &model.corners {
            let [x, y, _] = it.position;
            let away = x.min(1.2 - x).min(y).min(0.8 - y);
            let known = f32::from(it.uv[0]) / 65_535.0;
            assert!((known - away).abs() < 1e-4, "{known} at {x}, {y}");
        }
    }

    #[test]
    fn long_triangles_are_divided_without_gaps() {
        let corner = |x: f32, z: f32| Corner { position: [x, 0.0, z], normal: facing(Vec3::Y, 1.0), ..Corner::default() };
        let mut corners = vec![corner(0.0, 0.0), corner(3.0, 0.0), corner(3.0, 1.0), corner(0.0, 1.0)];
        let mut indices = vec![0, 1, 2, 0, 2, 3];
        divide(&mut corners, &mut indices, 0.2);
        let place = |at: u32| Vec3::from(corners[at as usize].position);
        let mut area = 0.0;
        for it in indices.chunks_exact(3) {
            let [a, b, c] = [place(it[0]), place(it[1]), place(it[2])];
            assert!(a.distance(b).max(b.distance(c)).max(c.distance(a)) <= 0.2);
            area += 0.5 * (b - a).cross(c - a).length();
        }
        assert!((area - 3.0).abs() < 1e-3, "{area}");
        // No corner lies twice in the same place.
        let mut places: Vec<_> = corners.iter().map(|it| it.position.map(|it| (it * 1e4).round() as i32)).collect();
        places.sort_unstable();
        places.dedup();
        assert_eq!(places.len(), corners.len());
    }
}
