//! Looks for faces of buildings that lie in the same place, look the same way and are painted
//! differently: the GPU draws now one of them and now the other, which flickers. (Two sides of
//! something thin may lie in the same place: see `town` in town.wgsl.)
//! `cargo run --release -p studio-town --example flicker [-- KIND…]` names those that somebody
//! could see, the largest first: where they are in metres to the right, up and into the lot.

use std::collections::HashMap;
use std::sync::Arc;

use glam::{Vec2, Vec3, vec3};
use studio_core::*;
use studio_town::{Detail, Lot, Mesh, Settled, build};

/// Faces closer to each other than this fight for the same pixels, in metres.
const CLOSE: f32 = 0.0004;
/// Nobody sees what is smaller, in square metres.
const LEAST: f32 = 0.0009;
/// So many lots of every kind are looked at, and so many places of each kind are named.
const LOTS: usize = 5;
const NAMED: usize = 14;

struct Face {
    places: [Vec3; 3],
    normal: Vec3,
    /// Which way its corners say that it looks.
    out: Vec3,
    look: u8,
    tint: [u8; 3],
    area: f32,
}

fn faces(mesh: &Mesh) -> Vec<Face> {
    let one = |it: &[u32]| {
        let corners = [0, 1, 2].map(|at| &mesh.corners[it[at] as usize]);
        let places = corners.map(|it| Vec3::from(it.position));
        let cross = (places[1] - places[0]).cross(places[2] - places[0]);
        let [x, y, z, _] = corners[0].normal;
        let [r, g, b, _] = corners[0].tint;
        let out = vec3(f32::from(x), f32::from(y), f32::from(z)).normalize_or_zero();
        Face { places, normal: cross.normalize_or_zero(), out, look: corners[0].look[0], tint: [r, g, b], area: 0.5 * cross.length() }
    };
    mesh.indices.chunks(3).chain(mesh.small.chunks(3)).map(one).filter(|it| it.area > 1e-7).collect()
}

/// Whether a place in its plane lies inside of it, and at least `margin` from its edges.
fn holds(face: &Face, at: Vec3, margin: f32) -> bool {
    let [a, b, c] = face.places;
    let inner = |from: Vec3, to: Vec3| (to - from).cross(at - from).dot(face.normal) > margin * (to - from).length();
    inner(a, b) && inner(b, c) && inner(c, a)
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
        if far <= 0.0 || far > nearest.0 + 0.001 || !holds(it, from + way * far, -0.0005) {
            continue;
        }
        let outside = it.out.dot(way) < 0.0;
        nearest = if far < nearest.0 - 0.001 { (far, outside) } else { (far.min(nearest.0), outside && nearest.1) };
    }
    // Between two things that touch each other nobody looks.
    nearest.1 && nearest.0 > 0.01
}

struct Fight {
    area: f32,
    place: Vec3,
    text: String,
}

fn fights(lot: &Lot, detail: Detail) -> Vec<Fight> {
    let mut mesh = Mesh::default();
    build(&mut mesh, detail, lot);
    let all = faces(&mesh);
    // Those in the same plane, whichever side they show.
    let mut planes: HashMap<[i32; 4], Vec<usize>> = HashMap::new();
    let middle = lot.front.extend(lot.level).xzy_();
    let key = |face: &Face| {
        let n = face.normal;
        let sign = if n.y.abs() > 0.02 { n.y.signum() } else if n.x.abs() > 0.02 { n.x.signum() } else { n.z.signum() };
        let n = n * sign;
        ([n.x, n.y, n.z].map(|it| (it * 60.0).round() as i32), (face.places[0] - middle).dot(n))
    };
    for (index, face) in all.iter().enumerate() {
        let ([x, y, z], far) = key(face);
        planes.entry([x, y, z, (far / 0.002).floor() as i32]).or_default().push(index);
    }
    let mut found: Vec<Fight> = Vec::new();
    for (index, face) in all.iter().enumerate() {
        if face.area < LEAST {
            continue;
        }
        let ([x, y, z], far) = key(face);
        let step = (far / 0.002).floor() as i32;
        // Not quite in the middle, where the triangles of other rectangles often meet.
        let middle_of = |it: &Face| 0.25 * it.places[0] + 0.36 * it.places[1] + 0.39 * it.places[2];
        let samples = {
            let m = middle_of(face);
            [m, m.lerp(face.places[0], 0.6), m.lerp(face.places[1], 0.6), m.lerp(face.places[2], 0.6)]
        };
        for near in [step - 1, step, step + 1] {
            for &other in planes.get(&[x, y, z, near]).into_iter().flatten() {
                let it = &all[other];
                if other <= index && it.area >= LEAST || it.area < LEAST {
                    continue;
                }
                let differs = it.look != face.look || it.tint.iter().zip(face.tint).any(|(a, b)| a.abs_diff(b) > 14);
                let differs = differs && it.out.dot(face.out) > 0.5;
                if !differs || (it.places[0] - face.places[0]).dot(face.normal).abs() > CLOSE {
                    continue;
                }
                let backwards = middle_of(it);
                let place = samples.into_iter().find(|&at| holds(it, at, 0.0005)).or_else(|| holds(face, backwards, 0.0005).then_some(backwards));
                let Some(place) = place else { continue };
                if face.out.y < -0.7 && place.y - lot.level < 2.0 || !seen(&all, place, face.out) {
                    continue;
                }
                let own = place - vec3(lot.front.x, lot.level, lot.front.y);
                let flat = Vec2::new(own.x, own.z);
                let at = vec3(flat.dot(lot.right()), own.y, flat.dot(lot.into));
                let text = format!("look {} {:?} on look {} {:?}", face.look, face.tint, it.look, it.tint);
                found.push(Fight { area: face.area.min(it.area), place: at, text });
            }
        }
    }
    found.sort_by(|a, b| b.area.total_cmp(&a.area));
    found
}

trait Swizzle {
    fn xzy_(self) -> Vec3;
}

impl Swizzle for Vec3 {
    fn xzy_(self) -> Vec3 {
        vec3(self.x, self.z, self.y)
    }
}

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    let gpu = Gpu::open().expect("a GPU");
    let scene = Scene::island();
    let network = Arc::new(Network::of(&scene));
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&network);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    let heights = terrain.heights_now(&gpu).clone();
    let pools: Vec<Pool> = scene.lakes.iter().filter_map(|lake| lake.fill(&heights, scene.sea)).collect();
    let settled = Settled::new(&scene, &network, &heights, &pools);
    let mut looked: HashMap<String, Vec<&Lot>> = HashMap::new();
    for lot in &settled.lots {
        let kind = format!("{:?}", lot.kind);
        if wanted.is_empty() || wanted.contains(&kind) {
            let own = looked.entry(kind).or_default();
            if own.len() < LOTS {
                own.push(lot);
            }
        }
    }
    let mut kinds: Vec<_> = looked.into_iter().collect();
    kinds.sort_by(|a, b| a.0.cmp(&b.0));
    std::thread::scope(|scope| {
        let jobs: Vec<_> = kinds
            .iter()
            .map(|(kind, lots)| {
                scope.spawn(move || {
                    let mut text = String::new();
                    for detail in [Detail::Near, Detail::Middle] {
                        let mut all: Vec<(usize, Fight)> = Vec::new();
                        for (index, lot) in lots.iter().enumerate() {
                            all.extend(fights(lot, detail).into_iter().map(|it| (index, it)));
                        }
                        let area: f32 = all.iter().map(|it| it.1.area).sum();
                        text += &format!("{kind}, {detail:?}: {} places on {} lots, {area:.2} m² in all\n", all.len(), lots.len());
                        all.sort_by(|a, b| b.1.area.total_cmp(&a.1.area));
                        for (index, it) in all.iter().take(NAMED) {
                            let Vec3 { x, y, z } = it.place;
                            text += &format!("    {:.4} m² at {x:.3} {y:.3} {z:.3} of lot {index}: {}\n", it.area, it.text);
                        }
                    }
                    for lot in lots {
                        text += &format!("  {kind} at {:.2}, {:.2}: level {:.3}, street {:.3}\n", lot.front.x, lot.front.y, lot.level, lot.street);
                    }
                    text
                })
            })
            .collect();
        for job in jobs {
            print!("{}", job.join().expect("it can be looked at"));
        }
    });
}
