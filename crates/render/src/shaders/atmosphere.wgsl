// The air around the Earth, after "A Scalable and Production Ready Sky and
// Atmosphere Rendering Technique" (Hillaire, 2020). Distances are kilometres.
// "Rise" is how much a direction climbs: 1 straight up, 0 level, -1 down.

const GROUND = 6360.0;
const AIR = 100.0;
// What lies around the world: far, dark country that the haze turns blue.
const GROUND_ALBEDO = vec3f(0.07, 0.085, 0.095);
// Half the width of the sun's disc, in radians.
const SUN_RADIUS = 0.00465;

// Scattering and absorption per kilometre at sea level.
const RAYLEIGH = vec3f(5.802e-3, 13.558e-3, 33.1e-3);
// Haze for a clear day with a view of about 100 km. The cleanest air has a quarter of it.
const MIE = 16.0e-3;
const MIE_ABSORBED = 1.8e-3;
const OZONE = vec3f(0.650e-3, 1.881e-3, 0.085e-3);

struct Air {
    rayleigh: vec3f,
    mie: f32,
    extinction: vec3f,
}

fn air_at(altitude: f32) -> Air {
    let rayleigh = RAYLEIGH * exp(-altitude / 8.0);
    let haze = exp(-altitude / 1.2);
    let ozone = OZONE * max(0.0, 1.0 - abs(altitude - 25.0) / 15.0);
    return Air(rayleigh, MIE * haze, rayleigh + (MIE + MIE_ABSORBED) * haze + ozone);
}

// The squared distance to the horizon. Written so that small altitudes keep their precision.
fn horizon_squared(altitude: f32) -> f32 {
    return altitude * (altitude + 2.0 * GROUND);
}

fn to_top(altitude: f32, rise: f32) -> f32 {
    let along = (GROUND + altitude) * rise;
    return sqrt(max(along * along + horizon_squared(AIR) - horizon_squared(altitude), 0.0)) - along;
}

// Negative if the ray misses the ground.
fn to_ground(altitude: f32, rise: f32) -> f32 {
    let along = (GROUND + altitude) * rise;
    let inside = along * along - horizon_squared(altitude);
    if rise >= 0.0 || inside < 0.0 {
        return -1.0;
    }
    return -along - sqrt(inside);
}

fn altitude_after(altitude: f32, rise: f32, distance: f32) -> f32 {
    let r = GROUND + altitude;
    let climb = distance * (distance + 2.0 * r * rise);
    return max(altitude + climb / (sqrt(r * r + climb) + r), 0.0);
}

fn rise_after(altitude: f32, rise: f32, distance: f32, other: f32, between: f32) -> f32 {
    // The rise of a second direction, seen from further along the ray.
    let r = GROUND + altitude;
    let later = sqrt(r * r + distance * (distance + 2.0 * r * rise));
    return (r * other + distance * between) / later;
}

fn rayleigh_phase(between: f32) -> f32 {
    return 3.0 / (16.0 * PI) * (1.0 + between * between);
}

fn mie_phase(between: f32) -> f32 {
    const G = 0.8;
    let scale = 3.0 / (8.0 * PI) * (1.0 - G * G) / (2.0 + G * G);
    return scale * (1.0 + between * between) / pow(1.0 + G * G - 2.0 * G * between, 1.5);
}

// How much light gets through from outside the air.

fn transmittance_uv(altitude: f32, rise: f32) -> vec2f {
    let horizon = sqrt(horizon_squared(altitude));
    let longest = sqrt(horizon_squared(AIR));
    let nearest = AIR - altitude;
    let furthest = horizon + longest;
    return vec2f((to_top(altitude, rise) - nearest) / (furthest - nearest), horizon / longest);
}

fn sunlight(
    map: texture_2d<f32>,
    smooth_sampler: sampler,
    altitude: f32,
    sun_rise: f32,
) -> vec3f {
    let through = textureSampleLevel(map, smooth_sampler, transmittance_uv(altitude, sun_rise), 0.0).rgb;
    // The sun sets gradually, because it is a disc.
    let horizon = -sqrt(horizon_squared(altitude)) / (GROUND + altitude);
    return through * smoothstep(-SUN_RADIUS, SUN_RADIUS, sun_rise - horizon);
}

// The sky map holds every direction as seen from the camera. It is symmetric
// about the sun, and has most of its rows near the horizon.

const SKY_SIZE = vec2f(192.0, 108.0);

// `side` is the cosine of the compass angle to the sun.
fn sky_uv(altitude: f32, rise: f32, side: f32) -> vec2f {
    let below = acos(clamp(sqrt(horizon_squared(altitude)) / (GROUND + altitude), 0.0, 1.0));
    let above = PI - below;
    let angle = acos(clamp(rise, -1.0, 1.0));
    var v = 0.0;
    if angle < above {
        v = 0.5 - 0.5 * sqrt(1.0 - angle / above);
    } else {
        v = 0.5 + 0.5 * sqrt(clamp((angle - above) / below, 0.0, 1.0));
    }
    let u = sqrt(clamp(0.5 - 0.5 * side, 0.0, 1.0));
    return (vec2f(u, v) * (SKY_SIZE - 1.0) + 0.5) / SKY_SIZE;
}

// Light from the sky in a direction, without the sun's disc.
fn sky_light(map: texture_2d<f32>, smooth_sampler: sampler, direction: vec3f) -> vec3f {
    let level = max(length(direction.xz) * length(frame.sun.xz), 1e-5);
    let side = clamp(dot(direction.xz, frame.sun.xz) / level, -1.0, 1.0);
    return textureSampleLevel(map, smooth_sampler, sky_uv(camera_altitude(), direction.y, side), 0.0).rgb;
}

fn camera_altitude() -> f32 {
    return clamp(frame.eye.y * 0.001, 0.002, AIR * 0.9);
}

// The air map holds what the air adds and removes between the camera and a
// distance, for a grid of directions across the screen.

const AIR_SLICES = 32.0;
// Kilometres to its last slice. The slices are closer together near the camera.
const AIR_REACH = 12.0;
