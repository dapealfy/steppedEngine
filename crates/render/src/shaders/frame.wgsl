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
    pad: vec2f,
    cascades: array<Cascade, 4>,
}

@group(0) @binding(0) var<uniform> frame: Frame;

const PI = 3.14159265359;
