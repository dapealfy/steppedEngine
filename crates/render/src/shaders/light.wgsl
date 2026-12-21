// The light that surfaces and the sky are drawn with.

struct Light {
    sun: vec3f,
    exposure: f32,
    // What level ground throws back. The last number is unused.
    ground: vec4f,
    sky: array<vec4f, 9>,
}

@group(2) @binding(0) var smooth_sampler: sampler;
@group(2) @binding(1) var transmittance_map: texture_2d<f32>;
@group(2) @binding(2) var sky_map: texture_2d<f32>;
@group(2) @binding(3) var air_map: texture_3d<f32>;
@group(2) @binding(4) var<uniform> light: Light;
@group(2) @binding(5) var shadow_maps: texture_depth_2d_array;
@group(2) @binding(6) var shadow_sampler: sampler_comparison;
// How thick the clouds are in front of the sun, seen from sea level.
@group(2) @binding(7) var cloud_map: texture_2d<f32>;

// What the sky sheds on a matt surface that faces `n`.
fn skylight(n: vec3f) -> vec3f {
    let total = light.sky[0].rgb * 0.282095
        + light.sky[1].rgb * 0.488603 * n.y
        + light.sky[2].rgb * 0.488603 * n.z
        + light.sky[3].rgb * 0.488603 * n.x
        + light.sky[4].rgb * 1.092548 * n.x * n.y
        + light.sky[5].rgb * 1.092548 * n.y * n.z
        + light.sky[6].rgb * 0.315392 * (3.0 * n.z * n.z - 1.0)
        + light.sky[7].rgb * 1.092548 * n.x * n.z
        + light.sky[8].rgb * 0.546274 * (n.x * n.x - n.y * n.y);
    return max(total, vec3f(0.0));
}

// Light on a matt surface from everywhere but the sun. `open` is how much of
// the sky it can see; the rest of its view is filled with sunlit ground.
fn surroundings(n: vec3f, open: f32) -> vec3f {
    return skylight(n) * open + light.ground.rgb * (1.0 - open * (0.5 + 0.5 * n.y));
}

// What a surface throws back towards the camera. `open` is how much of the sky
// it can see, `lit` how much of the sun reaches it, and `sheen` how much of its
// gloss is left.
fn reflected(
    colour: vec3f,
    roughness: f32,
    n: vec3f,
    view: vec3f,
    open: f32,
    lit: f32,
    sheen: f32,
) -> vec3f {
    let toward_sun = max(dot(n, frame.sun), 0.0);
    let toward_eye = max(dot(n, view), 0.05);
    let middle = normalize(view + frame.sun);
    // Gloss of the sun (GGX, with Hammon's approximation for its shadowing).
    let a = roughness * roughness;
    let facing = max(dot(n, middle), 0.0);
    let spread = facing * facing * (a * a - 1.0) + 1.0;
    let mirrored = 0.04 + 0.96 * pow(1.0 - max(dot(view, middle), 0.0), 5.0);
    let hidden = mix(2.0 * toward_sun * toward_eye, toward_sun + toward_eye, a);
    let gloss = a * a / (PI * spread * spread) * mirrored * 0.5 / max(hidden, 0.01);
    let sun = light.sun * toward_sun * lit * (colour / PI + gloss * sheen);
    // Gloss of the sky, as if all of it were as bright as that part of it.
    let grazing = 0.04 + max(0.96 - roughness, 0.0) * pow(1.0 - toward_eye, 5.0);
    let sky = skylight(reflect(-view, n)) * grazing * open * sheen / PI;
    return sun + sky + colour / PI * surroundings(n, open);
}

fn cascade_shadow(index: u32, world: vec3f, normal: vec3f) -> f32 {
    let cascade = frame.cascades[index];
    // Looking up a little off the surface keeps it from shading itself.
    let grazing = 1.0 - clamp(dot(normal, frame.sun), 0.0, 1.0);
    let lifted = world + normal * cascade.texel * (0.8 + 2.2 * grazing);
    let at = (cascade.matrix * vec4f(lifted, 1.0)).xyz;
    let uv = at.xy * vec2f(0.5, -0.5) + 0.5;
    let texel = 1.0 / vec2f(textureDimensions(shadow_maps));
    var lit = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let weight = f32((2 - abs(x)) * (2 - abs(y)));
            let offset = vec2f(f32(x), f32(y)) * 1.25 * texel;
            lit += weight
                * textureSampleCompareLevel(shadow_maps, shadow_sampler, uv + offset, index, at.z);
        }
    }
    return lit / 16.0;
}

// How much of the sun reaches a place, from 0 to 1.
fn sun_reaches(world: vec3f, normal: vec3f) -> f32 {
    let ahead = dot(world - frame.eye, frame.forward);
    var index = 0u;
    while index < 3u && ahead > frame.cascades[index].end {
        index++;
    }
    let lit = cascade_shadow(index, world, normal) * cloud_shadow(world);
    let end = frame.cascades[index].end;
    let blend = smoothstep(0.85 * end, end, ahead);
    if index == 3u || blend <= 0.0 {
        return lit;
    }
    return mix(lit, cascade_shadow(index + 1u, world, normal) * cloud_shadow(world), blend);
}

// The same for leaves, whose shadows hide behind so much detail that a few looks
// at the shadow map are enough.
fn sun_on_leaves(world: vec3f, normal: vec3f) -> f32 {
    let ahead = dot(world - frame.eye, frame.forward);
    var index = 0u;
    while index < 3u && ahead > frame.cascades[index].end {
        index++;
    }
    let cascade = frame.cascades[index];
    let lifted = world + normal * cascade.texel * 1.5 + frame.sun * cascade.texel * 1.5;
    let at = (cascade.matrix * vec4f(lifted, 1.0)).xyz;
    let uv = at.xy * vec2f(0.5, -0.5) + 0.5;
    let step = 0.8 / vec2f(textureDimensions(shadow_maps));
    var lit = 0.0;
    for (var i = 0; i < 4; i++) {
        let offset = vec2f(f32(i & 1) * 2.0 - 1.0, f32(i >> 1u) * 2.0 - 1.0) * step;
        lit += textureSampleCompareLevel(shadow_maps, shadow_sampler, uv + offset, index, at.z);
    }
    return lit * 0.25 * cloud_shadow(world);
}

// What is left of a colour after the air between it and the camera.
fn through_air(colour: vec3f, screen: vec2f, metres: f32) -> vec3f {
    if frame.haze == 0.0 {
        return colour;
    }
    let depth = sqrt(clamp(metres * 0.001 / AIR_REACH, 0.0, 1.0));
    // The first slice fades in from nothing at the camera.
    let near = clamp(depth * AIR_SLICES, 0.0, 1.0);
    let at = vec3f(screen, depth - 0.5 / AIR_SLICES);
    let air = textureSampleLevel(air_map, smooth_sampler, at, 0.0);
    return colour * mix(1.0, air.a, near) + air.rgb * near;
}

// How much of the sun the clouds let through at a place. It comes from a map of
// the ground below them, and only far outside the world is it worked out anew.
fn cloud_shadow(world: vec3f) -> f32 {
    if frame.clouds.x <= 0.0 || frame.sun.y <= 0.02 {
        return 1.0;
    }
    let below = world.xz - frame.sun.xz * (world.y / frame.sun.y);
    let at = below / cloud_map_side() + 0.5;
    if all(abs(at - 0.5) < vec2f(0.498)) {
        return 1.0 - 0.72 * textureSampleLevel(cloud_map, smooth_sampler, at, 0.0).r;
    }
    return 1.0 - 0.72 * cloud_cover(below + frame.sun.xz * (CLOUD_BASE / frame.sun.y));
}
