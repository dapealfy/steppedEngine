// Waterfalls: sheets of water that follow their arc, tear into strands on the
// way down, and end in mist where they land.

struct Sheet {
    @location(0) position: vec3f,
    @location(1) fallen: f32,
    @location(2) across: f32,
    @location(3) layer: f32,
    @location(4) fall: u32,
    @location(5) height: f32,
}

struct Falling {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) fallen: f32,
    @location(2) across: f32,
    @location(3) layer: f32,
    @location(4) @interpolate(flat) fall: u32,
    @location(5) height: f32,
}

@vertex
fn sheet(corner: Sheet) -> Falling {
    let fall = falls[corner.fall];
    let flight = sqrt(2.0 * corner.fallen / 9.81);
    // Water that left the lip together stays together, so it sways as one.
    let left = frame.time - flight;
    let sway = 0.5 * sin(left * 1.9 + corner.layer * 2.1) + 0.5 * sin(left * 3.3 + corner.across * 5.0 + corner.layer);
    let world = corner.position + vec3f(fall.ahead.x, 0.0, fall.ahead.y) * (sway * fall.turbulence * 0.035 * corner.fallen);
    return Falling(
        frame.view_projection * vec4f(world, 1.0),
        world,
        corner.fallen,
        corner.across,
        corner.layer,
        corner.fall,
        corner.height,
    );
}

// Falling water at a place of a sheet: how thick it is, its threads, and how much
// thicker it gets to the right. `u` are metres across, and `left` is when it went
// over the lip, in seconds. So it gets faster as it falls, and its strands longer.
fn strands(u: f32, left: f32, dx: vec2f, dy: vec2f) -> vec3f {
    let wide = vec2f(1.0 / 8.0, 1.0 / 1.5);
    let one = textureSampleGrad(foam_map, wave_sampler, vec2f(u, left) * wide, 1, dx * wide, dy * wide).rgb;
    // A second one at another size, or the picture would come back every eight metres.
    let close = vec2f(1.0 / 5.1, 1.0 / 1.17);
    let two = textureSampleGrad(foam_map, wave_sampler, vec2f(u, left) * close + vec2f(0.37, 0.61), 1, dx * close, dy * close).rgb;
    return vec3f(0.58 * one.r + 0.42 * two.r, 0.5 * (one.g + two.g), 0.62 * (one.b - 0.5) + 0.38 * (two.b - 0.5));
}

@fragment
fn shade_sheet(in: Falling) -> @location(0) vec4f {
    let fall = falls[in.fall];
    let share = in.fallen / max(in.height, 1.0);
    let flight = sqrt(2.0 * max(in.fallen, 0.0) / 9.81);
    let width = fall.width * (1.0 + 0.4 * share);
    let flat = vec2f((in.across - 0.5) * width, flight);
    let dx = dpdx(flat);
    let dy = dpdy(flat);
    // Air pushes it about, the more so the longer it has been falling.
    let left = flight - frame.time;
    let push = textureSampleLevel(foam_map, wave_sampler, vec2f(flat.x / 21.0 + 0.3 * in.layer, left * 0.23), 0, 3.0).b - 0.5;
    let u = flat.x + push * (0.3 + 1.5 * fall.turbulence) * flight + in.layer * 3.3;
    let it = strands(u, left + in.layer * 0.47, dx, dy);

    // At the lip it is still smooth between the white threads that the river brings
    // along. Then all of it whitens, and tears into strands.
    let brought = 0.92 * smoothstep(0.16, 0.42, it.x + 0.30 * (it.y - 0.5));
    let white = max(smoothstep(0.015, 0.13, share + 0.05 * (it.y - 0.5)), brought);
    let torn = smoothstep(0.04, 0.75, share) * (0.45 + 0.55 * fall.turbulence);
    let thin = mix(-0.25, 0.30 + 0.05 * in.layer - 0.10 * fall.flow, torn);
    var cover = smoothstep(thin, thin + 0.24, it.x + 0.22 * (it.y - 0.5));
    // Its edges fray into single threads.
    let edge = min(in.across, 1.0 - in.across) * width;
    cover *= smoothstep(0.0, 1.0, edge / (0.25 + 1.5 * share) + 1.7 * (it.x - 0.42));
    // At its foot it dissolves into spray.
    cover *= mix(0.62, 0.96, white) * (1.0 - 0.8 * smoothstep(0.88, 1.0, share));
    if cover < THINNEST { discard; }

    let world = in.world;
    let metres = distance(frame.eye, world);
    let view = (frame.eye - world) / metres;
    let ahead = vec3f(fall.ahead.x, 0.0, fall.ahead.y);
    let side = vec3f(-fall.ahead.y, 0.0, fall.ahead.x);
    // Thick strands stand out from thin ones, so they have a lit and a dark side.
    let n = normalize(ahead + vec3f(0.0, 0.35, 0.0) - side * it.z * 3.4 * white);
    let lit = sun_on_leaves(world, ahead);
    // Light goes into a cloud of drops and comes out on every side.
    let facing = 0.16 + 0.84 * clamp(0.5 * dot(n, frame.sun) + 0.5, 0.0, 1.0) * clamp(0.35 + dot(n, frame.sun), 0.0, 1.0);
    let behind = 0.7 * pow(max(dot(-view, frame.sun), 0.0), 3.0);
    // In the gaps between the strands it is darker, and what is thin is less white.
    let thick = smoothstep(0.10, 0.62, it.x + 0.30 * (it.y - 0.5));
    let shaded = mix(0.30, 1.0, thick);
    under_lamps(world, vec3f(0.0));
    let falling = light.sun * lit * (facing + behind) + surroundings(n, 0.8);
    let foam = falling / PI * mix(vec3f(0.42, 0.50, 0.50), vec3f(0.74, 0.77, 0.77), thick) * shaded;
    let clear = falling / PI * vec3f(0.09, 0.15, 0.12)
        + reflected_sky(normalize(vec3f(ahead.x, 0.8, ahead.z)), world) * (0.04 + 0.3 * fresnel(dot(n, view)));
    let screen = in.position.xy / vec2f(textureDimensions(solid));
    let colour = through_air(mix(clear, foam, white), screen, metres) * light.exposure;
    return vec4f(min(colour, vec3f(6.0e4)), clamp(cover, 0.0, 1.0));
}

// Spray and mist. Each waterfall throws the same number of puffs. Most are spray:
// small, quick, and pulled down again. The others are mist, which rises and
// drifts away.
const MIST = 72u;

struct Mist {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) corner: vec2f,
    @location(2) strength: f32,
    // Where in the picture of clouds it looks.
    @location(3) picture: vec2f,
    @location(4) size: f32,
}

@vertex
fn mist(@builtin(vertex_index) index: u32, @builtin(instance_index) drop: u32) -> Mist {
    let fall = falls[drop / MIST];
    let own = drop % MIST;
    let seed = vec2i(i32(own), i32(fall.seed));
    let spray = own % 3u != 0u;
    let life = select(4.0 + 4.0 * hash(seed), 0.9 + 0.7 * hash(seed), spray);
    let turns = frame.time / life + hash(seed + vec2i(91, 7));
    let age = fract(turns);
    // Every time it comes back it is another one.
    let again = seed + vec2i(i32(floor(turns)) * 57, 13);
    let luck = vec4f(hash(again), hash(again + vec2i(17, 203)), hash(again + vec2i(331, 5)), hash(again + vec2i(5, 77)));
    let ahead = vec3f(fall.ahead.x, 0.0, fall.ahead.y);
    let right = vec3f(-fall.ahead.y, 0.0, fall.ahead.x);
    let foot = vec3f(fall.lip.x, fall.top - fall.height + 0.6, fall.lip.y) + ahead * fall.reach;
    let force = 0.35 + 0.65 * fall.flow;
    let aside = luck.x * 2.0 - 1.0;
    var middle = foot;
    var size = 0.0;
    var strength = 0.0;
    if spray {
        // Thrown up where the water lands, and back down in an arc.
        let seconds = age * life;
        let up = (2.0 + 0.10 * fall.height) * (0.5 + 0.8 * luck.z) * force;
        middle += right * aside * (0.55 * fall.width + 1.6 * seconds)
            + ahead * ((luck.y - 0.25) * 1.2 + (0.5 + 2.4 * luck.y) * seconds)
            + vec3f(0.0, up * seconds - 2.6 * seconds * seconds, 0.0);
        size = (0.45 + 0.012 * fall.height) * (0.7 + 1.5 * age) * (0.7 + 0.8 * luck.w);
        strength = smoothstep(0.0, 0.12, age) * (1.0 - age) * (0.22 + 0.32 * fall.flow);
    } else {
        // The falling water pushes air out in front of it, and the mist with it.
        middle += right * aside * (0.5 * fall.width + (1.0 + 0.10 * fall.height) * age)
            + ahead * ((0.1 + luck.y) * (1.0 + 0.20 * fall.height) * age * force)
            + vec3f(0.0, 0.8 + (0.3 + 0.7 * luck.z) * (1.0 + 0.20 * fall.height) * (1.0 - (1.0 - age) * (1.0 - age)) * force, 0.0);
        size = (1.0 + 0.045 * fall.height) * (0.8 + 1.7 * age) * (0.7 + 0.6 * luck.w);
        strength = sin(age * PI) * (1.0 - age) * (0.05 + 0.13 * fall.flow);
    }
    let corner = vec2f(f32(index & 1u), f32((index >> 1u) & 1u)) * 2.0 - 1.0;
    // It always faces the camera.
    let world = middle + (normalize(frame.right) * corner.x + normalize(frame.up) * corner.y) * size;
    return Mist(frame.view_projection * vec4f(world, 1.0), world, corner, strength,
        luck.xy * 7.0 + corner * (0.03 + 0.05 * size) + vec2f(0.0, age * 0.06), size);
}

@fragment
fn shade_mist(in: Mist) -> @location(0) vec4f {
    let round = 1.0 - smoothstep(0.0, 1.0, length(in.corner));
    let cloud = textureSampleLevel(foam_map, wave_sampler, in.picture, 0, 1.0).b;
    var cover = in.strength * round * smoothstep(0.25, 0.80, cloud + 0.30 * round);
    // It has no edge where it touches the rock or the pool.
    let screen = in.position.xy / vec2f(textureDimensions(solid));
    let behind = frame.clouds.z / max(textureLoad(solid_depth, vec2i(in.position.xy), 0), 1e-7);
    let here = frame.clouds.z / in.position.z;
    cover *= smoothstep(0.0, 0.8 * in.size, behind - here) * smoothstep(0.4, 3.0, here);
    if cover < THINNEST { discard; }
    let metres = distance(frame.eye, in.world);
    let view = (frame.eye - in.world) / metres;
    let lit = sun_on_leaves(in.world, vec3f(0.0, 1.0, 0.0));
    let through = 0.42 + 1.6 * pow(max(dot(-view, frame.sun), 0.0), 6.0);
    under_lamps(in.world, vec3f(0.0));
    let falling = light.sun * lit * through + (skylight(vec3f(0.0, 1.0, 0.0)) + from_lamps(vec3f(0.0, 1.0, 0.0))) * 0.8;
    let colour = through_air(falling / PI * vec3f(0.80, 0.83, 0.85), screen, metres) * light.exposure;
    return vec4f(colour, cover);
}
