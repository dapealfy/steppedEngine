// What a lens and an eye make of a picture in Play: bright places spill some of
// their light over everything around them, the sun glares, in the shade the eye opens, and
// what moves fast leaves a streak. Follows frame.wgsl and motion.wgsl.

// The picture or the next larger glow, and the next smaller one.
@group(0) @binding(1) var finer: texture_2d<f32>;
@group(0) @binding(2) var wider: texture_2d<f32>;
@group(0) @binding(3) var made: texture_storage_2d<rgba16float, write>;
@group(0) @binding(4) var smooth_sampler: sampler;
@group(0) @binding(5) var<storage, read_write> eye: Eye;

// Matches output.wgsl.
struct Eye {
    // What all light is multiplied with.
    exposure: f32,
    // When that was worked out.
    time: f32,
    // How bright the picture was then, for measurements.
    seen: f32,
    pad: f32,
    // The colour of the sun as the picture shows it, times how much of its glare that leaves,
    // and that alone, from 0 to 1.
    sun: vec4f,
    // Where the sun is on the picture plane one metre ahead, and how far that plane reaches
    // from its middle to the right and upwards.
    at: vec4f,
}

const BRIGHT = vec3f(0.2126, 0.7152, 0.0722);

// The first glow has a quarter of the picture's width and height.
@compute @workgroup_size(8, 8)
fn gather(@builtin(global_invocation_id) id: vec3u) {
    // The disc of the sun would outshine everything else.
    const BRIGHTEST = 26.0;
    let uv = (vec2f(id.xy) + 0.5) / vec2f(textureDimensions(made));
    let texel = 1.0 / vec2f(textureDimensions(finer));
    var sum = vec4f(0.0);
    var weights = 0.0;
    for (var i = 0; i < 4; i++) {
        let corner = vec2f(vec2i(i & 1, i >> 1u)) * 2.0 - 1.0;
        let c = min(textureSampleLevel(finer, smooth_sampler, uv + corner * texel, 0.0).rgb, vec3f(BRIGHTEST));
        // Single bright points count less, or they would flicker.
        let luminance = dot(c, BRIGHT);
        let weight = 1.0 / (1.0 + 0.25 * luminance);
        // Keep the full colour for exposure. Alpha carries only the bright
        // part, selected before filtering so a small glint still spreads.
        let highlight = luminance * smoothstep(0.42, 1.45, luminance);
        sum += vec4f(c, highlight) * weight;
        weights += weight;
    }
    textureStore(made, id.xy, max(sum / weights, vec4f(0.0)));
}

// Half as wide and high again. The taps overlap, so that nothing jumps from one
// texel to the next as it moves ("Next Generation Post Processing", Jimenez 2014).
@compute @workgroup_size(8, 8)
fn shrink(@builtin(global_invocation_id) id: vec3u) {
    let uv = (vec2f(id.xy) + 0.5) / vec2f(textureDimensions(made));
    let texel = 1.0 / vec2f(textureDimensions(finer));
    var sum = 0.125 * textureSampleLevel(finer, smooth_sampler, uv, 0.0);
    for (var i = 0; i < 4; i++) {
        let corner = vec2f(vec2i(i & 1, i >> 1u)) * 2.0 - 1.0;
        let side = vec2f(corner.x + corner.y, corner.x - corner.y);
        sum += 0.125 * textureSampleLevel(finer, smooth_sampler, uv + corner * texel, 0.0);
        sum += 0.03125 * textureSampleLevel(finer, smooth_sampler, uv + 2.0 * corner * texel, 0.0);
        sum += 0.0625 * textureSampleLevel(finer, smooth_sampler, uv + side * texel, 0.0);
    }
    textureStore(made, id.xy, sum);
}

// Back up again: every glow takes in the wider ones below it.
@compute @workgroup_size(8, 8)
fn spill(@builtin(global_invocation_id) id: vec3u) {
    let uv = (vec2f(id.xy) + 0.5) / vec2f(textureDimensions(made));
    let texel = 1.0 / vec2f(textureDimensions(wider));
    var sum = 0.25 * textureSampleLevel(wider, smooth_sampler, uv, 0.0);
    for (var i = 0; i < 4; i++) {
        let corner = vec2f(vec2i(i & 1, i >> 1u)) * 2.0 - 1.0;
        let side = 0.5 * vec2f(corner.x + corner.y, corner.x - corner.y);
        sum += 0.0625 * textureSampleLevel(wider, smooth_sampler, uv + corner * texel, 0.0);
        sum += 0.125 * textureSampleLevel(wider, smooth_sampler, uv + side * texel, 0.0);
    }
    let own = textureLoad(finer, vec2i(id.xy), 0);
    // The bright part reaches further than the softening of fine detail.
    textureStore(made, id.xy, mix(own, sum, vec4f(0.66, 0.66, 0.66, 0.79)));
}

// How wide the squares are whose fastest pixel is looked for. Matches output.wgsl and
// glow.rs. No streak reaches further to one side.
const SQUARE = 24;

// The fastest pixel in each square of the picture: its motion in parts of the screen, and
// how many pixels it moves, and how many the slowest one does.
@compute @workgroup_size(4, 4)
fn hurry(@builtin(global_invocation_id) id: vec3u) {
    const HALF = SQUARE / 2;
    let size = vec2f(textureDimensions(finer));
    let first = vec2i(id.xy) * SQUARE;
    var fastest = vec2f(0.0);
    var most = 0.0;
    var least = 1e9;
    for (var i = 0; i < HALF * HALF; i++) {
        // Four pixels at once.
        let between = vec2f(first + 2 * vec2i(i % HALF, i / HALF) + 1);
        let by = four_moved_by(textureGather(3, finer, smooth_sampler, between / size));
        let across = by[0] * size.x;
        let down = by[1] * size.y;
        let far = across * across + down * down;
        for (var k = 0; k < 4; k++) {
            fastest = select(fastest, vec2f(by[0][k], by[1][k]), far[k] > most);
            most = max(most, far[k]);
            least = min(least, far[k]);
        }
    }
    textureStore(made, id.xy, vec4f(fastest, sqrt(vec2f(most, least))));
}

// The same with the squares around it, since their streaks may reach into this one ("A
// Reconstruction Filter for Plausible Motion Blur", McGuire 2012). The slowest counts as
// still if anything in one of them moves past something else.
@compute @workgroup_size(8, 8)
fn alarm(@builtin(global_invocation_id) id: vec3u) {
    let last = vec2i(textureDimensions(finer)) - 1;
    var fastest = vec3f(0.0);
    var least = 1e4;
    for (var i = 0; i < 9; i++) {
        let at = clamp(vec2i(id.xy) + vec2i(i % 3, i / 3) - 1, vec2i(0), last);
        let it = textureLoad(finer, at, 0);
        fastest = select(fastest, it.xyz, it.z > fastest.z);
        least = min(least, select(0.0, it.w, it.w > 0.65 * it.z));
    }
    textureStore(made, id.xy, vec4f(fastest, least));
}

// How much of the sun the picture shows, and in which colour: the lens glares by that much
// (`glare` in output.wgsl). Roofs, leaves and clouds in front of it take their share away,
// and so does the air when it is low. Has to run before `adapt`, which notes the time.
@compute @workgroup_size(1)
fn dazzle() {
    // Places across the disc, in rows of so many.
    const ROWS = 12;
    // Nothing but the sun is brighter than the first, and the sun is brighter than the second
    // where nothing dims it. Between them every doubling counts the same.
    const FAINT = 4.0;
    const FULL = 3000.0;
    let ahead = dot(frame.day.xyz, frame.forward);
    let plane = vec2f(length(frame.right), length(frame.up));
    var found = vec4f(0.0);
    var places = 0.0;
    // Once it is down, or in the night club, a lamp may be where it would stand.
    if ahead > 0.05 && frame.day.y > -SUN_SHOWN && frame.lens.z < 0.5 {
        let aside = normalize(cross(vec3f(0.0, 1.0, 0.0), frame.day.xyz));
        let above = cross(frame.day.xyz, aside);
        for (var i = 0; i < ROWS * ROWS; i++) {
            let off = (vec2f(vec2i(i % ROWS, i / ROWS)) + 0.5) / f32(ROWS) * 2.0 - 1.0;
            if dot(off, off) > 1.0 {
                continue;
            }
            places += 1.0;
            let way = frame.day.xyz + SUN_SHOWN * (off.x * aside + off.y * above);
            let on = vec2f(dot(way, frame.right), dot(way, frame.up)) / (plane * plane * dot(way, frame.forward));
            if any(abs(on) >= vec2f(1.0)) {
                continue;
            }
            let c = textureSampleLevel(finer, smooth_sampler, vec2f(0.5 + 0.5 * on.x, 0.5 - 0.5 * on.y), 0.0).rgb;
            let most = max(c.r, max(c.g, c.b));
            let share = clamp(log2(max(most, FAINT) / FAINT) / log2(FULL / FAINT), 0.0, 1.0);
            found += vec4f(c / max(most, FAINT), 1.0) * share;
        }
    }
    let seen = found / max(places, 1.0);
    let passed = frame.time - eye.time;
    let at_once = frame.lens.x > 0.5 || eye.exposure <= 0.0 || passed < 0.0 || passed > 1.5;
    // Leaves that sway in front of it let it flash, but not flicker.
    eye.sun = mix(eye.sun, seen, select(1.0 - exp(-passed / 0.07), 1.0, at_once));
    eye.at = vec4f(vec2f(dot(frame.day.xyz, frame.right), dot(frame.day.xyz, frame.up)) / (plane * max(ahead, 0.05)), plane);
}

// Opens the eye in the shade and closes it a little in glaring light, never by much:
// a dark street should still look dark.
@compute @workgroup_size(1)
fn adapt() {
    // How bright a street in the sun is on average.
    const USUAL = 0.17;
    let size = vec2i(textureDimensions(finer));
    var sum = 0.0;
    var weights = 0.0;
    for (var y = 0; y < size.y; y++) {
        for (var x = 0; x < size.x; x++) {
            // What lies ahead on the ground counts most, and the sky hardly at all.
            let at = (vec2f(f32(x), f32(y)) + 0.5) / vec2f(size) - vec2f(0.5, 0.62);
            let weight = exp(-3.5 * at.x * at.x - 7.0 * at.y * at.y);
            let c = textureLoad(finer, vec2i(x, y), 0).rgb;
            sum += weight * log2(clamp(dot(c, BRIGHT), 0.01, 2.0));
            weights += weight;
        }
    }
    let seen = exp2(sum / max(weights, 1e-5));
    // Where only lamps shine, their light is already made for the screen. And rain makes a dark day, to eyes as well.
    let widest = mix(1.4, 1.25, frame.weather.y * smoothstep(0.0, 0.12, frame.day.y));
    let wanted = select(clamp(pow(USUAL / seen, 0.40), 0.85, widest), 1.0, frame.lens.z > 0.5);
    let passed = frame.time - eye.time;
    // A picture has no moment before it, and neither has a sudden change of place.
    let at_once = frame.lens.x > 0.5 || eye.exposure <= 0.0 || passed < 0.0 || passed > 1.5;
    // Eyes get used to glare faster than to the dark.
    let speed = select(1.1, 2.6, wanted < eye.exposure);
    eye.exposure = mix(eye.exposure, wanted, select(1.0 - exp(-speed * passed), 1.0, at_once));
    eye.time = frame.time;
    eye.seen = seen;
}
