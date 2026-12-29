// Pictures that are made once, when the studio starts, and repeat. Foam: walls between
// large bubbles, walls between small ones, soft patches, and single drops. Falling water:
// how thick it is, fine threads, and how much its thickness grows to the right.

@group(0) @binding(0) var made: texture_storage_2d_array<rgba8unorm, write>;
@group(0) @binding(1) var finer: texture_2d_array<f32>;

fn dice(cell: vec2i, across: i32, salt: u32) -> vec3f {
    let at = (cell % across + across) % across;
    var v = vec3u(vec2u(at), salt) * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v ^= v >> vec3u(16u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return vec3f(v >> vec3u(8u)) / 16777216.0;
}

fn soft(p: vec2f, across: i32, salt: u32) -> f32 {
    let q = p * f32(across);
    let cell = vec2i(floor(q));
    let f = fract(q);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let north = mix(dice(cell, across, salt).x, dice(cell + vec2i(1, 0), across, salt).x, u.x);
    let south = mix(dice(cell + vec2i(0, 1), across, salt).x, dice(cell + vec2i(1, 1), across, salt).x, u.x);
    return mix(north, south, u.y);
}

// How close a place is to the wall between two bubbles, from 0 to 1, and how
// far it is from the middle of its own.
fn walls(p: vec2f, across: i32, salt: u32) -> vec2f {
    let q = p * f32(across);
    let cell = vec2i(floor(q));
    let f = q - vec2f(cell);
    var first = 9.0;
    var second = 9.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let there = vec2i(x, y);
            let lot = dice(cell + there, across, salt);
            let away = distance(f, vec2f(there) + 0.5 + 0.86 * (lot.xy - 0.5)) + 0.22 * lot.z;
            if away < first {
                second = first;
                first = away;
            } else if away < second {
                second = away;
            }
        }
    }
    return vec2f(1.0 - clamp((second - first) / 0.72, 0.0, 1.0), first);
}

@compute @workgroup_size(8, 8)
fn paint(@builtin(global_invocation_id) id: vec3u) {
    let p = (vec2f(id.xy) + 0.5) / vec2f(textureDimensions(made));
    // Water draws the bubbles out into threads.
    let bend = vec2f(soft(p, 5, 1u), soft(p, 5, 2u)) - 0.5 + 0.5 * (vec2f(soft(p, 13, 3u), soft(p, 13, 4u)) - 0.5);
    let q = p + 0.11 * bend;
    let large = walls(q, 6, 5u).x;
    let middle = walls(q, 14, 6u).x;
    let small = walls(q + 0.02 * bend, 33, 7u).x;
    let tiny = walls(p, 83, 8u);
    let cloud = 0.5 * soft(p, 4, 9u) + 0.3 * soft(p, 9, 10u) + 0.2 * soft(p, 21, 11u);
    // Thick where walls of several sizes meet, and torn open in patches.
    let net = 0.44 * large * large + 0.30 * middle * middle + 0.16 * small + 0.10 * tiny.x;
    let lace = clamp(net * (0.55 + 1.05 * cloud) * 1.35, 0.0, 1.0);
    let bubbles = clamp(0.55 * small + 0.45 * tiny.x, 0.0, 1.0);
    let drops = 1.0 - smoothstep(0.10, 0.24, tiny.y);
    textureStore(made, id.xy, 0, vec4f(lace, bubbles, cloud, drops));

    const STEP = 0.006;
    let here = thickness(p);
    let threads = 0.6 * drawn_out(p, vec2i(58, 5), 40u) + 0.4 * drawn_out(p, vec2i(131, 9), 41u);
    let grows = (thickness(p + vec2f(STEP, 0.0)) - thickness(p - vec2f(STEP, 0.0))) * 1.6;
    textureStore(made, id.xy, 1, vec4f(here, threads, clamp(0.5 + grows, 0.0, 1.0), cloud));
}

// Falling water. Its picture is as wide as eight metres of a waterfall, and as
// high as it falls in a second and a half. Down is where it falls to.

fn lot_of(cell: vec2i, across: vec2i, salt: u32) -> vec3f {
    let at = ((cell % across) + across) % across;
    return dice(at, 1 << 20u, salt);
}

fn drawn_out(p: vec2f, across: vec2i, salt: u32) -> f32 {
    let q = p * vec2f(across);
    let cell = vec2i(floor(q));
    let f = fract(q);
    let u = f * f * (3.0 - 2.0 * f);
    let north = mix(lot_of(cell, across, salt).x, lot_of(cell + vec2i(1, 0), across, salt).x, u.x);
    let south = mix(lot_of(cell + vec2i(0, 1), across, salt).x, lot_of(cell + vec2i(1, 1), across, salt).x, u.x);
    return mix(north, south, u.y);
}

// Water falls in lumps like comets: a round head, and a tail above it that the
// air tears off.
fn comets(p: vec2f, across: vec2i, long: f32, salt: u32) -> f32 {
    let q = p * vec2f(across);
    let cell = vec2i(floor(q));
    let f = q - vec2f(cell);
    var most = 0.0;
    for (var y = -1; y <= 2; y++) {
        for (var x = -1; x <= 1; x++) {
            let lot = lot_of(cell + vec2i(x, y), across, salt);
            let away = f - vec2f(f32(x) + 0.5 + 0.9 * (lot.x - 0.5), f32(y) + lot.y);
            let up = -away.y / (long * (0.55 + 0.45 * lot.z));
            if up > 1.0 || up < -0.12 {
                continue;
            }
            let wide = (0.34 + 0.34 * lot.z) * mix(1.0, 0.30, clamp(up, 0.0, 1.0));
            let head = smoothstep(-0.12, 0.05, up - 0.16 * (away.x * away.x) / (wide * wide));
            let side = 1.0 - smoothstep(0.25 * wide, wide, abs(away.x));
            most = max(most, head * side * pow(1.0 - max(up, 0.0), 0.7) * (0.55 + 0.45 * lot.z));
        }
    }
    return most;
}

fn thickness(p: vec2f) -> f32 {
    let bend = vec2f(0.030 * (drawn_out(p, vec2i(7, 6), 30u) - 0.5) + 0.012 * (drawn_out(p, vec2i(19, 15), 31u) - 0.5), 0.0);
    let q = p + bend;
    let broad = drawn_out(q, vec2i(6, 2), 32u);
    return clamp(0.26 * broad + 0.40 * comets(q, vec2i(9, 4), 1.9, 33u) + 0.26 * comets(q, vec2i(23, 9), 1.8, 34u)
        + 0.16 * comets(q, vec2i(57, 21), 1.7, 35u), 0.0, 1.0);
}

@compute @workgroup_size(8, 8)
fn halve(@builtin(global_invocation_id) id: vec3u) {
    for (var layer = 0; layer < 2; layer++) {
        var sum = vec4f(0.0);
        for (var i = 0u; i < 4u; i++) {
            sum += textureLoad(finer, id.xy * 2u + vec2u(i & 1u, i >> 1u), layer, 0);
        }
        textureStore(made, id.xy, layer, 0.25 * sum);
    }
}
