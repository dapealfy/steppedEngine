//! The plan of the old boat ramp below Jalan Raya Timur. The ground that is heaped up for it
//! (`Scene::settle_slipway`) and what lies on it (slipway.rs of studio-town) both follow from
//! here. Its own metres are counted from the middle of its front beside the road: x to the
//! right as seen from there, z towards the sea, and heights from the sea.

use glam::{Vec2, vec2};

/// Where the middle of its front lies in the world, and the compass bearing that this faces:
/// inland, over the road.
pub const FRONT: Vec2 = vec2(2236.03, -1779.52);
pub const FACING: f32 = 252.15;
/// How wide and deep its land is, with the sea that it reaches into.
pub const SIZE: Vec2 = vec2(14.0, 46.0);

/// The lay-by beside the road, and how steep it goes down behind that.
pub const TOP: f32 = 8.62;
const STEEP: f32 = 0.26;
/// It begins to go down here and gets steeper as far as there, or low cars would scrape.
const BEND: [f32; 2] = [3.6, 9.2];
/// Half as wide as the ramp is.
pub const HALF: f32 = 2.6;
/// The sea has broken it off here.
pub const END: f32 = 43.6;

/// How high it is above the sea, so many metres behind its front.
pub fn height(z: f32) -> f32 {
    let [from, to] = BEND;
    let bent = (z - from).clamp(0.0, to - from);
    TOP - STEEP * (0.5 * bent * bent / (to - from) + (z - to).max(0.0))
}

/// Where it reaches the water.
pub fn shore() -> f32 {
    (height(BEND[1]) / STEEP) + BEND[1]
}

/// The ground that belongs below a place on the plan: how high it lies, and how far that counts
/// there against the ground of the island, from 0 to 1.
pub fn ground(at: Vec2) -> (f32, f32) {
    // It stays out of sight below the concrete.
    const BELOW: f32 = 0.12;
    let mix = |low: f32, high: f32, from: f32, to: f32| low + (high - low) * ((at.y - from) / (to - from)).clamp(0.0, 1.0);
    // The lay-by is wider than the ramp, and the higher that lies above the shore the more earth is beside it.
    let half = mix(0.5 * SIZE.x, HALF + 1.2, 2.0, 7.0);
    let beside = (at.x.abs() - half).max(0.0) / mix(3.0, 8.5, 4.0, 18.0);
    let beyond = (0.4 - at.y).max(0.0) / 1.8 + (at.y - END + 1.0).max(0.0) / 9.0;
    let share = (1.0 - vec2(beside, beyond).length()).clamp(0.0, 1.0);
    (height(at.y) - BELOW, share * share * (3.0 - 2.0 * share))
}

/// About how high the heaped up earth lies there, above the sea, for what stands on it.
pub fn beside(at: Vec2) -> f32 {
    /// The bottom without it, every 4 m along the ramp from 8 m on.
    const BED: [f32; 11] = [4.7, 1.6, -0.1, -1.3, -2.3, -3.4, -3.5, -4.1, -5.0, -5.7, -6.6];
    let step = ((at.y - 8.0) / 4.0).clamp(0.0, BED.len() as f32 - 1.001);
    let (from, to) = (BED[step as usize], BED[step as usize + 1]);
    let bed = from + (to - from) * step.fract();
    let (high, share) = ground(at);
    bed + (high - bed) * share
}

fn into() -> Vec2 {
    let (sin, cos) = FACING.to_radians().sin_cos();
    vec2(-sin, cos)
}

/// Where a place on the plan lies in the world.
pub fn world(at: Vec2) -> Vec2 {
    let into = into();
    FRONT + vec2(-into.y, into.x) * at.x + into * at.y
}

/// And the other way round.
pub fn plan(world: Vec2) -> Vec2 {
    let (into, from) = (into(), world - FRONT);
    vec2(from.dot(vec2(-into.y, into.x)), from.dot(into))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cars_get_down_without_a_jolt_and_reach_the_sea() {
        let slopes: Vec<f32> = (0..200).map(|it| (height(0.2 * it as f32) - height(0.2 * it as f32 + 0.2)) / 0.2).collect();
        assert!(slopes.windows(2).all(|it| it[1] >= it[0] - 1e-3 && it[1] - it[0] < 0.012));
        assert!(height(0.0) == TOP && height(shore()).abs() < 1e-3 && height(END) < -0.8);
    }

    #[test]
    fn its_ground_stays_below_the_concrete_and_leaves_the_road_alone() {
        for z in 0..90 {
            let at = vec2(0.0, 0.5 * z as f32);
            let (low, share) = ground(at);
            assert!(low < height(at.y) && (share == 1.0 || at.y < 0.4 || at.y > END - 1.0), "{at}");
        }
        assert!([0.0, 3.0, 9.0].into_iter().all(|x| ground(vec2(x, -1.6)).1 == 0.0));
    }

    #[test]
    fn the_plan_and_the_world_belong_together() {
        let at = vec2(3.0, 17.0);
        assert!(plan(world(at)).distance(at) < 0.01);
        // The sea is in the east.
        assert!(world(vec2(0.0, 40.0)).x > FRONT.x + 30.0);
    }
}
