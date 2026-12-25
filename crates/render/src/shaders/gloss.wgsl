// Gloss and mirrors on cars and props. Needs light.wgsl and noise.wgsl.

// What stands in a street sees of its surroundings along a ray: the sky, the ground, and
// between them the dark outline of trees and houses.
fn mirrored(ray: vec3f, world: vec3f, roughness: f32) -> vec3f {
    let spread = roughness * roughness;
    // Around it there is mostly asphalt, which is greyer than the rest of the island.
    let earth = light.ground.rgb / PI;
    let road = mix(vec3f(dot(earth, vec3f(0.2126, 0.7152, 0.0722))), earth, 0.3);
    let ground = road * mix(0.62, 0.26, smoothstep(0.0, 0.75, -ray.y));
    // All around without a seam.
    let turn = normalize(ray.xz + vec2f(1e-5, 0.0));
    let far = world.xz * 0.016;
    let outline = 0.05 + 0.13 * patches(turn * 2.4 + vec2f(0.0, 3.0) + far) + 0.05 * patches(turn * 11.0 + vec2f(0.0, 9.0) + far * 3.0);
    let things = road * vec3f(0.20, 0.22, 0.20);
    let sky = roughly_reflected_sky(normalize(vec3f(ray.x, max(ray.y, 0.02), ray.z)), world, spread);
    let blur = 0.012 + 0.6 * spread;
    let above = smoothstep(outline - blur, outline + blur, ray.y);
    let below = 1.0 - smoothstep(-0.03 - blur, 0.01 + blur, ray.y);
    return mix(mix(things, sky, above), ground, below);
}

// The same for a surface of any roughness. Rough ones see all of it at once.
fn seen_in(ray: vec3f, world: vec3f, roughness: f32) -> vec3f {
    let rough = smoothstep(0.30, 0.65, roughness);
    let all = surroundings(ray, 1.0) / PI;
    if rough >= 1.0 {
        return all;
    }
    return mix(mirrored(ray, world, roughness), all, rough);
}

// The gloss of the sun (GGX, with Hammon's approximation for its shadowing).
fn sun_gloss(n: vec3f, view: vec3f, roughness: f32) -> f32 {
    let toward_sun = max(dot(n, frame.sun), 0.0);
    let toward_eye = max(dot(n, view), 0.05);
    let facing = max(dot(n, normalize(view + frame.sun)), 0.0);
    let a = roughness * roughness;
    let spread = facing * facing * (a * a - 1.0) + 1.0;
    let hidden = mix(2.0 * toward_sun * toward_eye, toward_sun + toward_eye, a);
    return min(a * a / (PI * spread * spread) * 0.5 / max(hidden, 0.01), 60.0) * toward_sun;
}

fn fresnel(least: vec3f, facing: f32) -> vec3f {
    return least + (1.0 - least) * pow(1.0 - clamp(facing, 0.0, 1.0), 5.0);
}

// The normal turned towards the camera if this is the back of the surface.
fn toward(normal: vec3f, world: vec3f, view: vec3f) -> vec3f {
    let flat_side = cross(dpdx(world), dpdy(world));
    let faces = flat_side * select(-1.0, 1.0, dot(flat_side, view) > 0.0);
    return normalize(select(-normal, normal, dot(normal, faces) >= 0.0));
}

fn on_screen(world: vec3f) -> vec2f {
    let clip = frame.view_projection * vec4f(world, 1.0);
    return clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
}
