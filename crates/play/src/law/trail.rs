//! The way on foot around walls, through gates and up stairs to somewhere close by. As long as the straight
//! way there is free nobody needs one. It is looked for from cell to cell of a grid, with only a few of them
//! in every step of the physics, so that nobody feels that in the pictures a second.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use glam::{Vec2, Vec3, Vec3Swizzles, vec2};
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::prelude::{Ball, Pose, QueryFilter, Ray, Vector};

use crate::crowd::is_deep;
use crate::land::{Surroundings, no_door};
use crate::math::to_physics;

/// The side of a cell, in metres. So many of them all officers together try in one step, and one of them for
/// one way: each takes about 6 microseconds.
const CELL: f32 = 0.6;
pub(super) const AT_ONCE: usize = 60;
const MOST: usize = 9000;
/// How much sooner it tries what is closer to the end than what is closer to the beginning.
const GREEDY: f32 = 1.4;
/// Somebody is so wide to each side, at the height of their hips, and gets up and down so much from one cell to
/// the next one.
const WIDE: f32 = 0.26;
const HIPS: f32 = 0.8;
const STEPS: f32 = 0.65;
/// Seconds between two looks whether the straight way is free, and until another way is looked for after one has
/// been found, or has not.
const LOOKS: f32 = 0.15;
/// How many places on the way they look ahead.
const SKIPS: usize = 12;
const RESTS: [f32; 2] = [0.8, 4.0];
/// So close to a place on the way they go on to the next one, and from further away as soon as nothing stands
/// between them and that one.
const THERE: f32 = 0.15;

type Cell = (i32, i32);

#[derive(Default)]
pub(super) struct Trail {
    search: Option<Search>,
    /// Where it leads to, and the places on it that are still ahead, the next one last.
    to: Vec2,
    line: Vec<Vec3>,
    /// Seconds until it looks whether the straight way is free, whether it was, and until it may look for
    /// another one.
    looks: f32,
    open: bool,
    rests: f32,
}

impl Trail {
    /// Where somebody has to go first who stands there and wants to go to `to`, if something stands between.
    /// All of them together may still try so many cells in this step.
    pub fn next(&mut self, around: &Surroundings, feet: Vec3, to: Vec3, budget: &mut usize, seconds: f32) -> Option<Vec2> {
        self.looks -= seconds;
        self.rests -= seconds;
        if self.looks <= 0.0 {
            self.looks = LOOKS;
            self.open = fits(around, feet, to);
            self.skips(around, feet);
        }
        if self.open {
            (self.search, self.rests) = (None, 0.0);
            self.line.clear();
            return None;
        }
        let (here, goal) = (feet.xz(), to.xz());
        let moved = |from: Vec2| from.distance(goal) > 2.0 + 0.2 * here.distance(goal);
        if self.search.as_ref().is_none_or(|it| moved(it.to)) && (self.line.is_empty() || moved(self.to)) && self.rests <= 0.0 {
            self.search = Some(Search::new(feet, goal));
        }
        if let Some(search) = &mut self.search
            && let Some((line, all)) = search.go_on(around, budget)
        {
            (self.to, self.line, self.rests) = (search.to, line, RESTS[usize::from(!all)]);
            self.search = None;
            // They have gone on meanwhile.
            self.skips(around, feet);
        }
        while self.line.last().is_some_and(|it| it.xz().distance(here) < THERE) {
            self.line.pop();
        }
        self.line.last().map(|it| it.xz())
    }

    /// Straight on to what comes later on the way, as far as nothing stands between.
    fn skips(&mut self, around: &Surroundings, feet: Vec3) {
        let left = self.line.len();
        if let Some(skips) = (1..left.min(SKIPS)).rev().find(|it| fits(around, feet, self.line[left - 1 - it])) {
            self.line.truncate(left - skips);
        }
    }

    /// Whether they are on a way around something.
    pub fn leads(&self) -> bool {
        !self.line.is_empty()
    }

    /// For finding faults.
    pub fn tell(&self) -> String {
        let tried = self.search.as_ref().map(|it| (it.tried, it.closest.1));
        format!("open {}, {} places to {:.0}, next {:.1?}, searches {tried:.1?}", self.open, self.line.len(), self.to, self.line.last())
    }
}

/// While a way is looked for.
struct Search {
    from: Vec3,
    to: Vec2,
    /// What is tried next: how long the whole way would be over there, and as far as there, in hundredths of
    /// a cell, that cell, and the one before it.
    tries: BinaryHeap<Reverse<(u32, u32, Cell, Cell)>>,
    /// The cells that somebody gets to: the one before each of them, and how high they stand there.
    reached: HashMap<Cell, (Cell, f32)>,
    /// The one of them that is closest to the end, and how far that still is.
    closest: (Cell, f32),
    tried: usize,
}

impl Search {
    fn new(from: Vec3, to: Vec2) -> Self {
        let start = (0, 0);
        let tries = BinaryHeap::from([Reverse((0, 0, start, start))]);
        Self { from, to, tries, reached: HashMap::new(), closest: (start, f32::MAX), tried: 0 }
    }

    fn at(&self, cell: Cell) -> Vec2 {
        self.from.xz() + vec2(cell.0 as f32, cell.1 as f32) * CELL
    }

    /// Tries some more cells. Once it is over it returns the way, whose beginning comes last, and whether it leads
    /// all the way there, or only as close as one gets.
    fn go_on(&mut self, around: &Surroundings, budget: &mut usize) -> Option<(Vec<Vec3>, bool)> {
        while *budget > 0 && self.closest.1 > CELL && self.tried < MOST {
            let Some(Reverse((_, long, cell, before))) = self.tries.pop() else { return Some((self.way(), false)) };
            if self.reached.contains_key(&cell) {
                continue;
            }
            *budget -= 1;
            self.tried += 1;
            let level = match self.reached.get(&before) {
                None => self.from.y,
                Some(&(_, level)) => match climbs(around, self.at(before).extend(level).xzy(), self.at(cell)) {
                    Some(level) => level,
                    None => continue,
                },
            };
            self.reached.insert(cell, (before, level));
            let left = self.at(cell).distance(self.to);
            if left < self.closest.1 {
                self.closest = (cell, left);
            }
            for (x, z) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
                let next = (cell.0 + x, cell.1 + z);
                if !self.reached.contains_key(&next) {
                    let long = long + if x != 0 && z != 0 { 141 } else { 100 };
                    let left = GREEDY * 100.0 * self.at(next).distance(self.to) / CELL;
                    self.tries.push(Reverse((long + left as u32, long, next, cell)));
                }
            }
        }
        let all = self.closest.1 <= CELL;
        (all || self.tried >= MOST).then(|| (self.way(), all))
    }

    fn way(&self) -> Vec<Vec3> {
        let mut way = Vec::new();
        let mut cell = self.closest.0;
        while let Some(&(before, level)) = self.reached.get(&cell).filter(|_| cell != (0, 0)) {
            way.push(self.at(cell).extend(level).xzy());
            cell = before;
        }
        way
    }
}

/// Whether somebody fits through between two places, whose ground is as high as they say.
fn fits(around: &Surroundings, from: Vec3, to: Vec3) -> bool {
    let way = to - from;
    let far = way.length() - WIDE;
    if far <= 0.0 {
        return true;
    }
    let queries = around.world.query_pipeline_with_filter(QueryFilter::only_fixed().exclude_sensors().predicate(&no_door));
    let options = ShapeCastOptions { max_time_of_impact: far, stop_at_penetration: false, ..ShapeCastOptions::default() };
    let start = Pose::from_translation(to_physics(from + Vec3::Y * HIPS));
    queries.cast_shape(&start, to_physics(way.normalize()), &Ball::new(WIDE), options).is_none()
}

/// How high the ground is at a place right beside another one, if somebody gets there.
fn climbs(around: &Surroundings, from: Vec3, to: Vec2) -> Option<f32> {
    let above = Vec3::new(to.x, from.y + HIPS + WIDE, to.y);
    let ray = Ray::new(to_physics(above), Vector::new(0.0, -1.0, 0.0));
    let (_, below) = around.world.cast_ray(&ray, HIPS + WIDE + STEPS, true, QueryFilter::only_fixed().exclude_sensors().predicate(&no_door))?;
    let level = above.y - below;
    (level - from.y < STEPS && fits(around, from, Vec3::new(to.x, level, to.y)) && !is_deep(around, to, level)).then_some(level)
}

#[cfg(test)]
mod tests {
    use glam::vec3;
    use rapier3d::prelude::ColliderBuilder;

    use super::*;
    use crate::land::firm;
    use crate::ride::tests::block;
    use crate::{Play, STEP};

    /// Walls there: the middle of each, and half of how long and how wide it is.
    fn build(play: &mut Play, walls: &[(Vec2, Vec2)]) {
        for (middle, half) in walls {
            let wall = ColliderBuilder::cuboid(half.x, 2.0, half.y).translation(Vector::new(middle.x, 2.0, middle.y));
            play.around.world.insert_collider(wall.collision_groups(firm()), None);
        }
        // Only then a ray hits them.
        (0..3).for_each(|_| play.update(STEP, &crate::Controls::default()));
    }

    /// Walks from one place to the other one for so many seconds at most, and tells how far away it ends.
    fn walks(play: &Play, from: Vec3, to: Vec3, seconds: f32) -> f32 {
        let (mut trail, mut feet) = (Trail::default(), from);
        for _ in 0..(seconds / STEP) as usize {
            let at = trail.next(&play.around, feet, to, &mut AT_ONCE.clone(), STEP).unwrap_or(to.xz());
            let next = feet + (at - feet.xz()).clamp_length_max(3.0 * STEP).extend(0.0).xzy();
            // Nobody goes through a wall.
            if fits(&play.around, feet, next + (next - feet).normalize_or_zero() * WIDE) {
                feet = next;
            }
        }
        feet.distance(to)
    }

    #[test]
    fn it_leads_around_a_wall_and_through_a_gate() {
        let Some(mut play) = block() else { return };
        // A yard of 16 by 12 m close to him, whose gate is 1.1 m wide and on the far side.
        let middle = play.player().feet.xz() + vec2(0.0, 24.0);
        let (half, gate) = (vec2(8.0, 6.0), 0.55);
        let side = 0.5 * (half.x - gate);
        build(&mut play, &[
            (middle - vec2(0.0, half.y), vec2(half.x, 0.15)),
            (middle - vec2(half.x, 0.0), vec2(0.15, half.y)),
            (middle + vec2(half.x, 0.0), vec2(0.15, half.y)),
            (middle + vec2(-gate - side, half.y), vec2(side, 0.15)),
            (middle + vec2(gate + side, half.y), vec2(side, 0.15)),
        ]);
        let at = |x: f32, z: f32| vec3(middle.x + x, 0.0, middle.y + z);
        let (before, inside) = (at(2.0, -9.0), at(1.0, -3.0));
        assert!(walks(&play, before, inside, 25.0) < 0.6, "no way in");
        assert!(walks(&play, inside, before, 25.0) < 0.6, "no way out");
        // Once it is shut they get as close as they can, and that is not close.
        build(&mut play, &[(middle + vec2(0.0, half.y), vec2(gate, 0.15))]);
        assert!(walks(&play, before, inside, 20.0) > 3.0);
    }
}
