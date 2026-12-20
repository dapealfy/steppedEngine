// Measures the finished heightfield for everything that has to know more than
// its height: shading, materials and planting.

@group(0) @binding(0) var heights: texture_2d<f32>;
// Rise per metre to the east and to the south, curvature, and open sky.
@group(0) @binding(1) var measured: texture_storage_2d<rgba16float, write>;
// The part of the map that is measured.
struct Part {
    // Metres between samples.
    spacing: f32,
    origin: vec2u,
}
@group(0) @binding(2) var<uniform> part: Part;

fn height(at: vec2i) -> f32 {
    let last = vec2i(textureDimensions(heights)) - 1;
    return textureLoad(heights, clamp(at, vec2i(0), last), 0).r;
}

fn samples(metres: f32) -> i32 {
    return max(i32(round(metres / part.spacing)), 1);
}

fn rise(at: vec2i, k: i32) -> vec2f {
    let last = vec2i(textureDimensions(heights)) - 1;
    let low = max(at - k, vec2i(0));
    let high = min(at + k, last);
    return vec2f(
        height(vec2i(high.x, at.y)) - height(vec2i(low.x, at.y)),
        height(vec2i(at.x, high.y)) - height(vec2i(at.x, low.y)),
    ) / (vec2f(high - low) * part.spacing);
}

fn curvature(at: vec2i) -> f32 {
    let k = samples(8.0);
    let around = height(at + vec2i(k, 0)) + height(at - vec2i(k, 0))
        + height(at + vec2i(0, k)) + height(at - vec2i(0, k));
    let bulge = height(at) - around * 0.25;
    return clamp(bulge / (f32(k) * part.spacing) * 4.0, -1.0, 1.0);
}

// How much sky is left when the ground around rises above the local slope:
// 1 in the open, less in valleys and at the foot of walls.
fn open_sky(at: vec2i) -> f32 {
    const DIRECTIONS = 8;
    var reaches = array<f32, 6>(3.0, 7.0, 16.0, 36.0, 80.0, 170.0);
    let size = vec2i(textureDimensions(heights));
    let here = height(at);
    let tilt = rise(at, samples(3.0));
    var open = 0.0;
    for (var i = 0; i < DIRECTIONS; i++) {
        let angle = (f32(i) + 0.5) * 6.28318530718 / f32(DIRECTIONS);
        let direction = vec2f(cos(angle), sin(angle));
        var horizon = 0.0;
        for (var j = 0; j < 6; j++) {
            let offset = vec2i(round(direction * max(reaches[j] / part.spacing, 1.0)));
            let there = at + offset;
            if any(there < vec2i(0)) || any(there >= size) {
                break;
            }
            let away = vec2f(offset) * part.spacing;
            let above = height(there) - here - dot(tilt, away);
            horizon = max(horizon, above / length(away));
        }
        // The cosine-weighted share of sky above that horizon.
        open += 1.0 / (1.0 + horizon * horizon);
    }
    return open / f32(DIRECTIONS);
}

@compute @workgroup_size(8, 8)
fn measure(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy + part.origin);
    let last = vec2i(textureDimensions(heights)) - 1;
    if any(at > last) {
        return;
    }
    textureStore(measured, at, vec4f(rise(at, 1), curvature(at), open_sky(at)));
}

// Halves the map for its next mip level.
@group(0) @binding(0) var larger: texture_2d<f32>;

@compute @workgroup_size(8, 8)
fn shrink(@builtin(global_invocation_id) id: vec3u) {
    let last = vec2i(textureDimensions(larger)) - 1;
    let to = id.xy + part.origin;
    let at = vec2i(to) * 2;
    let sum = textureLoad(larger, min(at, last), 0)
        + textureLoad(larger, min(at + vec2i(1, 0), last), 0)
        + textureLoad(larger, min(at + vec2i(0, 1), last), 0)
        + textureLoad(larger, min(at + vec2i(1, 1), last), 0);
    textureStore(measured, to, sum * 0.25);
}
