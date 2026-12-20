//! Builds real terrain on the GPU and checks the heights that come back.

use std::sync::LazyLock;

use glam::{Vec2, vec2};
use studio_core::*;

static GPU: LazyLock<Gpu> = LazyLock::new(|| Gpu::open().expect("these tests need a GPU"));

const SIZE: f32 = 2048.0;

fn build_at(resolution: u32, layers: &[Layer]) -> HeightField {
    let mut terrain = Terrain::new(&GPU, SIZE, resolution);
    terrain.build(&GPU, layers);
    terrain.heights_now(&GPU)
}

/// Samples 8 m apart, which is plenty for shapes hundreds of metres wide.
/// Peaks only show their full height on multiples of 8 m.
fn build(layers: &[Layer]) -> HeightField {
    build_at(257, layers)
}

fn mountain(centre: Vec2) -> Layer {
    Layer::new(LayerKind::Mountain(Mountain {
        centre,
        radius: 300.0,
        height: 200.0,
        steepness: 0.5,
        ruggedness: 0.0,
    }))
}

fn hills() -> Layer {
    Layer::new(LayerKind::Noise(Noise::new(NoiseStyle::Hills)))
}

#[track_caller]
fn assert_near(value: f32, expected: f32, tolerance: f32) {
    assert!(
        (value - expected).abs() <= tolerance,
        "{value} is not within {tolerance} of {expected}"
    );
}

#[test]
fn without_layers_the_ground_is_level() {
    assert_eq!(build(&[]).range(), (0.0, 0.0));
}

#[test]
fn a_mountain_stands_where_it_is_put() {
    // The north-east corner: a mirrored or turned map would put it elsewhere.
    let field = build(&[mountain(vec2(504.0, -600.0))]);
    assert_near(field.height(504.0, -600.0), 200.0, 2.0);
    for (x, z) in [(-504.0, -600.0), (504.0, 600.0), (-600.0, 504.0)] {
        assert_eq!(field.height(x, z), 0.0);
    }
    assert_eq!(field.height(504.0, -280.0), 0.0, "beyond the foot");
}

#[test]
fn noise_fills_its_height_and_follows_its_seed() {
    for style in [NoiseStyle::Hills, NoiseStyle::Ridges] {
        let layer = Layer::new(LayerKind::Noise(Noise {
            size: 300.0,
            ..Noise::new(style)
        }));
        let field = build(std::slice::from_ref(&layer));
        let (low, high) = field.range();
        assert!(low >= 0.0 && high <= 300.0, "{style:?}: {low} to {high}");
        assert!(high - low > 180.0, "{style:?}: only {low} to {high}");

        assert_eq!(
            build(std::slice::from_ref(&layer)).heights(),
            field.heights()
        );
        let reseeded = Layer { seed: 2, ..layer };
        assert_ne!(build(&[reseeded]).heights(), field.heights());
    }
}

#[test]
fn resolution_adds_detail_without_changing_the_terrain() {
    let layers = [hills(), mountain(vec2(200.0, 100.0))];
    let (coarse, fine) = (build_at(257, &layers), build_at(1025, &layers));
    for i in -120..120 {
        // Places that are samples in both.
        let (x, z) = (i as f32 * 8.0, i as f32 * -8.0);
        assert_near(coarse.height(x, z), fine.height(x, z), 0.05);
    }
}

#[test]
fn ridges_canyons_plateaus_and_craters_have_their_form() {
    let ridge = build(&[Layer::new(LayerKind::Ridge(Ridge {
        ruggedness: 0.0,
        ..Default::default()
    }))]);
    for along in [-0.8, 0.0, 0.8] {
        assert_near(ridge.height(500.0 * along, -150.0 * along), 220.0, 4.0);
    }
    assert_eq!(ridge.height(0.0, 500.0), 0.0);

    let canyon = build(&[Layer::new(LayerKind::Canyon(Canyon {
        winding: 0.0,
        ..Default::default()
    }))]);
    assert_near(canyon.height(0.0, 0.0), -140.0, 1.0);
    assert_eq!(canyon.height(0.0, 300.0), 0.0);

    // A plateau levels what is under it, and leaves the rest alone.
    let bare = build(&[hills()]);
    let plateau = build(&[
        hills(),
        Layer::new(LayerKind::Plateau(Plateau {
            ruggedness: 0.0,
            ..Default::default()
        })),
    ]);
    for (x, z) in [(0.0, 0.0), (150.0, -90.0), (-200.0, 40.0)] {
        assert_near(plateau.height(x, z), 180.0, 0.5);
    }
    assert_eq!(plateau.height(600.0, 0.0), bare.height(600.0, 0.0));

    let crater = build(&[Layer::new(LayerKind::Crater(Crater {
        ruggedness: 0.0,
        ..Default::default()
    }))]);
    assert_near(crater.height(0.0, 0.0), -110.0, 1.0);
    assert_near(crater.height(304.0, 0.0), 45.0, 4.0);
    assert_eq!(crater.height(700.0, 0.0), 0.0);
}

#[test]
fn blends_join_layers_as_named() {
    let top = |blend, strength| {
        let second = Layer {
            blend,
            strength,
            kind: LayerKind::Mountain(Mountain {
                radius: 300.0,
                height: 80.0,
                ruggedness: 0.0,
                ..Default::default()
            }),
            ..mountain(Vec2::ZERO)
        };
        build(&[mountain(Vec2::ZERO), second]).height(0.0, 0.0)
    };
    assert_near(top(Blend::Add, 1.0), 280.0, 2.0);
    assert_near(top(Blend::Add, 0.5), 240.0, 2.0);
    assert_near(top(Blend::Highest, 1.0), 200.0, 2.0);
    assert_near(top(Blend::Lowest, 1.0), 80.0, 2.0);
    assert_near(top(Blend::Level, 1.0), 80.0, 2.0);
    assert_near(top(Blend::Level, 0.5), 140.0, 2.0);
}

#[test]
fn masks_limit_where_a_layer_applies() {
    // Raises the ground by 50 m wherever the rule accepts it.
    let raised = |rule: MaskRule| {
        let raise = Layer {
            blend: Blend::Add,
            mask: vec![rule],
            ..Layer::new(LayerKind::Plateau(Plateau {
                radius: 2000.0,
                height: 50.0,
                edge: 0.02,
                ruggedness: 0.0,
                ..Default::default()
            }))
        };
        let before = build(&[mountain(Vec2::ZERO)]);
        let after = build(&[mountain(Vec2::ZERO), raise]);
        move |x: f32, z: f32| after.height(x, z) - before.height(x, z)
    };
    let (summit, side, plain) = ((0.0, 0.0), (144.0, 0.0), (600.0, 0.0));

    let high = raised(MaskRule {
        from: 150.0,
        fade: 5.0,
        ..MaskRule::new(MaskBy::Height)
    });
    assert_near(high(summit.0, summit.1), 50.0, 0.1);
    assert_near(high(plain.0, plain.1), 0.0, 0.1);

    let gentle = raised(MaskRule {
        to: 10.0,
        fade: 5.0,
        ..MaskRule::new(MaskBy::Slope)
    });
    assert_near(gentle(side.0, side.1), 0.0, 0.1);
    assert_near(gentle(plain.0, plain.1), 50.0, 0.1);

    let steep = raised(MaskRule {
        to: 10.0,
        fade: 5.0,
        invert: true,
        ..MaskRule::new(MaskBy::Slope)
    });
    assert_near(steep(side.0, side.1), 50.0, 0.1);
    assert_near(steep(plain.0, plain.1), 0.0, 0.1);

    let crests = raised(MaskRule {
        from: 0.2,
        fade: 0.1,
        ..MaskRule::new(MaskBy::Curvature)
    });
    assert!(crests(summit.0, summit.1) > crests(plain.0, plain.1) + 5.0);

    let patches = raised(MaskRule {
        fade: 0.02,
        ..MaskRule::new(MaskBy::Noise)
    });
    let inside = (0..400)
        .filter(|i| {
            patches(
                (i % 20) as f32 * 50.0 - 500.0,
                (i / 20) as f32 * 50.0 - 500.0,
            ) > 25.0
        })
        .count();
    assert!((100..300).contains(&inside), "{inside} of 400 places");
}

#[test]
fn terraces_gather_heights_on_steps() {
    let terraces = Layer::new(LayerKind::Terraces(Terraces {
        step: 20.0,
        sharpness: 1.0,
        unevenness: 0.0,
    }));
    let on_a_step = |field: &HeightField| {
        let raised: Vec<_> = field.heights().iter().filter(|&&h| h > 10.0).collect();
        let near = |h: f32| (h / 20.0 - (h / 20.0).round()).abs() < 0.05;
        raised.iter().filter(|&&&h| near(h)).count() as f32 / raised.len() as f32
    };
    assert!(on_a_step(&build(&[hills()])) < 0.2);
    assert!(on_a_step(&build(&[hills(), terraces])) > 0.85);
}

#[test]
fn smoothing_removes_small_features_only() {
    let smoothing = Layer::new(LayerKind::Smoothing(Smoothing { radius: 40.0 }));
    let rough = build_at(1025, &[hills()]);
    let smooth = build_at(1025, &[hills(), smoothing]);
    let wrinkles = |field: &HeightField| -> f32 {
        let row = &field.heights()[512 * 1025..][..1025];
        row.windows(3)
            .map(|w| (w[0] - 2.0 * w[1] + w[2]).abs())
            .sum()
    };
    assert!(wrinkles(&smooth) < 0.2 * wrinkles(&rough));
    let mean =
        |field: &HeightField| field.heights().iter().sum::<f32>() / field.heights().len() as f32;
    assert_near(mean(&smooth), mean(&rough), 0.5);
}

#[test]
fn only_changes_that_matter_rebuild_the_terrain() {
    let mut terrain = Terrain::new(&GPU, SIZE, 257);
    let mut layers = vec![hills(), mountain(Vec2::ZERO)];
    assert!(terrain.build(&GPU, &layers));
    layers[1].name = "Renamed".into();
    assert!(!terrain.build(&GPU, &layers));

    layers[1].visible = false;
    assert!(terrain.build(&GPU, &layers));
    let hidden = terrain.heights_now(&GPU);
    assert_eq!(hidden.heights(), build(&[hills()]).heights());
}

#[test]
fn building_in_slices_gives_the_same_terrain() {
    let smoothing = Layer::new(LayerKind::Smoothing(Smoothing { radius: 40.0 }));
    for layers in [
        vec![hills(), smoothing.clone(), mountain(Vec2::ZERO)],
        vec![hills(), mountain(Vec2::ZERO), smoothing.clone(), smoothing],
        Scene::island().layers,
    ] {
        let mut terrain = Terrain::new(&GPU, SIZE, 257);
        // Something else is half done when the real work begins.
        terrain.build_some(&GPU, &[hills(), hills(), hills()], 2);
        let mut slices = 0;
        while !terrain.shows(&layers) {
            assert!(terrain.build_some(&GPU, &layers, 1));
            slices += 1;
        }
        assert!(slices > layers.len());
        assert_eq!(
            terrain.heights_now(&GPU).heights(),
            build(&layers).heights()
        );
    }
}

#[test]
fn an_island_rises_from_the_sea_where_it_is_put() {
    let field = build(&[Layer::new(LayerKind::Island(Island {
        centre: vec2(96.0, -160.0),
        radius: 500.0,
        stretch: 2.0,
        direction: 90.0,
        ruggedness: 0.0,
        ..Default::default()
    }))]);
    assert_near(field.height(96.0, -160.0), 60.0, 0.5);
    // Twice as long from west to east as from north to south.
    let coast = |x: f32, z: f32| field.height(96.0 + x, -160.0 + z);
    assert_near(coast(500.0 * 2_f32.sqrt(), 0.0), 0.0, 0.5);
    assert_near(coast(0.0, 500.0 / 2_f32.sqrt()), 0.0, 0.5);
    assert!(coast(650.0, 0.0) > 0.5 && coast(0.0, 450.0) < -5.0);
    assert_near(field.range().0, -60.0, 0.5);
}

#[test]
fn heights_arrive_without_waiting() {
    let mut terrain = Terrain::new(&GPU, SIZE, 257);
    terrain.build(&GPU, &[mountain(Vec2::ZERO)]);
    assert!(
        terrain.take_heights(&GPU).is_none(),
        "the copy has only started"
    );
    // A change while the copy is under way must not be lost.
    terrain.build(&GPU, &[mountain(vec2(304.0, 0.0))]);
    let mut latest = None;
    for _ in 0..2000 {
        if let Some(field) = terrain.take_heights(&GPU) {
            latest = Some(field);
        }
        std::thread::sleep(std::time::Duration::from_micros(100));
    }
    assert_near(latest.unwrap().height(304.0, 0.0), 200.0, 2.0);
}
