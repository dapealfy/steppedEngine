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
// Natural ground is made of those so far.
const NATURAL = 9u;
const ASPHALT = 9u;
const BLEACHED = 10u;
const FRESH = 11u;
const BROKEN = 12u;
const PAVING = 13u;
const CONCRETE = 14u;
const KINDS = 15u;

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

struct Place {
    world: vec3f,
    // From here to the next pixel of the screen on the right and below.
    dx: vec3f,
    dy: vec3f,
    normal: vec3f,
    // Metres to the camera.
    away: f32,
    // How much of it lies below trees.
    cover: f32,
}

struct Covering {
    colour: vec3f,
    height: f32,
    // How its relief leans, as an offset to the normal.
    bump: vec3f,
    roughness: f32,
}

// Volcanic slopes have broad bands of dark stone and finer broken faces. The
// scanned aerial textures alone become pale and uniform at island scale.
fn volcanic_colour(colour: vec3f, world: vec3f, kind: u32) -> vec3f {
    let broad = patches(world.xz / 105.0 + world.y / 180.0);
    let broken = patches(world.xz / 24.0 + vec2f(world.y / 43.0, -world.y / 57.0));
    let fine = patches(world.xz / 6.0 + vec2f(world.y / 13.0, 0.0));
    let variation = 0.61 + 0.30 * broad + 0.25 * broken + 0.12 * fine;
    let tint = select(vec3f(0.88, 0.91, 0.84), vec3f(0.80, 0.88, 0.72), kind == MOSSY);
    return colour * tint * variation;
}

// Lays a material onto the ground. On steep slopes a picture seen from above
// would be drawn out, so there it is seen from the sides instead.
fn lay(kind: u32, at: Place) -> Covering {
    let roughness = materials[kind].roughness;
    let above = Spot(at.world.xz, at.dx.xz, at.dy.xz);
    let craggy = kind == ROCK || kind == MOSSY || kind == SCREE;
    // Soil and grass lie on slopes, but where somebody cut into them they stand
    // upright, and are seen from the side as well.
    if at.normal.y > select(0.75, 0.92, craggy) {
        let it = grain(kind, above, at.away);
        var colour = it.colour;
        if craggy {
            colour = volcanic_colour(colour, at.world, kind);
        }
        return Covering(colour, it.height, vec3f(it.lean.x, 0.0, -it.lean.y), roughness);
    }
    var weights = pow(abs(at.normal), vec3f(select(12.0, 4.0, craggy)));
    weights = max(weights / (weights.x + weights.y + weights.z) - 0.1, vec3f(0.0));
    weights /= weights.x + weights.y + weights.z;
    var sum = Covering(vec3f(0.0), 0.0, vec3f(0.0), roughness);
    if weights.y > 0.0 {
        let it = grain(kind, above, at.away);
        sum.colour += weights.y * it.colour;
        sum.height += weights.y * it.height;
        sum.bump += weights.y * vec3f(it.lean.x, 0.0, -it.lean.y);
    }
    // Pictures of the sides stand upright: their top is up.
    let down = vec2f(1.0, -1.0);
    if weights.x > 0.0 {
        let side = Spot(at.world.zy * down, at.dx.zy * down, at.dy.zy * down);
        let it = grain(kind, side, at.away);
        sum.colour += weights.x * it.colour;
        sum.height += weights.x * it.height;
        sum.bump += weights.x * vec3f(0.0, it.lean.y, it.lean.x);
    }
    if weights.z > 0.0 {
        let side = Spot(at.world.xy * down, at.dx.xy * down, at.dy.xy * down);
        let it = grain(kind, side, at.away);
        sum.colour += weights.z * it.colour;
        sum.height += weights.z * it.height;
        sum.bump += weights.z * vec3f(it.lean.x, it.lean.y, 0.0);
    }
    if craggy {
        sum.colour = volcanic_colour(sum.colour, at.world, kind);
    }
    return sum;
}

// The colour of a lawn that somebody mows once in a while: `scan` is that of the
// scanned grass there. Only its grain is kept, or its stones would show. Where
// the sun burns longest it is dry, and in a few spots it is worn away.
fn mown(p: vec2f, scan: vec3f) -> vec3f {
    const LUMA = vec3f(0.2126, 0.7152, 0.0722);
    const GREEN = vec3f(0.088, 0.142, 0.026);
    const STRAW = vec3f(0.250, 0.212, 0.088);
    const EARTH = vec3f(0.215, 0.158, 0.098);
    let broad = patches(p / 27.0 + 4.3);
    let middle = patches(p / 6.3 + 1.7);
    let fine = patches(p / 1.1 + 8.8);
    let grain = dot(scan, LUMA) / max(dot(materials[GRASS].colour, LUMA), 1e-3);
    let dry = smoothstep(0.40, 0.78, 0.52 * broad + 0.28 * middle + 0.20 * fine);
    let worn = smoothstep(0.70, 0.84, 0.30 * broad + 0.38 * middle + 0.32 * fine);
    let colour = mix(mix(GREEN, STRAW, 0.62 * dry), EARTH, 0.55 * worn);
    return colour * (0.84 + 0.32 * middle) * mix(1.0, clamp(grain, 0.5, 1.5), 0.55);
}
