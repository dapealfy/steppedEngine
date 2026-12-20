// Rivers and the pools below waterfalls: water that flows, with white water
// where it is fast, along its banks and where a waterfall lands.

struct Flowing {
    @location(0) position: vec3f,
    @location(1) along: f32,
    @location(2) velocity: vec2f,
    @location(3) across: f32,
    @location(4) foam: f32,
}

struct River {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) velocity: vec2f,
    @location(2) across: f32,
    @location(3) foam: f32,
}

@vertex
fn river(corner: Flowing) -> River {
    return River(
        frame.view_projection * vec4f(corner.position, 1.0),
        corner.position,
        corner.velocity,
        corner.across,
        corner.foam,
    );
}

// Ripples carried along by the water. Two copies take turns, so that the
// pattern never stretches out (flow maps, Vlachos 2010).
fn carried(p: vec2f, velocity: vec2f, metres: f32) -> vec3f {
    let time = frame.time * 0.35;
    var lean = vec2f(0.0);
    var froth = 0.0;
    for (var copy = 0; copy < 2; copy++) {
        let phase = fract(time + 0.5 * f32(copy));
        let weight = 1.0 - abs(2.0 * phase - 1.0);
        let moved = p - velocity * (phase - 0.5) * 2.0 / 0.35;
        lean += weight * ripples(moved + f32(copy) * 7.1, metres) * 1.6;
        // Foam is drawn out into streaks along the flow.
        let way = normalize(velocity + vec2f(1e-4, 0.0));
        let streak = vec2f(dot(moved, way) / 1.4, dot(moved, vec2f(-way.y, way.x)) / 0.55);
        // And it boils up in patches that come and go.
        let boil = patches(moved / 2.2 + vec2f(frame.time * 0.13, 0.0));
        let fine = patches(streak + f32(copy) * 3.3) * 0.45 + patches(streak * 2.7 + 5.0) * 0.3 + boil * 0.25;
        froth += weight * fine;
    }
    return vec3f(lean, froth);
}

@fragment
fn shade_river(in: River) -> @location(0) vec4f {
    // Rivers in the tropics carry earth: they are murky, green and brown.
    let absorbed = vec3f(0.55, 0.42, 0.65);
    let bottom = vec3f(0.14, 0.12, 0.08);
    let deep = vec3f(0.032, 0.040, 0.022);
    let world = in.world;
    let offset = frame.eye - world;
    let metres = length(offset);
    let view = offset / metres;
    let depth = world.y - ground_below(world.xz);

    let moving = carried(world.xz, in.velocity, metres);
    let speed = length(in.velocity);
    // Fast water is rough, and scatters what it would mirror.
    let rough = 1.0 + 0.7 * speed;
    let normal = normalize(vec3f(-moving.x * rough, 1.0, -moving.y * rough));
    let facing = max(dot(normal, view), 0.02);
    let mirrored = (0.02 + 0.98 * pow(1.0 - facing, 5.0)) * mix(1.0, 0.45, clamp(speed / 5.0, 0.0, 1.0));

    let lit = sun_reaches(world, vec3f(0.0, 1.0, 0.0));
    let arriving = light.sun * max(frame.sun.y, 0.0) * lit + skylight(vec3f(0.0, 1.0, 0.0));
    let path = max(depth, 0.0) * 1.8;
    let left = exp(-absorbed * path);
    let under = arriving / PI * (bottom * left + deep * (1.0 - left));
    var away = reflect(-view, normal);
    away.y = max(away.y, 0.02);
    let sky = sky_light(sky_map, smooth_sampler, normalize(away));
    var colour = under * (1.0 - mirrored) + sky * mirrored;

    // White water: where it is fast, at the banks, and where it falls in.
    let bank = smoothstep(0.8, 1.15, abs(in.across));
    let white = clamp(in.foam + 0.18 * bank + 0.02 * speed, 0.0, 1.0);
    // Even in rapids, foam comes in streaks and patches.
    let froth = smoothstep(0.92 - 0.55 * white, 1.0 - 0.45 * white, moving.z) * min(1.0, 0.3 + white);
    let foam = arriving / PI * vec3f(0.80, 0.82, 0.80) * (0.75 + 0.25 * moving.z);
    colour = mix(colour, foam, froth * 0.95);

    let clip = frame.view_projection * vec4f(world, 1.0);
    let screen = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
    colour = through_air(colour, screen, metres) * light.exposure;
    // Thins out where it meets the land.
    let solid = max(smoothstep(0.0, 0.25, depth), froth * smoothstep(-0.05, 0.1, depth));
    return vec4f(min(colour, vec3f(6.0e4)), solid);
}
