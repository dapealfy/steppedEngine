//! What somebody can stand on of a car or a boat: how high its surface is at each place. For the
//! physics it is only a few blunt shapes, and a boat is filled up to its rim, but whoever climbs onto
//! it wants its deck, its bonnet, the bed of a pickup and its seats.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use glam::{Vec2, Vec3, vec2};
use studio_assets::cars::{Model, Role};

/// How large its cells are, in metres.
pub const CELL: f32 = 0.08;
/// Gaps up to so many cells wide between two surfaces are closed: a foot does not fall through them.
const GAPS: usize = 2;
/// What sticks up by so much out of everything around it, in metres, is a mast, a rail or an aerial:
/// nobody stands on it.
const THIN: f32 = 0.16;
/// Under a roof one can stand if there is so much air below it, in metres.
const HEADROOM: f32 = 1.82;
/// So wide is somebody at their hips, for walls, in metres from their middle, and so wide if they
/// have to get past something.
pub const WIDE: f32 = 0.19;
pub const SLIM: f32 = 0.13;
/// So many ways they feel around themselves.
const WAYS: usize = 16;
/// So many times longer than it is a way seems to somebody where they can hardly get through, and where
/// they have to get over something. Such a detour they make for each step up that is too high, and for
/// each metre that it is higher, in metres.
const TIGHT: f32 = 2.0;
const BLOCKED: f32 = 8.0;
const DETOUR: (f32, f32) = (0.4, 2.5);

/// Heights above the middle of its body, in its own frame, row after row from its stern and from its
/// right to its left.
#[derive(Clone, Debug, Default)]
pub struct Relief {
    low: Vec2,
    across: usize,
    heights: Vec<f32>,
}

impl Relief {
    /// That of a whole model. Its wheels and whatever swings at its sides hold nobody. On a boat one
    /// also stands below a roof, and on everything else on it.
    pub fn of(model: &Model, afloat: bool) -> Self {
        let holds = |role: Role| !matches!(role, Role::Lid | Role::Wheel(_) | Role::Mirror | Role::Motor | Role::SteeringWheel | Role::Rotor);
        let parts = || model.parts.iter().filter(|it| holds(it.role));
        let (low, high) = parts().fold((Vec3::MAX, Vec3::MIN), |(low, high), it| (low.min(it.low), high.max(it.high)));
        if low.x > high.x {
            return Self::default();
        }
        let size = ((high - low) / CELL).ceil().max(Vec3::ONE);
        let (across, along) = (size.x as usize, size.z as usize);
        let mut it = Self { low: vec2(low.x, low.z), across, heights: vec![f32::MIN; across * along] };
        let mut layers = vec![Vec::new(); across * along];
        for part in parts() {
            for corners in model.indices[part.first as usize..(part.first + part.count) as usize].chunks_exact(3) {
                it.cover(&mut layers, [0, 1, 2].map(|at| Vec3::from(model.corners[corners[at] as usize].position)));
            }
        }
        for (height, mut layers) in it.heights.iter_mut().zip(layers) {
            layers.sort_by(f32::total_cmp);
            // The lowest one with enough air above it: the floor below the roof of a helm.
            let free = |index: usize| layers.get(index + 1).is_none_or(|above| afloat && above - layers[index] > HEADROOM);
            *height = (0..layers.len()).find(|index| free(*index)).map_or(f32::MIN, |index| layers[index]);
        }
        it.close();
        it.smooth();
        it
    }

    fn along(&self) -> usize {
        self.heights.len() / self.across.max(1)
    }

    /// Notes how high a triangle is above the cells below it.
    fn cover(&self, layers: &mut [Vec<f32>], [a, b, c]: [Vec3; 3]) {
        let flat = [a, b, c].map(|it| (vec2(it.x, it.z) - self.low) / CELL);
        let area = (flat[1] - flat[0]).perp_dot(flat[2] - flat[0]);
        if area.abs() < 1e-5 {
            return;
        }
        let [low, high] = [flat[0].min(flat[1]).min(flat[2]), flat[0].max(flat[1]).max(flat[2])];
        let most = vec2(self.across as f32, self.along() as f32);
        // Only those whose middle is below it.
        let (first, last) = ((low - 0.5).ceil().max(Vec2::ZERO), (high + 0.5).floor().min(most));
        for row in first.y as usize..last.y as usize {
            for column in first.x as usize..last.x as usize {
                let at = vec2(column as f32 + 0.5, row as f32 + 0.5) - flat[0];
                let [u, v] = [at.perp_dot(flat[2] - flat[0]) / area, (flat[1] - flat[0]).perp_dot(at) / area];
                if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
                    layers[row * self.across + column].push(a.y + u * (b.y - a.y) + v * (c.y - a.y));
                }
            }
        }
    }

    /// Closes narrow gaps, such as between a door and the wing beside it, with the lower side of each.
    fn close(&mut self) {
        let (across, along) = (self.across, self.along());
        for (step, count, lines) in [(1, across, along), (across, along, across)] {
            for line in 0..lines {
                let first = if step == 1 { line * across } else { line };
                let mut last: Option<(usize, f32)> = None;
                for index in 0..count {
                    let height = self.heights[first + index * step];
                    if height == f32::MIN {
                        continue;
                    }
                    if let Some((from, before)) = last.replace((index, height))
                        && (1..=GAPS).contains(&(index - from - 1))
                    {
                        (from + 1..index).for_each(|it| self.heights[first + it * step] = height.min(before));
                    }
                }
            }
        }
    }

    /// Takes away what is too thin to stand on.
    fn smooth(&mut self) {
        for _ in 0..2 {
            let heights = self.heights.clone();
            let (across, along) = (self.across as i32, self.along() as i32);
            for (index, height) in self.heights.iter_mut().enumerate().filter(|it| *it.1 > f32::MIN) {
                let (column, row) = (index as i32 % across, index as i32 / across);
                let near = |(x, z): (i32, i32)| {
                    let (x, z) = (column + x, row + z);
                    if (0..across).contains(&x) && (0..along).contains(&z) { heights[(z * across + x) as usize] } else { f32::MIN }
                };
                let mut around = [(1, 0), (-1, 0), (0, 1), (0, -1)].map(near);
                around.sort_by(|a, b| b.total_cmp(a));
                // At least two neighbours have to be about as high, as they are along a rim.
                if around[1] < *height - THIN {
                    *height = if around[1] > f32::MIN { around[1] } else { around[0].min(*height) };
                }
            }
        }
    }

    /// How high it is there, a place in its own frame, if there is anything of it.
    pub fn at(&self, place: Vec2) -> Option<f32> {
        let cell = ((place - self.low) / CELL).floor();
        let inside = cell.x >= 0.0 && cell.y >= 0.0 && (cell.x as usize) < self.across && (cell.y as usize) < self.along();
        let height = if inside { self.heights[cell.y as usize * self.across + cell.x as usize] } else { f32::MIN };
        (height > f32::MIN).then_some(height)
    }

    /// The same without the steps between its cells, where they belong to one surface.
    pub fn even(&self, place: Vec2) -> Option<f32> {
        let own = self.at(place)?;
        let at = (place - self.low) / CELL - 0.5;
        let (first, share) = (at.floor(), at - at.floor());
        let near = |x: f32, z: f32| {
            let middle = self.low + (first + vec2(x, z) + 0.5) * CELL;
            self.at(middle).filter(|it| (*it - own).abs() < 0.6 * CELL + 0.05).unwrap_or(own)
        };
        let [low, high] = [0.0, 1.0].map(|z| near(0.0, z) + (near(1.0, z) - near(0.0, z)) * share.x);
        Some(low + (high - low) * share.y)
    }

    /// What holds somebody whose middle is there: the surface below it, or beside it over a small
    /// hole.
    pub fn holds(&self, place: Vec2) -> Option<f32> {
        self.even(place).or_else(|| {
            let around: Vec<f32> = ways().filter_map(|it| self.at(place + 0.12 * it)).collect();
            (2 * around.len() >= WAYS).then(|| around.into_iter().fold(f32::MAX, f32::min))
        })
    }

    /// The lowest and the highest of it within so many metres, if it is there all around: then
    /// somebody can put both feet on it.
    pub fn floor(&self, place: Vec2, reach: f32) -> Option<(f32, f32)> {
        let own = self.at(place)?;
        ways().flat_map(|it| [0.5 * reach * it, reach * it]).try_fold((own, own), |all, it| {
            let height = self.at(place + it)?;
            Some((all.0.min(height), all.1.max(height)))
        })
    }

    /// What is left of a way of somebody so wide there, whose soles are at `from`, if they get over
    /// nothing that is higher than `most` above these: along it, or nothing. Whoever `stays` does not go over
    /// its edge either, except to where `beyond` says that there is ground.
    pub fn free_way(&self, (from, wide): (Vec3, f32), way: Vec2, most: f32, stays: bool, beyond: impl Fn(Vec2) -> bool) -> Vec2 {
        let here = vec2(from.x, from.z);
        let walls = |at: Vec2| self.walls((at, wide), from.y + most, |at| stays && !beyond(at));
        let (side, hits) = walls(here + way);
        if hits == 0 {
            return way;
        }
        let side = side.normalize_or_zero();
        let along = way - side * way.dot(side).max(0.0);
        // Whoever stands too close to it already still gets away from it.
        if walls(here + along).1 > walls(here).1 { Vec2::ZERO } else { along }
    }

    /// What is around somebody so wide there that is higher than `most`, or where they would fall over
    /// the edge: the sum of the ways to it, and how many these are.
    fn walls(&self, (at, wide): (Vec2, f32), most: f32, falls: impl Fn(Vec2) -> bool) -> (Vec2, usize) {
        let stops = |far: f32, at: Vec2| self.at(at).map_or_else(|| far < 1.0 && falls(at), |high| high > most);
        let hit = ways().filter(|it| [0.5, 1.0].iter().any(|far| stops(*far, at + *far * wide * *it)));
        hit.fold((Vec2::ZERO, 0), |(side, count), it| (side + it, count + 1))
    }

    /// The way over it from one place to another for somebody who steps onto what is `most` higher:
    /// where it turns, the last of these places first and without the end. It goes around whatever stands
    /// there, and over that only if there is no other way that is not much longer.
    pub fn way(&self, from: Vec2, to: Vec2, most: f32) -> Vec<Vec2> {
        let (across, along) = (self.across as i32, self.along() as i32);
        if self.heights.is_empty() {
            return Vec::new();
        }
        let cell = |at: Vec2| {
            let it = ((at - self.low) / CELL).floor().as_ivec2();
            (it.y.clamp(0, along - 1) * across + it.x.clamp(0, across - 1)) as usize
        };
        let middle = |index: usize| self.low + (vec2((index % self.across) as f32, (index / self.across) as f32) + 0.5) * CELL;
        let costs = |index: usize| {
            let blocked = |wide: f32| self.walls((middle(index), wide), self.heights[index] + most, |_| true).1 > 0;
            if !blocked(WIDE) { 1.0 } else if !blocked(SLIM) { TIGHT } else { BLOCKED }
        };
        let costs: Vec<f32> = (0..self.heights.len()).map(costs).collect();
        // From cell to cell, those first that are the closest along the way, in tenths of a millimetre.
        let (first, last) = (cell(from), cell(to));
        let mut found = vec![(u32::MAX, first); self.heights.len()];
        found[first].0 = 0;
        let mut open = BinaryHeap::from([(Reverse(0), first)]);
        while let Some((Reverse(far), here)) = open.pop() {
            if here == last {
                break;
            }
            if far > found[here].0 {
                continue;
            }
            let (x, z) = (here as i32 % across, here as i32 / across);
            for (aside, ahead) in (-1..=1).flat_map(|it| (-1..=1).map(move |ahead| (it, ahead))) {
                if !(0..across).contains(&(x + aside)) || !(0..along).contains(&(z + ahead)) {
                    continue;
                }
                let there = ((z + ahead) * across + x + aside) as usize;
                if self.heights[there] == f32::MIN {
                    continue;
                }
                let step = CELL * vec2(aside as f32, ahead as f32).length() * costs[there];
                let rises = self.heights[there] - self.heights[here].max(-10.0) - most;
                let climbs = if rises > 0.0 { DETOUR.0 + DETOUR.1 * rises } else { 0.0 };
                let all = far + (10_000.0 * (step + climbs)) as u32;
                if all < found[there].0 {
                    found[there] = (all, here);
                    open.push((Reverse(all), there));
                }
            }
        }
        if found[last].0 == u32::MAX {
            return Vec::new();
        }
        let mut cells = vec![last];
        while cells[cells.len() - 1] != first {
            cells.push(found[cells[cells.len() - 1]].1);
        }
        // Straight on, as far as nothing is in the way.
        let clear = |from: usize, to: usize| {
            let (from_at, to_at) = (middle(from), middle(to));
            let steps = (2.0 * from_at.distance(to_at) / CELL).ceil().max(1.0) as usize;
            let mut before = self.heights[from];
            (1..=steps).all(|it| {
                let at = cell(from_at.lerp(to_at, it as f32 / steps as f32));
                let rises = std::mem::replace(&mut before, self.heights[at]);
                costs[at] == 1.0 && self.heights[at] > f32::MIN && self.heights[at] < rises + most
            })
        };
        let mut turns = Vec::new();
        let mut here = cells.len() - 1;
        while here > 0 {
            here = (0..here).find(|it| clear(cells[here], cells[*it])).unwrap_or(here - 1);
            turns.push(middle(cells[here]));
        }
        turns.pop();
        turns.reverse();
        turns
    }

    /// How far it reaches: its lowest and its highest corner, in its own frame.
    pub fn reach(&self) -> (Vec2, Vec2) {
        (self.low, self.low + vec2(self.across as f32, self.along() as f32) * CELL)
    }
}

fn ways() -> impl Iterator<Item = Vec2> {
    (0..WAYS).map(|it| Vec2::from_angle(it as f32 * std::f32::consts::TAU / WAYS as f32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::car::tests::all;
    use glam::vec3;
    use studio_assets::cars::Class;

    /// Draws them, if somebody wants to see them.
    #[test]
    fn there_is_a_deck_on_every_boat_and_a_roof_on_every_car() {
        let shows = std::env::var("RELIEF").unwrap_or_default();
        for make in all(&[Class::Car, Class::Boat]) {
            let (kind, relief) = (make.kind, &make.relief);
            let (low, high) = relief.reach();
            if !shows.is_empty() && kind.name.contains(&shows) {
                println!("{} seat {:.2} feet {:.2} fork {:.2} cabin {:.2} at {:.2} body {:.2}", kind.name, kind.seat[0], kind.seat[1], kind.fork, kind.cabin, kind.cabin_at, kind.body);
                for row in (0..relief.along()).rev() {
                    let z = low.y + (row as f32 + 0.5) * CELL;
                    let one = |column: usize| relief.at(vec2(low.x + (column as f32 + 0.5) * CELL, z)).map_or("   .".into(), |it| format!("{:4.0}", 100.0 * it));
                    println!("{z:5.2} {}", (0..relief.across).rev().map(one).collect::<String>());
                }
            }
            assert!(high.x - low.x > 1.0 && high.y - low.y > 2.0, "{}: {low} to {high}", kind.name);
            if kind.class == Class::Car {
                let roof = relief.at(vec2(kind.cabin_at.x, kind.cabin_at.z)).unwrap();
                assert!((roof - kind.cabin_at.y - kind.cabin.y).abs() < 0.25, "{}: its roof is at {roof}", kind.name);
                // Up there he goes where he likes, and nobody walks into it from the road.
                let (middle, way) = (vec3(kind.cabin_at.x, roof, kind.cabin_at.z), vec2(0.0, -0.1));
                assert!(relief.free_way((middle, WIDE), way, 0.35, false, |_| false).distance(way) < 1e-4, "{}", kind.name);
                let road = (0..8).map(|it| vec3(0.0, -kind.ride(), high.y + 0.2 - 0.1 * it as f32));
                assert!(road.into_iter().any(|it| relief.free_way((it, WIDE), way, 0.35, false, |_| false).length() < 1e-4), "{}", kind.name);
            }
        }
    }
}
