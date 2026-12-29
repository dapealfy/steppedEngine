// Turns steep ground into walls of rock with ledges between them. Comes after layers.wgsl.

// A block of rock as joints have split it from the ones beside it, seen from above.
struct Block {
    // From its middle to the place that was asked about, in widths of a block.
    off: vec2f,
    // Which way it leans, and a random number of its own from 0 to 1.
    lean: vec2f,
    chance: f32,
}

fn block_at(p: vec2f, seed: u32) -> Block {
    let cell = vec2i(floor(p));
    var nearest = 9.0;
    var found = Block(vec2f(0.0), vec2f(0.0), 0.5);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let there = cell + vec2i(x, y);
            let bits = scramble(bitcast<vec2u>(there) + vec2u(seed * 7919u, seed * 104729u));
            let off = p - vec2f(there) - (0.12 + 0.76 * unit(bits));
            let away = dot(off, off);
            if away < nearest {
                nearest = away;
                let more = scramble(bits + 17u);
                found = Block(off, unit(more) * 2.0 - 1.0, unit(scramble(more)).x);
            }
        }
    }
    return found;
}

// How many metres the rock stands out of a wall at a place. Every block does that as a whole and
// has a face of its own, which leans a little to one side.
fn standing_out(p: vec2f, wide: f32, seed: u32) -> f32 {
    let it = block_at(p / wide, seed);
    return wide * (0.42 * (it.chance - 0.5) + 0.34 * dot(it.off, it.lean));
}

// Which bed a place lies in, counted upwards, and how far up the walls of that bed it is, from 0
// to 1.
struct Bed {
    number: f32,
    wall: f32,
    // Metres from the foot of its lowest wall, downhill.
    below: f32,
}

// How far up a wall a place is, from 0 to 1. The upper edge is a little rounded.
fn up_wall(x: f32) -> f32 {
    let up = clamp(x, 0.0, 1.0);
    return mix(up, 1.0 - (1.0 - up) * (1.0 - up), 0.35);
}

// `level` is the height of a place in beds, `steep` how many metres it rises there for each metre,
// `thick` how thick a bed is, and `run` how many metres a wall takes to rise. A bed breaks off in
// one high wall or in two with a ledge between them, which part and meet again along the slope.
fn bed_at(level: f32, p: vec2f, steep: f32, thick: f32, run: f32, seed: u32) -> Bed {
    let number = floor(level);
    let own = unit(scramble(vec2u(bitcast<u32>(i32(number)), seed)));
    let q = p / (2.2 * thick) + number * vec2f(3.7, 1.9);
    // Some walls end after a while, and what is left of them is a slope.
    let weak = smoothstep(0.56, 0.74, bumps(q, 3.0, seed + 5u));
    let apart = 0.5 * smoothstep(0.40, 0.62, bumps(q * 1.3 + 7.1, 2.0, seed + 6u));
    let half = clamp(0.25 * run * steep / thick, 0.012, 0.2);
    let wider = mix(half, 0.2, weak);
    let middle = 0.5 + 0.22 * (own.x - 0.5) * (1.0 - weak);
    let u = level - number - middle;
    let gap = 0.5 * max(apart, 2.0 * wider);
    let wall = 0.5 * (up_wall((u + gap) / (2.0 * wider) + 0.5) + up_wall((u - gap) / (2.0 * wider) + 0.5));
    return Bed(number, wall, -(u + gap + wider) * thick / steep);
}

// What the ground does within so many metres: how steep it is on the whole, and its lowest and its
// highest places.
struct Relief {
    steep: f32,
    lowest: f32,
    highest: f32,
}

fn relief_around(at: vec2i, metres: f32) -> Relief {
    var rise = vec2f(0.0);
    var lowest = height(at);
    var highest = lowest;
    for (var i = 0; i < 8; i++) {
        let way = vec2f(cos(TAU / 8.0 * f32(i)), sin(TAU / 8.0 * f32(i)));
        for (var j = 1; j <= 2; j++) {
            let offset = vec2i(round(way * metres * 0.5 * f32(j) / layer.spacing));
            let there = height(at + offset);
            lowest = min(lowest, there);
            highest = max(highest, there);
            rise += way * there / (4.0 * metres * 0.5 * f32(j)) * 0.5;
        }
    }
    return Relief(length(rise), lowest, highest);
}

@compute @workgroup_size(8, 8)
fn cliffs(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    let ground = height(at);
    let amount = layer.strength * mask(at);
    if amount <= 0.0 {
        textureStore(result, at, vec4f(ground, 0.0, 0.0, 0.0));
        return;
    }
    let p = position(at);
    let tall = layer.a.x;
    let share = max(layer.a.y, 0.05);
    let wide = layer.a.z;
    let rubble = layer.a.w;
    let seed = layer.seed;
    let around = relief_around(at, 0.75 * tall);
    let steep = clamp(around.steep, 0.3, 2.4);

    // The beds dip and bend, so walls do not follow the contour lines, and gullies run down
    // through all of them.
    let thick = tall / share;
    let dip = 1.9 * (bumps(p / 700.0, 2.0, seed + 9u) - 0.5) + 0.7 * (bumps(p / 160.0, 2.0, seed + 10u) - 0.5);
    let gully = ridges(p / (2.6 * wide), Form(3.0, 0.5, 0.0, 0.0, 0.03), seed + 30u) - 0.45;
    let crooked = bend(p / wide, 0.5, seed + 3u) * wide;
    let large = 0.7 * standing_out(crooked, wide, seed + 11u) - 0.35 * wide * gully;
    let small = standing_out(crooked, 0.36 * wide, seed + 12u) + standing_out(p, 0.17 * wide, seed + 13u);
    let out = large + small;
    let run = 2.4 * layer.spacing;
    let bed = bed_at(ground / thick + dip + out * steep / thick, p, steep, thick, run, seed);
    let ledges = (1.0 - share) * ground;
    let foot = ledges + tall * (bed.number - dip);
    var it = foot + tall * bed.wall;
    // What has come down lies as steep as loose stone can, in cones below the gullies.
    let cone = rubble * tall * (0.12 + 0.42 * bumps(p / 34.0, 2.0, seed + 40u));
    let pile = cone - bed.below * max(0.68 - (1.0 - share) * steep, 0.06);
    it = max(it, foot + pile);

    // The ledges have lower steps of their own, which come and go.
    let low = 0.27 * thick;
    let on_ledge = 1.0 - 4.0 * bed.wall * (1.0 - bed.wall);
    let gentle = clamp((1.0 - share) * steep, 0.25, 1.2);
    let shift = small + 0.4 * large;
    let step = bed_at(it / low + 2.0 * dip + shift * gentle / low, p, gentle, low, run, seed + 50u);
    let stepped = 0.45 * it + 0.55 * low * (step.number + step.wall - 2.0 * dip);
    let crops_out = smoothstep(0.42, 0.56, bumps(p / 75.0, 3.0, seed + 51u));
    it = mix(it, stepped, 0.9 * on_ledge * crops_out);
    // No wall is higher than the mountain behind it, and none stands lower than the valley below it.
    it = clamp(it, around.lowest - 1.5, around.highest + 1.5);
    // What is steep for a few metres only stays a bank of earth.
    let whole = smoothstep(0.36, 0.62, around.steep);
    textureStore(result, at, vec4f(mix(ground, it, amount * whole), 0.0, 0.0, 0.0));
}

// Takes away needles and fins of rock that are too thin to stand: whatever rises by more than a
// little above all of the ground, three samples wide, that it is a part of.
@compute @workgroup_size(8, 8)
fn wear(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    let ground = height(at);
    let amount = layer.strength * mask(at);
    if amount <= 0.0 {
        textureStore(result, at, vec4f(ground, 0.0, 0.0, 0.0));
        return;
    }
    var around: array<f32, 25>;
    for (var i = 0; i < 25; i++) {
        around[i] = height(at + vec2i(i % 5, i / 5) - 2);
    }
    var stands = -1e9;
    for (var i = 0; i < 9; i++) {
        let corner = i % 3 + 5 * (i / 3);
        var lowest = 1e9;
        for (var j = 0; j < 9; j++) {
            lowest = min(lowest, around[corner + j % 3 + 5 * (j / 3)]);
        }
        stands = max(stands, lowest);
    }
    let worn = min(ground, stands + 0.6 * layer.spacing);
    textureStore(result, at, vec4f(mix(ground, worn, amount), 0.0, 0.0, 0.0));
}
