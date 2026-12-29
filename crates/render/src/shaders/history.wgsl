// Blends each new frame into what the frames before it showed, at the size of
// the window. The camera shakes by less than a pixel from frame to frame, so
// together the frames see more than any one of them: edges get smooth, and a
// scene drawn smaller than the window gets sharp again (temporal anti-aliasing
// and upscaling, Karis 2014). Follows motion.wgsl.

struct Blend {
    // Unshaken, from the world to the screen of the frame before, and from the
    // screen of this frame back into the world.
    before: mat4x4f,
    back: mat4x4f,
    // How far this frame is shaken, in parts of the screen.
    shake: vec2f,
    // How much of the new frame goes in, at least.
    fresh: f32,
    // 1 if there is nothing to blend with.
    first: f32,
    // 1 if the camera has not moved since the frame before.
    still: f32,
    pad: f32,
    effects: f32,
    animated: f32,
    // The line that leaves swing along in the wind.
    swings: vec4f,
    moving: array<Mover, 64>,
    // Which of them each tile of the screen shows, one bit for each: two numbers for
    // every tile, row by row from the top.
    tiles: array<vec4u, 320>,
}

const TILES = vec2u(32u, 20u);
const NOBODY = 255u;

// Something that moves, such as a car in Play: from the world into its own
// frame now, from there into the world as it was in the frame before, and a box
// around it in its own frame. The last numbers of those say between which depths of the
// picture it lies, the second one below zero if only bodies go along with it. Matches
// `MoverData` in actors.rs.
struct Mover {
    back: mat4x4f,
    then: mat4x4f,
    low: vec4f,
    high: vec4f,
}

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var depth: texture_depth_multisampled_2d;
@group(0) @binding(2) var history: texture_2d<f32>;
@group(0) @binding(3) var smooth_sampler: sampler;
@group(0) @binding(4) var<uniform> blend: Blend;
@group(0) @binding(5) var effects: texture_2d<f32>;
// The depth with all water in front.
@group(0) @binding(6) var surface: texture_depth_2d;

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn cover(@builtin(vertex_index) index: u32) -> Varyings {
    let corner = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    return Varyings(vec4f(corner * 2.0 - 1.0, 0.0, 1.0), vec2f(corner.x, 1.0 - corner.y));
}

// Colours are compared by brightness and hue separately.
fn ycocg(c: vec3f) -> vec3f {
    return vec3f(
        0.25 * c.r + 0.5 * c.g + 0.25 * c.b,
        0.5 * c.r - 0.5 * c.b,
        -0.25 * c.r + 0.5 * c.g - 0.25 * c.b,
    );
}

fn rgb(c: vec3f) -> vec3f {
    return vec3f(c.x + c.y - c.z, c.x + c.z, c.x - c.y - c.z);
}

// Very bright spots would otherwise flicker as they come and go.
fn tamed(c: vec3f) -> vec3f {
    return c / (1.0 + dot(c, vec3f(0.2126, 0.7152, 0.0722)));
}

fn untamed(c: vec3f) -> vec3f {
    return c / max(1.0 - dot(c, vec3f(0.2126, 0.7152, 0.0722)), 1e-4);
}

// To which of 32 movers a place belongs that has this depth, on somebody's body or elsewhere.
fn moves_with(place: vec3f, d: f32, body: bool, shown: u32, first: u32) -> u32 {
    var left = shown;
    while left != 0u {
        let index = first + firstTrailingBit(left);
        left &= left - 1u;
        let mover = &blend.moving[index];
        // Most of what is around it on the screen is far behind it.
        let low = (*mover).low;
        let high = (*mover).high;
        if d < low.w || d > abs(high.w) || high.w < 0.0 && !body {
            continue;
        }
        let own = ((*mover).back * vec4f(place, 1.0)).xyz;
        if all(own >= low.xyz) && all(own <= high.xyz) {
            return index;
        }
    }
    return NOBODY;
}

// The four pixels around a place in the frame before, but only those that moved about as
// far as this one, and how sure it is that any of them shows the same thing.
fn alike(at: vec2f, own: vec2f, room: f32) -> vec4f {
    let size = vec2i(textureDimensions(history));
    let f = fract(at);
    var sum = vec4f(0.0);
    var sure = 0.0;
    for (var i = 0; i < 4; i++) {
        let step = vec2i(i & 1, i >> 1u);
        let there = textureLoad(history, clamp(vec2i(floor(at)) + step, vec2i(0), size - 1), 0);
        let close = select(1.0 - f, f, step == vec2i(1));
        let share = close.x * close.y;
        let same = clamp(2.0 - length(moved_by(there.a) * vec2f(size) - own) / room, 0.0, 1.0);
        sum += vec4f(there.rgb, 1.0) * share * same;
        sure = max(sure, same * min(8.0 * share, 1.0));
    }
    return vec4f(sum.rgb / max(sum.a, 1e-4), sure);
}

// The frame before at a place between its pixels (Catmull and Rom). Mixing the four around it
// would blur whatever moves a little more with every frame.
fn before_at(was: vec2f) -> vec3f {
    let size = vec2f(textureDimensions(history));
    let at = was * size;
    let middle = floor(at - 0.5) + 0.5;
    let f = at - middle;
    let first = f * (-0.5 + f * (1.0 - 0.5 * f));
    let last = f * f * (0.5 * f - 0.5);
    let both = 1.0 - first - last;
    let right = f * (0.5 + f * (2.0 - 1.5 * f));
    // Between the two in the middle the sampler mixes. The four corners hardly count.
    let low = (middle - 1.0) / size;
    let mid = (middle + right / both) / size;
    let high = (middle + 2.0) / size;
    var sum = vec4f(textureSampleLevel(history, smooth_sampler, mid, 0.0).rgb, 1.0) * (both.x * both.y);
    sum += vec4f(textureSampleLevel(history, smooth_sampler, vec2f(low.x, mid.y), 0.0).rgb, 1.0) * (first.x * both.y);
    sum += vec4f(textureSampleLevel(history, smooth_sampler, vec2f(high.x, mid.y), 0.0).rgb, 1.0) * (last.x * both.y);
    sum += vec4f(textureSampleLevel(history, smooth_sampler, vec2f(mid.x, low.y), 0.0).rgb, 1.0) * (both.x * first.y);
    sum += vec4f(textureSampleLevel(history, smooth_sampler, vec2f(mid.x, high.y), 0.0).rgb, 1.0) * (both.x * last.y);
    return max(sum.rgb / sum.a, vec3f(0.0));
}

// What sky_engine.wgsl adds to a place, without the pattern of dots in which it looks around itself:
// the mean of four by four of its pixels, but only of those that lie about as far away.
fn evened(uv: vec2f, texel: vec2i) -> vec4f {
    let size = vec2i(textureDimensions(surface));
    let far = textureLoad(surface, texel, 0);
    var sum = textureSampleLevel(effects, smooth_sampler, uv, 0.0) * 0.01;
    var weights = 0.01;
    for (var i = 0; i < 4; i++) {
        let step = 2 * vec2i(i & 1, i >> 1u) - 1;
        let there = textureLoad(surface, clamp(texel + 3 * step, vec2i(0), size - 1), 0);
        let same = clamp(2.0 - 50.0 * abs(there - far) / max(far, 1e-6), 0.0, 1.0);
        sum += textureSampleLevel(effects, smooth_sampler, uv + vec2f(step) / vec2f(textureDimensions(effects)), 0.0) * same;
        weights += same;
    }
    return sum / weights;
}

@fragment
fn remember(in: Varyings) -> @location(0) vec4f {
    let size = vec2f(textureDimensions(scene));
    // Where this pixel of the window lies in the shaken frame.
    let uv = in.uv + blend.shake * vec2f(0.5, -0.5);
    let texel = clamp(vec2i(uv * size), vec2i(0), vec2i(size) - 1);
    var lighting = vec4f(0.0, 0.0, 0.0, 1.0);
    if blend.effects > 0.5 {
        lighting = evened(uv, texel);
    }
    var low = vec3f(1e9);
    var high = vec3f(-1e9);
    // Each sample of the new frame counts as much as it lies close to the
    // middle of this pixel, measured where the unshaken camera would see it.
    // Filtering it smoothly instead would blur every frame twice.
    var sum = vec3f(0.0);
    var weights = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let at = clamp(texel + vec2i(x, y), vec2i(0), vec2i(size) - 1);
            let c = ycocg(tamed(textureLoad(scene, at, 0).rgb * lighting.a + lighting.rgb));
            low = min(low, c);
            high = max(high, c);
            let lies = (vec2f(at) + 0.5) / size - blend.shake * vec2f(0.5, -0.5);
            let apart = (lies - in.uv) * size;
            let weight = exp(-3.6 * dot(apart, apart));
            sum += c * weight;
            weights += weight;
        }
    }
    let current = sum / max(weights, 1e-5);
    if blend.first > 0.5 {
        return vec4f(untamed(rgb(current)), motion(vec2f(0.0)));
    }
    // Where this place was in the frame before.
    // Water, bodies and leaves say so in the alpha of their pixels.
    let says = textureLoad(scene, texel, 0).a;
    let watery = is_watery(says);
    var d = select(textureLoad(depth, texel, 0), textureLoad(surface, texel, 0), watery);
    if blend.effects > 0.5 {
        // Whatever covers only some samples of a pixel, such as a pole or a cable, moves
        // it all the same, and not the sky behind that. Cables are in the depth of the
        // surface, which holds everything.
        d = max(d, textureLoad(surface, texel, 0));
        for (var i = 1; i < 4; i++) {
            d = max(d, textureLoad(depth, texel, i));
        }
    }
    let ndc = vec2f(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0);
    var was = in.uv;
    // The sky is infinitely far away, so it has no place to be found again: in the
    // editor it stays where it is on the screen, and in Play, where clouds have more
    // detail, it moves as the camera turns. Everything else is found in the world.
    if d <= 0.0 && blend.effects > 0.5 {
        let way = blend.back * vec4f(ndc, 0.0, 1.0);
        let then = blend.before * vec4f(way.xyz, 0.0);
        was = vec2f(then.x / then.w * 0.5 + 0.5, 0.5 - then.y / then.w * 0.5);
    }
    if d > 0.0 {
        let world = blend.back * vec4f(ndc, d, 1.0);
        var place = world.xyz / world.w;
        // What moves was somewhere else in the frame before, but not the water around it.
        let tile = min(vec2u(in.uv * vec2f(TILES)), TILES - 1u);
        let slot = tile.y * TILES.x + tile.x;
        let pair = blend.tiles[slot / 2u];
        let shown = select(pair.xy, pair.zw, (slot & 1u) == 1u);
        var index = NOBODY;
        if (shown.x | shown.y) != 0u && !watery {
            index = moves_with(place, d, somebody(says), shown.x, 0u);
            if index == NOBODY {
                index = moves_with(place, d, somebody(says), shown.y, 32u);
            }
        }
        if index != NOBODY {
            let mover = &blend.moving[index];
            place = ((*mover).then * vec4f(((*mover).back * vec4f(place, 1.0)).xyz, 1.0)).xyz;
        } else {
            place -= blend.swings.xyz * swing_of(says);
        }
        let then = blend.before * vec4f(place, 1.0);
        was = vec2f(then.x / then.w * 0.5 + 0.5, 0.5 - then.y / then.w * 0.5);
    }
    // Off the screen then, or lost in the arithmetic.
    let lost = any(was != was) || any(abs(was) > vec2f(1e6));
    if lost {
        return vec4f(untamed(rgb(current)), motion(vec2f(0.0)));
    }
    let by = motion(in.uv - was);
    if any(was < vec2f(0.0)) || any(was > vec2f(1.0)) {
        return vec4f(untamed(rgb(current)), by);
    }
    // A camera that stands still finds each pixel exactly where it was, except on what
    // moves.
    let moved = length((was - in.uv) * vec2f(textureDimensions(history)));
    var before = vec3f(0.0);
    var gone = 0.0;
    if blend.still > 0.5 && moved < 0.05 {
        before = textureLoad(history, vec2i(in.position.xy), 0).rgb;
    } else {
        before = before_at(was);
        if blend.effects > 0.5 {
            // Something else was there if it moved in another way, such as a lamp post that
            // has just passed by. It would leave a row of ghosts behind.
            let pixels = vec2f(textureDimensions(history));
            // No more than the alpha can hold.
            let own = clamp(in.uv - was, vec2f(-FASTEST), vec2f(FASTEST)) * pixels;
            let room = 2.0 + 0.2 * moved;
            let four = four_moved_by(textureGather(3, history, smooth_sampler, was));
            let across = four[0] * pixels.x - own.x;
            let down = four[1] * pixels.y - own.y;
            if any(across * across + down * down > vec4f(room * room)) {
                let of_the_same = alike(was * pixels - 0.5, own, room);
                before = of_the_same.rgb;
                gone = 1.0 - of_the_same.a;
            }
        }
    }
    var past = ycocg(tamed(before));
    // What the frame before showed may be gone: it must fit what is around now.
    past = clamp(past, low, high);
    if any(past != past) {
        past = current;
    }
    // Moving pictures keep more of the new frame, still ones gather more frames.
    var fresh = mix(blend.fresh, 0.5, smoothstep(2.0, 24.0, moved));
    // Water moves even where the camera stands still, and so does cloth in the wind. In a still
    // picture time does, too, and all of its frames count.
    if blend.animated > 0.5 && (watery || flutters(says)) {
        fresh = max(fresh, 0.30);
    }
    let blended = mix(past, current, max(fresh, gone));
    return vec4f(untamed(rgb(blended)), by);
}
