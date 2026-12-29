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

// Every colour of a screen stands for many wavelengths. By day one for each is enough, but
// when the sun is down its light comes a long way through the ozone, which swallows most of
// what is orange. Without that, dusk would be purple and not blue. The haze has settled.
const DUSKY_RAYLEIGH = vec3f(8.0e-3, 13.558e-3, 33.1e-3);
const DUSKY_MIE = 6.0e-3;
const DUSKY_MIE_ABSORBED = 0.7e-3;
const DUSKY_OZONE = vec3f(2.9e-3, 2.25e-3, 0.11e-3);
// Whether the numbers for dusk count.
var<private> dusky: bool = false;

struct Air {
    rayleigh: vec3f,
    mie: f32,
    extinction: vec3f,
}

fn air_at(altitude: f32) -> Air {
    let haze = exp(-altitude / 1.2);
    let layer = max(0.0, 1.0 - abs(altitude - 25.0) / 15.0);
    if dusky {
        let rayleigh = DUSKY_RAYLEIGH * exp(-altitude / 8.0);
        let mie = DUSKY_MIE * haze;
        return Air(rayleigh, mie, rayleigh + mie + DUSKY_MIE_ABSORBED * haze + DUSKY_OZONE * layer);
    }
    let rayleigh = RAYLEIGH * exp(-altitude / 8.0);
    let ozone = OZONE * layer;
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

// How much the light of the sky depends on where the sun stands. A closed layer of clouds spreads it, and nothing is left of
// the glow around the sun: then the sky is as bright on its side as it is across from it.
fn one_sided() -> f32 {
    return 1.0 - smoothstep(0.3, 0.8, frame.weather.x);
}

// Light from the sky in a direction, without the discs of sun and moon.
fn sky_light(map: texture_2d<f32>, smooth_sampler: sampler, direction: vec3f) -> vec3f {
    let level = max(length(direction.xz) * length(frame.day.xz), 1e-5);
    let side = clamp(dot(direction.xz, frame.day.xz) / level, -1.0, 1.0) * one_sided();
    let light = textureSampleLevel(map, smooth_sampler, sky_uv(camera_altitude(), direction.y, side), 0.0).rgb;
    if frame.moon.w > 0.0 {
        return light + moonshine(direction);
    }
    return light;
}

// The exposure does not rise any more once the sun is down (fill_light in sky_maps.wgsl), so
// what shines at night is measured by the screen: this much light is white there.
const NIGHT_WHITE = 1.0 / 160.0;
// What the moon gives something that faces it. A road in its light looks half as bright on
// the screen as it did until 28 December 2026, and what is in the shade of it is all but black.
const MOONLIGHT = vec3f(0.147, 0.219, 0.340);

// The air shines around the moon, most of all close to it.
fn moonshine(direction: vec3f) -> vec3f {
    let toward = max(dot(direction, frame.moon.xyz), 0.0);
    let low = 1.0 - 0.75 * smoothstep(0.0, 0.35, direction.y);
    let halo = 0.013 * pow(toward, 5.0) + 0.05 * pow(toward, 60.0) + 0.16 * pow(toward, 900.0);
    return MOONLIGHT * NIGHT_WHITE * frame.moon.w * (halo + 0.006 * low) * smoothstep(-0.12, 0.02, direction.y);
}

// The blue of the sky gets deep above the horizon, as behind the polarising filter of a
// camera, and stays bright around the sun.
fn deepened(base: vec3f, ray: vec3f) -> vec3f {
    let up = smoothstep(0.015, 0.52, ray.y);
    let toward = smoothstep(0.30, 0.98, dot(ray, frame.day.xyz));
    let deep = mix(vec3f(0.15, 0.22, 0.35), vec3f(0.42, 0.52, 0.72), frame.day.w);
    let dusk = mix(vec3f(1.0), deep, up * mix(1.0, mix(0.42, 0.75, evening()), toward));
    // Leave more blue overhead and carry it down to the pale horizon.
    // Looking into the evening sun the same stretch of sky turns honey gold.
    let blue = mix(vec3f(1.02, 1.32, 2.05), vec3f(0.30, 0.55, 1.06), smoothstep(0.085, 0.50, ray.y));
    let low = low_sun();
    let warm = mix(vec3f(1.04, 0.98, 1.34), vec3f(1.17, 1.06, 0.72), low);
    // Between gold and midday white, keep a blush on the sunward side
    // while the opposite side is still blue.
    let blush = mix(warm, vec3f(1.18, 0.72, 1.52), 4.0 * low * (1.0 - low));
    let sunny = mix(blue, blush, mix(toward * toward, toward, low));
    return base * mix(dusk, sunny, clear_day());
}

// How far clouds have closed the sky of a day, from 0 to 1.
fn closed_sky() -> f32 {
    return frame.weather.x * smoothstep(0.0, 0.12, frame.day.y);
}

// Heavy clouds leave nothing of the blue: what the sky shows, and what it gives to the shade and to the haze, turns into a cold
// grey with a touch of green. At night there is less to take away.
fn under_clouds(light: vec3f) -> vec3f {
    let grey = dot(light, vec3f(0.2126, 0.7152, 0.0722));
    return mix(mix(light, grey * vec3f(0.92, 1.01, 1.04), 0.45 * frame.weather.x), grey * vec3f(0.83, 1.03, 1.02), 0.9 * closed_sky());
}

fn camera_altitude() -> f32 {
    return clamp(frame.eye.y * 0.001, 0.002, AIR * 0.9);
}

// The air map holds what the air adds and removes between the camera and a
// distance, for a grid of directions across the screen.

const AIR_SLICES = 32.0;
// Kilometres to its last slice. The slices are closer together near the camera.
const AIR_REACH = 12.0;
