//! Where the bikes race. Each course is a ring of roads, known by the crossings at which one road leads into the
//! next one. The line that everybody follows runs along the left lane, rounded off where it turns.

use std::f32::consts::PI;

use glam::{Vec2, Vec3, Vec3Swizzles, vec2};
use rapier3d::prelude::{ColliderBuilder, Group, InteractionGroups, InteractionTestMode};
use studio_core::{Network, right_of};
use studio_town::Mesh;
use studio_town::mesh::{Kit, Paint, look};

use crate::autopilot::{Leg, Route};
use crate::land::{FURNITURE, Surroundings, kind};
use crate::math::{heading_of, pose, way_of};

/// How far apart the places of a line are, in metres, before its bends are rounded off.
const EVERY: f32 = 4.0;
/// So many of them lie before the start, where everybody lines up, and past the finish, where they roll out.
const BEFORE: usize = 9;
const AFTER: usize = 55;
/// How often the bends are rounded off.
const ROUNDS: usize = 3;
/// A road is the right one if it passes both of its crossings within so many metres, taken together.
const OFF: f32 = 24.0;
/// Whoever is looked for is no further along than so many places, in either direction, and so close to the line, in
/// metres. So nobody gains anything by going straight across a block.
const AHEAD: usize = 24;
const BEHIND: usize = 5;
const WIDE: f32 = 34.0;
/// The poles of the banner stand so far outside of the road, in metres, and so high they are. It hangs so high over the
/// road, from its lower edge to its upper one.
const OUTSIDE: f32 = 0.55;
const TALL: f32 = 6.6;
const HANGS: [f32; 2] = [5.35, 6.45];
const THICK: f32 = 0.055;
/// How large the squares of its cloth are at most, in metres. Those that cloth here is woven with are far too small.
const SQUARE: f32 = 0.37;

const BLACK: Paint = Paint::new(look::CLOTH, [18, 18, 20]).aged(0.15);
const WHITE: Paint = Paint::new(look::CLOTH, [236, 234, 228]).aged(0.15);
const STEEL: Paint = Paint::new(look::IRON, [92, 95, 99]).aged(0.3);
const FOOT: Paint = Paint::new(look::PARAS, [128, 126, 120]).aged(0.4);

/// How a course is written down.
#[derive(Debug)]
pub struct Plan {
    pub name: &'static str,
    /// What one rides there, as it says at the banner.
    pub about: &'static str,
    /// Where it starts, somewhere on the road from the last crossing to the first one.
    start: Vec2,
    /// The crossings, in the order in which one gets there.
    corners: &'static [Vec2],
    pub laps: usize,
    /// How fast the others go where the road is straight, in metres a second.
    pub pace: f32,
}

/// How many races there are.
pub const COUNT: usize = 3;

pub static PLANS: [Plan; COUNT] = [
    // Once around the middle of the capital, on its widest streets: down along the park, and always to the right.
    Plan {
        name: "Denpura",
        about: "one lap around the centre",
        start: vec2(400.0, 930.0),
        corners: &[vec2(415.0, 1345.0), vec2(-316.0, 1302.0), vec2(-283.0, 772.0), vec2(401.0, 771.0)],
        laps: 1,
        pace: 26.0,
    },
    // Past the club and up to the hills, back along the beach road, and through the rice on the winding shortcut.
    Plan {
        name: "Canggala",
        about: "one lap through the rice fields",
        start: vec2(-1366.0, 935.0),
        corners: &[vec2(-1475.0, 803.0), vec2(-1805.0, 563.0), vec2(-1850.0, 468.0), vec2(-1427.0, 732.0), vec2(-1264.0, 1101.0)],
        laps: 1,
        pace: 23.5,
    },
    // Twice through a figure of eight: right through the wide lanes, across the start, and left through the narrow ones.
    Plan {
        name: "Nusa Tiga",
        about: "two laps through the lanes",
        start: vec2(350.0, 2656.0),
        corners: &[vec2(325.0, 2503.0), vec2(502.0, 2571.0), vec2(253.0, 2600.0), vec2(301.0, 2790.0), vec2(373.0, 2765.0)],
        laps: 2,
        pace: 21.0,
    },
];

/// The road below the banner: its middle there, which way the race goes, and half of its width.
#[derive(Clone, Copy, Debug)]
pub struct Gate {
    pub place: Vec3,
    pub heading: f32,
    pub half: f32,
}

/// A course as it runs through the streets.
pub struct Course {
    /// Its place among the plans.
    pub number: usize,
    pub plan: &'static Plan,
    pub gate: Gate,
    /// From behind the start to somewhere past the finish, and how far each place is from the first one, in metres.
    line: Vec<Vec3>,
    metres: Vec<f32>,
    start: usize,
    finish: usize,
}

/// The road that passes two crossings, from the first of them to the second.
fn between(roads: &Network, from: Vec2, to: Vec2) -> Option<Leg> {
    let open = roads.ways.iter().enumerate().filter(|(_, it)| !it.river && !it.path);
    let legs = open.filter_map(|(way, it)| {
        let ((from, off), (to, out)) = (it.course.nearest(from)?, it.course.nearest(to)?);
        Some((off.abs() + out.abs(), Leg { way, from, to }))
    });
    legs.min_by(|a, b| a.0.total_cmp(&b.0)).filter(|it| it.0 < OFF).map(|it| it.1)
}

/// The same ring without the edges that it has where one lane ends and the next one begins.
fn rounded(ring: &[Vec3]) -> Vec<Vec3> {
    let count = ring.len();
    (0..count).map(|it| 0.25 * ring[(it + count - 1) % count] + 0.5 * ring[it] + 0.25 * ring[(it + 1) % count]).collect()
}

impl Course {
    /// All that there are roads for on this island.
    pub fn all(roads: &Network) -> Vec<Self> {
        PLANS.iter().enumerate().filter_map(|(number, plan)| Self::of(roads, number, plan)).collect()
    }

    fn of(roads: &Network, number: usize, plan: &'static Plan) -> Option<Self> {
        let corners = plan.corners;
        let home = between(roads, *corners.last()?, *corners.first()?)?;
        let own = &roads.ways[home.way];
        let begins = own.course.nearest(plan.start)?.0;
        // Out of the straight on which it starts, around, and back onto it.
        let mut legs = vec![Leg { from: begins, ..home }];
        for pair in corners.windows(2) {
            legs.push(between(roads, pair[0], pair[1])?);
        }
        legs.push(Leg { to: begins, ..home });
        let mut ring = Route { legs }.lanes(roads, EVERY);
        // Its last place is its first one.
        ring.pop();
        if ring.len() < 2 * BEFORE.max(AFTER) {
            return None;
        }
        for _ in 0..ROUNDS {
            ring = rounded(&ring);
        }
        let count = ring.len();
        let (start, finish) = (BEFORE, BEFORE + plan.laps * count);
        let line: Vec<Vec3> = (0..=finish + AFTER).map(|it| ring[(it + count - BEFORE % count) % count]).collect();
        let mut metres = Vec::with_capacity(line.len());
        let mut far = 0.0;
        for (index, it) in line.iter().enumerate() {
            far += it.distance(line[index.saturating_sub(1)]);
            metres.push(far);
        }
        let at = own.course.at(begins);
        let ahead = if home.to >= home.from { at.ahead } else { -at.ahead };
        let gate = Gate { place: Vec3::new(at.place.x, at.height, at.place.y), heading: heading_of(Vec3::new(ahead.x, 0.0, ahead.y)), half: own.half };
        Some(Self { number, plan, gate, line, metres, start, finish })
    }

    /// Where the race begins and where it ends, in metres along the line.
    pub fn start(&self) -> f32 {
        self.metres[self.start]
    }

    pub fn finish(&self) -> f32 {
        self.metres[self.finish]
    }

    /// Which lap somebody is in who is so far, from 1 on.
    pub fn lap(&self, along: f32) -> usize {
        let share = (along - self.start()) / (self.finish() - self.start()).max(1.0);
        ((share * self.plan.laps as f32).floor().max(0.0) as usize + 1).min(self.plan.laps)
    }

    /// The last place of the line before somewhere along it.
    fn index(&self, along: f32) -> usize {
        self.metres.partition_point(|it| *it <= along).saturating_sub(1).min(self.line.len() - 2)
    }

    /// Somewhere along the line: where that is, and which way it leads there.
    pub fn at(&self, along: f32) -> (Vec3, f32) {
        let index = self.index(along);
        let (from, to) = (self.line[index], self.line[index + 1]);
        let share = ((along - self.metres[index]) / from.distance(to).max(0.01)).clamp(0.0, 1.0);
        (from.lerp(to, share), heading_of((to - from).with_y(0.0).normalize_or(Vec3::NEG_Z)))
    }

    /// How far along somebody is who stands there and was so far along before, in metres. Nothing if they are nowhere
    /// near the part of the line that comes next.
    pub fn follow(&self, along: f32, place: Vec2) -> Option<f32> {
        let from = self.index(along);
        let last = (from + AHEAD).min(self.line.len() - 2);
        let parts = (from.saturating_sub(BEHIND)..=last).map(|it| {
            let (low, high) = (self.line[it].xz(), self.line[it + 1].xz());
            let way = high - low;
            let share = ((place - low).dot(way) / way.length_squared().max(0.01)).clamp(0.0, 1.0);
            (self.metres[it] + share * (self.metres[it + 1] - self.metres[it]), place.distance(low.lerp(high, share)))
        });
        parts.min_by(|a, b| a.1.total_cmp(&b.1)).filter(|it| it.1 < WIDE).map(|it| it.0)
    }

    /// The line from somewhere on to its end, so many metres further to the right.
    pub fn lane(&self, along: f32, right: f32) -> Vec<Vec2> {
        (self.index(along)..self.line.len()).map(|it| {
            let (before, after) = (self.line[it.saturating_sub(1)].xz(), self.line[(it + 1).min(self.line.len() - 1)].xz());
            self.line[it].xz() + right_of((after - before).normalize_or(Vec2::Y)) * right
        }).collect()
    }

    /// What is left of the course for somebody who is so far along, for the map.
    pub fn rest(&self, along: f32) -> Vec<Vec2> {
        let from = self.index(along) + 1;
        let places = self.line.get(from..=self.finish).unwrap_or_default();
        let last = places.last().map(|it| it.xz());
        std::iter::once(self.at(along).0.xz()).chain(places.iter().step_by(2).map(|it| it.xz())).chain(last).collect()
    }

    /// The places in which everybody lines up, the first one right behind the banner: two and two, with the one on the
    /// right half a length further back.
    pub fn grid(&self, number: usize) -> (Vec3, f32) {
        let (place, heading) = self.at(self.start() - 3.4 - 2.3 * number as f32);
        let right = if number.is_multiple_of(2) { -0.95 } else { 0.95 };
        (place + way_of(heading + 0.5 * PI) * right, heading)
    }

    /// Somewhere at the left side of the road, so many metres behind the banner and so many outside of its edge, and
    /// which way the race goes there.
    pub fn verge(&self, back: f32, outside: f32) -> (Vec3, f32) {
        let gate = &self.gate;
        (gate.place - way_of(gate.heading) * back - way_of(gate.heading + 0.5 * PI) * (gate.half + outside), gate.heading)
    }
}

impl Gate {
    /// The feet of its two poles.
    fn feet(&self) -> [Vec3; 2] {
        let right = way_of(self.heading + 0.5 * PI);
        [-1.0, 1.0].map(|side| self.place + right * side * (self.half + OUTSIDE))
    }

    /// Nobody goes through its poles.
    pub fn stands(&self, around: &mut Surroundings) {
        for foot in self.feet() {
            let pole = ColliderBuilder::cylinder(0.5 * TALL, 0.09)
                .position(pose(foot + Vec3::Y * 0.5 * TALL, glam::Quat::IDENTITY))
                .user_data(kind::POST)
                .collision_groups(InteractionGroups::new(FURNITURE, Group::ALL, InteractionTestMode::And));
            around.world.insert_collider(pole, None);
        }
    }

    /// A black and white banner over the road, between two poles with heavy feet. It hangs a little deeper in its
    /// middle, and the wind moves its lower edge.
    pub fn show(&self, mesh: &mut Mesh, time: f32) {
        let feet = self.feet();
        let (ahead, right) = (way_of(self.heading), way_of(self.heading + 0.5 * PI));
        let kit = &mut Kit::in_the_world(mesh);
        for foot in feet {
            kit.tube(&[foot - Vec3::Y * 0.3, foot + Vec3::Y * 0.22], &[0.30, 0.26], 12, FOOT);
            kit.tube(&[foot, foot + Vec3::Y * TALL], &[THICK], 10, STEEL);
            kit.tube(&[foot + Vec3::Y * TALL, foot + Vec3::Y * (TALL + 0.06)], &[1.4 * THICK, 0.2 * THICK], 10, STEEL);
        }
        let wide = feet[0].distance(feet[1]) - 2.4 * THICK;
        let columns = (wide / SQUARE).ceil().max(2.0) as usize;
        let rows = ((HANGS[1] - HANGS[0]) / SQUARE).round().max(2.0) as usize;
        let middle = 0.5 * (feet[0] + feet[1]);
        let at = |column: usize, row: usize| {
            let (over, down) = (column as f32 / columns as f32, 1.0 - row as f32 / rows as f32);
            let sags = 0.16 * (PI * over).sin();
            let sways = down * down * (0.05 * (1.3 * time + 5.0 * over).sin() + 0.03 * (2.9 * time + 11.0 * over).sin()) * (PI * over).sin().max(0.15);
            middle + right * (over - 0.5) * wide + Vec3::Y * (HANGS[1] - down * (HANGS[1] - HANGS[0]) - sags) + ahead * sways
        };
        // The ropes on which it hangs, above and below.
        for row in [rows, 0] {
            let mut rope = vec![feet[0] + Vec3::Y * (at(0, row).y - middle.y + 0.04)];
            rope.extend((0..=columns).step_by(3).map(|it| at(it, row)));
            rope.push(feet[1] + Vec3::Y * (at(columns, row).y - middle.y + 0.04));
            kit.tube(&rope, &[0.009], 5, STEEL);
        }
        for column in 0..columns {
            for row in 0..rows {
                let paint = if (column + row).is_multiple_of(2) { BLACK } else { WHITE };
                let corners = [at(column, row), at(column + 1, row), at(column + 1, row + 1), at(column, row + 1)];
                kit.face(corners, -ahead, 0.9, paint);
            }
        }
    }
}
