// Wind waves. A spectrum like that of the real sea says how high the waves of
// every length and direction are. Each frame moves them on to the present, and a
// Fourier transform adds them all up, for three squares of water that repeat:
// one for swell, one for wind waves and one for ripples ("Simulating Ocean
// Water", Tessendorf 2001). Matches waves.rs.

const SIDE = 256u;
const TURN = 6.28318531;
// Surface tension over density, which makes ripples faster.
const TENSION = 7.4e-5;

struct Now {
    // How wide each square is, in metres.
    sizes: vec4f,
    // Seconds, counted anew after `period`. Every wave fits into that time.
    time: f32,
    period: f32,
    // How far the crests are drawn together, from 0 for round waves to 1.
    pull: f32,
    pad: f32,
}

@group(0) @binding(0) var<uniform> now: Now;
// For each wave its height and phase, and those of the one that runs against it.
@group(0) @binding(1) var<storage, read> spectrum: array<vec4f>;
// Eight fields for every place, two in each complex number: how far the water
// moves to the east and to the south; its height, and the change of the first
// along the south; its slopes; and the changes of both movements along
// themselves.
@group(0) @binding(2) var<storage, read_write> fields: array<array<vec4f, 2>>;
@group(0) @binding(3) var moved: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(4) var leaning: texture_storage_2d_array<rgba16float, write>;

var<workgroup> one: array<vec4f, SIDE>;
var<workgroup> two: array<vec4f, SIDE>;

// Two complex numbers, each multiplied by a third one.
fn times(a: vec4f, by: vec2f) -> vec4f {
    return a * by.x + vec4f(-a.y, a.x, -a.w, a.z) * by.y;
}

fn times_i(a: vec4f) -> vec4f {
    return vec4f(-a.y, a.x, -a.w, a.z);
}

// The transform finds its input in this order: digits to the base of four, reversed.
fn reversed(n: u32) -> u32 {
    return ((n & 3u) << 6u) | ((n & 12u) << 2u) | ((n >> 2u) & 12u) | (n >> 6u);
}

// Turns a line of waves into a line of places. Each of the 64 hands takes four
// numbers in every one of the four rounds.
fn transform(hand: u32) {
    var apart = 1u;
    for (var round = 0; round < 4; round++) {
        workgroupBarrier();
        let k = hand % apart;
        let first = hand / apart * apart * 4u + k;
        let angle = TURN * f32(k) / f32(4u * apart);
        let w = vec2f(cos(angle), sin(angle));
        let w2 = vec2f(w.x * w.x - w.y * w.y, 2.0 * w.x * w.y);
        let w3 = vec2f(w.x * w2.x - w.y * w2.y, w.x * w2.y + w.y * w2.x);
        let at = vec4u(first, first + apart, first + 2u * apart, first + 3u * apart);
        {
            let a = one[at.x];
            let b = times(one[at.y], w);
            let c = times(one[at.z], w2);
            let d = times(one[at.w], w3);
            one[at.x] = a + b + c + d;
            one[at.y] = a - c + times_i(b - d);
            one[at.z] = a - b + c - d;
            one[at.w] = a - c - times_i(b - d);
        }
        {
            let a = two[at.x];
            let b = times(two[at.y], w);
            let c = times(two[at.z], w2);
            let d = times(two[at.w], w3);
            two[at.x] = a + b + c + d;
            two[at.y] = a - c + times_i(b - d);
            two[at.z] = a - b + c - d;
            two[at.w] = a - c - times_i(b - d);
        }
        apart *= 4u;
    }
    workgroupBarrier();
}

// A wave at this moment, with everything that follows from it.
fn raised(cell: vec2u, square: u32) -> array<vec4f, 2> {
    let start = spectrum[(square * SIDE + cell.y) * SIDE + cell.x];
    let count = select(vec2i(cell), vec2i(cell) - i32(SIDE), cell >= vec2u(SIDE / 2u));
    let k = vec2f(count) * TURN / now.sizes[square];
    let long = max(length(k), 1e-5);
    // Long waves are faster than short ones. Each runs through a whole number of
    // times until the clock starts anew.
    let base = TURN / now.period;
    let speed = round(sqrt(9.81 * long + TENSION * long * long * long) / base) * base;
    let angle = speed * now.time;
    let c = cos(angle);
    let s = sin(angle);
    let h = vec2f(start.x * c + start.y * s, start.y * c - start.x * s)
        + vec2f(start.z * c - start.w * s, start.w * c + start.z * s);
    let ih = vec2f(-h.y, h.x);
    let way = k / long;
    let along = -k.x * way.x * h;
    let aside = -k.y * way.y * h;
    let twist = -k.x * way.y * h;
    // The second field of each pair is multiplied by i.
    return array<vec4f, 2>(
        vec4f(way.x * ih + way.y * vec2f(-ih.y, ih.x), h + vec2f(-twist.y, twist.x)),
        vec4f(k.x * ih + k.y * vec2f(-ih.y, ih.x), along + vec2f(-aside.y, aside.x)),
    );
}

@compute @workgroup_size(64)
fn rows(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) hand: u32) {
    for (var i = hand; i < SIDE; i += 64u) {
        let wave = raised(vec2u(reversed(i), group.x), group.y);
        one[i] = wave[0];
        two[i] = wave[1];
    }
    transform(hand);
    let row = (group.y * SIDE + group.x) * SIDE;
    for (var i = hand; i < SIDE; i += 64u) {
        fields[row + i] = array<vec4f, 2>(one[i], two[i]);
    }
}

@compute @workgroup_size(64)
fn columns(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) hand: u32) {
    let column = group.y * SIDE * SIDE + group.x;
    for (var i = hand; i < SIDE; i += 64u) {
        let field = fields[column + reversed(i) * SIDE];
        one[i] = field[0];
        two[i] = field[1];
    }
    transform(hand);
    for (var i = hand; i < SIDE; i += 64u) {
        let at = vec2u(group.x, i);
        let a = one[i];
        let b = two[i];
        // How much the surface is drawn out along the east and the south. Where
        // that goes towards zero, a crest gets so sharp that it breaks.
        let drawn = 1.0 + now.pull * b.zw;
        let twist = now.pull * a.w;
        let area = drawn.x * drawn.y - twist * twist;
        let lean = b.xy / max(drawn, vec2f(0.35));
        textureStore(moved, at, group.y, vec4f(now.pull * a.x, a.z, now.pull * a.y, area));
        // The mean of the squares tells how rough the water is where slopes blur
        // into one another.
        textureStore(leaning, at, group.y, vec4f(lean, dot(lean, lean), clamp(1.0 - area, 0.0, 1.0)));
    }
}

// Halves the slopes, for water that is further away.

@group(0) @binding(5) var finer: texture_2d_array<f32>;
@group(0) @binding(6) var coarser: texture_storage_2d_array<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn halve(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= textureDimensions(coarser)) {
        return;
    }
    let at = id.xy * 2u;
    var sum = vec4f(0.0);
    for (var i = 0u; i < 4u; i++) {
        sum += textureLoad(finer, at + vec2u(i & 1u, i >> 1u), id.z, 0);
    }
    textureStore(coarser, id.xy, id.z, 0.25 * sum);
}
