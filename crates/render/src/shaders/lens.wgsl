// What a lens is not focused on gets soft: each point of it becomes a round spot. That is
// worked out at half the size of the picture, on its own for what is behind the focus and for
// what is in front of it, so that nothing spills over what is sharp ("Next Generation Post
// Processing in Call of Duty: Advanced Warfare", Jimenez 2014). Follows spots.wgsl, and
// output.wgsl lays it over the picture.

@group(0) @binding(0) var<uniform> lens: Lens;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var smooth_sampler: sampler;
@group(0) @binding(3) var depth: texture_depth_multisampled_2d;
@group(0) @binding(4) var surface: texture_depth_2d;
// The picture, smaller, and in its alpha how far the spot of each pixel reaches, in pixels.
@group(0) @binding(5) var small: texture_2d<f32>;
// How far the largest spots reach in and around each square: those in front and behind.
@group(0) @binding(6) var squares: texture_2d<f32>;
@group(0) @binding(7) var behind: texture_2d<f32>;
@group(0) @binding(8) var before: texture_2d<f32>;
@group(0) @binding(9) var made: texture_storage_2d<rgba16float, write>;
@group(0) @binding(10) var made_before: texture_storage_2d<rgba16float, write>;

// Matches lens.rs.
const SQUARE = 16;

@compute @workgroup_size(8, 8)
fn prepare(@builtin(global_invocation_id) id: vec3u) {
    let size = vec2f(textureDimensions(made));
    let whole = vec2f(textureDimensions(depth));
    let last = vec2i(whole) - 1;
    var spots: vec4f;
    var colours: array<vec3f, 4>;
    for (var i = 0; i < 4; i++) {
        let corner = vec2f(vec2i(i & 1, i >> 1u)) - 0.5;
        let uv = (vec2f(id.xy) + 0.5 + 0.5 * corner) / size;
        colours[i] = max(textureSampleLevel(picture, smooth_sampler, uv, 0.0).rgb, vec3f(0.0));
        let pixel = clamp(vec2i((uv + vec2f(lens.shake_x, -lens.shake_y) * 0.5) * whole), vec2i(0), last);
        let d = max(textureLoad(depth, pixel, 0), textureLoad(surface, pixel, 0));
        spots[i] = spot(d, lens) * size.y;
    }
    // At an edge it belongs to what is in front.
    let own = min(min(spots.x, spots.y), min(spots.z, spots.w));
    var sum = vec4f(0.0);
    for (var i = 0; i < 4; i++) {
        sum += vec4f(colours[i], 1.0) * clamp(1.5 - 0.5 * abs(spots[i] - own), 0.001, 1.0);
    }
    var colour = sum.rgb / sum.a;
    // Lamps are far brighter than the picture shows them. Spread over a spot one sees it.
    let bright = dot(colour, vec3f(0.2126, 0.7152, 0.0722));
    colour *= 1.0 + 9.0 * smoothstep(1.2, 4.0, bright) * smoothstep(1.0, 3.0, abs(own));
    textureStore(made, id.xy, vec4f(min(colour, vec3f(400.0)), own));
}

@compute @workgroup_size(8, 8)
fn measure(@builtin(global_invocation_id) id: vec3u) {
    let last = vec2i(textureDimensions(small)) - 1;
    var most = vec2f(0.0);
    for (var y = 0; y < SQUARE; y++) {
        for (var x = 0; x < SQUARE; x++) {
            let own = textureLoad(small, min(vec2i(id.xy) * SQUARE + vec2i(x, y), last), 0).a;
            most = max(most, vec2f(-own, own));
        }
    }
    textureStore(made, id.xy, vec4f(most, 0.0, 0.0));
}

// How much of each pixel of the frame is too soft for the sharp picture, from its four samples.
@compute @workgroup_size(8, 8)
fn unsharp(@builtin(global_invocation_id) id: vec3u) {
    let rows = f32(textureDimensions(picture).y);
    let pixel = min(vec2i(id.xy), vec2i(textureDimensions(depth)) - 1);
    let over = textureLoad(surface, pixel, 0);
    var sum = 0.0;
    for (var k = 0; k < 4; k++) {
        let reach = abs(spot(max(textureLoad(depth, pixel, k), over), lens)) * rows;
        sum += 0.25 * smoothstep(0.6, 2.6, reach);
    }
    textureStore(made, id.xy, vec4f(sum, 0.0, 0.0, 1.0));
}

// The same with the squares around it, as far as their spots may reach.
@compute @workgroup_size(8, 8)
fn widen(@builtin(global_invocation_id) id: vec3u) {
    let last = vec2i(textureDimensions(squares)) - 1;
    var most = vec2f(0.0);
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let there = textureLoad(squares, clamp(vec2i(id.xy) + vec2i(x, y), vec2i(0), last), 0).xy;
            // Between the closest pixels of both.
            let gap = f32(max(max(abs(x), abs(y)) - 1, 0) * SQUARE);
            most = max(most, select(vec2f(0.0), there, there > vec2f(gap)));
        }
    }
    textureStore(made, id.xy, vec4f(most, 0.0, 0.0));
}

// The places on a disc that both passes look at: rings with 8 more in each, all of which
// stand for equally large parts of it.
const RINGS = 4;

// So many of them leave no gaps in a spot that reaches so far, in pixels.
fn rings_for(reach: f32) -> i32 {
    return clamp(i32(ceil(reach / 1.5)), 2, RINGS);
}

fn on_ring(ring: i32, i: i32, apart: f32) -> vec2f {
    let angle = 6.28318 * (f32(i) + 0.5 * f32(ring & 1)) / f32(8 * ring);
    return vec2f(cos(angle), sin(angle)) * f32(ring) * apart;
}

// Lets every spot reach the pixels around it.
@compute @workgroup_size(8, 8)
fn spread(@builtin(global_invocation_id) id: vec3u) {
    let last = vec2i(textureDimensions(small)) - 1;
    let pixel = vec2i(id.xy);
    let own = textureLoad(small, pixel, 0);
    let most = textureLoad(squares, pixel / SQUARE, 0).xy;
    if most.x < 0.5 && most.y < 0.5 {
        textureStore(made, id.xy, vec4f(own.rgb, 1.0));
        textureStore(made_before, id.xy, vec4f(0.0));
        return;
    }
    // Behind the edge of something sharp or close nobody knows what there is. What one sees
    // next to it has to do. From here on output.wgsl shows a place softer than it is.
    let is_behind = own.a > 0.2;
    let wide = max(abs(own.a), 2.5);
    var sum = vec4f(own.rgb, 1.0) * select(0.0, 1.0 / (wide * wide), is_behind);
    let rings = rings_for(wide);
    for (var ring = 1; ring <= rings; ring++) {
        for (var i = 0; i < 8 * ring; i++) {
            let off = on_ring(ring, i, wide / (f32(rings) + 0.5));
            let there = textureLoad(small, clamp(pixel + vec2i(round(off)), vec2i(0), last), 0);
            // What lies further back stays behind what is hardly soft itself.
            let reaches = min(there.a, 2.0 * own.a) - length(off);
            // A spot is a little brighter in its middle.
            let share = smoothstep(-0.6, 0.6 + 0.35 * max(there.a, 0.0), reaches) / max(there.a * there.a, 1.0);
            let next_to_it = f32(there.a > select(-1.0, 1.0, own.a > -1.0)) * 0.01;
            sum += vec4f(there.rgb, 1.0) * select(next_to_it, share, is_behind);
        }
    }
    textureStore(made, id.xy, select(vec4f(0.0), vec4f(sum.rgb / max(sum.a, 1e-9), 1.0), sum.a > 0.0));

    var front = vec4f(0.0);
    if most.x > 0.5 {
        let rings = rings_for(most.x);
        let places = f32(1 + 4 * rings * (rings + 1));
        let apart = most.x / (f32(rings) + 0.5);
        for (var ring = 0; ring <= rings; ring++) {
            for (var i = 0; i < max(8 * ring, 1); i++) {
                let off = select(vec2f(0.0), on_ring(max(ring, 1), i, apart), ring > 0);
                let there = textureLoad(small, clamp(pixel + vec2i(round(off)), vec2i(0), last), 0);
                let reach = max(-there.a, 0.5);
                let share = smoothstep(0.4, 1.4, -there.a) * smoothstep(-0.7, 0.7, reach - length(off));
                front += vec4f(there.rgb, 1.0) * share * min(most.x * most.x / (reach * reach), places) / places;
            }
        }
    }
    let cover = min(front.a, 1.0);
    textureStore(made_before, id.xy, vec4f(front.rgb / max(front.a, 1e-6) * cover, cover));
}

// Closes the gaps between the places that `spread` looked at, so that spots are even.
@compute @workgroup_size(8, 8)
fn smoothen(@builtin(global_invocation_id) id: vec3u) {
    let size = vec2f(textureDimensions(small));
    let pixel = vec2i(id.xy);
    let uv = (vec2f(id.xy) + 0.5) / size;
    let own = textureLoad(small, pixel, 0).a;
    let most = textureLoad(squares, pixel / SQUARE, 0).x;
    var sum = textureLoad(behind, pixel, 0);
    var front = textureLoad(before, pixel, 0);
    let gaps = vec2f(abs(own), most) * 0.65 / (f32(RINGS) + 0.5);
    for (var i = 0; i < 8; i++) {
        let way = on_ring(1, i, 1.0) / size;
        if gaps.x > 0.4 {
            sum += textureSampleLevel(behind, smooth_sampler, uv + way * gaps.x, 0.0);
        }
        if gaps.y > 0.4 {
            front += textureSampleLevel(before, smooth_sampler, uv + way * gaps.y, 0.0);
        }
    }
    textureStore(made, id.xy, select(sum, sum / max(sum.a, 1e-6), sum.a > 0.01));
    textureStore(made_before, id.xy, front / select(1.0, 9.0, gaps.y > 0.4));
}
