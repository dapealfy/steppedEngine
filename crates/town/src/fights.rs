//! Faces of a building that lie in the same place, look the same way and are painted differently: the GPU draws now one
//! of them and now the other, which flickers. (Two sides of something thin may lie in the same place: see `town` in
//! town.wgsl.) The example `flicker` lists them for the lots of the island.

use std::collections::HashMap;

use glam::{Vec2, Vec3, vec2, vec3};

use crate::{Corner, Detail, Lot, Mesh, build};

/// Faces closer to each other than this fight for the same pixels, in metres.
const CLOSE: f32 = 0.0006;
/// Nobody sees what is smaller, in square metres.
const LEAST: f32 = 0.0009;
/// Faces are looked up by their plane in steps of this, in metres.
const STEP: f32 = 0.002;

/// Two faces that fight.
pub struct Fight {
    /// The smaller of them, in square metres.
    pub area: f32,
    /// Where they do: metres to the right, up and into the lot.
    pub place: Vec3,
    /// What they are painted with: their looks with what these say, and their colours.
    pub paints: [([u8; 4], [u8; 3]); 2],
}

struct Face {
    places: [Vec3; 3],
    uvs: [Vec2; 3],
    normal: Vec3,
    /// Which way its corners say that it looks.
    out: Vec3,
    look: [u8; 4],
    tint: [u8; 3],
    area: f32,
}

impl Face {
    fn new(corners: [&Corner; 3]) -> Self {
        let places = corners.map(|it| Vec3::from(it.position));
        let cross = (places[1] - places[0]).cross(places[2] - places[0]);
        let [x, y, z, _] = corners[0].normal;
        let [r, g, b, _] = corners[0].tint;
        Self {
            places,
            uvs: corners.map(|it| Vec2::from(it.uv)),
            normal: cross.normalize_or_zero(),
            out: vec3(f32::from(x), f32::from(y), f32::from(z)).normalize_or_zero(),
            look: corners[0].look,
            tint: [r, g, b],
            area: 0.5 * cross.length(),
        }
    }

    /// How much each of its corners counts at a place in its plane.
    fn shares(&self, at: Vec3) -> Vec3 {
        let [a, b, c] = self.places;
        let part = |from: Vec3, to: Vec3| (to - from).cross(at - from).dot(self.normal) / (2.0 * self.area);
        vec3(part(b, c), part(c, a), part(a, b))
    }

    /// Whether a place in its plane lies inside of it, and at least `margin` from its edges.
    fn holds(&self, at: Vec3, margin: f32) -> bool {
        let [a, b, c] = self.places;
        let inner = |from: Vec3, to: Vec3| (to - from).cross(at - from).dot(self.normal) > margin * (to - from).length();
        inner(a, b) && inner(b, c) && inner(c, a)
    }

    fn uv(&self, at: Vec3) -> Vec2 {
        let shares = self.shares(at);
        self.uvs[0] * shares.x + self.uvs[1] * shares.y + self.uvs[2] * shares.z
    }

    /// Not quite its middle, where the triangles of other rectangles often meet.
    fn within(&self) -> Vec3 {
        0.25 * self.places[0] + 0.36 * self.places[1] + 0.39 * self.places[2]
    }

    /// Whether one sees at a place which of the two is drawn.
    fn differs(&self, other: &Self, at: Vec3) -> bool {
        self.look != other.look
            || self.tint.iter().zip(other.tint).any(|(a, b)| a.abs_diff(b) > 14)
            || self.uv(at).distance(other.uv(at)) > 0.02
    }
}

/// Whether somebody could look at a place from the side that `way` points to: there is nothing
/// before it, or the outside of something.
fn seen(all: &[Face], at: Vec3, way: Vec3) -> bool {
    let from = at + way * 0.0015;
    let mut nearest = (f32::MAX, true);
    for it in all {
        let against = it.normal.dot(way);
        if against.abs() < 1e-4 {
            continue;
        }
        let far = (it.places[0] - from).dot(it.normal) / against;
        if far <= 0.0 || far > nearest.0 + 0.001 || !it.holds(from + way * far, -0.0005) {
            continue;
        }
        let outside = it.out.dot(way) < 0.0;
        nearest = if far < nearest.0 - 0.001 { (far, outside) } else { (far.min(nearest.0), outside && nearest.1) };
    }
    // Between two things that touch each other nobody looks.
    nearest.1 && nearest.0 > 0.01
}

/// The faces of the building on a lot that fight where somebody could see it, the largest first.
pub fn fights(lot: &Lot, detail: Detail) -> Vec<Fight> {
    let mut mesh = Mesh::default();
    build(&mut mesh, detail, lot);
    let three = |it: &[u32]| Face::new([0, 1, 2].map(|at| &mesh.corners[it[at] as usize]));
    let all: Vec<Face> = mesh.indices.chunks(3).chain(mesh.small.chunks(3)).map(three).filter(|it| it.area > 1e-7).collect();
    let middle = vec3(lot.front.x, lot.level, lot.front.y);
    // Those in the same plane, whichever side they show.
    let key = |face: &Face| {
        let n = face.normal;
        let sign = if n.y.abs() > 0.02 { n.y.signum() } else if n.x.abs() > 0.02 { n.x.signum() } else { n.z.signum() };
        let n = n * sign;
        let [x, y, z] = [n.x, n.y, n.z].map(|it| (it * 60.0).round() as i32);
        [x, y, z, ((face.places[0] - middle).dot(n) / STEP).floor() as i32]
    };
    let mut planes: HashMap<[i32; 4], Vec<usize>> = HashMap::new();
    for (index, face) in all.iter().enumerate() {
        planes.entry(key(face)).or_default().push(index);
    }
    let mut found: Vec<Fight> = Vec::new();
    for (index, face) in all.iter().enumerate() {
        if face.area < LEAST {
            continue;
        }
        let [x, y, z, step] = key(face);
        let samples = {
            let m = face.within();
            [m, m.lerp(face.places[0], 0.6), m.lerp(face.places[1], 0.6), m.lerp(face.places[2], 0.6)]
        };
        for near in [step - 1, step, step + 1] {
            for &other in planes.get(&[x, y, z, near]).into_iter().flatten() {
                let it = &all[other];
                if other <= index || it.area < LEAST || it.out.dot(face.out) < 0.5 || (it.places[0] - face.places[0]).dot(face.normal).abs() > CLOSE {
                    continue;
                }
                let backwards = it.within();
                let place = samples.into_iter().find(|&at| it.holds(at, 0.0005)).or_else(|| face.holds(backwards, 0.0005).then_some(backwards));
                let Some(place) = place else { continue };
                if !face.differs(it, place) || face.out.y < -0.7 && place.y - lot.level < 2.0 || !seen(&all, place, face.out) {
                    continue;
                }
                let own = place - middle;
                let flat = vec2(own.x, own.z);
                let place = vec3(flat.dot(lot.right()), own.y, flat.dot(lot.into));
                found.push(Fight { area: face.area.min(it.area), place, paints: [(face.look, face.tint), (it.look, it.tint)] });
            }
        }
    }
    found.sort_by(|a, b| b.area.total_cmp(&a.area));
    found
}
