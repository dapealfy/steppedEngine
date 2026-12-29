// Finds the roads near a place. Expects `pieces` and `road_tiles` to be bound.
// Matches `Network::at` in network.rs.

// Side of the squares that roads are sorted into, and the circle that joins the
// edges of two roads. They match network.rs.
const ROAD_TILE = 8.0;
const CORNER = 6.0;
const NO_WAY = 0xffffffffu;
// Roads whose heights differ by more than this pass above each other.
const STOREY = 2.5;
// A highway with less than this on either side of its middle is a ramp: two
// lanes that lead one way. Matches road.rs.
const TWO_WAY = 6.0;

struct RoadPlace {
    // Metres to the edge of the asphalt, negative on it. Corners are round
    // where roads meet.
    edge: f32,
    // The same without the paths between houses, for lines on the road.
    kerb: f32,
    // On the road that has the say here: how far along, how far to the right of
    // its middle, and half its width.
    along: f32,
    across: f32,
    half: f32,
    ahead: vec2f,
    grade: f32,
    wear: f32,
    flags: u32,
    way: u32,
    marks: u32,
    // How far from the edge the line beside the lanes is painted.
    verge: f32,
    // Half the width of the planted strip in its middle.
    median: f32,
}

// How far from the edge of a piece's road the line beside its lanes is painted.
fn verge_of(piece: Piece) -> f32 {
    if (piece.flags & 3u) != HIGHWAY {
        return 0.28;
    }
    return select(1.7, 0.75, piece.half < TWO_WAY);
}

// The radius of the round corner where two roads meet, from half the width of the
// narrower one.
fn corner(half: f32) -> f32 {
    return CORNER * clamp(half / 3.6, 0.2, 1.0);
}

// Joins two edges with a round corner of a radius, if the roads meet at an angle.
// `angle` is the sine between them.
fn rounded(a: f32, b: f32, angle: f32, widest: f32) -> f32 {
    let radius = widest * smoothstep(0.35, 0.75, abs(angle));
    if radius < 0.01 {
        return min(a, b);
    }
    return max(radius, min(a, b)) - length(max(vec2f(radius - a, radius - b), vec2f(0.0)));
}

// The edge of two roads that meet, with a round corner between them.
fn cornered(one: Piece, two: Piece, at_one: f32, at_two: f32, edges: vec2f) -> f32 {
    let a = station(one, at_one).zw;
    let b = station(two, at_two).zw;
    let radius = corner(min(half_at(one, at_one), half_at(two, at_two)));
    return rounded(edges.x, edges.y, a.x * b.y - a.y * b.x, radius);
}

// `skip` are the flags of pieces that do not count.
fn roads_at(p: vec2f, skip: u32) -> RoadPlace {
    return roads_within(p, skip, vec2f(-1e9, 1e9));
}

// The same, for someone at a height: roads that pass above or below do not count.
fn roads_at_level(p: vec2f, skip: u32, height: f32) -> RoadPlace {
    return roads_within(p, skip, height + vec2f(-STOREY, STOREY));
}

fn roads_within(p: vec2f, skip: u32, heights: vec2f) -> RoadPlace {
    var result = RoadPlace(1e3, 1e3, 0.0, 0.0, 0.0, vec2f(1.0, 0.0), 0.0, 0.0, 0u, NO_WAY, 0u, 0.0, 0.0);
    let across = i32(round(2.0 * frame.half_size / ROAD_TILE));
    let cell = vec2i(floor((p + frame.half_size) / ROAD_TILE));
    if any(cell < vec2i(0)) || any(cell >= vec2i(across)) {
        return result;
    }
    let entry = road_tiles[cell.y * across + cell.x];
    let count = entry >> 24u;
    if count == 0u {
        return result;
    }
    let first = entry & 0xffffffu;
    var nearest = 1e3;
    // The closest path between houses, with the piece and the place on it.
    var path = 1e3;
    var on_path = vec2f(0.0);
    // The two closest roads that pass the place, with the piece and the place on
    // it. Only they have a corner here: the end of a road has none.
    var edges = vec2f(1e3);
    var ways = vec2u(NO_WAY);
    var spots = array<vec2f, 2>();
    // Of all roads that cover the place, the one that matters most has the say.
    var best = 1e6;
    var leader = 0u;
    var here_on_leader = vec2f(0.0);
    for (var i = 0u; i < count; i++) {
        let index = road_tiles[first + i];
        let piece = pieces[index];
        if (piece.flags & skip) != 0u {
            continue;
        }
        let here = reach_of(piece, p, vec2u(FIRST, LAST));
        if here.w == 0.0 {
            continue;
        }
        let height = crown(piece, here.y);
        if height < heights.x || height > heights.y {
            continue;
        }
        let spot = vec2f(f32(index), here.y);
        if (piece.flags & PATH) != 0u {
            if here.x < path {
                path = here.x;
                // The end of a path has no corners.
                on_path = select(vec2f(-1.0, 0.0), spot, here.w < 1.5);
            }
        } else {
            nearest = min(nearest, here.x);
        }
        if here.w > 1.5 || (piece.flags & PATH) != 0u {
            // Beyond its end, or a path.
        } else if piece.way == ways.x {
            if here.x < edges.x {
                edges.x = here.x;
                spots[0] = spot;
            }
        } else if here.x < edges.x {
            edges = vec2f(here.x, edges.x);
            ways = vec2u(piece.way, ways.x);
            spots[1] = spots[0];
            spots[0] = spot;
        } else if here.x < edges.y {
            edges.y = here.x;
            ways.y = piece.way;
            spots[1] = spot;
        }
        let rank = f32(3u - (piece.flags & 3u)) * 100.0 + piece.half;
        let order = select(here.x, here.x * 0.001 - 1000.0 - rank, here.x < 0.0);
        if order < best {
            best = order;
            leader = index;
            here_on_leader = here.yz;
        }
    }
    if min(nearest, path) > 900.0 {
        return result;
    }
    result.kerb = nearest;
    result.verge = verge_of(pieces[select(u32(spots[0].x), leader, edges.x > 900.0)]);
    if edges.y < CORNER {
        let one = pieces[u32(spots[0].x)];
        let two = pieces[u32(spots[1].x)];
        result.verge = mix(result.verge, verge_of(two), 0.5 * (1.0 - smoothstep(0.0, 2.5, edges.y - edges.x)));
        result.kerb = min(nearest, cornered(one, two, spots[0].y, spots[1].y, edges));
    }
    result.edge = min(result.kerb, path);
    if edges.x < CORNER && path < CORNER && on_path.x >= 0.0 {
        let one = pieces[u32(spots[0].x)];
        let two = pieces[u32(on_path.x)];
        result.edge = min(result.edge, cornered(one, two, spots[0].y, on_path.y, vec2f(edges.x, path)));
    }
    let piece = pieces[leader];
    result.along = piece.before + here_on_leader.x;
    result.across = here_on_leader.y;
    result.half = half_at(piece, here_on_leader.x);
    result.ahead = station(piece, here_on_leader.x).zw;
    result.grade = grade_at(piece, here_on_leader.x);
    result.wear = piece.wear;
    result.flags = piece.flags;
    result.way = piece.way;
    result.marks = piece.marks;
    result.median = piece.median;
    return result;
}

// How many metres a place is outside the closest road together with what belongs
// to it, such as a pavement, then the same for bridges, and how high the closest
// bridge is. `back` is how far pavements reach from the edge of the asphalt there.
fn room_beside_roads(p: vec2f, back: f32) -> vec3f {
    var room = vec3f(1e3);
    let across = i32(round(2.0 * frame.half_size / ROAD_TILE));
    let cell = vec2i(floor((p + frame.half_size) / ROAD_TILE));
    if any(cell < vec2i(0)) || any(cell >= vec2i(across)) {
        return room;
    }
    let entry = road_tiles[cell.y * across + cell.x];
    let count = entry >> 24u;
    let first = entry & 0xffffffu;
    for (var i = 0u; i < count; i++) {
        let piece = pieces[road_tiles[first + i]];
        // Plants grow above tunnels as anywhere else.
        if (piece.flags & TUNNEL) != 0u {
            continue;
        }
        let here = reach_of(piece, p, vec2u(FIRST, LAST));
        var beside = select(0.1, back + 0.25, pavement_of(piece.flags) != UNPAVED);
        if (piece.flags & RIVER) != 0u {
            // Plants grow right up to the water.
            beside = -0.3;
        }
        if (piece.flags & BRIDGE) != 0u {
            if here.w != 0.0 && here.x < room.y {
                room.y = here.x;
                room.z = crown(piece, here.y);
            }
        } else {
            room.x = min(room.x, here.x - beside);
        }
    }
    return room;
}

// The closest road, bridge or river, within a few metres.
struct Beside {
    // How far outside of it a place lies, and which way it is from there.
    room: f32,
    toward: vec2f,
    // How high its surface is.
    height: f32,
    river: bool,
}

fn beside_road(p: vec2f) -> Beside {
    var result = Beside(1e3, vec2f(1.0, 0.0), 1e6, false);
    let across = i32(round(2.0 * frame.half_size / ROAD_TILE));
    let cell = vec2i(floor((p + frame.half_size) / ROAD_TILE));
    if any(cell < vec2i(0)) || any(cell >= vec2i(across)) {
        return result;
    }
    let entry = road_tiles[cell.y * across + cell.x];
    let count = entry >> 24u;
    let first = entry & 0xffffffu;
    for (var i = 0u; i < count; i++) {
        let piece = pieces[road_tiles[first + i]];
        if (piece.flags & TUNNEL) != 0u {
            continue;
        }
        let here = reach_of(piece, p, vec2u(FIRST, LAST));
        if here.w == 0.0 || here.x >= result.room {
            continue;
        }
        let on = station(piece, here.y).xy - p;
        result = Beside(here.x, on / max(length(on), 1e-3), crown(piece, here.y), (piece.flags & RIVER) != 0u);
    }
    return result;
}

// From the crown of a tunnel's road to the top of its roof, how far beyond its
// edges its walls stand, and how far before and after it the ground steps up
// from the road to the ground above. Matches structures.rs.
const TUNNEL_TOP = 6.0;
const TUNNEL_WALL = 0.6;
const TUNNEL_MOUTH = 4.0;
// How far below the crown of the road the ground is still cut away. The road
// falls towards its edges, by some fifteen centimetres, and earth that lay
// between there and the crown used to come through it. The deck is thicker.
const TUNNEL_FLOOR = 0.4;

// Whether a place lies inside a tunnel, from its road up to the top of its roof.
// The ground has a hole there, which only matters at its mouths: there it steps
// up from the road before them to the ground above, and the deck of the tunnel
// covers the road.
fn in_tunnel(p: vec3f) -> bool {
    let across = i32(round(2.0 * frame.half_size / ROAD_TILE));
    let cell = vec2i(floor((p.xz + frame.half_size) / ROAD_TILE));
    if any(cell < vec2i(0)) || any(cell >= vec2i(across)) {
        return false;
    }
    let entry = road_tiles[cell.y * across + cell.x];
    let count = entry >> 24u;
    let first = entry & 0xffffffu;
    for (var i = 0u; i < count; i++) {
        let piece = pieces[road_tiles[first + i]];
        if (piece.flags & TUNNEL) == 0u {
            continue;
        }
        let at = locate(piece, p.xz);
        if at.x < -TUNNEL_MOUTH || at.x > piece.length + TUNNEL_MOUTH {
            continue;
        }
        let along = clamp(at.x, 0.0, piece.length);
        let road = crown(piece, along);
        if abs(at.y) < half_at(piece, along) + TUNNEL_WALL && p.y > road - TUNNEL_FLOOR && p.y < road + TUNNEL_TOP {
            return true;
        }
    }
    return false;
}
