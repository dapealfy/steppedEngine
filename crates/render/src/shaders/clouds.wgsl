// Clouds: one layer high above the ground, which drifts with the wind. They
// are drawn in the sky, and their shadows fall on everything.

const CLOUD_BASE = 1500.0;

fn cloud_hash(cell: vec2i) -> f32 {
    var v = bitcast<vec2u>(cell) * 1664525u + 1013904223u;
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v ^= v >> vec2u(16u);
    v.x += v.y * 1664525u;
    return f32(v.x ^ (v.x >> 16u)) / 4294967296.0;
}

fn cloud_noise(p: vec2f) -> f32 {
    let cell = vec2i(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = cloud_hash(cell);
    let b = cloud_hash(cell + vec2i(1, 0));
    let c = cloud_hash(cell + vec2i(0, 1));
    let d = cloud_hash(cell + vec2i(1, 1));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// How thick the clouds are above a place, from 0 to 1.
fn cloud_density(p: vec2f) -> f32 {
    let coverage = frame.clouds.x;
    if coverage <= 0.0 {
        return 0.0;
    }
    let drift = p - frame.gone.zw;
    let warp = vec2f(cloud_noise(drift / 4200.0), cloud_noise(drift / 4200.0 + 31.7)) * 1400.0;
    let q = drift + warp;
    var sum = 0.0;
    var amplitude = 0.5;
    var size = 2600.0;
    for (var i = 0; i < 5; i++) {
        sum += amplitude * cloud_noise(q / size + f32(i) * 17.3);
        amplitude *= 0.5;
        size *= 0.47;
    }
    return sum;
}

// In Play the map covers so many metres instead, for the sky down to the horizon.
const SKY_CLOUD_SIDE = 38000.0;
// How high the tallest clouds of Play reach above their bottoms, in metres.
const CLOUD_TALL = 2300.0;

// Project both the ground and the air onto the same drifting cloud layer.
// Near sunset a ray can leave the map. Fade out there instead of stretching
// the last texel all the way to the horizon.
fn heap_shade(map: texture_2d<f32>, filtering: sampler, world: vec3f) -> f32 {
    let distance = (CLOUD_BASE - world.y) / max(frame.sun.y, 0.02);
    let uv = (world.xz + frame.sun.xz * distance) / SKY_CLOUD_SIDE;
    let edge = 1.0 - smoothstep(0.44, 0.50, max(abs(uv.x), abs(uv.y)));
    let reach = textureSampleLevel(map, filtering, uv + 0.5, 0.0).g;
    return edge * smoothstep(0.0, 0.22, frame.clouds.x) * smoothstep(-0.004, 0.085, reach);
}

fn cloud_opacity(sum: f32) -> f32 {
    let coverage = frame.clouds.x;
    // More of the sky covered means thinner gaps.
    let threshold = mix(0.72, 0.36, coverage);
    return smoothstep(threshold, threshold + 0.16, sum);
}

fn cloud_cover(p: vec2f) -> f32 {
    return cloud_opacity(cloud_density(p));
}

// The map of their shadows covers a square of so many metres around the middle
// of the world.
fn cloud_map_side() -> f32 {
    return 3.0 * frame.half_size;
}

// The picture of all clouds with volume (dome.wgsl) has the sky above the horizon on a
// square: straight up in its middle, and the horizon along its border, with more room
// for what is low, because that is where one looks.

// The brightest that its first channel can hold.
const DOME_BRIGHTEST = 2.2;
const DOME_LOW = 0.72;

fn dome_uv(way: vec3f) -> vec2f {
    let p = way.xz / (abs(way.x) + max(way.y, 0.0) + abs(way.z));
    let q = vec2f(p.x + p.y, p.x - p.y);
    let out = max(max(abs(q.x), abs(q.y)), 1e-5);
    return q * ((1.0 - pow(max(1.0 - out, 0.0), DOME_LOW)) / out) * 0.5 + 0.5;
}

// The other way round.
fn dome_way(uv: vec2f) -> vec3f {
    let bent = uv * 2.0 - 1.0;
    let far = max(max(abs(bent.x), abs(bent.y)), 1e-5);
    let q = bent * ((1.0 - pow(max(1.0 - far, 0.0), 1.0 / DOME_LOW)) / far);
    let p = 0.5 * vec2f(q.x + q.y, q.x - q.y);
    return normalize(vec3f(p.x, max(1.0 - abs(p.x) - abs(p.y), 0.0), p.y));
}
