// Fills the maps that make the sky cheap to draw. The first two describe the
// air itself and never change; the rest follow the sun and the camera.

struct Light {
    sun: vec3f,
    exposure: f32,
    ground: vec4f,
    sky: array<vec4f, 9>,
    clouds: vec4f,
    ice: vec4f,
}

@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var transmittance_map: texture_2d<f32>;
@group(0) @binding(3) var bounced_map: texture_2d<f32>;
@group(0) @binding(4) var sky_map: texture_2d<f32>;
@group(0) @binding(5) var flat_map: texture_storage_2d<rgba16float, write>;
@group(0) @binding(6) var deep_map: texture_storage_3d<rgba16float, write>;
@group(0) @binding(7) var<storage, read_write> light: Light;
// The first two maps with the numbers for dusk. The second one has most of its columns
// where the sun is close to the horizon, and most of its rows near the ground.
@group(0) @binding(8) var dusky_transmittance: texture_2d<f32>;
@group(0) @binding(9) var dusky_bounced: texture_2d<f32>;
@group(0) @binding(10) var cloud_map: texture_2d<f32>;

@compute @workgroup_size(8, 8)
fn fill_transmittance(@builtin(global_invocation_id) id: vec3u) {
    textureStore(flat_map, id.xy, vec4f(let_through(id.xy), 1.0));
}

@compute @workgroup_size(8, 8)
fn fill_dusky_transmittance(@builtin(global_invocation_id) id: vec3u) {
    dusky = true;
    textureStore(flat_map, id.xy, vec4f(let_through(id.xy), 1.0));
}

fn let_through(texel: vec2u) -> vec3f {
    const STEPS = 40;
    let uv = (vec2f(texel) + 0.5) / vec2f(textureDimensions(flat_map));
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
    return exp(-depth);
}

// What is left of the sun's light at an altitude.
fn sun_there(altitude: f32, sun_rise: f32) -> vec3f {
    if dusky {
        return sunlight(dusky_transmittance, smooth_sampler, altitude, sun_rise);
    }
    return sunlight(transmittance_map, smooth_sampler, altitude, sun_rise);
}

// Two heaps next to each other: how high they reach, squared, and how high the wider one
// is. Where one takes over from the other, the second number has to change bit by bit:
// everything that shapes a heap is measured by it, so a jump would stand there as a wall.
fn together(a: vec2f, b: vec2f) -> vec2f {
    let room = 0.45 * max(a.y * a.y, b.y * b.y) + 1e-4;
    return vec2f(max(a.x, b.x), mix(a.y, b.y, smoothstep(-room, room, b.x - a.x)));
}

// Heaps of vapour, as warm air makes them over land and sea: in every square of a grid at
// most one, with round tops of many sizes close together, of which the widest are also
// the highest. Returns how high they reach above a place, squared, and how high the
// widest one there is, where 1 stands for CLOUD_TALL. Squares fall off evenly towards the
// border of a ball and go on below zero outside, so nothing gets edges when a texture
// blends neighbouring places.
fn heaps(q: vec2f, side: f32, kind: i32, sizes: vec2f, often: f32, tops: i32) -> vec2f {
    let cell = vec2i(floor(q / side));
    var highest = vec2f(-9.0, 0.0);
    for (var i = 0; i < 9; i++) {
        let c = cell + vec2i(i % 3, i / 3) - 1;
        let own = c + kind * vec2i(3701, 1013);
        // They stand in groups, with clear sky between those.
        if cloud_hash(own) > often * (0.30 + 1.4 * cloud_noise(vec2f(c) / 2.7 + 9.0 * f32(kind))) {
            continue;
        }
        let luck = vec3f(cloud_hash(own + 211), cloud_hash(own + 1009), cloud_hash(own + 5003));
        let size = mix(sizes.x, sizes.y, luck.z * luck.z);
        let off = (q - (vec2f(c) + 0.5 + 0.7 * (luck.xy - 0.5)) * side) / size;
        if dot(off, off) > 2.6 {
            continue;
        }
        // Some banks spread under an inversion, others tower. Vary the
        // convection of a whole bank and then the height of each turret.
        let lift = mix(0.50, 1.38, cloud_hash(own + 3191));
        for (var j = 0; j < tops; j++) {
            let turn = f32(j) * 2.39996 + 6.2832 * luck.x;
            let one = fract(luck.yz * (3.0 + 7.0 * f32(j)) + 0.37 * f32(j));
            // The first one stands in the middle, and the wind has drawn the others apart.
            // Further out they are smaller, so that the heap narrows as it rises.
            let out = select(0.30 + 0.72 * one.x, 0.0, j == 0);
            let wide = select(mix(0.30, 0.52, one.y) * (1.28 - 0.75 * out), 0.60, j == 0);
            let at = (off - out * vec2f(cos(turn), 0.72 * sin(turn))) / wide;
            // The air above the highest ones is too warm for them to get any higher.
            const HIGHEST = 0.82;
            let rise = select(1.02 + 0.95 * fract(one.x * 13.1), 1.43, j == 0);
            let high = HIGHEST * (1.0 - exp(-size * wide * lift * rise / (HIGHEST * CLOUD_TALL)));
            highest = together(highest, vec2f(high * high * (1.0 - dot(at, at)), high));
        }
    }
    return highest;
}

// The clouds of Play above a place: what `heaps` says of heaps of two kinds and, under a
// grey sky, of the layer that they have grown together into.
fn heaped(p: vec2f) -> vec2f {
    let coverage = frame.clouds.x;
    let wind = p - frame.gone.zw;
    // Fold the contours on the weather map so the same breaks appear in
    // the view, its reflection and the moving shadows.
    let q = wind + 350.0 * (vec2f(cloud_noise(wind / 880.0), cloud_noise(wind / 730.0 + 6.4)) - 0.5);
    let grown = 1.0 + 0.5 * smoothstep(0.5, 0.9, coverage);
    let large = heaps(q, 6000.0, 1, vec2f(1100.0, 3300.0) * grown, 1.9 * coverage, 13);
    let small = heaps(q, 2300.0, 2, vec2f(300.0, 950.0) * grown, 0.95 * coverage, 7);
    var it = together(small, large);
    // No heap is as regular as a ball: here one has grown further, and there it has gaps.
    // Anything finer than this would leave flutes from top to bottom.
    it.x += 2.9 * it.y * it.y * (0.62 * cloud_noise(q / 2300.0 + 5.7) + 0.38 * cloud_noise(q / 1040.0) - 0.5);
    let grey = smoothstep(0.55, 0.92, coverage);
    if grey > 0.0 {
        let high = grey * 0.95 * (cloud_density(p) - mix(0.72, 0.22, grey));
        it = together(it, vec2f(high * abs(high), max(high, 0.0)));
    }
    return vec2f(max(it.x, -0.4), it.y);
}

// Where clouds are: in the editor how much of the sun they take away from every place at
// sea level, and in Play the clouds themselves, and a veil of ice high above them.
@compute @workgroup_size(8, 8)
fn fill_clouds(@builtin(global_invocation_id) id: vec3u) {
    let uv = (vec2f(id.xy) + 0.5) / vec2f(textureDimensions(flat_map));
    if !sky_engine() {
        let below = (uv - 0.5) * cloud_map_side();
        let up = CLOUD_BASE / max(frame.sun.y, 0.02);
        textureStore(flat_map, id.xy, vec4f(cloud_cover(below + frame.sun.xz * up), vec3f(0.0)));
        return;
    }
    var layers = vec4f(0.0, -0.05, 0.0, 0.0);
    if frame.clouds.x > 0.0 {
        let p = (uv - 0.5) * SKY_CLOUD_SIDE;
        // The ice drifts at a different speed.
        let q = (p - 0.67 * frame.gone.zw) / vec2f(1840.0, 850.0);
        let curls = q + vec2f(0.0, 1.3 * cloud_noise(q * 0.6));
        // The wind up there combs it into fibres.
        let combed = vec2f(curls.x * 1.3, curls.y * 7.0 + 2.6 * cloud_noise(curls * 1.7));
        let fibres = cloud_noise(combed) * 0.6 + cloud_noise(combed * vec2f(2.1, 2.3)) * 0.4;
        let veil = cloud_noise(curls) * 0.56 + cloud_noise(curls * 2.4) * 0.22 + fibres * 0.22;
        layers = vec4f(0.0, heaped(p), veil);
    }
    textureStore(flat_map, id.xy, layers);
}

const BOUNCED_SIZE = 32.0;
const DUSKY_SIZE = vec2f(64.0, 32.0);

// Light that has scattered more than once, the same from every side.
fn bounced(altitude: f32, sun_rise: f32) -> vec3f {
    if dusky {
        let at = vec2f(0.5 + 0.5 * sign(sun_rise) * pow(abs(sun_rise), 0.4), sqrt(clamp(altitude / AIR, 0.0, 1.0)));
        let uv = (clamp(at, vec2f(0.0), vec2f(1.0)) * (DUSKY_SIZE - 1.0) + 0.5) / DUSKY_SIZE;
        return textureSampleLevel(dusky_bounced, smooth_sampler, uv, 0.0).rgb;
    }
    let at = vec2f(sun_rise * 0.5 + 0.5, altitude / AIR);
    let uv = (clamp(at, vec2f(0.0), vec2f(1.0)) * (BOUNCED_SIZE - 1.0) + 0.5) / BOUNCED_SIZE;
    return textureSampleLevel(bounced_map, smooth_sampler, uv, 0.0).rgb;
}

@compute @workgroup_size(8, 8)
fn fill_bounced(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2f(id.xy) / (BOUNCED_SIZE - 1.0);
    textureStore(flat_map, id.xy, vec4f(bounce(at.y * AIR, at.x * 2.0 - 1.0), 1.0));
}

@compute @workgroup_size(8, 8)
fn fill_dusky_bounced(@builtin(global_invocation_id) id: vec3u) {
    dusky = true;
    let at = vec2f(id.xy) / (DUSKY_SIZE - 1.0);
    let bent = at.x * 2.0 - 1.0;
    textureStore(flat_map, id.xy, vec4f(bounce(at.y * at.y * AIR, sign(bent) * pow(abs(bent), 2.5)), 1.0));
}

fn bounce(high: f32, sun_rise: f32) -> vec3f {
    const SIDE = 8;
    const STEPS = 20;
    let altitude = clamp(high, 0.001, AIR - 0.001);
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
            let source = scattered * sun_there(here, toward_sun) / (4.0 * PI);
            let passed = exp(-air.extinction * step);
            let share = through * (1.0 - passed) / max(air.extinction, vec3f(1e-7));
            once += source * share;
            again += scattered * share;
            through *= passed;
        }
        if ground >= 0.0 {
            let toward_sun = rise_after(altitude, rise, ground, sun_rise, between);
            let reflected = GROUND_ALBEDO / PI * max(toward_sun, 0.0);
            once += through * reflected * sun_there(0.0, toward_sun);
        }
    }
    let count = f32(SIDE * SIDE);
    // Each further bounce is a fixed share of the last, which adds up to this.
    return once / count / (1.0 - again / count);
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
    let toward_sun = rise_after(altitude, rise, along, frame.day.y, between);
    let direct = (air.rayleigh * rayleigh_phase(between) + air.mie * mie_phase(between)) * sun_there(here, toward_sun);
    let source = direct + (air.rayleigh + air.mie) * bounced(here, toward_sun);
    let passed = exp(-air.extinction * step);
    let share = start.through * (1.0 - passed) / max(air.extinction, vec3f(1e-7));
    return Passage(start.light + source * share, start.through * passed);
}

@compute @workgroup_size(8, 8)
fn fill_sky(@builtin(global_invocation_id) id: vec3u) {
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
    let late = evening();
    var total = vec3f(0.0);
    if late < 1.0 {
        total = (1.0 - late) * sky_along(altitude, rise, side, uv.y >= 0.5);
    }
    if late > 0.0 {
        dusky = true;
        total += late * evening_light(sky_along(altitude, rise, side, uv.y >= 0.5), rise, side);
    }
    textureStore(flat_map, id.xy, vec4f(total + night_sky(rise), 1.0));
}

// The sky from the horizon at `rise` 0 up, at a place whose compass angle to the sun has the
// cosine `side`.
fn sky_along(altitude: f32, rise: f32, side: f32, down: bool) -> vec3f {
    const STEPS = 32;
    let between = rise * frame.day.y
        + sqrt(max(1.0 - rise * rise, 0.0)) * length(frame.day.xz) * side;

    let ground = to_ground(altitude, rise);
    let hits_ground = down && ground >= 0.0;
    let distance = select(to_top(altitude, rise), ground, hits_ground);
    var passage = Passage(vec3f(0.0), vec3f(1.0));
    for (var i = 0; i < STEPS; i++) {
        let start = pow(f32(i) / f32(STEPS), 2.0) * distance;
        let end = pow(f32(i + 1) / f32(STEPS), 2.0) * distance;
        passage = pass_through(passage, altitude, rise, between, start, end);
    }
    var total = passage.light;
    if hits_ground {
        let toward_sun = rise_after(altitude, rise, ground, frame.day.y, between);
        let direct = max(toward_sun, 0.0) * sun_there(0.0, toward_sun);
        total += passage.through * GROUND_ALBEDO / PI * (direct + PI * bounced(0.0, toward_sun));
    }
    return total;
}

// Once the sun is down, every degree takes away two thirds of the light and then nine
// tenths. Eyes and film get used to much of that, so here it goes by these factors more
// slowly, one for every two degrees (their logarithms). The band above the horizon stays far
// brighter than the rest, and a film can show that only with softer highlights and in fuller
// colours.
fn evening_light(light: vec3f, rise: f32, side: f32) -> vec3f {
    var slower = array<f32, 7>(0.0, 0.26, 1.53, 3.09, 4.40, 5.10, 5.00);
    let depth = clamp(-0.5 * degrees(asin(frame.day.y)), 0.0, 5.999);
    let step = u32(depth);
    var seen = light * exp(mix(slower[step], slower[step + 1u], fract(depth)));
    // Dust near the ground makes it redder where the sun went down, most of all just after
    // that. Before it rises the air is cleaner, so that dawn is pinker and cooler than dusk.
    let low = exp(-max(rise, 0.0) / 0.10) * smoothstep(-0.5, 1.0, side);
    let red = 1.0 - smoothstep(0.0, 1.8, abs(degrees(asin(frame.day.y)) + 0.7));
    let dusty = mix(vec3f(1.22, 0.86, 0.66), vec3f(1.34, 0.76, 0.50), red);
    seen *= mix(vec3f(1.0), mix(dusty, vec3f(1.20, 0.80, 0.88), frame.lamps.w), low);
    seen *= mix(vec3f(1.0), vec3f(0.96, 0.98, 1.06), frame.lamps.w);
    const BRIGHT = vec3f(0.2126, 0.7152, 0.0722);
    // The exposure takes this much less from it than at night.
    let white = NIGHT_WHITE * (1.0 + 18.5 * max(frame.day.y + 0.035, 0.0));
    seen /= 1.0 + dot(seen, BRIGHT) / (0.62 * white);
    return max(mix(vec3f(dot(seen, BRIGHT)), seen, 1.32), vec3f(0.0));
}

// What the sky shines with by itself at night, and with the light of all the lamps below it.
fn night_sky(rise: f32) -> vec3f {
    let low = exp(-max(rise, 0.0) / 0.18);
    return NIGHT_WHITE * frame.day.w * (vec3f(0.0032, 0.0054, 0.0127) + low * vec3f(0.0045, 0.0071, 0.0121));
}

// How much light the mist of Play takes away on a kilometre, so far from the camera and so high
// above the sea, in kilometres. The mountains stand only 1.4 to 2.6 km from the towns. To look far
// away they have to fade as if it were ten times as much: a street is clear to its end, at 600 m a
// third of all contrast is gone, and at 2 km three quarters. Behind that the mist gets thinner
// again, or nobody would see the island from a boat. Clouds and rain make it thicker: in a downpour a
// tenth is gone at 100 m and two thirds at 600 m, and the mountains are hardly there any more.
fn mist(away: f32, above: f32) -> f32 {
    let damp = max(clear_day(), frame.weather.x);
    let thick = mix(2.0, 2.4, damp) * (1.0 + 0.5 * frame.weather.y) * exp(-above / mix(0.55, 0.65, damp));
    return (thick * smoothstep(0.08, 0.60, away) + 0.9 * frame.weather.y) / (1.0 + 1.3 * away);
}

@compute @workgroup_size(8, 8)
fn fill_air(@builtin(global_invocation_id) id: vec3u) {
    let size = textureDimensions(deep_map);
    let screen = (vec2f(id.xy) + 0.5) / vec2f(size.xy) * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
    let ray = normalize(frame.forward + screen.x * frame.right + screen.y * frame.up);
    let between = dot(ray, frame.day.xyz) * one_sided();
    let side = one_sided() * dot(ray.xz, frame.day.xz) / max(length(ray.xz) * length(frame.day.xz), 1e-4);
    let altitude = camera_altitude();
    let late = evening();
    var passage = Passage(vec3f(0.0), vec3f(1.0));
    var later = passage;
    // Humid coastal air. Accumulate optical depth in kilometres along each
    // ray. The mist thins above the hills and takes its colour from this
    // part of the sky, so it also follows the sun at dusk.
    var clear = 1.0;
    var scatter = vec3f(0.0);
    var horizon = vec3f(0.0);
    let day = clear_day();
    let forward = smoothstep(0.65, 1.0, between);
    if sky_engine() {
        // A mountain fades into the sky that one sees right behind it: pale at its foot, and
        // bluer towards its top.
        let rise = clamp(0.55 * ray.y, 0.04, 0.9);
        let level = normalize(ray.xz + vec2f(1e-6, 0.0)) * sqrt(1.0 - rise * rise);
        let behind = vec3f(level.x, rise, level.y);
        let sky = sky_light(sky_map, smooth_sampler, behind);
        let zenith = sky_light(sky_map, smooth_sampler, vec3f(0.0, 1.0, 0.0));
        // With a low sun it glows on that side, and is bluer everywhere else.
        let blue = mix(0.45, 0.23, smoothstep(-0.2, 0.9, between));
        let dim = mix(sky, zenith, blue) * vec3f(0.92, 0.90, 0.86);
        // By day keep some contrast even when looking into the forward scattering peak of the
        // atmospheric model. Do not copy the solar peak into the mist on a hillside that hides
        // the sun. All colours give way alike, or red would, and mountains turn green.
        const BRIGHT = vec3f(0.2126, 0.7152, 0.0722);
        let most = 3.5 * dot(zenith, BRIGHT);
        let held = sky * min(most / max(dot(sky, BRIGHT), 1e-9), 1.0);
        // The blue overhead is much darker. Only its hue is wanted, or mountains would come closer.
        let low = low_sun();
        let toned = mix(held, zenith, blue * low);
        let lifted = toned * mix(1.0, dot(held, BRIGHT) / max(dot(toned, BRIGHT), 1e-9), 0.75);
        let sunny = lifted * mix(vec3f(0.95, 1.02, 0.96), vec3f(0.98, 0.95, 0.96), low);
        // Between the drops there is less of it than at the bright rim of the clouds, or mountains would glow.
        horizon = under_clouds(deepened(mix(dim, sunny, day), behind)) * (1.0 + 0.5 * closed_sky() - 0.55 * frame.weather.y);
    }
    for (var slice = 0u; slice < size.z; slice++) {
        let start = pow(f32(slice) / AIR_SLICES, 2.0) * AIR_REACH;
        let end = pow(f32(slice + 1u) / AIR_SLICES, 2.0) * AIR_REACH;
        let middle = 0.5 * (start + end);
        if late < 1.0 {
            passage = pass_through(passage, altitude, ray.y, between, start, middle);
            passage = pass_through(passage, altitude, ray.y, between, middle, end);
        }
        var lit = passage;
        if late > 0.0 {
            dusky = true;
            later = pass_through(later, altitude, ray.y, between, start, middle);
            later = pass_through(later, altitude, ray.y, between, middle, end);
            dusky = false;
            // Without the sun the air is as bright as the sky behind it.
            let glow = evening_light(later.light, ray.y, side) + night_sky(0.0) * (1.0 - later.through);
            lit = Passage(mix(passage.light, glow, late), mix(passage.through, later.through, late));
        }
        let through = dot(lit.through, vec3f(1.0 / 3.0));
        if sky_engine() {
            let above = max(altitude + ray.y * middle, 0.0);
            let passed = exp(-mist(middle, above) * (end - start));
            // Each slice only adds its own light, through all the air in
            // front of it. Clouds cast bands of shade through the low mist.
            var shade = 0.0;
            if day > 0.0 && frame.clouds.x > 0.0 && above < CLOUD_BASE * 0.001 {
                let world = frame.eye + ray * (1000.0 * middle);
                shade = heap_shade(cloud_map, smooth_sampler, world);
            }
            scatter += clear * (1.0 - passed) * horizon * (1.0 - day * shade * (0.28 + 0.36 * forward));
            clear *= passed;
            lit.light *= 1.0 - day * forward * 0.68;
        }
        textureStore(deep_map, vec3u(id.xy, slice),
            vec4f(scatter + lit.light * clear, through * clear));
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
    // As it gets dark eyes see more in the shade than the sky alone would show them, just so
    // much that one still finds one's way there without a lamp.
    let late = clamp((-1.0 - degrees(asin(frame.day.y))) / 10.0, 0.0, 1.0);
    let used = mix(vec3f(1.0), vec3f(2.9, 2.6, 2.2), late);
    for (var i = 0; i < 9; i++) {
        light.sky[i] *= vec4f(used, 1.0);
    }
    let moon = MOONLIGHT * NIGHT_WHITE * frame.moon.w;
    light.sun = sunlight(transmittance_map, smooth_sampler, 0.2, frame.day.y) + moon;

    let overhead = light.sky[0].rgb * 0.282095 + light.sky[1].rgb * 0.488603
        - light.sky[6].rgb * 0.315392 - light.sky[8].rgb * 0.546274;
    let arriving = light.sun * max(frame.sun.y, 0.0) + max(overhead, vec3f(0.0));
    light.ground = vec4f(vec3f(0.21, 0.20, 0.17) * arriving, 0.0);
    let brightness = dot(arriving, vec3f(0.2126, 0.7152, 0.0722));
    // Eyes adapt to dim light, but not completely, so evenings stay darker.
    light.exposure = min(4.4 * pow(max(brightness, 1e-4), -0.62), 1.0 / NIGHT_WHITE);
    if sky_engine() {
        // Cool fill from the open sky, warm light on surfaces facing the sun.
        let day = smoothstep(0.0, 0.35, frame.day.y);
        let fair = clear_day();
        let fill = mix(vec3f(1.52, 1.34, 1.12), vec3f(1.24, 1.22, 1.18), fair);
        // A camera that is set for the light of a street does not see its shade as blue as that is. Otherwise
        // whatever is grey, concrete above all, would turn navy beside grass and earth, which have a colour of their own.
        const EVENED = 0.45;
        for (var i = 0; i < 9; i++) {
            let lit = light.sky[i].rgb * mix(vec3f(1.0), fill, day);
            light.sky[i] = vec4f(mix(lit, vec3f(dot(lit, vec3f(0.2126, 0.7152, 0.0722))), EVENED * day), 0.0);
        }
        light.sun *= mix(vec3f(1.0), vec3f(1.30, 1.19, 1.08), day);
        light.sun *= 1.0 + fair * mix(vec3f(0.10, 0.20, 0.22), vec3f(0.32, 0.36, 0.23), low_sun());
        light.sun *= 1.0 - 0.88 * frame.weather.x;
        light.exposure *= 1.0 + 0.235 * day;
        // Diffuse bounce off warm stone and soil under the tropical sun.
        light.ground = vec4f(light.ground.rgb * vec3f(1.08, 0.98, 0.85), 0.0);
    }
    // The higher something is, the longer the sun still shines on it, and the redder.
    let low = 1.0 - smoothstep(-0.0087, 0.0349, frame.day.y);
    light.clouds = vec4f(light.sun, 0.0);
    light.ice = vec4f(light.sun, 0.0);
    if low > 0.0 {
        let open = select(1.0, 1.0 - 0.88 * frame.weather.x, sky_engine());
        dusky = true;
        light.clouds = vec4f(mix(light.sun, (sun_there(3.2, frame.day.y) + moon) * open, low), 0.0);
        light.ice = vec4f(mix(light.sun, (0.5 * sun_there(9.0, frame.day.y) + moon) * open, low), 0.0);
    }
    if sky_engine() {
        // The camera of Play is set for daylight: a white wall in the sun is white to it, with
        // a little of the yellow that the air has given the light. The lower the sun, the more
        // of that is left. Clouds in front of the sun send all colours on alike.
        let day = smoothstep(0.0, 0.35, frame.day.y);
        let daylight = mix(vec3f(1.0), vec3f(0.93, 1.0, 1.19), day);
        let balanced = light.sun * daylight;
        let white = vec3f(dot(balanced, vec3f(0.2126, 0.7152, 0.0722)));
        light.sun = mix(balanced, white, 0.8 * day * frame.weather.x);
        light.ground = vec4f(light.ground.rgb * daylight, 0.0);
        if frame.weather.x > 0.0 {
            // Thick clouds leave only faint shadows, and rain clouds none at all, because no beam of the sun gets through. So
            // hardly any light is left that the ground could throw back. But a closed sky shines from everywhere.
            let thick = smoothstep(0.35, 0.72, frame.weather.x);
            let from_everywhere = 1.0 + (0.3 * thick + 0.1 * frame.weather.y) * day;
            for (var i = 0; i < 9; i++) {
                light.sky[i] = vec4f(under_clouds(light.sky[i].rgb) * from_everywhere, 0.0);
            }
            light.sun *= (1.0 - 0.65 * thick) * (1.0 - 0.97 * smoothstep(0.0, 0.35, frame.weather.y));
            light.clouds = vec4f(under_clouds(light.clouds.rgb), 0.0);
            light.ground = vec4f(under_clouds(light.ground.rgb) * (1.0 - 0.55 * frame.weather.x * day), 0.0);
        }
    }
}
