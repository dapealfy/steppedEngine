// Cheap randomness for shading.

fn hash(cell: vec2i) -> f32 {
    var v = bitcast<vec2u>(cell) * 1664525u + 1013904223u;
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v ^= v >> vec2u(16u);
    v.x += v.y * 1664525u;
    return f32(v.x ^ (v.x >> 16u)) / 4294967296.0;
}

// Random patches from 0 to 1, followed by their rate of change along x and y.
fn patches_and_slope(p: vec2f) -> vec3f {
    let cell = vec2i(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let du = 6.0 * f * (1.0 - f);
    let a = hash(cell);
    let b = hash(cell + vec2i(1, 0));
    let c = hash(cell + vec2i(0, 1));
    let d = hash(cell + vec2i(1, 1));
    let twist = a - b - c + d;
    return vec3f(
        a + (b - a) * u.x + (c - a) * u.y + twist * u.x * u.y,
        du * (vec2f(b - a, c - a) + twist * u.yx),
    );
}

fn patches(p: vec2f) -> f32 {
    return patches_and_slope(p).x;
}
