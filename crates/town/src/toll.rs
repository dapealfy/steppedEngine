//! The barriers of a toll gate, one over each of its lanes. They open and shut and can break off, so they are no
//! part of the building: whoever draws them says how far each of them is open.

use glam::{Vec3, vec2, vec3};

use crate::layout::Lot;
use crate::mesh::{Detail, Kit, Mesh, Paint, look};

/// From the middle of one lane to that of the next one, in metres. An island lies between the two.
pub const APART: f32 = 4.9;
/// The middle of each lane, in metres to the right of the middle of the road, which leads into the lot. Everybody
/// keeps to the left.
pub const LANES: [f32; 4] = [-1.5 * APART, -0.5 * APART, 0.5 * APART, 1.5 * APART];
/// A barrier is so far behind the middle of the gate for whoever drives there, and so high above the road.
const BEHIND: f32 = 2.2;
const HIGH: f32 = 1.05;
/// It turns so close to the middle of an island, on the side of the driver.
const PIVOT: f32 = 0.5;
/// How many parts it has, which are red and white in turns, and how long each of them is, in metres.
pub const PARTS: usize = 7;
pub const PART: f32 = 0.5;
/// How far it turns until it is open, in radians.
const OPENS: f32 = 1.4;

const RED: Paint = Paint::new(look::PAINT, [200, 36, 32]).with([90, 0, 0]);
const WHITE: Paint = Paint::new(look::PAINT, [226, 222, 212]).with([90, 0, 0]);
const YELLOW: Paint = Paint::new(look::PAINT, [222, 178, 40]).with([80, 0, 0]);

/// Which way one drives in a lane: 1 into the lot and -1 out of it.
fn toward(lane: usize) -> f32 {
    -LANES[lane].signum()
}

/// How far into the lot the barrier of a lane is.
pub fn inward(lot: &Lot, lane: usize) -> f32 {
    0.5 * lot.depth + BEHIND * toward(lane)
}

/// How high the road is so far into the lot, above its middle. It may rise or fall a little on the way through.
pub fn rise(lot: &Lot, inward: f32) -> f32 {
    let middle = 0.5 * lot.depth;
    (inward - middle) * ((lot.level - lot.street) / middle).clamp(-0.1, 0.1)
}

/// Where the barrier of a lane turns, on the lot.
fn pivot(lot: &Lot, lane: usize) -> Vec3 {
    let inward = inward(lot, lane);
    vec3(LANES[lane] + (0.5 * APART - PIVOT) * toward(lane), rise(lot, inward) + HIGH, inward)
}

/// Where the barrier of a lane turns in the world, and where its tip is: `open` goes from 0 for shut to 1.
pub fn barrier(lot: &Lot, lane: usize, open: f32) -> [Vec3; 2] {
    let (sin, cos) = (OPENS * open.clamp(0.0, 1.0)).sin_cos();
    let from = pivot(lot, lane);
    let to = from + vec3(-toward(lane) * cos, sin, 0.0) * (PART * PARTS as f32);
    [from, to].map(|it| {
        let plan = lot.at(it.x, it.z);
        vec3(plan.x, lot.level + it.y, plan.y)
    })
}

/// Draws so many parts of a barrier between two places in the world. Those with an even number are red, and `first`
/// is the number of the first one.
pub fn stripes(mesh: &mut Mesh, [from, to]: [Vec3; 2], first: usize, count: usize) {
    // Seen like this everything is where it is in the world, but for east, which is on the left.
    let mut kit = Kit::new(mesh, Detail::Near, Vec3::ZERO, vec2(0.0, 1.0));
    let place = |part: usize| {
        let at = from.lerp(to, part as f32 / count as f32);
        vec3(-at.x, at.y, at.z)
    };
    for part in 0..count {
        let paint = if (first + part).is_multiple_of(2) { RED } else { WHITE };
        kit.beam(place(part), place(part + 1), 0.05, 0.1, paint);
    }
}

/// The boxes on the islands in which the barriers turn. They are a part of the building.
pub(crate) fn boxes(kit: &mut Kit<'_>, lot: &Lot) {
    for lane in 0..LANES.len() {
        let at = pivot(lot, lane);
        let foot = vec3(at.x + 0.05 * toward(lane), at.y - HIGH + 0.1, at.z);
        kit.firm_post(foot, [0.3, 1.1]);
        if kit.near() {
            kit.little().post(foot, vec3(0.3, 1.1, 0.3), YELLOW);
        }
    }
}
