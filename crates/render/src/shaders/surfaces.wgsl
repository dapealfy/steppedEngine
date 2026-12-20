// What the ground is made of. The textures are scans that studio-assets has
// prepared. Without them, every material shows its average colour.

// Numbers match MATERIALS in ground.rs of studio-assets.
const SAND = 0u;
const GRASS = 1u;
const LITTER = 2u;
const SOIL = 3u;
const ROCK = 4u;
const MOSSY = 5u;
const SCREE = 6u;
const PEBBLES = 7u;
const SNOW = 8u;
const KINDS = 9u;

struct Material {
    // Its average, in linear light.
    colour: vec3f,
    roughness: f32,
    // The scan for up close: its layer, and how many metres it covers. Then the
    // same for the one that is used further away.
    scans: vec4f,
}

@group(1) @binding(3) var scan_colours: texture_2d_array<f32>;
@group(1) @binding(4) var scan_normals: texture_2d_array<f32>;
@group(1) @binding(5) var scan_sampler: sampler;
@group(1) @binding(6) var<uniform> materials: array<Material, KINDS>;

// One spot of a material: its colour, its height from 0 to 1, and how it leans
// to the right and to the top of the picture.
struct Grain {
    colour: vec3f,
    height: f32,
    lean: vec2f,
}

// A place on a flat piece of ground in metres, and how far it is from there to
// the next pixel of the screen on the right and below.
struct Spot {
    p: vec2f,
    dx: vec2f,
    dy: vec2f,
}

fn between(a: Grain, b: Grain, t: f32) -> Grain {
    return Grain(mix(a.colour, b.colour, t), mix(a.height, b.height, t), mix(a.lean, b.lean, t));
}

// A texture without repeats: copies of it, each shifted at random, take turns
// on the corners of a grid of triangles ("Procedural Stochastic Textures by
// Tiling and Blending", Deliot and Heitz, 2019).
fn scattered(layer: f32, metres: f32, at: Spot) -> Grain {
    let uv = at.p / metres;
    let dx = at.dx / metres;
    let dy = at.dy / metres;
    let skewed = vec2f(uv.x - 0.57735 * uv.y, 1.1547 * uv.y) * 1.4;
    let cell = vec2i(floor(skewed));
    let f = fract(skewed);
    let rest = 1.0 - f.x - f.y;
    var corners = array<vec2i, 3>(cell, cell + vec2i(0, 1), cell + vec2i(1, 0));
    var weights = vec3f(rest, f.y, f.x);
    if rest < 0.0 {
        corners = array<vec2i, 3>(cell + vec2i(1, 1), cell + vec2i(1, 0), cell + vec2i(0, 1));
        weights = vec3f(-rest, 1.0 - f.y, 1.0 - f.x);
    }
    // Short transitions keep the contrast. What hardly counts is not looked up.
    weights = pow(weights, vec3f(5.0));
    weights = max(weights / (weights.x + weights.y + weights.z) - 0.12, vec3f(0.0));
    weights /= weights.x + weights.y + weights.z;

    var sum = Grain(vec3f(0.0), 0.0, vec2f(0.0));
    for (var i = 0; i < 3; i++) {
        let weight = weights[i];
        if weight > 0.0 {
            let there = uv + vec2f(hash(corners[i]), hash(corners[i] + 77));
            let colour = textureSampleGrad(scan_colours, scan_sampler, there, u32(layer), dx, dy);
            let normal = textureSampleGrad(scan_normals, scan_sampler, there, u32(layer), dx, dy);
            sum.colour += weight * colour.rgb;
            sum.height += weight * colour.a;
            sum.lean += weight * (normal.xy * 2.0 - 1.0);
        }
    }
    return sum;
}

// A material as it looks from so many metres away.
fn grain(kind: u32, at: Spot, away: f32) -> Grain {
    let it = materials[kind];
    let far = smoothstep(18.0, 60.0, away);
    var wide = Grain(it.colour, 0.0, vec2f(0.0));
    if far > 0.0 {
        let vast = smoothstep(900.0, 2200.0, away);
        if vast < 1.0 {
            wide = scattered(it.scans.z, it.scans.w, at);
        }
        if vast > 0.0 {
            wide = between(wide, scattered(it.scans.z, it.scans.w * 7.0, at), vast);
        }
    } else {
        // So near, one look at its colour is enough.
        let uv = at.p / it.scans.w;
        let dx = at.dx / it.scans.w;
        let dy = at.dy / it.scans.w;
        wide.colour = textureSampleGrad(scan_colours, scan_sampler, uv, u32(it.scans.z), dx, dy).rgb;
    }
    if far >= 1.0 {
        return wide;
    }
    let close = scattered(it.scans.x, it.scans.y, at);
    // From further away the ground varies from place to place. Up close it has to as
    // well, but stones in the other scan must not turn into pale spots.
    const BRIGHTNESS = vec3f(0.2126, 0.7152, 0.0722);
    let usual = max(dot(it.colour, BRIGHTNESS), 0.01);
    let varied = mix(1.0, clamp(dot(wide.colour, BRIGHTNESS) / usual, 0.55, 1.25), 0.7);
    let near = Grain(close.colour * varied, close.height, close.lean);
    return between(near, wide, far);
}
