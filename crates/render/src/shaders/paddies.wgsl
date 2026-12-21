// Rice fields. The land is cut into districts with a track between them, each
// district into strips, and each strip into plots with banks of earth around
// them. Every plot is level, so on a slope they become terraces, and the strips
// follow its contour lines. Nothing of it is stored: every place can work out
// which plot it is in, and how high that is.
//
// Whoever includes this has `heights` with `height_sample`, `surface` with its
// sampler, `field_shares`, which says how far the rules of the rice accept a
// place, and `room_beside_lots`.

struct Plot {
    // Metres to the middle of the closest bank, and which way it lies.
    edge: f32,
    toward: vec2f,
    // Half the width of that bank.
    bank: f32,
    middle: vec2f,
    // Which way its rows run, its length and its width.
    rows: vec2f,
    size: vec2f,
    // Metres across the rows.
    across: f32,
    // How far the rice has got: flooded at 0, lush at a half, golden at 1, and
    // harvested beyond.
    ripe: f32,
    // A random number for its tone.
    tone: f32,
}

// About as wide as a district.
const DISTRICT = 165.0;
// Metres between two rows.
const ROW = 0.27;

fn field_dice(at: vec2i, salt: u32) -> vec4f {
    var a = (bitcast<u32>(at.x) * 0x9e3779b9u) ^ (bitcast<u32>(at.y) * 0x85ebca6bu) ^ (salt * 0xc2b2ae35u);
    a = (a ^ (a >> 15u)) * 0x2c1b3c6du;
    a = (a ^ (a >> 12u)) * 0x297a2d39u;
    a ^= a >> 15u;
    var b = (a ^ 0x5bd1e995u) * 0x9e3779b1u;
    b ^= b >> 14u;
    var c = (b ^ 0x1b873593u) * 0x85ebca77u;
    c ^= c >> 13u;
    var d = (c ^ 0xe6546b64u) * 0xc2b2ae3du;
    d ^= d >> 16u;
    return vec4f(vec4u(a, b, c, d) >> vec4u(8u)) / 16777216.0;
}

fn field_share(p: vec2f) -> f32 {
    return field_shares(p).r;
}

// How the land rises around a place, in metres for each metre to the east and to
// the south, over some sixty metres.
fn lie_of_land(p: vec2f) -> vec2f {
    let uv = (p + frame.half_size + 0.5 * frame.spacing) / (2.0 * frame.half_size + frame.spacing);
    return textureSampleLevel(surface, surface_sampler, uv, log2(64.0 / frame.spacing)).xy;
}

fn plot_at(p: vec2f) -> Plot {
    // Nobody lays out a field with a ruler.
    let bent = p + vec2f(
        sin(p.y / 23.0 + 1.3) + 0.6 * sin(p.y / 9.7 + p.x / 41.0),
        sin(p.x / 27.0) + 0.6 * sin(p.x / 11.3 + p.y / 37.0 + 2.0),
    ) * 1.2;
    let cell = vec2i(floor(bent / DISTRICT));
    var home = cell;
    var site = vec2f(0.0);
    var other = vec2f(1e6);
    var nearest = 1e12;
    var second = 1e12;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let there = cell + vec2i(x, y);
            let middle = (vec2f(there) + 0.5 + (field_dice(there, 1u).xy - 0.5) * 0.76) * DISTRICT;
            let offset = bent - middle;
            let away = dot(offset, offset);
            if away < nearest {
                second = nearest;
                other = site;
                nearest = away;
                site = middle;
                home = there;
            } else if away < second {
                second = away;
                other = middle;
            }
        }
    }
    let to_other = normalize(other - site);
    let border = dot(0.5 * (site + other) - bent, to_other);

    let dice = field_dice(home, 2u);
    // Along the slope, a little askew, or any way at all where there is none.
    let rise = lie_of_land(site);
    let steep = length(rise);
    let askew = (dice.x - 0.5) * 0.35;
    let level = right_of(rise / max(steep, 1e-4));
    let turn = dice.x * 3.14159265;
    let along = level * cos(askew) + right_of(level) * sin(askew);
    let rows = select(vec2f(cos(turn), sin(turn)), along, steep > 0.007);
    let aside = right_of(rows);
    let local = vec2f(dot(bent - site, rows), dot(bent - site, aside));
    // The steeper it is, the narrower the terraces are, so that no step gets too high.
    let wide = clamp(min(mix(12.0, 20.0, dice.y), mix(0.55, 1.05, dice.w) / max(steep, 1e-3)), 4.4, 20.0);
    let strip = floor(local.y / wide);
    let own_strip = field_dice(home * 211 + vec2i(i32(strip), 7), 3u);
    let long = mix(24.0, 56.0, own_strip.x);
    let shifted = local.x + own_strip.y * long;
    let number = floor(shifted / long);
    let size = vec2f(long, wide);
    let at = vec2f(shifted - number * long, local.y - strip * wide);
    let own = field_dice(home * 4099 + vec2i(i32(strip), i32(number)), 4u);

    var plot: Plot;
    let room = min(at, size - at);
    if room.x < room.y {
        plot.edge = room.x;
        plot.toward = rows * sign(at.x - 0.5 * size.x);
    } else {
        plot.edge = room.y;
        plot.toward = aside * sign(at.y - 0.5 * size.y);
    }
    plot.bank = mix(0.28, 0.42, own_strip.z);
    // Between districts runs a track that a cart fits on.
    if border - 0.9 < plot.edge {
        plot.edge = max(border, 0.0);
        plot.toward = to_other;
        plot.bank = 1.25;
    }
    let middle = 0.5 * size - at;
    plot.middle = p + rows * middle.x + aside * middle.y;
    plot.rows = rows;
    plot.size = size;
    plot.across = local.y;
    // Neighbours plant at about the same time, because they share the water.
    plot.ripe = mix(0.02, 1.08, dice.z) + (own.x - 0.5) * 0.22;
    if own.y < 0.05 {
        plot.ripe = 0.03;
    } else if own.y > 0.96 {
        plot.ripe = 1.2;
    }
    plot.tone = own.z;
    return plot;
}

// Fields keep this far away from the edge of a road or a bridge, which run above
// them, and from the water of a river, in metres.
const BESIDE_ROADS = 5.2;

// The plot at a place, but ending where the bank of a road or a river begins.
// Between there and the road its `edge` is negative.
fn field_at(p: vec2f) -> Plot {
    var plot = plot_at(p);
    let near = beside_road(p);
    let left = near.room - BESIDE_ROADS;
    if left < plot.edge {
        plot.edge = left;
        plot.toward = near.toward;
        plot.bank = 0.38;
    }
    return plot;
}

fn land_at(p: vec2f) -> f32 {
    return height_sample(vec2i(round((p + frame.half_size) / frame.spacing)));
}

// By how much the land may rise from one side of a plot to the other, in metres.
// More than that would take a wall instead of a bank.
const MOST_STEP = 1.5;

// Whether somebody farms a plot. It is all of it or nothing, so that fields end
// at a bank.
fn farmed(plot: Plot) -> bool {
    if plot.edge < 0.0 || field_share(plot.middle) < 0.5 {
        return false;
    }
    let long = plot.rows * plot.size.x;
    let wide = right_of(plot.rows) * plot.size.y;
    let ends = min(field_share(plot.middle + 0.36 * long), field_share(plot.middle - 0.36 * long));
    let sides = min(field_share(plot.middle + 0.36 * wide), field_share(plot.middle - 0.36 * wide));
    if min(ends, sides) <= 0.15 {
        return false;
    }
    // Where the land is too steep for it, or a road was cut into a slope, it stays
    // as it is.
    let up = land_at(plot.middle + 0.5 * wide) - land_at(plot.middle - 0.5 * wide);
    let along = land_at(plot.middle + 0.42 * long) - land_at(plot.middle - 0.42 * long);
    return max(abs(up), abs(along)) < MOST_STEP;
}

// How high the roads around a plot allow it to be: water must not reach them.
fn below_roads(place: vec2f) -> f32 {
    let near = beside_road(place);
    return select(near.height - 0.75, 1e6, near.river || near.room > 100.0);
}

// How high a plot is: as the land in its middle, and at both of its ends.
fn level_of(plot: Plot) -> f32 {
    let reach = plot.rows * 0.3 * plot.size.x;
    let land = (land_at(plot.middle) + land_at(plot.middle + reach) + land_at(plot.middle - reach)) / 3.0;
    let along = plot.rows * 0.5 * plot.size.x;
    let aside = right_of(plot.rows) * 0.5 * plot.size.y;
    let ends = min(below_roads(plot.middle + along), below_roads(plot.middle - along));
    let sides = min(below_roads(plot.middle + aside), below_roads(plot.middle - aside));
    let most = min(min(ends, sides), below_roads(plot.middle));
    // Uphill of a road it lies above that. Nobody digs a pit there.
    return select(min(land, most), land, land > most + 1.2);
}

// The ground with its terraces: every plot is level, and between two of them runs
// a bank that is a little higher than the upper one. `natural` is how high the
// ground is without them, and `quad` how finely it is drawn, in metres. Corners
// of that grid move onto the top and the foot of a bank, or it would look like a
// saw.
fn has_terraces() -> bool {
    return textureDimensions(field_map).x > 1u;
}

fn terraced(p: vec2f, natural: f32, quad: f32, moves: bool) -> vec3f {
    let plain = vec3f(p.x, natural, p.y);
    if quad > 5.0 || !has_terraces() || field_shares(p).g < 0.05 {
        return plain;
    }
    // Next to houses the ground stays as they need it, and so it does beside roads.
    var share = 1.0 - smoothstep(2.5, 5.0, quad);
    share *= smoothstep(2.4, 7.4, room_beside_lots(p));
    if share <= 0.0 {
        return plain;
    }
    let own = field_at(p);
    if own.edge < -3.0 {
        return plain;
    }
    let tilled = farmed(own);
    var mine = natural;
    if tilled {
        mine = level_of(own);
    }
    var at = p;
    var height = mine;
    // So close to a bank, the corners of the grid belong to it.
    let top = 0.71 * quad;
    let end = 1.9 * quad;
    // On the side of a road its border lies the other way.
    let edge = abs(own.edge);
    let way = own.toward * select(-1.0, 1.0, own.edge >= 0.0);
    if edge < max(end, 2.0 * own.bank + 0.6) {
        let beyond = field_at(p + way * (edge + 0.3));
        let used = farmed(beyond);
        if tilled || used {
            var theirs = natural;
            if used {
                theirs = level_of(beyond);
            }
            // High steps need a wider bank to hold them.
            let wide = max(own.bank, min(0.32 * abs(mine - theirs), 0.7));
            let foot = 1.2 * wide;
            var away = edge;
            if moves && edge < end {
                away = select(mix(min(foot, end), end, (edge - top) / (end - top)), 0.0, edge < top);
                away = mix(edge, away, share);
                at += way * (edge - away);
            }
            let crest = max(mine, theirs) + 0.17;
            height = mix(crest, mine, smoothstep(0.45 * wide, foot, away));
        }
    }
    return vec3f(at.x, mix(natural, height, share), at.y);
}
