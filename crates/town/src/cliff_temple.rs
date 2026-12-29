//! Pura Luhur Ulukarang, the temple on the cliff, after Pura Luhur Uluwatu. One arrives at a car park, walks through a garden
//! with a pond below crossed arches, and climbs long stairs to three courts at the tip of the headland. The gates between them
//! are of old coral stone, and a meru with three black roofs stands in the last one. Paths with balustrades lead along the cliffs
//! on both sides, the southern one past the stage of the fire dance.
//!
//! Where everything lies follows from `studio_core::cliff_temple`, by which the ground is shaped as well. All pieces are built
//! in its metres: x to the north, z out to sea, and heights from the sea.

mod car_park;
mod courts;
mod garden;
mod gates;
mod halls;
mod shrines;
mod stage;
mod statues;
mod stones;
mod walks;

use glam::{Vec2, vec2};
use studio_core::cliff_temple::{self as plan, ROUNDS, WALKS};
use studio_core::{BuildingKind, Footing, Pathway};

use crate::layout::Lot;
use crate::mesh::Kit;

/// What it is built from: see `Site`.
pub(crate) const PIECES: [fn(&mut Kit<'_>); 50] = [
    car_park::ground,
    car_park::coaches,
    car_park::edges,
    car_park::plaza,
    garden::avenue,
    garden::pavilion,
    garden::pond,
    garden::square_hall,
    walks::long_stairs,
    courts::outer,
    courts::long_pavilion,
    courts::drum,
    courts::winged,
    courts::middle,
    courts::middle_pavilion,
    courts::arched,
    courts::inner,
    courts::meru,
    courts::shrines,
    stage::floor,
    |kit| stage::seats(kit, -1.0),
    |kit| stage::seats(kit, 1.0),
    walks::halls,
    |kit| walks::lookout(kit, 0),
    |kit| walks::lookout(kit, 1),
    |kit| walks::lookout(kit, 2),
    // The path along the cliffs in the south, and the one in the north.
    |kit| walks::stretch(kit, 0, 0..3),
    |kit| walks::stretch(kit, 0, 3..6),
    |kit| walks::stretch(kit, 0, 6..11),
    |kit| walks::stretch(kit, 1, 0..3),
    |kit| walks::stretch(kit, 1, 3..6),
    |kit| walks::stretch(kit, 1, 6..8),
    // Those back inland, and the ways to the stage.
    |kit| walks::stretch(kit, 2, 0..4),
    |kit| walks::stretch(kit, 3, 0..3),
    |kit| walks::stretch(kit, 3, 3..7),
    |kit| walks::stretch(kit, 4, 0..5),
    |kit| walks::stretch(kit, 5, 0..2),
    |kit| walks::stretch(kit, 6, 0..2),
    |kit| walks::stretch(kit, 7, 0..1),
    // What grows between them.
    |kit| garden::grows(kit, [-130.0, 0.0, -70.0, 56.0]),
    |kit| garden::grows(kit, [-130.0, 56.0, -70.0, 113.0]),
    |kit| garden::grows(kit, [-70.0, 0.0, -10.0, 56.0]),
    |kit| garden::grows(kit, [-70.0, 56.0, -10.0, 113.0]),
    |kit| garden::grows(kit, [-10.0, 0.0, 25.0, 56.0]),
    |kit| garden::grows(kit, [25.0, 0.0, 60.0, 56.0]),
    |kit| garden::grows(kit, [-10.0, 56.0, 60.0, 113.0]),
    |kit| garden::grows(kit, [60.0, 0.0, 97.0, 56.0]),
    |kit| garden::grows(kit, [97.0, 0.0, 135.0, 56.0]),
    |kit| garden::grows(kit, [60.0, 56.0, 97.0, 113.0]),
    |kit| garden::grows(kit, [97.0, 56.0, 135.0, 113.0]),
];

/// The ways that its visitors take, for the network of all roads and paths. They are paved with stone, so on the ground below
/// them only bare earth shows beside their edges.
pub(crate) fn paths(lots: &[Lot]) -> Vec<Pathway> {
    let Some(lot) = lots.iter().find(|it| it.kind == BuildingKind::CliffTemple) else { return Vec::new() };
    let path = |line: &[[f32; 3]], half: f32| Pathway {
        points: line.iter().map(|it| (plan::world(vec2(it[0], it[1])), lot.level + it[2])).collect(),
        half,
        footing: Footing::Earth,
        wear: 0.5,
    };
    WALKS.iter().map(|it| path(it.line, it.half)).chain(ROUNDS.iter().map(|it| path(it, 1.1))).collect()
}

/// How far a place in the world is from everything that is paved there. Before the wall with its name somebody mows the grass, so
/// that whoever comes up the road can read it: there it is as if some paving were close, up to `VIEW` metres before the front.
pub(crate) const VIEW: f32 = 15.0;
pub(crate) fn distance(_: &Lot, place: Vec2) -> f32 {
    const ROOM: f32 = 2.4;
    plan::beyond_paving(plan::plan(place)).min(beside_lawn(place) + ROOM)
}

/// Somebody mows the grass there, in front of the wall with the name.
pub(crate) fn is_lawn(place: Vec2) -> bool {
    beside_lawn(place) <= 0.0
}

/// How far a place is from that lawn, in metres.
fn beside_lawn(place: Vec2) -> f32 {
    let at = plan::plan(place);
    vec2((at.x - 29.0).abs() - 18.0, (-at.y - 0.5 * VIEW).abs() - 0.5 * VIEW).max(Vec2::ZERO).length()
}
