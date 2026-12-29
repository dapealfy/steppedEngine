// waterEngine: what the sea, lakes, rivers and waterfalls have in common. They
// are drawn after everything solid, in a pass of their own, so that they see
// what lies below and behind them. Matches water.rs.

struct Water {
    // Which way the camera looks, seen from above, and half the angle that it
    // takes in.
    heading: vec2f,
    spread: f32,
    // What the camera is in: 0 for air, 1 for the sea, 2 for a lake, 3 for a river.
    sunken: f32,
    // The windows of waves around people, and around cars and boats: the north-western corner
    // of each, its width in metres, and how much of it to show. Matches ripples.rs.
    ripples: array<vec4f, 2>,
    // How high the water stands that the camera is in, and the middle and the radius of the place
    // where no waves come in as they do on a beach.
    surface: vec4f,
    // How high each lake stands, and its corners in the north-west and south-east.
    levels: array<vec4f, 16>,
    boxes: array<vec4f, 64>,
    // Where the sea is calm, and the beaches where one can surf: see breakers.wgsl.
    lees: array<Lee, 3>,
    beaches: array<Beach, 3>,
    // The crests that a strip of finer water follows: the number of the beach, that of the wave, and where
    // along the shore the middle of the strip is. Less than nothing for the beach means that there is none.
    strips: array<vec4f, 4>,
}

@group(3) @binding(0) var<uniform> water: Water;
// Everything solid with the sky behind it, as the camera sees it.
@group(3) @binding(1) var solid: texture_2d<f32>;
@group(3) @binding(2) var solid_depth: texture_depth_multisampled_2d;
// The closest solid thing in squares of two pixels, then four, and so on, and the closest one
// that is not the ground. Depth is reversed: closer is more, and nothing at all is zero.
@group(3) @binding(3) var nearest_depth: texture_2d<f32>;
// Pictures of water repeat.
@group(3) @binding(4) var wave_sampler: sampler;
@group(3) @binding(5) var wave_moved: texture_2d_array<f32>;
@group(3) @binding(6) var wave_leaning: texture_2d_array<f32>;
// Foam at two sizes, soft patches, and drops. Falling water: how thick it is, its
// threads, how much thicker it gets to the right, and soft patches.
@group(3) @binding(7) var foam_map: texture_2d_array<f32>;
// Waves that people make: height, slopes, and foam. The same of cars and boats.
@group(3) @binding(8) var ripple_map: texture_2d<f32>;
@group(3) @binding(14) var wake_map: texture_2d<f32>;
// The land from above: its colour, and how high it reaches with its trees.
@group(3) @binding(9) var land_map: texture_2d<f32>;
// Which lake covers each square of the ground, counted from 1.
@group(3) @binding(10) var lake_map: texture_2d<u32>;
// The light that ripples gather on the ground: close below them, and deeper.
@group(3) @binding(11) var caustic_map: texture_2d<f32>;
// Everything solid with the sky behind it, softer and softer.
@group(3) @binding(12) var soft: texture_2d<f32>;
@group(3) @binding(13) var soft_sampler: sampler;

// How wide each square of wind waves is, in metres. Matches SIZES in waves.rs.
const WAVE_SIZES = vec3f(233.0, 34.0, 5.3);
// What bubbles add to the light that water scatters back.
const BUBBLES = vec3f(0.10, 0.145, 0.135);
// How much slower light is in water than in air.
const DENSER = 1.333;

// What water does to light: how much of each colour it swallows on every metre,
// and what it scatters back.
struct Murk {
    absorbed: vec3f,
    scattered: vec3f,
}

// Red light is gone after a few metres, blue light much later. In shallow bays
// the plants take some of the blue, and the ground is stirred up.
fn murk_of_sea(depth: f32) -> Murk {
    let open = smoothstep(4.0, 24.0, depth);
    return Murk(
        mix(vec3f(0.36, 0.070, 0.088), vec3f(0.30, 0.050, 0.030), open),
        mix(vec3f(0.017, 0.118, 0.103), vec3f(0.004, 0.036, 0.062), open),
    );
}

const MURK_OF_LAKES = Murk(vec3f(0.60, 0.26, 0.34), vec3f(0.0075, 0.0225, 0.0195));
// Rivers in the tropics carry earth: they are murky, green and brown.
const MURK_OF_RIVERS = Murk(vec3f(0.85, 0.66, 1.05), vec3f(0.052, 0.058, 0.032));

// Waves

struct Ruffled {
    // Metres that the surface climbs per metre to the east and to the south.
    slope: vec2f,
    // The mean square of what a pixel can't resolve of it.
    rough: f32,
    // How close its crests are to breaking.
    crest: f32,
}

// `share` is how much there is of the swell, of the wind waves and of their ripples.
fn ruffled(p: vec2f, dx: vec2f, dy: vec2f, share: vec3f) -> Ruffled {
    var result = Ruffled(vec2f(0.0), 0.0, 0.0);
    for (var i = 0; i < 3; i++) {
        if share[i] <= 0.0 {
            continue;
        }
        let size = WAVE_SIZES[i];
        let it = textureSampleGrad(wave_leaning, wave_sampler, p / size, i, dx / size, dy / size);
        result.slope += share[i] * it.xy;
        result.rough += share[i] * share[i] * max(it.z - dot(it.xy, it.xy), 0.0);
        result.crest += share[i] * it.w;
    }
    return result;
}

// How far the water has moved from its place at rest: east, up and south. Waves
// shorter than a few cells of the grid would only make it jump about.
fn heaved(p: vec2f, cell: f32, share: vec3f) -> vec3f {
    let shown = share * (1.0 - smoothstep(vec3f(3.0, 0.5, 0.06), vec3f(9.0, 1.4, 0.2), vec3f(cell)));
    var moved = vec3f(0.0);
    for (var i = 0; i < 3; i++) {
        if shown[i] > 0.0 {
            moved += shown[i] * textureSampleLevel(wave_moved, wave_sampler, p / WAVE_SIZES[i], i, 0.0).xyz;
        }
    }
    return moved;
}

// Height, slopes and foam of the waves in one of the two windows, for a pixel or a cell of
// the grid that covers `dx` and `dy`.
fn in_window(map: texture_2d<f32>, window: vec4f, p: vec2f, dx: vec2f, dy: vec2f) -> vec4f {
    let wide = window.z;
    let inside = (p - window.xy) / max(wide, 1.0);
    let rim = min(inside, 1.0 - inside);
    let room = min(rim.x, rim.y);
    if window.w <= 0.0 || room <= 0.0 {
        return vec4f(0.0);
    }
    let it = textureSampleGrad(map, wave_sampler, p / wide, dx / wide, dy / wide);
    // Steeper than this it would be a wall, which a surface seen from above can't show.
    let slope = it.yz * min(1.0, 1.1 / max(length(it.yz), 1e-4));
    return vec4f(it.x, slope, it.w) * smoothstep(0.0, 0.06, room) * window.w;
}

// Those of everything that moves in the water.
fn rippled(p: vec2f, dx: vec2f, dy: vec2f) -> vec4f {
    let small = in_window(ripple_map, water.ripples[0], p, dx, dy);
    let large = in_window(wake_map, water.ripples[1], p, dx, dy);
    return vec4f(small.xyz + large.xyz, max(small.w, large.w));
}

// The slopes of such waves as far as a camera in the direction of `view` sees them: the side of
// a steep one that leans away from it is hidden behind the crest, and would look like ink, or like
// a rope as blue as the sky.
fn faced(slope: vec2f, view: vec3f) -> vec2f {
    let flat = view.xz / max(length(view.xz), 1e-3);
    let most = 0.42 * max(view.y, 0.0) / max(length(view.xz), 1e-3);
    return slope - flat * max(dot(slope, flat) - most, 0.0);
}

// Every drop of rain sends a small ring over the water. They are to be seen from close by.
fn rained(p: vec2f, metres: f32) -> vec2f {
    let share = frame.weather.y * (1.0 - smoothstep(8.0, 26.0, metres));
    var slope = vec2f(0.0);
    if share <= 0.0 {
        return slope;
    }
    for (var i = 0; i < 2; i++) {
        let grid = p * (2.4 + 1.1 * f32(i)) + 0.37 * f32(i);
        let cell = vec2i(floor(grid));
        let turns = frame.time * 1.8 + 7.0 * hash(cell + vec2i(3, 17 * i));
        // The next one falls somewhere else.
        let number = i32(floor(turns)) % 1024;
        let age = fract(turns);
        let at = 0.3 + 0.4 * vec2f(hash(cell + vec2i(number, 5)), hash(cell + vec2i(11, number)));
        let offset = fract(grid) - at;
        let away = length(offset);
        let wave = away - 0.29 * age;
        slope += offset / max(away, 0.002) * (sin(85.0 * wave) * exp(-420.0 * wave * wave) * (1.0 - age));
    }
    return 0.17 * share * slope;
}

// How far apart the places are that a pixel and those to its right and below it show, on water
// that climbs so steeply to the east and to the south, without any smaller waves: east and south
// of each. The cells of the grid lean this way and that, and close to the camera one would see them.
fn covered(world: vec3f, slope: vec2f) -> vec4f {
    let offset = world - frame.eye;
    let metres = max(dot(offset, frame.forward), 1e-3);
    let ray = offset / metres;
    let up = vec3f(-slope.x, 1.0, -slope.y);
    let least = 0.003 + 0.06 * min(length(slope), 1.0);
    let leans = dot(ray, up);
    let falls = select(min(leans, -least), max(leans, least), leans > 0.0);
    let size = vec2f(textureDimensions(solid));
    let across = frame.right * (2.0 / size.x);
    let down = frame.up * (-2.0 / size.y);
    return metres * vec4f(across.xz - ray.xz * (dot(across, up) / falls), down.xz - ray.xz * (dot(down, up) / falls));
}

// The picture of foam repeats after some metres, and whoever looks at the sea from the air would see that. So
// it never lies flat on the water: every place is moved a little, and each one differently.
fn strayed(p: vec2f) -> vec2f {
    return p + 2.8 * (vec2f(patches(p / 6.1), patches(p / 7.9 + 31.7)) - 0.5);
}

// Pieces of that picture side by side, each of them cut out somewhere else, so that it does not repeat at all.
// Which ones lie at a place depends on `lot`: it is never less than zero, and one more is the next piece.
fn strewn(at: vec2f, dx: vec2f, dy: vec2f, lot: f32) -> vec4f {
    let number = floor(lot);
    let one = textureSampleGrad(foam_map, wave_sampler, at + fract(number * vec2f(0.7549, 0.5698)), 0, dx, dy);
    let two = textureSampleGrad(foam_map, wave_sampler, at + fract((number + 1.0) * vec2f(0.7549, 0.5698)), 0, dx, dy);
    // The thicker one of them stays on top for longer.
    return mix(one, two, smoothstep(0.25, 0.75, lot - number - 0.25 * (one.r - two.r)));
}

// Water that wind, a beach or a car has churned up. At first it is full of bubbles,
// then they gather into a thin net that tears apart. Returns how much foam covers
// it, and how pale the bubbles below the surface make it.
fn churned(p: vec2f, dx: vec2f, dy: vec2f, amount: f32) -> vec2f {
    if amount <= 0.004 {
        return vec2f(0.0);
    }
    // What is smaller than a pixel would only flicker.
    let covers = max(length(dx), length(dy));
    let broad = patches(p / 23.0);
    let narrow = mix(patches(p / 7.3 + 4.1), 0.5, smoothstep(2.0, 6.0, covers));
    let q = strayed(p);
    let turned = vec2f(0.8 * q.x - 0.6 * q.y, 0.6 * q.x + 0.8 * q.y);
    let along = vec2f(0.8 * dx.x - 0.6 * dx.y, 0.6 * dx.x + 0.8 * dx.y);
    let aside = vec2f(0.8 * dy.x - 0.6 * dy.y, 0.6 * dy.x + 0.8 * dy.y);
    let wide = strewn(turned / 5.3, along / 5.3, aside / 5.3, 9.0 * broad + 5.0 * narrow);
    let close = textureSampleGrad(foam_map, wave_sampler, q / 1.7, 0, dx / 1.7, dy / 1.7);
    let tiny = textureSampleGrad(foam_map, wave_sampler, turned / 0.43, 0, along / 0.43, aside / 0.43);
    // In some places it is thicker than in others.
    let cloud = 0.42 * wide.b + 0.30 * narrow + 0.28 * broad;
    let thick = clamp(amount * (0.25 + 1.5 * cloud), 0.0, 1.0);
    let net = 0.34 * wide.r + 0.36 * close.r + 0.16 * close.g + 0.14 * tiny.g;
    let left = 0.86 - 0.62 * thick;
    let cover = smoothstep(left, left + 0.34, net) * (0.22 + 0.62 * thick) * (0.55 + 0.45 * tiny.r + 0.25 * close.g);
    return vec2f(clamp(cover, 0.0, 1.0), smoothstep(0.0, 0.9, amount) * (0.35 + 1.0 * cloud));
}

// Foam is a heap of bubbles, higher in some places than in others: how much it leans to the east
// and to the south, and how thick it is, from 0 to 1.
fn heaped(p: vec2f, dx: vec2f, dy: vec2f) -> vec3f {
    const APART = 0.025;
    const HIGH = 0.034;
    let q = strayed(p);
    var heights = vec3f(0.0);
    for (var i = 0; i < 3; i++) {
        let at = q + APART * vec2f(f32(i == 1), f32(i == 2));
        let it = textureSampleGrad(foam_map, wave_sampler, at / 1.7, 0, dx / 1.7, dy / 1.7);
        heights[i] = it.r + 0.6 * it.g;
    }
    return vec3f((heights.yz - heights.x) * (HIGH / APART), smoothstep(0.10, 0.85, heights.x));
}

// The ground

fn ground_below(p: vec2f) -> f32 {
    let last = vec2i(textureDimensions(heights)) - 1;
    let at = (clamp(p, vec2f(-frame.half_size), vec2f(frame.half_size)) + frame.half_size) / frame.spacing;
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

// Where a place is on the screen, from 0 to 1, and its depth.
fn on_screen(world: vec3f) -> vec3f {
    let clip = frame.view_projection * vec4f(world, 1.0);
    return vec3f(clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5, clip.z / clip.w);
}

// The solid thing at a pixel, from its depth. The sky is a thousand kilometres away.
fn solid_at(uv: vec2f, depth: f32) -> vec3f {
    let xy = uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
    let ray = frame.forward + frame.right * xy.x + frame.up * xy.y;
    return frame.eye + ray * (frame.clouds.z / max(depth, 1e-7));
}

// Light

fn fresnel(cosine: f32) -> f32 {
    return 0.02 + 0.98 * pow(1.0 - clamp(cosine, 0.0, 1.0), 5.0);
}

// The same for rough water, where hardly a wave shows its flat side to a low
// camera (Bruneton 2010).
fn rough_fresnel(cosine: f32, rough: f32) -> f32 {
    let spread = sqrt(rough);
    let power = 5.0 * exp(-2.69 * spread);
    return 0.02 + 0.98 * pow(1.0 - clamp(cosine, 0.0, 1.0), power) / (1.0 + 22.7 * pow(spread, 1.5));
}

// The sun in all the little faces of the water that mirror it into the camera.
fn glitter(slope: vec2f, rough: f32, view: vec3f) -> vec3f {
    let middle = normalize(view + frame.sun);
    if middle.y <= 0.05 || frame.sun.y <= 0.0 {
        return vec3f(0.0);
    }
    let off = middle.xz / -middle.y - slope;
    // The sun is a disc, so that even a mirror spreads it a little.
    let spread = rough + 6e-5;
    let faces = exp(-dot(off, off) / spread) / (PI * spread);
    let up = middle.y * middle.y;
    let shown = fresnel(dot(view, middle)) * faces / (4.0 * max(view.y, 0.06) * up * up);
    // Behind clouds it is no longer a disc.
    return light.sun * min(shown, 22.0) * (1.0 - frame.weather.x);
}

// What falls on level water, as light on a matt surface.
fn arriving_at(world: vec3f, lit: f32) -> vec3f {
    under_lamps(world, vec3f(0.0, 1.0, 0.0));
    return light.sun * max(frame.sun.y, 0.0) * lit + skylight(vec3f(0.0, 1.0, 0.0)) + from_lamps(vec3f(0.0, 1.0, 0.0));
}

// Reflections. All colours from here on are as bright as on the screen.

struct Traced {
    colour: vec3f,
    // How sure it is that the ray ends there.
    sure: f32,
    // How sure it is that nothing solid is in its way.
    free: f32,
    // It passed behind something, where land may be that the screen does not show.
    behind: bool,
}

// The disc of the sun is left to `glitter`. Matches nearest.wgsl.
const BRIGHTEST = 8.0;

// The screen around a place, blurred over a part of its width and height.
fn softened(uv: vec2f, wide: vec2f) -> vec3f {
    let sharp = 1.0 - smoothstep(1.0, 3.0, wide.y * f32(textureDimensions(solid).y));
    var colour = vec3f(0.0);
    if sharp > 0.0 {
        colour += sharp * min(textureSampleLevel(solid, smooth_sampler, uv, 0.0).rgb, vec3f(BRIGHTEST));
    }
    if sharp < 1.0 {
        colour += (1.0 - sharp) * textureSampleGrad(soft, soft_sampler, uv, vec2f(wide.x, 0.0), vec2f(0.0, wide.y)).rgb;
    }
    return colour;
}

fn inside_screen(uv: vec2f) -> f32 {
    let rim = min(uv, 1.0 - uv);
    return smoothstep(0.0, 0.10, min(rim.x, rim.y));
}

// Follows a ray over the screen, through squares that get larger where nothing
// is in its way ("Hi-Z Screen-Space Cone-Traced Reflections", Uludag 2014).
// `spread` are the angles that the mirror blurs its picture by, across and down.
fn traced(world: vec3f, ray: vec3f, spread: vec2f) -> Traced {
    let on_the_screen = spread / (2.0 * vec2f(length(frame.right), length(frame.up)));
    var result = Traced(vec3f(0.0), 0.0, 0.0, false);
    let near = frame.clouds.z;
    let pixels = vec2f(textureDimensions(solid));
    let size = 0.5 * pixels;
    let from_here = frame.view_projection * vec4f(world, 1.0);
    let along = frame.view_projection * vec4f(ray, 0.0);
    var reach = 5000.0;
    if along.w < 0.0 {
        // Towards the camera: only until just before it.
        reach = min(reach, 0.9 * from_here.w / -along.w);
    }
    let to_there = from_here + along * reach;
    if from_here.w < 0.2 || to_there.w < 0.02 {
        return result;
    }
    let start = vec3f((from_here.xy / from_here.w * vec2f(0.5, -0.5) + 0.5) * size, near / from_here.w);
    let end = vec3f((to_there.xy / to_there.w * vec2f(0.5, -0.5) + 0.5) * size, near / to_there.w);
    var way = end - start;
    if length(way.xy) < 1.0 {
        return result;
    }
    way = vec3f(select(way.xy, vec2f(1e-4), abs(way.xy) < vec2f(1e-4)), way.z);
    // Where it leaves the screen.
    let border = select(-start.xy, size - start.xy, way.xy > vec2f(0.0)) / way.xy;
    let last = min(1.0, min(border.x, border.y));
    let forward = vec2f(way.xy > vec2f(0.0));
    let nudge = 0.02 / max(abs(way.x), abs(way.y));

    var t = 1.5 / length(way.xy);
    var level = 1;
    var hidden = false;
    for (var i = 0; i < 44 && t < last; i++) {
        let at = start + way * t;
        let wide = f32(1 << u32(level));
        let cell = floor(at.xy / wide);
        let leaves = ((cell + forward) * wide - start.xy) / way.xy;
        let next = min(leaves.x, leaves.y) + nudge;
        let closest = textureLoad(nearest_depth, vec2i(cell), level).r;
        let after = start.z + way.z * next;
        if min(at.z, after) > closest {
            // In front of everything in this square.
            t = next;
            level = min(level + 1, 5);
        } else if level > 0 {
            // It goes behind something here: look closer from there on.
            let meets = (closest - start.z) / way.z;
            t = select(t, meets, way.z < 0.0 && meets > t && meets < next);
            level -= 1;
        } else {
            let surface = near / max(closest, 1e-7);
            let gap = near / at.z - surface;
            if gap < 0.7 + 0.05 * surface {
                let hit = start + way * min(t + 0.5 * (next - t), last);
                let uv = hit.xy / size;
                // The further away it is from the water, the more it is blurred.
                let away = distance(solid_at(uv, hit.z), world);
                result.colour = softened(uv, on_the_screen * (away * hit.z / near));
                result.sure = inside_screen(uv);
                return result;
            }
            // It passes far behind this one.
            hidden = true;
            t = next;
        }
    }
    if last < 1.0 {
        return result;
    }
    // Nothing but the sky, or a hill beyond everything else. After passing behind a palm
    // it still ends there, unless something hides the end as well.
    result.behind = hidden || t < last;
    if result.behind && textureLoad(nearest_depth, clamp(vec2i(end.xy), vec2i(0), vec2i(size) - 1), 0).r > end.z {
        return result;
    }
    let uv = end.xy / size;
    result.free = select(1.0, 0.0, result.behind);
    result.sure = inside_screen(uv);
    result.colour = softened(uv, on_the_screen * reach / to_there.w);
    return result;
}

// How much of the sun reaches a place on the map of the land. Hills far away
// from it shade it as well as those next to it.
fn sun_over_land(place: vec3f, level: f32) -> f32 {
    // Close to what the camera sees, the shadow map of the furthest places knows it.
    let index = widest_map();
    let widest = frame.cascades[index];
    let at = (widest.matrix * vec4f(place + frame.sun * 2.0 * widest.texel, 1.0)).xyz;
    if all(abs(at.xy) < vec2f(0.96)) && at.z > 0.0 && at.z < 1.0 {
        let uv = at.xy * vec2f(0.5, -0.5) + 0.5;
        return textureSampleCompareLevel(shadow_maps, shadow_sampler, uv, index, at.z) * cloud_shadow(place);
    }
    let side = 2.0 * frame.half_size;
    var lit = 1.0;
    var t = 14.0;
    for (var i = 0; i < 7; i++) {
        let p = place + frame.sun * t;
        let top = textureSampleLevel(land_map, smooth_sampler, p.xz / side + 0.5, max(level, 1.0)).a;
        lit = min(lit, 0.5 + 6.0 * (p.y - top) / t);
        t *= 1.9;
    }
    return clamp(lit, 0.0, 1.0) * cloud_shadow(place);
}

// What the screen does not show, from a map of the land: hills and forests with
// their colours, lit like the real ones. The last number is how much of them there
// is, and how much open sky instead. `spread` is the angle of a blur.
fn land_along(world: vec3f, ray: vec3f, spread: f32) -> vec4f {
    let side = 2.0 * frame.half_size;
    let texel = side / f32(textureDimensions(land_map).x);
    let opens = max(spread, 0.14);
    // How far the land reaches into the blurred ray: from -1 where it only touches
    // it from below, to 1 where it fills all of it. And where that is.
    var most = -1.0;
    var place = 0.0;
    var met = false;
    var further = 3;
    var before = 0.0;
    var t = 5.0;
    // On the water the picture is so blurred that nobody misses what lies between two steps.
    for (var i = 0; i < 15 && further > 0 && most < 1.0; i++) {
        let p = world + ray * t;
        let uv = p.xz / side + 0.5;
        if any(abs(uv - 0.5) > vec2f(0.5)) || p.y > 3000.0 {
            break;
        }
        let level = log2(max(opens * t / texel, 1.0));
        let above = textureSampleLevel(land_map, smooth_sampler, uv, level).a - p.y;
        let into = above / (max(0.5 * spread, 0.004) * t);
        if into > most && !met {
            place = t;
        }
        most = max(most, into);
        if above > 0.0 && !met {
            // Between the last place in the air and the first below ground.
            var near = before;
            for (var j = 0; j < 3; j++) {
                let middle = 0.5 * (near + place);
                let q = world + ray * middle;
                let top = textureSampleLevel(land_map, smooth_sampler, q.xz / side + 0.5, level).a;
                if q.y < top { place = middle; } else { near = middle; }
            }
            met = true;
        }
        further -= i32(met);
        before = t;
        t *= 1.55;
    }
    if most <= -1.0 {
        return vec4f(0.0);
    }
    let level = log2(max(opens * place / texel, 1.0));
    let step = exp2(level) * texel;
    let beside = world.xz + ray.xz * place;
    let at = beside / side + 0.5;
    let here = textureSampleLevel(land_map, smooth_sampler, at, level);
    let east = textureSampleLevel(land_map, smooth_sampler, at + vec2f(step / side, 0.0), level).a;
    let south = textureSampleLevel(land_map, smooth_sampler, at + vec2f(0.0, step / side), level).a;
    let hit = vec3f(beside.x, min(here.a, world.y + ray.y * place), beside.y);
    let n = normalize(vec3f(here.a - east, step, here.a - south));
    let facing = max(dot(n, frame.sun), 0.0);
    var sun = vec3f(0.0);
    if facing > 0.0 {
        sun = light.sun * facing * sun_over_land(hit + n * step, level);
    }
    // Crowns and the gaps between them, so that a forest is not a smooth wall.
    var grain = patches(vec2f(hit.x + hit.z, hit.y * 1.6) / 5.0) * 0.6 + patches(hit.xz / 2.3) * 0.4;
    grain = mix(grain, 0.5, smoothstep(2.0, 9.0, spread * place));
    let colour = here.rgb / PI * (sun + 0.75 * skylight(n) + 0.3 * light.ground.rgb) * (0.45 + 1.1 * grain);
    // As much air lies in front of it as at the closest border of the screen.
    let clip = frame.view_projection * vec4f(hit, 1.0);
    let aside = clip.xy / max(abs(clip.w), 1e-3) * vec2f(0.5, -0.5);
    let border = 0.5 + aside * min(1.0, 0.49 / max(max(abs(aside.x), abs(aside.y)), 1e-4));
    return vec4f(
        through_air(colour, border, distance(hit, frame.eye)) * light.exposure,
        smoothstep(-1.0, 1.0, most),
    );
}

// How high the land ahead of a place rises above it: metres for each metre away. A ray that goes
// up more steeply only meets the sky, and `land_along` need not look for anything.
fn skyline(place: vec3f, ahead: vec2f) -> f32 {
    let side = 2.0 * frame.half_size;
    let texel = side / f32(textureDimensions(land_map).x);
    var most = 0.0;
    var t = 6.0;
    for (var i = 0; i < 13; i++) {
        // As far to both sides as waves turn a ray aside. Only the mean of each circle is known.
        for (var j = -2; j <= 2; j++) {
            let turn = 0.28 * f32(j);
            let way = vec2f(ahead.x * cos(turn) - ahead.y * sin(turn), ahead.x * sin(turn) + ahead.y * cos(turn));
            let uv = clamp((place.xz + way * t) / side + 0.5, vec2f(0.001), vec2f(0.999));
            let top = textureSampleLevel(land_map, wave_sampler, uv, log2(max(0.28 * t / texel, 1.0))).a;
            most = max(most, (top - place.y) / t);
        }
        t *= 1.62;
    }
    return 1.35 * most + 0.03;
}

// What the water mirrors along a ray, as bright as on the screen, and blurred by
// two angles: across the ray, and up and down. `most` is the skyline there, and `share` how
// much of the picture shows.
fn mirrored(world: vec3f, ray: vec3f, spread: vec2f, most: f32, share: f32) -> vec3f {
    // Where hardly anything of it shows, the sky will do.
    let sought = smoothstep(0.035, 0.07, share);
    var seen = Traced(vec3f(0.0), 0.0, 1.0, false);
    if sought > 0.0 {
        seen = traced(world, ray, spread);
        if sought >= 1.0 && seen.sure >= 0.999 && !seen.behind {
            return seen.colour;
        }
    }
    var land = vec4f(0.0);
    if seen.free < 0.5 && ray.y < (most + 0.6 * spread.y) * length(ray.xz) {
        land = land_along(world, ray, spread.y);
    }
    var sky = vec3f(0.0);
    if land.a < 0.999 || sought < 1.0 {
        sky = min(roughly_reflected_sky(ray, world, spread.y) * light.exposure, vec3f(BRIGHTEST));
    }
    // Where the map has land that fills most of the ray, the sky behind it is not mirrored.
    let sure = seen.sure * select(1.0, 1.0 - smoothstep(0.5, 0.9, land.a), seen.behind);
    return mix(sky, mix(mix(sky, land.rgb, land.a), seen.colour, sure), sought);
}

// Looking through the surface

struct Below {
    // What is solid there, seen through the water.
    colour: vec3f,
    place: vec3f,
    // How far below the surface that is, straight down, and how far behind it
    // the closest thing at this pixel is.
    depth: f32,
    gap: f32,
    // Which way light from there comes up to the surface.
    bent: vec3f,
    // The same pixel without any water and what its alpha says, how much of it the water covers,
    // and whether that is somebody.
    plain: vec3f,
    says: f32,
    cover: f32,
    somebody: bool,
}

// How strongly the picture of what is in the water is bent. Water bends it by `DENSER`, but then
// somebody who swims looks squashed to a camera as low as that behind the player.
const BENDS = 1.2;
// What is wet mirrors less light at its own surface and swallows more of it: how much is left.
const WETTED = 0.72;

// Where a way through the water meets something.
struct Met {
    // The place in the picture, and the depth there of the thing that it meets. No depth: that is
    // the ground.
    uv: vec2f,
    depth: f32,
    // The picture shows what is at its end. Something may be in front of that.
    shown: bool,
}

// The first thing on the way from a pixel of the surface down to a place on the ground, or the
// ground itself. It goes through squares of the picture, which are large as long as there is
// nothing but ground in them.
// What the way only passes behind hides a part of it, and does not lie on it.
fn meets(position: vec4f, to: vec3f) -> Met {
    let near = frame.clouds.z;
    let size = 0.5 * vec2f(textureDimensions(solid));
    let to_there = frame.view_projection * vec4f(to, 1.0);
    if to_there.w < near {
        return Met(vec2f(0.0), 0.0, false);
    }
    let start = vec3f(0.5 * position.xy, position.z);
    let end = vec3f((to_there.xy / to_there.w * vec2f(0.5, -0.5) + 0.5) * size, near / to_there.w);
    var steps = end - start;
    steps = vec3f(select(steps.xy, vec2f(1e-4), abs(steps.xy) < vec2f(1e-4)), steps.z);
    // Where it leaves the picture.
    let border = select(-start.xy, size - start.xy, steps.xy > vec2f(0.0)) / steps.xy;
    let last = min(border.x, border.y);
    let forward = vec2f(steps.xy > vec2f(0.0));
    let nudge = 0.02 / max(abs(steps.x), abs(steps.y));

    var t = 0.0;
    var level = 5;
    var passed = 0;
    for (var i = 0; i < 48 && t < min(last, 1.0); i++) {
        let at = start + steps * t;
        let wide = f32(1 << u32(level));
        let cell = floor(at.xy / wide);
        let leaves = ((cell + forward) * wide - start.xy) / steps.xy;
        let next = min(leaves.x, leaves.y) + nudge;
        let closest = textureLoad(nearest_depth, vec2i(cell), level).g;
        let after = start.z + steps.z * min(next, 1.0);
        if after > closest {
            t = next;
            level = min(level + 1, 5);
        } else if level > 0 {
            level -= 1;
        } else {
            // At the rim of something a pixel shows a part of it and a part of the ground behind it,
            // which would be far too bright for its depth: only what fills a pixel counts.
            let there = start.xy + steps.xy * clamp((closest - start.z) / min(steps.z, -1e-7), t, next);
            let pixel = vec2i(2.0 * there);
            let filled = min(textureLoad(solid_depth, pixel, 0), textureLoad(solid_depth, pixel, 3));
            let surface = near / max(filled, 1e-7);
            if surface < 0.15 + 1.04 * near / closest
                && near / at.z - surface < 0.08 + 0.012 * surface && near / after - surface > -0.02 {
                return Met(there / size, filled, true);
            }
            // It goes on behind this one. Whatever is wide hides all of it.
            passed++;
            if passed > 14 {
                return Met(vec2f(0.0), 0.0, false);
            }
            t = next;
        }
    }
    // Only the ground at its end, unless something in front hides a part of that. Beyond the
    // border of the picture the ground goes on as if a mirror stood there.
    let first = select(end.xy, -end.xy, end.xy < vec2f(0.0));
    let at = clamp(select(first, 2.0 * size - first, first > size), vec2f(0.0), size - 1.0);
    let thing = textureLoad(nearest_depth, vec2i(at), 0).g;
    return Met(at / size, 0.0, thing < select(1e-9, near / max(to_there.w - 0.3, near), last >= 1.0));
}

// The ground at a place that the picture does not show: what it shows of the ground close to that
// is like it. `uv` is where the water is, and `plain` what the camera would see there without it.
fn hidden_ground(uv: vec2f, away: f32, plain: vec3f, world: vec3f, place: vec3f) -> vec3f {
    let size = 0.5 * vec2f(textureDimensions(solid));
    if textureLoad(nearest_depth, vec2i(uv * size), 0).g == 0.0 {
        return plain;
    }
    // A third of a metre to one side, to the other, and further out.
    let aside = 0.35 / (2.0 * length(frame.right) * away);
    for (var i = 1; i <= 6; i++) {
        let at = vec2f(uv.x + aside * f32((i + 1) / 2) * select(-1.0, 1.0, (i & 1) == 1), uv.y);
        if at.x > 0.0 && at.x < 1.0 && textureLoad(nearest_depth, vec2i(at * size), 0).g == 0.0 {
            return textureSampleLevel(solid, smooth_sampler, at, 0.0).rgb;
        }
    }
    // Nothing but the map of the land knows it.
    let sand = textureSampleLevel(land_map, smooth_sampler, place.xz / (2.0 * frame.half_size) + 0.5, 0.0).rgb;
    let lit = sun_under_water(place, world.y - place.y, uv * vec2f(textureDimensions(solid)));
    return sand * arriving_at(world, lit) / PI * light.exposure;
}

// `position` is where a pixel of the water lies, `bed` how deep it is there.
fn below(position: vec4f, world: vec3f, view: vec3f, slope: vec2f, bed: f32) -> Below {
    let pixel = vec2i(position.xy);
    let size = vec2f(textureDimensions(solid));
    var result: Below;
    let plain = textureLoad(solid, pixel, 0);
    result.plain = plain.rgb;
    result.says = plain.a;
    result.somebody = somebody(plain.a);
    result.cover = 0.0;
    var behind = 0.0;
    for (var i = 0; i < 4; i++) {
        let sampled = textureLoad(solid_depth, pixel, i);
        if sampled < position.z {
            result.cover += 0.25;
            behind = max(behind, sampled);
        }
    }
    let straight = solid_at(position.xy / size, behind);
    let normal = normalize(vec3f(-slope.x, 1.0, -slope.y));
    result.bent = refract(-view, normal, 1.0 / BENDS);
    // From here the light would come if nothing but the ground were in the water.
    result.place = world + result.bent * (clamp(bed, 0.02, 30.0) / max(-result.bent.y, 0.25));
    let met = meets(position, result.place);
    if met.shown {
        result.colour = textureSampleLevel(solid, smooth_sampler, met.uv, 0.0).rgb;
    } else {
        result.colour = hidden_ground(position.xy / size, frame.clouds.z / max(behind, 1e-7), result.plain, world, result.place);
    }
    if met.shown && met.depth > 0.0 {
        // The ground is as dark as wet ground already. Anything else is lit as if it were dry.
        let found = solid_at(met.uv, met.depth);
        let wet = smoothstep(0.15, 0.40, found.y - result.place.y) * smoothstep(0.0, 0.06, world.y - found.y);
        let bright = dot(result.colour, vec3f(0.2126, 0.7152, 0.0722));
        result.colour *= mix(1.0, WETTED / (1.0 + 0.35 * bright), wet);
        result.place = found;
    }
    result.depth = max(min(world.y - result.place.y, max(bed, 0.0) + 2.0), 0.0);
    result.gap = distance(straight, world);
    return result;
}

// The same for water that is too thick or too white to see anything through it.
fn hides(position: vec4f) -> Below {
    let pixel = vec2i(position.xy);
    var result: Below;
    let plain = textureLoad(solid, pixel, 0);
    result.plain = plain.rgb;
    result.says = plain.a;
    result.somebody = somebody(plain.a);
    result.cover = 0.0;
    for (var i = 0; i < 4; i++) {
        result.cover += select(0.0, 0.25, textureLoad(solid_depth, pixel, i) < position.z);
    }
    result.colour = vec3f(0.0);
    result.place = vec3f(0.0);
    result.depth = 60.0;
    result.gap = 1e3;
    result.bent = vec3f(0.0, -1.0, 0.0);
    return result;
}

// Waves gather the light of the sun into bright lines on the ground below them.
// How much more of it there is than usual.
fn caustics(place: vec3f, depth: f32, share: vec3f) -> f32 {
    let shown = smoothstep(0.03, 0.4, depth) * (1.0 - smoothstep(5.0, 12.0, depth))
        * (1.0 - smoothstep(30.0, 80.0, distance(place, frame.eye)));
    if shown <= 0.0 {
        return 0.0;
    }
    // Where the light came in, bent towards the vertical.
    let p = place.xz + frame.sun.xz * (0.75 * depth);
    // Two looks at the picture, turned and at different sizes, never repeat.
    let turned = vec2f(0.79 * p.x + 0.61 * p.y, -0.61 * p.x + 0.79 * p.y);
    let one = textureSampleLevel(caustic_map, wave_sampler, p / WAVE_SIZES.z, 0.0).rg;
    let two = textureSampleLevel(caustic_map, wave_sampler, turned / (1.37 * WAVE_SIZES.z) + 0.4, 0.0).rg;
    let deep = smoothstep(0.5, 2.6, depth);
    let net = min(mix(one.r, one.g, deep), mix(two.r, two.g, deep) * 1.25);
    // The longer waves above them spread the light out or draw it together.
    let broad = 1.0 - textureSampleLevel(wave_moved, wave_sampler, p / WAVE_SIZES.y, 1, 0.0).w;
    let strong = clamp(share.z * 1.6, 0.0, 1.0) * (1.0 - 0.5 * smoothstep(2.8, 9.0, depth));
    return shown * (strong * (net - 0.72) + 0.8 * min(depth, 3.0) * share.y * broad);
}

// Rings and wakes are lenses as well: below their crests the ground is brighter, and below their
// hollows darker. This is how much, for the waves of one of the two windows.
fn lens_of(map: texture_2d<f32>, window: vec4f, p: vec2f, depth: f32, most: f32) -> f32 {
    let wide = window.z;
    let inside = (p - window.xy) / max(wide, 1.0);
    let rim = min(inside, 1.0 - inside);
    let room = min(rim.x, rim.y);
    if window.w <= 0.0 || room <= 0.0 {
        return 0.0;
    }
    // The sun is a disc, and the light spreads on its way.
    let cell = wide / f32(textureDimensions(map).x);
    let apart = max(1.5 * cell, 0.08 * depth);
    let level = log2(apart / cell);
    let step = apart / wide;
    let q = p / wide;
    let bends = textureSampleLevel(map, wave_sampler, q + vec2f(step, 0.0), level).y
        - textureSampleLevel(map, wave_sampler, q - vec2f(step, 0.0), level).y
        + textureSampleLevel(map, wave_sampler, q + vec2f(0.0, step), level).z
        - textureSampleLevel(map, wave_sampler, q - vec2f(0.0, step), level).z;
    let light = -(1.0 - 1.0 / DENSER) * depth * bends / (2.0 * apart);
    return clamp(light, -0.45, most) * smoothstep(0.0, 0.06, room) * window.w;
}

fn lenses(place: vec3f, depth: f32) -> f32 {
    if water.ripples[0].w + water.ripples[1].w <= 0.0 || depth > 9.0 {
        return 0.0;
    }
    // Where the light came in, as straight as the shadows on the ground.
    let p = place.xz + frame.sun.xz * (depth / max(frame.sun.y, 0.3));
    // Those of a wake lie further from it the deeper the water is, and would look like rails.
    let both = lens_of(ripple_map, water.ripples[0], p, depth, 0.6)
        + 0.8 * lens_of(wake_map, water.ripples[1], p, depth, 0.8) * (1.0 - smoothstep(0.8, 3.0, depth));
    if abs(both) < 0.01 {
        return 0.0;
    }
    // Below a hull and below somebody lies their own shadow.
    return both * sun_at_a_glance(place, 0.05) * (1.0 - smoothstep(4.0, 9.0, depth));
}

// Everything together

struct Look {
    slope: vec2f,
    rough: f32,
    // As in `Murk`.
    absorbed: vec3f,
    scattered: vec3f,
    // How much of the pixel is foam, and what that is like: see `heaped`.
    foam: f32,
    heap: vec3f,
    // How deep the ground is below this place.
    bed: f32,
    // How strong the waves are that throw light onto the bed.
    share: vec3f,
    // How much of its shine is left. Thin water on sand has less.
    shine: f32,
    // How steeply the land rises that it may mirror: see `skyline`.
    skyline: f32,
}

// The water that the camera is in.
fn murk_around() -> Murk {
    if water.sunken > 2.5 {
        return MURK_OF_RIVERS;
    } else if water.sunken > 1.5 {
        // From above it looks darker than it is inside.
        return Murk(MURK_OF_LAKES.absorbed, 3.5 * MURK_OF_LAKES.scattered);
    }
    return murk_of_sea(water.surface.x - ground_below(frame.eye.xz));
}

// What water without an end looks like from inside, as bright as on the screen:
// brighter towards the surface, and towards the sun.
fn glow(murk: Murk, way: vec3f) -> vec3f {
    let over = max(water.surface.x - frame.eye.y, 0.0);
    let arriving = arriving_at(frame.eye, cloud_shadow(frame.eye)) * exp(-murk.absorbed * 0.7 * over);
    let up = 0.5 + 0.5 * way.y;
    let beam = refract(-frame.sun, vec3f(0.0, 1.0, 0.0), 1.0 / DENSER);
    let ahead = max(-dot(way, beam), 0.0);
    return arriving / PI * murk.scattered * (0.6 + 2.4 * up * up + 2.4 * pow(ahead, 6.0)) * light.exposure;
}

// Something solid, seen by a camera that is in the water as well.
fn through_water(colour: vec3f, place: vec3f, pixel: vec2f) -> vec3f {
    let murk = murk_around();
    let offset = place - frame.eye;
    var far = length(offset);
    let way = offset / far;
    let over = water.surface.x - frame.eye.y;
    if way.y > 0.0 {
        far = min(far, over / way.y);
    }
    var seen = colour;
    let deep = water.surface.x - place.y;
    if deep > 0.0 && far < 200.0 {
        let lit = sun_from_around(place, 0.2, pixel);
        // Eyes get used to the dark down there.
        let lines = max(1.0 + 1.1 * lit * caustics(place, deep, vec3f(0.6, 0.8, 0.8)), 0.5);
        seen *= 1.8 * lines * exp(-murk.absorbed * 0.9 * deep);
    }
    return mix(glow(murk, way), seen, exp(-murk.absorbed * min(far, 1e3)));
}

// The surface from below. Within a round window it shows the world above, bent
// together, and all around that it mirrors the water itself.
fn from_below(world: vec3f, look: Look) -> vec4f {
    let murk = murk_around();
    let offset = world - frame.eye;
    let far = length(offset);
    let way = offset / far;
    let normal = normalize(vec3f(look.slope.x, -1.0, look.slope.y));
    let leaves = refract(way, normal, DENSER);
    var above = vec3f(0.0);
    var share = 1.0;
    if dot(leaves, leaves) > 0.0 {
        share = fresnel(-dot(leaves, normal));
        let ray = normalize(vec3f(leaves.x, max(leaves.y, 0.012), leaves.z));
        above = mirrored(world, ray, vec2f(3.4 * sqrt(look.rough)), look.skyline, 1.0);
    }
    // The ground below, as light as the water leaves it.
    let down = reflect(way, normal);
    let long = clamp(look.bed / max(-down.y, 0.02), 0.0, 200.0);
    let side = 2.0 * frame.half_size;
    let sand = textureSampleLevel(land_map, smooth_sampler, (world.xz + down.xz * long) / side + 0.5, 0.0).rgb;
    let arriving = arriving_at(world, cloud_shadow(world));
    let bed = sand * arriving / PI * exp(-murk.absorbed * look.bed) * light.exposure;
    let image = mix(glow(murk, vec3f(down.x, -abs(down.y), down.z)), bed, exp(-murk.absorbed * long));
    var colour = mix(above, image, share);
    // Foam lets some light through.
    colour = mix(colour, arriving / PI * 0.45 * light.exposure, 0.8 * look.foam);
    colour = mix(glow(murk, way), colour, exp(-murk.absorbed * far));
    return vec4f(min(colour, vec3f(6.0e4)), WATERY);
}

// Water as the camera sees it, over what is behind it.
fn finished(position: vec4f, world: vec3f, look: Look, seen: Below) -> vec4f {
    if water.sunken > 0.0 {
        return from_below(world, look);
    }
    let offset = frame.eye - world;
    let metres = length(offset);
    let view = offset / metres;
    let screen = position.xy / vec2f(textureDimensions(solid));
    // The light inside of water spreads for metres before it comes out again, so
    // shadows on it have no sharp edges. Waves bend it, and they sway.
    let sways = vec3f(look.slope.x, 0.0, look.slope.y) * (1.5 * clamp(look.bed, 0.0, 3.0));
    // Foam lies on top, where they are sharper.
    let spreads = clamp(0.6 * look.bed, 0.12, 4.0) * (1.0 - 0.85 * look.foam);
    let lit = sun_from_around(world + sways, spreads, position.xy);
    let arriving = arriving_at(world, lit);
    let air = air_until(screen, metres);

    // Light goes down to the ground, and comes back up at a slant.
    let path = seen.depth * (1.12 + 1.0 / max(-seen.bent.y, 0.3));
    let left = exp(-look.absorbed * path);
    let bright = max(1.0 + lit * (0.62 * caustics(seen.place, seen.depth, look.share) + lenses(seen.place, seen.depth)), 0.35);

    // Water far below its own horizon would mirror itself. It sees the sky instead.
    let normal = normalize(vec3f(-look.slope.x, 1.0, -look.slope.y));
    let facing = max(dot(normal, view), 0.0);
    // Faces that lean towards a low camera take up more of its view than others.
    let toward = view.xz / max(length(view.xz), 1e-4);
    let leaning = normalize(normal + vec3f(toward.x, 0.0, toward.y) * min(look.rough / max(view.y, 0.12), 0.35));
    var ray = reflect(-view, leaning);
    ray = normalize(vec3f(ray.x, max(abs(ray.y), 0.012), ray.z));
    let share = rough_fresnel(facing, look.rough) * look.shine;
    // Waves too small for a pixel blur the picture: up and down by twice as much as
    // they lean, and less across the flatter one looks at them.
    let blur = 3.4 * sqrt(look.rough);
    let image = mirrored(world, ray, vec2f(blur * max(view.y, 0.12), blur), look.skyline, share * (1.0 - look.foam));

    let own = arriving / PI * look.scattered * (1.0 - left);
    let through = left * bright * (1.0 - share);
    let lamps = lamp_gloss(world, normal, view, sqrt(sqrt(look.rough + 0.002)));
    let shining = (glitter(look.slope, look.rough, view) * lit + lamps) * look.shine;
    // In Play the mist lies over what the water mirrors as well. The sea would be dark up to a
    // pale horizon otherwise.
    let misty = select(0.0, share, sky_engine());
    var colour = seen.colour * through + image * (share - misty * (1.0 - air.a))
        + ((own * (1.0 - share) + shining) * air.a + air.rgb * ((1.0 - share) * (1.0 - left) + misty)) * light.exposure;

    // Foam is a heap of bubbles: white, and matt.
    if look.foam > 0.0 {
        let lift = normalize(vec3f(-0.7 * look.slope.x - look.heap.x, 1.0, -0.7 * look.slope.y - look.heap.y));
        let falling = light.sun * max(dot(lift, frame.sun), 0.0) * lit + skylight(lift) + from_lamps(lift);
        let bubbles = mix(vec3f(0.62, 0.71, 0.71), vec3f(0.87, 0.895, 0.90), look.heap.z);
        let white = (falling / PI * bubbles * air.a + air.rgb) * light.exposure;
        colour = mix(colour, white, look.foam);
    }
    // Below the horizon the sky map shows dark land. In Play keep the coastal
    // mist over the sea and let it brighten towards the sky at the waterline.
    let far = smoothstep(5000.0, AIR_REACH * 1000.0, metres) * frame.haze;
    if far > 0.0 {
        var distant: vec3f;
        if sky_engine() {
            let level = normalize(vec3f(-view.x, 0.003, -view.z));
            let sky = cloudy_sky(sky_light(sky_map, smooth_sampler, level), level, frame.eye);
            // The horizon moves away as the camera climbs. Keep a little blue
            // contrast at the rim even where the air map has run out.
            let height = max(frame.eye.y - frame.sea, 0.0);
            let horizon = max(AIR_REACH * 1000.0, sqrt(2.0 * EARTH * height));
            let mist = air.rgb + air.a * sky * vec3f(0.36, 0.58, 0.72);
            distant = mix(mist, sky * vec3f(0.79, 0.87, 0.93), smoothstep(5000.0, horizon, metres));
        } else {
            distant = held_back(sky_light(sky_map, smooth_sampler, -view), dot(-view, frame.day.xyz));
        }
        colour = mix(colour, distant * light.exposure, far);
    }
    colour = with_brush(min(colour, vec3f(6.0e4)), world.xz, fwidth(world.xz));
    // At the outline of a boat or a car a pixel that is mostly not water moves along with that.
    return vec4f(mix(seen.plain, colour, seen.cover), select(seen.says, WATERY, seen.cover > 0.5));
}

// The scene without water, for the water to be drawn onto.

struct Backdrop {
    @location(0) colour: vec4f,
    @builtin(frag_depth) depth: f32,
}

@vertex
fn cover(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    return vec4f(vec2f(f32((index << 1u) & 2u), f32(index & 2u)) * 2.0 - 1.0, 0.0, 1.0);
}

// At an edge the water may lie behind any of the samples, so the furthest counts.
@fragment
fn backdrop(@builtin(position) position: vec4f) -> Backdrop {
    let pixel = vec2i(position.xy);
    var depth = textureLoad(solid_depth, pixel, 0);
    for (var i = 1; i < 4; i++) {
        depth = min(depth, textureLoad(solid_depth, pixel, i));
    }
    var colour = textureLoad(solid, pixel, 0);
    if water.sunken > 0.0 {
        let place = solid_at(position.xy / vec2f(textureDimensions(solid)), max(depth, 1e-6));
        colour = vec4f(through_water(colour.rgb, place, position.xy), colour.a);
    }
    return Backdrop(colour, depth);
}
