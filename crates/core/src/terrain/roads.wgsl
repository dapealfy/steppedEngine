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
@group(0) @binding(5) var<storage, read> falls: array<Fall>;

// Side of those squares. Matches network.rs.
const TILE = 32.0;
// So many metres beyond the edge the ground is as level as the road. It takes
// more than one sample, or the edge of the road would bend.
const VERGE = 1.7;
// So many metres of the deck of a bridge lie on the ground. Matches structures.rs.
const DECK = 3.0;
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

// How low and how high the ground may be next to a river: below the water it
// is a rounded bed, and its banks rise just above the water.
fn river_bounds(piece: Piece, here: vec4f, p: vec2f) -> vec2f {
    let surface = crown(piece, here.y);
    let depth = piece.wear;
    // Beyond its ends it has no banks: it flows into the sea, a lake or over a lip.
    let along = locate(piece, p).x;
    if along < 0.0 || along > piece.length {
        return vec2f(-1e9, select(1e9, surface - 0.05, here.x < 0.0));
    }
    if here.x < 0.0 {
        let middle = 1.0 - abs(here.z) / piece.half;
        let bed = surface - depth * sqrt(clamp(middle, 0.0, 1.0)) - 0.05;
        return vec2f(-1e9, bed);
    }
    let bank = here.x;
    // Low banks keep it in. Further out the ground can do as it likes.
    let least = select(-1e9, surface + 0.3 - 0.5 * max(bank - 1.5, 0.0), bank < 4.0);
    return vec2f(least, surface + 0.25 + 0.7 * bank + 0.03 * bank * bank);
}

// How far the ground lies below a road that goes on as a bridge, so many metres
// before the bridge begins. It sinks slowly at first, while the deck covers it
// already, or the smooth ground would rise out of the road in front of the drop.
fn below_deck(before: f32) -> f32 {
    let covered = clamp(DECK - before, 0.0, DECK);
    return 0.06 * covered * covered + 1.3 * max(-before, 0.0);
}

// The cliff of a waterfall, the gorge below it and the pool at its foot. It only
// ever takes ground away, so a cliff that is there already stays as it is.
fn waterfalls(p: vec2f, ground: f32) -> f32 {
    var height = ground;
    for (var i = 0u; i < arrayLength(&falls); i++) {
        let fall = falls[i];
        if fall.height <= 0.0 {
            continue;
        }
        let offset = p - fall.lip;
        let reach = fall.reach + 2.5 * fall.pool + 0.5 * fall.height + 20.0;
        if dot(offset, offset) > reach * reach {
            continue;
        }
        let right = right_of(fall.ahead);
        let along = dot(offset, fall.ahead);
        let side = abs(dot(offset, right));
        let lip = 0.5 * fall.width;
        let bottom = fall.top - fall.height;
        let uneven = (fract(sin(dot(floor(p / 3.0), vec2f(12.9, 78.2)) + f32(fall.seed)) * 43758.5) - 0.5) * 0.6;
        var most = 1e9;
        if along < 0.0 {
            // Behind the lip the water runs in a channel.
            let channel = fall.top - 0.6 * (1.0 - smoothstep(lip - 1.0, lip + 1.0, side));
            most = channel + max(-along - 30.0, 0.0) * 2.0;
        } else {
            // The gorge widens from the lip to the pool, and its walls are steep.
            let pool = pool_middle(fall);
            let wide = mix(lip + 1.0, fall.pool, smoothstep(0.0, fall.reach + 0.3 * fall.pool, along));
            let wall = max(side - wide, 0.0);
            let into_pool = distance(p, pool) / fall.pool;
            let depth = min(0.22 * fall.height, 6.0) + 1.0;
            let bowl = bottom - depth * (1.0 - smoothstep(0.0, 1.0, into_pool));
            // Below the pool the water runs on in a channel.
            let beyond = along - (fall.reach + 1.45 * fall.pool);
            let outflow = bottom - 0.5 + max(beyond, 0.0) * 0.12;
            let floor = min(bowl, select(bottom, outflow, beyond > 0.0));
            most = floor + uneven + wall * 2.4 + 0.08 * wall * wall;
        }
        height = min(height, most);
    }
    return height;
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
    let ceiling = waterfalls(p, 1e9);
    let shaped = min(natural, ceiling);
    if count == 0u {
        textureStore(result, at, vec4f(shaped, 0.0, 0.0, 0.0));
        return;
    }

    // Which roads there are, and where each of them is closest. A bridge has no
    // say in how high the ground is, but the road does just before it. Nor has
    // a tunnel, and the ground above it stays as it is: the road before its
    // mouth ends there in a step, which the portal hides.
    const ENDS = vec2u(FIRST | AFTER_BRIDGE, LAST | BEFORE_BRIDGE);
    const MOST = 6u;
    var near = array<Nearest, MOST>();
    var known = 0u;
    for (var i = 0u; i < count; i++) {
        let piece = pieces[tiles[first + i]];
        if (piece.flags & (BRIDGE | RIVER | TUNNEL)) != 0u {
            continue;
        }
        let here = reach_of(piece, p, ENDS);
        if here.w == 0.0 {
            continue;
        }
        let height = crown(piece, here.y) - camber(min(abs(here.z), half_at(piece, here.y)));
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
        if (piece.flags & TUNNEL) != 0u {
            continue;
        }
        let bridge = (piece.flags & BRIDGE) != 0u;
        let here = reach_of(piece, p, select(ENDS, vec2u(FIRST, LAST), bridge));
        if here.w == 0.0 {
            continue;
        }
        if (piece.flags & RIVER) != 0u {
            let bounds = river_bounds(piece, here, p);
            if bounds.x > low {
                low = bounds.x;
                from_low = max(here.x, 0.0);
            }
            if bounds.y < high {
                high = bounds.y;
                from_high = max(here.x, 0.0);
            }
            continue;
        }
        var height = crown(piece, here.y) - camber(min(abs(here.z), half_at(piece, here.y)));
        let away = max(here.x - flat, 0.0);
        // Slopes begin gently and get steeper, then flare out towards the top.
        let gentle = away * away / (away + 3.0);
        // How far it is to the ends of the piece where a bridge meets the ground.
        let along = locate(piece, p).x;
        let ends = vec2f(along, piece.length - along);
        let meets = (vec2u(piece.flags) & vec2u(AFTER_BRIDGE, BEFORE_BRIDGE)) != vec2u(0u);
        let next = min(select(1e6, ends.x, meets.x), select(1e6, ends.y, meets.y));
        if bridge {
            // Nothing may stick out of the road, or touch the beams below it.
            let most = height - min(below_deck(-next), 1.25) + 1.5 * away;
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
        // Behind the last ground before a bridge it falls away, below the deck.
        let beside = select(here.x, abs(here.z) - half_at(piece, here.y), next < 0.0);
        let aside = max(beside - flat, 0.0);
        let sunk = below_deck(next);
        let least = height - sunk - aside * aside / (aside + 3.0) * (0.55 + 0.02 * aside);
        let most = height - select(sunk, 0.0, next < 0.0) + gentle * (0.95 + 0.03 * away);
        if least > low {
            low = least;
            from_low = aside;
        }
        if most < high {
            high = most;
            from_high = away;
        }
    }
    var height = shaped;
    if low > high {
        // Two roads close together, one far above the other.
        height = mix(high, low, from_high / max(from_low + from_high, 1e-3));
    } else {
        // The tops and the feet of slopes are round.
        let soft = 1.2 * min(from_low + 0.02, from_high + 0.02) / (2.0 + min(from_low, from_high));
        height = -smooth_min(-shaped, -low, soft);
        height = clamp(smooth_min(height, high, soft), low, high);
    }
    // Embankments of high roads above a gorge must not fill the plunge
    // pool back in. Keep the carriageway and its level verge intact.
    if ceiling < height {
        height = mix(height, ceiling, smoothstep(0.0, 6.0, from_low));
    }
    textureStore(result, at, vec4f(height, 0.0, 0.0, 0.0));
}
