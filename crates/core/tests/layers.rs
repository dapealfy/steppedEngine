//! Builds real terrain on the GPU and checks the heights that come back.

use std::sync::LazyLock;

use glam::{Vec2, vec2};
use studio_core::*;

static GPU: LazyLock<Gpu> = LazyLock::new(|| Gpu::open().expect("these tests need a GPU"));

const SIZE: f32 = 2048.0;

fn build_at(resolution: u32, layers: &[Layer]) -> HeightField {
    let mut terrain = Terrain::new(&GPU, SIZE, resolution);
    terrain.build(&GPU, layers);
    terrain.heights_now(&GPU).clone()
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

/// Steep enough for walls of rock.
fn cone(centre: Vec2) -> Layer {
    Layer::new(LayerKind::Mountain(Mountain {
        centre,
        radius: 500.0,
        height: 420.0,
        steepness: 0.0,
        ruggedness: 0.0,
    }))
}

/// Walls of rock wherever the ground is as steep as that.
fn cliffs(seed: u32, height: f32) -> Layer {
    Layer {
        seed,
        mask: vec![MaskRule { from: 31.0, to: 90.0, fade: 9.0, ..MaskRule::new(MaskBy::Slope) }],
        ..Layer::new(LayerKind::Cliffs(Cliffs { height, ..Default::default() }))
    }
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
fn a_shape_leaves_the_ground_beyond_its_outline_alone() {
    // A sea floor 50 m down, with shapes whose own heights start at zero.
    let floor = Layer {
        blend: Blend::Level,
        ..Layer::new(LayerKind::Plateau(Plateau {
            radius: 6000.0,
            height: -50.0,
            ruggedness: 0.0,
            ..Default::default()
        }))
    };
    let mesa = LayerKind::Plateau(Plateau {
        radius: 300.0,
        height: 80.0,
        ..Default::default()
    });
    let volcano = mountain(Vec2::ZERO).kind;
    let ridge = LayerKind::Ridge(Ridge {
        start: vec2(-200.0, 0.0),
        end: vec2(200.0, 0.0),
        width: 150.0,
        ..Default::default()
    });
    for kind in [mesa, volcano, ridge] {
        let shape = Layer {
            blend: Blend::Highest,
            ..Layer::new(kind)
        };
        let field = build(&[floor.clone(), shape]);
        assert!(field.height(0.0, 0.0) > 70.0);
        for (x, z) in [(900.0, 0.0), (-900.0, 900.0), (0.0, -700.0)] {
            assert_eq!(field.height(x, z), -50.0, "at {x}, {z}");
        }
    }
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
fn ravines_run_down_a_mountain_and_leave_its_summit_and_its_foot_alone() {
    let centre = vec2(96.0, -64.0);
    let cone = Layer::new(LayerKind::Mountain(Mountain {
        centre,
        radius: 900.0,
        height: 600.0,
        steepness: 0.5,
        ruggedness: 0.0,
    }));
    let ravines = |seed| Layer {
        seed,
        ..Layer::new(LayerKind::Ravines(Ravines {
            centre,
            radius: 600.0,
            count: 8.0,
            depth: 50.0,
            cliffs: 20.0,
            knobs: 4.0,
        }))
    };
    let smooth = build_at(513, std::slice::from_ref(&cone));
    let cut = build_at(513, &[cone.clone(), ravines(1)]);
    let deeper = |field: &HeightField, at: Vec2| smooth.height(at.x, at.y) - field.height(at.x, at.y);
    assert_eq!(deeper(&cut, centre), 0.0, "at the summit");
    for at in [vec2(700.0, 0.0), vec2(0.0, -680.0), vec2(-440.0, 440.0)] {
        assert_eq!(deeper(&cut, centre + at), 0.0, "beyond their reach");
    }
    // Half way down some places lie deep in a ravine, and most stand about as high as before.
    let ring = |field: &HeightField| -> Vec<f32> {
        let places = (0..360).map(|degrees| centre + Vec2::from_angle((degrees as f32).to_radians()) * 320.0);
        places.map(|at| deeper(field, at)).collect()
    };
    let cuts = ring(&cut);
    let deepest = cuts.iter().copied().fold(0.0, f32::max);
    let shallow = cuts.iter().filter(|it| it.abs() < 15.0).count();
    assert!(deepest > 25.0, "the deepest is {deepest} m");
    assert!(shallow > 180, "only {shallow} of 360 places are left");
    // Another seed puts them elsewhere.
    assert_ne!(ring(&build_at(513, &[cone, ravines(2)])), cuts);
}

#[test]
fn cliffs_break_steep_ground_into_walls_and_ledges() {
    let centre = vec2(32.0, -64.0);
    let cone = cone(centre);
    // 2 m from sample to sample, as on the island.
    let spacing = SIZE / 1024.0;
    let smooth = build_at(1025, std::slice::from_ref(&cone));
    let broken = build_at(1025, &[cone.clone(), cliffs(1, 40.0)]);
    let steep = |field: &HeightField, at: Vec2| {
        let rise = |way: Vec2| {
            field.height(at.x + way.x, at.y + way.y) - field.height(at.x - way.x, at.y - way.y)
        };
        (rise(Vec2::X * spacing).hypot(rise(Vec2::Y * spacing)) / (2.0 * spacing)).atan().to_degrees()
    };
    // The shares of the flanks that are walls and ledges.
    let flanks: Vec<Vec2> = (0..20_000)
        .map(|step| centre + Vec2::from_angle(2.4 * step as f32) * 500.0 * (step as f32 / 20_000.0).sqrt())
        .filter(|&at| steep(&smooth, at) > 40.0)
        .collect();
    let share = |field: &HeightField, degrees: &std::ops::Range<f32>| {
        flanks.iter().filter(|&&at| degrees.contains(&steep(field, at))).count() as f32 / flanks.len() as f32
    };
    let (walls, ledges) = (60.0..90.0, 0.0..28.0);
    assert_eq!((share(&smooth, &walls), share(&smooth, &ledges)), (0.0, 0.0));
    let found = (share(&broken, &walls), share(&broken, &ledges));
    assert!(found.0 > 0.15 && found.1 > 0.2, "{found:?}");
    // The mountain is as high as before, and the level ground around it stays level.
    assert_eq!(broken.range(), smooth.range());
    for degrees in 0..360 {
        let at = centre + Vec2::from_angle((degrees as f32).to_radians()) * 540.0;
        assert_eq!(broken.height(at.x, at.y), 0.0, "beyond the foot, at {at}");
    }
    // No needles: once everything is taken away that is less than three samples wide, hardly
    // anything is missing.
    let side = broken.resolution();
    let around = |heights: &[f32], pick: fn(f32, f32) -> f32| -> Vec<f32> {
        let pick_at = |index: usize| {
            let near = |at: usize| at.saturating_sub(1)..=(at + 1).min(side - 1);
            let samples = near(index / side).flat_map(|z| near(index % side).map(move |x| z * side + x));
            samples.map(|at| heights[at]).reduce(pick).unwrap()
        };
        (0..heights.len()).map(pick_at).collect()
    };
    let stands = around(&around(broken.heights(), f32::min), f32::max);
    let missing = broken.heights().iter().zip(&stands).map(|(ground, stands)| ground - stands);
    assert!(missing.fold(0.0, f32::max) < 0.6 * spacing + 0.001);
    // Another seed puts them elsewhere.
    assert!(build_at(1025, &[cone, cliffs(2, 40.0)]).heights() != broken.heights());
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
    assert!(hidden.heights() == build(&[hills()]).heights());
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
    assert!(!terrain.take_heights(&GPU), "the copy has only started");
    // A change while the copy is under way must not be lost.
    terrain.build(&GPU, &[mountain(vec2(304.0, 0.0))]);
    let start = std::time::Instant::now();
    while terrain.heights_pending() {
        terrain.take_heights(&GPU);
        assert!(start.elapsed().as_secs() < 20, "the heights never arrive");
    }
    assert_near(terrain.heights().height(304.0, 0.0), 200.0, 2.0);
    assert!(!terrain.take_heights(&GPU), "nothing new");
}

// Painted ground

/// Lifts or lowers a round spot that follows from `seed`.
fn dab(map: &mut Raster, seed: usize, metres: f32) {
    let side = map.side();
    let [x, z] = [seed * 7919 % side, seed * 104_729 % side];
    let area = Area {
        low: [x.saturating_sub(20), z.saturating_sub(20)],
        high: [(x + 20).min(side), (z + 20).min(side)],
    };
    map.edit(area, |at_x, at_z, old| {
        let distance = (at_x as f32 - x as f32).hypot(at_z as f32 - z as f32);
        old + metres * (1.0 - distance / 20.0).max(0.0)
    });
}

fn sculpting(map: &Raster) -> Layer {
    let map = map.clone().into();
    Layer::new(LayerKind::Sculpt(Sculpt { map }))
}

/// Everything the GPU holds about a terrain: heights, and some mip levels of its surface.
fn contents(terrain: &Terrain) -> Vec<Vec<u8>> {
    let surface = terrain.surface_map();
    let mut maps = vec![read_texture(&GPU, terrain.height_map())];
    for level in [0, 1, 5] {
        let side = surface.width() >> level;
        let copy = GPU.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: surface.format(),
            usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut encoder = GPU.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                mip_level: level,
                ..surface.as_image_copy()
            },
            copy.as_image_copy(),
            copy.size(),
        );
        GPU.queue.submit([encoder.finish()]);
        maps.push(read_texture(&GPU, &copy));
    }
    maps
}

/// What makes brushes fast must not change what they do: rebuilding only the
/// painted part has to give exactly what building everything gives.
#[test]
fn a_rebuilt_part_is_identical_to_a_full_build() {
    const SIDE: u32 = 2049;
    let stack = |map: &Raster, painted: &Raster| {
        let masked = Layer {
            mask: vec![
                MaskRule::new(MaskBy::Slope),
                MaskRule {
                    map: painted.clone().into(),
                    ..MaskRule::new(MaskBy::Painted)
                },
            ],
            ..Layer::new(LayerKind::Noise(Noise {
                height: 40.0,
                size: 90.0,
                ..Noise::new(NoiseStyle::Hills)
            }))
        };
        let smoothing = Layer::new(LayerKind::Smoothing(Smoothing { radius: 9.0 }));
        let terraces = Layer::new(LayerKind::Terraces(Terraces::default()));
        // The first dab of the rounds below lies on the side of this mountain, and walls this high
        // follow from ground that is far away.
        let cone = cone(vec2(-60.0, -170.0));
        vec![hills(), cone, sculpting(map), masked, cliffs(1, 100.0), smoothing, terraces]
    };
    let (mut map, mut painted) = (Raster::new(2049), Raster::new(2049));
    (1..4).for_each(|seed| dab(&mut map, seed, 12.0));
    (4..6).for_each(|seed| dab(&mut painted, seed, 1.0));

    let mut patched = Terrain::new(&GPU, SIZE, SIDE);
    patched.build(&GPU, &stack(&map, &painted));
    patched.heights_now(&GPU);
    let mut whole = Terrain::new(&GPU, SIZE, SIDE);
    let mut more = Raster::new(2049);
    dab(&mut more, 9, 30.0);
    // In open ground, in a corner, on the mask, and then another layer comes and goes.
    for round in 0..5 {
        match round {
            0 => dab(&mut map, 12, -8.0),
            1 => {
                let corner = Area {
                    low: [2030, 0],
                    high: [2049, 30],
                };
                map.edit(corner, |_, _, old| old + 5.0);
            }
            2 => dab(&mut painted, 5, 1.0),
            _ => {}
        }
        let mut layers = stack(&map, &painted);
        if round == 3 {
            layers.push(sculpting(&more));
        }
        assert!(patched.touch_up(&GPU, &layers), "round {round}");
        assert!(patched.shows(&layers));

        whole.build(&GPU, &[]);
        whole.build(&GPU, &layers);
        assert!(contents(&patched) == contents(&whole), "round {round}");

        let (field, expected) = (patched.heights_now(&GPU), whole.heights_now(&GPU));
        assert!(field.heights() == expected.heights(), "round {round}");
        assert_eq!(field.range(), expected.range());
        for tile in 0..128 * 128 {
            let (x, z) = (tile % 128, tile / 128);
            assert_eq!(field.bounds(0, x, z), expected.bounds(0, x, z));
        }
    }
    // A change to anything else needs a full build.
    assert!(!patched.touch_up(&GPU, &[hills()]));
}

#[test]
fn drafts_show_painted_ground_where_it_is() {
    let mut map = Raster::new(2049);
    let area = Area {
        low: [1480, 360],
        high: [1561, 441],
    };
    map.edit(area, |_, _, _| 30.0);
    let layers = [sculpting(&map)];
    for resolution in [2049, 1025, 257] {
        let field = build_at(resolution, &layers);
        assert_eq!(field.height(496.0, -624.0), 30.0);
        assert_eq!(field.height(-496.0, -624.0), 0.0);
    }
}

#[test]
fn more_paint_than_fits_on_one_page_is_still_shown() {
    // 289 tiles, when a page holds 64, and then a version with other tiles.
    let mut terrain = Terrain::new(&GPU, SIZE, 2049);
    for metres in [3.0, 4.0] {
        let mut map = Raster::new(2049);
        let everything = Area {
            low: [0, 0],
            high: [2049, 2049],
        };
        map.edit(everything, |x, z, _| metres + (x / 128 + z / 128) as f32);
        terrain.build(&GPU, &[sculpting(&map)]);
        let field = terrain.heights_now(&GPU);
        for (x, z) in [(-1000.0, -1000.0), (1000.0, -1000.0), (200.0, 900.0)] {
            let tile = |at: f32| ((at + 1024.0) / 128.0).floor();
            assert_eq!(field.height(x, z), metres + tile(x) + tile(z));
        }
    }
}

#[test]
fn a_picture_becomes_ground() {
    // Twice as wide as high, black in the west and white in the east, with a
    // white north-west corner.
    let (width, height) = (200, 100);
    let values = (0..width * height)
        .map(|i| match (i % width, i / width) {
            (x, y) if x < 20 && y < 20 => u16::MAX,
            (x, _) => (x as f32 / 199.0 * 65535.0) as u16,
        })
        .collect();
    let picture = Picture {
        width,
        height,
        values,
    };
    let layer = Layer::new(LayerKind::Heightmap(Heightmap {
        centre: vec2(-200.0, 104.0),
        width: 800.0,
        lowest: -50.0,
        highest: 150.0,
        picture: picture.into(),
    }));
    let field = build(&[layer]);
    assert_near(field.height(-200.0, 104.0), 50.0, 1.0);
    assert_near(field.height(184.0, 104.0), 146.0, 1.0);
    assert_near(field.height(-584.0, -80.0), 150.0, 1.0);
    assert_near(field.height(-584.0, 264.0), -46.0, 1.0);
    for (x, z) in [
        (-640.0, 104.0),
        (240.0, 104.0),
        (-200.0, -136.0),
        (-200.0, 344.0),
    ] {
        assert_eq!(field.height(x, z), 0.0, "outside, at {x}, {z}");
    }
}
