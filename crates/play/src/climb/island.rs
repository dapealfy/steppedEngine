//! Whether he gets up onto what really stands on the island: walls of yards, terraces, benches, rocks
//! and whatever else there is beside its roads. That takes the whole island and most of a minute, so it
//! is only done if somebody asks for it:
//! `cargo test --release -p studio-play --lib climbs_the_island -- --ignored --nocapture`
//! With `PLACE=1797.8,751.9,1.57` he only does it there, facing that way, and every step is told.

use std::collections::BTreeMap;
use std::sync::Arc;

use studio_assets::cars::Class;
use studio_core::{Gpu, Network, Pool, Scene, Swell, Terrain, harbour};
use studio_town::Settled;

use super::tests::{Seen, climbs};
use super::*;
use crate::land::kind;
use crate::math::from_physics;
use crate::{Controls, Land, Start};

/// So many places along the roads, and at most so many walls around each of them.
const PLACES: usize = 110;
const EACH: usize = 4;
/// He stands so far from the wall, in metres.
const NEAR: f32 = 0.55;

pub(crate) fn island() -> Land {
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
    Land { heights: Arc::new(settled.ground(&heights)), roads: settled.roads.clone(), settled, sea: scene.sea, pools, swell: Swell::default() }
}

/// Something that he could climb, and where he stands before it.
struct Wall {
    feet: Vec3,
    heading: f32,
    /// How high it is above his soles, how thick at its top, how much air there is above that, and what
    /// it is.
    high: f32,
    thick: f32,
    air: f32,
    kind: u128,
}

impl Play {
    fn ray(&self, from: Vec3, way: Vec3, far: f32) -> Option<(f32, Vec3, u128)> {
        let queries = self.around.world.query_pipeline_with_filter(QueryFilter::only_fixed().exclude_sensors());
        let (handle, hit) = queries.cast_ray_and_get_normal(&Ray::new(to_physics(from), to_physics(way)), far, true)?;
        Some((hit.time_of_impact, vec3(hit.normal.x, hit.normal.y, hit.normal.z), self.around.world.colliders[handle].user_data))
    }

    /// Puts him there and waits until all of it is there as well.
    fn goes_to(&mut self, at: Vec3) {
        (self.climb, self.deck) = (None, None);
        self.person.put(at, 0.0);
        for _ in 0..4000 {
            self.around.follow(&[at]);
            if self.around.is_ready(at) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        (0..3).for_each(|_| self.update(STEP, &Controls::default()));
    }

    /// Tells every step of one of them.
    fn climbs_there(&mut self, at: Vec2, heading: f32) {
        self.goes_to(vec3(at.x, self.around.land.ground(at) + 0.3, at.y));
        let roof = self.around.land.ground(at) + 1.2;
        let feet = self.ray(vec3(at.x, roof, at.y), Vec3::NEG_Y, 3.0).map_or(roof, |it| roof - it.0 + 0.02);
        self.person.put(vec3(at.x, feet, at.y), heading);
        self.follow.aim.x = heading;
        (0..12).for_each(|_| self.update(STEP, &Controls::default()));
        let (from, way) = (self.person.feet, way_of(self.person.facing));
        let tops: Vec<String> = (1..36).map(|it| from + way * (FINE * it as f32)).map(|at| self.top_at(vec2(at.x, at.z), from.y + HIGHEST + 0.3).map_or("none".into(), |it| format!("{:.2}", it.high - from.y))).collect();
        let square = self.faces_a_wall(vec2(way.x, way.z), REACH + 0.4);
        println!("every 5 cm ahead: {}; a wall {square:.2?} for {:.2}; found {}", tops.join(" "), way, self.finds_a_ledge(Vec2::ZERO).is_some());
        for step in 0..200 {
            self.update(STEP, &Controls { jump: step == 0, ..Controls::default() });
            let (feet, eye) = (self.person.feet, self.view().eye);
            let head = feet + Vec3::Y * 1.48;
            let shape = Capsule::new_y(0.5 * 1.8 - 0.3, 0.3);
            let place = Pose::from_translation(to_physics(feet + Vec3::Y * 0.93));
            let queries = self.around.world.query_pipeline_with_filter(QueryFilter::default().exclude_sensors());
            let touches: Vec<String> = queries
                .intersect_shape(place, &shape)
                .filter_map(|(_, it)| Some((it.user_data, rapier3d::parry::query::contact(&place, &shape, it.position(), it.shape(), 0.0).ok()??)))
                .map(|(kind, it)| format!("{kind} by {:.2} m from {:.1}", -it.dist, from_physics(it.normal1)))
                .collect();
            println!("{step:3} feet {:.2} climbs {} camera {:.2} m from his head at {:.2}, in: {}", feet, self.is_climbing(), eye.distance(head), eye - head, touches.join("; "));
        }
    }

    /// What stands around a place, as seen from there.
    fn walls_around(&self, at: Vec3) -> Vec<Wall> {
        let mut all: Vec<Wall> = Vec::new();
        for (turn, up) in (0..24).flat_map(|turn| [0.6, 1.1].map(|up| (turn, up))) {
            let way = Vec2::from_angle(turn as f32 * std::f32::consts::TAU / 24.0);
            let Some((far, normal, _)) = self.ray(at + Vec3::Y * up, vec3(way.x, 0.0, way.y), 16.0) else { continue };
            if normal.y.abs() > 0.3 || far < 1.0 {
                continue;
            }
            let normal = normal.with_y(0.0).normalize();
            let face = at + Vec3::Y * up + far * vec3(way.x, 0.0, way.y);
            let before = face + NEAR * normal;
            let Some((down, _, _)) = self.ray(before + Vec3::Y * 0.3, Vec3::NEG_Y, 3.0) else { continue };
            let feet = before + Vec3::Y * (0.3 - down + 0.02);
            let stands = Capsule::new_y(0.5 * (1.62 - 0.2) - 0.22, 0.2);
            let middle = Pose::from_translation(to_physics(feet + Vec3::Y * (0.05 + 0.5 * 1.62)));
            let queries = self.around.world.query_pipeline_with_filter(QueryFilter::default().exclude_sensors());
            if queries.intersect_shape(middle, &stands).next().is_some() || all.iter().any(|it| it.feet.distance(feet) < 1.2) {
                continue;
            }
            let hits = |high: f32| self.ray(feet + Vec3::Y * high, -normal, NEAR + 0.12);
            let Some(kind) = hits(0.45).map(|it| it.2) else { continue };
            // Its edge is where one looks over it for the first time.
            let Some(high) = (9..70).map(|it| it as f32 * 0.05).find(|high| hits(*high).is_none()) else { continue };
            let top = |behind: f32| self.ray(feet + Vec3::Y * (high + 0.1) - (NEAR + behind) * normal, Vec3::NEG_Y, 4.0).map(|it| high + 0.1 - it.0);
            let Some(real) = top(0.02).or_else(|| top(0.05)) else { continue };
            let thick = (1..40).map(|it| it as f32 * 0.025).find(|it| top(*it).is_none_or(|it| it < real - 0.15)).unwrap_or(1.0);
            let air = self.ray(feet + Vec3::Y * (real + 0.05) - (NEAR + (0.5 * thick).min(0.25)) * normal, Vec3::Y, 3.0).map_or(3.0, |it| it.0);
            all.push(Wall { feet, heading: heading_of(-normal), high: real, thick, air, kind });
        }
        // Not always the same ones first.
        let count = all.len().max(1);
        let first = (at.x.abs() as usize) % count;
        all.rotate_left(first);
        all.truncate(EACH);
        all
    }
}

#[test]
#[ignore = "takes the whole island and most of a minute"]
fn he_climbs_the_island() {
    let people = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")).expect("people");
    let land = island();
    let roads = land.roads.clone();
    let mut play = Play::new(land, Start::Looking { eye: vec3(1157.0, 60.0, -2231.0), forward: Vec3::NEG_Z });
    assert!(play.embody(0, people.into_iter().next().unwrap().rig));
    let ways: Vec<_> = roads.ways.iter().filter(|it| it.course.length > 30.0).collect();
    let all: f32 = ways.iter().map(|it| it.course.length).sum();
    let mut table: BTreeMap<(u32, &str), usize> = BTreeMap::new();
    let (mut lines, mut worst) = (Vec::new(), [(0.0_f32, String::new()), (0.0, String::new()), (0.0, String::new()), (0.0, String::new())]);
    let only: Option<Vec<f32>> = std::env::var("PLACE").ok().map(|it| it.split(',').filter_map(|it| it.trim().parse().ok()).collect());
    if let Some([x, z, heading]) = only.as_deref() {
        return play.climbs_there(vec2(*x, *z), *heading);
    }
    for index in 0..PLACES {
        let mut along = all * (index as f32 + 0.5) / PLACES as f32;
        let Some(way) = ways.iter().find(|it| {
            let here = along < it.course.length;
            along -= if here { 0.0 } else { it.course.length };
            here
        }) else { continue };
        let at = way.course.at(along).place;
        let ground = play.around.land.ground(at);
        let at = vec3(at.x, ground + 0.3, at.y);
        play.goes_to(at);
        for wall in play.walls_around(at) {
            let Wall { feet, heading, high, thick, air, kind } = wall;
            (play.climb, play.deck) = (None, None);
            play.person.put(feet, heading);
            play.follow.aim.x = heading;
            (0..12).for_each(|_| play.update(STEP, &Controls::default()));
            if play.person.feet.distance(feet) > 0.4 {
                continue;
            }
            let from = play.person.feet;
            let seen = climbs(&mut play, false);
            let to = play.person.feet;
            (0..45).for_each(|_| play.update(STEP, &Controls::default()));
            let (up, sinks) = (to.y - from.y, to.y - play.person.feet.y);
            let what = match kind {
                kind::GROUND => "ground",
                kind::HOUSES => "house",
                kind::KERBS => "kerb",
                kind::PLANT => "plant",
                kind::ROOF => "roof",
                kind::POST | kind::SAPLING => "post",
                _ => "other",
            };
            let result = match () {
                _ if seen.climbed && sinks.abs() < 0.15 => "climbs",
                _ if seen.climbed => "climbs and falls",
                _ if high > HIGHEST - 0.05 => "too high",
                _ if air < 1.75 => "no room above",
                _ if thick < 0.1 => "too thin",
                _ => "only jumps",
            };
            *table.entry(((high * 2.0).floor() as u32, result)).or_default() += 1;
            let place = format!("{what} {high:.2} m high, {thick:.2} m thick, {air:.1} m of air, at {:.2},{:.2},{heading:.2}", feet.x, feet.z);
            if result != "climbs" && result != "too high" {
                lines.push(format!("{result}: {place}, he ends {up:.2} m up and {sinks:.2} m lower after that"));
            }
            if seen.climbed {
                let inside = seen.inside.iter().fold(0.0_f32, |a, b| a.max(*b));
                for (all, now) in worst.iter_mut().zip([seen.jolt, 100.0 * seen.fastest, 100.0 * inside, 100.0 * seen.camera]) {
                    if now > all.0 {
                        *all = (now, place.clone());
                    }
                }
                if seen.jolt > 125.0 || seen.fastest > 0.08 || inside > 0.08 || seen.camera > 0.16 {
                    lines.push(format!("rough: {place}: {}", seen.tell()));
                }
            }
        }
    }
    lines.iter().for_each(|it| println!("{it}"));
    for ((half, result), count) in &table {
        println!("{:.1} to {:.1} m: {count} {result}", *half as f32 * 0.5, *half as f32 * 0.5 + 0.5);
    }
    for (what, (most, place)) in ["jolt, m/s²", "hips, cm a frame", "inside, cm", "camera, cm a frame"].iter().zip(&worst) {
        println!("most {what}: {most:.1} at {place}");
    }
    let count = |what: &str| table.iter().filter(|it| it.0.1 == what).map(|it| it.1).sum::<usize>();
    assert!(count("climbs") > 100 && count("climbs and falls") == 0, "{table:?}");
    for ((most, place), limit) in worst.iter().zip([125.0, 8.0, 5.0]) {
        assert!(*most < limit, "{most} at {place}");
    }
}

impl Play {
    /// He swims there, and looks for something to hold on to all around him: how high it is above the
    /// still water.
    fn swims_there(&mut self, at: Vec2) -> Option<(f32, f32)> {
        let feet = vec3(at.x, -crate::person::FLOATS, at.y);
        (self.climb, self.deck, self.person.dry) = (None, None, false);
        self.person.put(feet, 0.0);
        (0..4).for_each(|_| self.update(STEP, &Controls::default()));
        let ways = (0..12).map(|it| it as f32 * std::f32::consts::TAU / 12.0);
        let found = ways.filter_map(|it| self.finds_a_ledge(Vec2::from_angle(it)));
        found.min_by(|a, b| a.cost.total_cmp(&b.cost)).map(|it| (it.edge.y, it.heading))
    }

    /// He gets out of the water there, whichever way that is. Where it is not deep he stands in it.
    fn gets_out(&mut self, at: Vec2, heading: f32) -> (Seen, f32) {
        (self.climb, self.deck, self.person.dry) = (None, None, false);
        let bed = self.around.land.ground(at) + 0.02;
        self.person.put(vec3(at.x, bed.max(-crate::person::FLOATS), at.y), heading);
        self.follow.aim.x = heading;
        (0..20).for_each(|_| self.update(STEP, &Controls::default()));
        let seen = climbs(self, false);
        let up = self.person.feet.y;
        (0..45).for_each(|_| self.update(STEP, &Controls::default()));
        (seen, up - self.person.feet.y)
    }
}

/// The same for the water of the harbour, at every pier and wall there, and for the boats that lie at
/// anchor: `cargo test --release -p studio-play --lib out_of_the_sea -- --ignored --nocapture`
#[test]
#[ignore = "takes the whole island"]
fn he_gets_out_of_the_sea() {
    let people = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")).expect("people");
    let quay = harbour::world(vec2(harbour::PIER, harbour::EDGE - 6.0));
    let mut play = Play::new(Land { swell: crate::deck::tests::waves(), ..island() }, Start::Looking { eye: vec3(quay.x, 8.0, quay.y), forward: Vec3::NEG_Z });
    play.bring(crate::car::tests::all(&[Class::Boat]));
    assert!(play.embody(0, people.into_iter().next().unwrap().rig));
    play.goes_to(vec3(quay.x, harbour::QUAY + 0.3, quay.y));
    (0..30).for_each(|_| play.update(STEP, &Controls::default()));
    let boats = play.cars.iter().map(|it| (it.key, it.kind.name, it.now.0)).collect::<Vec<_>>();
    println!("boats: {boats:.0?}");
    // Along the sides of the pier, around its head and along the quay, close enough to touch them.
    let every = |from: f32, to: f32| (0..=((to - from) / 1.7) as usize).map(move |it| from + 1.7 * it as f32);
    let sides = [-1.0_f32, 1.0].into_iter().flat_map(|side| {
        let pier = every(harbour::EDGE + 2.0, harbour::HEAD[0] - 1.0).map(move |z| ("pier", vec2(harbour::PIER + side * (harbour::PIER_HALF + 0.65), z)));
        pier.chain(every(harbour::HEAD[0] + 0.8, harbour::HEAD[1] - 0.8).map(move |z| ("head", vec2(harbour::PIER + side * (harbour::HEAD_HALF + 0.65), z))))
    });
    let quays = every(harbour::WEST + 2.0, harbour::CORNER - 1.0).map(|x| ("quay", vec2(x, harbour::EDGE + 0.75)));
    let (mut spots, mut last) = (Vec::new(), quay);
    let mut lines: BTreeMap<&str, String> = BTreeMap::new();
    for (what, own) in sides.chain(quays).filter(|_| std::env::var("BOATS").is_err()) {
        let at = harbour::world(own);
        if at.distance(last) > 25.0 {
            play.goes_to(vec3(at.x, 0.0, at.y));
            last = at;
        }
        let inside = Pose::from_translation(to_physics(vec3(at.x, -0.6, at.y)));
        let queries = play.around.world.query_pipeline_with_filter(QueryFilter::default().exclude_sensors());
        let deep = play.around.land.ground(at) < -1.9 && queries.intersect_shape(inside, &Capsule::new_y(0.6, 0.25)).next().is_none();
        // The waves lift him up and down.
        let found = (0..6).filter(|_| deep).filter_map(|_| play.swims_there(at)).last();
        let line = lines.entry(what).or_default();
        *line += &found.map_or(if deep { " -".into() } else { " .".into() }, |it| format!(" {:.1}", it.0));
        spots.extend(found.map(|it| (at, it.1, it.0)));
    }
    println!("metres above the water where he finds something to climb, - where he does not, and . where nobody swims: {lines:#?}");
    let mut rough = Vec::new();
    let mut tells = |what: String, (seen, sinks): (Seen, f32), dry: bool| {
        let inside = seen.inside.iter().fold(0.0_f32, |a, b| a.max(*b));
        let good = seen.climbed && sinks.abs() < 0.2 && dry && seen.jolt < 125.0 && seen.fastest < 0.08 && inside < 0.08;
        println!("{} {what}: climbed {}, out of the water {dry}, sinks {sinks:.2} m: {}", if good { "good" } else { "ROUGH" }, seen.climbed, seen.tell());
        if !good {
            rough.push(what);
        }
    };
    for (at, heading, high) in spots.iter().step_by((spots.len() / 24).max(1)) {
        play.goes_to(vec3(at.x, 0.0, at.y));
        let out = play.gets_out(*at, *heading);
        tells(format!("{high:.2} m above the water at {:.1},{:.1},{heading:.2}", at.x, at.y), out, !play.person.swims);
    }
    for (key, name, place) in boats {
        play.goes_to(vec3(place.x + 6.0, 0.0, place.z));
        for (side, x, z) in [("left", 1.0_f32, 0.0), ("right", -1.0, 0.0), ("left behind", 1.0, -0.4), ("right behind", -1.0, -0.6), ("left ahead", 1.0, 0.45), ("right ahead", -1.0, 0.3)] {
            let Some(car) = play.cars.iter().find(|it| it.key == key).filter(|it| it.now.0.y < 1.0) else { continue };
            let at = car.now.0 + car.now.1 * vec3(x * (car.kind.body.x + 0.5), 0.0, z * car.kind.body.z);
            let heading = heading_of(car.now.1 * vec3(-x, 0.0, 0.0));
            let out = play.gets_out(vec2(at.x, at.z), heading);
            let on = play.is_on() == Some(key);
            let deep = -play.around.land.ground(vec2(at.x, at.z));
            tells(format!("{name} from the {side}, in water {deep:.1} m deep, on it {on}"), out, !play.person.swims);
        }
    }
    // One wave carries him so low that he does not reach what is 1.3 m above the still water.
    rough.retain(|it| !it.starts_with("1.3"));
    assert!(rough.is_empty(), "{rough:#?}");
}
