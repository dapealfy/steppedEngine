// Clouds with volume, for Play: heaps of vapour with flat bottoms and round tops, as
// they stand over a warm sea. Following every ray through them would take too long, so
// one picture of the whole sky is worked out a few rows in each frame, and everything
// that shows or mirrors the sky looks it up (`softened_sky` in light.wgsl). It is taken
// from one place at one time. Clouds are so far away that shifting it by how far the
// camera and the wind have come since then is enough until the next one is finished.
// Follows frame.wgsl, wind.wgsl and clouds.wgsl. Matches dome.rs.

struct Taking {
    eye: vec3f,
    // Seconds that have passed since its time, by which the weather has drifted on.
    late: f32,
    sun: vec3f,
    cover: f32,
    // The first row to fill.
    row: u32,
    time: f32,
    pad: vec2f,
}

@group(0) @binding(1) var<uniform> taking: Taking;
// How high clouds reach above every place, squared, and how high the widest heap there is
// (`heaped` in sky_maps.wgsl). The last number is a veil of ice.
@group(0) @binding(2) var weather_map: texture_2d<f32>;
@group(0) @binding(3) var weather_sampler: sampler;
@group(0) @binding(4) var bulges: texture_3d<f32>;
@group(0) @binding(5) var bulge_sampler: sampler;
@group(0) @binding(6) var made: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(7) var made_bulges: texture_storage_3d<rgba8unorm, write>;
@group(0) @binding(8) var finer: texture_2d<f32>;
@group(0) @binding(9) var smooth_sampler: sampler;

// How much of the light is lost on every metre through the middle of one.
const CLOUD_DENSE = 0.022;
// Beyond this they are lost in the haze.
const CLOUD_FAR = 62000.0;

// Bulges as on a cauliflower: balls around some points that touch each other in sharp
// creases (after Worley 1996). It repeats after `cells`.

fn scatter(cell: vec3i, cells: i32) -> vec3f {
    let c = vec3u((cell % cells + cells) % cells) + 1u;
    var v = c * vec3u(1597334677u, 3812015801u, 2798796415u);
    let mixed = (v.x ^ v.y ^ v.z) * vec3u(1597334677u, 3812015801u, 2798796415u);
    return vec3f(mixed ^ (mixed >> vec3u(15u))) / 4294967296.0;
}

fn bulge(p: vec3f, cells: i32) -> f32 {
    let at = p * f32(cells);
    let cell = vec3i(floor(at));
    let f = fract(at);
    var close = 9.0;
    for (var i = 0; i < 27; i++) {
        let step = vec3i(i % 3, (i / 3) % 3, i / 9) - 1;
        let to = vec3f(step) + scatter(cell + step, cells) - f;
        close = min(close, dot(to, to));
    }
    return 1.0 - min(close, 1.0);
}

@compute @workgroup_size(4, 4, 4)
fn fill_bulges(@builtin(global_invocation_id) id: vec3u) {
    let p = (vec3f(id) + 0.5) / vec3f(textureDimensions(made_bulges));
    let two = bulge(p, 3);
    let four = bulge(p + 0.31, 6);
    let eight = bulge(p + 0.57, 12);
    let last = bulge(p + 0.83, 24);
    textureStore(made_bulges, id, vec4f(
        two * 0.46 + four * 0.32 + eight * 0.22,
        four * 0.42 + eight * 0.34 + last * 0.24,
        eight,
        1.0,
    ));
}

// What the map says of the clouds at a place. The wind is stronger higher up, so their
// tops lean.
fn heap_at(p: vec3f, high: f32) -> vec2f {
    let was = p.xz - ALOFT * TRADE * (75.0 * high - taking.late);
    return textureSampleLevel(weather_map, weather_sampler, was / SKY_CLOUD_SIDE + 0.5, 0.0).gb;
}

// How thick it is there, from 0 to 1. `high` goes from 0 at its bottom to 1, and `soft` is
// how much of that the answer is an average of.
fn vapour(p: vec3f, high: f32, heap: vec2f, fine: bool, soft: f32) -> f32 {
    if heap.y <= 0.0 {
        return 0.0;
    }
    // How far inside of a ball it is, or outside of it if less than nothing. This is close
    // to the distance, as a part of CLOUD_TALL.
    let up = max(high, 0.0);
    var at = (heap.x - up * up) / (2.0 * sqrt(max(heap.x, up * up)) + 0.03);
    // Bulges upon bulges cover it, which boil up very slowly. Small heaps have small ones.
    let q = p - vec3f(0.0, 1.6 * taking.time, 0.0);
    let big = textureSampleLevel(bulges, bulge_sampler, q / 2300.0, 0.0).r - 0.66;
    let size = min(heap.y, 0.42);
    at += size * 1.15 * big;
    // The bottom is flat in the middle, curves up towards the sides, and is frayed.
    let rim = 1.0 - clamp(heap.x / max(heap.y * heap.y, 1e-4), 0.0, 1.0);
    let bottom = 0.030 + 0.34 * min(heap.y, 0.5) * rim * rim - 0.17 * big;
    let from_below = 1.2 * (high - bottom);
    let round = max(0.070 - abs(at - from_below), 0.0);
    at = min(at, from_below) - round * round / (4.0 * 0.070);
    // Where it is nothing like a border, there is no need to look closer.
    if fine && abs(at) < 0.12 {
        let small = textureSampleLevel(bulges, bulge_sampler, q.zyx / 610.0 + 0.4, 0.0).g - 0.64;
        at += (0.38 * size + 0.050) * small;
    }
    // On top, where it grows, its border is sharp. Below and behind it dissolves.
    let border = mix(0.105, 0.030, smoothstep(0.02, 0.24, high - 0.4 * big));
    return smoothstep(-soft, border + soft, at);
}

// The share of light that goes on in a direction at so large an angle (Henyey and
// Greenstein, 1941).
fn phase(between: f32, g: f32) -> f32 {
    return (1.0 - g * g) / (4.0 * PI * pow(max(1.0 + g * g - 2.0 * g * between, 1e-4), 1.5));
}

fn high_at(p: vec3f) -> f32 {
    return (p.y - CLOUD_BASE) / CLOUD_TALL;
}

// How much vapour lies between a place and the sun.
fn toward_sun(p: vec3f, fine: bool) -> f32 {
    var sum = 0.0;
    var before = 0.0;
    var t = 26.0;
    for (var i = 0; i < 6; i++) {
        let q = p + taking.sun * t;
        let high = high_at(q);
        if high >= 1.0 {
            break;
        }
        if high > 0.0 {
            // Every sample stands for all of its stretch, so the shadow gets no steps.
            sum += vapour(q, high, heap_at(q, high), fine && i < 3, 0.40 * (t - before) / CLOUD_TALL) * (t - before);
        }
        before = t;
        t *= 2.1;
    }
    return sum * CLOUD_DENSE;
}

@compute @workgroup_size(8, 8)
fn fill_dome(@builtin(global_invocation_id) id: vec3u) {
    let texel = id.xy + vec2u(0u, taking.row);
    let size = vec2f(textureDimensions(made));
    let way = dome_way((vec2f(texel) + 0.5) / size);
    var result = vec4f(0.0);
    if way.y > 0.006 && taking.cover > 0.0 && taking.eye.y < CLOUD_BASE {
        let rise = max(way.y, 0.02);
        let first = (CLOUD_BASE - taking.eye.y) / rise;
        let last = min((CLOUD_BASE + CLOUD_TALL - taking.eye.y) / rise, CLOUD_FAR);
        let along = vec3f(way.x, rise, way.z);
        let between = dot(way, taking.sun);
        // Straight through, and what other drops scatter on.
        let ahead = 0.78 * phase(between, 0.80) + 0.22 * phase(between, -0.25);
        let around = 0.55 * phase(between, 0.45) + 0.45 * phase(between, -0.15);
        let start = fract(52.9829189 * fract(dot(vec2f(texel), vec2f(0.06711056, 0.00583715))));

        var left = 1.0;
        var sunny = 0.0;
        var pale = 0.0;
        var far = 0.0;
        let coarse = clamp(first * 0.022, 75.0, 620.0);
        let small = clamp(first * 0.0052, 20.0, 170.0);
        var t = first + start * coarse;
        // Until so many metres further on it looks closely, and where it was in clear air.
        var close = 0.0;
        var outside = first;
        for (var i = 0; i < 150 && t < last && left > 0.012; i++) {
            var p = taking.eye + along * t;
            var high = high_at(p);
            var heap = heap_at(p, high);
            // Nothing can be here, whatever the bulges are like.
            if heap.x < -0.30 || high > sqrt(max(heap.x, 0.0)) + 0.45 * min(heap.y, 0.42) + 0.02 {
                outside = t;
                t += coarse;
                close = 0.0;
                continue;
            }
            let fine = t < 16000.0;
            var thick = vapour(p, high, heap, fine, 0.0);
            if thick <= 0.004 {
                outside = t;
                t += select(0.5 * coarse, small, close > 0.0);
                close -= small;
                continue;
            }
            if close <= 0.0 {
                // It has just come in: find the border, or every ray would begin elsewhere.
                for (var j = 0; j < 5; j++) {
                    let middle = 0.5 * (outside + t);
                    p = taking.eye + along * middle;
                    high = high_at(p);
                    heap = heap_at(p, high);
                    let there = vapour(p, high, heap, fine, 0.0);
                    if there > 0.004 {
                        t = middle;
                        thick = there;
                    } else {
                        outside = middle;
                    }
                }
                t += 0.5 * small;
                p = taking.eye + along * t;
                high = high_at(p);
                thick = max(thick, vapour(p, high, heap_at(p, high), fine, 0.0));
            }
            close = 4.0 * small;
            let passed = exp(-CLOUD_DENSE * thick * small);
            let hidden = toward_sun(p, fine);
            // Light that was scattered once, a few times, and many times, which gets
            // further and further into it ("Oz: The Great and Volumetric", Wrenninge 2013).
            let lit = ahead * exp(-hidden) + 0.62 * around * exp(-0.30 * hidden) + 0.060 * exp(-0.075 * hidden);
            // Its folds are darker than its bulges, unless the sun is behind it.
            let folds = mix(1.0 - 0.62 * exp(-3.2 * CLOUD_DENSE * thick * 40.0 - 0.8 * hidden), 1.0, smoothstep(0.1, 0.8, between));
            let share = left * (1.0 - passed);
            sunny += share * lit * folds;
            pale += share * mix(0.40, 1.0, smoothstep(0.0, 0.85, high));
            far += share * t;
            left *= passed;
            t += small;
        }
        let covered = 1.0 - left;
        if covered > 0.0 {
            let clear = exp(-max(far / covered - 4000.0, 0.0) / 12000.0) * smoothstep(0.006, 0.030, way.y);
            result = vec4f(sunny, pale, 0.0, covered) * clear;
        }
        // A thin veil of ice, high above.
        let above = taking.eye.xz + way.xz * (6800.0 / max(way.y, 0.05)) * 0.45;
        let veil = textureSampleLevel(weather_map, weather_sampler, above / SKY_CLOUD_SIDE + 0.5, 0.0).a;
        result.b = smoothstep(0.50, 0.95, veil) * smoothstep(0.05, 0.30, way.y);
    }
    // Eight bits are enough for a root.
    textureStore(made, texel, vec4f(sqrt(clamp(result.r / DOME_BRIGHTEST, 0.0, 1.0)), result.gba));
}

// The same picture half as large, for rough mirrors.
@compute @workgroup_size(8, 8)
fn blur_dome(@builtin(global_invocation_id) id: vec3u) {
    let uv = (vec2f(id.xy) + 0.5) / vec2f(textureDimensions(made));
    let aside = 0.75 / vec2f(textureDimensions(finer));
    var sum = vec4f(0.0);
    for (var i = 0; i < 4; i++) {
        sum += textureSampleLevel(finer, smooth_sampler, uv + aside * (vec2f(vec2i(i & 1, i >> 1u)) * 2.0 - 1.0), 0.0);
    }
    textureStore(made, id.xy, 0.25 * sum);
}
