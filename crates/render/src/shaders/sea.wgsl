// Draws the sea as a plain, slightly rippled surface. Waves come later.

@group(1) @binding(0) var heights: texture_2d<f32>;

const RINGS = 48u;
const SPOKES = 96u;
// Radius of the Earth, in metres.
const EARTH = 6.36e6;

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
}

// Rings around the camera, from under it to beyond the horizon. Around the
// world the sea is flat like the ground; further out it bends with the Earth.
@vertex
fn sea(@builtin(vertex_index) index: u32) -> Varyings {
    var corners = array<vec2u, 6>(
        vec2u(0, 0), vec2u(1, 0), vec2u(0, 1), vec2u(0, 1), vec2u(1, 0), vec2u(1, 1),
    );
    let quad = index / 6u;
    let corner = corners[index % 6u];
    let ring = quad / SPOKES + corner.x;
    let spoke = quad % SPOKES + corner.y;
    let radius = select(2.0 * pow(1.265, f32(ring)), 0.0, ring == 0u);
    let angle = f32(spoke) / f32(SPOKES) * 2.0 * PI;
    let p = frame.eye.xz + radius * vec2f(cos(angle), sin(angle));
    let flat_until = length(frame.eye.xz) + 1.5 * frame.half_size;
    let beyond = max(radius - flat_until, 0.0);
    let world = vec3f(p.x, frame.sea - beyond * beyond / (2.0 * EARTH), p.y);
    return Varyings(frame.view_projection * vec4f(world, 1.0), world);
}

fn sea_floor(p: vec2f) -> f32 {
    let last = vec2i(textureDimensions(heights)) - 1;
    let at = (p + frame.half_size) / frame.spacing;
    let cell = clamp(vec2i(floor(at)), vec2i(0), last - 1);
    let f = clamp(at - vec2f(cell), vec2f(0.0), vec2f(1.0));
    let north = mix(
        textureLoad(heights, cell, 0).r,
        textureLoad(heights, cell + vec2i(1, 0), 0).r,
        f.x,
    );
    let south = mix(
        textureLoad(heights, cell + vec2i(0, 1), 0).r,
        textureLoad(heights, cell + vec2i(1, 1), 0).r,
        f.x,
    );
    return mix(north, south, f.y);
}

// How the surface leans. Ripples too small to see are left out.
fn ripples(p: vec2f, metres: f32) -> vec2f {
    var lean = vec2f(0.0);
    var wide = 37.0;
    for (var i = 0; i < 4; i++) {
        let seen = 1.0 - smoothstep(120.0, 420.0, metres / wide);
        lean += (patches_and_slope(p / wide + f32(i) * 17.3).yz) * 0.028 * seen;
        wide *= 0.37;
    }
    return lean;
}

@fragment
fn shade_sea(in: Varyings) -> @location(0) vec4f {
    // Red light is gone after a few metres of water, blue light much later.
    const ABSORBED = vec3f(0.30, 0.055, 0.032);
    const SAND = vec3f(0.42, 0.37, 0.27);
    const DEEP = vec3f(0.005, 0.034, 0.058);

    let world = in.world;
    let offset = frame.eye - world;
    let metres = length(offset);
    let view = offset / metres;

    // The sea floor at the edge of the world continues outside it.
    let depth = frame.sea - sea_floor(clamp(world.xz, vec2f(-frame.half_size), vec2f(frame.half_size)));

    let lean = ripples(world.xz, metres);
    let normal = normalize(vec3f(-lean.x, 1.0, -lean.y));
    let facing = max(dot(normal, view), 0.02);
    let mirrored = 0.02 + 0.98 * pow(1.0 - facing, 5.0);

    let lit = sun_reaches(world, vec3f(0.0, 1.0, 0.0));
    let arriving = light.sun * max(frame.sun.y, 0.0) * lit + skylight(vec3f(0.0, 1.0, 0.0));
    // Light goes down to the sand and comes back up at a slant.
    let path = max(depth, 0.0) * (1.0 + 1.0 / sqrt(1.0 - 0.56 * (1.0 - view.y * view.y)));
    let left = exp(-ABSORBED * path);
    let under = arriving / PI * (SAND * left + DEEP * (1.0 - left));

    var away = reflect(-view, normal);
    away.y = max(away.y, 0.02);
    let sky = sky_light(sky_map, smooth_sampler, normalize(away));

    // The sun glitters on ripples. Far away they blur into a wide band.
    let middle = normalize(view + frame.sun);
    let rough = mix(0.0025, 0.02, smoothstep(50.0, 3000.0, metres));
    let spread = dot(normal, middle) * dot(normal, middle) * (rough - 1.0) + 1.0;
    let glitter = light.sun * lit * rough / (PI * spread * spread) * mirrored / (4.0 * facing);

    var colour = under * (1.0 - mirrored) + sky * mirrored + min(glitter, vec3f(40.0));
    let clip = frame.view_projection * vec4f(world, 1.0);
    let screen = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
    colour = through_air(colour, screen, metres);
    // The air map ends at 12 km. Beyond that the sky map knows better.
    let haze = sky_light(sky_map, smooth_sampler, -view);
    colour = mix(colour, haze, smoothstep(5000.0, 12000.0, metres));

    // Thins out where it meets the land.
    let solid = smoothstep(0.0, 0.5, depth);
    colour = with_brush(min(colour * light.exposure, vec3f(6.0e4)), world.xz);
    return vec4f(colour, solid);
}
