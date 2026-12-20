//! Builds real terrain with roads on the GPU and checks that the ground meets them.

use std::sync::{Arc, LazyLock};

use glam::{Vec2, vec2};
use studio_core::route::{Land, Wishes, direct, find};
use studio_core::*;

static GPU: LazyLock<Gpu> = LazyLock::new(|| Gpu::open().expect("these tests need a GPU"));

const SIZE: f32 = 2048.0;

fn hills() -> Vec<Layer> {
    vec![Layer::new(LayerKind::Noise(Noise {
        height: 120.0,
        size: 700.0,
        ..Noise::new(NoiseStyle::Hills)
    }))]
}

/// Ground with roads, two metres between samples like on the island.
fn build(layers: &[Layer], roads: &[Road]) -> Terrain {
    let mut terrain = Terrain::new(&GPU, SIZE, 1025);
    terrain.lay(&Arc::new(Network::new(roads, SIZE)));
    terrain.build(&GPU, layers);
    terrain.heights_now(&GPU);
    terrain
}

fn planned(ground: &HeightField, roads: &[Road], kind: RoadKind, through: &[(f32, f32)]) -> Road {
    let network = Network::new(roads, SIZE);
    let land = Land {
        heights: ground,
        sea: None,
        pools: &[],
        roads: &network,
    };
    let through: Vec<Vec2> = through.iter().map(|&place| place.into()).collect();
    let plan = find(&land, &through, &Wishes::of(kind)).unwrap();
    Road {
        id: Id(roads.len() as u32 + 1),
        ..Road::new(kind, plan.points)
    }
}

/// How far the ground is from the road, at worst, over a part of its width.
fn worst(ground: &HeightField, road: &Road, share: f32) -> f32 {
    let course = road.course();
    let mut worst = 0.0_f32;
    for step in 2..(course.length / 1.7) as usize - 2 {
        let at = course.at(step as f32 * 1.7);
        for across in [-1.0, -0.5, 0.0, 0.5, 1.0] {
            let across: f32 = across * share * 0.5 * road.width;
            let place = at.place + at.right() * across;
            let camber = 0.02 * ((across * across + 0.25).sqrt() - 0.5);
            let off = ground.height(place.x, place.y) - (at.height - camber);
            worst = worst.max(off.abs());
        }
    }
    worst
}

#[test]
fn the_ground_meets_a_road_over_its_whole_width() {
    let before = build(&hills(), &[]).heights().clone();
    let road = planned(
        &before,
        &[],
        RoadKind::Main,
        &[(-700.0, -300.0), (650.0, 420.0)],
    );
    let terrain = build(&hills(), std::slice::from_ref(&road));
    let ground = terrain.heights();
    let off = worst(ground, &road, 1.0);
    assert!(off < 0.06, "the ground is {off} m off");
    // Without a road the natural ground would have been metres off.
    assert!(worst(&before, &road, 1.0) > 1.0);

    // Far from the road nothing has changed, and close to it nothing is torn.
    let network = Network::new(&[road], SIZE);
    let spacing = ground.spacing();
    let mut steepest = 0.0_f32;
    for z in (-900..900).step_by(7) {
        for x in (-900..900).step_by(7) {
            let place = vec2(x as f32, z as f32);
            let near = network.at(place);
            if near.is_none() && network_is_far(&network, place) {
                assert_eq!(
                    ground.height(place.x, place.y),
                    before.height(place.x, place.y)
                );
            }
            let step = ground.height(place.x + spacing, place.y) - ground.height(place.x, place.y);
            steepest = steepest.max((step / spacing).abs());
        }
    }
    assert!(steepest < 2.2, "no cliffs: {steepest}");
}

fn network_is_far(network: &Network, place: Vec2) -> bool {
    let (_, across) = network.ways[0].course.nearest(place).unwrap();
    across.abs() > network.ways[0].half + Network::WIDE_REACH + 46.0
}

#[test]
fn bridges_leave_the_ground_alone() {
    let layers = [Layer::new(LayerKind::Canyon(Canyon {
        start: vec2(0.0, -1200.0),
        end: vec2(0.0, 1200.0),
        width: 160.0,
        depth: 40.0,
        ..Default::default()
    }))];
    let before = build(&layers, &[]).heights().clone();
    let network = Network::default();
    let land = Land {
        heights: &before,
        sea: None,
        pools: &[],
        roads: &network,
    };
    let through = [vec2(-300.0, 0.0), vec2(300.0, 0.0)];
    let plan = direct(&land, &through, &Wishes::of(RoadKind::Main)).unwrap();
    assert_eq!(plan.bridges.len(), 1, "{plan:?}");
    let road = Road {
        id: Id(1),
        ..Road::new(RoadKind::Main, plan.points)
    };
    let ground = build(&layers, std::slice::from_ref(&road));
    let ground = ground.heights();
    let bridge = Network::new(std::slice::from_ref(&road), SIZE).ways[0].bridges[0].clone();
    let (middle, long) = (0.5 * (bridge.start + bridge.end), bridge.end - bridge.start);
    assert!(long > 50.0, "{bridge:?}");
    // At its ends the ground is filled up a little way into the canyon.
    for step in -5..=5 {
        let x = road
            .course()
            .at(middle + step as f32 * 0.045 * long)
            .place
            .x;
        let (now, then) = (ground.height(x, 0.0), before.height(x, 0.0));
        assert!((now - then).abs() < 1e-3, "{x}: {now} was {then}");
    }
    // But the road lies on the ground on both sides.
    for x in [-280.0, -200.0, 200.0, 280.0] {
        let near = Network::new(std::slice::from_ref(&road), SIZE);
        let height = near.at(vec2(x, 0.0)).unwrap().station.height;
        assert!((ground.height(x, 0.0) - height).abs() < 0.05);
    }
}

#[test]
fn a_side_road_meets_the_surface_of_a_steep_one() {
    // The main road climbs, and the lane leaves it at a right angle.
    let slope = [Layer::new(LayerKind::Plateau(Plateau {
        centre: vec2(900.0, 0.0),
        radius: 1800.0,
        height: 130.0,
        edge: 1.0,
        ruggedness: 0.0,
    }))];
    let before = build(&slope, &[]).heights().clone();
    let main = planned(&before, &[], RoadKind::Main, &[(-600.0, 0.0), (500.0, 0.0)]);
    let roads = vec![main];
    let lane = planned(
        &before,
        &roads,
        RoadKind::Lane,
        &[(0.0, 2.0), (40.0, 300.0)],
    );
    let roads = [roads[0].clone(), lane];
    let terrain = build(&slope, &roads);
    let ground = terrain.heights();
    assert!(
        worst(ground, &roads[0], 1.0) < 0.06,
        "the main road is as it was"
    );
    // From the main road into the lane there is no step.
    let course = roads[1].course();
    let mut last = None;
    for step in 0..60 {
        let at = course.at(step as f32 * 0.5);
        let height = ground.height(at.place.x, at.place.y);
        if let Some(last) = last {
            let change: f32 = height - last;
            assert!(change.abs() < 0.09, "{change} m at {}", step as f32 * 0.5);
        }
        last = Some(height);
    }
}

#[test]
fn a_changed_road_is_rebuilt_on_its_own() {
    let before = build(&hills(), &[]).heights().clone();
    let one = planned(
        &before,
        &[],
        RoadKind::Main,
        &[(-700.0, -300.0), (650.0, 420.0)],
    );
    let two = planned(
        &before,
        &[],
        RoadKind::Lane,
        &[(300.0, -500.0), (520.0, -380.0)],
    );
    let two = Road { id: Id(2), ..two };
    let mut moved = two.clone();
    for point in &mut moved.points {
        point.place.x += 9.0;
        point.height += 1.5;
    }

    let mut terrain = build(&hills(), &[one.clone(), two]);
    terrain.lay(&Arc::new(Network::new(&[one.clone(), moved.clone()], SIZE)));
    assert!(!terrain.shows(&hills()));
    assert!(terrain.touch_up(&GPU, &hills()), "a small part is enough");
    let touched = terrain.heights_now(&GPU).heights().to_vec();
    let fresh = build(&hills(), &[one, moved]);
    let fresh = fresh.heights().heights();
    let pairs = touched.iter().zip(fresh);
    let off = pairs.map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(off < 1e-3, "{off} m apart");

    // Without any roads the ground is as it was before them.
    terrain.lay(&Arc::default());
    terrain.build(&GPU, &hills());
    let bare = terrain.heights_now(&GPU).heights();
    assert_eq!(bare, before.heights());
}

#[test]
fn a_waterfall_cuts_a_cliff_with_a_pool() {
    let level = [Layer::new(LayerKind::Plateau(Plateau {
        centre: vec2(0.0, 0.0),
        radius: 1500.0,
        height: 50.0,
        edge: 0.1,
        ruggedness: 0.0,
    }))];
    let fall = Waterfall {
        id: Id(1),
        height: 12.0,
        width: 6.0,
        ..Waterfall::new(vec2(100.0, 50.0), 50.0, 180.0)
    };
    let network = Network::with_water(&[], &[], std::slice::from_ref(&fall), SIZE);
    let mut terrain = Terrain::new(&GPU, SIZE, 1025);
    terrain.lay(&Arc::new(network));
    terrain.build(&GPU, &level);
    let ground = terrain.heights_now(&GPU);
    let at = |along: f32| {
        let place = fall.lip + fall.ahead() * along;
        ground.height(place.x, place.y)
    };
    // Level behind the lip, a cliff in front of it, and a pool deeper than the foot.
    assert!((at(-10.0) - 50.0).abs() < 0.8, "{}", at(-10.0));
    let (pool, _) = fall.pool();
    let floor = ground.height(pool.x, pool.y);
    assert!(floor < 50.0 - 12.0 - 1.0, "{floor}");
    assert!(at(3.0) < 40.0, "{}", at(3.0));
    // Off to the side it is as it was.
    assert!((ground.height(300.0, 50.0) - 50.0).abs() < 0.01);
}
