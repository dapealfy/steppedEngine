// Waves that cars, boats and people make in water. Whatever dips into it pushes water
// aside, and gravity makes waves of that. A Fourier transform takes them apart
// into single waves, each of which moves on at its own speed, long ones faster
// than short ones, and puts them together again ("eWave", Tessendorf 2014). That
// alone makes rings around a splash, and a wake behind everything that swims.
// Matches ripples.rs. Expects noise.wgsl and wake.wgsl before it.

// Cells along each side of a window: eight to the power of three. The window
// lies on water that repeats, so nothing has to be moved when it follows the
// player: cells that leave it on one side come back on the other.
const SIDE = 512u;
const TURN = 6.28318531;
const GRAVITY = 9.81;
// Surface tension over density.
const TENSION = 7.4e-5;

// Something in the water, seen from above: a box whose lower side may lean.
struct Body {
    middle: vec2f,
    // Along its length.
    way: vec2f,
    // Half its length and width.
    half: vec2f,
    // How much deeper it gets with every metre along its length and to its right.
    lean: vec2f,
    // How deep it reaches in its middle, and anywhere.
    depth: f32,
    most: f32,
    // Metres from its side to where it has all of its depth.
    edge: f32,
    // Metres a second through the water.
    speed: f32,
    // How white it beats the water where it is.
    churns: f32,
    pad: f32,
    pad2: f32,
    pad3: f32,
}

struct Now {
    // The middle of the window, and which way the water flows, in metres a second.
    middle: vec2f,
    current: vec2f,
    // Metres.
    cell: f32,
    bed: f32,
    // Since the frame before.
    seconds: f32,
    count: u32,
    // Around all bodies, now and before.
    low: vec2f,
    high: vec2f,
    // Around all that is white behind hulls.
    white_low: vec2f,
    white_high: vec2f,
    // 1 if there was water here in the frame before, 0 if all of it is new.
    known: f32,
    // How fast the window moves, in metres a second.
    flees: f32,
    // How many marks there are.
    marks: u32,
    // Water can't stand steeper than this: it breaks. Crests are white from where they are as
    // steep as the second.
    steepest: f32,
    whitens: f32,
    // How many times stronger gravity is than it should be.
    pull: f32,
    // How easily the water gets white.
    froth: f32,
    // Seconds that this water has been moving, for what goes on in it.
    clock: f32,
    // As they were in the frame before, and as they are.
    bodies: array<array<Body, 2>, 24>,
    // Where hulls have gone: see wake.wgsl.
    tracks: array<Mark, 64>,
    // What has just fallen into the water: where, how wide it is, and how deep the hollow
    // is that it makes, in metres.
    drops: array<vec4f, 48>,
}

@group(0) @binding(0) var<uniform> now: Now;
// For every cell how high the water stands above its place at rest, counting what
// lies in it as water, and the potential of its velocity.
@group(0) @binding(1) var<storage, read_write> still: array<vec2f>;
// The same on its way through the transform.
@group(0) @binding(2) var<storage, read_write> field: array<vec2f>;
// What the frame before showed: height, slopes and foam.
@group(0) @binding(3) var shown: texture_2d<f32>;
@group(0) @binding(4) var repeating: sampler;
@group(0) @binding(5) var made: texture_storage_2d<rgba16float, write>;

// Two lines at a time.
var<workgroup> lines: array<vec4f, SIDE>;

// Two complex numbers, each multiplied by a third one.
fn times(a: vec4f, by: vec2f) -> vec4f {
    return a * by.x + vec4f(-a.y, a.x, -a.w, a.z) * by.y;
}

fn times_i(a: vec4f) -> vec4f {
    return vec4f(-a.y, a.x, -a.w, a.z);
}

// Digits to the base of eight, reversed.
fn reversed(n: u32) -> u32 {
    return ((n & 7u) << 6u) | (n & 56u) | (n >> 6u);
}

// The transform of eight numbers.
fn eight(v: ptr<function, array<vec4f, 8>>) {
    const HALF = 0.70710678;
    let a = (*v)[0] + (*v)[4];
    let b = (*v)[0] - (*v)[4];
    let c = (*v)[2] + (*v)[6];
    let d = times_i((*v)[2] - (*v)[6]);
    let e = (*v)[1] + (*v)[5];
    let f = (*v)[1] - (*v)[5];
    let g = (*v)[3] + (*v)[7];
    let h = times_i((*v)[3] - (*v)[7]);
    let one = f + h;
    let three = f - h;
    let turned = array<vec4f, 4>(
        e + g,
        (one + times_i(one)) * HALF,
        times_i(e - g),
        (times_i(three) - three) * HALF,
    );
    let whole = array<vec4f, 4>(a + c, b + d, a - c, b - d);
    for (var i = 0; i < 4; i++) {
        (*v)[i] = whole[i] + turned[i];
        (*v)[i + 4] = whole[i] - turned[i];
    }
}

// Lines of places become lines of waves, in reversed order.
fn apart(hand: u32) {
    var step = SIDE / 8u;
    for (var round = 0; round < 3; round++) {
        workgroupBarrier();
        let k = hand % step;
        let first = hand / step * step * 8u + k;
        var v: array<vec4f, 8>;
        for (var j = 0u; j < 8u; j++) {
            v[j] = lines[first + j * step];
        }
        eight(&v);
        let angle = TURN * f32(k) / f32(8u * step);
        for (var j = 0u; j < 8u; j++) {
            lines[first + j * step] = times(v[j], vec2f(cos(angle * f32(j)), sin(angle * f32(j))));
        }
        step /= 8u;
    }
    workgroupBarrier();
}

// Lines of waves in reversed order become lines of places.
fn together(hand: u32) {
    var step = 1u;
    for (var round = 0; round < 3; round++) {
        workgroupBarrier();
        let k = hand % step;
        let first = hand / step * step * 8u + k;
        let angle = TURN * f32(k) / f32(8u * step);
        var v: array<vec4f, 8>;
        for (var j = 0u; j < 8u; j++) {
            v[j] = times(lines[first + j * step], vec2f(cos(angle * f32(j)), sin(angle * f32(j))));
        }
        eight(&v);
        for (var j = 0u; j < 8u; j++) {
            lines[first + j * step] = v[j];
        }
        step *= 8u;
    }
    workgroupBarrier();
}

@compute @workgroup_size(64)
fn rows_apart(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) hand: u32) {
    let row = group.x * SIDE;
    let other = row + SIDE * SIDE / 2u;
    for (var i = hand; i < SIDE; i += 64u) {
        // With both parts of a number in each other's place, the way back is the
        // same as the way there.
        lines[i] = vec4f(still[row + i].yx, still[other + i].yx);
    }
    apart(hand);
    for (var i = hand; i < SIDE; i += 64u) {
        field[row + i] = lines[i].xy;
        field[other + i] = lines[i].zw;
    }
}

// A wave after the time that has passed. `against` is the one that runs the other
// way: together they tell the height from the potential.
fn moved_on(wave: vec2f, against: vec2f, cell: vec2u) -> vec2f {
    if any(cell == vec2u(SIDE / 2u)) {
        return vec2f(0.0);
    }
    let count = select(vec2i(cell), vec2i(cell) - i32(SIDE), cell > vec2u(SIDE / 2u));
    let k = vec2f(count) * TURN / (now.cell * f32(SIDE));
    let long = length(k);
    let mirrored = vec2f(against.x, -against.y);
    let height = 0.5 * (wave + mirrored);
    let half = 0.5 * (wave - mirrored);
    let potential = vec2f(half.y, -half.x);
    if long == 0.0 {
        return 0.98 * height;
    }
    let pull = GRAVITY * now.pull + TENSION * long * long;
    let speed = sqrt(pull * long * tanh(min(long * now.bed, 20.0)));
    let angle = speed * now.seconds;
    let c = cos(angle);
    let s = sin(angle);
    let higher = height * c + potential * (speed / pull * s);
    let faster = potential * c - height * (pull / speed * s);
    // Short waves die down first. The shortest that fit on the grid do at once.
    let share = long * now.cell / (0.5 * TURN);
    let fades = exp(-now.seconds * (0.05 + 6.0e-4 * long * long + 10.0 * pow(share, 8.0)));
    // The current carries all of them along.
    let drift = -dot(k, now.current) * now.seconds;
    let both = (higher + vec2f(-faster.y, faster.x)) * fades;
    let turn = vec2f(cos(drift), sin(drift));
    return vec2f(both.x * turn.x - both.y * turn.y, both.x * turn.y + both.y * turn.x);
}

@compute @workgroup_size(64)
fn columns(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) hand: u32) {
    let to_the_east = group.x;
    let to_the_west = (SIDE - group.x) % SIDE;
    let one = reversed(to_the_east);
    let two = reversed(to_the_west);
    for (var i = hand; i < SIDE; i += 64u) {
        lines[i] = vec4f(field[i * SIDE + one], field[i * SIDE + two]);
    }
    apart(hand);
    var later: array<vec4f, 8>;
    for (var i = 0u; i < 8u; i++) {
        let at = hand + i * 64u;
        let south = reversed(at);
        let here = lines[at];
        let there = lines[reversed((SIDE - south) % SIDE)];
        later[i] = vec4f(
            moved_on(here.yx, there.wz, vec2u(to_the_east, south)),
            moved_on(here.wz, there.yx, vec2u(to_the_west, south)),
        );
    }
    workgroupBarrier();
    for (var i = 0u; i < 8u; i++) {
        lines[hand + i * 64u] = later[i];
    }
    together(hand);
    for (var i = hand; i < SIDE; i += 64u) {
        field[i * SIDE + one] = lines[i].xy;
        if two != one {
            field[i * SIDE + two] = lines[i].zw;
        }
    }
}

// Where a cell lies in the world.
fn place_of(cell: vec2u) -> vec2f {
    let wide = now.cell * f32(SIDE);
    let p = (vec2f(cell) + 0.5) * now.cell;
    return p + wide * round((now.middle - p) / wide);
}

// How deep a body reaches at a place.
fn dipped(body: Body, p: vec2f) -> f32 {
    let off = p - body.middle;
    let own = vec2f(dot(off, body.way), dot(off, vec2f(-body.way.y, body.way.x)));
    let rim = smoothstep(vec2f(0.0), vec2f(body.edge), body.half - abs(own));
    return rim.x * rim.y * clamp(body.depth + dot(body.lean, own), 0.0, body.most);
}

fn near_a_body(p: vec2f) -> bool {
    return now.count > 0u && all(p > now.low) && all(p < now.high);
}

// Waves run out of the window, and never come back on its other side.
fn kept(p: vec2f) -> f32 {
    let rim = 0.5 - abs(p - now.middle) / (now.cell * f32(SIDE));
    let inside = smoothstep(0.0, 0.10, min(rim.x, rim.y));
    // It has to go before a fast window has passed it.
    return 1.0 - (1.0 - inside) * min((8.0 + 1.6 * now.flees) * now.seconds, 1.0);
}

fn arrived(line: vec2f, cell: vec2u) -> vec2f {
    let p = place_of(cell);
    var here = line / f32(SIDE * SIDE);
    if near_a_body(p) {
        for (var i = 0u; i < now.count; i++) {
            // Where the water came from that is here now, the body was deeper or not.
            here.x += dipped(now.bodies[i][1], p) - dipped(now.bodies[i][0], p - now.current * now.seconds);
        }
    }
    return clamp(here, vec2f(-2.0, -30.0), vec2f(2.0, 30.0)) * kept(p);
}

@compute @workgroup_size(64)
fn rows_together(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) hand: u32) {
    let row = group.x * SIDE;
    let other = row + SIDE * SIDE / 2u;
    for (var i = hand; i < SIDE; i += 64u) {
        lines[i] = vec4f(field[row + i], field[other + i]);
    }
    together(hand);
    for (var i = hand; i < SIDE; i += 64u) {
        field[row + i] = arrived(lines[i].xy, vec2u(i, group.x));
        field[other + i] = arrived(lines[i].zw, vec2u(i, group.x + SIDE / 2u));
    }
}

// Drops that fall into the water: each leaves a hollow with a rim around it, which hold the
// same amount of water.
@compute @workgroup_size(16, 16)
fn drip(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_id) hand: vec3u) {
    let drop = now.drops[group.x];
    let cell = vec2i(floor(drop.xy / now.cell)) - 7 + vec2i(hand.xy);
    let r = distance((vec2f(cell) + 0.5) * now.cell, drop.xy) / drop.z;
    let at = vec2u((cell % i32(SIDE) + i32(SIDE)) % i32(SIDE));
    field[at.y * SIDE + at.x].x -= drop.w * (1.0 - r * r) * exp(-r * r);
}

fn height_at(cell: vec2i) -> f32 {
    let at = vec2u(cell + i32(SIDE)) % SIDE;
    return field[at.y * SIDE + at.x].x;
}

// What the water shows of it.
@compute @workgroup_size(8, 8)
fn show(@builtin(global_invocation_id) id: vec3u) {
    let cell = vec2i(id.xy);
    let here = field[id.y * SIDE + id.x];
    let near = vec4f(
        height_at(cell + vec2i(1, 0)), height_at(cell - vec2i(1, 0)),
        height_at(cell + vec2i(0, 1)), height_at(cell - vec2i(0, 1)),
    );
    let far = vec4f(
        height_at(cell + vec2i(2, 0)), height_at(cell - vec2i(2, 0)),
        height_at(cell + vec2i(0, 2)), height_at(cell - vec2i(0, 2)),
    );
    var slope = (8.0 * (near.xz - near.yw) - (far.xz - far.yw)) / (12.0 * now.cell);

    // Water can't stand steeper than this: it breaks.
    let steep = length(slope);
    let falls = smoothstep(0.4, 1.0, steep / now.steepest) * min(15.0 * now.seconds, 1.0);
    let calmed = vec2f(mix(here.x, 0.25 * dot(near, vec4f(1.0)), falls), here.y * (1.0 - 0.3 * falls));
    still[id.y * SIDE + id.x] = calmed;

    // Foam floats along with the current, spreads, and dissolves.
    let p = place_of(id.xy);
    let wide = now.cell * f32(SIDE);
    let from_where = (p - now.current * now.seconds) / wide;
    let texel = 1.0 / f32(SIDE);
    var around = 0.0;
    for (var i = 0; i < 4; i++) {
        let corner = vec2f(f32(i & 1), f32(i >> 1)) * 2.0 - 1.0;
        around += 0.25 * textureSampleLevel(shown, repeating, from_where + corner * texel, 0.0).w;
    }
    let middle = textureSampleLevel(shown, repeating, from_where, 0.0).w;
    var foam = now.known * mix(middle, around, min(4.0 * now.seconds, 1.0)) * exp(-now.seconds / 1.9);
    foam += 2.2 * now.froth * smoothstep(now.whitens, 2.0 * now.whitens, steep) * smoothstep(-0.03, 0.05, calmed.x) * now.seconds;
    var deep = 0.0;
    if near_a_body(p) {
        for (var i = 0u; i < now.count; i++) {
            let body = now.bodies[i][1];
            let is = dipped(body, p);
            let was = dipped(now.bodies[i][0], p);
            deep += is;
            // Where it has just been, the water rushes in and churns.
            foam += 1.1 * now.froth * max(was - is, 0.0) * smoothstep(0.8, 4.5, body.speed)
                + 1.7 * body.churns * min(is / 0.02, 1.0) * now.seconds;
        }
    }
    var high = calmed.x;
    if now.marks > 1u && all(p > now.white_low) && all(p < now.white_high) {
        let track = trailed(p);
        foam = max(foam, track.x);
        slope += track.yz;
        high += track.w;
    }
    textureStore(made, id.xy, vec4f(high - deep, slope, clamp(foam, 0.0, 1.0) * kept(p)));
}

// Halves the picture, for water that is further away.

@group(0) @binding(6) var finer: texture_2d<f32>;
@group(0) @binding(7) var coarser: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn halve(@builtin(global_invocation_id) id: vec3u) {
    var sum = vec4f(0.0);
    for (var i = 0u; i < 4u; i++) {
        sum += textureLoad(finer, id.xy * 2u + vec2u(i & 1u, i >> 1u), 0);
    }
    textureStore(coarser, id.xy, 0.25 * sum);
}
