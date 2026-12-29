// What rain and time leave of a mountain: ravines that run down from its
// summit, steps of rock in their walls, and knobs of rock on the ground between
// them. Erosion is worked out on a coarse grid and leaves smooth cones; this
// pass cuts into them what one sees from close by. Comes after layers.wgsl.

// Valleys that run down from a summit, `count` of them all the way round and
// `half` metres wide from their floor to their rim: how far a place lies down
// in one, from 0 to 1. `out` points away from the summit, and `along` moves
// slowly with the distance, so that they wander, meet and end. `share` is how
// far down the mountain the place is, and `head` where the highest ones begin.
fn valleys(out: vec2f, along: vec2f, metres: f32, share: f32, count: f32, half: f32, head: f32, seed: u32) -> f32 {
    let n = wave(out * count / TAU + along, seed).x;
    // They lie about this far apart, and their width is given in metres.
    let apart = TAU * max(metres, 1.0) / count;
    let width = clamp(1.4 * half / apart, 0.05, 0.5);
    let down = 1.0 - smoothstep(0.0, width, sqrt(n * n + 0.0001));
    // Some are deep and some are shallow, and each begins at a height of its own.
    let strong = 0.3 + 0.7 * smoothstep(0.3, 0.7, bumps(out * 1.7 + f32(seed % 7u), 2.0, seed + 61u));
    let start = head * (0.6 + 0.9 * bumps(out * 2.3, 2.0, seed + 70u));
    return down * strong * smoothstep(start, start * 1.6, share);
}

// How steep the ground below is: metres of rise for each metre.
fn steepness(at: vec2i) -> f32 {
    let rise = vec2f(
        height(at + vec2i(1, 0)) - height(at - vec2i(1, 0)),
        height(at + vec2i(0, 1)) - height(at - vec2i(0, 1)),
    ) / (2.0 * layer.spacing);
    return length(rise);
}

@compute @workgroup_size(8, 8)
fn ravines(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    let ground = height(at);
    let p = position(at);
    let q = p - layer.a.xy;
    let radius = layer.a.z;
    let metres = length(q);
    let share = metres / radius;
    if share >= 1.0 {
        textureStore(result, at, vec4f(ground, 0.0, 0.0, 0.0));
        return;
    }
    let count = layer.a.w;
    let depth = layer.b.x;
    let tall = layer.b.y;
    let seed = layer.seed;

    // They bend on their way down.
    let out = q / max(metres, 1e-3);
    let bent = (bumps(q / radius * 1.3, 3.0, seed + 40u) - 0.5) * 2.4 * share;
    let turned = vec2f(cos(bent) * out.x - sin(bent) * out.y, sin(bent) * out.x + cos(bent) * out.y);
    let along = q / radius;
    // The summit stays as it is, and towards the foot they run out.
    let reach = smoothstep(0.02, 0.16, share) * (1.0 - smoothstep(0.86, 1.0, share));

    // A few large ones with gullies between them, and buttresses that stand out
    // of the mountain beside them.
    let large = valleys(turned, along * 0.8, metres, share, count, 30.0 + 0.035 * metres, 0.2, seed);
    let small = valleys(turned, along * 2.6 + 3.7, metres, share, count * 3.1, 13.0, 0.12, seed + 1u);
    let cut = depth * (large + 0.28 * small) * reach;
    let spur = wave(turned * count * 0.62 / TAU + along * 0.35 + 11.3, seed + 3u).x;
    let crest = 1.0 - sqrt(spur * spur + 0.01);
    let buttress = 0.5 * depth * (crest * crest - 0.4) * reach * smoothstep(0.1, 0.4, share);

    // Rock shows in the walls of the large ones, and in patches between them:
    // old flows of lava in lumps, with knobs on them.
    let walls = smoothstep(0.08, 0.5, large);
    let rocky = max(walls, smoothstep(0.5, 0.7, bumps(p / 230.0, 3.0, seed + 33u)));
    let lumps = ridges(p / 140.0, Form(2.0, 0.5, 0.0, 0.0, 0.05), seed + 80u) - 0.35;
    let knobs = ridges(p / 56.0, Form(4.0, 0.5, 0.0, 0.0, 0.02), seed + 90u) - 0.3;
    var carved = ground - cut + buttress + (2.0 * lumps * reach + knobs * rocky * reach) * layer.b.z;

    // Hard beds of lava stand as steps, soft ones between them weather back.
    // The beds dip a little, so the steps do not follow the contour lines.
    if tall > 0.0 {
        let dip = (bumps(p / 400.0, 2.0, seed + 9u) - 0.5) * 5.0 + (bumps(p / 90.0, 2.0, seed + 10u) - 0.5) * 1.2;
        let floors = carved / tall + dip;
        let storey = floor(floors);
        // The steeper the ground, the wider the riser, or it would overhang.
        // Each bed breaks off at a line of its own, so that no two steps run alike.
        let half_riser = clamp(0.125 * steepness(at), 0.1, 0.28);
        let edge = 0.5 + 0.4 * (bumps(p / 70.0 + storey * vec2f(5.3, 2.9), 2.0, seed + 15u) - 0.5);
        let riser = smoothstep(edge - half_riser, edge + half_riser, floors - storey);
        let stepped = (storey + riser - dip) * tall;
        // Every bed crops out in places of its own.
        let outcrops = bumps(p / 120.0 + storey * vec2f(3.1, -1.7), 3.0, seed + 21u);
        let amount = max(smoothstep(0.56, 0.70, outcrops) * rocky, 0.7 * walls) * 0.8 * reach;
        carved = mix(carved, stepped, amount);
    }
    let joined = mix(ground, carved, layer.strength * mask(at));
    textureStore(result, at, vec4f(joined, 0.0, 0.0, 0.0));
}
