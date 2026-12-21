// Fills the maps that make the sky cheap to draw. The first two describe the
// air itself and never change; the rest follow the sun and the camera.

struct Light {
    sun: vec3f,
    exposure: f32,
    ground: vec4f,
    sky: array<vec4f, 9>,
}

@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var transmittance_map: texture_2d<f32>;
@group(0) @binding(3) var bounced_map: texture_2d<f32>;
@group(0) @binding(4) var sky_map: texture_2d<f32>;
@group(0) @binding(5) var flat_map: texture_storage_2d<rgba16float, write>;
@group(0) @binding(6) var deep_map: texture_storage_3d<rgba16float, write>;
@group(0) @binding(7) var<storage, read_write> light: Light;

@compute @workgroup_size(8, 8)
fn fill_transmittance(@builtin(global_invocation_id) id: vec3u) {
    const STEPS = 40;
    let uv = (vec2f(id.xy) + 0.5) / vec2f(textureDimensions(flat_map));
    // The inverse of `transmittance_uv`.
    let longest = sqrt(horizon_squared(AIR));
    let horizon = uv.y * longest;
    let altitude = horizon * horizon / (sqrt(horizon * horizon + GROUND * GROUND) + GROUND);
    let nearest = AIR - altitude;
    let distance = nearest + uv.x * (horizon + longest - nearest);
    let r = GROUND + altitude;
    let rise = (longest * longest - horizon * horizon - distance * distance)
        / max(2.0 * r * distance, 1e-4);

    var depth = vec3f(0.0);
    let step = distance / f32(STEPS);
    for (var i = 0; i < STEPS; i++) {
        let at = altitude_after(altitude, clamp(rise, -1.0, 1.0), (f32(i) + 0.5) * step);
        depth += air_at(at).extinction * step;
    }
    textureStore(flat_map, id.xy, vec4f(exp(-depth), 1.0));
}

// How thick the clouds are between the sun and every place at sea level.
@compute @workgroup_size(8, 8)
fn fill_clouds(@builtin(global_invocation_id) id: vec3u) {
    let uv = (vec2f(id.xy) + 0.5) / vec2f(textureDimensions(flat_map));
    let below = (uv - 0.5) * cloud_map_side();
    let up = CLOUD_BASE / max(frame.sun.y, 0.02);
    textureStore(flat_map, id.xy, vec4f(cloud_cover(below + frame.sun.xz * up)));
}

const BOUNCED_SIZE = 32.0;

// Light that has scattered more than once, the same from every side.
fn bounced(altitude: f32, sun_rise: f32) -> vec3f {
    let at = vec2f(sun_rise * 0.5 + 0.5, altitude / AIR);
    let uv = (clamp(at, vec2f(0.0), vec2f(1.0)) * (BOUNCED_SIZE - 1.0) + 0.5) / BOUNCED_SIZE;
    return textureSampleLevel(bounced_map, smooth_sampler, uv, 0.0).rgb;
}

@compute @workgroup_size(8, 8)
fn fill_bounced(@builtin(global_invocation_id) id: vec3u) {
    const SIDE = 8;
    const STEPS = 20;
    let at = vec2f(id.xy) / (BOUNCED_SIZE - 1.0);
    let sun_rise = at.x * 2.0 - 1.0;
    let altitude = clamp(at.y * AIR, 0.001, AIR - 0.001);
    let sun = vec3f(sqrt(max(1.0 - sun_rise * sun_rise, 0.0)), sun_rise, 0.0);

    var once = vec3f(0.0);
    var again = vec3f(0.0);
    for (var i = 0; i < SIDE * SIDE; i++) {
        let rise = (f32(i / SIDE) + 0.5) / f32(SIDE) * 2.0 - 1.0;
        let angle = (f32(i % SIDE) + 0.5) / f32(SIDE) * 2.0 * PI;
        let level = sqrt(1.0 - rise * rise);
        let between = dot(vec3f(level * cos(angle), rise, level * sin(angle)), sun);

        let ground = to_ground(altitude, rise);
        let distance = select(to_top(altitude, rise), ground, ground >= 0.0);
        let step = distance / f32(STEPS);
        var through = vec3f(1.0);
        for (var j = 0; j < STEPS; j++) {
            let along = (f32(j) + 0.5) * step;
            let here = altitude_after(altitude, rise, along);
            let air = air_at(here);
            let scattered = air.rayleigh + air.mie;
            let toward_sun = rise_after(altitude, rise, along, sun_rise, between);
            let source = scattered * sunlight(transmittance_map, smooth_sampler, here, toward_sun)
                / (4.0 * PI);
            let passed = exp(-air.extinction * step);
            let share = through * (1.0 - passed) / max(air.extinction, vec3f(1e-7));
            once += source * share;
            again += scattered * share;
            through *= passed;
        }
        if ground >= 0.0 {
            let toward_sun = rise_after(altitude, rise, ground, sun_rise, between);
            let reflected = GROUND_ALBEDO / PI * max(toward_sun, 0.0);
            once += through * reflected * sunlight(transmittance_map, smooth_sampler, 0.0, toward_sun);
        }
    }
    let count = f32(SIDE * SIDE);
    // Each further bounce is a fixed share of the last, which adds up to this.
    textureStore(flat_map, id.xy, vec4f(once / count / (1.0 - again / count), 1.0));
}

struct Passage {
    light: vec3f,
    through: vec3f,
}

// Follows a ray from one distance to another and adds what the air does on the way.
fn pass_through(
    start: Passage,
    altitude: f32,
    rise: f32,
    between: f32,
    from_distance: f32,
    to_distance: f32,
) -> Passage {
    let step = to_distance - from_distance;
    let along = from_distance + 0.5 * step;
    let here = altitude_after(altitude, rise, along);
    let air = air_at(here);
    let toward_sun = rise_after(altitude, rise, along, frame.sun.y, between);
    let direct = (air.rayleigh * rayleigh_phase(between) + air.mie * mie_phase(between))
        * sunlight(transmittance_map, smooth_sampler, here, toward_sun);
    let source = direct + (air.rayleigh + air.mie) * bounced(here, toward_sun);
    let passed = exp(-air.extinction * step);
    let share = start.through * (1.0 - passed) / max(air.extinction, vec3f(1e-7));
    return Passage(start.light + source * share, start.through * passed);
}

@compute @workgroup_size(8, 8)
fn fill_sky(@builtin(global_invocation_id) id: vec3u) {
    const STEPS = 32;
    if any(vec2f(id.xy) >= SKY_SIZE) {
        return;
    }
    let altitude = camera_altitude();
    // The inverse of `sky_uv`.
    let uv = vec2f(id.xy) / (SKY_SIZE - 1.0);
    let below = acos(clamp(sqrt(horizon_squared(altitude)) / (GROUND + altitude), 0.0, 1.0));
    let above = PI - below;
    var angle = 0.0;
    if uv.y < 0.5 {
        angle = above * (1.0 - pow(1.0 - 2.0 * uv.y, 2.0));
    } else {
        angle = above + below * pow(2.0 * uv.y - 1.0, 2.0);
    }
    let rise = cos(angle);
    let side = 1.0 - 2.0 * uv.x * uv.x;
    let between = rise * frame.sun.y
        + sqrt(max(1.0 - rise * rise, 0.0)) * length(frame.sun.xz) * side;

    let ground = to_ground(altitude, rise);
    let hits_ground = uv.y >= 0.5 && ground >= 0.0;
    let distance = select(to_top(altitude, rise), ground, hits_ground);
    var passage = Passage(vec3f(0.0), vec3f(1.0));
    for (var i = 0; i < STEPS; i++) {
        let start = pow(f32(i) / f32(STEPS), 2.0) * distance;
        let end = pow(f32(i + 1) / f32(STEPS), 2.0) * distance;
        passage = pass_through(passage, altitude, rise, between, start, end);
    }
    var total = passage.light;
    if hits_ground {
        let toward_sun = rise_after(altitude, rise, ground, frame.sun.y, between);
        let direct = max(toward_sun, 0.0) * sunlight(transmittance_map, smooth_sampler, 0.0, toward_sun);
        total += passage.through * GROUND_ALBEDO / PI * (direct + PI * bounced(0.0, toward_sun));
    }
    textureStore(flat_map, id.xy, vec4f(total, 1.0));
}

@compute @workgroup_size(8, 8)
fn fill_air(@builtin(global_invocation_id) id: vec3u) {
    let size = textureDimensions(deep_map);
    let screen = (vec2f(id.xy) + 0.5) / vec2f(size.xy) * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
    let ray = normalize(frame.forward + screen.x * frame.right + screen.y * frame.up);
    let between = dot(ray, frame.sun);
    let altitude = camera_altitude();
    var passage = Passage(vec3f(0.0), vec3f(1.0));
    for (var slice = 0u; slice < size.z; slice++) {
        let start = pow(f32(slice) / AIR_SLICES, 2.0) * AIR_REACH;
        let end = pow(f32(slice + 1u) / AIR_SLICES, 2.0) * AIR_REACH;
        let middle = 0.5 * (start + end);
        passage = pass_through(passage, altitude, ray.y, between, start, middle);
        passage = pass_through(passage, altitude, ray.y, between, middle, end);
        let through = dot(passage.through, vec3f(1.0 / 3.0));
        textureStore(deep_map, vec3u(id.xy, slice), vec4f(passage.light, through));
    }
}

// Sums up the light that falls on the ground: the sun, the sky from every side
// as spherical harmonics, what sunlit ground throws back, and the exposure
// that suits them all.
@compute @workgroup_size(1)
fn fill_light() {
    const COUNT = 512;
    var sky = array<vec3f, 9>();
    for (var i = 0; i < COUNT; i++) {
        // Evenly spread over the sphere, along a spiral.
        let y = 1.0 - 2.0 * (f32(i) + 0.5) / f32(COUNT);
        let angle = f32(i) * 2.39996322973;
        let level = sqrt(1.0 - y * y);
        let d = vec3f(level * cos(angle), y, level * sin(angle));
        if d.y < 0.0 {
            break;
        }
        let radiance = sky_light(sky_map, smooth_sampler, d) * 4.0 * PI / f32(COUNT);
        sky[0] += radiance * 0.282095;
        sky[1] += radiance * 0.488603 * d.y;
        sky[2] += radiance * 0.488603 * d.z;
        sky[3] += radiance * 0.488603 * d.x;
        sky[4] += radiance * 1.092548 * d.x * d.y;
        sky[5] += radiance * 1.092548 * d.y * d.z;
        sky[6] += radiance * 0.315392 * (3.0 * d.z * d.z - 1.0);
        sky[7] += radiance * 1.092548 * d.x * d.z;
        sky[8] += radiance * 0.546274 * (d.x * d.x - d.y * d.y);
    }
    // Spread over a hemisphere, the way a matt surface gathers light.
    for (var i = 0; i < 9; i++) {
        let spread = select(select(PI * 0.25, PI * 2.0 / 3.0, i < 4), PI, i == 0);
        light.sky[i] = vec4f(sky[i] * spread, 0.0);
    }
    light.sun = sunlight(transmittance_map, smooth_sampler, 0.2, frame.sun.y);

    let overhead = light.sky[0].rgb * 0.282095 + light.sky[1].rgb * 0.488603
        - light.sky[6].rgb * 0.315392 - light.sky[8].rgb * 0.546274;
    let arriving = light.sun * max(frame.sun.y, 0.0) + max(overhead, vec3f(0.0));
    light.ground = vec4f(vec3f(0.21, 0.20, 0.17) * arriving, 0.0);
    let brightness = dot(arriving, vec3f(0.2126, 0.7152, 0.0722));
    // Eyes adapt to dim light, but not completely, so evenings stay darker.
    light.exposure = 4.4 * pow(max(brightness, 1e-4), -0.62);
}
