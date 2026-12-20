// Scales the finished scene into the window and encodes it for the display.

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn cover(@builtin(vertex_index) index: u32) -> Varyings {
    let corner = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    return Varyings(vec4f(corner * 2.0 - 1.0, 0.0, 1.0), vec2f(corner.x, 1.0 - corner.y));
}

fn srgb(linear: vec3f) -> vec3f {
    let low = linear * 12.92;
    let high = 1.055 * pow(linear, vec3f(1.0 / 2.4)) - 0.055;
    return select(high, low, linear <= vec3f(0.0031308));
}

@fragment
fn encode(in: Varyings) -> @location(0) vec4f {
    let linear = clamp(textureSampleLevel(scene, smooth_sampler, in.uv, 0.0).rgb, vec3f(0.0), vec3f(1.0));
    // Half a step of noise hides the bands that 8 bits leave in a smooth sky.
    let noise = fract(52.9829189 * fract(dot(in.position.xy, vec2f(0.06711056, 0.00583715))));
    return vec4f(srgb(linear) + (noise - 0.5) / 255.0, 1.0);
}
