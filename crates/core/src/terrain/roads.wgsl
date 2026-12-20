// Cuts roads into the ground and fills it up below them, after all layers.

struct Part {
    unused: vec4u,
    strength: f32,
    // Metres between samples.
    spacing: f32,
    // World position of the first sample, along both axes.
    corner: f32,
    map_step: u32,
    // The part of the terrain that is built: its first sample, and its size.
    origin: vec2i,
    extent: vec2i,
}

@group(0) @binding(0) var<uniform> part: Part;
@group(0) @binding(1) var below: texture_2d<f32>;
@group(0) @binding(2) var result: texture_storage_2d<r32float, write>;
@group(0) @binding(3) var<storage, read> pieces: array<Piece>;
// For every square of the world, where its list of pieces begins and how long
// it is. The lists follow behind.
@group(0) @binding(4) var<storage, read> tiles: array<u32>;

// Side of those squares. Matches network.rs.
const TILE = 32.0;
// So many metres beyond the edge the ground is as level as the road. It takes
// more than one sample, or the edge of the road would bend.
const VERGE = 1.7;
// A road that joins a larger one takes on its surface over so many metres.
const JOINING = 11.0;

// The closest place of one road.
struct Nearest {
    way: u32,
    rank: u32,
    edge: f32,
    height: f32,
}

fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    let h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}

@compute @workgroup_size(8, 8)
fn lay_roads(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    if any(at >= part.extent) {
        return;
    }
    let natural = textureLoad(below, at, 0).r;
    let p = vec2f(at + part.origin) * part.spacing + part.corner;
    let across = i32(round(-2.0 * part.corner / TILE));
    let cell = clamp(vec2i(floor((p - part.corner) / TILE)), vec2i(0), vec2i(across - 1));
    let entry = tiles[cell.y * across + cell.x];
    let first = entry & 0xffffffu;
    let count = entry >> 24u;
    if count == 0u {
        textureStore(result, at, vec4f(natural, 0.0, 0.0, 0.0));
        return;
    }

    // Which roads there are, and where each of them is closest. A bridge has no
    // say in how high the ground is, but the road does just before it.
    const ENDS = vec2u(FIRST | AFTER_BRIDGE, LAST | BEFORE_BRIDGE);
    const MOST = 6u;
    var near = array<Nearest, MOST>();
    var known = 0u;
    for (var i = 0u; i < count; i++) {
        let piece = pieces[tiles[first + i]];
        if (piece.flags & BRIDGE) != 0u {
            continue;
        }
        let here = reach_of(piece, p, ENDS);
        if here.w == 0.0 {
            continue;
        }
        let height = crown(piece, here.y) - camber(min(abs(here.z), piece.half));
        // A wide road of the same kind goes first.
        let rank = (3u - (piece.flags & 3u)) * 1000u + u32(piece.half * 10.0);
        var slot = 0u;
        while slot < known && near[slot].way != piece.way {
            slot++;
        }
        if slot == MOST {
            continue;
        }
        if slot == known {
            known++;
            near[slot] = Nearest(piece.way, rank, here.x, height);
        } else if here.x < near[slot].edge {
            near[slot].edge = here.x;
            near[slot].height = height;
        }
    }

    // Roads that matter less take on the surface of those they meet.
    for (var i = 1u; i < known; i++) {
        for (var j = i; j > 0u; j--) {
            let a = near[j - 1u];
            let b = near[j];
            if b.rank > a.rank || (b.rank == a.rank && b.way < a.way) {
                near[j - 1u] = b;
                near[j] = a;
            }
        }
    }
    for (var i = 1u; i < known; i++) {
        var leader = near[0].height;
        var gap = near[0].edge;
        for (var j = 1u; j < i; j++) {
            if near[j].edge < gap {
                gap = near[j].edge;
                leader = near[j].height;
            }
        }
        let own = smoothstep(0.0, JOINING, gap);
        near[i].height = mix(leader, near[i].height, own);
    }

    // How low and how high the ground may be, next to all of them.
    let flat = VERGE + 0.75 * part.spacing;
    var low = -1e9;
    var high = 1e9;
    var from_low = 0.0;
    var from_high = 0.0;
    for (var i = 0u; i < count; i++) {
        let piece = pieces[tiles[first + i]];
        let here = reach_of(piece, p, ENDS);
        if here.w == 0.0 {
            continue;
        }
        var height = crown(piece, here.y) - camber(min(abs(here.z), piece.half));
        let away = max(here.x - flat, 0.0);
        // Slopes begin gently and get steeper, then flare out towards the top.
        let gentle = away * away / (away + 3.0);
        if (piece.flags & BRIDGE) != 0u {
            // Nothing may stick out of the road.
            let most = height - 0.7 + 1.5 * away;
            if most < high {
                high = most;
                from_high = away;
            }
            continue;
        }
        for (var j = 0u; j < known; j++) {
            if near[j].way == piece.way && here.x <= near[j].edge + 0.02 {
                height = near[j].height;
            }
        }
        // Straight ahead of where a bridge begins, the ground falls away faster.
        let aside = here.z / max(here.x + piece.half, 0.01);
        let front = 1.0 - min(aside * aside, 1.0);
        let least = height - gentle * (0.55 + 0.02 * away) * (1.0 + 1.6 * front);
        let most = height + gentle * (0.95 + 0.03 * away);
        if least > low {
            low = least;
            from_low = away;
        }
        if most < high {
            high = most;
            from_high = away;
        }
    }
    var height = natural;
    if low > high {
        // Two roads close together, one far above the other.
        height = mix(high, low, from_high / max(from_low + from_high, 1e-3));
    } else {
        // The tops and the feet of slopes are round.
        let soft = 1.2 * min(from_low + 0.02, from_high + 0.02) / (2.0 + min(from_low, from_high));
        height = -smooth_min(-natural, -low, soft);
        height = clamp(smooth_min(height, high, soft), low, high);
    }
    textureStore(result, at, vec4f(height, 0.0, 0.0, 0.0));
}
