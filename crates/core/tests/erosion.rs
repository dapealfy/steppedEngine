//! Erodes real terrain on the GPU and checks what comes back.

use std::sync::LazyLock;

use glam::vec2;
use studio_core::*;

static GPU: LazyLock<Gpu> = LazyLock::new(|| Gpu::open().expect("these tests need a GPU"));

const SIZE: f32 = 2048.0;
/// Erosion works on a grid of 257 samples a side, 8 m apart.
const RESOLUTION: u32 = 1025;

fn mountain() -> Layer {
    Layer::new(LayerKind::Mountain(Mountain {
        centre: vec2(0.0, 0.0),
        radius: 800.0,
        height: 420.0,
        steepness: 0.6,
        ruggedness: 0.5,
    }))
}

fn erosion() -> Layer {
    Layer::new(LayerKind::Erosion(Erosion {
        amount: 1.0,
        ..Default::default()
    }))
}

fn terrain(layers: &[Layer]) -> Terrain {
    let mut terrain = Terrain::new(&GPU, SIZE, RESOLUTION);
    terrain.build(&GPU, layers);
    terrain.heights_now(&GPU);
    terrain
}

fn heights(layers: &[Layer]) -> HeightField {
    terrain(layers).heights().clone()
}

/// How much lower and how much higher the ground is at most, on a grid 8 m apart.
fn changes(before: &HeightField, after: &HeightField) -> (f32, f32) {
    let mut lowest = 0.0_f32;
    let mut highest = 0.0_f32;
    for row in 0..256 {
        for column in 0..256 {
            let (x, z) = (column as f32 * 8.0 - 1020.0, row as f32 * 8.0 - 1020.0);
            let change = after.height(x, z) - before.height(x, z);
            lowest = lowest.min(change);
            highest = highest.max(change);
        }
    }
    (lowest, highest)
}

/// Flow, wear and sediment, the largest of each over the whole map.
fn largest_traces(terrain: &Terrain) -> [f32; 3] {
    let bytes = read_texture(&GPU, terrain.erosion_maps());
    let mut largest = [0.0_f32; 3];
    for texel in bytes.chunks_exact(8) {
        for (channel, most) in largest.iter_mut().enumerate() {
            let at = channel * 2;
            *most = most.max(half_to_float(u16::from_le_bytes([texel[at], texel[at + 1]])));
        }
    }
    largest
}

#[test]
fn streams_carve_valleys_and_the_summit_stays() {
    let before = heights(&[mountain()]);
    let after = heights(&[mountain(), erosion()]);
    let (lowest, highest) = changes(&before, &after);
    assert!(lowest < -3.0, "nothing was carved: {lowest} m at most");
    assert!(highest > 0.3, "nothing settled: {highest} m at most");
    let summit = (before.height(0.0, 0.0), after.height(0.0, 0.0));
    assert!(
        (summit.0 - summit.1).abs() < 8.0,
        "the summit went from {} m to {} m",
        summit.0,
        summit.1
    );
}

#[test]
fn erosion_comes_out_the_same_every_time() {
    let layers = [mountain(), erosion()];
    let (once, again) = (heights(&layers), heights(&layers));
    assert!(once.heights() == again.heights());
}

#[test]
fn a_mask_keeps_erosion_out() {
    let mut masked = erosion();
    masked.mask = vec![MaskRule {
        from: -100.0,
        to: 150.0,
        fade: 10.0,
        ..MaskRule::new(MaskBy::Height)
    }];
    let before = heights(&[mountain()]);
    let after = heights(&[mountain(), masked]);
    for row in 0..128 {
        for column in 0..128 {
            let (x, z) = (column as f32 * 16.0 - 1016.0, row as f32 * 16.0 - 1016.0);
            if before.height(x, z) > 170.0 {
                let change = after.height(x, z) - before.height(x, z);
                assert!(change.abs() < 0.01, "{change} m at ({x}, {z})");
            }
        }
    }
}

/// Builds the way the window does, a step at a time, and notes how far the
/// erosion that the terrain waits for has got after each step.
fn progress_while_building(terrain: &mut Terrain, layers: &[Layer]) -> Vec<f32> {
    let mut seen = Vec::new();
    while terrain.build_some(&GPU, layers, 1) {
        seen.extend(terrain.eroding());
    }
    seen
}

#[test]
fn changes_above_erosion_keep_it_and_changes_below_wear_again() {
    let hills = Layer::new(LayerKind::Noise(Noise {
        height: 6.0,
        ..Noise::new(NoiseStyle::Hills)
    }));
    let mut layers = vec![mountain(), erosion()];
    let mut terrain = terrain(&layers);

    layers.push(hills);
    let seen = progress_while_building(&mut terrain, &layers);
    assert!(
        seen.iter().all(|&done| done == 1.0),
        "it eroded again: {seen:?}"
    );

    let LayerKind::Mountain(shape) = &mut layers[0].kind else {
        unreachable!()
    };
    shape.height = 380.0;
    let seen = progress_while_building(&mut terrain, &layers);
    assert!(
        seen.iter().any(|&done| done < 1.0),
        "it did not erode again: {seen:?}"
    );
}

#[test]
fn erosion_leaves_flow_wear_and_sediment() {
    let [flow, wear, sediment] = largest_traces(&terrain(&[mountain(), erosion()]));
    assert!(flow > 0.3, "the largest flow is {flow}");
    assert!(wear > 2.0, "the deepest wear is {wear} m");
    assert!(sediment > 0.2, "the most sediment is {sediment} m");

    let without = largest_traces(&terrain(&[mountain()]));
    assert_eq!(without, [0.0; 3]);
}
