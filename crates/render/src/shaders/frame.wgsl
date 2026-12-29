// What every pass knows about the current frame. Matches `FrameUniforms` in frame.rs.

struct Cascade {
    matrix: mat4x4f,
    // Width of one shadow texel, in metres.
    texel: f32,
    // How far ahead of the camera the next cascade takes over.
    end: f32,
    // 1 for the last one that is used. See `map_of` in light.wgsl.
    last: f32,
    pad: f32,
}

struct Frame {
    view_projection: mat4x4f,
    eye: vec3f,
    half_size: f32,
    // The image plane one metre ahead: `right` and `up` reach from its centre to its edges.
    right: vec3f,
    // Metres between height samples.
    spacing: f32,
    up: vec3f,
    // Where the walls around the world end.
    floor: f32,
    forward: vec3f,
    grid: f32,
    // Points at what throws the shadows: the sun, or at night the moon.
    sun: vec3f,
    // How far from the camera the finest level of detail is used, in metres.
    reach: f32,
    // Height of the sea, far below everything if there is none.
    sea: f32,
    // 1 where snow can lie, 0 where it is too warm.
    snow: f32,
    // 1 with haze over distance, 0 for maps.
    haze: f32,
    // Seconds, for whatever moves by itself.
    time: f32,
    // Where a brush points: its place, its radius, and where it begins to fade.
    brush: vec4f,
    cascades: array<Cascade, 6>,
    // Cloud cover, skyEngine enabled, near plane in metres, number of the frame.
    clouds: vec4f,
    // Overcast, rainfall, road wetness, rainfall at the camera.
    weather: vec4f,
    // For each of the two pictures of all clouds: the place from which they look like
    // that now, and how much of it is shown. See dome.wgsl.
    domes: array<vec4f, 2>,
    // 1 for a picture that stands on its own, how wide it is for its height, 1 inside of
    // the night club, and how much the lamps around outshine the stars, from 0 to 1.
    lens: vec4f,
    // Where the sun is, even below the horizon, and how far night has fallen, from 0 to 1.
    // See heavens.rs.
    day: vec4f,
    // Where the moon is, and how much of its light there is, from 0 to 1.
    moon: vec4f,
    // From 0 to 1: how bright windows and signs are, how many of the lamps in the streets
    // burn, how many people have gone to bed, and whether the sun is about to rise.
    lamps: vec4f,
    // The bank between rice fields that one can walk on: where it begins and where it ends,
    // or nothing but zeros.
    bank: vec4f,
    // The tail above the doors of Merak: the middle of it, and how much of it is lit.
    tail: vec4f,
    // The hinge of the kitchen door behind Merak: where it is on the plan, and the sine and
    // the cosine of how far the door has turned.
    hinge: vec4f,
    // By how many stops a film makes the picture brighter than usual, how much of what the
    // glass of cars mirrors its filter takes away, how many times brighter those stops
    // make it, and how much of its colours it has lost, up to 1, or how red it is, up to 2.
    film: vec4f,
    // The wind: which way it blows, east and south, how many metres a second, and how many
    // seconds have passed since the frame before. Whoever wants to know how it is at a place asks
    // wind.wgsl.
    wind: vec4f,
    // How far its gusts have come, east and south, and how far the clouds have.
    gone: vec4f,
}

@group(0) @binding(0) var<uniform> frame: Frame;

fn sky_engine() -> bool { return frame.clouds.y > 0.5; }

const PI = 3.14159265359;

// How bright windows, signs and lamps are: from 0 by day to 1 from sunset on.
fn dusk_now() -> f32 { return frame.lamps.x; }

// How brightly a street lamp burns, from 0 to 1. As the sun goes down they come on one after
// the other, the one with 0 first, and flicker before they do. Matches `burning` in lamps.rs.
fn street_lamp(starts: f32) -> f32 {
    let on = clamp((frame.lamps.y - 0.94 * starts) / 0.06, 0.0, 1.0);
    return select(on, 0.2 * on, on < 0.7 && fract(on * 7.0) < 0.5);
}

// Half the width of the sun's disc as the sky shows it, in radians: about twice what it is, as
// in most films and games.
const SUN_SHOWN = 0.0087;

// How far the sun is down: from 0 two degrees above the horizon to 1 one degree below it.
fn evening() -> f32 { return 1.0 - smoothstep(-0.0175, 0.0349, frame.day.y); }

// The part of daylight that still has a direction. Leave twilight, lamps and
// the diffuse light of a rain front to their own exposure and colour.
fn clear_day() -> f32 {
    return smoothstep(0.0, 0.085, frame.day.y) * (1.0 - smoothstep(0.0, 0.86, frame.weather.x));
}

fn low_sun() -> f32 {
    return 1.0 - smoothstep(0.12, 0.48, frame.day.y);
}

// Draws the rim of the brush over a finished colour, and a fainter line where
// it begins to fade. `wide` is how far a pixel reaches there.
fn with_brush(colour: vec3f, p: vec2f, wide: vec2f) -> vec3f {
    let off = p - frame.brush.xy;
    let distance = length(off);
    let pixel = dot(abs(off), wide) / max(distance, 1e-3);
    let lines = 1.0 - smoothstep(vec2f(pixel), vec2f(2.0 * pixel), abs(distance - frame.brush.zw));
    let shown = max(lines.x, 0.45 * lines.y) * step(0.001, frame.brush.z);
    return mix(colour, vec3f(1.6, 1.7, 1.5), shown);
}
