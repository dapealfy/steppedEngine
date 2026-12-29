//! The example island has to stay what it is for: a small Bali for a game.

use std::sync::LazyLock;

use glam::{Vec2, vec2};
use studio_core::*;

static ISLAND: LazyLock<(Scene, HeightField)> = LazyLock::new(|| {
    let gpu = Gpu::open().expect("these tests need a GPU");
    let scene = Scene::island();
    let mut terrain = Terrain::new(&gpu, scene.size, 1025);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    let heights = terrain.heights_now(&gpu).clone();
    (scene, heights)
});

/// The same island before ravines were cut into its mountains and their slopes broke into cliffs.
static SMOOTH: LazyLock<HeightField> = LazyLock::new(|| {
    let gpu = Gpu::open().expect("these tests need a GPU");
    let scene = Scene::island();
    let kept = |layer: &&Layer| !matches!(layer.kind, LayerKind::Ravines(_) | LayerKind::Cliffs(_));
    let layers: Vec<Layer> = scene.layers.iter().filter(kept).cloned().collect();
    let mut terrain = Terrain::new(&gpu, scene.size, 1025);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &layers);
    terrain.heights_now(&gpu).clone()
});

/// Connected areas of samples that `belongs` picks, the largest first. Each is
/// given as its size in square kilometres and its middle.
fn areas(ground: &HeightField, belongs: impl Fn(usize, usize) -> bool) -> Vec<(f32, Vec2)> {
    let side = ground.resolution();
    let place = |i: usize| {
        vec2((i % side) as f32, (i / side) as f32) * ground.spacing() - 0.5 * ground.size()
    };
    let mut open: Vec<bool> = (0..side * side)
        .map(|i| belongs(i % side, i / side))
        .collect();
    let mut found = Vec::new();
    for start in 0..open.len() {
        if !std::mem::take(&mut open[start]) {
            continue;
        }
        let (mut queue, mut count, mut sum) = (vec![start], 0, Vec2::ZERO);
        while let Some(at) = queue.pop() {
            count += 1;
            sum += place(at);
            let (x, z) = (at % side, at / side);
            let next = [
                (x > 0).then(|| at - 1),
                (x + 1 < side).then(|| at + 1),
                (z > 0).then(|| at - side),
                (z + 1 < side).then(|| at + side),
            ];
            for next in next.into_iter().flatten() {
                if std::mem::take(&mut open[next]) {
                    queue.push(next);
                }
            }
        }
        let extent = count as f32 * (ground.spacing() / 1000.0).powi(2);
        found.push((extent, sum / count as f32));
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found
}

#[test]
fn small_islands_lie_around_the_main_one() {
    let (_, ground) = &*ISLAND;
    let side = ground.resolution();
    let land = areas(ground, |x, z| ground.heights()[z * side + x] > 0.0);
    let large: Vec<_> = land.iter().filter(|(extent, _)| *extent > 0.04).collect();
    assert!(large.len() >= 6, "only {large:?}");
    assert!(large[0].0 > 14.0 && large[1].0 < 2.0, "{large:?}");
}

/// How wide the land around a place is, from its western to its eastern coast.
fn width_at(ground: &HeightField, x: f32, z: f32) -> f32 {
    let coast = |direction: f32| {
        let steps = (0..).map(|step| step as f32 * 4.0);
        let mut dry = steps.take_while(|step| ground.height(x + direction * step, z) > 0.0);
        dry.by_ref().last().unwrap_or(0.0)
    };
    coast(-1.0) + coast(1.0)
}

/// Land laid straight across two coasts meets them in square corners.
#[test]
fn the_neck_widens_into_the_land_on_both_sides() {
    let (_, ground) = &*ISLAND;
    let width = |z: i32| width_at(ground, -330.0, z as f32);
    let narrowest = (1720..=2200)
        .step_by(20)
        .map(width)
        .fold(f32::MAX, f32::min);
    let (north, south) = (width(1720), width(2200));
    println!("{north} m in the north, {narrowest} m at least, {south} m in the south");
    assert!((350.0..650.0).contains(&narrowest));
    assert!(north > 1.2 * narrowest && south > 1.5 * narrowest);
}

#[test]
fn there_is_flat_land_for_towns() {
    let (_, ground) = &*ISLAND;
    let side = ground.resolution();
    let flat = |x: usize, z: usize| {
        if x == 0 || z == 0 || x == side - 1 || z == side - 1 {
            return false;
        }
        let at = |x: usize, z: usize| ground.heights()[z * side + x];
        let across = at(x + 1, z) - at(x - 1, z);
        let down = at(x, z + 1) - at(x, z - 1);
        let rise = across.hypot(down) / (2.0 * ground.spacing());
        at(x, z) > 2.0 && rise.atan().to_degrees() < 4.0
    };
    // The lowland in the south, for the largest city, and a strip in the north.
    let southern = areas(ground, |x, z| z > side / 2 && flat(x, z));
    let northern = areas(ground, |x, z| z < side * 3 / 10 && flat(x, z));
    println!("south {:?}, north {:?}", southern[0], northern[0]);
    assert!(southern[0].0 > 4.0, "{:?}", southern[0]);
    assert!(northern[0].0 > 0.8, "{:?}", northern[0]);
}

#[test]
fn a_lake_lies_beside_the_volcano() {
    let (scene, ground) = &*ISLAND;
    let pool = scene.lakes[0].fill(ground, scene.sea).unwrap();
    assert!(pool.surface < pool.brim, "it does not run over");
    assert!(pool.extent > 250_000.0, "{} square metres", pool.extent);
    assert!(pool.depth > 20.0);
    let volcano = scene.layers.iter().find(|layer| layer.name == "Volcano");
    let centre = volcano.unwrap().clone().kind.points()[0].1.to_owned();
    assert!(centre.distance(scene.lakes[0].place) < 1200.0);
}

#[test]
fn ravines_cut_the_mountains_and_spare_what_is_built() {
    let (scene, ground) = &*ISLAND;
    let cut = |place: Vec2| SMOOTH.height(place.x, place.y) - ground.height(place.x, place.y);
    // All the way round each summit, some way down, at least one is deep.
    let mountains = scene.layers.iter().filter_map(|layer| match &layer.kind {
        LayerKind::Ravines(ravines) => Some(ravines),
        _ => None,
    });
    let mut count = 0;
    for ravines in mountains {
        let ring = (0..180).map(|step| {
            let angle = (2.0 * step as f32).to_radians();
            ravines.centre + Vec2::from_angle(angle) * 0.38 * ravines.radius
        });
        let deepest = ring.map(cut).fold(0.0, f32::max);
        assert!(deepest > 0.4 * ravines.depth, "only {deepest} m around {}", ravines.centre);
        count += 1;
    }
    assert_eq!(count, 4);

    // Whether the sample next to a place has moved. The curve between them looks further around.
    let moved = |at: Vec2| {
        let last = Vec2::splat(ground.resolution() as f32 - 1.0);
        let sample = ((at + 0.5 * ground.size()) / ground.spacing()).round().clamp(Vec2::ZERO, last);
        let index = sample.y as usize * ground.resolution() + sample.x as usize;
        SMOOTH.heights()[index] != ground.heights()[index]
    };
    // Nothing moves along roads and rivers, nor some way beside them: cliffs keep 26 m away.
    let roads = scene.roads.iter().flat_map(|road| road.points.iter().map(|it| it.place));
    let rivers = scene.rivers.iter().flat_map(|river| river.points.iter().map(|it| it.place));
    for place in roads.chain(rivers) {
        for beside in [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            let at = place + 18.0 * beside;
            assert!(!moved(at), "at {at}");
        }
    }
    // Nor in towns, below buildings and in the lake.
    let spread = |centre: Vec2, radius: f32| {
        (0..60).map(move |step| {
            let share = (step as f32 / 59.0).sqrt();
            centre + Vec2::from_angle(2.4 * step as f32) * radius * share
        })
    };
    let towns = scene.towns.iter().flat_map(|town| spread(town.centre, town.radius - 10.0));
    let buildings = scene.buildings.iter().map(|it| it.place);
    let lake = spread(scene.lakes[0].place, 300.0);
    for at in towns.chain(buildings).chain(lake) {
        assert!(!moved(at), "at {at}");
    }
}
