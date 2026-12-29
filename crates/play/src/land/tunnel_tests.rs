//! Looks for whatever stops people and cars in a tunnel of the island, and for holes in its
//! floor: at every metre of each road that runs through one, from the cut before it to the one
//! behind it, a box as large as a car goes along each lane, and rays look for the ground.

use std::sync::Arc;

use rapier3d::parry::query::ShapeCastOptions;
use studio_core::{Gpu, Scene, Terrain};

use super::*;

/// How far before and behind the tunnel to look, in metres.
const AROUND: f32 = 200.0;

/// What a collider is made from.
fn kind_of(data: u128) -> &'static str {
    ["?", "the ground", "the roof", "a building", "a post", "a kerb", "a plant", "something loose", "somebody", "a small tree"][(data as usize).min(9)]
}

#[test]
fn the_underpass_lets_cars_and_people_through() {
    let gpu = Gpu::open().expect("a GPU");
    let scene = Scene::island();
    let network = Arc::new(Network::of(&scene));
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&network);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    let heights = terrain.heights_now(&gpu).clone();
    let pools: Vec<Pool> = scene.lakes.iter().filter_map(|lake| lake.fill(&heights, scene.sea)).collect();
    let settled = Arc::new(Settled::new(&scene, &network, &heights, &pools));
    let roads = settled.roads.clone();
    let land = Land { heights: Arc::new(settled.ground(&heights)), roads: roads.clone(), settled, sea: scene.sea, pools, swell: Swell::default() };
    let mut around = Surroundings::new(Arc::new(land));
    let flat = |it: Vec3| Vector::new(it.x, it.y, it.z);
    let mut faults = 0;
    for way in roads.ways.iter().filter(|it| !it.tunnels.is_empty()) {
        let name = scene.roads.iter().find(|it| it.id == way.id).map_or("?", |it| it.name.as_str());
        let tunnel = way.tunnels[0].clone();
        println!("{name}: {:.0} m, covered from {:.1} to {:.1}, half as wide as {:.1}", way.course.length, tunnel.start, tunnel.end, way.half);
        let (mut along, last) = ((tunnel.start - AROUND).max(1.0), (tunnel.end + AROUND).min(way.course.length - 2.0));
        while along < last {
            let at = way.course.at(along);
            let middle = vec3(at.place.x, at.height, at.place.y);
            around.follow(&[middle]);
            while !around.is_ready(middle) {
                std::thread::sleep(std::time::Duration::from_millis(5));
                around.follow(&[middle]);
            }
            around.world.step();
            let filter = QueryFilter::only_fixed().exclude_sensors();
            for lane in [-6.6, -4.6, -2.4, 2.4, 4.6, 6.6] {
                let place = at.place + at.right() * lane;
                let from = vec3(place.x, at.height + 2.6, place.y);
                let here = format!("{along:7.1} m, {lane:4.1} aside ({:.1}, {:.1}, {:.1})", place.x, at.height, place.y);
                let ray = Ray::new(flat(from), Vector::new(0.0, -1.0, 0.0));
                match around.world.cast_ray(&ray, 30.0, true, filter) {
                    None => { faults += 1; println!("{here}: nothing below") }
                    Some((it, far)) if (far - 2.6).abs() > 0.22 => {
                        faults += 1;
                        println!("{here}: the floor is {:+.2} m off, {}", 2.6 - far, kind_of(around.world.colliders[it].user_data));
                    }
                    _ => {}
                }
                // As large as a car, and as somebody on foot.
                let queries = around.world.query_pipeline_with_filter(filter);
                let ahead = flat(vec3(at.ahead.x, 0.0, at.ahead.y));
                let options = ShapeCastOptions { max_time_of_impact: 1.0, stop_at_penetration: true, ..ShapeCastOptions::default() };
                for (what, high, half) in [("car", 1.15, Vector::new(0.85, 0.75, 0.85)), ("truck", 2.4, Vector::new(1.1, 1.8, 1.1))] {
                    let start = pose(vec3(place.x, at.height + high, place.y), Quat::from_rotation_y(at.ahead.x.atan2(at.ahead.y)));
                    if let Some((it, hit)) = queries.cast_shape(&start, ahead, &Cuboid::new(half), options) {
                        faults += 1;
                        let hit = hit.witness1;
                        println!("{here}: a {what} hits {} at {:.1}, {:.1}, {:.1}, {:+.2} above the road", kind_of(around.world.colliders[it].user_data), hit.x, hit.y, hit.z, hit.y - at.height);
                    }
                }
            }
            // Whoever walks above the tunnel does not fall into it.
            if (tunnel.start + 0.5..tunnel.end - 0.5).contains(&along) {
                for aside in [-8.0, -4.0, 0.0, 4.0, 8.0] {
                    let place = at.place + at.right() * aside;
                    let top = around.land.ground(place).max(at.height + TUNNEL_CLEARANCE) + 6.0;
                    let ray = Ray::new(flat(vec3(place.x, top, place.y)), Vector::new(0.0, -1.0, 0.0));
                    let floor = around.world.cast_ray(&ray, 30.0, true, filter).map(|it| top - it.1);
                    if floor.is_none_or(|it| it < at.height + TUNNEL_CLEARANCE - 0.1) {
                        faults += 1;
                        println!("{along:7.1} m, {aside:4.1} aside: a hole above the tunnel, {floor:?}");
                    }
                }
            }
            along += 1.0;
        }
    }
    assert_eq!(faults, 0, "see the list above");
}
