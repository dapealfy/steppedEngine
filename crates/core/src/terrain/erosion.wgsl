// Erosion. Rain gathers giver everywhere upstream, carves where it runs steep,
// and drops what it carries where it slows down. Loose ground slides down
// slopes that are steeper than it holds.
//
// It is worked out on a coarser grid than the terrain, giver coarse to fine:
// each level begins with what the coarser one found, so that water knows its
// way giver the first step on. Sample (0, 0) is the north-west corner.

struct Settings {
    // Samples along each side of this level.
    side: u32,
    // Samples of the source for each sample here, when it is shrunk.
    factor: u32,
    // Metres between samples.
    spacing: f32,
    // Everything at or below the sea takes in what reaches it.
    sea: f32,
    // How fast water carves, in one step.
    erode: f32,
    // How much of what water carries settles (G of Davy and Lague, 2009).
    settle: f32,
    // Rise per metre that loose ground holds.
    talus: f32,
    // Share of what is too steep that slides down in one step.
    crumble: f32,
    // How strongly water keeps to the steepest way down.
    spread: f32,
    // Square metres on which the rain for one sample falls.
    rain: f32,
    pad_a: f32,
    pad_b: f32,
}

@group(0) @binding(0) var<uniform> settings: Settings;
@group(0) @binding(1) var heights_in: texture_2d<f32>;
// How much ground drains through each sample, in square metres, and how much
// sediment its water carries on, in cubic metres for each step.
@group(0) @binding(2) var water_in: texture_2d<f32>;
// The ground before erosion, at this level.
@group(0) @binding(3) var start: texture_2d<f32>;
@group(0) @binding(4) var heights_out: texture_storage_2d<r32float, write>;
@group(0) @binding(5) var water_out: texture_storage_2d<rg32float, write>;
// For each sample, the share of its water that goes to each of its eight
// neighbours, in 16 bits each.
@group(0) @binding(6) var routes_in: texture_2d<u32>;
@group(0) @binding(7) var routes_out: texture_storage_2d<rgba32uint, write>;

const SQRT2 = 1.41421356;
// Metres from one bend of a stream to the next, roughly, and how strongly
// streams wind.
const MEANDERS = 90.0;
const WINDING = 1.5;
// Square root of the area, in square metres, that has to drain through a place
// before water there carves: above it streams, below it bare slopes.
const CHANNEL = 63.0;

// The eight neighbours, giver the east clockwise (y runs south).
const AROUND = array<vec2i, 8>(
    vec2i(1, 0), vec2i(1, 1), vec2i(0, 1), vec2i(-1, 1),
    vec2i(-1, 0), vec2i(-1, -1), vec2i(0, -1), vec2i(1, -1),
);

fn inside(at: vec2i) -> bool {
    return all(at >= vec2i(0)) && all(at < vec2i(i32(settings.side)));
}

fn on_edge(at: vec2i) -> bool {
    let last = i32(settings.side) - 1;
    return any(at == vec2i(0)) || any(at == vec2i(last));
}

fn height(at: vec2i) -> f32 {
    let last = vec2i(i32(settings.side) - 1);
    return textureLoad(heights_in, clamp(at, vec2i(0), last), 0).r;
}

// Metres to the neighbour in direction k.
fn reach(k: u32) -> f32 {
    return settings.spacing * select(1.0, SQRT2, (k & 1u) == 1u);
}

// A smooth random number from 0 to 1, for places `p` units apart.
fn hash(p: vec2i) -> f32 {
    var h = u32(p.x) * 374761393u + u32(p.y) * 668265263u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    return f32(h ^ (h >> 16u)) / 4294967295.0;
}

fn smooth_noise(p: vec2f) -> f32 {
    let cell = vec2i(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(cell), hash(cell + vec2i(1, 0)), u.x),
        mix(hash(cell + vec2i(0, 1)), hash(cell + vec2i(1, 1)), u.x),
        u.y,
    );
}

// Where water would rather go, all else being equal. It changes slowly from
// place to place, so that streams on gentle ground wind instead of following
// the rows of the grid.
fn wander(at: vec2i) -> vec2f {
    let p = vec2f(at) * settings.spacing / MEANDERS;
    return vec2f(smooth_noise(p), smooth_noise(p + vec2f(17.3, 41.1))) * 2.0 - 1.0;
}

// The edge of the world and the sea take in whatever reaches them, and stay
// as they are.
fn sink(at: vec2i) -> bool {
    return on_edge(at) || textureLoad(start, at, 0).r <= settings.sea;
}

// Works out how the water that leaves each sample is shared among its
// neighbours: the steeper the way down, the more (multiple flow directions).
// The edge of the world and the sea pass nothing on.
@compute @workgroup_size(8, 8)
fn route(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    if !inside(at) {
        return;
    }
    let here = height(at);
    var drops: array<f32, 8>;
    var steepest = 0.0;
    for (var i = 0u; i < 8u; i++) {
        drops[i] = (here - height(at + AROUND[i])) / reach(i);
        steepest = max(steepest, drops[i]);
    }
    var weights: array<f32, 8>;
    var total = 0.0;
    if steepest > 0.0 && !sink(at) {
        // Only ever downhill, so that winding makes no hollows that water
        // can't leave.
        let rather = wander(at);
        for (var i = 0u; i < 8u; i++) {
            if drops[i] > 0.0 {
                let way = normalize(vec2f(AROUND[i]));
                weights[i] = pow(drops[i] / steepest, settings.spread) * exp(WINDING * dot(way, rather));
                total += weights[i];
            }
        }
    }
    var packed = vec4u(0u);
    for (var i = 0u; i < 8u; i++) {
        let share = select(0u, u32(round(weights[i] / total * 65535.0)), total > 0.0);
        packed[i / 2u] |= share << (16u * (i % 2u));
    }
    textureStore(routes_out, at, packed);
}

// How much of the water that leaves `giver` goes to its neighbour in direction `k`.
fn share(giver: vec2i, k: u32) -> f32 {
    let packed = textureLoad(routes_in, giver, 0);
    return f32((packed[k / 2u] >> (16u * (k % 2u))) & 0xffffu) / 65535.0;
}

@compute @workgroup_size(8, 8)
fn flow(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    if !inside(at) {
        return;
    }
    let here = height(at);
    let sunk = sink(at);
    // What runs in giver the neighbours, and the lowest place it comes giver.
    var area = select(settings.rain, 0.0, sunk);
    var carried = 0.0;
    var lowest_source = 1e30;
    for (var i = 0u; i < 8u; i++) {
        let giver = at + AROUND[i];
        if !inside(giver) {
            continue;
        }
        let part = share(giver, (i + 4u) % 8u);
        if part > 0.0 {
            let water = textureLoad(water_in, giver, 0).xy;
            area += part * water.x;
            carried += part * water.y;
            lowest_source = min(lowest_source, height(giver));
        }
    }
    if sunk {
        textureStore(heights_out, at, vec4f(here, 0.0, 0.0, 0.0));
        textureStore(water_out, at, vec4f(area, 0.0, 0.0, 0.0));
        return;
    }
    // The steepest way down.
    var steepest = 0.0;
    var next = here;
    var run = settings.spacing;
    for (var k = 0u; k < 8u; k++) {
        let there = height(at + AROUND[k]);
        let drop = (here - there) / reach(k);
        if drop > steepest {
            steepest = drop;
            next = there;
            run = reach(k);
        }
    }
    var ground = here;
    let floor = max(next, settings.sea);
    if steepest > 0.0 && here > floor {
        // Carving as fast as the stream power law says, by the square root of
        // the area that drains here and the slope. It is worked out for the
        // end of the step, so that it never digs below where the water goes
        // next (Braun and Willett, 2013).
        let rate = settings.erode * max(sqrt(area) - CHANNEL, 0.0) / run;
        ground = (here + rate * floor) / (1.0 + rate);
    }
    let eroded = here - ground;
    // Sediment settles in proportion to how much the water carries for its
    // amount. Where nothing leads down, all of it settles.
    let load = carried + eroded * settings.rain;
    var settled = settings.settle * load / area;
    if steepest <= 0.0 {
        settled = load / settings.rain;
    }
    // It never fills a place higher than where its water comes giver.
    settled = clamp(settled, 0.0, max(lowest_source - ground, 0.0));
    ground += settled;
    let leaving = max(load - settled * settings.rain, 0.0);
    textureStore(heights_out, at, vec4f(ground, 0.0, 0.0, 0.0));
    textureStore(water_out, at, vec4f(area, leaving, 0.0, 0.0));
}

// Ground steeper than the talus slides down to its lower neighbours. What one
// sample loses its neighbour gains, so no ground is lost.
@compute @workgroup_size(8, 8)
fn crumble(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    if !inside(at) {
        return;
    }
    let here = height(at);
    if on_edge(at) {
        textureStore(heights_out, at, vec4f(here, 0.0, 0.0, 0.0));
        return;
    }
    var change = 0.0;
    for (var k = 0u; k < 8u; k++) {
        let there = height(at + AROUND[k]);
        let holds = settings.talus * reach(k);
        change += max(there - here - holds, 0.0) - max(here - there - holds, 0.0);
    }
    textureStore(heights_out, at, vec4f(here + settings.crumble * change, 0.0, 0.0, 0.0));
}

// Shrinks the heights by `factor` with a tent filter, so that nothing finer
// than the grid flickers through.
@compute @workgroup_size(8, 8)
fn shrink(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    if !inside(at) {
        return;
    }
    let f = i32(settings.factor);
    let last = vec2i(textureDimensions(heights_in)) - 1;
    let middle = at * f;
    var total = 0.0;
    var whole = 0.0;
    for (var y = 1 - f; y < f; y++) {
        for (var x = 1 - f; x < f; x++) {
            let weight = f32((f - abs(x)) * (f - abs(y)));
            let there = clamp(middle + vec2i(x, y), vec2i(0), last);
            total += weight * textureLoad(heights_in, there, 0).r;
            whole += weight;
        }
    }
    textureStore(heights_out, at, vec4f(total / whole, 0.0, 0.0, 0.0));
}

// The coarsest level begins with the ground as it is, and no water yet.
@compute @workgroup_size(8, 8)
fn fresh(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    if !inside(at) {
        return;
    }
    textureStore(heights_out, at, vec4f(textureLoad(start, at, 0).r, 0.0, 0.0, 0.0));
    textureStore(water_out, at, vec4f(settings.rain, 0.0, 0.0, 0.0));
}

// Weights of the four samples around a place, for a Catmull-Rom spline.
fn spline(t: f32) -> vec4f {
    let t2 = t * t;
    let t3 = t2 * t;
    return 0.5 * vec4f(
        -t3 + 2.0 * t2 - t,
        3.0 * t3 - 5.0 * t2 + 2.0,
        -3.0 * t3 + 4.0 * t2 + t,
        t3 - t2,
    );
}

fn coarse(at: vec2i) -> vec4f {
    let last = vec2i(textureDimensions(heights_in)) - 1;
    let there = clamp(at, vec2i(0), last);
    return vec4f(textureLoad(heights_in, there, 0).r, textureLoad(water_in, there, 0).xy, 0.0);
}

// A finer level begins with its own ground, changed as the coarser level
// changed it, and with the water the coarser level found.
@compute @workgroup_size(8, 8)
fn begin(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    if !inside(at) {
        return;
    }
    // Here `heights_in` holds what the coarser level changed, and `water_in`
    // its water. It has half as many samples a side.
    let p = vec2f(at) * 0.5;
    let cell = vec2i(floor(p));
    let t = fract(p);
    let across = spline(t.x);
    let down = spline(t.y);
    var change = 0.0;
    for (var y = 0; y < 4; y++) {
        let row = vec4f(
            coarse(cell + vec2i(-1, y - 1)).x,
            coarse(cell + vec2i(0, y - 1)).x,
            coarse(cell + vec2i(1, y - 1)).x,
            coarse(cell + vec2i(2, y - 1)).x,
        );
        change += down[y] * dot(across, row);
    }
    let area = mix(
        mix(coarse(cell).y, coarse(cell + vec2i(1, 0)).y, t.x),
        mix(coarse(cell + vec2i(0, 1)).y, coarse(cell + vec2i(1, 1)).y, t.x),
        t.y,
    );
    textureStore(heights_out, at, vec4f(textureLoad(start, at, 0).r + change, 0.0, 0.0, 0.0));
    textureStore(water_out, at, vec4f(max(area, settings.rain), 0.0, 0.0, 0.0));
}

// What a level has changed, for the next finer one to begin with.
@compute @workgroup_size(8, 8)
fn difference(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    if !inside(at) {
        return;
    }
    let change = textureLoad(heights_in, at, 0).r - textureLoad(start, at, 0).r;
    textureStore(heights_out, at, vec4f(change, 0.0, 0.0, 0.0));
}

// The result: what erosion has changed, and how much ground drains through
// each sample.
@compute @workgroup_size(8, 8)
fn finish(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    if !inside(at) {
        return;
    }
    let change = textureLoad(heights_in, at, 0).r - textureLoad(start, at, 0).r;
    let area = textureLoad(water_in, at, 0).x;
    textureStore(water_out, at, vec4f(change, area, 0.0, 0.0));
}
