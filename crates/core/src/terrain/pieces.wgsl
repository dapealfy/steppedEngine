// Roads as shaders see them: pieces of circles and straight lines. Matches
// network.rs and course.rs.

struct Piece {
    start: vec2f,
    // Which way it leads at its start.
    ahead: vec2f,
    // One divided by its radius. Positive bends go to the right.
    bend: f32,
    length: f32,
    // Metres from the beginning of the road to its start.
    before: f32,
    // Half the width of the road at its start.
    half: f32,
    // At its start and at its end.
    heights: vec2f,
    grades: vec2f,
    way: u32,
    // Bits 0-1: kind. 2: first piece of its road. 3: last one. 4: on a bridge.
    // 5 and 6: a bridge and the ground meet at its start or at its end. 7: water.
    // 8-9: its pavement. 10: made of paving blocks. 11: somebody looks after its
    // pavement. 12: a path between houses. 13: a path of nothing but earth.
    // 14: in a tunnel. 15: all of its lanes lead one way.
    flags: u32,
    // Where the marks of its road begin.
    marks: u32,
    wear: f32,
    // How much half its width grows with every metre.
    widen: f32,
    // Half the width of the planted strip in its middle.
    median: f32,
}

const HIGHWAY = 0u;
const MAIN = 1u;
const STREET = 2u;
const LANE = 3u;

const FIRST = 4u;
const LAST = 8u;
const BRIDGE = 16u;
const AFTER_BRIDGE = 32u;
const BEFORE_BRIDGE = 64u;
// Water, not a road. Its heights are those of the water, and `wear` its depth.
const RIVER = 128u;
const BLOCKS = 1024u;
const CARED = 2048u;
const PATH = 4096u;
const BARE_EARTH = 8192u;
// The ground above it stays as it is. Matches network.rs.
const TUNNEL = 16384u;
const ONE_WAY = 32768u;

// What people walk on beside a road. Matches `Pavement` in road.rs.
const UNPAVED = 0u;
const BRICK_PAVED = 1u;
const BLOCK_PAVED = 2u;
const ORNATE = 3u;

fn pavement_of(flags: u32) -> u32 {
    return (flags >> 8u) & 3u;
}

// A waterfall. Matches `PackedFall` in network.rs.
struct Fall {
    lip: vec2f,
    // Which way the water leaves the lip.
    ahead: vec2f,
    // Height of the water at the lip, and how far it falls.
    top: f32,
    height: f32,
    width: f32,
    flow: f32,
    turbulence: f32,
    // The radius of the pool at its foot.
    pool: f32,
    // How far from the lip the water lands.
    reach: f32,
    seed: u32,
}

fn pool_middle(fall: Fall) -> vec2f {
    return fall.lip + fall.ahead * (fall.reach + 0.45 * fall.pool);
}

fn right_of(ahead: vec2f) -> vec2f {
    return vec2f(-ahead.y, ahead.x);
}

// How far along a piece a place lies, and how far to the right of its middle.
fn locate(piece: Piece, place: vec2f) -> vec2f {
    let offset = place - piece.start;
    let forward = dot(offset, piece.ahead);
    let aside = dot(offset, right_of(piece.ahead));
    let seen = vec2f(forward * piece.bend, 1.0 - aside * piece.bend);
    let across = (2.0 * aside - piece.bend * dot(offset, offset)) / (1.0 + length(seen));
    if abs(piece.bend * piece.length) < 1e-3 {
        return vec2f(forward / seen.y, across);
    }
    return vec2f(atan2(seen.x, seen.y) / piece.bend, across);
}

// The place on a piece so many metres from its start, and the way ahead there.
fn station(piece: Piece, along: f32) -> vec4f {
    let turn = piece.bend * along;
    var moved = vec2f(along, 0.5 * along * turn);
    if abs(turn) > 1e-3 {
        moved = vec2f(sin(turn), 1.0 - cos(turn)) / piece.bend;
    }
    let right = right_of(piece.ahead);
    return vec4f(
        piece.start + piece.ahead * moved.x + right * moved.y,
        piece.ahead * cos(turn) + right * sin(turn),
    );
}

// Height of the middle of the road.
fn crown(piece: Piece, along: f32) -> f32 {
    let t = along / piece.length;
    let rise = (piece.heights.y - piece.heights.x) / piece.length;
    let ends = piece.grades - rise;
    let bow = piece.length * t * (1.0 - t) * (ends.x * (1.0 - t) - ends.y * t);
    return piece.heights.x + rise * along + bow;
}

// Its rise per metre.
fn grade_at(piece: Piece, along: f32) -> f32 {
    let t = clamp(along / piece.length, 0.0, 1.0);
    let rise = (piece.heights.y - piece.heights.x) / piece.length;
    let ends = piece.grades - rise;
    return rise + ends.x * (1.0 - t) * (1.0 - 3.0 * t) + ends.y * t * (3.0 * t - 2.0);
}

// How much lower the road is towards its edges, so that rain runs off.
fn camber(across: f32) -> f32 {
    return 0.02 * (sqrt(across * across + 0.25) - 0.5);
}

// Half the width of a road, so many metres from the start of a piece.
fn half_at(piece: Piece, along: f32) -> f32 {
    return piece.half + piece.widen * clamp(along, 0.0, piece.length);
}

// How far a place lies outside a piece, how far along it, and how far to the
// right. The last number is 0 if the piece has nothing to say about the place,
// because another one of the same road lies closer, and 2 if it lies before the
// beginning of the piece or behind its end. `ends` are the flags that make the
// piece speak for what lies there. Roads have straight ends, but rivers round ones.
// Matches `reach` in network.rs.
fn reach_of(piece: Piece, place: vec2f, ends: vec2u) -> vec4f {
    const SEAM = 0.01;
    let here = locate(piece, place);
    let river = (piece.flags & RIVER) != 0u;
    if here.x >= -SEAM && here.x <= piece.length + SEAM {
        var edge = abs(here.y) - half_at(piece, here.x);
        if !river {
            edge = select(edge, max(edge, -here.x), (piece.flags & ends.x) != 0u);
            edge = select(edge, max(edge, here.x - piece.length), (piece.flags & ends.y) != 0u);
        }
        return vec4f(edge, here, 1.0);
    }
    let end = select(ends.y, ends.x, here.x < 0.0);
    if (piece.flags & end) == 0u {
        return vec4f(1e6, 0.0, 0.0, 0.0);
    }
    let along = clamp(here.x, 0.0, piece.length);
    let on = station(piece, along);
    let offset = place - on.xy;
    let across = dot(offset, right_of(on.zw));
    let half = half_at(piece, along);
    let outside = length(vec2f(dot(offset, on.zw), max(abs(across) - half, 0.0)));
    return vec4f(select(outside, length(offset) - half, river), along, across, 2.0);
}
