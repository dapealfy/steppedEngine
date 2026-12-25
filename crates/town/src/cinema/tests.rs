use glam::{Vec2, Vec3, vec2};
use studio_core::BuildingKind;

use super::*;
use crate::inside::ways::Ways;
use crate::tests::some_lot;

/// It begins at the origin and goes along z, so x runs to the other side than in the world.
fn lot() -> Lot {
    Lot { front: Vec2::ZERO, into: vec2(0.0, 1.0), level: 0.0, ..some_lot(BuildingKind::Cinema, 1) }
}

fn whole(detail: Detail) -> Mesh {
    let mut mesh = Mesh::default();
    cinema(&mut Kit::new(&mut mesh, detail, Vec3::ZERO, vec2(0.0, 1.0)), &lot());
    mesh
}

fn at(x: f32, z: f32) -> Vec2 {
    vec2(-x, z)
}

#[test]
fn one_gets_from_the_street_to_the_stage_and_out_behind_it() {
    let ways = Ways::new(&whole(Detail::Far), [vec2(-12.0, -1.0), vec2(12.0, 42.0)], at(0.0, 0.5), 0.28);
    for (name, place) in [
        ("booth", at(0.0, 4.6)),
        ("foyer", at(0.0, 8.4)),
        ("behind the bar", at(-8.2, 9.2)),
        ("hall", at(0.0, 24.0)),
        ("fuses", at(8.5, 35.6)),
        ("beside the steps", at(7.6, 35.2)),
        ("yard", at(7.8, 40.0)),
        ("beside the house", at(10.2, 20.0)),
    ] {
        assert!(ways.get_to(place), "{name}\n{}", ways.plan());
    }
}

#[test]
fn a_hundred_and_fifty_people_can_dance_there() {
    let ways = Ways::new(&whole(Detail::Far), [vec2(-12.0, -1.0), vec2(12.0, 42.0)], at(0.0, 0.5), 0.28);
    let mut free = 0.0;
    for x in 0..90 {
        for z in 0..105 {
            let place = vec2(-9.0 + 0.2 * x as f32, 12.4 + 0.2 * z as f32);
            free += if ways.get_to(place) { 0.04 } else { 0.0 };
        }
    }
    assert!(free > 150.0 * 1.6, "only {free} square metres");
}

/// Whoever gets onto the stage climbs steps that are low enough.
#[test]
fn the_steps_lead_up_to_the_stage() {
    let mesh = whole(Detail::Far);
    let height = |x: f32, z: f32| {
        let at = vec2(-x, z);
        let mut top = 0.0_f32;
        for three in mesh.indices.chunks_exact(3) {
            let [a, b, c]: [Vec3; 3] = std::array::from_fn(|it| Vec3::from(mesh.corners[three[it] as usize].position));
            let flat = (a.y - b.y).abs().max((a.y - c.y).abs()) < 0.01;
            let [p, q, r] = [a, b, c].map(|it| vec2(it.x, it.z));
            let sides = [(p, q), (q, r), (r, p)].map(|(from, to)| (to - from).perp_dot(at - from));
            let inside = sides.iter().all(|it| *it >= 0.0) || sides.iter().all(|it| *it <= 0.0);
            if flat && inside && a.y < 2.0 && (b - a).cross(c - a).y != 0.0 {
                top = top.max(a.y);
            }
        }
        top
    };
    let heights: Vec<f32> = [7.0, 6.6, 6.3, 5.9].map(|x| height(x, 35.2)).to_vec();
    assert!((heights[0] - FLOOR).abs() < 0.01 && (heights[3] - FLOOR - STAGE_HIGH).abs() < 0.01, "{heights:?}");
    assert!(heights.windows(2).all(|it| it[1] > it[0] + 0.1 && it[1] < it[0] + 0.3), "{heights:?}");
}

/// Which share of a hole something covers, for whoever looks along z.
fn covered(mesh: &Mesh, [low, high]: [Vec3; 2]) -> f32 {
    let place = |it: u32| Vec3::from(mesh.corners[it as usize].position);
    let covers = |at: Vec2| {
        mesh.indices.chunks_exact(3).chain(mesh.small.chunks_exact(3)).any(|it| {
            let three = [place(it[0]), place(it[1]), place(it[2])];
            let [a, b, c] = three.map(|it| vec2(-it.x, it.y));
            let sides = [(a, b), (b, c), (c, a)].map(|(from, to)| (to - from).perp_dot(at - from));
            let within = three.iter().any(|it| it.z > low.z - 0.1 && it.z < high.z + 0.1);
            within && (b - a).perp_dot(c - a).abs() > 1e-6 && (sides.iter().all(|it| *it >= 0.0) || sides.iter().all(|it| *it <= 0.0))
        })
    };
    // An even number of columns, so that none lies where two leaves meet.
    let places = (1..9).flat_map(|x| (1..10).map(move |y| vec2(x as f32 / 9.0, y as f32 / 10.0)));
    places.map(|it| low.truncate() + it * (high - low).truncate()).filter(|it| covers(*it)).count() as f32 / 72.0
}

#[test]
fn its_doors_fill_their_holes_when_they_are_shut_and_leave_them_free_when_they_are_open() {
    let made = |open: f32, make: fn(&mut Mesh, &Lot, f32)| {
        let mut mesh = Mesh::default();
        make(&mut mesh, &lot(), open);
        mesh
    };
    for (make, hole) in [(doors as fn(&mut Mesh, &Lot, f32), HOLES[0]), (doors, HOLES[1]), (back_door, HOLES[2])] {
        let shares = [0.0, 1.0].map(|open| covered(&made(open, make), hole));
        // Those to the street have round windows.
        assert!(shares[0] > 0.85 && shares[1] < 0.25, "{shares:?}");
    }
    // Those to the street open into the foyer, that to the yard into the yard.
    let reaches = |mesh: Mesh| mesh.corners.iter().map(|it| it.position[2]).fold(f32::INFINITY, f32::min);
    assert!(reaches(made(1.0, doors)) > FRONT - 0.1 && reaches(made(1.0, back_door)) > REAR - THICK - 0.1);
}

#[test]
fn the_letters_come_on_one_after_the_other_and_some_never_do() {
    let lit = |share: f32| {
        let mut mesh = Mesh::default();
        letters(&mut mesh, &lot(), share);
        assert_eq!(mesh.lamps.is_empty(), share == 0.0);
        mesh.small.len()
    };
    let steps = [0.0, 0.25, 0.5, 0.75, 1.0].map(lit);
    assert!(steps[0] == 0 && steps.windows(2).all(|it| it[1] > it[0]), "{steps:?}");
}

#[test]
fn hooks_hang_on_both_walls_of_the_hall() {
    let all = hooks();
    assert!(all.len() >= 12 && all.iter().all(|it| it.x.abs() < ROOM && it.x.abs() > ROOM - 0.4 && it.z > BETWEEN && it.z < STAGE[1]));
}
