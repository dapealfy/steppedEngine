// Builds the heightfield one layer at a time. Every pass reads the terrain
// below its layer and writes the terrain with the layer on top.
//
// Sample (0, 0) is the north-west corner: x runs east and y runs south.

struct Rule {
    by: u32,
    invert: u32,
    low: f32,
    high: f32,
    fade: f32,
    size: f32,
    pad: vec2f,
}

struct Layer {
    style: u32,
    blend: u32,
    seed: u32,
    rules: u32,
    strength: f32,
    // Metres between samples.
    spacing: f32,
    // World position of the first sample, along both axes.
    corner: f32,
    // Samples of a painted map for each sample of the terrain.
    map_step: u32,
    // The part of the terrain that is built: its first sample, and its size.
    origin: vec2i,
    extent: vec2i,
    // Their meaning depends on the pass.
    a: vec4f,
    b: vec4f,
    c: vec4f,
    mask: array<Rule, 4>,
}

@group(0) @binding(0) var<uniform> layer: Layer;
@group(0) @binding(1) var below: texture_2d<f32>;
@group(0) @binding(2) var halfway: texture_2d<f32>;
@group(0) @binding(3) var result: texture_storage_2d<r32float, write>;
// Painted maps: pages full of tiles, and for each map the places of its tiles.
@group(0) @binding(4) var pages: texture_2d_array<f32>;
@group(0) @binding(5) var own_map: texture_2d<u32>;
@group(0) @binding(6) var painted_mask: texture_2d<u32>;
// An imported heightmap, with 16 bits for each height.
@group(0) @binding(7) var picture_map: texture_2d<u32>;

const TAU = 6.28318530718;

// The terrain below

fn position(at: vec2i) -> vec2f {
    return vec2f(at + layer.origin) * layer.spacing + layer.corner;
}

fn height(at: vec2i) -> f32 {
    return textureLoad(below, clamp(at, vec2i(0), layer.extent - 1), 0).r;
}

// What was painted at a sample. Place 0 stands for nothing.
fn painted(map: texture_2d<u32>, at: vec2i) -> f32 {
    const TILE = 128u;
    const ACROSS = 8u;
    let sample = vec2u(at + layer.origin) * layer.map_step;
    let place = textureLoad(map, sample / TILE, 0).r;
    if place == 0u {
        return 0.0;
    }
    let corner = vec2u(place % ACROSS, place / ACROSS % ACROSS) * TILE;
    return textureLoad(pages, corner + sample % TILE, place / (ACROSS * ACROSS), 0).r;
}

fn samples(metres: f32) -> i32 {
    return max(i32(round(metres / layer.spacing)), 1);
}

// Steepness of the ground within about 12 metres, in degrees. Judging single
// points instead would tear holes into a layer wherever a small step is steep.
fn slope(at: vec2i) -> f32 {
    let k = samples(2.0);
    var total = 0.0;
    for (var i = 0; i < 13; i++) {
        // The middle, four places around it and eight further out.
        let ring = select(select(12.0, 5.0, i < 5), 0.0, i == 0);
        let angle = f32(i) * select(TAU / 8.0, TAU / 4.0, i < 5);
        let there = at + vec2i(round(vec2f(cos(angle), sin(angle)) * ring / layer.spacing));
        let rise = vec2f(
            height(there + vec2i(k, 0)) - height(there - vec2i(k, 0)),
            height(there + vec2i(0, k)) - height(there - vec2i(0, k)),
        ) / (2.0 * f32(k) * layer.spacing);
        total += dot(rise, rise);
    }
    return degrees(atan(sqrt(total / 13.0)));
}

// From -1 in hollows to 1 on crests.
fn curvature(at: vec2i) -> f32 {
    let k = samples(8.0);
    let around = height(at + vec2i(k, 0)) + height(at - vec2i(k, 0))
        + height(at + vec2i(0, k)) + height(at - vec2i(0, k));
    let bulge = height(at) - around * 0.25;
    return clamp(bulge / (f32(k) * layer.spacing) * 4.0, -1.0, 1.0);
}

// Noise

// PCG2D, from "Hash Functions for GPU Rendering" (Jarzynski and Olano, 2020).
fn scramble(input: vec2u) -> vec2u {
    var v = input * 1664525u + 1013904223u;
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v ^= v >> vec2u(16u);
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v ^= v >> vec2u(16u);
    return v;
}

fn unit(bits: vec2u) -> vec2f {
    return vec2f(bits) / 4294967296.0;
}

// A random direction for a number. Grid points are numbered so that a step
// east or south always adds the same amount, which saves most of the work.
const EAST = 2654435761u;
const SOUTH = 2246822519u;

fn gradient(number: u32) -> vec2f {
    var bits = (number ^ (number >> 15u)) * 2246822519u;
    bits = (bits ^ (bits >> 13u)) * 3266489917u;
    bits ^= bits >> 16u;
    let v = vec2f(f32(bits & 0xffffu), f32(bits >> 16u)) / 32767.5 - 1.0;
    return v * inverseSqrt(max(dot(v, v), 1e-4));
}

// Gradient noise from about -1 to 1, followed by its rate of change along x and y.
fn wave(p: vec2f, seed: u32) -> vec3f {
    let cell = vec2i(floor(p));
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let du = 30.0 * f * f * (f * (f - 2.0) + 1.0);

    let number = u32(cell.x) * EAST + u32(cell.y) * SOUTH + seed * 3266489917u;
    let ga = gradient(number);
    let gb = gradient(number + EAST);
    let gc = gradient(number + SOUTH);
    let gd = gradient(number + EAST + SOUTH);
    let a = dot(ga, f);
    let b = dot(gb, f - vec2f(1.0, 0.0));
    let c = dot(gc, f - vec2f(0.0, 1.0));
    let d = dot(gd, f - vec2f(1.0, 1.0));

    let value = a + u.x * (b - a) + u.y * (c - a) + u.x * u.y * (a - b - c + d);
    let change = ga + u.x * (gb - ga) + u.y * (gc - ga) + u.x * u.y * (ga - gb - gc + gd)
        + du * (u.yx * (a - b - c + d) + vec2f(b, c) - a);
    return vec3f(value, change) * 1.414;
}

// Every octave is turned and shifted, so that their grids never line up.
const TURN = mat2x2f(0.8, 0.6, -0.6, 0.8);

fn shift(seed: u32, octave: u32) -> vec2f {
    return unit(scramble(vec2u(seed, octave + 1000u)));
}

// Octaves it takes to get from features `size` wide to features `detail` wide.
fn octaves_between(size: f32, detail: f32) -> f32 {
    return clamp(log2(size / detail) + 1.0, 1.0, 14.0);
}

// Adds up octaves of noise. `relief` is the height of the result over the width
// of its largest features, so that steepness is measured in real metres.
// Weathering holds detail back where the ground is already steep, which leaves
// smooth slopes under rugged tops, the way erosion does.
struct Form {
    octaves: f32,
    gain: f32,
    weathering: f32,
    relief: f32,
    // How blunt the crests of `ridges` are.
    blunt: f32,
}

// Rounded ground, from 0 to 1.
fn hills(p: vec2f, form: Form, seed: u32) -> f32 {
    var total = 0.0;
    var whole = 0.0;
    var share = 1.0;
    var scale = 1.0;
    var turned = mat2x2f(1.0, 0.0, 0.0, 1.0);
    var slope = vec2f(0.0);
    for (var i = 0u; f32(i) < form.octaves; i++) {
        // The last octave fades in, so that sliders move smoothly.
        let part = share * min(form.octaves - f32(i), 1.0);
        let n = wave(turned * p * scale + shift(seed, i), seed + i);
        let steepness = dot(slope, slope) * form.relief * form.relief;
        let kept = part / (1.0 + 6.0 * form.weathering * steepness);
        total += kept * n.x;
        slope += kept * scale * (n.yz * turned);
        whole += part;
        share *= form.gain;
        scale *= 2.0;
        turned = TURN * turned;
    }
    return 0.5 + 0.5 * tanh(1.7 * total / whole);
}

// Crests with valleys between them, from 0 to 1. Weathering also gathers the
// detail on the crests.
fn ridges(p: vec2f, form: Form, seed: u32) -> f32 {
    var total = 0.0;
    var whole = 0.0;
    var share = 1.0;
    var scale = 1.0;
    var weight = 1.0;
    var turned = mat2x2f(1.0, 0.0, 0.0, 1.0);
    var slope = vec2f(0.0);
    for (var i = 0u; f32(i) < form.octaves; i++) {
        let part = share * min(form.octaves - f32(i), 1.0);
        let n = wave(turned * p * scale + shift(seed, i), seed + i);
        // A crest runs where the wave crosses zero. It is never quite sharp, because
        // creases at every size look like crumpled paper.
        let fold = sqrt(n.x * n.x + form.blunt);
        let crest = max(1.0 - fold, 0.0);
        let steepness = dot(slope, slope) * form.relief * form.relief;
        let kept = part * weight / (1.0 + 6.0 * form.weathering * steepness);
        total += kept * crest * crest;
        slope -= kept * scale * 2.0 * crest * n.x / fold * (n.yz * turned);
        weight = mix(1.0, clamp(crest * crest * 1.8, 0.0, 1.0), form.weathering);
        whole += part;
        share *= form.gain;
        scale *= 2.0;
        turned = TURN * turned;
    }
    return clamp(total / whole, 0.0, 1.0);
}

// A few gentle octaves, for outlines and slow variation.
fn bumps(p: vec2f, octaves: f32, seed: u32) -> f32 {
    return hills(p, Form(octaves, 0.42, 0.0, 0.0, 0.0), seed);
}

// Pulls positions sideways by slow waves, so that patterns lose their
// regularity. The waves are too gentle to fold the pattern over itself.
fn bend(p: vec2f, amount: f32, seed: u32) -> vec2f {
    let form = Form(2.0, 0.35, 0.0, 0.0, 0.0);
    let push = vec2f(hills(p * 0.8, form, seed + 101u), hills(p * 0.8, form, seed + 202u));
    return p + (push - 0.5) * amount * 0.9;
}

// Joining a layer to the terrain below

fn mask(at: vec2i) -> f32 {
    var weight = 1.0;
    for (var i = 0u; i < layer.rules; i++) {
        let rule = layer.mask[i];
        if rule.by == 4u {
            let here = clamp(painted(painted_mask, at), 0.0, 1.0);
            weight *= select(here, 1.0 - here, rule.invert != 0u);
            continue;
        }
        var value = 0.0;
        switch rule.by {
            case 0u: { value = height(at); }
            case 1u: { value = slope(at); }
            case 2u: { value = curvature(at); }
            default: {
                let p = position(at) / rule.size;
                value = bumps(p, 4.0, layer.seed + 303u + i);
            }
        }
        let fade = max(rule.fade, 1e-3);
        let inside = smoothstep(rule.low - fade, rule.low, value)
            * (1.0 - smoothstep(rule.high, rule.high + fade, value));
        weight *= select(inside, 1.0 - inside, rule.invert != 0u);
    }
    return weight;
}

// `value` is what the layer adds. The other blends pull the ground to `level`,
// as far as the layer claims the spot: nowhere beyond the outline of a shape.
fn join(at: vec2i, value: f32, level: f32, claim: f32) {
    let ground = height(at);
    let amount = layer.strength * mask(at);
    let pulled = mix(ground, level, claim);
    var joined = 0.0;
    switch layer.blend {
        case 0u: { joined = ground + amount * value; }
        case 1u: { joined = mix(ground, max(ground, pulled), amount); }
        case 2u: { joined = mix(ground, min(ground, pulled), amount); }
        default: { joined = mix(ground, pulled, amount); }
    }
    textureStore(result, at, vec4f(joined, 0.0, 0.0, 0.0));
}

// How much the four samples around a place count (a Catmull-Rom spline).
fn spline(t: f32) -> vec4f {
    let t2 = t * t;
    let t3 = t2 * t;
    return 0.5 * vec4f(
        -t3 + 2.0 * t2 - t,
        3.0 * t3 - 5.0 * t2 + 2.0,
        -3.0 * t3 + 4.0 * t2 + t,
        t3 - t2,
    );
}

// Passes

@compute @workgroup_size(8, 8)
fn level_ground(@builtin(global_invocation_id) id: vec3u) {
    textureStore(result, id.xy, vec4f(0.0));
}

@compute @workgroup_size(8, 8)
fn noise(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    let size = layer.a.y;
    let p = bend(position(at) / size, layer.b.y, layer.seed);
    let form = Form(octaves_between(size, layer.a.z), layer.a.w, layer.b.x, layer.a.x / size, 0.004);
    var value = 0.0;
    if layer.style == 0u {
        value = hills(p, form, layer.seed);
    } else {
        value = ridges(p, form, layer.seed);
    }
    let metres = value * layer.a.x;
    join(at, metres, metres, 1.0);
}

struct Nearest {
    distance: f32,
    // How far along the line, from 0 to 1.
    along: f32,
    // Metres to the side, negative on the left.
    side: f32,
}

fn from_line(p: vec2f, start: vec2f, end: vec2f) -> Nearest {
    let line = end - start;
    let offset = p - start;
    let long = max(length(line), 1e-3);
    let along = clamp(dot(offset, line) / (long * long), 0.0, 1.0);
    let side = (line.x * offset.y - line.y * offset.x) / long;
    return Nearest(length(offset - line * along), along, side);
}

// Crests and gullies cut `depth` metres into a slope. `p` should change fast
// across the slope and slowly down it, so that they run downhill.
fn gullies(p: vec2f, size: f32, depth: f32, seed: u32) -> f32 {
    let form = Form(octaves_between(size, 3.0), 0.45, 0.5, depth / size, 0.04);
    return ridges(bend(p, 0.6, seed + 7u), form, seed + 50u);
}

// A slope falling from 1 in the middle (0) to 0 at the foot (1).
// Sharpness goes from a rounded dome to a pointed peak.
fn flank(distance: f32, sharpness: f32) -> f32 {
    let f = clamp(1.0 - distance, 0.0, 1.0);
    return mix(f * f * (3.0 - 2.0 * f), f * f, sharpness);
}

// Whether a shape can't reach a place, however uneven its outline is. Noise
// is slow, so shapes only work it out where it matters.
fn out_of_reach(distance: f32, unevenness: f32, reach: f32) -> bool {
    return distance * (1.0 - 0.5 * unevenness) >= reach;
}

@compute @workgroup_size(8, 8)
fn shape(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    let p = position(at);
    let start = layer.a.xy;
    let end = layer.a.zw;
    let size = layer.b.x;
    let tall = layer.b.y;
    let seed = layer.seed;
    switch layer.style {
        // Mountain
        case 0u: {
            let rugged = layer.b.w;
            let q = (p - start) / size;
            if out_of_reach(length(q), rugged * 1.1, 1.0) {
                join(at, 0.0, 0.0, 0.0);
                return;
            }
            let uneven = bumps(q * 1.6, 5.0, seed) - 0.5;
            let distance = length(q) * (1.0 + rugged * 1.1 * uneven);
            // Around the summit the direction changes fast and the distance slowly,
            // so the gullies spread out like rays. They bend on their way down.
            let bent = (bumps(q * 1.1, 3.0, seed + 40u) - 0.5) * rugged * 3.0 * length(q);
            let turned = vec2f(cos(bent) * q.x - sin(bent) * q.y, sin(bent) * q.x + cos(bent) * q.y);
            let out = turned / max(length(q), 1e-4);
            let rays = gullies(out * 1.9 + q * 0.8, size * 0.4, tall * 0.4, seed);
            let cut = rugged * 0.45 * smoothstep(0.0, 0.45, length(q));
            let claim = flank(distance, layer.b.z) * (1.0 - cut * (1.0 - rays));
            join(at, tall * claim, tall * claim, smoothstep(0.0, 0.1, claim));
        }
        // Ridge
        case 1u: {
            let rugged = layer.b.z;
            // Its crest wanders at most this far from the straight line.
            let wander = rugged * size * 1.5;
            let nearest = from_line(p, start, end).distance - 0.71 * wander;
            if out_of_reach(nearest / size, rugged * 1.2, 1.0) {
                join(at, 0.0, 0.0, 0.0);
                return;
            }
            let bow = p / (size * 1.7);
            let astray = vec2f(bumps(bow, 3.0, seed + 5u), bumps(bow, 3.0, seed + 77u)) - 0.5;
            let near = from_line(p + astray * wander, start, end);
            let uneven = bumps(p / size * 0.8, 5.0, seed) - 0.5;
            let distance = near.distance / size * (1.0 + rugged * 1.2 * uneven);
            let crest = 1.0 + rugged * (bumps(p / size * 0.45, 3.0, seed + 9u) - 0.5);
            let down = vec2f(near.along * length(end - start), near.side * 0.35) / (size * 0.55);
            let cut = rugged * 0.45 * smoothstep(0.0, 0.5, distance);
            let claim = flank(distance, 0.6) * crest
                * (1.0 - cut * (1.0 - gullies(down, size * 0.55, tall * 0.4, seed)));
            join(at, tall * claim, tall * claim, smoothstep(0.0, 0.1, claim));
        }
        // Canyon
        case 2u: {
            let winding = layer.b.w;
            // It wanders at most this far from the straight line.
            let astray = winding * size * 2.6 * 0.71;
            let nearest = (from_line(p, start, end).distance - astray) / (size * 0.5);
            if out_of_reach(nearest, 0.35, 1.0) {
                join(at, 0.0, height(at), 1.0);
                return;
            }
            let q = p / (size * 3.2);
            let wander = vec2f(bumps(q, 2.0, seed), bumps(q, 2.0, seed + 77u)) - 0.5;
            let near = from_line(p + wander * winding * size * 2.6, start, end);
            let rough = bumps(p / (size * 0.4), 6.0, seed + 31u) - 0.5;
            let distance = near.distance / (size * 0.5) * (1.0 + 0.35 * rough);
            let ends = smoothstep(0.0, 0.12, near.along) * (1.0 - smoothstep(0.88, 1.0, near.along));
            let claim = ends * (1.0 - smoothstep(layer.b.z, 1.0, distance));
            join(at, -tall * claim, height(at) - tall * claim, 1.0);
        }
        // Plateau
        case 3u: {
            let q = (p - start) / size;
            if out_of_reach(length(q), layer.b.w * 0.8, 1.0) {
                join(at, 0.0, tall, 0.0);
                return;
            }
            let uneven = bumps(q * 2.2, 6.0, seed) - 0.5;
            let distance = length(q) * (1.0 + layer.b.w * 0.8 * uneven);
            let claim = 1.0 - smoothstep(1.0 - layer.b.z, 1.0, distance);
            join(at, tall * claim, tall, claim);
        }
        // Island
        case 5u: {
            let long_side = vec2f(sin(layer.a.w), -cos(layer.a.w));
            let offset = p - start;
            // Stretching one way and squeezing the other keeps its area.
            let q = vec2f(
                dot(offset, long_side) / sqrt(layer.a.z),
                dot(offset, vec2f(-long_side.y, long_side.x)) * sqrt(layer.a.z),
            ) / size;
            // A waist pulls both coasts in, most of all in the middle.
            let pinch = 1.0 - layer.c.x * (1.0 - smoothstep(0.0, 0.8, abs(q.x)));
            let outward = length(vec2f(q.x, q.y / pinch));
            if out_of_reach(outward, layer.b.w * 1.1, 1.0 + 0.4 / pinch) {
                join(at, -layer.b.z, -layer.b.z, 1.0);
                return;
            }
            let form = Form(octaves_between(size * 0.6, 12.0), 0.5, 0.0, 0.0, 0.0);
            let bays = hills(q * 1.6, form, seed) - 0.5;
            // 1 along the coast.
            let distance = outward * (1.0 + layer.b.w * 1.1 * bays);
            let inland = clamp(1.0 - distance, 0.0, 1.0);
            // The waist leaves slopes as they are, so the bays beside it stay shallow.
            let offshore = clamp((distance - 1.0) * pinch / 0.4, 0.0, 1.0);
            // Flat beaches and shallows first, then steeper ground on both sides.
            let rise = 0.3 * inland + 0.7 * inland * inland * (3.0 - 2.0 * inland);
            // However low the island is, its beaches end after some fifty metres.
            let bank = min(5.0, tall) * (1.0 - exp(-inland * pinch * size / 55.0));
            let land = mix(bank, tall, rise);
            let floor_depth = layer.b.z
                * (0.25 * offshore + 0.75 * offshore * offshore * (3.0 - 2.0 * offshore));
            join(at, land - floor_depth, land - floor_depth, 1.0);
        }
        // Crater
        default: {
            let rim = layer.b.z;
            let q = (p - start) / size;
            if out_of_reach(length(q), layer.b.w * 0.5, 2.0) {
                join(at, 0.0, height(at), 1.0);
                return;
            }
            let uneven = bumps(q * 1.8, 6.0, seed) - 0.5;
            let distance = length(q) * (1.0 + layer.b.w * 0.5 * uneven);
            let bowl = mix(-tall, rim, smoothstep(0.12, 1.0, distance));
            let outside = rim * pow(clamp(2.0 - distance, 0.0, 1.0), 2.0);
            let value = select(outside, bowl, distance < 1.0);
            join(at, value, height(at) + value, 1.0);
        }
    }
}

@compute @workgroup_size(8, 8)
fn sculpt(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    let joined = height(at) + painted(own_map, at) * layer.strength * mask(at);
    textureStore(result, at, vec4f(joined, 0.0, 0.0, 0.0));
}

fn picture_sample(at: vec2i) -> f32 {
    let last = vec2i(textureDimensions(picture_map)) - 1;
    return f32(textureLoad(picture_map, clamp(at, vec2i(0), last), 0).r) / 65535.0;
}

@compute @workgroup_size(8, 8)
fn picture(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    let size = vec2f(textureDimensions(picture_map));
    let lowest = layer.a.w;
    let highest = layer.b.x;
    // Pixels are samples, so the outermost ones lie on the edge of the ground it covers.
    let pixel = layer.a.z / max(size.x - 1.0, 1.0);
    let p = (position(at) - layer.a.xy) / pixel + 0.5 * (size - 1.0);
    let cell = vec2i(floor(p));
    let across = spline(fract(p.x));
    let down = spline(fract(p.y));
    var value = 0.0;
    for (var y = 0; y < 4; y++) {
        let row = vec4f(
            picture_sample(cell + vec2i(-1, y - 1)),
            picture_sample(cell + vec2i(0, y - 1)),
            picture_sample(cell + vec2i(1, y - 1)),
            picture_sample(cell + vec2i(2, y - 1)),
        );
        value += down[y] * dot(across, row);
    }
    let covered = all(p >= vec2f(0.0)) && all(p <= size - 1.0);
    let metres = mix(lowest, highest, value);
    join(at, select(0.0, metres, covered), metres, select(0.0, 1.0, covered));
}

@compute @workgroup_size(8, 8)
fn terraces(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    let ground = height(at);
    let step = layer.a.x;
    let uneven = layer.a.z * (bumps(position(at) / 180.0, 4.0, layer.seed) - 0.5) * 1.6;
    let floors = ground / step + uneven;
    let half_riser = max(0.5 * (1.0 - layer.a.y), 0.03);
    let riser = smoothstep(0.5 - half_riser, 0.5 + half_riser, fract(floors));
    let stepped = (floor(floors) + riser - uneven) * step;
    let joined = mix(ground, stepped, layer.strength * mask(at));
    textureStore(result, at, vec4f(joined, 0.0, 0.0, 0.0));
}

// Smoothing is a Gaussian blur, first along x and then along y.

fn blur_reach() -> i32 {
    return clamp(i32(ceil(layer.a.x / layer.spacing)), 1, 96);
}

fn blur_weight(offset: i32) -> f32 {
    let sigma = max(layer.a.x / layer.spacing * 0.5, 0.35);
    return exp(-0.5 * f32(offset * offset) / (sigma * sigma));
}

@compute @workgroup_size(8, 8)
fn smooth_across(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    var total = 0.0;
    var whole = 0.0;
    for (var i = -blur_reach(); i <= blur_reach(); i++) {
        let weight = blur_weight(i);
        total += height(at + vec2i(i, 0)) * weight;
        whole += weight;
    }
    textureStore(result, at, vec4f(total / whole, 0.0, 0.0, 0.0));
}

@compute @workgroup_size(8, 8)
fn smooth_down(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    let last = layer.extent - 1;
    var total = 0.0;
    var whole = 0.0;
    for (var i = -blur_reach(); i <= blur_reach(); i++) {
        let weight = blur_weight(i);
        let from_row = clamp(at + vec2i(0, i), vec2i(0), last);
        total += textureLoad(halfway, from_row, 0).r * weight;
        whole += weight;
    }
    let joined = mix(height(at), total / whole, layer.strength * mask(at));
    textureStore(result, at, vec4f(joined, 0.0, 0.0, 0.0));
}
