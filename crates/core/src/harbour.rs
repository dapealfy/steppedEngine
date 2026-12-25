//! The plan of the old harbour of Macanraja. The ground that is dug for it (`Scene::dig_harbour`)
//! and what stands on it (harbour.rs of studio-town) both follow from here. Its own metres are
//! counted from the middle of its front at the road: x to the east, z to the north, and y above
//! the sea.

use glam::{Vec2, vec2};

/// A rectangle on the plan: `[x0, z0, x1, z1]`.
pub type Area = [f32; 4];

/// Where the middle of its front lies in the world, on the northern side of Jalan Panglima Surya.
pub const FRONT: Vec2 = vec2(1103.0, -2252.7);
/// How wide and deep its land is, with the sea that its pier crosses.
pub const SIZE: Vec2 = vec2(78.0, 210.0);

/// How high the street and the forecourt lie, the two terraces below them, and the quay.
pub const TOP: f32 = 9.55;
pub const UPPER: f32 = 6.3;
pub const LOWER: f32 = 4.0;
pub const QUAY: f32 = 1.8;

/// The drive down from the gate to the quay.
pub const RAMP: Area = [-2.4, 8.0, 6.4, 74.0];
/// How thick the walls along it are.
pub const KERB: f32 = 0.35;

/// The walls that hold the hill in the west and in the east, and how deep the beds of earth on top
/// of them are, behind which the natural slope begins.
pub const WEST: f32 = -33.0;
pub const EAST: f32 = 31.0;
pub const BED: f32 = 2.8;

/// Where the forecourt ends in the west and in the east, and the terraces.
pub const FORECOURT: [f32; 2] = [22.0, 17.0];
pub const TERRACES: [f32; 2] = [43.0, 64.0];
/// Where the green slope east of the ramp ends, and the yard begins.
pub const SLOPE: f32 = 38.0;
/// The quay faces the sea here, as far as its corner in the east. East of that lies the beach,
/// which begins at the edge of the yard.
pub const EDGE: f32 = 118.0;
pub const CORNER: f32 = 16.0;
pub const BEACH: f32 = 98.0;

/// The pier: the middle of its deck, half its width, and where its wider head begins and ends.
pub const PIER: f32 = -7.0;
pub const PIER_HALF: f32 = 2.5;
pub const HEAD: [f32; 2] = [189.0, 203.0];
pub const HEAD_HALF: f32 = 4.6;
/// The deck of the head lies lower than the quay.
pub const DECK: f32 = 1.2;
/// How high the bed of the sea lies where the ferry lands.
const DEPTH: f32 = -2.8;

/// Everything that is paved, for the map and for the plants that keep away from it.
pub const FLOORS: [Area; 6] = [
    [WEST, 0.0, EAST, FORECOURT[1]],
    [WEST, 0.0, RAMP[0], TERRACES[1]],
    [RAMP[0], 0.0, RAMP[2], RAMP[3]],
    [WEST, TERRACES[1], CORNER, EDGE],
    [CORNER - 10.0, SLOPE, EAST, BEACH],
    [PIER - PIER_HALF, EDGE, PIER + PIER_HALF, HEAD[1]],
];

/// How high the drive lies so many metres behind the front: level at both ends, as steep as a
/// loaded truck can still climb between them.
pub fn descent(z: f32) -> f32 {
    const EASED: f32 = 10.0;
    let [_, from, _, to] = RAMP;
    let grade = (TOP - QUAY) / (to - from - EASED);
    if z <= from {
        TOP
    } else if z < from + EASED {
        TOP - grade * (z - from).powi(2) / (2.0 * EASED)
    } else if z < to - EASED {
        TOP - grade * (z - from - 0.5 * EASED)
    } else if z < to {
        QUAY + grade * (to - z).powi(2) / (2.0 * EASED)
    } else {
        QUAY
    }
}

/// How high the tops of the walls in the west are, which follow the hill down to the beach.
pub fn west_wall(z: f32) -> f32 {
    if z < FORECOURT[0] {
        TOP
    } else if z < TERRACES[0] {
        UPPER + 1.5
    } else if z < TERRACES[1] {
        LOWER + 2.3
    } else {
        blend(QUAY + 2.6, QUAY + 0.35, (z - 93.0) / 11.0)
    }
}

/// The same in the east, from the foot of the green slope on.
pub fn east_wall(z: f32) -> f32 {
    blend(QUAY + 2.6, QUAY + 0.3, (z - 86.0) / 10.0)
}

/// How high the deck of the pier lies: as high as the quay where it begins, and lower at its head.
pub fn deck(z: f32) -> f32 {
    blend(QUAY, DECK, (z - EDGE - 12.0) / 42.0)
}

fn blend(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share.clamp(0.0, 1.0)
}

fn smooth(share: f32) -> f32 {
    let t = share.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How high the surface lies at a place, and whether it is the ground itself that one sees there.
fn surface(at: Vec2) -> (f32, bool) {
    let (x, z) = (at.x, at.y);
    let paved = |height: f32| (height, false);
    let wall = KERB + 0.05;
    // The sea in front of the quay is dredged. The beach beside it goes on below the water.
    let bed = blend(-1.3, DEPTH, (z - EDGE) / 32.0);
    if x > CORNER && z > BEACH {
        let sand = (1.5 - 0.093 * (z - BEACH)).max(DEPTH);
        return (if z > EDGE { blend(bed, sand, (x - CORNER) / 10.0) } else { sand }, true);
    }
    if z > EDGE {
        return (bed, true);
    }
    if x > RAMP[0] - wall && x < RAMP[2] + wall && z < RAMP[3] {
        return paved(descent(z));
    }
    if z < if x < 0.0 { FORECOURT[0] } else { FORECOURT[1] } {
        return paved(TOP);
    }
    if x < WEST - BED {
        // The hill in the west ends where a stream runs into the sea.
        let foot = west_wall(z) - 0.1;
        let hill = blend(8.8, 0.9, (z - 94.0) / 14.0) - 0.09 * (z - 108.0).max(0.0);
        return (blend(foot, hill, (WEST - BED - x) / 3.6), true);
    }
    if x < WEST {
        return paved(west_wall(z));
    }
    if x < 0.0 && z < TERRACES[1] {
        return paved(if z < TERRACES[0] { UPPER } else { LOWER });
    }
    if x > 0.0 && z < SLOPE {
        let down = blend(TOP - 0.1, QUAY + 0.12, smooth((z - FORECOURT[1]) / (SLOPE - FORECOURT[1])));
        return (blend(down, 9.3, smooth((x - EAST + 3.0) / 11.0)), true);
    }
    if x > EAST + BED {
        let hill = blend(9.2, 1.6, (z - 91.0) / 14.0);
        return (blend(east_wall(z) - 0.1, hill, (x - EAST - BED) / 5.2), true);
    }
    if x > EAST {
        return paved(east_wall(z));
    }
    paved(QUAY)
}

/// The ground that belongs below a place on the plan: how high it lies, and how far that counts
/// there against the ground of the island, from 0 to 1.
pub fn ground(at: Vec2) -> (f32, f32) {
    // It stays out of sight below whatever is paved, and gives way in time before every edge.
    const BELOW: f32 = 0.5;
    const REACH: f32 = 3.0;
    let (height, bare) = surface(at);
    let mut low = height;
    if !bare {
        low -= BELOW;
        for ring in [0.5, 1.0] {
            for step in 0..12 {
                let away = Vec2::from_angle(step as f32 * std::f32::consts::FRAC_PI_6) * REACH * ring;
                let (other, open) = surface(at + away);
                low = low.min(if open { other } else { other - BELOW });
            }
        }
    }
    let (x, z) = (at.x, at.y);
    let outside = |low: f32, high: f32, soft: f32, value: f32| ((low - value).max(value - high).max(0.0) / soft).min(1.0);
    let land = if z < FORECOURT[1] {
        vec2(outside(WEST - 1.0, EAST + 1.0, 4.0, x), outside(2.0, 999.0, 2.5, z))
    } else {
        vec2(outside(WEST - BED - 1.0, EAST + BED + 0.6, 4.6, x), outside(0.0, EDGE, 5.0, z))
    };
    // Below the water it changes slowly, or waves would break along a line far out in the sea.
    let sea = vec2(outside(-24.0, 20.0, 36.0, x), outside(EDGE - 6.0, 999.0, 6.0, z).max(outside(0.0, HEAD[1] - 6.0, 42.0, z)));
    (low, smooth(1.0 - land.length().min(sea.length())))
}

/// Where a place on the plan lies in the world.
pub fn world(at: Vec2) -> Vec2 {
    vec2(FRONT.x + at.x, FRONT.y - at.y)
}

/// And the other way round.
pub fn plan(world: Vec2) -> Vec2 {
    vec2(world.x - FRONT.x, FRONT.y - world.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drive_goes_down_without_a_jolt() {
        let heights: Vec<f32> = (0..200).map(|it| descent(it as f32 * 0.5)).collect();
        assert_eq!((heights[0], heights[199]), (TOP, QUAY));
        for pair in heights.windows(3) {
            let (one, two) = ((pair[0] - pair[1]) / 0.5, (pair[1] - pair[2]) / 0.5);
            assert!((-0.001..0.145).contains(&one), "{one}");
            assert!((one - two).abs() < 0.008);
        }
    }

    #[test]
    fn the_ground_stays_below_everything_that_is_paved() {
        for x in -33..31 {
            for z in 2..118 {
                let at = vec2(x as f32 + 0.5, z as f32 + 0.5);
                let (height, bare) = surface(at);
                let (ground, share) = ground(at);
                assert!(share > 0.99, "{at} {share}");
                assert!(bare || ground <= height - 0.45, "{at}");
                assert!(!bare || ground == height, "{at}");
            }
        }
        // Boats float along the pier.
        assert!(ground(vec2(0.0, 170.0)).0 < -2.5);
        // Far away the island stays as it is.
        for at in [vec2(-45.0, 60.0), vec2(45.0, 60.0), vec2(0.0, -2.0), vec2(0.0, 240.0)] {
            assert_eq!(ground(at).1, 0.0, "{at}");
        }
    }
}
