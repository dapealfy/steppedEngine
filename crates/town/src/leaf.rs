//! Leaves of doors that give way to whoever walks against them. Each is built with its building, as it stands when
//! nobody touches it, so that one sees it from everywhere. While one swings, it is left out there, and drawn by itself as
//! it is right now: see doors.rs in studio-play.

use std::ops::Range;

use glam::{Vec2, Vec3, vec2, vec3};

use crate::home::gate;
use crate::mesh::{Detail, Kit, Mesh, Paint, joinery, look};
use crate::store::GLASS;

/// How thick a leaf is, and how much air there is around it in its frame, in metres.
const THICK: f32 = 0.040;
const AIR: f32 = 0.008;
const STEEL: Paint = Paint::new(look::PAINT, [168, 170, 172]).aged(0.05).with([180, 0, 0]);

/// What a leaf is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Make {
    /// A pane in a frame of metal, with a bar to push it.
    Framed,
    /// A thick pane without a frame, between two rails of steel.
    Bare,
    /// Small panes between bars of steel, as in an old factory.
    Barred,
    /// Boards set into a frame of wood.
    Wood,
    /// Carved wood with gilded fields.
    Carved,
    /// A piece of the gate of a yard, which is one of [`gate`].
    Gate(u8),
}

/// How a leaf looks: what it is made of, the paint of its frame, and that of its fields if they have another one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Door {
    pub make: Make,
    pub frame: Paint,
    pub field: Paint,
}

impl Door {
    pub(crate) const fn new(make: Make, frame: Paint) -> Self {
        Self { make, frame, field: frame }
    }

    /// Whether one looks through it.
    pub fn is_clear(&self) -> bool {
        matches!(self.make, Make::Framed | Make::Bare | Make::Barred | Make::Gate(gate::BARS | gate::SUN))
    }
}

/// A leaf of a door, in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leaf {
    /// The foot of its hinge.
    pub hinge: Vec3,
    /// Where it lies from there when it is shut, and where it goes from there as its angle grows.
    pub along: Vec3,
    pub into: Vec3,
    pub wide: f32,
    pub high: f32,
    /// How far it stands open when nobody touches it, in radians. Below zero it stands open to the other side.
    pub rests: f32,
    pub door: Door,
    /// How much of the sky is left where it hangs.
    pub(crate) shade: f32,
}

/// Which triangles of a mesh belong to a leaf: the leaf by its lot and its number there, and those in [`Mesh::indices`],
/// [`Mesh::small`] and [`Mesh::panes`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hung {
    pub lot: u32,
    pub number: u32,
    pub parts: [Range<u32>; 3],
}

impl Leaf {
    /// Where it lies at an angle, and which way it goes on from there.
    pub fn turned(&self, angle: f32) -> [Vec3; 2] {
        let (sin, cos) = angle.sin_cos();
        [self.along * cos + self.into * sin, self.into * cos - self.along * sin]
    }

    /// Half of its size: along itself, upwards and across.
    pub fn half(&self) -> Vec3 {
        0.5 * vec3(self.wide, self.high, THICK)
    }

    /// A place on the plan as the leaf sees it: along itself when it is shut, and to the side to which it opens.
    pub fn sees(&self, place: Vec3) -> Vec2 {
        let off = place - self.hinge;
        vec2(off.dot(self.along), off.dot(self.into))
    }

    /// Adds it as it is at an angle.
    pub fn draw(&self, mesh: &mut Mesh, detail: Detail, angle: f32) {
        if detail == Detail::Near || !matches!(self.door.make, Make::Wood | Make::Carved) {
            let mut kit = Kit::hung(mesh, detail, self.hinge, self.turned(angle), self.shade);
            return kit.hanging_leaf(self.wide - AIR, self.high - AIR, &self.door);
        }
        // From afar nobody sees that it stands aslant, only how much of the doorway it covers.
        let wide = self.wide * angle.cos() - AIR;
        if detail < Detail::Distant && wide > 0.1 {
            Kit::hung(mesh, detail, self.hinge, self.turned(0.0), self.shade).painted_leaf(wide, self.high - AIR, self.door.frame);
        }
    }
}

impl Kit<'_> {
    /// Hangs a leaf at the foot of its hinge, from where it lies to the right when it is shut, or to the left if `side`
    /// is below zero. `rests` is how far it stands open along z, or against it below zero. Every detail needs the same
    /// ones, as with the lamps.
    pub(crate) fn hang(&mut self, hinge: Vec3, side: f32, [wide, high]: [f32; 2], door: Door, rests: f32) {
        let leaf = self.hinged(hinge, side, [wide, high], door, rests);
        let ends = |mesh: &Mesh| [mesh.indices.len() as u32, mesh.small.len() as u32, mesh.panes.len() as u32];
        let from = ends(self.mesh);
        leaf.draw(self.mesh, self.detail, rests);
        let to = ends(self.mesh);
        self.mesh.facts.leaves.push(leaf);
        self.mesh.leaves.push(Hung { parts: std::array::from_fn(|it| from[it]..to[it]), ..Hung::default() });
    }

    /// Two leaves that meet in the middle of a doorway, whose hinges are `half` to both sides of `foot`.
    pub(crate) fn hang_two(&mut self, foot: Vec3, half: f32, high: f32, door: Door, rests: f32) {
        for side in [-1.0, 1.0f32] {
            self.hang(foot + Vec3::X * side * half, -side, [half, high], door, rests);
        }
    }

    /// A leaf of which one sees its colour and its fields.
    fn painted_leaf(&mut self, wide: f32, high: f32, paint: Paint) {
        let units = |metres: f32| (metres * 50.0).round().clamp(2.0, 255.0) as u8;
        let picture = Paint { look: look::JOINERY, extra: [units(wide), units(high), joinery::PANELLED], ..paint };
        for (from, to, z) in [(AIR, wide, -0.5 * THICK), (wide, AIR, 0.5 * THICK)] {
            self.picture(vec2(from, z), vec2(to, z), AIR, high, [0.0, 0.0, wide, high], picture);
        }
    }

    /// A leaf from its hinge at the origin along x.
    fn hanging_leaf(&mut self, wide: f32, high: f32, door: &Door) {
        let half = 0.5 * THICK;
        if self.detail >= Detail::Far && !matches!(door.make, Make::Gate(_)) {
            // Nobody sees glass from there.
            return;
        }
        match door.make {
            Make::Wood => self.at(vec3(AIR, AIR, 0.0), 0.0).door_leaf([wide - AIR, high - AIR], door.frame),
            Make::Carved => self.carved_leaf(wide, high, door),
            Make::Gate(kind) => {
                self.gate_panel([AIR, wide], 0.0, high, door.frame, kind);
                if self.near() {
                    // Its bolt.
                    self.little().block(vec3(wide - 0.16, 0.98, -0.055), vec3(wide + 0.03, 1.02, 0.055), gate::metal(door.frame).shaded(0.8));
                }
            }
            Make::Framed => {
                self.rim([AIR, AIR, wide, high], [0.055, 0.12, 0.06], half, door.frame);
                self.pane(vec2(AIR, 0.0), vec2(wide, 0.0), AIR, high, 0.7, GLASS);
                self.push_bar(wide - 0.10, [0.86, 1.36], half);
            }
            Make::Bare => {
                // Its edge shines green, as that of thick glass does.
                self.pane(vec2(AIR, 0.0), vec2(wide, 0.0), AIR, high, 0.7, GLASS);
                let edge = Paint::new(look::PAINT, [92, 128, 116]).aged(0.0).with([210, 0, 0]);
                self.block_shaded(vec3(wide - 0.012, 0.09, -0.006), vec3(wide, high - 0.05, 0.006), edge, [0.8, 0.9], false);
                for [low, top] in [[AIR, 0.09], [high - 0.05, high]] {
                    self.block_shaded(vec3(AIR, low, -half), vec3(wide, top, half), door.frame, [0.7, 0.8], true);
                }
                self.push_bar(wide - 0.09, [0.62, 1.72], 0.006);
            }
            Make::Barred => {
                self.rim([AIR, AIR, wide, high], [0.05, 0.05, 0.05], half, door.frame);
                self.pane(vec2(AIR, 0.0), vec2(wide, 0.0), AIR, high, 0.7, GLASS);
                let rows = ((high / 0.62).round() as usize).max(2);
                for row in 1..rows {
                    let y = high * row as f32 / rows as f32;
                    self.block_shaded(vec3(0.05, y - 0.014, -0.014), vec3(wide - 0.05, y + 0.014, 0.014), door.frame, [0.7, 0.8], true);
                }
                let columns = ((wide / 0.42).round() as usize).max(2);
                for column in 1..columns {
                    let x = wide * column as f32 / columns as f32;
                    self.block_shaded(vec3(x - 0.012, 0.05, -0.012), vec3(x + 0.012, high - 0.05, 0.012), door.frame, [0.7, 0.8], false);
                }
                self.push_bar(wide - 0.025, [0.90, 1.24], half);
            }
        }
    }

    /// Bars around a pane, from corner to corner: how wide those at its sides, at its foot and at its head are.
    fn rim(&mut self, [x0, y0, x1, y1]: [f32; 4], [side, foot, head]: [f32; 3], half: f32, paint: Paint) {
        for [a, b] in [[x0, x0 + side], [x1 - side, x1]] {
            self.block_shaded(vec3(a, y0, -half), vec3(b, y1, half), paint, [0.7, 0.8], true);
        }
        for [low, top] in [[y0, y0 + foot], [y1 - head, y1]] {
            self.block_shaded(vec3(x0 + side, low, -half + 0.002), vec3(x1 - side, top, half - 0.002), paint, [0.7, 0.8], true);
        }
    }

    /// What one pushes or pulls it with, on both sides of it.
    fn push_bar(&mut self, x: f32, [low, high]: [f32; 2], half: f32) {
        if !self.near() {
            return;
        }
        for side in [-1.0, 1.0] {
            let at = |y: f32, out: f32| vec3(x, y, side * (half + out));
            self.tube(&[at(low, 0.045), at(high, 0.045)], &[0.013], 8, STEEL);
            for y in [low + 0.07, high - 0.07] {
                self.tube(&[at(y, 0.0), at(y, 0.045)], &[0.008], 6, STEEL);
            }
        }
    }

    /// One of carved wood: a painted frame, and gilded fields on both sides of it.
    fn carved_leaf(&mut self, wide: f32, high: f32, door: &Door) {
        let half = 0.5 * THICK;
        self.block_shaded(vec3(AIR, AIR, -half), vec3(wide, high, half), door.frame, [0.6, 0.7], true);
        for side in [-1.0, 1.0f32] {
            let z = side * (half + 0.004);
            let (from, to) = (vec2(0.09, z), vec2(wide - 0.09, z));
            let [a, b] = if side < 0.0 { [from, to] } else { [to, from] };
            self.panel(a, b, 0.14, 0.52 * high, door.field);
            self.panel(a, b, 0.52 * high + 0.1, high - 0.14, door.field);
            if self.near() {
                // A ring of brass to pull it.
                let (middle, sides) = (vec3(wide - 0.05, 1.05, side * (half + 0.016)), 12);
                let ring: Vec<Vec3> = (0..=sides).map(|it| Vec2::from_angle(it as f32 / sides as f32 * std::f32::consts::TAU) * 0.045).map(|it| middle + vec3(it.x * 0.7, it.y, 0.0)).collect();
                self.tube(&ring, &[0.007], 6, door.field);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use studio_core::BuildingKind;

    use super::*;
    use crate::layout::Lot;
    use crate::tests::some_lot;

    /// Buildings of every kind that look along z, with their doors.
    fn lots() -> impl Iterator<Item = Lot> {
        let lot = |kind, seed| Lot { front: Vec2::ZERO, into: Vec2::Y, level: 0.0, low: 0.0, street: 0.0, ..some_lot(kind, seed) };
        BuildingKind::ALL.into_iter().flat_map(move |kind| (0..24).map(move |seed| lot(kind, seed)))
    }

    fn built(lot: &Lot, detail: Detail) -> Mesh {
        let mut mesh = Mesh::default();
        crate::build(&mut mesh, detail, lot);
        mesh
    }

    #[test]
    fn a_building_has_the_same_doors_from_everywhere() {
        for lot in lots() {
            let near = built(&lot, Detail::Near);
            for detail in [Detail::Near, Detail::Middle, Detail::Far, Detail::Distant] {
                let mesh = built(&lot, detail);
                let name = format!("{:?} {} at {detail:?}", lot.kind, lot.seed);
                assert_eq!(mesh.facts.leaves, near.facts.leaves, "{name}");
                assert_eq!(mesh.leaves.len(), mesh.facts.leaves.len(), "{name}");
                let ends = [mesh.indices.len(), mesh.small.len(), mesh.panes.len()];
                let mut from = [0; 3];
                for part in mesh.leaves.iter().map(|it| &it.parts) {
                    for (index, it) in part.iter().enumerate() {
                        assert!(from[index] <= it.start && it.start <= it.end && it.end as usize <= ends[index], "{name}: {part:?}");
                        from[index] = it.end;
                    }
                }
            }
            assert!(near.leaves.iter().all(|it| it.parts.iter().any(|it| !it.is_empty())), "{:?} {} has a door that one does not see", lot.kind, lot.seed);
        }
    }

    #[test]
    fn nothing_stands_where_a_door_swings() {
        let mut hits = Vec::new();
        for lot in lots() {
            let mesh = built(&lot, Detail::Far);
            let boxes: Vec<[Vec3; 2]> = mesh.firm.iter().map(|it| [it.places.into_iter().fold(Vec3::MAX, Vec3::min), it.places.into_iter().fold(Vec3::MIN, Vec3::max)]).collect();
            for (number, leaf) in mesh.facts.leaves.iter().enumerate() {
                // Into the building. Doors in rooms look the other way.
                let side = if leaf.rests < 0.0 || leaf.into.z < 0.0 { -1.0 } else { 1.0 };
                let places = (1..=7).flat_map(|turn| (2..=9).map(move |far| (0.2 * turn as f32, 0.1 * far as f32)));
                let hit = places.into_iter().find_map(|(angle, far)| {
                    let at = leaf.hinge + leaf.turned(side * angle)[0] * far * leaf.wide + Vec3::Y * 0.5;
                    let hit = boxes.iter().find(|[low, high]| at.cmpgt(*low).all() && at.cmplt(*high).all());
                    hit.map(|it| (angle, far, *it))
                });
                if let Some((angle, far, [low, high])) = hit {
                    hits.push(format!("{:?} {} door {number} of {} at {:.2} hits {low:.2} to {high:.2} at {angle:.1} rad, {:.2} m", lot.kind, lot.seed, mesh.leaves.len(), leaf.hinge, far * leaf.wide));
                }
            }
        }
        assert!(hits.is_empty(), "{} doors hit something:\n{}", hits.len(), hits.join("\n"));
    }
}
