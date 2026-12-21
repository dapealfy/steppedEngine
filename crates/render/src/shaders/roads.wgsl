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

// White paint, from 0 to 1. `pixel` is its size along the road and across.
fn markings(road: RoadPlace, pixel: vec2f) -> f32 {
    let kind = road.flags & 3u;
    if kind == LANE {
        return 0.0;
    }
    let mark = road_marks[road.marks + u32(max(road.along, 0.0))];
    let t = road.across;
    var white = 0.0;
    if kind == HIGHWAY && road.half < TWO_WAY {
        white = stripe(road.edge + road.verge, 0.075, pixel.y)
            + stripe(t, 0.06, pixel.y) * stripes(road.along, 5.0, 13.0, pixel.x);
    } else if kind == HIGHWAY {
        let outer = road.half - 1.7;
        let inner = 0.95;
        white = stripe(road.edge + road.verge, 0.075, pixel.y) + stripe(abs(t) - inner, 0.075, pixel.y)
            + stripe(abs(t) - 0.5 * (inner + outer), 0.06, pixel.y)
                * stripes(road.along, 5.0, 13.0, pixel.x);
    } else {
        if kind == MAIN {
            white = stripe(road.edge + 0.28, 0.055, pixel.y);
        }
        // Wide streets have two lanes each way, and a double line between them.
        let wide = road.half > 5.0;
        let offset = select(t, abs(t) - 0.12, wide);
        let middle = stripe(offset, 0.055, pixel.y);
        if (mark & SOLID) != 0u || (wide && (mark & DASHED) != 0u) {
            white += middle;
        } else if (mark & DASHED) != 0u {
            white += middle * stripes(road.along, 3.0, 8.0, pixel.x);
        }
        if wide && (mark & (DASHED | SOLID)) != 0u {
            white += stripe(abs(t) - 0.5 * road.half, 0.05, pixel.y)
                * stripes(road.along, 3.0, 8.0, pixel.x);
        }
    }
    let inside = smoothstep(-0.30, -0.42, road.edge);
    if (mark & ZEBRA) != 0u {
        white = max(white, inside * stripes(t + 100.25, 0.5, 1.0, pixel.y));
    }
    // Traffic keeps left, so it stops on the left side of the road.
    let waiting = stripe(fract(road.along) - 0.5, 0.17, pixel.x) * inside;
    if (mark & STOP) != 0u && t < -0.1 {
        white = max(white, waiting);
    }
    if (mark & STOP_BACK) != 0u && t > 0.1 {
        white = max(white, waiting);
    }
    return min(white, 1.0);
}

// Where the road was cut open and filled in again: how far outside such a patch
// a place lies, which way its border is (along and across), and how old it is.
fn repair(road: RoadPlace) -> vec4f {
    let at = vec2f(road.along, road.across);
    let wobble = (patches(at * 3.1 + 5.0) - 0.5) * 0.09;
    var best = vec4f(1e3, 0.0, 0.0, 0.0);
    // Single holes that were squared off, and long trenches for pipes.
    for (var i = 0u; i < 2u; i++) {
        let long = select(7.0, 61.0, i == 1u);
        let cell = floor(at.x / long);
        let luck = dice(vec2i(i32(cell), 3 + i32(i)), road.way);
        let odds = select(0.12 + 0.55 * road.wear, 0.10 + 0.35 * road.wear, i == 1u);
        if luck.x > odds {
            continue;
        }
        let more = dice(vec2i(i32(cell), 17 + i32(i)), road.way);
        let room = max(road.half - 0.8, 0.2);
        var middle = vec2f((cell + 0.4 + 0.2 * luck.y) * long, (2.0 * luck.z - 1.0) * room);
        var size = vec2f(mix(0.35, 2.4, more.x * more.x), mix(0.3, 1.25, more.y));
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

    // Old asphalt is pale and cracked, but not everywhere.
    var it = lay(ASPHALT, at);
    let old = smoothstep(0.42, 0.62, 0.75 * age + 0.35 * (fine - 0.5) + 0.12);
    if old > 0.01 {
        it = blended(it, lay(CRACKED, at), old);
    }
    it.colour *= 0.80 + 0.40 * broad;
    if kind == HIGHWAY {
        // It is newer than the other roads.
        it.colour *= vec3f(0.62, 0.59, 0.57);
    }

    // Wheels make it dark and smooth, and oil drips between them.
    var lane = abs(abs(road.across) - 0.5 * road.half);
    if kind == HIGHWAY || road.half > 5.0 {
        let ramp = kind == HIGHWAY && road.half < TWO_WAY;
        let inner = select(0.0, 0.95, kind == HIGHWAY && !ramp);
        let outer = road.half - select(select(0.2, 1.7, kind == HIGHWAY), 0.75, ramp);
        // Of one lane.
        let wide = select(0.5 * (outer - inner), outer, ramp);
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

    if kind == STREET {
        // A gutter of concrete runs along the kerb.
        let gutter = smoothstep(0.35, 0.31, inside);
        if gutter > 0.0 {
            var channel = lay(CONCRETE, at);
            channel.colour *= 0.50 + 0.25 * fine;
            it = blended(it, channel, gutter);
        }
    }

    var mended = 0.0;
    if detail > 0.0 {
        let patch_ = repair(road);
        if patch_.x < 0.09 {
            mended = detail * smoothstep(0.012, -0.012, patch_.x);
            // Patches fade with the years, too.
            var fresh = lay(FRESH, at);
            fresh.colour *= mix(0.85, 2.2, patch_.w * patch_.w) * (0.85 + 0.3 * fine);
            it = blended(it, fresh, mended);
            let seam = detail * stripe(patch_.x, 0.03, max(pixel.x, pixel.y)) * (0.4 + 0.6 * fine);
            it.colour = mix(it.colour, vec3f(0.016), 0.85 * seam);
            it.roughness = mix(it.roughness, 0.55, seam);
            let way = road.ahead * patch_.y + right * patch_.z;
            it.bump += 0.30 * seam * vec3f(way.x, 0.0, way.y);
        }
    }

    // Paint wears off where wheels roll and where the road is old, and whoever
    // mends a road does not paint it again.
    var white = markings(road, pixel);
    if white > 0.0 {
        let left = smoothstep(0.22, 0.50, 0.40 * it.height + 0.55 * fine + 0.75 * (1.0 - age) - 0.16 * rolled);
        white *= mix(0.80, left, detail) * (1.0 - 0.95 * mended);
        it.colour = mix(it.colour, vec3f(0.66, 0.65, 0.61) * (0.80 + 0.25 * broad), white);
        it.roughness = mix(it.roughness, 0.62, white);
        it.bump *= 1.0 - 0.35 * white;
    }

    if detail > 0.0 {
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
    let rim = 1.0 - smoothstep(0.0, select(1.5, 0.9, kind == STREET), inside);
    let calm = 1.0 - 0.75 * rolled;
    let spot = Spot(p, at.dx.xz, at.dy.xz);
    let near = detail * (1.0 - smoothstep(60.0, 130.0, at.away));
    let usual = select(select(1.0, 0.5, kind == MAIN), 0.35, kind == HIGHWAY);
    let loose = clamp((0.85 * rim + 0.55 * age * broad - 0.05) * calm, 0.0, 1.0) * usual;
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
    return it;
}

// Kerbs in towns are painted black and white by turns.
fn kerb_paint(along: f32, pixel: f32, age: f32, fine: f32) -> vec3f {
    let white = stripes(along, 0.6, 1.2, pixel);
    let chipped = 0.25 * smoothstep(0.45, 0.7, fine + 0.3 * (age - 0.5));
    return mix(vec3f(0.045), vec3f(0.60, 0.59, 0.55), mix(white, 0.4, chipped));
}

// What lies beside a road, and how much of the ground it covers.
struct Roadside {
    it: Covering,
    share: f32,
}

fn roadside(at: Place, road: RoadPlace) -> Roadside {
    let p = at.world.xz;
    let kind = road.flags & 3u;
    let broad = patches(p / 7.0 + 1.3);
    let fine = patches(p / 1.1 + 2.9) * 0.6 + patches(p / 0.31 + 7.7) * 0.4;
    if kind == STREET {
        let pixel = max(length(at.dx.xz), length(at.dy.xz));
        var paved = lay(PAVING, at);
        paved.colour *= 0.75 + 0.4 * broad;
        let kerb = smoothstep(0.17 + 0.5 * pixel, 0.17 - 0.5 * pixel, road.edge);
        paved.colour = mix(paved.colour, kerb_paint(road.along, pixel, road.wear, fine), kerb);
        return Roadside(paved, 1.0 - smoothstep(1.75, 2.15, road.edge + 0.35 * (fine - 0.5)));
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
