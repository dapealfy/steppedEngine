// Rice fields. Level land is cut into districts with a track between them, each
// district into strips, and each strip into plots with low banks of earth around
// them. Nothing of it is stored: every place can work out which plot it is in.
//
// Whoever includes this has a `field_share`, which says how far the rules of the
// rice accept a place, and `right_of` from pieces.wgsl.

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
    let turn = dice.x * 3.14159265;
    let rows = vec2f(cos(turn), sin(turn));
    let aside = right_of(rows);
    let local = vec2f(dot(bent - site, rows), dot(bent - site, aside));
    let wide = mix(12.0, 20.0, dice.y);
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

// Whether somebody farms a plot. It is all of it or nothing, so that fields end
// at a bank.
fn farmed(plot: Plot) -> bool {
    if field_share(plot.middle) < 0.5 {
        return false;
    }
    let along = plot.rows * 0.36 * plot.size.x;
    let aside = right_of(plot.rows) * 0.36 * plot.size.y;
    let ends = min(field_share(plot.middle + along), field_share(plot.middle - along));
    let sides = min(field_share(plot.middle + aside), field_share(plot.middle - aside));
    return min(ends, sides) > 0.15;
}
