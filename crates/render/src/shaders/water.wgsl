// Draws the sea and the lakes as plain, slightly rippled surfaces. Waves come later.

@group(1) @binding(0) var heights: texture_2d<f32>;

const RINGS = 48u;
const SPOKES = 96u;
// Radius of the Earth, in metres.
const EARTH = 6.36e6;

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    // Height of the surface, which the sea keeps even where it bends with the Earth.
    @location(1) @interpolate(flat) level: f32,
    // 1 for lakes, 0 for the sea.
    @location(2) @interpolate(flat) fresh: f32,
}

// A piece of a lake, from its north-western to its south-eastern corner.
struct Strip {
    @location(0) low: vec2f,
    @location(1) high: vec2f,
    @location(2) level: f32,
}

@vertex
fn lake(@builtin(vertex_index) index: u32, strip: Strip) -> Varyings {
    var corners = array<vec2f, 6>(
        vec2f(0.0, 0.0), vec2f(1.0, 0.0), vec2f(0.0, 1.0),
        vec2f(0.0, 1.0), vec2f(1.0, 0.0), vec2f(1.0, 1.0),
    );
    let p = mix(strip.low, strip.high, corners[index]);
    let world = vec3f(p.x, strip.level, p.y);
    return Varyings(frame.view_projection * vec4f(world, 1.0), world, strip.level, 1.0);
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
    return Varyings(frame.view_projection * vec4f(world, 1.0), world, frame.sea, 0.0);
}

fn ground_below(p: vec2f) -> f32 {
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
fn shade_water(in: Varyings) -> @location(0) vec4f {
    // Sand under the sea, and mud under lakes.
    let bottom = mix(vec3f(0.42, 0.37, 0.27), vec3f(0.17, 0.15, 0.10), in.fresh);
    let deep = mix(vec3f(0.005, 0.034, 0.058), vec3f(0.006, 0.026, 0.030), in.fresh);

    let world = in.world;
    let offset = frame.eye - world;
    let metres = length(offset);
    let view = offset / metres;

    // The sea floor at the edge of the world continues outside it. Where land
    // reaches the edge, the sea beyond it still has some depth.
    let inside = all(abs(world.xz) <= vec2f(frame.half_size));
    var depth = in.level - ground_below(clamp(world.xz, vec2f(-frame.half_size), vec2f(frame.half_size)));
    if !inside {
        depth = max(depth, 6.0);
    }

    // Red light is gone after a few metres of water, blue light much later. In
    // lakes and shallow bays the plants take some of the blue.
    let bay = vec3f(0.32, 0.062, 0.085);
    let open_sea = vec3f(0.30, 0.055, 0.032);
    let salty = mix(bay, open_sea, smoothstep(5.0, 22.0, depth));
    let absorbed = mix(salty, vec3f(0.42, 0.16, 0.22), in.fresh);

    let lean = ripples(world.xz, metres);
    let normal = normalize(vec3f(-lean.x, 1.0, -lean.y));
    let facing = max(dot(normal, view), 0.02);
    let mirrored = 0.02 + 0.98 * pow(1.0 - facing, 5.0);

    let lit = sun_reaches(world, vec3f(0.0, 1.0, 0.0));
    let arriving = light.sun * max(frame.sun.y, 0.0) * lit + skylight(vec3f(0.0, 1.0, 0.0));
    // Light goes down to the sand and comes back up at a slant.
    let path = max(depth, 0.0) * (1.0 + 1.0 / sqrt(1.0 - 0.56 * (1.0 - view.y * view.y)));
    let left = exp(-absorbed * path);
    let under = arriving / PI * (bottom * left + deep * (1.0 - left));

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
    colour = mix(colour, haze, smoothstep(5000.0, 12000.0, metres) * frame.haze);

    // Waves break on the shore of the sea, in bands that run up the beach.
    if in.fresh == 0.0 {
        let shallow = 1.0 - smoothstep(0.0, 1.8, depth);
        if shallow > 0.0 {
            let wobble = patches(world.xz / 9.0) * 2.5 + patches(world.xz / 2.3) * 0.8;
            let band = sin(depth * 5.0 - frame.time * 1.1 + wobble);
            let froth = patches(world.xz / 0.6 + vec2f(frame.time * 0.2, 0.0));
            let foam = shallow * smoothstep(0.35, 0.9, band + 0.6 * froth - 0.3)
                + smoothstep(0.35, 0.0, depth) * smoothstep(0.3, 0.7, froth);
            let white = arriving / PI * vec3f(0.85, 0.87, 0.86);
            colour = mix(colour, through_air(white, screen, metres), clamp(foam, 0.0, 0.95));
        }
    }
    // Thins out where it meets the land.
    let solid = smoothstep(0.0, 0.5, depth);
    colour = with_brush(min(colour * light.exposure, vec3f(6.0e4)), world.xz);
    return vec4f(colour, solid);
}
