// The closest solid thing in squares of two pixels, then of four, eight and so on, and beside it
// the closest one that is not the ground. Reflections are traced with the first, and what is to be
// seen below water with the second. Depth is reversed: closer is more, and nothing is zero.

@group(0) @binding(0) var depth: texture_depth_multisampled_2d;
@group(0) @binding(1) var closest: texture_storage_2d<rg32float, write>;
@group(0) @binding(2) var finer: texture_2d<f32>;
// The scene without the colour of the ground: its alpha says how much of a pixel is ground.
@group(0) @binding(6) var bare: texture_2d<f32>;

// A little more than what the ground leaves there. Matches BARE in bare.wgsl.
const ALL_GROUND = -31.9;

@compute @workgroup_size(8, 8)
fn gather(@builtin(global_invocation_id) id: vec3u) {
    let last = vec2i(textureDimensions(depth)) - 1;
    let first = vec2i(id.xy) * 2;
    var most = vec2f(0.0);
    for (var i = 0; i < 4; i++) {
        let at = min(first + vec2i(i & 1, i >> 1u), last);
        // Two samples on opposite sides are enough to find thin things.
        let here = max(textureLoad(depth, at, 0), textureLoad(depth, at, 3));
        most = max(most, vec2f(here, select(0.0, here, textureLoad(bare, at, 0).a > ALL_GROUND)));
    }
    textureStore(closest, id.xy, vec4f(most, 0.0, 0.0));
}

@compute @workgroup_size(8, 8)
fn widen(@builtin(global_invocation_id) id: vec3u) {
    let first = vec2i(id.xy) * 2;
    var most = vec2f(0.0);
    for (var i = 0; i < 4; i++) {
        most = max(most, textureLoad(finer, first + vec2i(i & 1, i >> 1u), 0).rg);
    }
    textureStore(closest, id.xy, vec4f(most, 0.0, 0.0));
}

// The same picture, softer and softer, for rough water to mirror.

@group(0) @binding(3) var picture: texture_2d<f32>;
@group(0) @binding(4) var softer: texture_storage_2d<rgba16float, write>;
@group(0) @binding(5) var smooth_sampler: sampler;

@compute @workgroup_size(8, 8)
fn soften(@builtin(global_invocation_id) id: vec3u) {
    // The disc of the sun would outshine everything around it. Matches water_engine.wgsl.
    const BRIGHTEST = 8.0;
    let uv = (vec2f(id.xy) + 0.5) / vec2f(textureDimensions(softer));
    let aside = 0.75 / vec2f(textureDimensions(picture));
    var sum = vec3f(0.0);
    for (var i = 0; i < 4; i++) {
        let at = uv + aside * (vec2f(vec2i(i & 1, i >> 1u)) * 2.0 - 1.0);
        sum += min(textureSampleLevel(picture, smooth_sampler, at, 0.0).rgb, vec3f(BRIGHTEST));
    }
    textureStore(softer, id.xy, vec4f(0.25 * sum, 1.0));
}
