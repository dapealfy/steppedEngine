//! Levels the land of a town once it is decided which lots there are. Each of them then lies as high as the street or
//! the path in front of it, and the ground below it and close beside it is cut and filled to the height of its yard.
//! Behind a pavement it is raised until it is level with that. Further away, and along the paths between the houses,
//! it goes over into the ground that was there. Roads, and what was placed by hand, stay on the ground that they were
//! made for.

use std::f32::consts::SQRT_2;

use glam::{Vec2, vec2};
use studio_core::{HeightField, Near, Pathway, Pavement, Scene};

use crate::layout::{Land, Lot, town_at};

/// The ground lies so much below a yard, and so much below the outer edge of a pavement, in metres.
const BELOW: f32 = 0.06;
const RIM: f32 = 0.02;
/// Behind a pavement it is raised from here to there, counted from the edge of the asphalt.
const VERGE: [f32; 2] = [1.65, 4.1];
/// So far from the asphalt it may also be cut for a yard that lies lower than the street, and so deep: as far down as the
/// outer side of the pavement hides it.
const CUTS: [f32; 2] = [2.1, 0.30];
/// The ground beside a road without one is level with it up to here, and stays as it is.
const SHOULDER: f32 = 3.0;
/// So deep into a lot its ground may slope from the street to the yard.
const SLOPES: f32 = 7.0;
/// Within so many metres a cut gets smaller by two thirds, and on a path, where nobody wants a steep slope.
const FADES: f32 = 5.0;
const PATH_FADES: f32 = 9.0;
/// How often the ground between is brought closer to a smooth slope.
const ROUNDS: usize = 60;
/// No path gets steeper than it was by more than this, where one yard beside it lies lower than the next one.
const STEEPER: f32 = 0.16;
/// Samples along each side of the squares that are worked on.
const TILE: usize = 16;
/// Finer ground than this can be levelled, with so many metres between its samples.
const COARSEST: f32 = 4.0;
/// Nobody sees a smaller change, in metres.
const LEAST: f32 = 0.004;

/// What a sample may do.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum Holds {
    /// It goes along with those around it.
    Free,
    /// The same, on a path. A yard beside it only ever lowers it.
    Path,
    /// It stays where it has been put.
    Fixed,
    /// The same behind a pavement, unless a yard there needs it lower.
    Verge,
}

struct Ground<'a> {
    heights: &'a HeightField,
    side: usize,
    spacing: f32,
    holds: Vec<Holds>,
    /// How much higher each sample gets than it was.
    by: Vec<f32>,
    /// How high it is below a yard or close beside one, the lowest of them if there are several. 0 elsewhere.
    most: Vec<f32>,
    /// The squares close to a lot, by the first sample of each.
    tiles: Vec<[usize; 2]>,
    /// The same as one entry for each square.
    active: Vec<bool>,
}

impl<'a> Ground<'a> {
    fn new(heights: &'a HeightField, lots: &[Lot]) -> Self {
        let side = heights.resolution();
        let across = side.div_ceil(TILE);
        let mut ground = Self {
            heights,
            side,
            spacing: heights.spacing(),
            holds: vec![Holds::Free; side * side],
            by: vec![0.0; side * side],
            most: vec![0.0; side * side],
            tiles: Vec::new(),
            active: vec![false; across * across],
        };
        let margin = TILE as f32 * ground.spacing;
        for lot in lots {
            let (low, high) = around(lot, margin);
            let [low, high] = [low, high].map(|it| ground.nearest(it).map(|at| at / TILE));
            for z in low[1]..=high[1] {
                ground.active[z * across + low[0]..=z * across + high[0]].fill(true);
            }
        }
        let active = ground.active.iter().enumerate().filter(|it| *it.1);
        ground.tiles = active.map(|(tile, _)| [tile % across * TILE, tile / across * TILE]).collect();
        ground
    }

    /// The sample closest to a place, by its column and its row.
    fn nearest(&self, place: Vec2) -> [usize; 2] {
        let at = (place + 0.5 * self.heights.size()) / self.spacing;
        [at.x, at.y].map(|it| (it.round().max(0.0) as usize).min(self.side - 1))
    }

    fn place(&self, [x, z]: [usize; 2]) -> Vec2 {
        vec2(x as f32, z as f32) * self.spacing - 0.5 * self.heights.size()
    }

    /// Goes through the samples between two corners that are close to a lot.
    fn each(&mut self, (low, high): (Vec2, Vec2), mut told: impl FnMut(&mut Self, usize, Vec2)) {
        let across = self.side.div_ceil(TILE);
        let [low, high] = [low, high].map(|it| self.nearest(it));
        for z in low[1]..=high[1] {
            for x in low[0]..=high[0] {
                if self.active[z / TILE * across + x / TILE] {
                    let place = self.place([x, z]);
                    told(self, z * self.side + x, place);
                }
            }
        }
    }

    fn was(&self, at: usize) -> f32 {
        self.heights.heights()[at]
    }

    /// How high the ground is at a place by now.
    fn height(&self, place: Vec2) -> f32 {
        let at = ((place + 0.5 * self.heights.size()) / self.spacing).clamp(Vec2::ZERO, Vec2::splat((self.side - 2) as f32));
        let (cell, share) = (at.floor().as_uvec2(), at.fract());
        let by = |x: u32, z: u32| self.by[(cell.y + z) as usize * self.side + (cell.x + x) as usize];
        let row = |z: u32| by(0, z) + (by(1, z) - by(0, z)) * share.x;
        self.heights.height(place.x, place.y) + row(0) + (row(1) - row(0)) * share.y
    }

    /// Leaves the ground as it is where something stands on it that was placed by hand, and around that.
    fn keep(&mut self, lot: &Lot, reach: f32) {
        self.each(around(lot, reach), |ground, at, place| {
            if lot.distance(place) < reach {
                ground.holds[at] = Holds::Fixed;
            }
        });
    }

    /// Leaves it beside roads and rivers, and raises it behind the pavements in towns.
    fn keep_roads(&mut self, scene: &Scene, land: &Land<'_>) {
        let mut seen = vec![false; self.side * self.side];
        for way in &land.network.ways {
            let steps = (way.course.length / self.spacing).ceil() as usize;
            for step in 0..=steps {
                let along = way.course.length * step as f32 / steps.max(1) as f32;
                let middle = way.course.at(along).place;
                let reach = Vec2::splat(way.half_at(along) + VERGE[1] + self.spacing);
                self.each((middle - reach, middle + reach), |ground, at, place| {
                    if std::mem::replace(&mut seen[at], true) || ground.holds[at] == Holds::Fixed {
                        return;
                    }
                    if land.network.river_within(place, 4.0) {
                        ground.holds[at] = Holds::Fixed;
                        return;
                    }
                    let Some(near) = land.network.at(place) else { return };
                    let way = &land.network.ways[near.way];
                    if way.pavement == Pavement::None || near.edge < VERGE[0] {
                        if near.edge < SHOULDER {
                            ground.holds[at] = Holds::Fixed;
                        }
                    } else if near.edge < VERGE[1]
                        && let Some(edge) = beside(land, &near)
                        && town_at(&scene.towns, place).is_some()
                    {
                        ground.holds[at] = if near.edge > CUTS[0] { Holds::Verge } else { Holds::Fixed };
                        ground.by[at] = edge + way.kerb() + 0.03 - RIM - ground.was(at);
                    }
                });
            }
        }
    }

    /// Notes where the paths between the houses are.
    fn follow(&mut self, path: &Pathway) {
        for ends in path.points.windows(2) {
            let (from, to) = (ends[0].0, ends[1].0);
            let reach = path.half + 0.35;
            let along = to - from;
            self.each((from.min(to) - reach, from.max(to) + reach), |ground, at, place| {
                let share = ((place - from).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
                if place.distance(from + along * share) < reach && ground.holds[at] == Holds::Free {
                    ground.holds[at] = Holds::Path;
                }
            });
        }
    }

    /// Notes how high the ground is to be below a yard, and in front of that below the way that slopes from the street up
    /// or down to it. All four samples around a place decide how high it is there, so those close by count as well.
    fn grade(&mut self, lot: &Lot) {
        let reach = 1.42 * self.spacing;
        self.each(around(lot, reach), |ground, at, place| {
            if lot.distance(place) >= reach {
                return;
            }
            let from = place - lot.front;
            let lower = if from.dot(lot.into) < SLOPES { lot.rise(from.dot(lot.right())).min(0.0) } else { 0.0 };
            let most = lot.level + lower - BELOW;
            if ground.most[at] == 0.0 || most < ground.most[at] {
                ground.most[at] = most;
            }
        });
    }

    /// Lets the ground between all that is held go over from one to the other in smooth slopes.
    fn settle(&mut self) {
        // Whether a sample is held, and how much its neighbours count if it isn't.
        let shares = [FADES, PATH_FADES].map(|it| 1.0 / (4.0 + (self.spacing / it).powi(2)));
        let side = self.side;
        let mut free: Vec<(u32, bool)> = Vec::new();
        let mut paths: Vec<u32> = Vec::new();
        for &[x0, z0] in &self.tiles {
            for z in z0.max(1)..(z0 + TILE).min(side - 1) {
                for x in x0.max(1)..(x0 + TILE).min(side - 1) {
                    let at = z * side + x;
                    let to = (self.most[at] != 0.0).then(|| self.most[at] - self.was(at));
                    if self.holds[at] == Holds::Path {
                        paths.push(at as u32);
                    }
                    match (self.holds[at], to) {
                        // The verge of a road that rises along a lot.
                        (Holds::Fixed, Some(to)) => self.by[at] = self.by[at].min(to.max(0.0)),
                        (Holds::Verge, Some(to)) => self.by[at] = self.by[at].min(to.max(-CUTS[1])),
                        (Holds::Fixed | Holds::Verge, None) => {}
                        (Holds::Free, Some(to)) => self.by[at] = to,
                        (Holds::Path, Some(to)) if to < 0.0 => self.by[at] = to,
                        (holds, _) => free.push((at as u32, holds == Holds::Path)),
                    }
                }
            }
        }
        for round in 0..ROUNDS {
            for &(at, path) in &free {
                let at = at as usize;
                let around = self.by[at - 1] + self.by[at + 1] + self.by[at - side] + self.by[at + side];
                self.by[at] = around * shares[usize::from(path)];
            }
            if round % 4 == 0 {
                self.ease(&paths);
            }
        }
        for _ in 0..8 {
            self.ease(&paths);
        }
    }

    /// Cuts the path before a step in it until there is a ramp instead.
    fn ease(&mut self, paths: &[u32]) {
        let (side, step) = (self.side, STEEPER * self.spacing);
        let around = [1, side - 1, side, side + 1].map(|it| (it, if it == 1 || it == side { step } else { SQRT_2 * step }));
        for &at in paths {
            let at = at as usize;
            for (next, step) in around.into_iter().flat_map(|(off, step)| [(at - off, step), (at + off, step)]) {
                if self.holds[next] == Holds::Path {
                    self.by[at] = self.by[at].min(self.by[next] + step);
                }
            }
        }
    }

    fn done(self) -> HeightField {
        let mut changed: Vec<(u32, f32)> = Vec::new();
        for &[x0, z0] in &self.tiles {
            for z in z0..(z0 + TILE).min(self.side) {
                for x in x0..(x0 + TILE).min(self.side) {
                    let at = z * self.side + x;
                    let (was, most) = (self.was(at), self.most[at]);
                    let mut height = was + self.by[at];
                    if most != 0.0 && matches!(self.holds[at], Holds::Free | Holds::Path) {
                        height = height.min(most);
                    }
                    if (height - was).abs() > LEAST {
                        changed.push((at as u32, height));
                    }
                }
            }
        }
        changed.sort_unstable_by_key(|it| it.0);
        self.heights.levelled(&changed)
    }
}

/// The corners of a box around a lot and so many metres more.
fn around(lot: &Lot, more: f32) -> (Vec2, Vec2) {
    let corners = lot.corners();
    let (low, high) = corners.into_iter().fold((Vec2::MAX, Vec2::MIN), |it, at| (it.0.min(at), it.1.max(at)));
    (low - more, high + more)
}

/// How high the ground is right beside a road, unless it lies on a bridge or in a tunnel there.
fn beside(land: &Land<'_>, near: &Near) -> Option<f32> {
    let way = &land.network.ways[near.way];
    let out = near.station.right() * near.across.signum();
    let edge = land.ground(near.station.place + out * (way.half_at(near.along) + 0.9));
    ((edge - near.station.height).abs() < 0.4).then_some(edge)
}

/// Places along the edges of a lot, at most so many metres apart.
fn rim(lot: &Lot, step: f32) -> impl Iterator<Item = Vec2> {
    let corners = lot.corners();
    (0..4).flat_map(move |side| {
        let (from, to) = (corners[side], corners[(side + 1) % 4]);
        let steps = (from.distance(to) / step).ceil().max(1.0) as usize;
        (0..steps).map(move |at| from.lerp(to, at as f32 / steps as f32))
    })
}

/// The lowest that a yard can be: the ground of the roads and of what was placed by hand must not stick out of it.
fn lowest(land: &Land<'_>, by_hand: &[Lot], lot: &Lot) -> f32 {
    let close: Vec<&Lot> = by_hand.iter().filter(|it| it.distance(lot.middle()) < 0.5 * (lot.width + lot.depth) + 6.0).collect();
    let mut least = f32::MIN;
    for place in rim(lot, 1.0) {
        let road = land.network.at(place).filter(|it| it.edge < SHOULDER + 0.3).is_some_and(|it| beside(land, &it).is_some());
        if road || close.iter().any(|it| it.distance(place) < 3.0) {
            least = least.max(land.ground(place) + 0.05);
        }
    }
    least
}

/// Levels the land of all lots but the first few, which were placed by hand. Returns the ground as it is then.
pub fn level(scene: &Scene, land: &Land<'_>, lots: &mut [Lot], by_hand: usize, paths: &mut [Pathway]) -> HeightField {
    let (by_hand, lots) = lots.split_at_mut(by_hand);
    if lots.is_empty() || land.heights.spacing() > COARSEST {
        return land.heights.clone();
    }
    let mut ground = Ground::new(land.heights, lots);
    let reach = 1.42 * ground.spacing;
    for lot in &*by_hand {
        ground.keep(lot, reach + 1.0);
    }
    ground.keep_roads(scene, land);
    for path in &*paths {
        ground.follow(path);
    }
    // First those at the streets. The paths between them go along.
    for lot in lots.iter_mut().filter(|it| !it.inner) {
        let [left, right] = [-0.5, 0.5].map(|it| land.ground(lot.at(it * lot.width, -0.4)));
        lot.tilt = ((right - left) / lot.width).clamp(-0.15, 0.15);
        lot.level = (lot.street + 0.03).max(lowest(land, by_hand, lot));
        ground.grade(lot);
    }
    ground.settle();
    // Then those behind them, which go along with their path as it lies by now. It gives way to them once more, and so
    // the fronts of their yards go down or up to where it ends up.
    for settled in [false, true] {
        for lot in lots.iter_mut().filter(|it| it.inner) {
            let steps = lot.width.ceil();
            let across = (0..=steps as usize).map(|step| lot.width * (step as f32 / steps - 0.5));
            let front: Vec<Vec2> = across.map(|it| vec2(it, ground.height(lot.at(it, -0.5)))).collect();
            let middle = front.iter().map(|it| it.y).sum::<f32>() / front.len() as f32;
            let slope = front.iter().map(|it| it.x * it.y).sum::<f32>() / front.iter().map(|it| it.x * it.x).sum::<f32>();
            lot.tilt = slope.clamp(-0.15, 0.15);
            lot.street = middle + 0.02;
            if !settled {
                // Where the path bends upwards its ground may lie a little higher than the yard, but not much.
                let above = front.iter().map(|it| it.y - middle - lot.tilt * it.x).fold(0.0, f32::max);
                lot.level = (middle + 0.05 + (above - 0.1).max(0.0)).max(lowest(land, by_hand, lot));
            }
            lot.level = lot.level.max(lot.street + 0.03);
            ground.grade(lot);
        }
        if !settled {
            ground.settle();
        }
    }
    let ground = ground.done();
    let height = |at: Vec2| ground.height(at.x, at.y);
    for lot in lots {
        lot.low = rim(lot, 1.5).map(height).fold(lot.level - BELOW, f32::min);
    }
    for (place, known) in paths.iter_mut().flat_map(|it| &mut it.points) {
        *known = height(*place);
    }
    ground
}

#[cfg(test)]
mod tests {
    use studio_core::{Id, Network, Road, RoadKind, RoadPoint, Town};

    use super::*;
    use crate::Settled;

    /// How high the land was before the roads came: it rises to the south-east, with low hills on it.
    fn natural(at: Vec2) -> f32 {
        20.0 + 0.04 * at.x + 0.03 * at.y + 0.5 * (0.11 * at.x).sin() * (0.09 * at.y).cos()
    }

    /// A town at two streets, only one of which has a pavement, on the ground that the roads were laid into.
    fn town() -> (Scene, Network, HeightField) {
        let mut scene = Scene::new(1024.0);
        let road = |id: u32, ends: [Vec2; 2], pavement: Pavement| {
            let points = ends.map(|it| RoadPoint { place: it, height: natural(it), bridge: false, tunnel: false });
            Road { id: Id(id), pavement: Some(pavement), ..Road::new(RoadKind::Street, points.to_vec()) }
        };
        scene.roads = vec![
            road(901, [vec2(-200.0, 0.0), vec2(200.0, 0.0)], Pavement::Blocks),
            road(902, [vec2(0.0, -180.0), vec2(0.0, 180.0)], Pavement::None),
        ];
        scene.towns = vec![Town { id: Id(903), ..Town::new("Desa", Vec2::ZERO, 220.0) }];
        let network = Network::of(&scene);
        let samples = (0..513 * 513).map(|index| {
            let place = vec2((index % 513) as f32, (index / 513) as f32) * 2.0 - 512.0;
            network.at(place).map_or(natural(place), |near| {
                let apart = 0.9 * (near.edge - 3.2).max(0.0);
                natural(place).clamp(near.station.height - apart, near.station.height + apart)
            })
        });
        let heights = HeightField::new(1024.0, 513, samples.collect());
        (scene, network, heights)
    }

    #[test]
    fn yards_are_level_with_their_street_and_no_ground_comes_through_them() {
        let (scene, network, heights) = town();
        let settled = Settled::new(&scene, &network, &heights, &[]);
        let ground = settled.ground(&heights);
        assert!(settled.lots.len() > 80, "{}", settled.lots.len());
        let (mut places, mut wrong, mut worst, mut steps) = (0, 0, 0.0_f32, 0);
        for lot in &settled.lots {
            let above = lot.level - lot.street;
            assert!((0.02..1.5).contains(&above), "a yard lies {above:.2} m above its street: {lot:?}");
            steps += usize::from(above > 0.3 + lot.tilt.abs() * 0.5 * lot.width);
            // At its borders the ground is on its way up to the yard beside it, where that lies higher.
            for z in 2..=(2.0 * lot.depth) as usize - 2 {
                for x in 2..=(2.0 * lot.width) as usize - 2 {
                    let (across, inward) = (0.5 * (x as f32 - lot.width), 0.5 * z as f32);
                    // No yard slopes all the way to where its ground may.
                    let lower = if inward < SLOPES - 2.0 { lot.rise(across).min(0.0) } else { 0.0 };
                    let at = lot.at(across, inward);
                    let through = ground.height(at.x, at.y) - lot.level - lower;
                    places += 1;
                    wrong += usize::from(through > 0.02);
                    worst = worst.max(through);
                }
            }
        }
        assert!(steps * 10 < settled.lots.len(), "{steps} of {} yards need steps to their street", settled.lots.len());
        assert!(wrong * 100 < places && worst < 0.5, "the ground comes through at {wrong} of {places} places, by up to {worst:.2} m");
    }

    #[test]
    fn roads_stay_as_they_are_and_the_ground_meets_the_pavement() {
        let (scene, network, heights) = town();
        let ground = Settled::new(&scene, &network, &heights, &[]).ground(&heights);
        let mut raised = 0;
        for step in 0..180 {
            for side in [-1.0, 1.0] {
                let way = &network.ways[0];
                let station = way.course.at(20.0 + 2.0 * step as f32);
                let at = |out: f32| station.place + station.right() * side * (way.half + out);
                let rise = |out: f32| ground.height(at(out).x, at(out).y) - heights.height(at(out).x, at(out).y);
                // The curve through the samples goes along a little where the next one but one is lower.
                assert!(rise(-1.0).abs() < 0.02, "{:.3} m at {:.2}", rise(-1.0), at(-1.0));
                raised += usize::from(network.at(at(2.4)).is_some_and(|it| it.way == 0) && (0.05..way.kerb() + 0.05).contains(&rise(2.4)));
            }
        }
        // Elsewhere there are ways into yards that lie lower.
        assert!(raised > 200, "only {raised} of 360 places behind the pavement");
    }

    #[test]
    fn levelling_once_more_changes_nothing() {
        let (scene, network, heights) = town();
        let once = Settled::new(&scene, &network, &heights, &[]);
        let ground = once.ground(&heights);
        assert_ne!(ground.heights(), heights.heights());
        let twice = Settled::new(&scene, &network, &ground, &[]);
        assert_eq!(once.lots, twice.lots);
        assert_eq!(ground.heights(), twice.ground(&ground).heights());
        // Nobody asks a town for the ground of another one.
        assert_eq!(once.ground(&HeightField::level(1024.0, 513)).range(), (0.0, 0.0));
    }

    #[test]
    fn nobody_has_to_climb_on_the_paths_between_the_houses() {
        let (scene, network, heights) = town();
        let settled = Settled::new(&scene, &network, &heights, &[]);
        // This land is steeper than that of any town on the island.
        let (mut long, mut ramps) = (0.0, 0.0);
        for it in settled.paths.iter().flat_map(|it| it.points.windows(2)) {
            let far = it[0].0.distance(it[1].0);
            let steep = (it[1].1 - it[0].1).abs() / far.max(0.5);
            assert!(steep < 0.7, "{steep:.2} from {:?} to {:?}", it[0], it[1]);
            long += far;
            ramps += if steep > 0.3 { far } else { 0.0 };
        }
        assert!(ramps < 0.02 * long, "{ramps:.0} of {long:.0} m are too steep");
    }
}
