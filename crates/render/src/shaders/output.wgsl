// Scales the finished scene into the window, and develops its light into
// colours that a screen can show.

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

// Like film: contrast in the middle, and a soft end to both shadows and
// highlights. The channels leak into each other first, so that very bright
// colours turn white instead of garish.
fn film(light: vec3f) -> vec3f {
    const CONTRAST = 1.2;
    const GREY = 0.18;
    let mixed = vec3f(
        dot(light, vec3f(0.86, 0.10, 0.04)),
        dot(light, vec3f(0.07, 0.88, 0.05)),
        dot(light, vec3f(0.05, 0.12, 0.83)),
    );
    let response = pow(max(mixed, vec3f(0.0)), vec3f(CONTRAST));
    // Chosen so that middle grey stays where it is.
    let developed = response / (response + pow(GREY, CONTRAST) * (1.0 - GREY) / GREY);
    let brightness = dot(developed, vec3f(0.2126, 0.7152, 0.0722));
    return clamp(mix(vec3f(brightness), developed, 1.2), vec3f(0.0), vec3f(1.0));
}

fn srgb(linear: vec3f) -> vec3f {
    let low = linear * 12.92;
    let high = 1.055 * pow(linear, vec3f(1.0 / 2.4)) - 0.055;
    return select(high, low, linear <= vec3f(0.0031308));
}

@fragment
fn develop(in: Varyings) -> @location(0) vec4f {
    var light = textureSampleLevel(scene, smooth_sampler, in.uv, 0.0).rgb;
    // Blending frames softens a little, so the details get back some contrast:
    // a light unsharp mask, which never makes a pixel darker than its darkest
    // neighbour or brighter than its brightest.
    let texel = 1.0 / vec2f(textureDimensions(scene));
    var low = light;
    var high = light;
    var around = vec3f(0.0);
    for (var i = 0; i < 4; i++) {
        let way = vec2f(f32(i & 1) * 2.0 - 1.0, 0.0);
        let offset = select(way, way.yx, i >= 2) * texel;
        let near = textureSampleLevel(scene, smooth_sampler, in.uv + offset, 0.0).rgb;
        around += near;
        low = min(low, near);
        high = max(high, near);
    }
    light = clamp(light + 0.3 * (light - 0.25 * around), low, high);
    // Half a step of noise hides the bands that 8 bits leave in a smooth sky.
    let noise = fract(52.9829189 * fract(dot(in.position.xy, vec2f(0.06711056, 0.00583715))));
    return vec4f(srgb(film(light)) + (noise - 0.5) / 255.0, 1.0);
}
