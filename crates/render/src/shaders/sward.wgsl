// How well grass grows at a place. The ground and the blades that stand on it both ask here,
// so that no blade stands on a bare patch, and dry grass grows out of dry ground. Expects
// `patches` of noise.wgsl.

struct Sward {
    // How much of the earth shows, from 0 to 1: where people walk, and where it wore through.
    bare: f32,
    // From 0 for fresh to 1 for straw.
    dry: f32,
    // How long it gets, from 0 where it is mown or trodden to 1 where nobody goes.
    long: f32,
    // Which of its greens it has, from 0 to 1.
    tone: f32,
}

// How much people walk so many metres from a path, a road or a house, from 0 to 1.
fn walked_beside(metres: f32) -> f32 {
    return 1.0 - smoothstep(0.1, 1.7, metres);
}

// How much of the ground between houses feet have packed so hard that nothing grows on it, from 0 to 1. `room` is how
// far the nearest one is. Grass holds out in patches, fewer of them the more of a city it is.
fn packed_between(p: vec2f, room: f32, urban: f32) -> f32 {
    if room > 3.4 {
        return 0.0;
    }
    let fine = patches(p / 0.5 + 3.0);
    let ragged = 0.9 * (patches(p / 2.7 + 11.0) - 0.5) + 0.5 * (fine - 0.5);
    let weeds = smoothstep(0.52, 0.66, 0.6 * patches(p / 1.7 + 23.0) + 0.4 * fine - 0.10 * urban);
    return (1.0 - smoothstep(0.7, 2.4, room + ragged)) * (1.0 - 0.9 * weeds);
}

// `walked` is how much people walk there, and `mown` is 1 on a lawn that somebody looks after.
// Three looks at the noise have to do for all of it: the ground asks for every pixel.
fn sward_at(p: vec2f, walked: f32, mown: f32) -> Sward {
    let broad = patches(p / 29.0 + 4.3);
    let middle = patches(p / 6.3 + 1.7);
    let fine = patches(p / 1.1 + 8.8);
    // Where the sun burns longest it is dry, and in the middle of that it is worn away.
    let dry = smoothstep(0.40, 0.78, 0.52 * broad + 0.28 * middle + 0.20 * fine);
    var bare = smoothstep(0.69, 0.82, 0.30 * broad + 0.38 * middle + 0.32 * fine);
    // People take the same way across until it shows: a strip that winds, in some parts
    // of the land and not in others.
    let off = abs(broad - 0.5 + 0.05 * (middle - 0.5)) + 0.03 * (fine - 0.5);
    let often = smoothstep(-0.1, 0.3, sin(0.031 * p.x + 1.7 * sin(0.023 * p.y))) * mix(0.6, 1.0, mown);
    bare = max(bare, often * (1.0 - smoothstep(0.010, 0.026, off)));
    // Beside paths and houses feet keep it thin, in patches.
    bare = max(bare, walked * smoothstep(0.25, 0.65, 0.5 * (fine + middle) + 0.6 * walked - 0.35));
    // It gets long where it is fresh and nobody goes.
    let wild = (1.0 - mown) * (1.0 - walked) * (1.0 - bare);
    let long = wild * smoothstep(0.40, 0.66, 1.0 - 0.6 * middle - 0.4 * broad);
    return Sward(bare, dry * (1.0 - 0.4 * long), long, 0.55 * middle + 0.45 * fine);
}

// The colour of the grass there. `scan` is that of the picture of a lawn, which has every
// green in it.
fn greens(scan: vec3f, sward: Sward) -> vec3f {
    const LUMA = vec3f(0.2126, 0.7152, 0.0722);
    // From bluish to yellow.
    let green = scan * mix(vec3f(0.80, 0.97, 0.95), vec3f(1.20, 1.06, 0.78), sward.tone);
    // Straw is paler than what still grows. Long grass shades its own roots.
    let straw = dot(green, LUMA) * vec3f(1.95, 1.55, 0.72);
    return mix(green, straw, 0.72 * sward.dry) * (1.0 - 0.3 * sward.long);
}
