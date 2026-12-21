// What erosion leaves behind, for materials and plants: how much water runs
// through each place, and how much ground it took away or left there. The maps
// have as many samples as the grid that erosion is worked out on.

struct Grid {
    // Samples of the terrain for each sample of the maps.
    factor: u32,
    pad_a: u32,
    pad_b: u32,
    pad_c: u32,
}

@group(0) @binding(0) var<uniform> grid: Grid;
// The finished terrain.
@group(0) @binding(1) var heights: texture_2d<f32>;
// What erosion changed, and how much ground drains through each sample.
@group(0) @binding(2) var eroded: texture_2d<f32>;
// The ground before erosion.
@group(0) @binding(3) var before: texture_2d<f32>;
// How much of the erosion applies: its strength and its mask.
@group(0) @binding(4) var applied: texture_2d<f32>;
@group(0) @binding(5) var maps: texture_storage_2d<rgba16float, write>;

// The drained area at which water begins to count, and the one of the largest
// streams, in square metres. Water that reaches a closed hollow stays there, so
// streams drain no more than a square kilometre or so; the large rivers of a
// scene are rivers of their own.
const TRICKLE = 500.0;
const RIVER = 1e6;

@compute @workgroup_size(8, 8)
fn gather(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    let side = vec2i(textureDimensions(maps));
    if any(at >= side) {
        return;
    }
    // The finished ground, filtered the way erosion saw the ground below it.
    let f = i32(grid.factor);
    let last = vec2i(textureDimensions(heights)) - 1;
    var total = 0.0;
    var whole = 0.0;
    for (var y = 1 - f; y < f; y++) {
        for (var x = 1 - f; x < f; x++) {
            let weight = f32((f - abs(x)) * (f - abs(y)));
            let there = clamp(at * f + vec2i(x, y), vec2i(0), last);
            total += weight * textureLoad(heights, there, 0).r;
            whole += weight;
        }
    }
    let finished = total / whole;
    let change = textureLoad(eroded, at, 0).xy;
    let strength = textureLoad(applied, at, 0).r;
    let after = textureLoad(before, at, 0).r + change.x * strength;
    // Layers above erosion that reshape the ground wipe out its traces.
    let kept = 1.0 - smoothstep(0.4, 1.5, abs(finished - after));
    let flow = clamp(log2(max(change.y, 1.0) / TRICKLE) / log2(RIVER / TRICKLE), 0.0, 1.0);
    let wear = max(-change.x, 0.0) * strength;
    let sediment = max(change.x, 0.0) * strength;
    textureStore(maps, at, vec4f(flow, wear, sediment, 0.0) * kept);
}

// Halves the maps for their next mip level.
@group(0) @binding(6) var larger: texture_2d<f32>;
@group(0) @binding(7) var smaller: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn halve(@builtin(global_invocation_id) id: vec3u) {
    let to = vec2i(id.xy);
    if any(to >= vec2i(textureDimensions(smaller))) {
        return;
    }
    let last = vec2i(textureDimensions(larger)) - 1;
    let at = to * 2;
    let sum = textureLoad(larger, min(at, last), 0)
        + textureLoad(larger, min(at + vec2i(1, 0), last), 0)
        + textureLoad(larger, min(at + vec2i(0, 1), last), 0)
        + textureLoad(larger, min(at + vec2i(1, 1), last), 0);
    textureStore(smaller, to, sum * 0.25);
}
