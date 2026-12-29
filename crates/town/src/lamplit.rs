//! Floors, walls and ceilings of rooms whose lamps are on all day. In there light comes from everywhere, so nothing has
//! a sharp shadow. What gives such a room its depth is that less light gets to the foot of a wall, into its corners and
//! under whatever stands there. So these surfaces are cut into fields along the edges of all that, and every corner of a
//! field knows how much light is left for it.

use glam::{Vec2, Vec3, vec2, vec3};

use crate::mesh::{Detail, Kit, Paint, flat, look, out_of};

/// Lines of long lamps run into a room: how far apart they are, how long a pair of lamps is, how far one pair is from
/// the next one, and the first one from the front. `ceiling_mirrored` in rooms.wgsl has the same numbers.
pub(crate) const LINES_APART: f32 = 1.8;
const PAIR: f32 = 2.44;
const PAIRS_APART: f32 = 3.0;
const FIRST_PAIR: f32 = 1.8;

/// How many such lines a room has, half as wide and as deep as that, and where each pair of lamps is: `[x0, z0, x1, z1]`.
/// The last ones do not reach much further than `until`.
pub(crate) fn tubes_in([half, deep]: [f32; 2], until: f32) -> (usize, Vec<[f32; 4]>) {
    let lines = ((2.0 * half - 0.9) / LINES_APART) as usize + 1;
    let pairs = ((until - FIRST_PAIR - 0.3 * PAIR) / PAIRS_APART).max(0.0) as usize + 1;
    let lamp = |(line, pair): (usize, usize)| {
        let (x, z) = ((line as f32 - 0.5 * (lines as f32 - 1.0)) * LINES_APART, FIRST_PAIR + PAIRS_APART * pair as f32);
        [x - 0.03, z - 0.5 * PAIR, x + 0.03, (z + 0.5 * PAIR).min(deep - 0.2)]
    };
    (lines, (0..lines).flat_map(|line| (0..pairs).map(move |pair| lamp((line, pair)))).collect())
}

/// Something that stands in a room and keeps light from what is around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stands {
    /// From where to where it reaches: `[x0, z0, x1, z1]`.
    pub area: [f32; 4],
    pub high: f32,
}

impl Stands {
    pub fn new(area: [f32; 4], high: f32) -> Self {
        Self { area, high }
    }

    fn far(&self, at: Vec2) -> f32 {
        let [x0, z0, x1, z1] = self.area;
        vec2((x0 - at.x).max(at.x - x1), (z0 - at.y).max(at.y - z1)).max(Vec2::ZERO).length()
    }

    /// Which share of the light it leaves to a place on the floor: it hides a part of the ceiling, the more the longer
    /// it is, and next to its foot hardly anything arrives.
    pub fn leaves_floor(&self, at: Vec2) -> f32 {
        let [x0, z0, x1, z1] = self.area;
        let (far, long) = (self.far(at), (x1 - x0).max(z1 - z0));
        let hidden = 0.36 * long / (long + 0.5 * self.high) * (1.0 - far / far.hypot(0.45 * self.high));
        (1.0 - hidden) * (1.0 - 0.28 * (-far / 0.07).exp())
    }

    /// The same for a place on a wall. What stands close to it has a soft shadow around itself.
    pub fn leaves_wall(&self, at: Vec3) -> f32 {
        let far = self.far(vec2(at.x, at.z)).hypot((at.y - self.high).max(0.0));
        1.0 - 0.42 * (-far / 0.2).exp()
    }
}

/// Where a surface is cut between two places: at some edges and beside them, but never into strips thinner than 5 cm.
fn cuts(from: f32, to: f32, edges: &[f32], beside: &[f32]) -> Vec<f32> {
    let mut cuts = vec![from, to];
    for shift in [0.0].iter().chain(beside) {
        for edge in edges {
            let at = edge + shift;
            if (from..to).contains(&at) && cuts.iter().all(|it| (it - at).abs() > 0.05) {
                cuts.push(at);
            }
        }
    }
    cuts.sort_by(f32::total_cmp);
    cuts
}

/// How much darker something gets towards an edge: by this share at the edge itself, and less with every so many metres.
pub(crate) fn towards(far: f32, share: f32, metres: f32) -> f32 {
    1.0 - share * (-far.max(0.0) / metres).exp()
}

impl Kit<'_> {
    /// Furnishes such a room, and says what stands in it. From afar only those who are in there are known.
    pub(crate) fn filled(&mut self, things: impl Fn(&mut Kit<'_>)) -> Vec<Stands> {
        if self.detail >= Detail::Far {
            let told = self.told_of(&things);
            self.mesh.facts.keepers.extend(told.keepers);
            self.mesh.facts.orders.extend(told.orders);
            self.mesh.facts.customers.extend(told.customers);
            self.mesh.facts.guests.extend(told.guests);
        }
        if self.detail == Detail::Distant {
            return Vec::new();
        }
        let stands = self.standing(|kit| {
            kit.furnished(|kit| {
                if kit.detail < Detail::Far {
                    things(&mut kit.indoors());
                }
            });
        });
        stands.iter().map(|(low, high)| Stands::new([low.x, low.z, high.x, high.z], high.y)).collect()
    }

    /// The floor of a room whose lamps are on, `[x0, z0, x1, z1]`, with what stands on it. Its walls count as well: see
    /// [`walls_of`].
    pub(crate) fn lit_floor(&mut self, [x0, z0, x1, z1]: [f32; 4], y: f32, stands: &[Stands], paint: Paint) {
        let mut kit = self.indoors();
        if !kit.near() {
            return kit.level([x0, z0, x1, z1], y, 0.72, paint);
        }
        let edges = |a: usize, b: usize| -> Vec<f32> { stands.iter().flat_map(|it| [it.area[a], it.area[b]]).collect() };
        let beside = [0.1, -0.1, 0.42, -0.42];
        let (across, along) = (cuts(x0, x1, &edges(0, 2), &beside), cuts(z0, z1, &edges(1, 3), &beside));
        let light = |it: Vec2| 0.95 * stands.iter().map(|one| one.leaves_floor(it)).product::<f32>();
        kit.fields(&across, &along, |it| vec3(it.x, y, it.y), Vec3::Y, light, paint);
    }

    /// A part of a wall of such a room between two heights, seen from the left of the way from the first place to the
    /// second one, as with [`Kit::upright`]. `room` is how high its floor and its ceiling are.
    pub(crate) fn lit_wall(&mut self, [from, to]: [Vec2; 2], [low, high]: [f32; 2], room: [f32; 2], stands: &[Stands], paint: Paint) {
        let mut kit = self.indoors();
        if !kit.near() {
            return kit.upright(from, to, low, high, [0.66, 0.78], paint);
        }
        let (long, out) = (from.distance(to), out_of(from, to));
        let way = (to - from) / long;
        let close = stands.iter().filter(|it| {
            let [x0, z0, x1, z1] = it.area;
            [vec2(x0, z0), vec2(x1, z1)].iter().any(|at| (0.0..0.5).contains(&(*at - from).dot(out).abs()))
        });
        let close: Vec<Stands> = close.copied().collect();
        let ends = close.iter().flat_map(|it| [vec2(it.area[0], it.area[1]), vec2(it.area[2], it.area[3])]).map(|at| (at - from).dot(way));
        let across = cuts(0.0, long, &ends.chain([0.0, long]).collect::<Vec<_>>(), &[0.18, -0.18, 0.6, -0.6]);
        let heights: Vec<f32> = close.iter().map(|it| room[0] + it.high).chain(room).collect();
        let up = cuts(low, high, &heights, &[0.1, -0.1, 0.4, -0.4]);
        let place = |it: Vec2| {
            let at = from + way * it.x;
            vec3(at.x, it.y, at.y)
        };
        let light = |it: Vec2| {
            let edges = towards(it.y - room[0], 0.30, 0.22) * towards(room[1] - it.y, 0.20, 0.25) * towards(it.x.min(long - it.x), 0.26, 0.28);
            0.90 * edges * close.iter().map(|one| one.leaves_wall(place(it) - Vec3::Y * room[0])).product::<f32>()
        };
        kit.fields(&across, &up, place, vec3(out.x, 0.0, out.y), light, paint);
    }

    /// The ceiling of such a room, which is darker along its walls. If there are `lamps` that hang below it, it is
    /// brighter around them: each is told by `[x0, z0, x1, z1]`.
    pub(crate) fn lit_ceiling(&mut self, [x0, z0, x1, z1]: [f32; 4], y: f32, lamps: &[[f32; 4]], paint: Paint) {
        let mut kit = self.indoors();
        if !kit.near() {
            return kit.ceiling([x0, z0, x1, z1], y, 0.86, paint);
        }
        let edges = |from: f32, to: f32, a: usize, b: usize| -> Vec<f32> { [from, to].into_iter().chain(lamps.iter().flat_map(|it| [it[a], it[b]])).collect() };
        let beside = [0.14, -0.14, 0.55, -0.55];
        let (across, along) = (cuts(x0, x1, &edges(x0, x1, 0, 2), &beside), cuts(z0, z1, &edges(z0, z1, 1, 3), &beside));
        let around = |it: Vec2| lamps.iter().map(|&lamp| Stands::new(lamp, 0.0).far(it)).fold(f32::MAX, f32::min);
        let light = |it: Vec2| {
            let near = if lamps.is_empty() { 0.94 } else { 0.82 + 0.18 * (-around(it) / 0.3).exp() };
            near * towards((it.x - x0).min(x1 - it.x), 0.26, 0.22) * towards((it.y - z0).min(z1 - it.y), 0.26, 0.22)
        };
        kit.fields(&across, &along, |it| vec3(it.x, y, it.y), Vec3::NEG_Y, light, paint);
    }

    /// Those lamps below a ceiling that is so high: two tubes end to end on a white body.
    pub(crate) fn tubes(&mut self, lamps: &[[f32; 4]], high: f32) {
        const WHITE: Paint = Paint::new(look::PAINT, [232, 234, 232]).aged(0.0).with([60, 0, 0]);
        const TUBE: Paint = Paint::new(look::LAMP, [255, 251, 242]).with([1, 0, 0]);
        let mut kit = self.little();
        for &[x0, z0, x1, z1] in lamps {
            if !kit.near() {
                kit.ceiling([x0, z0, x1, z1], high - 0.05, 1.0, TUBE);
                continue;
            }
            let (x, body, middle) = (0.5 * (x0 + x1), high - 0.042, 0.5 * (z0 + z1));
            kit.block_shaded(vec3(x0, body, z0), vec3(x1, high, z1), WHITE, [1.0, 0.9], true);
            for [from, to] in [[z0, middle], [middle, z1]] {
                let y = body - 0.020;
                kit.tube(&[vec3(x, y, from + 0.03), vec3(x, y, to - 0.03)], &[0.0135], 6, TUBE);
                for [from, to] in [[from + 0.004, from + 0.03], [to - 0.03, to - 0.004]] {
                    kit.block_shaded(vec3(x - 0.019, y - 0.018, from), vec3(x + 0.019, body, to), WHITE, [0.8, 0.9], true);
                }
            }
        }
    }

    /// A strip along the foot of a wall, seen as [`Kit::lit_wall`] is.
    pub(crate) fn skirting(&mut self, [from, to]: [Vec2; 2], floor: f32, high: f32, paint: Paint) {
        if !self.near() {
            return;
        }
        let (mut kit, out) = (self.little(), out_of(from, to) * 0.014);
        let mut kit = kit.indoors();
        let (a, b, top) = (from + out, to + out, floor + high);
        kit.upright(a, b, floor, top, [0.40, 0.64], paint);
        kit.face([a, b, to, from].map(|it| vec3(it.x, top, it.y)), Vec3::Y, 0.8, paint);
    }

    /// Fields between lines that run across and along a flat surface.
    fn fields(&mut self, across: &[f32], along: &[f32], place: impl Fn(Vec2) -> Vec3, normal: Vec3, light: impl Fn(Vec2) -> f32, paint: Paint) {
        self.fields_around(across, along, place, normal, light, paint, |_| false);
    }

    /// The same without those whose middle lies in a hole.
    #[expect(clippy::too_many_arguments)]
    pub(crate) fn fields_around(
        &mut self,
        across: &[f32],
        along: &[f32],
        place: impl Fn(Vec2) -> Vec3,
        normal: Vec3,
        light: impl Fn(Vec2) -> f32,
        paint: Paint,
        hole: impl Fn(Vec2) -> bool,
    ) {
        let mut corners = Vec::with_capacity(across.len() * along.len());
        for &b in along {
            for &a in across {
                let (at, light) = (place(vec2(a, b)), light(vec2(a, b)));
                corners.push((self.corner(at, normal, flat(at, normal), light, paint), light));
            }
        }
        for row in 0..along.len() - 1 {
            for column in 0..across.len() - 1 {
                if hole(0.5 * vec2(across[column] + across[column + 1], along[row] + along[row + 1])) {
                    continue;
                }
                let first = row * across.len() + column;
                let [p, q, r, s] = [first, first + 1, first + 1 + across.len(), first + across.len()].map(|it| corners[it]);
                // It is folded along the diagonal whose ends are more alike, or the edges of shadows get teeth.
                let folds = if (p.1 - r.1).abs() < (q.1 - s.1).abs() { [p, q, r, s] } else { [q, r, s, p] };
                let [p, q, r, s] = folds.map(|it| it.0);
                self.triangle([p, q, r]);
                self.triangle([p, r, s]);
            }
        }
    }
}

/// The walls around a floor as what stands there, so that it is darker beside them: on the left, at the back and on the
/// right. The front is open or of glass.
pub(crate) fn walls_of([x0, z0, x1, z1]: [f32; 4], high: f32) -> [Stands; 3] {
    [[x0 - 0.1, z0, x0, z1], [x0, z1, x1, z1 + 0.1], [x1, z0, x1 + 0.1, z1]].map(|area| Stands::new(area, high))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{Mesh, look};

    const PAINT: Paint = Paint::new(look::FLOOR, [200; 3]);

    fn made(detail: Detail, build: impl Fn(&mut Kit<'_>)) -> Mesh {
        let mut mesh = Mesh::default();
        build(&mut Kit::new(&mut mesh, detail, Vec3::ZERO, vec2(0.0, 1.0)));
        mesh
    }

    /// How large all triangles are together, and how much light there is at the corner that is closest to a place.
    fn measured(mesh: &Mesh) -> (f32, impl Fn(Vec3) -> f32) {
        let place = |index: u32| Vec3::from(mesh.corners[index as usize].position);
        let area = mesh.indices.chunks(3).map(|it| 0.5 * (place(it[1]) - place(it[0])).cross(place(it[2]) - place(it[0])).length()).sum();
        let light = |at: Vec3| {
            let nearest = mesh.corners.iter().min_by(|a, b| Vec3::from(a.position).distance(at).total_cmp(&Vec3::from(b.position).distance(at))).unwrap();
            -f32::from(nearest.normal[3]) / 127.0
        };
        (area, light)
    }

    #[test]
    fn a_floor_is_dark_beside_a_rack() {
        let area = [-3.0, 0.0, 3.0, 8.0];
        let rack = Stands::new([-1.0, 2.0, 1.0, 6.0], 1.6);
        let mesh = made(Detail::Near, |kit| kit.lit_floor(area, 0.0, &[rack], PAINT));
        let (seen, light) = measured(&mesh);
        assert!((seen - 48.0).abs() < 0.01, "it is {seen} m² large");
        let [beside, near, far] = [1.0, 1.42, 3.0].map(|x| light(vec3(-x, 0.0, 6.0)));
        assert!(beside < 0.7 * far && beside < near && near < far, "{beside} {near} {far}");
        // From afar it is one piece, on which people walk.
        assert_eq!(made(Detail::Far, |kit| kit.lit_floor(area, 0.0, &[rack], PAINT)).triangles(), 2);
    }

    #[test]
    fn a_wall_is_dark_at_its_foot_in_its_corners_and_behind_a_rack() {
        // It is seen from where z is smaller.
        let ends = [vec2(-3.0, 8.0), vec2(3.0, 8.0)];
        let rack = Stands::new([-1.0, 7.6, 1.0, 8.0], 2.0);
        let mesh = made(Detail::Near, |kit| kit.lit_wall(ends, [0.0, 3.0], [0.0, 3.0], &[rack], PAINT));
        let (seen, light) = measured(&mesh);
        assert!((seen - 18.0).abs() < 0.01, "{seen} m² are left");
        let [open, foot, corner, behind] = [[2.0, 1.5], [2.0, 0.0], [3.0, 1.5], [0.0, 1.5]].map(|[x, y]| light(vec3(-x, y, 8.0)));
        assert!(foot < 0.8 * open && corner < 0.85 * open && behind < 0.7 * open, "{open}: {foot} {corner} {behind}");
        assert!(mesh.corners.iter().all(|it| it.normal[2] == -127), "it faces the room");
    }
}
