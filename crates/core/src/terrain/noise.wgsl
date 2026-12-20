// Noise that shapes the terrain and decides where plants grow.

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

