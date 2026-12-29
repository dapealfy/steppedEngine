//! Parts of buildings that one sees and walks through all the same. What stops people is known from [`Detail::Far`]: what
//! is too small to be seen from there needs a solid of its own (`Kit::solid`). The example `ghosts` lists what has none.

use glam::{IVec3, Vec2, Vec3, ivec3, vec2};

use crate::{Detail, Mesh};

/// Everything is looked at in cells of this size, in metres.
const CELL: f32 = 0.2;
/// Surfaces are looked at in steps of this, in metres.
const STEP: f32 = 0.1;
/// One sinks into a step that is higher than this above what one stands on, and at least so wide, in metres.
const SINKS: f32 = 0.12;
const WIDE: f32 = 0.15;
/// What reaches from here to there above the floor meets a body, in metres.
const BODY: [f32; 2] = [0.36, 1.7];
/// Nobody looks for what is higher above the ground than this, in metres.
const REACHED: f32 = 6.0;

/// Something that one walks through.
#[derive(Clone, Debug)]
pub struct Ghost {
    /// Two corners of a box around it.
    pub low: Vec3,
    pub high: Vec3,
    /// How much there is of it, in cells of 20 cm, and whether these are steps that one sinks into.
    pub cells: usize,
    pub steps: bool,
    /// What most of it is painted with: its look with what this says, and its colour.
    pub paint: ([u8; 4], [u8; 3]),
}

/// A block of cells.
struct Cells {
    low: IVec3,
    size: IVec3,
    marked: Vec<bool>,
}

fn cell(at: Vec3) -> IVec3 {
    (at / CELL).floor().as_ivec3()
}

impl Cells {
    fn new(low: Vec3, high: Vec3) -> Self {
        let low = cell(low) - 2;
        let size = cell(high) + 3 - low;
        Self { low, size, marked: vec![false; size.max(IVec3::ZERO).as_i64vec3().element_product() as usize] }
    }

    fn index(&self, cell: IVec3) -> Option<usize> {
        let at = cell - self.low;
        (at.cmpge(IVec3::ZERO).all() && at.cmplt(self.size).all()).then(|| ((at.y as usize * self.size.z as usize) + at.z as usize) * self.size.x as usize + at.x as usize)
    }

    fn mark(&mut self, cell: IVec3) {
        if let Some(index) = self.index(cell) {
            self.marked[index] = true;
        }
    }

    fn has(&self, cell: IVec3) -> bool {
        self.index(cell).is_some_and(|it| self.marked[it])
    }
}

/// Places all over a triangle.
fn all_over([a, b, c]: [Vec3; 3]) -> impl Iterator<Item = Vec3> {
    let long = a.distance(b).max(b.distance(c)).max(c.distance(a));
    let steps = (long / STEP).ceil().clamp(1.0, 400.0) as usize;
    (0..=steps).flat_map(move |i| (0..=steps - i).map(move |j| a + (b - a) * (i as f32 / steps as f32) + (c - a) * (j as f32 / steps as f32)))
}

/// The two triangles of each side of a solid.
fn sides(places: &[Vec3; 8]) -> impl Iterator<Item = [Vec3; 3]> + '_ {
    const SIDES: [[usize; 4]; 6] = [[0, 1, 2, 3], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]];
    SIDES.into_iter().flat_map(|side| {
        let [a, b, c, d] = side.map(|it| places[it]);
        [[a, b, c], [a, c, d]]
    })
}

/// What can be seen in some meshes from near and is not in the way in one from [`Detail::Far`] of the same things. The
/// leaves of doors are left out: these give way.
pub fn ghosts(near: &[Mesh], far: &Mesh, ground: &dyn Fn(Vec2) -> f32) -> Vec<Ghost> {
    let bounds = near.iter().filter(|it| !it.corners.is_empty()).map(Mesh::bounds);
    let Some((low, high)) = bounds.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) else {
        return Vec::new();
    };
    // All that stops somebody, and how high one can stand at every place on the plan.
    let mut firm = Cells::new(low, high);
    let place = |mesh: &Mesh, it: u32| Vec3::from(mesh.corners[it as usize].position);
    let standing = far.standing().map(|it| it.map(|at| place(far, at)));
    let mut floors: Vec<Vec<f32>> = vec![Vec::new(); (firm.size.x * firm.size.z) as usize];
    let column = |cells: &Cells, at: Vec3| {
        let it = cell(at) - cells.low;
        (it.x >= 0 && it.z >= 0 && it.x < cells.size.x && it.z < cells.size.z).then(|| (it.z * cells.size.x + it.x) as usize)
    };
    for three in standing.chain(far.firm.iter().flat_map(|it| sides(&it.places))) {
        let level = (three[1] - three[0]).cross(three[2] - three[0]).normalize_or_zero().y.abs() > 0.7;
        for at in all_over(three) {
            firm.mark(cell(at));
            if let Some(floor) = column(&firm, at).filter(|_| level).map(|it| &mut floors[it])
                && floor.iter().all(|it| (it - at.y).abs() > 0.01)
            {
                floor.push(at.y);
            }
        }
    }
    let around = |reach: i32| (-reach..=reach).flat_map(move |x| (-1..=1).flat_map(move |y| (-reach..=reach).map(move |z| ivec3(x, y, z))));
    let mut found = [Cells::new(low, high), Cells::new(low, high)];
    let mut all: [Vec<(IVec3, ([u8; 4], [u8; 3]))>; 2] = [Vec::new(), Vec::new()];
    for mesh in near {
        let lists = [&mesh.indices, &mesh.small, &mesh.panes];
        for (list, indices) in lists.into_iter().enumerate() {
            let leaves: Vec<_> = mesh.leaves.iter().map(|it| it.parts[list].clone()).filter(|it| !it.is_empty()).collect();
            for (first, three) in (0..).step_by(3).zip(indices.chunks_exact(3)) {
                if leaves.iter().any(|it| it.contains(&first)) {
                    continue;
                }
                let places = [0, 1, 2].map(|it| place(mesh, three[it]));
                let cross = (places[1] - places[0]).cross(places[2] - places[0]);
                let long = places[0].distance(places[1]).max(places[1].distance(places[2])).max(places[2].distance(places[0]));
                let level = cross.y.abs() > 0.7 * cross.length() && cross.length() > WIDE * long;
                let corner = &mesh.corners[three[0] as usize];
                for at in all_over(places) {
                    let earth = ground(vec2(at.x, at.z));
                    if at.y > earth + REACHED {
                        continue;
                    }
                    let own = cell(at);
                    let below = column(&firm, at).map_or(&[][..], |it| &floors[it]).iter().copied().filter(|it| *it < at.y - 0.02);
                    let above = at.y - below.fold(earth, f32::max);
                    let hit = |reach: i32| around(reach).any(|off| firm.has(own + off));
                    let which = if (BODY[0]..BODY[1]).contains(&above) && !hit(1) {
                        0
                    } else if level && (SINKS..BODY[0]).contains(&above) {
                        // Nobody stands at the foot of a wall. Elsewhere he may be held up by what lies as high right beside.
                        if (2..7).any(|up| around(1).any(|off| firm.has(own + off + IVec3::Y * up))) {
                            continue;
                        }
                        let held = [(0.0, 0.0), (0.15, 0.0), (-0.15, 0.0), (0.0, 0.15), (0.0, -0.15)].into_iter().any(|(x, z)| {
                            let floor = column(&firm, at + Vec3::new(x, 0.0, z)).map_or(&[][..], |it| &floors[it]);
                            floor.iter().any(|it| (it - at.y).abs() < 0.08)
                        });
                        if held {
                            continue;
                        }
                        1
                    } else {
                        continue;
                    };
                    if !found[which].has(own) {
                        found[which].mark(own);
                        let [r, g, b, _] = corner.tint;
                        all[which].push((own, (corner.look, [r, g, b])));
                    }
                }
            }
        }
    }
    // What hangs together is one thing.
    let mut ghosts = Vec::new();
    for (which, all) in all.into_iter().enumerate() {
        let mut paints: std::collections::HashMap<IVec3, ([u8; 4], [u8; 3])> = all.iter().copied().collect();
        for (start, _) in all {
            if !paints.contains_key(&start) {
                continue;
            }
            let (mut next, mut own) = (vec![start], Vec::new());
            let mut ghost = Ghost { low: Vec3::MAX, high: Vec3::MIN, cells: 0, steps: which == 1, paint: Default::default() };
            while let Some(at) = next.pop() {
                let Some(paint) = paints.remove(&at) else { continue };
                own.push(paint);
                ghost.low = ghost.low.min(at.as_vec3() * CELL);
                ghost.high = ghost.high.max((at + 1).as_vec3() * CELL);
                ghost.cells += 1;
                next.extend(around(1).map(|off| at + off).filter(|it| paints.contains_key(it)));
            }
            own.sort_unstable();
            ghost.paint = own.chunk_by(|a, b| a == b).max_by_key(|it| it.len()).map_or(ghost.paint, |it| it[0]);
            ghosts.push(ghost);
        }
    }
    ghosts.sort_by_key(|it| std::cmp::Reverse(it.cells));
    ghosts
}

/// The same for the building on a lot.
pub fn ghosts_of(lot: &crate::Lot) -> Vec<Ghost> {
    let built = |detail| {
        let mut mesh = Mesh::default();
        crate::build(&mut mesh, detail, lot);
        mesh
    };
    ghosts(&[built(Detail::Near)], &built(Detail::Far), &|_| lot.level.min(lot.street))
}

#[cfg(test)]
mod tests {
    use studio_core::BuildingKind;

    use super::*;
    use crate::tests::some_lot;

    /// What is only built for whoever stands close by has to say itself that it is in the way.
    #[test]
    fn nobody_walks_through_walls_and_stairs() {
        let kinds = [
            BuildingKind::House,
            BuildingKind::Cottage,
            BuildingKind::Compound,
            BuildingKind::Villa,
            BuildingKind::Shophouses,
            BuildingKind::Guesthouse,
            BuildingKind::Office,
            BuildingKind::Warung,
            BuildingKind::Cafe,
            BuildingKind::Hall,
            BuildingKind::Temple,
            BuildingKind::Unfinished,
        ];
        let mut found = Vec::new();
        for (kind, seed) in kinds.into_iter().flat_map(|kind| (0..14).map(move |seed| (kind, seed))) {
            let lot = crate::Lot { level: 0.0, low: 0.0, street: 0.0, tilt: 0.0, ..some_lot(kind, seed) };
            for ghost in ghosts_of(&lot) {
                // As wide as a person and as high as a knee, where one can get to it.
                let size = ghost.high - ghost.low;
                let in_the_way = size.x.max(size.z) > 0.5 && (size.y > 0.5 || ghost.steps) && ghost.low.y < 0.9;
                if in_the_way && ghost.cells > 40 {
                    found.push(format!("{kind:?} {seed}: {ghost:?} on a lot at {}", lot.front));
                }
            }
        }
        assert!(found.is_empty(), "{} things are not solid:\n{}", found.len(), found.join("\n"));
    }
}
