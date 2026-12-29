// What roads look like, on the ground and on bridges: worn asphalt with
// everything that happens to it in a hot and rainy place.

@group(1) @binding(7) var<storage, read> pieces: array<Piece>;
// For every square of the world, where its list of pieces begins and how long
// it is. The lists follow behind.
@group(1) @binding(8) var<storage, read> road_tiles: array<u32>;
// What is painted on every metre of every road.
@group(1) @binding(9) var<storage, read> road_marks: array<u32>;

// Bits of those marks. They match network.rs.
const DASHED = 1u;
const SOLID = 2u;
const ZEBRA = 4u;
const STOP = 8u;
const STOP_BACK = 16u;
const JUNCTION = 32u;
const ISLAND = 64u;

// Further away than this the small things on a road are not drawn, in metres.
const ROAD_DETAIL = 320.0;

fn dice(at: vec2i, salt: u32) -> vec4f {
    let a = at + vec2i(i32(salt) * 131, i32(salt) * 71);
    return vec4f(hash(a), hash(a + vec2i(7001, 13)), hash(a + vec2i(29, 9007)), hash(a + vec2i(4001, 5003)));
}

// How much of a pixel is covered by a line. `x` is how far its middle is away,
// `wide` is half its width, and `pixel` the width of the pixel.
fn stripe(x: f32, wide: f32, pixel: f32) -> f32 {
    return (clamp(x + 0.5 * pixel, -wide, wide) - clamp(x - 0.5 * pixel, -wide, wide)) / pixel;
}

// The same for stripes of a width that begin at every multiple of `period`.
fn stripes(x: f32, wide: f32, period: f32, pixel: f32) -> f32 {
    let ends = vec2f(x - 0.5 * pixel, x + 0.5 * pixel) / period;
    let covered = floor(ends) * wide + min(fract(ends) * period, vec2f(wide));
    return (covered.y - covered.x) / pixel;
}

fn blended(a: Covering, b: Covering, t: f32) -> Covering {
    return Covering(
        mix(a.colour, b.colour, t),
        mix(a.height, b.height, t),
        mix(a.bump, b.bump, t),
        mix(a.roughness, b.roughness, t),
    );
}

// White and yellow paint, each from 0 to 1. `pixel` is its size along the road and across.
fn markings(road: RoadPlace, pixel: vec2f) -> vec2f {
    let kind = road.flags & 3u;
    if kind == LANE {
        return vec2f(0.0);
    }
    let mark = road_marks[road.marks + u32(max(road.along, 0.0))];
    let t = road.across;
    var white = 0.0;
    var yellow = 0.0;
    if road.median > 0.0 && (mark & ISLAND) != 0u {
        // Along both sides of a planted middle.
        yellow = stripe(abs(t) - road.median - 0.20, 0.05, pixel.y);
    }
    if kind == HIGHWAY && road.half < TWO_WAY {
        white = stripe(road.kerb + road.verge, 0.075, pixel.y)
            + stripe(t, 0.06, pixel.y) * stripes(road.along, 5.0, 13.0, pixel.x);
    } else if kind == HIGHWAY {
        let outer = road.half - 1.7;
        let inner = 0.95;
        white = stripe(road.kerb + road.verge, 0.075, pixel.y) + stripe(abs(t) - inner, 0.075, pixel.y)
            + stripe(abs(t) - 0.5 * (inner + outer), 0.06, pixel.y)
                * stripes(road.along, 5.0, 13.0, pixel.x);
    } else if (road.flags & BLOCKS) == 0u {
        // Beside a gutter the line stands a little further in.
        let paved = pavement_of(road.flags) != UNPAVED;
        if kind == MAIN || (paved && road.half > 3.4) {
            white = stripe(road.kerb + select(0.28, 0.62, paved), 0.05, pixel.y);
        }
    }
    let one_way = (road.flags & ONE_WAY) != 0u && kind != HIGHWAY;
    if one_way {
        // All lanes lead the same way: as many as fit, with broken lines between
        // them that close up before junctions.
        let room = 2.0 * (road.half - 0.6);
        let lanes = max(round(room / 3.4), 1.0);
        let lane = (t + 0.5 * room) / (room / lanes);
        if (mark & JUNCTION) == 0u && (mark & (DASHED | SOLID)) != 0u && lanes > 1.0
            && lane > 0.5 && lane < lanes - 0.5 {
            let line = stripe((fract(lane + 0.5) - 0.5) * room / lanes, 0.06, pixel.y);
            white += line * select(stripes(road.along, 3.0, 8.0, pixel.x), 1.0, (mark & SOLID) != 0u);
        }
    } else if road.median > 0.0 {
        // Between the planted middle and the edge as many lanes as fit.
        let inner = road.median + 0.32;
        let room = road.half - 0.6 - inner;
        let lanes = max(round(room / 3.0), 1.0);
        let lane = (abs(t) - inner) / (room / lanes);
        if (mark & (DASHED | SOLID)) != 0u && (mark & JUNCTION) == 0u && lanes > 1.0
            && lane > 0.5 && lane < lanes - 0.5 {
            white += stripe((fract(lane + 0.5) - 0.5) * room / lanes, 0.05, pixel.y)
                * select(stripes(road.along, 3.0, 8.0, pixel.x), 1.0, (mark & SOLID) != 0u);
        }
    } else if (kind == MAIN || kind == STREET) && (road.flags & BLOCKS) == 0u {
        // Wide streets have two lanes each way, and a double line between them.
        let wide = road.half > 5.0;
        let offset = select(t, abs(t) - 0.12, wide);
        var middle = stripe(offset, 0.055, pixel.y);
        if (mark & (DASHED | SOLID)) == 0u {
            middle = 0.0;
        } else if (mark & SOLID) == 0u && !wide {
            middle *= stripes(road.along, 3.0, 8.0, pixel.x);
        }
        // On the large roads it is yellow, on the small ones white.
        if wide || kind == MAIN {
            yellow = middle;
        } else {
            white += middle;
        }
        if wide && (mark & (DASHED | SOLID)) != 0u {
            white += stripe(abs(t) - 0.5 * road.half, 0.05, pixel.y)
                * select(stripes(road.along, 3.0, 8.0, pixel.x), 1.0, (mark & SOLID) != 0u);
        }
    }
    let inside = smoothstep(-0.30, -0.42, road.kerb);
    if (mark & ZEBRA) != 0u {
        white = max(white, inside * stripes(t + 100.25, 0.5, 1.0, pixel.y));
    }
    // Traffic keeps left, so it stops on the left side of the road.
    let waiting = stripe(fract(road.along) - 0.5, 0.17, pixel.x) * inside;
    if (mark & STOP) != 0u && (t < -0.1 || one_way) {
        white = max(white, waiting);
    }
    if (mark & STOP_BACK) != 0u && t > 0.1 {
        white = max(white, waiting);
    }
    white = min(white, 1.0);
    return vec2f(white, min(yellow, 1.0 - white));
}

// One brick or block of a pavement.
struct Brick {
    // From 0 inside of it to 1 in the joints around it.
    joint: f32,
    // Numbers of its own.
    luck: vec4f,
}

// `at` is a place on a brick of a size, from its corner.
fn brick(at: vec2f, size: vec2f, cell: vec2i, pixel: f32) -> Brick {
    const JOINT = 0.004;
    let inward = min(at, size - at);
    let soft = max(0.5 * pixel, 0.0015);
    let joint = 1.0 - smoothstep(JOINT - soft, JOINT + soft, min(inward.x, inward.y));
    // Seen from afar only their average is left.
    let far = smoothstep(0.35, 1.0, pixel / min(size.x, size.y));
    let usual = 2.0 * JOINT * (1.0 / size.x + 1.0 / size.y);
    return Brick(mix(joint, usual, far), mix(dice(cell, 97u), vec4f(0.5), far));
}

// Rows along x, each of them shifted by half a brick against the last one.
fn bricks_in_rows(p: vec2f, size: vec2f, pixel: f32) -> Brick {
    let row = floor(p.y / size.y);
    let x = p.x + size.x * fract(0.5 * row);
    let column = floor(x / size.x);
    return brick(vec2f(x - column * size.x, p.y - row * size.y), size, vec2i(i32(column), i32(row)), pixel);
}

// One brick of a pavement as it was photographed, and numbers of its own.
struct Laid {
    it: Grain,
    luck: vec4f,
}

// `on` is a place on a brick from its corner, in short sides of it, and so are the steps to the
// next pixels. The photo shows 20 times 20 squares as large as half a brick, whose bricks lie
// across each other like the bones of a herring. Each brick of a pavement is another one out of it
// that points the same way, so nothing comes back, and there are no seams but the joints.
fn photographed(on: vec2f, dx: vec2f, dy: vec2f, upright: bool, luck: vec4f) -> Laid {
    const SQUARES = 20.0;
    // One that lies begins wherever column and row add up to a multiple of four, and one that
    // stands two squares after it.
    let column = floor(luck.x * SQUARES);
    let row = 4.0 * floor(luck.y * 5.0) - column + select(0.0, 2.0, upright);
    // The first joint lies a little to the left of the picture.
    let uv = (vec2f(column, row) + on) / SQUARES - vec2f(0.0029, 0.0);
    let layer = u32(materials[RED_PAVING].scans.x);
    let colour = textureSampleGrad(scan_colours, scan_sampler, uv, layer, dx / SQUARES, dy / SQUARES);
    let normal = textureSampleGrad(scan_normals, scan_sampler, uv, layer, dx / SQUARES, dy / SQUARES);
    return Laid(Grain(colour.rgb, colour.a, normal.xy * 2.0 - 1.0), luck);
}

// Bricks that lie across each other like the bones of a herring. `wide` is their short side.
fn herringbone(at: Spot, wide: f32) -> Laid {
    let p = at.p / wide;
    var first = floor(p);
    let phase = (i32(first.x) + i32(first.y)) & 3;
    // The second half of a brick belongs to the square before it.
    if phase == 1 {
        first.x -= 1.0;
    } else if phase == 3 {
        first.y -= 1.0;
    }
    return photographed(p - first, at.dx / wide, at.dy / wide, phase > 1, dice(vec2i(first), 97u));
}

// The same bricks in rows along x, each of them shifted by half a brick against the last one.
fn brick_rows(at: Spot, wide: f32) -> Laid {
    let p = at.p / wide;
    let row = floor(p.y);
    let shift = 2.0 * fract(0.5 * row);
    let first = vec2f(2.0 * floor(0.5 * (p.x + shift)) - shift, row);
    return photographed(p - first, at.dx / wide, at.dy / wide, false, dice(vec2i(first), 101u));
}

// Seen at an angle of 45 degrees.
fn turned(at: Spot) -> Spot {
    const TURN = mat2x2f(0.70711, -0.70711, 0.70711, 0.70711);
    return Spot(TURN * at.p, TURN * at.dx, TURN * at.dy);
}

// How something leans that was laid along the axes of `spot`, as an offset to the normal. Which
// ways these lead in the world follows from the steps to the next pixels in both.
fn leaning(lean: vec2f, spot: Spot, at: Place) -> vec3f {
    let size = spot.dx.x * spot.dy.y - spot.dy.x * spot.dx.y;
    if abs(size) < 1e-12 {
        return vec3f(0.0);
    }
    let ahead = normalize((at.dx.xz * spot.dy.y - at.dy.xz * spot.dx.y) / size);
    let aside = normalize((at.dy.xz * spot.dx.x - at.dx.xz * spot.dy.x) / size);
    let there = ahead * lean.x - aside * lean.y;
    return vec3f(there.x, 0.0, there.y);
}

// Bricks like those in the photo, but made of concrete.
fn cast_in_grey(photo: vec3f) -> vec3f {
    return vec3f(0.186, 0.182, 0.172) * dot(photo, BRIGHTNESS) / max(dot(materials[RED_PAVING].colour, BRIGHTNESS), 0.01);
}

// Bricks as they lie in a street: no two of them have the same tone, dust and tyres have
// darkened them, and there is sand in their joints, or moss where it stays damp.
fn trodden_bricks(one: Laid, colour: vec3f, spot: Spot, at: Place, pixel: f32) -> Covering {
    let world = at.world.xz;
    let far = smoothstep(0.05, 0.16, pixel);
    var it = Covering(colour, one.it.height, leaning(one.it.lean, spot, at) * 1.3, materials[RED_PAVING].roughness);
    it.colour *= mix(0.74 + 0.52 * one.luck.z, 1.0, far);
    if at.away < 60.0 {
        let dirt = scattered(materials[CONCRETE].scans.x, 2.6, Spot(world, at.dx.xz, at.dy.xz));
        let grey = dot(dirt.colour, BRIGHTNESS) / max(dot(materials[CONCRETE].colour, BRIGHTNESS), 0.01);
        it.colour *= mix(1.0, clamp(grey, 0.4, 1.5), 0.55 * smoothstep(60.0, 30.0, at.away));
    }
    let joint = (1.0 - smoothstep(0.12, 0.50, one.it.height)) * (1.0 - far);
    let damp = smoothstep(0.52, 0.74, patches(world / 2.3 + 19.0) * 0.7 + patches(world / 0.6 + 3.0) * 0.3);
    it.colour = mix(it.colour, mix(vec3f(0.075, 0.060, 0.042), vec3f(0.030, 0.042, 0.014), damp), 0.7 * joint);
    it.roughness += 0.08 * joint;
    return it;
}

// The strip of yellow tiles in a pavement that leads the blind, with bars that a foot can feel. `p`
// is the place along the pavement and across the strip, from its middle.
fn guiding(at: Place, p: vec2f, pixel: f32) -> vec4f {
    const SIDE = 0.30;
    let covered = stripe(p.y, 0.5 * SIDE, pixel);
    if covered <= 0.0 {
        return vec4f(0.0);
    }
    let number = floor(p.x / SIDE);
    let own = dice(vec2i(i32(number), 131), 7u);
    let bars = stripes(p.y + 10.0 * SIDE + 0.019, 0.036, 0.075, pixel);
    let joint = max(stripe(p.x - round(p.x / SIDE) * SIDE, 0.004, pixel), stripe(abs(p.y) - 0.5 * SIDE, 0.004, pixel));
    let grime = lay(CONCRETE, at).colour.g / materials[CONCRETE].colour.g;
    let paint = vec3f(0.42, 0.285, 0.072) * (0.66 + 0.48 * own.x) * mix(1.0, clamp(grime, 0.4, 1.4), 0.7);
    return vec4f(paint * (0.74 + 0.36 * bars) * (1.0 - 0.75 * joint), covered);
}

// Stone or concrete in a colour, with the grain of the scan of concrete.
fn tinted(at: Place, colour: vec3f, joint: f32) -> Covering {
    var it = lay(CONCRETE, at);
    let grey = dot(it.colour, vec3f(0.333)) / max(dot(materials[CONCRETE].colour, vec3f(0.333)), 0.01);
    it.colour = colour * mix(1.0, clamp(grey, 0.4, 1.7), 0.65);
    // Sand and moss in the joints.
    it.colour = mix(it.colour, vec3f(0.040, 0.036, 0.024), 0.85 * joint);
    it.height -= 0.5 * joint;
    if sky_engine() {
        // The worn face is smoother than the crumbling edges.
        it.colour *= 0.84 + 0.27 * (it.height - 0.40);
        it.bump *= 1.0 + 0.75 * joint;
        it.roughness = mix(0.76, 0.97, joint);
    }
    return it;
}

// A square cover in the pavement, for whatever runs below it: how far outside
// of it a place lies, and where on it that is.
fn manhole(p: vec2f, salt: u32) -> vec3f {
    const EVERY = 26.0;
    let cell = floor(p.x / EVERY);
    let luck = dice(vec2i(i32(cell), 53), salt);
    if luck.x > 0.62 {
        return vec3f(1e3, 0.0, 0.0);
    }
    let offset = p - vec2f((cell + 0.15 + 0.7 * luck.y) * EVERY, 0.84);
    return vec3f(max(abs(offset.x), abs(offset.y)) - 0.36, offset);
}

// The white and the grey ornaments of a dark pavement, along the road and from
// its edge: long fields between triangles, a double line, and grey slabs.
fn ornaments(p: vec2f, pixel: f32) -> vec2f {
    const PERIOD = 2.7;
    const SIGN = 0.76;
    let u = p.x - floor(p.x / PERIOD) * PERIOD;
    let soft = max(0.6 * pixel, 0.003);
    let inside = smoothstep(0.0, soft, u) * smoothstep(SIGN + soft, SIGN, u);
    let field = smoothstep(SIGN + 0.05, SIGN + 0.05 + soft, u) * smoothstep(PERIOD - 0.05, PERIOD - 0.05 - soft, u);
    let band = stripe(p.y - 0.46, 0.20, pixel);
    let q = vec2f(u / SIGN * 2.0 - 1.0, (p.y - 0.46) / 0.20);
    let blur = soft / 0.20;
    // Two triangles whose points touch, with a dark diamond on that place.
    let wings = smoothstep(-blur, blur, abs(q.x) - abs(q.y));
    let diamond = smoothstep(-blur, blur, 0.42 - abs(q.x) - abs(q.y));
    let spark = smoothstep(-blur, blur, 0.17 - abs(q.x) - abs(q.y));
    var white = band * (field + inside * max(wings * (1.0 - diamond), spark));
    // The double line has a zigzag between it below every ornament.
    white += stripe(p.y - 0.78, 0.020, pixel) + stripe(p.y - 0.93, 0.020, pixel);
    let saw = abs(fract(u / 0.19) - 0.5) * 2.0;
    white += inside * stripe(p.y - 0.80 - 0.11 * saw, 0.016, pixel);
    let slab = stripe(p.y - 1.22, 0.19, pixel);
    let teeth = smoothstep(-blur, blur, saw - (p.y - 1.03) / 0.38);
    let grey = slab * (field + inside * teeth);
    return clamp(vec2f(white, grey), vec2f(0.0), vec2f(1.0));
}

// How broken the pavement beside a road is, from 0 to 1. Matches network.rs.
fn damage_of(road: RoadPlace) -> f32 {
    return select(min(1.25 * road.wear, 1.0), 0.0, (road.flags & CARED) != 0u);
}

// The glaze of broken tiles, by a number from 0 to 1.
fn glaze(luck: f32) -> vec3f {
    let colours = array<vec3f, 6>(
        vec3f(0.62, 0.60, 0.55),
        vec3f(0.40, 0.135, 0.065),
        vec3f(0.115, 0.265, 0.400),
        vec3f(0.540, 0.430, 0.270),
        vec3f(0.070, 0.225, 0.165),
        vec3f(0.300, 0.300, 0.290),
    );
    return colours[u32(luck * 5.999)];
}

// How far a place is from the nearest crack in a slab that broke into pieces, in
// metres.
fn crack_near(p: vec2f) -> f32 {
    const SIZE = 0.62;
    let q = p / SIZE;
    let cell = floor(q);
    var close = vec2f(9.0);
    var other = vec2f(9.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let there = cell + vec2f(f32(x), f32(y));
            let to = there + 0.1 + 0.8 * dice(vec2i(there), 71u).xy - q;
            if dot(to, to) < dot(close, close) {
                other = close;
                close = to;
            } else if dot(to, to) < dot(other, other) {
                other = to;
            }
        }
    }
    return dot(0.5 * (close + other), normalize(other - close)) * SIZE;
}

// Pieces of tiles that lie around: how much of a place one covers, how close to
// its edge that is, and two numbers of its own.
fn shards(p: vec2f, often: f32, pixel: f32) -> vec4f {
    const EVERY = 0.24;
    let cell = floor(p / EVERY);
    let luck = dice(vec2i(cell), 61u);
    if luck.x > often {
        return vec4f(0.0);
    }
    let at = p - (cell + 0.30 + 0.40 * luck.yz) * EVERY;
    let sizes = dice(vec2i(cell), 67u);
    var far = -1.0;
    for (var side = 0; side < 5; side++) {
        let own = fract(sizes[side & 3] * 7.0 + f32(side) * 0.37);
        let angle = (f32(side) + 0.75 * own) * 1.2566 + luck.w * 6.0;
        far = max(far, dot(at, vec2f(cos(angle), sin(angle))) - mix(0.010, 0.036, own));
    }
    let soft = max(0.5 * pixel, 0.001);
    return vec4f(smoothstep(soft, -soft, far), smoothstep(-0.007, -0.002, far), sizes.x, sizes.y);
}

// What the years do to a pavement: here and there a crack, a smear of cement, a
// few pebbles, and now and then a piece of a tile that somebody dropped.
fn broken(paved: Covering, at: Place, p: vec2f, damage: f32, pixel: f32) -> Covering {
    var it = paved;
    if at.away > 70.0 {
        return it;
    }
    let world = at.world.xz;
    let fine = patches(world / 0.9 + 12.3) * 0.55 + patches(world / 0.23 + 1.7) * 0.45;
    let near = 1.0 - smoothstep(28.0, 60.0, at.away);
    // Where it was opened for a pipe, cement was smeared over it.
    let slow = patches(world / 2.4 + 31.0) + 0.16 * (fine - 0.5);
    let level = mix(1.0, 0.83, damage);
    let smear = smoothstep(level, level + 0.012 + pixel, slow) * (1.0 - smoothstep(45.0, 70.0, at.away));
    if smear > 0.0 {
        var cement = lay(CONCRETE, at);
        cement.colour *= 0.62 + 0.36 * fine;
        it = blended(it, cement, smear);
    }
    // Now and then a part of it is cracked.
    let here = near * smoothstep(0.62, 0.70, patches(world / 1.9 + 8.0) + 0.08 * damage);
    if here > 0.0 {
        let jagged = (vec2f(patches(world / 0.07), patches(world / 0.07 + 40.0)) - 0.5) * 0.030;
        let crack = here * smoothstep(0.0045 + 0.6 * pixel, 0.0010, crack_near(world + jagged)) * min(0.007 / pixel, 1.0);
        it.colour *= 1.0 - 0.80 * crack;
        it.height -= 0.4 * crack;
    }
    // Holes down to the sand below it, most of them next to the kerb.
    let hollow = patches(world / 1.05 + 77.0) * 0.72 + 0.28 * fine + 0.10 * smoothstep(0.7, 0.2, p.y);
    let depth = mix(1.05, 0.69, damage);
    let hole = smoothstep(depth, depth + 0.03 + pixel, hollow) * near;
    if hole > 0.0 {
        var sand = blended(lay(SOIL, at), lay(SCREE, at), smoothstep(0.35, 0.65, fine));
        sand.colour *= 1.25;
        it = blended(it, sand, hole);
    }
    let rim = near * smoothstep(0.05, 0.0, abs(hollow - depth)) * f32(damage > 0.0);
    it.colour *= 1.0 - 0.45 * rim;
    // Pebbles lie in the holes, along the kerb, and wherever they were kicked.
    let loose = clamp(0.85 * damage * (0.18 + smoothstep(0.60, 0.25, p.y) * fine + 0.45 * fine) + 0.75 * hole, 0.0, 1.0);
    if near > 0.0 {
        let spot = Spot(world, at.dx.xz, at.dy.xz);
        let stones = scattered(materials[PEBBLES].scans.x, 0.95, spot);
        let least = mix(0.95, 0.46, loose);
        let shown = near * smoothstep(least, least + 0.05, stones.height);
        it.colour *= 1.0 - 0.45 * near * smoothstep(least - 0.12, least, stones.height);
        it.colour = mix(it.colour, stones.colour * 1.25, shown);
        it.bump = mix(it.bump, vec3f(stones.lean.x, 0.0, -stones.lean.y) * 1.2, shown);
        it.roughness = mix(it.roughness, 0.85, shown);
        let shard = shards(world, 0.13 * damage * (0.35 + fine), pixel);
        let piece = shard.x * near;
        if piece > 0.0 {
            let colour = mix(glaze(shard.z), vec3f(0.34, 0.22, 0.15), shard.y);
            it.colour = mix(it.colour, colour * (0.75 + 0.35 * fine), piece);
            it.bump = mix(it.bump, vec3f(shard.z - 0.5, 0.0, shard.w - 0.5) * 0.30, piece);
            it.roughness = mix(it.roughness, mix(0.22, 0.9, shard.y), piece);
        }
    }
    return it;
}

// What one walks on beside a road. `spot` says how far along the road it is and how
// far from its edge.
fn walkway(at: Place, pavement: u32, spot: Spot, damage: f32, salt: u32) -> Covering {
    let world = at.world.xz;
    let p = spot.p;
    let pixel = max(length(at.dx.xz), length(at.dy.xz));
    let broad = patches(world / 7.0 + 1.3);
    if at.away > 130.0 {
        // From here on nobody can tell one brick from another.
        let colours = array<vec3f, 4>(vec3f(0.1), materials[RED_PAVING].colour * 0.92, vec3f(0.225, 0.216, 0.200), vec3f(0.185));
        return Covering(colours[pavement] * (0.74 + 0.46 * broad), 0.5, vec3f(0.0), 0.85);
    }
    let fine = patches(world / 1.1 + 2.9) * 0.6 + patches(world / 0.31 + 7.7) * 0.4;
    // Every street was paved by other people.
    let own = dice(vec2i(5, 3), salt);
    var it: Covering;
    if pavement == BLOCK_PAVED {
        // Blocks that hold on to each other: seven side by side, and every second row begins
        // half a block further on.
        let paving = materials[PAVING];
        let blocks = scattered_by(paving.scans.x, paving.scans.y, spot, vec2f(7.0, 6.0));
        it = Covering(blocks.colour * mix(0.86, 1.08, own.y), blocks.height, leaning(blocks.lean, spot, at), paving.roughness);
    } else if pavement == BRICK_PAVED {
        const WIDE = 0.105;
        // A row of bricks along the kerb and one along the walls hold what lies between them.
        const FRONT = 0.315;
        const BACK = 1.645;
        var laid = spot;
        var one: Laid;
        if p.y < FRONT || p.y > BACK {
            laid.p.y = select(p.y - BACK, p.y - FRONT + 10.0 * WIDE, p.y < FRONT);
            one = brick_rows(laid, WIDE);
        } else if own.x < 0.65 {
            laid = turned(spot);
            one = herringbone(laid, WIDE);
        } else {
            laid = Spot(vec2f(p.y - FRONT, p.x), spot.dx.yx, spot.dy.yx);
            one = brick_rows(laid, WIDE);
        }
        // Some were fired redder than others, and here and there lies a grey one from elsewhere.
        var colour = one.it.colour * mix(vec3f(1.10, 0.93, 0.84), vec3f(0.94, 1.03, 1.10), own.z);
        let stray = smoothstep(0.965, 0.975, one.luck.w) * smoothstep(0.16, 0.05, pixel);
        colour = mix(colour, vec3f(1.04, 0.98, 0.90) * dot(one.it.colour, BRIGHTNESS), stray);
        it = trodden_bricks(one, colour, laid, at, pixel);
        if own.y < 0.55 {
            // It is worn away in places, and nobody replaces a tile that is gone.
            let strip = guiding(at, vec2f(p.x, p.y - 0.98), pixel);
            let there = strip.w * smoothstep(0.20, 0.30, patches(vec2f(p.x / 2.9, 7.0)) - 0.12 * damage);
            it.colour = mix(it.colour, strip.rgb, there);
            it.bump *= 1.0 - 0.6 * there;
        }
    } else {
        let slab = bricks_in_rows(vec2f(p.x, p.y), vec2f(0.9, 0.45), pixel);
        it = tinted(at, vec3f(0.056, 0.056, 0.059) * (0.8 + 0.5 * slab.luck.x), slab.joint);
        let shown = ornaments(p, pixel);
        let left = smoothstep(0.20, 0.45, fine + 0.35 * slab.luck.y);
        it.colour = mix(it.colour, vec3f(0.235, 0.232, 0.225) * (0.8 + 0.4 * broad), shown.y);
        it.colour = mix(it.colour, vec3f(0.62, 0.61, 0.57) * (0.82 + 0.25 * broad), shown.x * mix(0.55, 1.0, left));
    }
    it.colour *= 0.74 + 0.46 * broad;
    // Dirt gathers along the wall, and sand where nobody walks.
    let dust = smoothstep(1.35, 1.75, p.y) * fine;
    it.colour = mix(it.colour, materials[SOIL].colour * 0.9, 0.40 * dust * (0.8 + damage));
    if damage > 0.0 {
        it = broken(it, at, p, damage, pixel);
    }
    let cover = manhole(p, salt);
    if cover.x < 0.02 {
        let rim = smoothstep(-0.010 - pixel, -0.010, cover.x) + stripe(cover.x + 0.095, 0.007, pixel);
        var stone = lay(CONCRETE, at);
        stone.colour *= 0.85;
        // A grate in the middle of its frame.
        let grate = smoothstep(-0.095, -0.105, cover.x);
        let slots = stripes(cover.y + 10.0, 0.028, 0.062, pixel) * smoothstep(0.215, 0.205, abs(cover.z));
        stone.colour = mix(stone.colour, vec3f(0.085, 0.070, 0.058) * (0.7 + 0.6 * fine), grate);
        stone.colour *= 1.0 - 0.85 * max(slots * grate, min(rim, 1.0));
        stone.roughness = mix(stone.roughness, 0.6, grate);
        it = blended(it, stone, smoothstep(0.004 + pixel, 0.0, cover.x));
    }
    return it;
}

// Where the road was cut open and filled in again: how far outside such a patch
// a place lies, which way its border is (along and across), and how old it is.
fn repair(road: RoadPlace) -> vec4f {
    let at = vec2f(road.along, road.across);
    // It was cut with a saw, and only crumbled a little since.
    let wobble = (patches(at * 1.7 + 5.0) - 0.5) * 0.030 + (patches(at * 9.0 + 3.0) - 0.5) * 0.020;
    var best = vec4f(1e3, 0.0, 0.0, 0.0);
    // Single holes that were squared off, and long trenches for pipes.
    for (var i = 0u; i < 2u; i++) {
        let long = select(7.0, 61.0, i == 1u);
        let cell = floor(at.x / long);
        let luck = dice(vec2i(i32(cell), 3 + i32(i)), road.way);
        let odds = select(0.03 + 0.20 * road.wear, 0.03 + 0.18 * road.wear, i == 1u)
            * select(1.0, 1.58, sky_engine());
        if luck.x > odds {
            continue;
        }
        let more = dice(vec2i(i32(cell), 17 + i32(i)), road.way);
        let room = max(road.half - 0.8, 0.2);
        var middle = vec2f((cell + 0.4 + 0.2 * luck.y) * long, (2.0 * luck.z - 1.0) * room);
        var size = vec2f(mix(0.35, 2.4, more.x * more.x), mix(0.3, 1.25, more.y));
        if sky_engine() {
            // Traffic here is heavier, so they mend it in larger pieces.
            size = vec2f(mix(0.6, 3.2, more.x), mix(0.5, 1.7, more.y));
        }
        if i == 1u {
            size = vec2f(mix(8.0, 22.0, more.x), mix(0.22, 0.42, more.y));
        }
        let offset = at - middle;
        let q = abs(offset) - size;
        let outside = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) + wobble;
        if outside < best.x {
            let way = select(vec2f(0.0, sign(offset.y)), vec2f(sign(offset.x), 0.0), q.x > q.y);
            best = vec4f(outside, way, more.z);
        }
    }
    return best;
}

// Cracks in old asphalt: how much of a pixel they cover. There are few of them, and
// each has a place, a direction, a length and a course of its own.
fn cracks(road: RoadPlace, age: f32, pixel: f32) -> f32 {
    const EVERY = 12.0;
    var covered = 0.0;
    let nearest = round(road.along / EVERY);
    for (var i = 0; i < 2; i++) {
        // The two closest ones.
        let number = i32(nearest) - i * select(-1, 1, road.along < nearest * EVERY);
        let luck = dice(vec2i(number, 83), road.way);
        if luck.x > 0.55 * age * age {
            continue;
        }
        let more = dice(vec2i(number, 89), road.way);
        let middle = vec2f(
            (f32(number) + 0.6 * (luck.y - 0.5)) * EVERY,
            (2.0 * luck.z - 1.0) * max(road.half - 0.7, 0.2),
        );
        // Most of them follow the road, and some run across it.
        let turn = select(1.1 * (luck.w - 0.5), 1.0 + 1.1 * luck.w, more.x < 0.3);
        let way = vec2f(cos(turn), sin(turn));
        let offset = vec2f(road.along, road.across) - middle;
        let along = dot(offset, way);
        let across = way.x * offset.y - way.y * offset.x;
        let reach = mix(0.5, 3.6, more.y * more.y);
        if abs(along) > reach || abs(across) > 1.2 {
            continue;
        }
        let own = f32(number % 97) * 3.7 + 50.0 * more.z;
        let course = 1.3 * (patches(vec2f(along * 0.45, own)) - 0.5)
            + 0.30 * (patches(vec2f(along * 2.3, own + 11.0)) - 0.5)
            + 0.07 * (patches(vec2f(along * 11.0, own + 23.0)) - 0.5);
        // It gets finer towards both ends, and is closed here and there.
        let widest = select(0.0050, 0.013, sky_engine());
        let wide = mix(0.0015, widest, more.w) * (1.0 - smoothstep(0.35, 1.0, abs(along) / reach))
            * smoothstep(0.25, 0.60, patches(vec2f(along * 1.6, own + 37.0)));
        var line = stripe(across - course, wide, pixel);
        // A finer one leaves it on one side.
        let fork = (more.z - 0.5) * reach;
        let from_there = along - fork;
        if from_there > 0.0 {
            let side = select(-1.0, 1.0, more.w > 0.5);
            let branch = course + side * (0.55 * from_there + 0.25 * (patches(vec2f(along * 3.1, own + 61.0)) - 0.5) * min(from_there, 1.0));
            line += stripe(across - branch, 0.6 * wide * (1.0 - smoothstep(0.2, 1.1, from_there)), pixel);
        }
        covered = max(covered, line);
    }
    return covered;
}

// What years of traffic and road works leave on asphalt, for Play. `x` is how much rubber
// lies there from wheels that were locked or spinning, `y` how much tar was poured into a
// joint, and `z` how far outside of an iron cover the place is, whose middle is `w` away.
fn traces(road: RoadPlace, pixel: f32) -> vec4f {
    var it = vec4f(0.0, 0.0, 1e3, 1e3);
    let at = vec2f(road.along, road.across);

    const SKID = 31.0;
    let cell = floor(at.x / SKID);
    let luck = dice(vec2i(i32(cell), 211), road.way);
    if luck.x < 0.55 {
        let more = dice(vec2i(i32(cell), 223), road.way);
        let long = mix(3.0, 11.0, more.x);
        let along = at.x - (cell + 0.40 + 0.2 * luck.y) * SKID;
        // It veers off to one side, further and further.
        let turn = (more.y - 0.5) * 0.030;
        let middle = (2.0 * luck.z - 1.0) * max(road.half - 1.7, 0.0) + turn * (along + long) * (along + long);
        let off = abs(at.y - middle) - 0.74;
        if abs(along) < long && abs(off) < 0.3 {
            let ends = smoothstep(0.0, 0.35, 1.0 - abs(along) / long);
            let ribs = 0.72 + 0.28 * patches(vec2f(at.x * 1.1, at.y * 21.0) + 7.0);
            it.x = stripe(off, 0.095, max(pixel, 0.05)) * ends * ribs * mix(0.35, 1.0, more.z);
        }
    }

    // A joint where one lane was laid beside the other, and some across, sealed with tar.
    let wander = 0.05 * (patches(vec2f(at.x * 0.55, 3.0)) - 0.5) + 0.02 * (patches(vec2f(at.x * 3.7, 9.0)) - 0.5);
    let whole = smoothstep(0.38, 0.56, patches(vec2f(at.x / 7.0, 41.0)));
    it.y = stripe(at.y + 0.31 + wander, 0.011, pixel) * whole;
    const JOINT = 17.0;
    let number = floor(at.x / JOINT);
    let odd = dice(vec2i(i32(number), 239), road.way);
    if odd.x < 0.5 {
        let course = 0.10 * (patches(vec2f(at.y * 0.8, 50.0 * odd.y)) - 0.5) + 0.03 * (patches(vec2f(at.y * 5.0, 70.0 * odd.y)) - 0.5);
        let line = stripe(at.x - (number + 0.2 + 0.6 * odd.z) * JOINT + course, 0.013, pixel);
        it.y = max(it.y, line * smoothstep(0.30, 0.5, patches(vec2f(at.y * 0.7, 90.0 * odd.w))));
    }

    const COVER = 47.0;
    let place = floor(at.x / COVER);
    let one = dice(vec2i(i32(place), 251), road.way);
    if one.x < 0.7 && road.half > 2.4 {
        let away = length(at - vec2f((place + 0.2 + 0.6 * one.y) * COVER, (one.z - 0.5) * road.half));
        it.z = away - 0.36;
        it.w = away;
    }
    return it;
}

// A hole in the road: how deep it is here from 0 to 1, which way it falls, and
// whether there is water in it.
fn pothole(road: RoadPlace, age: f32) -> vec4f {
    const LONG = 9.0;
    let cell = floor(road.along / LONG);
    let luck = dice(vec2i(i32(cell), 41), road.way);
    if luck.x > 0.65 * age * age {
        return vec4f(0.0);
    }
    let room = max(road.half - 0.5, 0.1);
    let middle = vec2f((cell + 0.2 + 0.6 * luck.y) * LONG, (2.0 * luck.z - 1.0) * room);
    let offset = vec2f(road.along, road.across) - middle;
    let around = atan2(offset.y, offset.x);
    let radius = mix(0.16, 0.5, luck.w)
        * (1.0 + 0.5 * (patches(vec2f(around * 1.6, f32(road.way) + cell)) - 0.5));
    let r = length(offset * vec2f(0.8, 1.0)) / radius;
    if r > 1.25 {
        return vec4f(0.0);
    }
    let depth = 1.0 - smoothstep(0.55, 1.0, r);
    let wall = smoothstep(0.45, 0.8, r) * (1.0 - smoothstep(0.95, 1.2, r));
    let fall = -normalize(offset + vec2f(1e-4)) * wall;
    return vec4f(depth, fall, f32(fract(luck.y * 17.0) < 0.35));
}

// The road itself. `at` is where it is seen.
fn road_surface(at: Place, road: RoadPlace) -> Covering {
    let p = at.world.xz;
    let right = right_of(road.ahead);
    let pixel = max(
        vec2f(
            abs(dot(at.dx.xz, road.ahead)) + abs(dot(at.dy.xz, road.ahead)),
            abs(dot(at.dx.xz, right)) + abs(dot(at.dy.xz, right)),
        ),
        vec2f(0.003),
    );
    let kind = road.flags & 3u;
    let inside = -road.edge;
    let detail = 1.0 - smoothstep(0.6 * ROAD_DETAIL, ROAD_DETAIL, at.away);
    let mark = road_marks[road.marks + u32(max(road.along, 0.0))];
    let open_road = f32((mark & JUNCTION) == 0u);

    let broad = patches(p / 23.0 + 5.3) * 0.6 + patches(p / 6.1 + 9.1) * 0.4;
    let fine = patches(p / 1.7 + 2.9) * 0.55 + patches(p / 0.43 + 7.7) * 0.45;
    let age = clamp(road.wear + (broad - 0.5) * 0.9, 0.0, 1.0);

    let blocks = (road.flags & BLOCKS) != 0u;
    let paved = pavement_of(road.flags) != UNPAVED;
    var it: Covering;
    if blocks {
        // They lie at an angle to the road, with a band of red ones at its edges.
        let size = max(length(at.dx.xz), length(at.dy.xz));
        let axes = mat2x2f(vec2f(road.ahead.x, right.x), vec2f(road.ahead.y, right.y));
        var laid = Spot(vec2f(road.along, road.half + road.across), axes * at.dx.xz, axes * at.dy.xz);
        if inside < 1.05 {
            laid.p.y = inside;
            laid.dx.y *= -sign(road.across);
            laid.dy.y *= -sign(road.across);
            let one = brick_rows(laid, 0.105);
            it = trodden_bricks(one, one.it.colour, laid, at, size);
        } else {
            laid = turned(laid);
            let one = herringbone(laid, 0.112);
            it = trodden_bricks(one, cast_in_grey(one.it.colour), laid, at, size);
        }
    } else {
        it = lay(ASPHALT, at);
        if sky_engine() {
            // Traffic has ground its stones down a little.
            it.colour = mix(materials[ASPHALT].colour, it.colour, 0.48);
            it.bump *= 0.66;
        }
        // The sun bleaches it with the years, but not everywhere.
        let mottled = select(0.35, 0.10, sky_engine());
        let old = smoothstep(0.42, 0.62, 0.75 * age + mottled * (fine - 0.5) + 0.12);
        it.colour *= mix(vec3f(1.0), materials[BLEACHED].colour / materials[ASPHALT].colour, old);
        var fatigue = age;
        if sky_engine() {
            // A charcoal binder is exposed where the road is new. It wears
            // away unevenly, leaving the pale grey faces of the aggregate.
            let exposed = smoothstep(0.02, 0.80, age + 0.16 * (fine - 0.5));
            let binder = mix(vec3f(0.80, 0.80, 0.81), vec3f(1.02, 1.015, 1.00), exposed);
            it.colour *= mix(binder, vec3f(1.0), smoothstep(95.0, 280.0, at.away));
            fatigue = mix(0.34, 1.0, age);
        }
        if detail > 0.0 && open_road > 0.0 {
            let crack = detail * cracks(road, fatigue, max(pixel.x, pixel.y));
            it.colour *= 1.0 - 0.72 * crack;
            it.height -= 0.5 * crack;
        }
    }
    it.colour *= 0.80 + 0.40 * broad;
    if kind == HIGHWAY {
        // It is newer than the other roads.
        it.colour *= vec3f(0.66, 0.66, 0.67);
    }

    // Wheels make it dark and smooth, and oil drips between them.
    var lane = abs(abs(road.across) - 0.5 * road.half);
    if kind == HIGHWAY || road.half > 5.0 {
        let ramp = kind == HIGHWAY && road.half < TWO_WAY;
        var inner = select(0.0, 0.95, kind == HIGHWAY && !ramp);
        var outer = road.half - select(select(0.2, 1.7, kind == HIGHWAY), 0.75, ramp);
        // Of one lane.
        var wide = select(0.5 * (outer - inner), outer, ramp);
        if road.median > 0.0 {
            inner = road.median + 0.32;
            outer = road.half - 0.6;
            wide = (outer - inner) / max(round((outer - inner) / 3.0), 1.0);
        }
        lane = abs(fract((abs(road.across) - inner) / wide) - 0.5) * wide;
    } else if kind == LANE {
        lane = abs(road.across);
    }
    let streaks = 0.45 + 0.75 * patches(vec2f(road.along / 13.0, road.across / 2.6) + 3.0);
    let rolled = exp(-pow((lane - 0.80) / 0.26, 2.0)) * streaks * open_road;
    let oil = exp(-pow(lane / 0.28, 2.0)) * streaks * open_road;
    it.colour *= 1.0 - 0.17 * rolled - 0.13 * oil;
    it.roughness -= 0.13 * rolled + 0.06 * oil;
    it.bump *= 1.0 - 0.25 * rolled;

    if sky_engine() && !blocks && at.away < 110.0 {
        // Rubber collects in the wheel paths. Exposed aggregate catches
        // light on its edges, while dust settles in its hollows.
        let close = 1.0 - smoothstep(65.0, 110.0, at.away);
        let tracks = patches(vec2f(road.across * 5.2, road.along * 0.21) + 17.2);
        let polished = clamp(rolled * (0.62 + tracks) + 0.28 * oil, 0.0, 1.0);
        let grit = (it.height - 0.5) * (1.0 - smoothstep(0.012, 0.075, pixel.x));
        let stains = (fine - 0.5) * 0.10 + (broad - 0.5) * 0.12;
        it.colour *= 1.0 + close * (stains + 0.30 * grit - 0.20 * polished);
        it.bump *= 1.0 + close * (0.25 - 0.35 * polished);
        // Break up the rolled strip with finer grains from the pit-lane
        // scan. Filter in both ground directions as the view gets shallower.
        let near = 1.0 - smoothstep(0.018, 0.10, max(pixel.x, pixel.y));
        if near > 0.0 {
            let scan = materials[FRESH];
            let scale = 0.48 * scan.scans.y;
            let uv = p / scale;
            let layer = u32(scan.scans.x);
            let chip = textureSampleGrad(scan_colours, scan_sampler, uv, layer, at.dx.xz / scale, at.dy.xz / scale);
            let normal = textureSampleGrad(scan_normals, scan_sampler, uv, layer, at.dx.xz / scale, at.dy.xz / scale);
            let speckle = clamp(chip.g / scan.colour.g - 1.0, -0.55, 0.78);
            let relief = near * (1.0 - 0.48 * polished);
            it.colour *= 1.0 + relief * (0.10 * speckle + 0.06 * (chip.a - 0.5));
            it.bump += 0.30 * vec3f(normal.x - 0.5, 0.0, 0.5 - normal.y) * relief;
        }
        it.roughness = clamp(it.roughness + close * (0.15 * grit - 0.06 * polished), 0.59, 1.0);
        // Damp depressions in the worn verge. Broken up by the gravel
        // scan, with the driest road left free of standing water.
        let low = (1.0 - smoothstep(0.28, 1.05, inside)) * smoothstep(0.1, 0.36, inside);
        let damp = low * close * smoothstep(0.42, 0.8, age)
            * smoothstep(0.46, 0.74, fine * 0.8 + 0.2 * (1.0 - it.height));
        it.roughness = mix(it.roughness, 0.16, damp);
        it.colour *= 1.0 - damp * 0.53;
        it.bump *= 1.0 - damp * 0.85;
    }

    if paved {
        // A gutter of concrete runs along the kerb.
        let gutter = smoothstep(0.35, 0.31, inside);
        if gutter > 0.0 {
            var channel = lay(CONCRETE, at);
            channel.colour *= 0.50 + 0.25 * fine;
            it = blended(it, channel, gutter);
        }
    }

    var mended = 0.0;
    if detail > 0.0 && !blocks {
        let patch_ = repair(road);
        if patch_.x < 0.09 {
            mended = detail * smoothstep(0.012, -0.012, patch_.x);
            // Patches fade with the years, too.
            var fresh = lay(FRESH, at);
            fresh.colour *= mix(select(0.85, 1.55, sky_engine()), 2.2, patch_.w * patch_.w) * (0.85 + 0.3 * fine);
            it = blended(it, fresh, mended);
            let seam = detail * stripe(patch_.x, 0.014, max(pixel.x, pixel.y)) * (0.3 + 0.7 * fine);
            it.colour = mix(it.colour, vec3f(0.022), 0.60 * seam);
            it.roughness = mix(it.roughness, 0.55, seam);
            let way = road.ahead * patch_.y + right * patch_.z;
            it.bump += 0.30 * seam * vec3f(way.x, 0.0, way.y);
        }
    }

    if sky_engine() && detail > 0.0 && !blocks && kind != LANE {
        let left = traces(road, max(pixel.x, pixel.y));
        let tar = detail * left.y * (1.0 - mended);
        it.colour = mix(it.colour, vec3f(0.024, 0.023, 0.022), 0.72 * tar);
        it.roughness = mix(it.roughness, 0.50, tar);
        let rubber = detail * left.x;
        it.colour *= 1.0 - 0.58 * rubber;
        it.roughness -= 0.10 * rubber;
        if left.z < 0.24 && open_road > 0.0 {
            // An iron cover, with a ring of concrete that holds its frame.
            let size = max(pixel.x, pixel.y);
            let ring = detail * smoothstep(0.17 + size, 0.17, left.z);
            it.colour = mix(it.colour, vec3f(0.255, 0.240, 0.215) * (0.75 + 0.5 * fine), 0.75 * ring);
            let covered = detail * smoothstep(0.5 * size, -0.5 * size, left.z);
            let studs = 0.75 + 0.5 * stripes(left.w, 0.030, 0.060, max(pixel.x, 0.02));
            it.colour = mix(it.colour, vec3f(0.060, 0.052, 0.046) * studs * (0.8 + 0.4 * fine), covered);
            it.colour *= 1.0 - 0.75 * detail * stripe(left.z, 0.016, size);
            it.roughness = mix(it.roughness, 0.46, covered);
            it.bump *= 1.0 - 0.7 * covered;
            mended = max(mended, ring);
        }
    }

    // Paint wears off where wheels roll and where the road is old, and whoever
    // mends a road does not paint it again.
    let lines = markings(road, pixel);
    var paint = lines.x + lines.y;
    if paint > 0.0 {
        let colour = mix(vec3f(0.84, 0.83, 0.80), vec3f(0.60, 0.385, 0.070), lines.y / paint);
        let left = smoothstep(0.22, 0.50, 0.40 * it.height + 0.55 * fine + 0.75 * (1.0 - age) - 0.16 * rolled);
        paint *= mix(0.80, left, detail) * (1.0 - 0.95 * mended);
        if sky_engine() {
            let chipped = 1.0 - smoothstep(0.19, 0.43, it.height + 0.24 * (fine - 0.5));
            let dust = 0.05 + 0.18 * age + 0.12 * (fine - 0.5);
            paint *= (1.0 - dust) * (1.0 - (0.3 + 0.7 * age) * chipped * (1.0 - smoothstep(0.02, 0.12, pixel.x)));
        }
        it.colour = mix(it.colour, colour * (0.80 + 0.25 * broad), paint);
        it.roughness = mix(it.roughness, 0.62, paint);
        it.bump *= 1.0 - 0.35 * paint;
    }

    if detail > 0.0 && !blocks {
        let hole = pothole(road, age * (1.0 - mended));
        if hole.x > 0.0 || any(hole.yz != vec2f(0.0)) {
            var base = lay(BROKEN, at);
            base.colour *= 1.0 - 0.35 * hole.x;
            it = blended(it, base, detail * smoothstep(0.05, 0.35, hole.x));
            let fall = road.ahead * hole.y + right * hole.z;
            it.bump += 0.75 * detail * vec3f(fall.x, 0.0, fall.y);
            if hole.w > 0.0 {
                let wet = detail * smoothstep(0.55, 0.72, hole.x + 0.15 * (fine - 0.5));
                it.colour = mix(it.colour, vec3f(0.030, 0.026, 0.019), wet);
                it.roughness = mix(it.roughness, 0.06, wet);
                it.bump *= 1.0 - wet;
            }
        }
    }

    // Whatever lies on the road gathers at its edges and between the wheels.
    let rim = 1.0 - smoothstep(0.0, select(1.5, 0.9, paved), inside);
    let calm = 1.0 - 0.75 * rolled;
    let spot = Spot(p, at.dx.xz, at.dy.xz);
    let near = detail * (1.0 - smoothstep(60.0, 130.0, at.away));
    let usual = select(select(select(1.0, 0.5, kind == MAIN), 0.5, paved), 0.35, kind == HIGHWAY || blocks);
    // In Play the traffic has swept it from the lanes.
    let swept = sky_engine() && kind != LANE;
    let loose = clamp((0.85 * rim + select(0.55, 0.0, swept) * age * broad - 0.05) * calm, 0.0, 1.0)
        * usual * select(1.0, 0.75, swept);
    if near > 0.0 && loose > 0.04 {
        // Half as large as on a beach.
        let stones = scattered(materials[PEBBLES].scans.x, 1.05, spot);
        let level = mix(0.93, 0.50, loose) - 0.10 * (fine - 0.5);
        let shown = near * smoothstep(level, level + 0.05, stones.height);
        // They sit in their own small shadows.
        it.colour *= 1.0 - 0.40 * near * smoothstep(level - 0.10, level, stones.height);
        it.colour = mix(it.colour, stones.colour * 1.15, shown);
        it.bump = mix(it.bump, vec3f(stones.lean.x, 0.0, -stones.lean.y), shown);
        it.roughness = mix(it.roughness, 0.85, shown);
        it.height = mix(it.height, 1.0, shown);
    }
    // Dry leaves fall from the trees beside it.
    let fallen = at.cover * rim * calm * usual * f32(kind == LANE || kind == MAIN);
    if near > 0.0 && fallen > 0.1 {
        let leaves = scattered(materials[LITTER].scans.x, 0.9, spot);
        let level = mix(0.985, 0.82, clamp(fallen, 0.0, 1.0));
        let shown = near * smoothstep(level, level + 0.04, leaves.height + 0.08 * (fine - 0.5));
        let dry = vec3f(0.16, 0.085, 0.032) * (0.6 + 0.8 * fine);
        it.colour = mix(it.colour, mix(leaves.colour, dry, 0.7), 0.95 * shown);
        it.bump = mix(it.bump, vec3f(leaves.lean.x, 0.0, -leaves.lean.y), shown);
    }
    // Rain washes earth onto the edges.
    let earth = rim * rim * (0.25 + 0.75 * age) * fine * usual;
    it.colour = mix(it.colour, materials[SOIL].colour * 1.35, 0.65 * earth);

    // Near the beach the wind drives sand across.
    let above = at.world.y - frame.sea;
    let beach = 1.0 - smoothstep(3.0, 9.0, above + (broad - 0.5) * 5.0);
    if beach > 0.0 && (road.flags & BRIDGE) == 0u {
        let drift = patches(vec2f(road.along / 6.0, road.across / 1.3) + 31.0) * 0.55
            + patches(vec2f(road.along / 1.6, road.across / 0.45) + 3.0) * 0.45;
        let covered = beach * (0.30 + 0.85 * rim) + 0.85 * (drift - 0.5) - 0.22 * rolled;
        let sand = lay(SAND, at);
        let t = beach * smoothstep(-0.16, 0.16, covered - 0.42 + 0.45 * (sand.height - it.height));
        it = blended(it, sand, t);
        // Even where no sand lies, its dust makes the road paler.
        it.colour = mix(it.colour, sand.colour, 0.22 * beach * (1.0 - t));
    }
    if frame.weather.z > 0.0 && (road.flags & TUNNEL) == 0u {
        // Water gathers first on the quieter parts between tyre tracks.
        let film = frame.weather.z * (0.65 + 0.35 * smoothstep(0.28, 0.68, broad + 0.1 * calm));
        it.colour *= 1.0 - 0.42 * film;
        it.roughness = mix(it.roughness, 0.08, film);
        it.bump *= 1.0 - 0.65 * film;
    }
    return it;
}

// The stones of a kerb, each of them 60 cm long: pale concrete that tyres and rain have
// darkened. They were painted black and white by turns once. `paint` says how much of that may be
// left, and it depends on the street.
fn kerb_stone(along: f32, pixel: f32, paint: f32, fine: f32, salt: u32) -> vec3f {
    const LONG = 0.6;
    let far = smoothstep(0.15, 0.6, pixel);
    let own = mix(dice(vec2i(i32(floor(along / LONG)), 61), salt), vec4f(0.5), far);
    var colour = vec3f(0.350, 0.338, 0.312) * (0.66 + 0.46 * own.x) * (0.66 + 0.58 * fine);
    let street = dice(vec2i(3, 67), salt).x;
    let least = mix(0.95, 0.38, paint * street);
    let flakes = 0.85 * smoothstep(least, least + 0.14, fine + 0.30 * (own.y - 0.5));
    let white = stripes(along, LONG, 2.0 * LONG, pixel);
    colour = mix(colour, mix(vec3f(0.050), vec3f(0.61, 0.60, 0.56), white), flakes);
    return colour * (1.0 - 0.72 * stripe(along - round(along / LONG) * LONG, 0.006, pixel));
}

// What lies beside a road, and how much of the ground it covers.
// A path between houses: concrete that was poured slab by slab, paving blocks
// between two rows of stones, or earth that feet and wheels keep free of grass.
fn path_surface(at: Place, road: RoadPlace) -> Covering {
    let p = at.world.xz;
    let pixel = max(max(length(at.dx.xz), length(at.dy.xz)), 0.003);
    let broad = patches(p / 3.1 + 5.3) * 0.6 + patches(p / 0.93 + 9.1) * 0.4;
    let fine = patches(p / 0.45 + 2.9) * 0.6 + patches(p / 0.13 + 7.7) * 0.4;
    let inside = -road.edge;
    let rim = 1.0 - smoothstep(0.02, 0.42, inside + 0.25 * (fine - 0.5));
    if (road.flags & BARE_EARTH) != 0u {
        let grass = lay(GRASS, at);
        var soil = lay(SOIL, at);
        soil.colour *= 1.15 + 0.25 * broad;
        soil = blended(soil, lay(SCREE, at), smoothstep(0.55, 0.75, broad + 0.2 * (fine - 0.5)));
        let off = abs(road.across) / max(road.half, 0.1);
        return blended(grass, soil, smoothstep(1.02, 0.55, off + 0.55 * (broad - 0.5) + 0.35 * (fine - 0.5)));
    }
    // All paths beside a street were made by the same people.
    let luck = dice(vec2i(i32(road.wear * 4096.0), 5), 211u);
    var it: Covering;
    if (road.flags & BLOCKS) != 0u {
        let right = right_of(road.ahead);
        let axes = mat2x2f(vec2f(road.ahead.x, right.x), vec2f(road.ahead.y, right.y));
        let laid = turned(Spot(vec2f(road.along, road.across), axes * at.dx.xz, axes * at.dy.xz));
        let one = herringbone(laid, 0.105);
        it = trodden_bricks(one, select(cast_in_grey(one.it.colour), one.it.colour, luck.x < 0.45), laid, at, pixel);
        it.colour *= 0.80 + 0.36 * broad;
        let border = smoothstep(0.11 + 0.5 * pixel, 0.11 - 0.5 * pixel, inside);
        if border > 0.0 {
            let stones = bricks_in_rows(vec2f(road.along, inside), vec2f(0.40, 0.11), pixel);
            it = blended(it, tinted(at, vec3f(0.215, 0.209, 0.194) * (0.75 + 0.5 * stones.luck.x), stones.joint), border);
        }
    } else {
        const LONG = 3.2;
        let number = floor(road.along / LONG);
        let own = dice(vec2i(i32(number), 7), road.way);
        it = lay(CONCRETE, at);
        it.colour *= (0.42 + 0.34 * broad) * (0.88 + 0.24 * own.x);
        // A joint after each slab, and cracks where the ground gave way.
        let joint = stripe(road.along - (round(road.along / LONG)) * LONG, 0.006, pixel);
        let crack = max(joint, cracks(road, 0.5 + 0.5 * road.wear, pixel));
        it.colour *= 1.0 - 0.70 * crack;
        it.height -= 0.4 * crack;
    }
    // Wheels keep the middle clean. Dirt and moss gather at its edges.
    let used = exp(-pow(road.across / 0.42, 2.0));
    it.colour *= 1.0 - 0.10 * used * broad;
    let moss = mix(materials[SOIL].colour * 1.1, materials[MOSSY].colour * 0.9, smoothstep(0.35, 0.70, broad));
    it.colour = mix(it.colour, moss, clamp(rim * (0.35 + 0.9 * fine * (0.4 + road.wear)), 0.0, 0.85));
    return it;
}

struct Roadside {
    it: Covering,
    share: f32,
}

// `back` is how far a pavement reaches from the edge of the asphalt.
fn roadside(at: Place, road: RoadPlace, back: f32) -> Roadside {
    let p = at.world.xz;
    let kind = road.flags & 3u;
    if (road.flags & PATH) != 0u {
        // Only a little earth where its edge crumbles.
        let ragged = 0.30 * (patches(p / 0.7 + 2.9) - 0.5) + 0.16 * (patches(p / 0.19 + 7.7) - 0.5);
        return Roadside(lay(SOIL, at), 1.0 - smoothstep(0.02, 0.24, road.edge + ragged));
    }
    let broad = patches(p / 7.0 + 1.3);
    let fine = patches(p / 1.1 + 2.9) * 0.6 + patches(p / 0.31 + 7.7) * 0.4;
    let pavement = pavement_of(road.flags);
    if pavement != UNPAVED {
        let pixel = max(length(at.dx.xz), length(at.dy.xz));
        let damage = damage_of(road);
        let out = right_of(road.ahead) * sign(road.across);
        let axes = mat2x2f(vec2f(road.ahead.x, out.x), vec2f(road.ahead.y, out.y));
        let spot = Spot(vec2f(road.along, road.edge), axes * at.dx.xz, axes * at.dy.xz);
        var paved = walkway(at, pavement, spot, damage, road.way);
        let kerb = smoothstep(0.17 + 0.5 * pixel, 0.17 - 0.5 * pixel, road.edge);
        let painted = f32(pavement == BLOCK_PAVED || damage > 0.0);
        paved.colour = mix(paved.colour, kerb_stone(road.along, pixel, painted, fine, road.way), kerb);
        return Roadside(paved, 1.0 - smoothstep(back, back + 0.40, road.edge + 0.35 * (fine - 0.5)));
    }
    // Gravel and earth, with grass that grows into it.
    var ground = lay(SOIL, at);
    let gravel = lay(SCREE, at);
    let t = smoothstep(-0.2, 0.2, broad - 0.35 + 0.6 * (gravel.height - ground.height));
    ground = blended(ground, gravel, t);
    let above = at.world.y - frame.sea;
    let beach = 1.0 - smoothstep(3.0, 9.0, above);
    if beach > 0.0 {
        ground = blended(ground, lay(SAND, at), 0.85 * beach);
    }
    var wide = 1.25;
    if kind == HIGHWAY {
        wide = 1.9;
    } else if kind == LANE {
        wide = 0.7;
    }
    let reach = road.edge + 1.1 * (fine - 0.5) + 0.9 * (broad - 0.5);
    return Roadside(ground, 1.0 - smoothstep(0.55 * wide, 1.35 * wide, reach));
}
