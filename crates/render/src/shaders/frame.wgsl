// What every pass knows about the current frame. Matches `FrameUniforms` in frame.rs.

struct Cascade {
    matrix: mat4x4f,
    // Width of one shadow texel, in metres.
    texel: f32,
    // How far ahead of the camera the next cascade takes over.
    end: f32,
    pad: vec2f,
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
    // Points at the sun.
    sun: vec3f,
    // How far from the camera the finest level of detail is used, in metres.
    reach: f32,
    // Height of the sea, far below everything if there is none.
    sea: f32,
    // 1 where snow can lie, 0 where it is too warm.
    snow: f32,
    // 1 with haze over distance, 0 for maps.
    haze: f32,
    // Seconds, for whatever moves in the wind.
    time: f32,
    // Where a brush points: its place, its radius, and where it begins to fade.
    brush: vec4f,
    cascades: array<Cascade, 4>,
    // How much of the sky clouds cover, from 0 to 1. The others are unused.
    clouds: vec4f,
}

@group(0) @binding(0) var<uniform> frame: Frame;

const PI = 3.14159265359;

// Draws the rim of the brush over a finished colour, and a fainter line where
// it begins to fade.
fn with_brush(colour: vec3f, p: vec2f) -> vec3f {
    let distance = length(p - frame.brush.xy);
    let pixel = fwidth(distance);
    let lines = 1.0 - smoothstep(vec2f(pixel), vec2f(2.0 * pixel), abs(distance - frame.brush.zw));
    let shown = max(lines.x, 0.45 * lines.y) * step(0.001, frame.brush.z);
    return mix(colour, vec3f(1.6, 1.7, 1.5), shown);
}
