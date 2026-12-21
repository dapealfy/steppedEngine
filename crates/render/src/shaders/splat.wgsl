// Bakes the materials of a scene into splat maps: for each texel, how much of
// each material lies there. Materials are stacked from the bottom up, each
// covering those below it as far as its rules accept the ground, and paint
// goes on top of all of them. The ground is drawn with these maps, and Unity's
// terrain is given them.
//
// Needs `bumps` from noise.wgsl of studio-core.

struct Rule {
    by: u32,
    invert: u32,
    low: f32,
    high: f32,
    fade: f32,
    size: f32,
    pad_a: f32,
    pad_b: f32,
}

struct Slot {
    // Whether it is shown.
    shown: u32,
    coverage: f32,
    rules: u32,
    // Where the tiles of its paint begin in `places`, or NONE.
    painted: u32,
    seed: u32,
    pad_a: u32,
    pad_b: u32,
    pad_c: u32,
    mask: array<Rule, 4>,
}

struct Stack {
    count: u32,
    // Texels along each side of the splat maps.
    side: u32,
    half_size: f32,
    sea: f32,
    // Samples of a painted map for each texel, and tiles along its side.
    map_step: u32,
    map_tiles: u32,
    // Mip level of the surface map that is some eight metres across.
    slope_level: u32,
    pad: u32,
    slots: array<Slot, 8>,
}

@group(0) @binding(0) var<uniform> stack: Stack;
@group(0) @binding(1) var heights: texture_2d<f32>;
@group(0) @binding(2) var surface: texture_2d<f32>;
@group(0) @binding(3) var erosion: texture_2d<f32>;
@group(0) @binding(4) var smooth_sampler: sampler;
@group(0) @binding(5) var cover: texture_2d<f32>;
@group(0) @binding(6) var pages: texture_2d_array<f32>;
@group(0) @binding(7) var<storage, read> places: array<u32>;
@group(0) @binding(8) var splat: texture_storage_2d_array<rgba8unorm, write>;

const NONE = 0xffffffffu;

// Indices of `MaskBy`.
const HEIGHT = 0u;
const SLOPE = 1u;
const CURVATURE = 2u;
const NOISE = 3u;
const FLOW = 5u;
const WEAR = 6u;
const SEDIMENT = 7u;
const MOISTURE = 8u;
const SHORE = 9u;
const TREES = 10u;

// What a texel knows about its ground.
struct Ground {
    p: vec2f,
    height: f32,
    slope: f32,
    curvature: f32,
    flow: f32,
    wear: f32,
    sediment: f32,
    moisture: f32,
    trees: f32,
}

fn painted(first: u32, texel: vec2u) -> f32 {
    const TILE = 128u;
    const ACROSS = 8u;
    let at = texel * stack.map_step;
    let tile = at / TILE;
    let place = places[first + tile.y * stack.map_tiles + tile.x];
    if place == 0u {
        return 0.0;
    }
    let corner = vec2u(place % ACROSS, place / ACROSS % ACROSS) * TILE;
    return clamp(textureLoad(pages, corner + at % TILE, place / (ACROSS * ACROSS), 0).r, 0.0, 1.0);
}

fn value_of(rule: Rule, ground: Ground, seed: u32) -> f32 {
    switch rule.by {
        case HEIGHT: { return ground.height; }
        case SLOPE: { return ground.slope; }
        case CURVATURE: { return ground.curvature; }
        case NOISE: { return bumps(ground.p / rule.size, 4.0, seed + 303u); }
        case FLOW: { return ground.flow; }
        case WEAR: { return ground.wear; }
        case SEDIMENT: { return ground.sediment; }
        case MOISTURE: { return ground.moisture; }
        case SHORE: { return ground.height - stack.sea; }
        case TREES: { return ground.trees; }
        default: { return 0.0; }
    }
}

// How far one material's rules accept the ground. Each value wanders a little
// within the rule's fade, so that edges between materials are ragged instead
// of following contour lines.
fn accepted(slot: Slot, ground: Ground) -> f32 {
    var weight = slot.coverage;
    for (var i = 0u; i < slot.rules; i++) {
        let rule = slot.mask[i];
        let fade = max(rule.fade, 1e-4);
        let ragged = bumps(ground.p / 29.0 + vec2f(f32(i) * 7.3, 3.1), 3.0, slot.seed + 71u * i) - 0.5;
        let value = value_of(rule, ground, slot.seed + i) + ragged * fade;
        let inside = smoothstep(rule.low - fade, rule.low, value)
            * (1.0 - smoothstep(rule.high, rule.high + fade, value));
        weight *= select(inside, 1.0 - inside, rule.invert != 0u);
        if weight <= 0.0 {
            return 0.0;
        }
    }
    return weight;
}

@compute @workgroup_size(8, 8)
fn bake(@builtin(global_invocation_id) id: vec3u) {
    let texel = id.xy;
    if any(texel >= vec2u(stack.side)) {
        return;
    }
    let size = 2.0 * stack.half_size;
    let along = vec2f(texel) / f32(stack.side - 1u);
    var ground: Ground;
    ground.p = along * size - stack.half_size;
    // Heights and the surface map have twice as many samples a side, plus one.
    let last = vec2i(textureDimensions(heights)) - 1;
    let sample = clamp(vec2i(round(along * vec2f(last))), vec2i(0), last);
    ground.height = textureLoad(heights, sample, 0).r;
    let level = i32(stack.slope_level);
    let coarse = sample >> vec2u(u32(level));
    let wide = textureLoad(surface, clamp(coarse, vec2i(0), vec2i(textureDimensions(surface, level)) - 1), level);
    ground.slope = degrees(atan(length(wide.xy)));
    let measured = textureLoad(surface, sample, 0);
    ground.curvature = measured.z;
    // The erosion maps have texels on the same places as the heights, fewer.
    let erosion_side = f32(textureDimensions(erosion).x);
    let uv = (along * (erosion_side - 1.0) + 0.5) / erosion_side;
    let traces = textureSampleLevel(erosion, smooth_sampler, uv, 0.0);
    ground.flow = traces.x;
    ground.wear = traces.y;
    ground.sediment = traces.z;
    // Damp where water runs and some way around it, in shaded hollows, and
    // along the sea.
    let around = textureSampleLevel(erosion, smooth_sampler, uv, 2.0).x;
    let shade = 1.0 - measured.w;
    var moisture = 1.25 * max(traces.x, around) + 0.8 * shade - 0.1;
    moisture = max(moisture, 1.0 - smoothstep(0.5, 4.0, ground.height - stack.sea));
    ground.moisture = clamp(moisture, 0.0, 1.0);
    ground.trees = textureSampleLevel(cover, smooth_sampler, along, 0.0).r;

    // From the bottom up, each covers what lies below it. The lowest one that
    // is shown covers everything first.
    var shares = array<f32, 8>();
    var base = true;
    for (var i = 0u; i < stack.count; i++) {
        let slot = stack.slots[i];
        if slot.shown == 0u {
            continue;
        }
        var weight = 1.0;
        if !base {
            weight = accepted(slot, ground);
        }
        base = false;
        for (var j = 0u; j < i; j++) {
            shares[j] *= 1.0 - weight;
        }
        shares[i] = weight;
    }
    // What was painted lies on top of everything.
    for (var i = 0u; i < stack.count; i++) {
        let slot = stack.slots[i];
        if slot.shown == 0u || slot.painted == NONE {
            continue;
        }
        let paint = painted(slot.painted, texel);
        if paint > 0.0 {
            for (var j = 0u; j < 8u; j++) {
                shares[j] *= 1.0 - paint;
            }
            shares[i] += paint;
        }
    }
    textureStore(splat, texel, 0, vec4f(shares[0], shares[1], shares[2], shares[3]));
    textureStore(splat, texel, 1, vec4f(shares[4], shares[5], shares[6], shares[7]));
}

// Halves the maps for their next mip level.
@group(0) @binding(9) var larger: texture_2d_array<f32>;
@group(0) @binding(10) var smaller: texture_storage_2d_array<rgba8unorm, write>;

@compute @workgroup_size(8, 8)
fn halve(@builtin(global_invocation_id) id: vec3u) {
    let to = vec2i(id.xy);
    if any(to >= vec2i(textureDimensions(smaller))) {
        return;
    }
    let last = vec2i(textureDimensions(larger)) - 1;
    for (var layer = 0; layer < 2; layer++) {
        let at = to * 2;
        let sum = textureLoad(larger, min(at, last), layer, 0)
            + textureLoad(larger, min(at + vec2i(1, 0), last), layer, 0)
            + textureLoad(larger, min(at + vec2i(0, 1), last), layer, 0)
            + textureLoad(larger, min(at + vec2i(1, 1), last), layer, 0);
        textureStore(smaller, to, layer, sum * 0.25);
    }
}
