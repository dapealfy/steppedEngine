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
fn cloud_cover(p: vec2f) -> f32 {
    let coverage = frame.clouds.x;
    if coverage <= 0.0 {
        return 0.0;
    }
    let drift = p + vec2f(frame.time * 6.0, frame.time * 2.0);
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
    // More of the sky covered means thinner gaps.
    let threshold = mix(0.72, 0.36, coverage);
    return smoothstep(threshold, threshold + 0.16, sum);
}

// The map of their shadows covers a square of so many metres around the middle
// of the world.
fn cloud_map_side() -> f32 {
    return 3.0 * frame.half_size;
}
