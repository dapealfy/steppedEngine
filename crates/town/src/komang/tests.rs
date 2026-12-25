use super::*;
use crate::inside::ways::Ways;
use crate::mesh::Detail;
use crate::tests::some_lot;
use studio_core::BuildingKind;

/// It in its own coordinates.
fn built(detail: Detail) -> Mesh {
    let mut mesh = Mesh::default();
    komang(&mut Kit::new(&mut mesh, detail, Vec3::ZERO, vec2(0.0, 1.0)), &some_lot(BuildingKind::Komang, 1));
    // Such a kit counts x to the other side.
    for corner in &mut mesh.corners {
        corner.position[0] *= -1.0;
    }
    for firm in &mut mesh.firm {
        firm.places = firm.places.map(|it| it * vec3(-1.0, 1.0, 1.0));
    }
    mesh
}

const LAND: [Vec2; 2] = [vec2(-5.0, 0.0), vec2(5.0, 24.0)];

#[test]
fn one_can_walk_through_all_of_it() {
    let ways = Ways::new(&built(Detail::Far), LAND, vec2(-0.5, 1.0), 0.27);
    let places = [
        ("the counter, from the terrace", 2.6, 4.55),
        ("the counter, from the tables", 0.6, 7.0),
        ("the stove", 3.6, 7.4),
        ("the fridge", 3.4, 10.2),
        ("behind the counter", 2.0, 7.2),
        ("the last table", -0.9, 9.7),
        ("the curtain", 0.0, 11.4),
        ("the curtain, on its right", 0.22, 11.9),
        ("the passage", -4.2, 8.0),
        ("the scooter", -4.1, 13.5),
        ("the washing, from the left", -3.0, 18.8),
        ("the washing, from the right", -1.6, 18.0),
        ("the tap", -2.4, 22.0),
        ("the wall above the sea", -1.0, 23.4),
        ("the gallery", 0.8, 18.0),
        ("the door of the last room", 1.38, 19.0),
        ("the bed", 3.4, 20.4),
        ("the shelf", 2.0, 20.2),
        ("the nail", 2.9, 18.8),
        ("the window", 2.8, 21.1),
    ];
    let missed: Vec<&str> = places.iter().filter(|it| !ways.get_to(vec2(it.1, it.2))).map(|it| it.0).collect();
    assert!(missed.is_empty(), "nobody gets to {missed:?}\n{}", ways.plan());
    // Not through the walls, the counter or the shut doors.
    let firm = [(2.6, 5.3), (-3.33, 8.0), (3.0, 13.0), (3.0, 17.0), (4.3, 20.0), (3.9, 7.35), (3.4, 11.0), (-2.62, 12.44), (stall::TABLES[1].x, stall::TABLES[1].y)];
    for (x, z) in firm {
        assert!(!ways.get_to(vec2(x, z)), "somebody stands in something at {x}, {z}");
    }
}

#[test]
fn a_scooter_gets_from_the_lane_to_its_place() {
    let ways = Ways::new(&built(Detail::Far), LAND, vec2(-3.9, 1.0), 0.42);
    assert!(ways.get_to(vec2(-4.12, 13.5)), "{}", ways.plan());
    // Straight ahead, for nobody weaves around things on their first ride.
    for step in 0..=20 {
        let z = 3.0 + 0.5 * step as f32;
        assert!(ways.get_to(vec2(-4.12, z)), "something stands in its way at {z}\n{}", ways.plan());
    }
}

#[test]
fn people_sit_at_the_first_table_and_nothing_is_in_their_way() {
    let mesh = built(Detail::Near);
    let stools: Vec<Vec3> = mesh.props.iter().filter(|it| it.prop == crate::Prop::Stool).map(|it| it.now.transform_point3(Vec3::ZERO) * vec3(-1.0, 1.0, 1.0)).collect();
    assert_eq!(stools.len(), 12);
    for seat in stall::seats() {
        assert!(stools.iter().any(|it| vec2(it.x, it.z).distance(seat) < 0.01 && (it.y - FLOOR).abs() < 0.01), "no stool at {seat}");
    }
}

#[test]
fn the_door_of_the_room_shuts_its_hole_and_opens_into_the_room() {
    let lot = some_lot(BuildingKind::Komang, 1);
    let right = vec2(-lot.into.y, lot.into.x);
    let on_plan = |open: f32| {
        let mut mesh = Mesh::default();
        room_door(&mut mesh, &lot, open);
        let places = mesh.corners.iter().map(|it| vec3(it.position[0] - lot.front.x, it.position[1] - lot.level, it.position[2] - lot.front.y));
        let places: Vec<Vec3> = places.map(|it| vec3(vec2(it.x, it.z).dot(right), it.y, vec2(it.x, it.z).dot(lot.into))).collect();
        (places.iter().copied().fold(Vec3::MAX, Vec3::min), places.iter().copied().fold(Vec3::MIN, Vec3::max))
    };
    let [x, z, wide, high] = ROOM_DOOR;
    let (low, top) = on_plan(0.0);
    assert!(low.z > z && top.z < z + wide && top.z - low.z > wide - 0.03, "it reaches from {low} to {top}");
    assert!((low.y - FLOOR) < 0.02 && top.y < FLOOR + high && low.x > x - 0.12 && top.x < x + 0.12);
    let (low, top) = on_plan(1.0);
    assert!(low.x > x - 0.1 && top.x > x + wide - 0.1 && top.z < z + 0.2, "it reaches from {low} to {top}");
}
