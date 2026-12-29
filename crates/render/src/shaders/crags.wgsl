// The walls of a mountain: rock that lies in beds and that joints have broken into blocks, from
// buttresses as large as a house down to what a hand could hold. All of it is worked out where it
// is in the world, so no wall repeats another, and nothing is drawn out on steep ground.

// Three random numbers from 0 to 1 for a block of rock. PCG3D, from "Hash Functions for GPU
// Rendering" (Jarzynski and Olano, 2020).
fn chips(cell: vec3i) -> vec3f {
    var v = bitcast<vec3u>(cell) * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v ^= v >> vec3u(16u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return vec3f(v >> vec3u(8u)) / 16777216.0;
}

// Where in its cell the middle of a block is, from 0 to 1 both ways. Asked for nine cells at a
// time, so one cheap number has to do for both.
fn middle_of(cell: vec2i, seed: u32) -> vec2f {
    let it = bitcast<vec2u>(cell);
    var v = it.x * 0x9e3779b1u + it.y * 0x85ebca77u + seed;
    v = (v ^ (v >> 15u)) * 0x2c1b3c6du;
    v = (v ^ (v >> 12u)) * 0x297a2d39u;
    v ^= v >> 15u;
    return vec2f(f32(v & 0xffffu), f32(v >> 16u)) / 65535.0;
}

struct Chunk {
    // Random numbers of its own.
    chance: vec3f,
    // Metres to the nearest joint beside it, to the top of its bed and to the foot of that.
    joint: f32,
    above: f32,
    below: f32,
    // Which way that joint is, east and south.
    side: vec2f,
}

// The block of rock at a place, among blocks about so many metres wide and tall.
fn chunk_at(at: vec3f, wide: f32, tall: f32, seed: i32) -> Chunk {
    let level = at.y / tall;
    var bed = i32(floor(level));
    var own = chips(vec3i(bed, seed, 5));
    var foot = f32(bed) + 0.55 * own.x;
    var top = foot;
    if level < foot {
        bed--;
        own = chips(vec3i(bed, seed, 5));
        foot = f32(bed) + 0.55 * own.x;
    } else {
        top = f32(bed + 1) + 0.55 * chips(vec3i(bed + 1, seed, 5)).x;
    }
    let p = at.xz / wide + own.yz * 19.0;
    let cell = vec2i(floor(p));
    let salt = seed + bed * 131;
    var nearest = vec2f(9.0);
    var second = vec2f(9.0);
    var mine = cell;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let there = cell + vec2i(x, y);
            let off = vec2f(there) - p + 0.08 + 0.84 * middle_of(there, bitcast<u32>(salt) * 0xc2b2ae3du);
            if dot(off, off) < dot(nearest, nearest) {
                second = nearest;
                nearest = off;
                mine = there;
            } else if dot(off, off) < dot(second, second) {
                second = off;
            }
        }
    }
    let chance = chips(vec3i(mine, salt));
    let way = second - nearest;
    let apart = max(length(way), 1e-3);
    let joint = 0.5 * (dot(second, second) - dot(nearest, nearest)) / apart;
    return Chunk(chance, joint * wide, (top - level) * tall, (level - foot) * tall, way / apart);
}

// What the blocks of one size do to the look of a wall.
struct Broken {
    // How bright it is, and how dark its cracks are, from 0 to 1.
    tone: f32,
    cracks: f32,
    lean: vec3f,
}

fn broken_at(it: Chunk, tall: f32, crack: f32, pixel: f32) -> Broken {
    // Every crack is as wide as it likes. One that is narrower than a pixel darkens that a little.
    let wide = crack * (0.35 + 1.3 * it.chance.y);
    let drawn = max(wide, 0.9 * pixel);
    let seam = min(it.joint, 1.8 * min(it.above, it.below));
    let cracks = (1.0 - smoothstep(0.2 * drawn, drawn, seam)) * wide / drawn;
    // Its edges are worn round. The one on top catches the light, the lower one hangs over.
    let edge = 0.17 * tall;
    let beside = 1.0 - smoothstep(0.0, edge, it.joint);
    let upper = 1.0 - smoothstep(0.0, edge, it.above);
    let lower = 1.0 - smoothstep(0.0, edge, it.below);
    var lean = vec3f(it.chance.y - 0.5, 0.6 * (it.chance.z - 0.45), it.chance.x - 0.5) * 0.85;
    lean += 0.32 * beside * vec3f(it.side.x, 0.0, it.side.y);
    lean.y += 0.42 * upper - 0.34 * lower;
    let tone = (0.82 + 0.36 * it.chance.x) * (1.0 + 0.08 * upper - 0.24 * lower);
    return Broken(tone, cracks, lean);
}

// Inside of a block the smaller ones lie askew, each time in a way of their own: so no crack runs
// on into the next block, and nothing looks laid by a mason.
fn askew(q: vec3f, chance: vec3f, how: f32) -> vec3f {
    let c = (chance.yzx - 0.5) * vec3f(1.1, 0.8, 1.1) * how;
    return vec3f(q.x + c.y * q.y, q.y + c.x * q.x + c.z * q.z, q.z - c.x * q.y) + 53.0 * chance;
}

// The photograph of a wall of rock, from the sides that a place faces: how bright it is there
// against its own average, and how it leans. Every block shows another part of it.
fn on_stone(at: Place, metres: f32, part: vec2f) -> vec4f {
    let layer = u32(materials[ROCK].scans.x);
    var weights = pow(abs(at.normal), vec3f(7.0));
    weights = max(weights / (weights.x + weights.y + weights.z) - 0.12, vec3f(0.0));
    weights /= weights.x + weights.y + weights.z;
    var sum = vec4f(0.0);
    for (var i = 0; i < 3; i++) {
        let weight = weights[i];
        if weight <= 0.0 {
            continue;
        }
        var p = at.world.zy;
        var dx = at.dx.zy;
        var dy = at.dy.zy;
        if i == 1 {
            p = at.world.xz;
            dx = at.dx.xz;
            dy = at.dy.xz;
        } else if i == 2 {
            p = at.world.xy;
            dx = at.dx.xy;
            dy = at.dy.xy;
        }
        let uv = p * vec2f(1.0, -1.0) / metres + part;
        let ddx = dx * vec2f(1.0, -1.0) / metres;
        let ddy = dy * vec2f(1.0, -1.0) / metres;
        let colour = textureSampleGrad(scan_colours, scan_sampler, uv, layer, ddx, ddy).rgb;
        let normal = textureSampleGrad(scan_normals, scan_sampler, uv, layer, ddx, ddy).xy * 2.0 - 1.0;
        var lean = vec3f(0.0, normal.y, normal.x);
        if i == 1 {
            lean = vec3f(normal.x, 0.0, normal.y);
        } else if i == 2 {
            lean = vec3f(normal.x, normal.y, 0.0);
        }
        sum += weight * vec4f(lean, dot(colour, vec3f(0.2126, 0.7152, 0.0722)));
    }
    let usual = max(dot(materials[ROCK].colour, vec3f(0.2126, 0.7152, 0.0722)), 0.01);
    return vec4f(sum.xyz, sum.w / usual);
}

// The largest blocks: how wide and how tall they are, and how wide the cracks between them, in
// metres. They are broken into others, and those again, each time so much smaller.
const HUGE = vec3f(15.0, 10.5, 0.34);
const SMALLER = 0.36;
// The same in the reef, whose beds are thin and run on for a long way, and how far its smaller blocks lie askew against those of a
// mountain.
const REEF = vec3f(31.0, 4.6, 0.13);
const UPRIGHT = 0.16;

// How far the stone at a place belongs to the headland in the south, from 0 to 1. That is no volcano but an old reef, which the
// sea has lifted: pale limestone in level beds.
fn reef_at(world: vec3f, stone: Stone) -> f32 {
    return smoothstep(2230.0, 2330.0, world.z + 90.0 * (stone.broad - 0.5));
}

// How far the stone at a height above the sea is lava and ash from the last eruptions, from 0 to 1.
fn lava_at(above: f32, stone: Stone) -> f32 {
    return smoothstep(480.0, 640.0, above + 120.0 * (stone.broken - 0.5));
}

// How a wall looks at a place, and how much of it is green, from 0 to 1.
struct Wall {
    it: Covering,
    green: f32,
}

fn crag(at: Place, stone: Stone) -> Wall {
    let world = at.world;
    let above = world.y - frame.sea;
    let pixel = max(length(at.dx), length(at.dy));
    // Nothing in rock is quite straight, and the beds dip.
    var q = world + 0.95 * sin(world.yzx / 3.7 + 1.3 * sin(world.zxy / 6.1 + vec3f(3.1, 7.7, 9.2)));
    if pixel < 0.7 {
        q += 0.11 * sin(world.zxy / 0.71 + 1.6 * sin(world.yzx / 1.13 + vec3f(1.1, 5.7, 8.2)));
    }
    // Some beds are thin, and others are three times as thick. Only those of the reef lie level.
    let reef = reef_at(world, stone);
    let layered = reef > 0.5;
    if layered {
        q.y = mix(world.y, q.y, 0.3) + 1.6 * sin(0.33 * world.y) + 0.02 * world.x;
    } else {
        q.y += 0.13 * world.x - 0.07 * world.z + 14.0 * stone.broad + 3.0 * sin(0.21 * world.y + 9.0 * stone.broad);
    }
    let bed = q.y;

    var tone = 1.0;
    var cracks = 0.0;
    var lean = vec3f(0.0);
    var part = vec2f(0.0);
    var ledge = 0.0;
    var chance = vec3f(0.5);
    var size = select(HUGE, REEF, layered);
    // Some blocks are whole, and others are broken again and again.
    var strength = 1.0;
    for (var i = 0; i < 3; i++) {
        let seen = (1.0 - smoothstep(0.14, 0.34, pixel / size.y)) * strength;
        if seen <= 0.0 {
            break;
        }
        let it = chunk_at(q, size.x, size.y, 11 + i);
        let broken = broken_at(it, size.y, size.z, pixel);
        tone *= mix(1.0, broken.tone, seen);
        // Some cracks are deep, and others are hardly there.
        cracks = max(cracks, broken.cracks * seen * mix(0.15, 1.0, smoothstep(0.15, 0.75, it.chance.z)));
        lean += broken.lean * seen;
        if i == 0 {
            chance = it.chance;
            // Not every ledge is wide enough for plants.
            let broad = smoothstep(0.38, 0.62, patches(q.xz / 11.0 + 0.3 * q.y));
            ledge = (1.0 - smoothstep(0.0, 0.16 * size.y, it.above)) * seen * broad;
        }
        part = it.chance.xy;
        strength *= smoothstep(0.10, 0.75, it.chance.z);
        q = askew(q, it.chance, select(1.0, UPRIGHT, layered));
        size *= SMALLER;
    }

    // Two photographs of rock, one for what is close by and one for what is not.
    var near = vec4f(0.0, 0.0, 0.0, 1.0);
    if pixel < 0.12 {
        let fades = 1.0 - smoothstep(0.03, 0.12, pixel);
        near = mix(near, on_stone(at, 2.7, part), fades);
    }
    var wide = vec4f(0.0, 0.0, 0.0, 1.0);
    if pixel < 1.6 {
        wide = mix(wide, on_stone(at, 12.5, chance.yz), 1.0 - smoothstep(0.8, 1.6, pixel));
    }
    tone *= clamp(near.w, 0.4, 1.7) * clamp(wide.w, 0.4, 1.7);
    lean += 0.9 * near.xyz + 1.1 * wide.xyz;

    // Pale stone, warmer in places, dark lava and ash higher up, red where there was iron in it.
    let warm = smoothstep(0.30, 0.75, 0.55 * stone.broken + 0.45 * chance.x);
    var colour = mix(vec3f(0.158, 0.157, 0.152), vec3f(0.196, 0.166, 0.130), 0.85 * warm);
    let lava = lava_at(above, stone);
    let iron = smoothstep(0.52, 0.78, 0.7 * stone.broad + 0.3 * stone.broken);
    colour = mix(colour, mix(vec3f(0.098, 0.092, 0.089), vec3f(0.155, 0.092, 0.066), iron), 0.85 * lava);
    if reef > 0.0 {
        // Pale as cream where it has broken off not long ago, grey where rain has washed it for ages, and stained with rust in
        // bands below its ledges.
        let stain = smoothstep(0.46, 0.74, 0.6 * patches(vec2f(world.x + world.z, 2.6 * world.y) / 31.0) + 0.4 * chance.z);
        let aged = smoothstep(0.30, 0.70, 0.6 * stone.broken + 0.4 * chance.y);
        let chalk = mix(vec3f(0.345, 0.318, 0.262), vec3f(0.222, 0.212, 0.192), aged);
        colour = mix(colour, mix(chalk, vec3f(0.318, 0.214, 0.124), 0.65 * stain), reef);
        // Thin layers run through all of it. The soft ones have crumbled away, and lie in the shadow of the hard ones.
        let run = (world.x + world.z) / 34.0;
        let coarse = patches(vec2f(bed / 1.55, run));
        let fine = patches(vec2f(bed / 0.42 + 7.0, 2.6 * run)) * (1.0 - smoothstep(0.15, 0.5, pixel)) + 0.5 * smoothstep(0.15, 0.5, pixel);
        let hard = smoothstep(0.30, 0.66, 0.62 * coarse + 0.38 * fine);
        tone *= mix(1.0, 0.60 + 0.52 * hard, reef * (1.0 - smoothstep(0.7, 2.2, pixel)));
    }
    // Water has drawn streaks down it, dark ones with algae and pale ones with lime.
    let runs = patches(world.xz / 2.1 + 0.03 * world.y) * 0.6 + patches(world.xz / 0.7 + 0.05 * world.y + 3.3) * 0.4;
    let wet = smoothstep(0.42, 0.72, patches(world.xz / 19.0 + world.y / 37.0));
    let shown = 1.0 - smoothstep(0.4, 1.6, pixel);
    colour *= 1.0 - 0.50 * wet * mix(0.45, smoothstep(0.46, 0.66, runs), shown);
    colour *= 1.0 + 0.25 * (1.0 - wet) * shown * smoothstep(0.60, 0.78, runs);
    colour *= tone * (1.0 - 0.75 * cracks);

    // Grass, ferns and creepers hold on wherever there is a ledge, in tufts.
    let tufts = patches(world.xz / 1.9 + world.y / 2.3) * 0.6 + patches(world.xz / 0.6 + world.y / 0.8) * 0.4;
    let level = at.normal.y + 0.22 * ledge + 0.30 * (stone.broken - 0.5) + 0.22 * (tufts - 0.5);
    let hanging = stone.cover * (0.22 + 0.62 * ledge + 0.12 * cracks) + 0.75 * (tufts - 0.5);
    let hold = max(smoothstep(0.62, 0.70, level), 0.85 * smoothstep(0.52, 0.62, hanging));
    let green = hold * (1.0 - smoothstep(520.0, 700.0, above));
    return Wall(Covering(colour, clamp(0.7 * tone - 0.6 * cracks, 0.0, 1.0), lean, 1.0), green);
}
