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

// The field with a bank that one can walk on is laid out by hand: the bank runs straight
// through its middle, and the plots lie along it on both sides. These are half the width of
// the path and of the foot of its bank, how high it is, how far the field reaches to both
// sides and beyond its end, and how far from its beginning it starts. The first three match
// `field_bank` in studio-town.
const TRODDEN = 0.6;
const BANK_FOOT = 0.98;
const BANK_HIGH = 0.35;
const FIELD_ASIDE = 54.0;
const FIELD_BEYOND = 3.0;
const YARD_ENDS = 2.0;

// Metres along the bank, across it, and how long it is.
fn beside_bank(p: vec2f) -> vec3f {
    let way = frame.bank.zw - frame.bank.xy;
    let long = length(way);
    let ahead = way / max(long, 1e-3);
    let away = p - frame.bank.xy;
    return vec3f(dot(away, ahead), dot(away, right_of(ahead)), long);
}

// How far inside of that field a place is, and which way its closest border lies.
fn inside_field(at: vec3f) -> vec3f {
    if at.z < 1.0 {
        return vec3f(-1e6, 1.0, 0.0);
    }
    let ends = vec2f(at.x - YARD_ENDS, at.z + FIELD_BEYOND - at.x);
    let end = min(ends.x, ends.y);
    let side = FIELD_ASIDE - abs(at.y);
    if side < end {
        return vec3f(side, 0.0, sign(at.y));
    }
    return vec3f(end, select(1.0, -1.0, ends.x < ends.y), 0.0);
}

// On its left side the path is wider for a while, and nobody plants rice there: four boys lie
// under it. From where to where along it, how far out its edge and its foot are, what is heaped
// up on it, and where the open grave is. Matches graves.rs of studio-town.
const STRIP = vec4f(1.4, 15.2, 3.4, 3.95);
// How far along and out the middle of a mound is, how far it is askew, and how high it is; and
// half of how long and wide it is.
struct Mound {
    at: vec4f,
    half: vec2f,
}
const MOUNDS = array<Mound, 5>(
    Mound(vec4f(3.2, 1.78, 0.07, 0.18), vec2f(0.98, 0.46)),
    Mound(vec4f(5.6, 1.68, -0.05, 0.25), vec2f(1.0, 0.47)),
    Mound(vec4f(8.0, 1.82, 0.03, 0.33), vec2f(1.02, 0.48)),
    Mound(vec4f(10.35, 1.72, -0.04, 0.42), vec2f(1.02, 0.52)),
    Mound(vec4f(12.75, 2.78, 0.05, 0.46), vec2f(1.2, 0.62)),
);
const OPEN = vec4f(11.9, 13.8, 1.2, 2.06);

// How far out the upper edge and the foot of the bank are, on this side of it.
fn bank_edges(at: vec3f) -> vec2f {
    let opened = smoothstep(STRIP.x - 1.0, STRIP.x, at.x) * (1.0 - smoothstep(STRIP.y, STRIP.y + 1.0, at.x));
    return mix(vec2f(TRODDEN, BANK_FOOT), STRIP.zw, select(0.0, opened, at.y < 0.0));
}

// How high what was heaped up is there, `out` metres to the left of the path.
fn piled(along: f32, out: f32) -> f32 {
    var mounds = MOUNDS;
    var high = 0.0;
    for (var i = 0u; i < 5u; i++) {
        let it = mounds[i];
        let off = vec2f(along - it.at.x, out - it.at.y);
        let place = vec2f(off.x + it.at.z * off.y, off.y - it.at.z * off.x) / it.half;
        high = max(high, it.at.w * (1.0 - smoothstep(0.12, 1.0, length(vec2f(place.x * place.x, place.y)))));
    }
    return high;
}

// How much higher the ground is on the bank, for what grows there.
fn raised(p: vec2f) -> f32 {
    let at = beside_bank(p);
    let edges = bank_edges(at);
    if at.z < 1.0 || at.x < 0.0 || at.x > at.z || abs(at.y) > edges.y {
        return 0.0;
    }
    let high = (BANK_HIGH + 0.05) * clamp((at.z - at.x) / 3.0, 0.0, 1.0);
    let bank = high * (1.0 - smoothstep(edges.x, edges.y, abs(at.y)));
    if edges.y > BANK_FOOT + 0.01 {
        return bank + piled(at.x, -at.y);
    }
    return bank;
}

// Where nothing grows on the bank: in the middle of the path, which people keep free, between it
// and the graves, where somebody has carried and dug, and on what they dug. The older a grave
// is, the greener it is. `luck` goes from 0 to 1.
fn kept_free(p: vec2f, luck: f32) -> bool {
    let at = beside_bank(p);
    let dug = at.y < 0.0 && bank_edges(at).x > TRODDEN + 0.05;
    if abs(at.y) < select(0.32, 1.10, dug) + 0.1 * luck {
        return true;
    }
    if !dug {
        return false;
    }
    let green = 1.0 - smoothstep(2.0, 9.6, at.x) * (1.0 - smoothstep(STRIP.y - 0.3, STRIP.y + 0.6, at.x));
    // Its edge towards the rice stays as it was.
    let edge = smoothstep(STRIP.z - 0.35, STRIP.z, -at.y) * 0.8;
    return luck > max(0.92 * green, edge);
}

// A plot of that field, `at` as `beside_bank` says.
fn laid_plot(p: vec2f, at: vec3f, border: vec3f) -> Plot {
    let ahead = (frame.bank.zw - frame.bank.xy) / at.z;
    let aside = right_of(ahead);
    // Away from the path banks are as crooked as everywhere.
    let crooked = smoothstep(2.0, 9.0, abs(at.y));
    let local = at.xy + crooked * vec2f(
        0.8 * sin(at.y / 7.0 + 1.0) + 0.4 * sin(at.y / 3.1),
        0.7 * sin(at.x / 8.3 + 2.0) + 0.35 * sin(at.x / 3.7),
    );
    const WIDE = 18.0;
    let side = select(-1.0, 1.0, local.y > 0.0);
    let strip = min(floor(abs(local.y) / WIDE), 2.0);
    let own_strip = field_dice(vec2i(i32(side * (strip + 1.0)), 19), 5u);
    var long = mix(21.0, 30.0, own_strip.x);
    var first = own_strip.y * long;
    if strip < 0.5 {
        // Beside the path everybody sees where they lie.
        long = select(33.5, 23.0, side > 0.0);
        first = 0.0;
    }
    let number = floor((local.x + first) / long);
    let size = vec2f(long, WIDE);
    let in_plot = vec2f(local.x + first - number * long, abs(local.y) - strip * WIDE);
    let own = field_dice(vec2i(i32(side * (strip + 1.0)) * 31, i32(number)), 6u);

    var plot: Plot;
    let room = min(in_plot, size - in_plot);
    plot.bank = mix(0.30, 0.42, own_strip.z);
    if room.x < room.y {
        plot.edge = room.x;
        plot.toward = ahead * sign(in_plot.x - 0.5 * size.x);
    } else {
        plot.edge = room.y;
        plot.toward = aside * side * sign(in_plot.y - 0.5 * size.y);
    }
    let foot = bank_edges(at).y;
    if abs(at.y) - foot < plot.edge - plot.bank {
        plot.edge = abs(at.y);
        plot.toward = -aside * side;
        plot.bank = foot;
    }
    if border.x < plot.edge {
        plot.edge = border.x;
        plot.toward = ahead * border.y + aside * border.z;
    }
    let middle = (0.5 * size - in_plot) * vec2f(1.0, side);
    plot.middle = p + ahead * middle.x + aside * middle.y;
    plot.rows = ahead;
    plot.size = size;
    plot.across = local.y;
    // Near the yard it is tall enough to hide somebody who lies on the path. Further out it is
    // so young that one sees the sky in the water between its rows.
    let young = strip < 0.5 && number > 0.5;
    plot.ripe = select(mix(0.36, 0.60, own.x), mix(0.19, 0.30, own.x), young);
    plot.tone = own.z;
    // Flooded, with the sky in it: the second plot on the right, and some others.
    let flooded = (strip < 0.5 && side > 0.0 && number == 1.0) || (strip > 0.5 && own.y > 0.72);
    if flooded {
        plot.ripe = 0.03;
    }
    return plot;
}

fn plot_at(p: vec2f) -> Plot {
    let beside = beside_bank(p);
    let rim = inside_field(beside);
    if rim.x > 0.0 {
        return laid_plot(p, beside, rim);
    }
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
    if -rim.x < plot.edge {
        let ahead = normalize(frame.bank.zw - frame.bank.xy);
        plot.edge = -rim.x;
        plot.toward = -ahead * rim.y - right_of(ahead) * rim.z;
        plot.bank = 0.4;
    }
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
    let at = (p + frame.half_size) / frame.spacing;
    let cell = vec2i(floor(at));
    let f = fract(at);
    let a = mix(height_sample(cell), height_sample(cell + vec2i(1, 0)), f.x);
    let b = mix(height_sample(cell + vec2i(0, 1)), height_sample(cell + vec2i(1, 1)), f.x);
    return mix(a, b, f.y);
}

// By how much the land may rise from one side of a plot to the other, in metres.
// More than that would take a wall instead of a bank.
const MOST_STEP = 1.5;

// Whether somebody farms a plot. It is all of it or nothing, so that fields end
// at a bank.
fn farmed(plot: Plot) -> bool {
    if plot.edge >= 0.0 && inside_field(beside_bank(plot.middle)).x > 0.0 {
        return true;
    }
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
    // The field that is laid out by hand was levelled before.
    if inside_field(beside_bank(p)).x > 0.0 {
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
    // Return to the undisturbed surface on both sides of every plot boundary.
    // This makes neighbouring plots meet even when only one is farmed, and
    // keeps the grid intact instead of folding vertices onto narrow banks.
    let transition = max(2.5, 2.0 * frame.spacing);
    let interior = smoothstep(0.0, transition, max(own.edge, 0.0));
    let displacement = clamp(mine - natural, -0.45, 0.45);
    let bank = select(0.0, 0.08 * sin(3.14159265 * clamp(own.edge / transition, 0.0, 1.0)), tilled);
    return vec3f(p.x, natural + share * (interior * displacement + bank), p.y);
}
