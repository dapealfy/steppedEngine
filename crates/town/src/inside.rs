//! Rooms that one walks into from the street and that daylight reaches through their doors and
//! windows: walls with holes in them, floors and ceilings that are darker further inside, and
//! leaves of doors that turn. Shops whose rooms lie behind glass have no need of this.
//!
//! Every wall has its holes at every detail, for people walk through them.

use glam::{Vec2, Vec3, vec2, vec3};

use crate::mesh::{Detail, Kit, Paint, flat, out_of};

/// Where daylight comes into a room.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hole {
    pub middle: Vec3,
    /// Into the room.
    pub way: Vec3,
    /// In square metres, or less if there is something in front of it.
    pub area: f32,
}

/// All daylight in a room.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Daylight<'a> {
    /// How much there is everywhere.
    pub base: f32,
    /// How far apart the corners are that know how bright it is there: less in a small room.
    pub grain: f32,
    pub holes: &'a [Hole],
}

impl Daylight<'_> {
    /// How much of the sky something there would have to see in the open to be as bright.
    pub fn at(&self, place: Vec3, out: Vec3) -> f32 {
        let through = |hole: &Hole| {
            let far = hole.middle.distance(place).max(0.2);
            let way = (hole.middle - place) / far;
            // What looks away from it gets what the other walls throw back.
            let faced = 0.3 + 0.7 * way.dot(out).max(0.0);
            hole.area * (-way.dot(hole.way)).max(0.0) * faced / (far * far + 0.5 * hole.area)
        };
        (self.base + self.holes.iter().map(through).sum::<f32>()).min(1.0)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Light<'a> {
    /// Outdoors: how much of the sky its foot and its head see.
    Open([f32; 2]),
    Day(Daylight<'a>),
}

/// One side of a wall: two paints, one above the other, and its light.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Coat<'a> {
    pub low: Paint,
    /// Up to there, counted like the heights of the wall.
    pub edge: f32,
    pub high: Paint,
    pub light: Light<'a>,
}

/// A hole in a wall: from where to where along it, and between which heights.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Gap {
    pub along: [f32; 2],
    pub up: [f32; 2],
}

/// A wall between two places on the plan, which are in its middle.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Partition<'a> {
    pub from: Vec2,
    pub to: Vec2,
    pub low: f32,
    pub high: f32,
    pub thick: f32,
    /// The side that [`out_of`] points to, and the other one.
    pub outer: Coat<'a>,
    pub inner: Coat<'a>,
    pub gaps: &'a [Gap],
}

/// A flat rectangle whose picture is laid out in metres: one of its corners, and the ways along
/// its two edges.
struct Sheet {
    corner: Vec3,
    along: Vec3,
    up: Vec3,
    out: Vec3,
}

impl Light<'_> {
    /// How far apart the corners of what it shines on are.
    fn step(&self, detail: Detail) -> f32 {
        match (self, detail) {
            (Self::Day(day), Detail::Near) => day.grain,
            (Self::Day(day), Detail::Middle) => 2.3 * day.grain,
            _ => f32::INFINITY,
        }
    }
}

/// The places along an edge where a sheet is divided: at those given, and between them often
/// enough.
fn lines(long: f32, given: impl Iterator<Item = f32>, step: f32) -> Vec<f32> {
    let mut fixed: Vec<f32> = given.filter(|it| (0.002..long - 0.002).contains(it)).chain([0.0, long]).collect();
    fixed.sort_by(f32::total_cmp);
    fixed.dedup_by(|a, b| (*a - *b).abs() < 0.002);
    let mut all = vec![0.0];
    for pair in fixed.windows(2) {
        let parts = ((pair[1] - pair[0]) / step - 0.01).ceil().max(1.0);
        all.extend((1..=parts as u32).map(|it| pair[0] + (pair[1] - pair[0]) * it as f32 / parts));
    }
    all
}

impl Kit<'_> {
    /// Adds the pieces of a sheet between some lines, except for those that `paint` leaves out.
    /// It gets the middle of a piece.
    fn pieces(&mut self, sheet: &Sheet, columns: &[f32], rows: &[f32], light: Light<'_>, paint: &dyn Fn(Vec2) -> Option<Paint>) {
        let tall = rows.last().copied().unwrap_or(1.0).max(0.01);
        let open = |place: Vec3, up: f32| match light {
            Light::Open([foot, head]) => foot + (head - foot) * up / tall,
            Light::Day(day) => day.at(place, sheet.out),
        };
        for row in rows.windows(2) {
            for column in columns.windows(2) {
                let Some(paint) = paint(vec2(column[0] + column[1], row[0] + row[1]) * 0.5) else { continue };
                let corners = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(i, j)| (column[i], row[j]));
                let places = corners.map(|(x, y)| sheet.corner + sheet.along * x + sheet.up * y);
                let opens = std::array::from_fn(|it| open(places[it], corners[it].1));
                self.quad(places, sheet.out, places.map(|it| flat(it, sheet.out)), opens, paint);
            }
        }
    }

    pub(crate) fn partition(&mut self, wall: &Partition<'_>) {
        let long = wall.from.distance(wall.to);
        let along = (wall.to - wall.from) / long;
        let out = out_of(wall.from, wall.to);
        let (along, out) = (vec3(along.x, 0.0, along.y), vec3(out.x, 0.0, out.y));
        let from = vec3(wall.from.x, wall.low, wall.from.y);
        for (coat, side) in [(&wall.outer, 1.0), (&wall.inner, -1.0)] {
            let step = coat.light.step(self.detail);
            let columns = lines(long, wall.gaps.iter().flat_map(|it| it.along), step);
            let edges = wall.gaps.iter().flat_map(|it| it.up).chain([coat.edge]).map(|it| it - wall.low);
            let rows = lines(wall.high - wall.low, edges, step);
            let sheet = Sheet { corner: from + out * side * 0.5 * wall.thick, along, up: Vec3::Y, out: out * side };
            self.pieces(&sheet, &columns, &rows, coat.light, &|at| {
                let up = at.y + wall.low;
                let hole = wall.gaps.iter().any(|it| (it.along[0]..it.along[1]).contains(&at.x) && (it.up[0]..it.up[1]).contains(&up));
                (!hole).then_some(if up < coat.edge { coat.low } else { coat.high })
            });
        }
        self.reveals(wall, long, from, along, out);
    }

    /// An upright of wood on the middle of its foot. Its grain runs upwards, unlike that of
    /// [`Kit::post`].
    pub(crate) fn stave(&mut self, foot: Vec3, size: Vec3, paint: Paint) {
        self.beam(foot, foot + Vec3::Y * size.y, size.x, size.z, paint);
    }

    /// The inner sides of its holes, and its ends.
    fn reveals(&mut self, wall: &Partition<'_>, long: f32, from: Vec3, along: Vec3, out: Vec3) {
        let deep = 0.5 * wall.thick * out;
        let at = |x: f32, y: f32| from + along * x + Vec3::Y * (y - wall.low);
        let open = |place: Vec3| {
            let sees = |coat: &Coat<'_>| match coat.light {
                Light::Open([foot, _]) => foot,
                Light::Day(day) => day.at(place, along),
            };
            0.5 * (sees(&wall.outer) + sees(&wall.inner))
        };
        let whole = Gap { along: [0.0, long], up: [wall.low, wall.high] };
        for (index, gap) in wall.gaps.iter().chain([&whole]).enumerate() {
            let ends = index == wall.gaps.len();
            let [[a, b], [low, high]] = [gap.along, gap.up];
            let inwards = if ends { -1.0 } else { 1.0 };
            let coat = &wall.outer;
            for (x, way) in [(a, along * inwards), (b, -along * inwards)] {
                // There is no wall beside a hole that goes to its very end.
                if !ends && !(0.002..long - 0.002).contains(&x) {
                    continue;
                }
                let light = open(at(x, 0.5 * (low + high)));
                for (from, to, paint) in [(low, coat.edge.clamp(low, high), coat.low), (coat.edge.clamp(low, high), high, coat.high)] {
                    if to - from > 0.002 {
                        self.face([at(x, from) - deep, at(x, from) + deep, at(x, to) + deep, at(x, to) - deep], way, light, paint);
                    }
                }
            }
            if ends {
                continue;
            }
            for (y, way, hidden) in [(high, Vec3::NEG_Y, wall.high - high < 0.002), (low, Vec3::Y, low - wall.low < 0.002)] {
                if !hidden {
                    let paint = if y < coat.edge { coat.low } else { coat.high };
                    self.face([at(a, y) - deep, at(b, y) - deep, at(b, y) + deep, at(a, y) + deep], way, open(at(0.5 * (a + b), y)), paint);
                }
            }
        }
    }

    /// A floor, or a ceiling if `down` says so: `[x0, z0, x1, z1]`.
    pub(crate) fn lit_level(&mut self, [x0, z0, x1, z1]: [f32; 4], y: f32, down: bool, day: Daylight<'_>, paint: Paint) {
        let step = Light::Day(day).step(self.detail);
        let (columns, rows) = (lines(x1 - x0, std::iter::empty(), step), lines(z1 - z0, std::iter::empty(), step));
        let out = if down { Vec3::NEG_Y } else { Vec3::Y };
        let sheet = Sheet { corner: vec3(x0, y, z0), along: Vec3::X, up: Vec3::Z, out };
        self.pieces(&sheet, &columns, &rows, Light::Day(day), &|_| Some(paint));
    }
}

/// Where somebody gets to in a building, for tests.
#[cfg(test)]
pub(crate) mod ways {
    use glam::{Vec2, Vec3, vec2, vec3};

    use crate::mesh::Mesh;

    const CELL: f32 = 0.1;
    /// One steps onto what is lower, and walks below what is higher.
    const KNEE: f32 = 0.42;
    const HEAD: f32 = 1.85;

    pub(crate) struct Ways {
        low: Vec2,
        across: usize,
        reached: Vec<bool>,
    }

    impl Ways {
        /// `mesh` is a building at [`crate::Detail::Far`], as people run into it. They are `body`
        /// thick from their middle, begin at `from` and stay between `low` and `high`.
        pub fn new(mesh: &Mesh, land: [Vec2; 2], from: Vec2, body: f32) -> Self {
            let (mut ways, stands) = Self::of(mesh, land, body);
            let free = |index: usize| !stands[index].iter().any(|it| it[1] > KNEE && it[0] < HEAD);
            let mut next = vec![ways.index(from)];
            while let Some(index) = next.pop() {
                if free(index) && !std::mem::replace(&mut ways.reached[index], true) {
                    next.extend(ways.beside(index));
                }
            }
            ways
        }

        /// The same where floors are not all at one height: they begin on the ground at 0, and climb onto whatever is not
        /// more than a step higher than where they stand.
        pub fn over_steps(mesh: &Mesh, land: [Vec2; 2], from: Vec2, body: f32) -> Self {
            /// A little less than in studio-play, and the height of a person.
            const STEP: f32 = 0.33;
            const TALL: f32 = 1.75;
            let (mut ways, stands) = Self::of(mesh, land, body);
            let mut seen = std::collections::HashSet::new();
            let mut next = vec![(ways.index(from), 0.0_f32)];
            while let Some((index, feet)) = next.pop() {
                let there = &stands[index];
                let feet = there.iter().map(|it| it[1]).filter(|it| *it <= feet + STEP).fold(0.0, f32::max);
                if there.iter().any(|it| it[1] > feet + STEP && it[0] < feet + TALL) || !seen.insert((index, (feet * 50.0) as i32)) {
                    continue;
                }
                ways.reached[index] = true;
                next.extend(ways.beside(index).map(|it| (it, feet)));
            }
            ways
        }

        /// Nothing is reached yet, but each cell knows from which height to which something is there or right beside it.
        fn of(mesh: &Mesh, [low, high]: [Vec2; 2], body: f32) -> (Self, Vec<Vec<[f32; 2]>>) {
            let [across, along] = [high.x - low.x, high.y - low.y].map(|it| (it / CELL).ceil() as usize);
            let mut stands = vec![Vec::new(); across * along];
            let mut stop = |a: Vec3, b: Vec3, near: &dyn Fn(Vec2) -> bool| {
                let cell = |at: f32, from: f32, count: usize| (((at - from) / CELL).max(0.0) as usize).min(count);
                let (x0, x1) = (cell(a.x - body, low.x, across), cell(b.x + body + CELL, low.x, across));
                let (z0, z1) = (cell(a.z - body, low.y, along), cell(b.z + body + CELL, low.y, along));
                for z in z0..z1 {
                    for x in x0..x1 {
                        if near(low + vec2(x as f32 + 0.5, z as f32 + 0.5) * CELL) {
                            stands[z * across + x].push([a.y, b.y]);
                        }
                    }
                }
            };
            for firm in &mesh.firm {
                let (a, b) = (firm.places.into_iter().fold(Vec3::MAX, Vec3::min), firm.places.into_iter().fold(Vec3::MIN, Vec3::max));
                stop(a, b, &|at| at.distance(at.clamp(vec2(a.x, a.z), vec2(b.x, b.z))) < body);
            }
            for three in mesh.standing() {
                let places: [Vec3; 3] = three.map(|it| Vec3::from(mesh.corners[it as usize].position));
                let (a, b) = (places.into_iter().fold(Vec3::MAX, Vec3::min), places.into_iter().fold(Vec3::MIN, Vec3::max));
                stop(a, b, &|at| away(at, places.map(|it| vec2(it.x, it.z))) < body);
            }
            (Self { low, across, reached: vec![false; across * along] }, stands)
        }

        /// The four cells around one.
        fn beside(&self, index: usize) -> impl Iterator<Item = usize> + use<> {
            let (x, across) = (index % self.across, self.across);
            let sides = [(x > 0).then(|| index - 1), (x + 1 < across).then_some(index + 1), index.checked_sub(across), Some(index + across).filter(|it| *it < self.reached.len())];
            sides.into_iter().flatten()
        }

        fn index(&self, at: Vec2) -> usize {
            let cell = ((at - self.low) / CELL).max(Vec2::ZERO);
            cell.y as usize * self.across + (cell.x as usize).min(self.across - 1)
        }

        pub fn get_to(&self, at: Vec2) -> bool {
            self.reached.get(self.index(at)).copied().unwrap_or(false)
        }

        /// The plan as text, for whoever looks for what is in the way.
        pub fn plan(&self) -> String {
            let rows = self.reached.chunks(self.across).step_by(2).map(|row| row.iter().step_by(2).map(|it| if *it { '.' } else { '#' }).chain(['\n']).collect::<String>());
            rows.collect()
        }
    }

    /// How far a place on the plan is from a triangle.
    fn away(at: Vec2, [a, b, c]: [Vec2; 3]) -> f32 {
        let sides = [(a, b), (b, c), (c, a)];
        let turns = sides.map(|(from, to)| (to - from).perp_dot(at - from));
        let flat = (b - a).perp_dot(c - a).abs() < 1e-6;
        if !flat && (turns.iter().all(|it| *it >= 0.0) || turns.iter().all(|it| *it <= 0.0)) {
            return 0.0;
        }
        let to_line = |(from, to): (Vec2, Vec2)| {
            let way = to - from;
            let t = ((at - from).dot(way) / way.length_squared().max(1e-9)).clamp(0.0, 1.0);
            at.distance(from + way * t)
        };
        sides.map(to_line).into_iter().fold(f32::MAX, f32::min)
    }

    #[test]
    fn one_climbs_steps_but_no_walls() {
        use crate::Detail;
        use crate::mesh::Kit;
        let mut mesh = Mesh::default();
        let mut kit = Kit::new(&mut mesh, Detail::Far, Vec3::ZERO, vec2(0.0, 1.0));
        // Two floors of the same height, and a step before one of them.
        kit.solid(vec3(-3.0, 0.0, 3.0), vec3(-0.5, 0.6, 6.0), true);
        kit.solid(vec3(0.5, 0.0, 3.0), vec3(3.0, 0.6, 6.0), true);
        kit.solid(vec3(1.0, 0.0, 2.5), vec3(2.0, 0.3, 3.0), true);
        let ways = Ways::over_steps(&mesh, [vec2(-3.0, 0.0), vec2(3.0, 8.0)], vec2(0.0, 1.0), 0.28);
        assert!(ways.get_to(vec2(-1.5, 4.5)) && !ways.get_to(vec2(1.5, 4.5)), "{}", ways.plan());
    }

    #[test]
    fn walls_and_furniture_stop_people_and_low_things_do_not() {
        use crate::Detail;
        use crate::mesh::{Kit, Paint, look};
        let mut mesh = Mesh::default();
        let mut kit = Kit::new(&mut mesh, Detail::Far, Vec3::ZERO, vec2(0.0, 1.0));
        let paint = Paint::new(look::PLASTER, [200; 3]);
        // A wall with a gap at its left end, and behind it a table and a step.
        kit.upright(vec2(-1.0, 3.0), vec2(3.0, 3.0), 0.0, 2.5, [1.0; 2], paint);
        kit.solid(vec3(0.0, 0.0, 5.0), vec3(1.0, 0.8, 6.0), true);
        kit.solid(vec3(1.5, 0.0, 5.0), vec3(2.5, 0.2, 6.0), true);
        // The kit counts x to the other side than the world when it looks along z.
        let ways = Ways::new(&mesh, [vec2(-3.0, 0.0), vec2(3.0, 8.0)], vec2(0.0, 1.0), 0.28);
        assert!(ways.get_to(vec2(2.0, 4.0)) && ways.get_to(vec2(-2.0, 5.5)) && !ways.get_to(vec2(-0.5, 5.5)) && !ways.get_to(vec2(0.0, 3.0)), "{}", ways.plan());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{Mesh, look};

    const WHITE: Paint = Paint::new(look::PLASTER, [230, 226, 216]);
    const BLUE: Paint = Paint::new(look::PLASTER, [60, 120, 150]);

    fn wall<'a>(gaps: &'a [Gap], holes: &'a [Hole]) -> Partition<'a> {
        let outer = Coat { low: BLUE, edge: 1.0, high: WHITE, light: Light::Open([0.8, 1.0]) };
        let inner = Coat { light: Light::Day(Daylight { base: 0.05, grain: 0.7, holes }), ..outer };
        Partition { from: vec2(0.0, 0.0), to: vec2(6.0, 0.0), low: 0.0, high: 3.0, thick: 0.2, outer, inner, gaps }
    }

    /// The area that one sees of it from its outer side, or from its inner one.
    fn seen(mesh: &Mesh, way: Vec3) -> f32 {
        let place = |it: u32| Vec3::from(mesh.corners[it as usize].position);
        let across = mesh.indices.chunks_exact(3).map(|it| (place(it[1]) - place(it[0])).cross(place(it[2]) - place(it[0])));
        across.map(|it| 0.5 * it.dot(way).max(0.0)).sum()
    }

    #[test]
    fn a_wall_has_its_holes_on_both_sides_at_every_distance() {
        let gaps = [Gap { along: [1.0, 1.9], up: [0.0, 2.1] }, Gap { along: [3.0, 4.2], up: [0.9, 2.0] }];
        for detail in Detail::ALL {
            let mut mesh = Mesh::default();
            Kit::new(&mut mesh, detail, Vec3::ZERO, vec2(0.0, 1.0)).partition(&wall(&gaps, &[]));
            let expected = 6.0 * 3.0 - 0.9 * 2.1 - 1.2 * 1.1;
            for way in [Vec3::Z, Vec3::NEG_Z] {
                assert!((seen(&mesh, way) - expected).abs() < 0.01, "{detail:?}: {} instead of {expected}", seen(&mesh, way));
            }
            // Two jambs, a sill and a lintel around the window, a lintel over the door.
            assert!((seen(&mesh, Vec3::Y) - 0.2 * 1.2).abs() < 0.01 && (seen(&mesh, Vec3::NEG_Y) - 0.2 * 2.1).abs() < 0.01);
        }
    }

    #[test]
    fn it_is_darker_further_from_the_window() {
        let holes = [Hole { middle: vec3(0.0, 1.5, 0.0), way: Vec3::Z, area: 1.2 }];
        let day = Daylight { base: 0.05, grain: 0.7, holes: &holes };
        let floor = |z: f32| day.at(vec3(0.0, 0.0, z), Vec3::Y);
        assert!(floor(0.8) > 1.5 * floor(2.5) && floor(2.5) > 1.2 * floor(5.0) && floor(9.0) > 0.05);
        // What looks at the window is brighter than what looks away, and behind it there is nothing.
        assert!(day.at(vec3(0.0, 1.5, 3.0), Vec3::NEG_Z) > 1.8 * day.at(vec3(0.0, 1.5, 3.0), Vec3::Z));
        assert_eq!(day.at(vec3(0.0, 1.5, -1.0), Vec3::Z), 0.05);
    }
}
