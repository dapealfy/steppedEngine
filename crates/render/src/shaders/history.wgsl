// Blends each new frame into what the frames before it showed, at the size of
// the window. The camera shakes by less than a pixel from frame to frame, so
// together the frames see more than any one of them: edges get smooth, and a
// scene drawn smaller than the window gets sharp again (temporal anti-aliasing
// and upscaling, Karis 2014).

struct Blend {
    // Unshaken, from the world to the screen of the frame before, and from the
    // screen of this frame back into the world.
    before: mat4x4f,
    back: mat4x4f,
    // How far this frame is shaken, in parts of the screen.
    shake: vec2f,
    // How much of the new frame goes in, at least.
    fresh: f32,
    // 1 if there is nothing to blend with.
    first: f32,
    // 1 if the camera has not moved since the frame before.
    still: f32,
    pad_a: f32,
    pad_b: f32,
    pad_c: f32,
}

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var depth: texture_depth_multisampled_2d;
@group(0) @binding(2) var history: texture_2d<f32>;
@group(0) @binding(3) var smooth_sampler: sampler;
@group(0) @binding(4) var<uniform> blend: Blend;

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn cover(@builtin(vertex_index) index: u32) -> Varyings {
    let corner = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    return Varyings(vec4f(corner * 2.0 - 1.0, 0.0, 1.0), vec2f(corner.x, 1.0 - corner.y));
}

// Colours are compared by brightness and hue separately.
fn ycocg(c: vec3f) -> vec3f {
    return vec3f(
        0.25 * c.r + 0.5 * c.g + 0.25 * c.b,
        0.5 * c.r - 0.5 * c.b,
        -0.25 * c.r + 0.5 * c.g - 0.25 * c.b,
    );
}

fn rgb(c: vec3f) -> vec3f {
    return vec3f(c.x + c.y - c.z, c.x + c.z, c.x - c.y - c.z);
}

// Very bright spots would otherwise flicker as they come and go.
fn tamed(c: vec3f) -> vec3f {
    return c / (1.0 + dot(c, vec3f(0.2126, 0.7152, 0.0722)));
}

fn untamed(c: vec3f) -> vec3f {
    return c / max(1.0 - dot(c, vec3f(0.2126, 0.7152, 0.0722)), 1e-4);
}

@fragment
fn remember(in: Varyings) -> @location(0) vec4f {
    let size = vec2f(textureDimensions(scene));
    // Where this pixel of the window lies in the shaken frame.
    let uv = in.uv + blend.shake * vec2f(0.5, -0.5);
    let texel = clamp(vec2i(uv * size), vec2i(0), vec2i(size) - 1);
    var low = vec3f(1e9);
    var high = vec3f(-1e9);
    // Each sample of the new frame counts as much as it lies close to the
    // middle of this pixel, measured where the unshaken camera would see it.
    // Filtering it smoothly instead would blur every frame twice.
    var sum = vec3f(0.0);
    var weights = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let at = clamp(texel + vec2i(x, y), vec2i(0), vec2i(size) - 1);
            let c = ycocg(tamed(textureLoad(scene, at, 0).rgb));
            low = min(low, c);
            high = max(high, c);
            let lies = (vec2f(at) + 0.5) / size - blend.shake * vec2f(0.5, -0.5);
            let apart = (lies - in.uv) * size;
            let weight = exp(-3.6 * dot(apart, apart));
            sum += c * weight;
            weights += weight;
        }
    }
    let current = sum / max(weights, 1e-5);
    if blend.first > 0.5 {
        return vec4f(untamed(rgb(current)), 1.0);
    }
    // Where this place was in the frame before.
    let d = textureLoad(depth, texel, 0);
    let ndc = vec2f(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0);
    var was = in.uv;
    // The sky is infinitely far away, so it has no place to be found again: it
    // stays where it is on the screen. Everything else is found in the world.
    if d > 0.0 {
        let world = blend.back * vec4f(ndc, d, 1.0);
        let then = blend.before * vec4f(world.xyz / world.w, 1.0);
        was = vec2f(then.x / then.w * 0.5 + 0.5, 0.5 - then.y / then.w * 0.5);
    }
    // Off the screen then, or lost in the arithmetic.
    let lost = any(was != was) || any(abs(was) > vec2f(1e6));
    if lost || any(was < vec2f(0.0)) || any(was > vec2f(1.0)) {
        return vec4f(untamed(rgb(current)), 1.0);
    }
    // A camera that stands still finds each pixel exactly where it was.
    var past = ycocg(tamed(textureSampleLevel(history, smooth_sampler, was, 0.0).rgb));
    if blend.still > 0.5 {
        past = ycocg(tamed(textureLoad(history, vec2i(in.position.xy), 0).rgb));
    }
    // What the frame before showed may be gone: it must fit what is around now.
    past = clamp(past, low, high);
    if any(past != past) {
        past = current;
    }
    // Moving pictures keep more of the new frame, still ones gather more frames.
    let moved = length((was - in.uv) * vec2f(textureDimensions(history)));
    let fresh = mix(blend.fresh, 0.5, smoothstep(2.0, 24.0, moved));
    let blended = mix(past, current, fresh);
    return vec4f(untamed(rgb(blended)), 1.0);
}
