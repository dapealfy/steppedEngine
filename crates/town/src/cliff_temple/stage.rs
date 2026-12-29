//! The stage of the fire dance above the cliffs: a round floor with a black lamp in its middle, a low wall with a gate towards the
//! sunset, and seats in rows on the other side.

use std::f32::consts::{PI, TAU};

use glam::{Vec3, vec2, vec3};
use studio_core::cliff_temple::{
    AISLES, ARENA, ARRIVE, BEHIND_GATE, FORESTAGE, RAISED, SEA_WALL, SEATS, SEATS_TURN, STAGE, STAGE_ROUND, TIER, TIERS, TOP_WALK,
};
use studio_core::Lamp;

use super::shrines::{CHEQUERED, YELLOW};
use super::stones::{CEMENT, LAVA, RUBBLE, around};
use crate::dice::Dice;
use crate::mesh::{Kit, Paint, look};

/// The floor of the dancers, dark with the soot of their fires, and the paving around it.
const FLOOR: Paint = Paint::new(look::CONCRETE, [104, 102, 98]).aged(0.6);
const PAVING: Paint = Paint::new(look::CONCRETE, [126, 122, 114]).aged(0.7);
const ORANGE: Paint = Paint::new(look::PEELED, [172, 82, 52]).aged(0.8);
/// From where to where the wall towards the sea goes, in radians from the seats. There is a gap in it where the path from the
/// garden comes in, and one for the gate.
const SEA_WALLS: [[f32; 2]; 2] = [[2.25, PI - 0.072], [PI + 0.072, TAU - SEATS_TURN - 0.12]];
/// How wide the ways to the walk behind the seats are, in radians.
const WAY_IN: f32 = 0.058;

pub(super) fn floor(kit: &mut Kit<'_>) {
    let dice = Dice::new(9851);
    let mut kit = kit.at(vec3(STAGE.x, ARENA, STAGE.y), 0.0);
    // The paving reaches further out on the side of the sea.
    kit.ring_of(Vec3::ZERO, [STAGE_ROUND, SEATS[0]], [0.0, TAU], PAVING);
    kit.ring_of(Vec3::ZERO, [SEATS[0], FORESTAGE], [SEATS_TURN, TAU - SEATS_TURN], PAVING);
    kit.drum_of(Vec3::ZERO, FORESTAGE, [-1.4, 0.0], [SEATS_TURN, TAU - SEATS_TURN], 1.0, RUBBLE);
    let up = Vec3::Y * RAISED;
    kit.drum_of(Vec3::ZERO, STAGE_ROUND, [0.0, RAISED], [0.0, TAU], 1.0, CEMENT);
    kit.ring_of(up, [STAGE_ROUND - 0.42, STAGE_ROUND], [0.0, TAU], CEMENT);
    kit.ring_of(up - Vec3::Y * 0.004, [0.0, STAGE_ROUND - 0.42], [0.0, TAU], FLOOR);
    // A white ring shows the singers where to sit.
    if kit.sees(0.2) {
        kit.little().ring_of(up + Vec3::Y * 0.005, [6.55, 6.78], [0.0, TAU], Paint::new(look::PAINT, [206, 204, 196]).aged(0.7));
    }
    // The lamp in their middle has burned for every dance since the first one.
    kit.at(up, 0.0).naga_lamp(1.75);
    kit.lamp(Vec3::Y * 2.3, vec3(1.0, 0.46, 0.15) * 9.0, 16.0);
    if kit.sees(0.8) {
        crate::merak::fire(&mut kit.little(), Vec3::Y * (RAISED + 1.62), 0.42);
    }

    // The wall towards the sea, in pieces with a post between them.
    for [first, last] in SEA_WALLS {
        let count = ((last - first) * SEA_WALL / 2.5).round().max(1.0) as usize;
        let at = |step: usize| around(first + (last - first) * step as f32 / count as f32) * SEA_WALL;
        for step in 0..=count {
            kit.capped_post(at(step), 0.21, 1.06, LAVA, LAVA.shaded(1.25));
            if step < count {
                kit.low_wall(at(step), at(step + 1));
            }
        }
    }
    // The black gate in it frames the setting sun.
    let mut gate = kit.at(around(PI) * SEA_WALL, 0.0);
    gate.black_gate(1.55, 4.4);
    gate.block(vec3(-0.76, -1.0, -0.2), vec3(0.76, 0.008, BEHIND_GATE), CEMENT);
    // The white general of the monkeys sits on both sides of it, and cloth and poles of bamboo stand along the wall.
    for side in [-1.0, 1.0f32] {
        let angle = PI + side * 0.36;
        let place = around(angle) * (SEA_WALL - 0.95);
        let high = kit.plinth_of(place, 0.52, 1.75);
        kit.at(place + Vec3::Y * high, PI - angle).hanoman(1.95);
        kit.fringed(around(PI + side * 0.19) * (SEA_WALL - 0.7), 3.1, 0.85, CHEQUERED);
        kit.fringed(around(PI + side * 0.55) * (SEA_WALL - 0.7), 2.8, 0.75, YELLOW);
        for (step, reach) in [0.74, 1.02].into_iter().enumerate() {
            let place = around(PI + side * reach) * (SEA_WALL - 0.65);
            let mut dice = dice.fork(20 + 2 * step as u32 + u32::from(side > 0.0));
            kit.at(place, -side * 0.35).festive_pole(Vec3::ZERO, 7.6, &mut dice);
        }
        kit.banner(around(PI + side * 0.88) * (SEA_WALL - 0.6), 5.4, CHEQUERED);
    }
    // Light for the hours after the dance.
    for angle in [2.0, TAU - 1.86] {
        kit.lantern_of_stone(around(angle) * 14.4);
    }
}

/// One half of the seats, on the right of the middle or on its left.
pub(super) fn seats(kit: &mut Kit<'_>, side: f32) {
    let mut kit = kit.at(vec3(STAGE.x, ARENA, STAGE.y), 0.0);
    let deep = (SEATS[1] - SEATS[0]) / TIERS as f32;
    let turns = if side > 0.0 { [0.0, SEATS_TURN] } else { [-SEATS_TURN, 0.0] };
    let end = side * SEATS_TURN;
    let way = vec3(end.cos(), 0.0, end.sin()) * side;
    for tier in 0..TIERS {
        let near = SEATS[0] + deep * tier as f32;
        let (low, high) = (TIER * tier as f32, TIER * (tier + 1) as f32);
        kit.drum_of(Vec3::ZERO, near, [low, high], turns, -1.0, CEMENT.shaded(0.92));
        kit.ring_of(Vec3::Y * high, [near, near + deep], turns, CEMENT);
        // The end of the row, down into the ground.
        let [a, b] = [near, near + deep].map(|it| around(end) * it);
        kit.face([a - Vec3::Y * 2.0, b - Vec3::Y * 2.0, b + Vec3::Y * high, a + Vec3::Y * high], way, 0.85, RUBBLE);
        for aisle in AISLES {
            // Half a step between two rows, so that one walks up there, with painted stones along both sides of it.
            let mut kit = kit.at(Vec3::Y * low, -side * aisle);
            let step = (vec3(-0.62, -0.05, -near - 0.02), vec3(0.62, 0.5 * TIER, -near + 0.43));
            kit.solid(step.0, step.1, true);
            if kit.sees(0.4) {
                kit.block(step.0, step.1, CEMENT.shaded(1.06));
                for x in [-0.73, 0.73] {
                    kit.block(vec3(x - 0.11, TIER - 0.02, -near - deep), vec3(x + 0.11, TIER + 0.09, -near), ORANGE);
                }
            }
        }
    }
    // The walk behind the last row, with a wall around it that holds everything together.
    let top = TIER * TIERS as f32;
    kit.ring_of(Vec3::Y * top, [SEATS[1], TOP_WALK], turns, PAVING);
    kit.drum_of(Vec3::ZERO, TOP_WALK, [-2.4, top], turns, 1.0, RUBBLE);
    let [a, b] = [SEATS[1], TOP_WALK].map(|it| around(end) * it);
    kit.face([a - Vec3::Y * 2.4, b - Vec3::Y * 2.4, b + Vec3::Y * top, a + Vec3::Y * top], way, 0.85, RUBBLE);
    let chords = 18;
    let at = |step: usize| around(turns[0] + (turns[1] - turns[0]) * step as f32 / chords as f32) * (TOP_WALK - 0.26) + Vec3::Y * top;
    let open = |step: usize| {
        let middle = turns[0] + (turns[1] - turns[0]) * (step as f32 + 0.5) / chords as f32;
        ARRIVE.iter().any(|it| (it - middle).abs() < WAY_IN)
    };
    for step in (0..chords).filter(|it| !open(*it)) {
        kit.rubble_wall(&[at(step), at(step + 1)], 0.95, RUBBLE);
        if step % 3 == 0 {
            kit.capped_post(at(step), 0.24, 1.14, RUBBLE, CEMENT);
        }
    }
    let side_wall = [around(end) * (SEATS[1] + 0.1), around(end) * (TOP_WALK - 0.3)].map(|it| it - way * 0.2 + Vec3::Y * top);
    kit.rubble_wall(&if side > 0.0 { side_wall } else { [side_wall[1], side_wall[0]] }, 0.95, RUBBLE);

    // Tall lamps light the way home.
    for angle in [0.86, 1.52] {
        let at = around(side * angle) * (TOP_WALK - 0.75) + Vec3::Y * top;
        kit.lamp(at + Vec3::Y * 4.3, Lamp::WARM * 5.0, 16.0);
        kit.firm_post(at, [0.14, 4.4]);
        if kit.sees(0.6) {
            let steel = Paint::new(look::PAINT, [52, 54, 58]).aged(0.3).with([80, 0, 0]);
            kit.post(at, vec3(0.10, 4.4, 0.10), steel);
            kit.post(at + Vec3::Y * 4.25, vec3(0.34, 0.12, 0.34), steel);
            kit.post(at + Vec3::Y * 4.14, vec3(0.26, 0.11, 0.26), Paint::new(look::LAMP, [255, 206, 140]));
        }
    }
}

impl Kit<'_> {
    /// A piece of the dark wall towards the sea.
    fn low_wall(&mut self, from: Vec3, to: Vec3) {
        self.stops(&[from, to], 0.36, [-0.4, 0.86], true);
        let section = [[-0.15, -1.6], [-0.15, 0.68], [-0.21, 0.70], [-0.21, 0.82], [0.0, 0.88], [0.21, 0.82], [0.21, 0.70], [0.15, 0.68], [0.15, -1.6]];
        let plain = [[-0.15, -1.6], [-0.15, 0.86], [0.15, 0.86], [0.15, -1.6]];
        self.run(&[from, to], if self.sees(0.3) { &section } else { &plain }, [0.6, 1.0], LAVA);
        if self.near() {
            // A carved field on each side.
            let (a, b) = (vec2(from.x, from.z), vec2(to.x, to.z));
            let out = crate::mesh::out_of(a, b) * 0.158;
            let along = (b - a).normalize() * 0.42;
            let mut kit = self.little();
            kit.panel(a + along + out, b - along + out, 0.12, 0.60, LAVA.shaded(1.2));
            kit.panel(b - along - out, a + along - out, 0.12, 0.60, LAVA.shaded(1.2));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::cliff_temple::WALKS;

    /// The paths come in where the walls leave a gap.
    #[test]
    fn every_path_finds_a_gap() {
        let angle = |x: f32, z: f32| (x - STAGE.x).atan2(-(z - STAGE.y));
        // From the garden, through the wall towards the sea.
        let [[x0, z0, _], [x1, z1, _]] = [WALKS[5].line[1], WALKS[5].line[2]];
        let away = |s: f32| vec2(x0 + (x1 - x0) * s - STAGE.x, z0 + (z1 - z0) * s - STAGE.y).length();
        let share = (0..=100).map(|it| it as f32 * 0.01).min_by(|a, b| (away(*a) - SEA_WALL).abs().total_cmp(&(away(*b) - SEA_WALL).abs())).unwrap();
        let turn = angle(x0 + (x1 - x0) * share, z0 + (z1 - z0) * share);
        let half = WALKS[5].half / SEA_WALL;
        assert!(turn - half > SEATS_TURN && turn + half < SEA_WALLS[0][0], "{turn} ± {half}");
        // And the two that end behind the last row.
        for (way, arrive) in [(2, ARRIVE[0]), (6, ARRIVE[1])] {
            let [x, z, _] = *WALKS[way].line.last().unwrap();
            assert!((angle(x, z) - arrive).abs() < 0.03, "{}", angle(x, z));
        }
    }
}
