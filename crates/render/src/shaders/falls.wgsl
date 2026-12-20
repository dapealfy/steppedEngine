// Waterfalls: sheets of water that follow their arc and break into streaks, and
// spray and mist where they land.

@group(1) @binding(10) var<storage, read> falls: array<Fall>;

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
    // The water sways a little, more where it is turbulent.
    let sway = sin(frame.time * 1.7 + corner.across * 6.0 + corner.layer * 2.0) * fall.turbulence * 0.08
        * corner.fallen;
    let world = corner.position + vec3f(fall.ahead.x, 0.0, fall.ahead.y) * sway;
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

@fragment
fn shade_sheet(in: Falling) -> @location(0) vec4f {
    let fall = falls[in.fall];
    let share = in.fallen / max(in.height, 1.0);
    // Streaks that run down faster than the water seems to, as in a photograph.
    let speed = 4.0 + 9.0 * fall.flow;
    let u = in.across * fall.width * (1.0 + share * 0.5);
    let v = in.fallen / 3.0 - frame.time * speed / 3.0 + in.layer * 13.7;
    let streaks = patches(vec2f(u * 1.9 + in.layer * 5.0, v * 0.25)) * 0.55
        + patches(vec2f(u * 6.5, v * 0.7)) * 0.3
        + patches(vec2f(u * 18.0, v * 1.6)) * 0.15;
    // Lower down it breaks up, more so when it is turbulent and thin.
    let breaking = share * (0.35 + 0.65 * fall.turbulence) * (1.2 - 0.5 * fall.flow);
    var cover = smoothstep(0.25 + 0.45 * breaking, 0.6 + 0.3 * breaking, streaks);
    cover *= mix(0.95, 0.75, in.layer / 2.0);
    // Its edges fray.
    let edge = min(in.across, 1.0 - in.across);
    cover *= smoothstep(0.0, 0.08 + 0.12 * share, edge + 0.06 * (streaks - 0.5));
    // At the lip it is clear and smooth, then it turns white.
    cover *= mix(0.55, 1.0, smoothstep(0.0, 0.12, share));

    let world = in.world;
    let offset = frame.eye - world;
    let metres = length(offset);
    let lit = sun_reaches(world, vec3f(0.0, 1.0, 0.0));
    let arriving = light.sun * max(frame.sun.y, 0.0) * lit * 0.9 + skylight(vec3f(0.0, 1.0, 0.0));
    let white = vec3f(0.80, 0.84, 0.85) * (0.7 + 0.4 * streaks);
    var colour = arriving / PI * white;
    let clip = frame.view_projection * vec4f(world, 1.0);
    let screen = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
    colour = through_air(colour, screen, metres) * light.exposure;
    return vec4f(colour, clamp(cover, 0.0, 1.0));
}

// Spray and mist. Each waterfall throws the same number of drops of mist,
// which rise and drift away and come back.
const MIST = 160u;

struct Mist {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) corner: vec2f,
    @location(2) strength: f32,
}

@vertex
fn mist(@builtin(vertex_index) index: u32, @builtin(instance_index) drop: u32) -> Mist {
    let fall = falls[drop / MIST];
    let own = drop % MIST;
    let seed = vec2i(i32(own), i32(fall.seed));
    let luck = vec4f(hash(seed), hash(seed + vec2i(91, 7)), hash(seed + vec2i(17, 203)), hash(seed + vec2i(331, 5)));
    let life = 4.0 + 5.0 * luck.x;
    let age = fract(frame.time / life + luck.y);
    let ahead = vec3f(fall.ahead.x, 0.0, fall.ahead.y);
    let right = vec3f(-fall.ahead.y, 0.0, fall.ahead.x);
    let landing = vec3f(fall.lip.x, fall.top - fall.height + 0.6, fall.lip.y) + ahead * fall.reach;
    let strength_of_fall = 0.35 + 0.65 * fall.flow;
    // Out from where the water lands, upwards, and then away with the air.
    let spread = (0.5 * fall.width + 3.0) * (0.3 + 1.2 * age) * strength_of_fall;
    let around = (luck.z * 2.0 - 1.0) * spread;
    let rise = (2.0 + 0.25 * fall.height) * age * (0.4 + 0.6 * luck.w) * strength_of_fall;
    let middle = landing + right * around + ahead * (spread * 0.6 * luck.w) + vec3f(0.0, rise, 0.0);
    let size = (1.0 + 0.06 * fall.height) * (0.5 + 1.2 * age) * strength_of_fall;
    var corners = array<vec2f, 6>(
        vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0),
        vec2f(-1.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
    );
    let corner = corners[index];
    // It always faces the camera.
    let world = middle + (frame.right * corner.x + frame.up * corner.y) * size
        / length(frame.right) * 0.7;
    // Many of them overlap, so each one is faint.
    let strength = sin(age * PI) * (0.012 + 0.02 * fall.flow);
    return Mist(frame.view_projection * vec4f(world, 1.0), world, corner, strength);
}

@fragment
fn shade_mist(in: Mist) -> @location(0) vec4f {
    let round = 1.0 - smoothstep(0.2, 1.0, length(in.corner));
    let metres = length(frame.eye - in.world);
    let arriving = light.sun * max(frame.sun.y, 0.0) + skylight(vec3f(0.0, 1.0, 0.0));
    var colour = arriving / PI * vec3f(0.85, 0.88, 0.9);
    let clip = frame.view_projection * vec4f(in.world, 1.0);
    let screen = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
    colour = through_air(colour, screen, metres) * light.exposure;
    return vec4f(colour, round * in.strength);
}

// The rock around a waterfall is wet and dark, and moss grows on it. Returns how
// wet a place is, from 0 to 1.
fn spray_at(world: vec3f) -> f32 {
    var wet = 0.0;
    for (var i = 0u; i < arrayLength(&falls); i++) {
        let fall = falls[i];
        if fall.height <= 0.0 {
            continue;
        }
        let landing = fall.lip + fall.ahead * fall.reach;
        let reach = 0.5 * fall.width + 0.6 * fall.height + 8.0;
        let flat = distance(world.xz, landing) / reach;
        let low = world.y - (fall.top - fall.height);
        let above = smoothstep(fall.height + 4.0, 0.3 * fall.height, low);
        wet = max(wet, (1.0 - smoothstep(0.35, 1.0, flat)) * above);
    }
    return wet;
}
