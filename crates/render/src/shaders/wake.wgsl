// What hulls do to the water around them. Each of them leaves marks where it goes, and between
// two of them lies a piece of its track. Three waves leave the hull on both sides: one where its
// bow meets the water, one at its shoulder and one at its stern. They run outwards, each a
// little slower than the one before, so that they lie beside each other like the ribs of a fan.
// They are white where they break, and the foam that they leave is drawn out between them. The
// propeller stirs up a band in the middle, which spreads as it comes to rest. Matches wake.rs.
// Expects noise.wgsl.

struct Mark {
    // Where the middle of its stern was. The first mark of a track is where its bow meets the water.
    place: vec2f,
    // Metres that it has gone since then, and seconds. Less than nothing beside the hull itself.
    gone: f32,
    since: f32,
    // Metres a second through the water.
    speed: f32,
    // Half its width, and how long it is from where its bow meets the water to its stern.
    half: f32,
    long: f32,
    // How white it makes the water, from 0 to 1. With nothing its track ends there.
    churns: f32,
    // Metres of its whole way up to there.
    along: f32,
    // How far to the right its propeller is, and how much that stirs up the water, from 0 to 1.
    motor: f32,
    stirs: f32,
    pad: f32,
}

// What a hull has done to a place.
struct Washed {
    white: f32,
    // How much steeper the water is there to the east and to the south, and how much higher.
    slope: vec2f,
    high: f32,
    // How rough the foam is.
    rough: f32,
}

// How a wave looks across, from its inner to its outer side, for a crest that is one metre high
// and wide: its height, and how that grows.
fn crested(x: f32) -> vec2f {
    let near = exp(-0.5 * x * x);
    return vec2f((1.0 - x * x) * near, (x * x - 3.0) * x * near);
}

// Of the waves on each side: where they leave the hull, as a part of its length, and compared to
// the first how fast they run outwards, how high they are and how white.
const LEAVES = vec3f(0.0, 0.46, 1.0);
const SLOWER = vec3f(1.0, 0.66, 0.40);
const HIGHER = vec3f(1.0, 0.72, 0.80);
const WHITER = vec3f(1.0, 0.75, 0.85);

// `t` is how far the place is from mark `i` to the next one.
fn washed_at(p: vec2f, i: u32, t: f32) -> Washed {
    var result = Washed(0.0, vec2f(0.0), 0.0, 0.0);
    let a = now.tracks[i];
    let b = now.tracks[i + 1u];
    let way = b.place - a.place;
    let back = way / max(length(way), 0.01);
    let off = p - a.place - way * t;
    let aside = length(off);
    let outside = off / max(aside, 0.02);
    // The two sides do not look the same.
    let side = select(-1.0, 1.0, off.x * back.y > off.y * back.x);
    let gone = mix(a.gone, b.gone, t);
    let since = mix(a.since, b.since, t);
    let along = mix(a.along, b.along, t);
    let speed = mix(a.speed, b.speed, t);
    let pace = max(speed, 1.0);
    let behind = max(gone + a.long, 0.0);
    // Nothing is ahead of where its bow meets the water.
    let ahead = max(-dot(p - a.place, back), 0.0) * f32(gone + a.long < 0.01);
    let there = 1.0 - smoothstep(0.0, 0.5, ahead);

    let hull = 1.22 * a.half;
    let rises = smoothstep(0.3, 3.4, speed);
    let fast = a.churns * smoothstep(0.8, 6.5, speed);
    let large = min(a.half + 0.25, 1.2);
    // How fast its first wave runs outwards, in metres a second.
    let runs = 2.6 * sqrt(a.half) * (1.0 + speed / 22.0);
    let lumps = 0.55 * patches(p / 1.9) + 0.45 * patches(p / 0.7 + 3.1);

    // The foam lies still in the water that the hull has pushed aside, which comes to rest slowly.
    // So its streaks run outwards as well, like the waves.
    let age = behind / pace;
    let carried = 0.62 * runs * 1.3 * (1.0 - exp(-age / 1.3));
    let own = aside - min(carried, 0.24 * behind);
    let lane = patches(vec2f(along * 0.30 + 31.0 * side, own * 2.3 + 17.0 * side));
    let lane2 = patches(vec2f(along * 0.62 + 11.0 * side, own * 4.1 - 5.0 * side));
    let streaks = 0.6 * lane + 0.4 * lane2;

    var foam = 0.0;
    for (var k = 0; k < 3; k++) {
        let begins = LEAVES[k] * a.long;
        let far = behind - begins;
        if far <= 0.0 {
            continue;
        }
        let since_it = far / pace;
        // The first one follows the side of the hull while that gets wider, and is thrown off it.
        let foot = hull * select(1.0, mix(0.25, 1.0, smoothstep(0.0, 0.5 * a.long, far)), k == 0);
        let thrown = select(0.10, 0.45, k == 0) * hull * rises * (1.0 - exp(-far / (1.0 + 0.10 * speed)));
        // A wave gets longer as it runs, and so less steep. Its foam stays closer together.
        let wide = 0.36 + 0.10 * a.half + 0.38 * since_it;
        let rim = 0.27 + 0.14 * a.half + 0.16 * since_it;
        // No wave is as straight as a ruler, and the rim of its foam is torn into tongues.
        let which = side * (7.0 + 13.0 * f32(k));
        let sways = (patches(vec2f(along * 0.23, which)) - 0.5) * min(1.3 * since_it, 1.1) * large;
        let line = foot + thrown + min(SLOWER[k] * runs * since_it, 0.35 * far) + sways;
        let torn = (0.55 * patches(vec2f(along * 0.55, which + 3.0)) + 0.45 * patches(vec2f(along * 1.7, which + 5.0)) - 0.5) * min(2.0 * since_it, 1.0);
        let x = (aside - line) / wide;
        let starts = smoothstep(0.0, 0.8, far) * there;
        // A slender hull hardly raises any, and none of them is as high everywhere.
        let uneven = 0.45 + 1.1 * patches(vec2f(along * 0.41, which + 9.0));
        let high = min(0.34 * pow(a.half, 1.3), 0.30) * HIGHER[k] * uneven * rises * exp(-since_it / (0.7 + 2.2 * large)) * starts;
        if abs(x) < 4.5 {
            // Behind something narrow it runs through the one of the other side.
            let own_side = crested(x);
            let other_side = crested(-(aside + line) / wide);
            // It lies at an angle to the way of the hull.
            let leans = min(SLOWER[k] * runs / pace, 0.35);
            result.slope += high / wide * (outside * (own_side.y - other_side.y) - back * leans * (own_side.y + other_side.y));
            result.high += high * (own_side.x + other_side.x);
        }
        // It breaks along its crest, further out only here and there. It runs on, and its foam
        // stays behind and gets less.
        let breaks = exp(-since_it / (0.5 + 0.9 * large)) * starts * WHITER[k];
        let y = (aside - line) / rim + torn;
        let crest = (1.0 - smoothstep(0.05, 0.60, y)) * smoothstep(-1.15, -0.25, y);
        let whole = smoothstep(0.78 - 0.85 * breaks, 1.05 - 0.72 * breaks, lumps);
        foam = max(foam, crest * whole * (0.38 + 0.57 * breaks));
        result.rough = max(result.rough, crest * breaks);
        let left = max(line - aside, 0.0) / (SLOWER[k] * runs + 0.2);
        let drawn = (1.0 - smoothstep(-0.6, 0.2, y)) * smoothstep(0.5 * hull, 0.8 * hull, aside);
        foam = max(foam, drawn * breaks * exp(-left / 0.6) * (0.10 + 0.45 * smoothstep(0.48, 0.84, streaks)));
    }

    // The band behind the propeller. Water wells up in its middle, so that its foam gathers at
    // both of its rims before it is gone.
    if gone > -0.5 {
        let after = max(gone, 0.0);
        let later = max(since, 0.0);
        let begins = 0.22 + 0.55 * a.half;
        let spreads = begins * (1.0 + 0.30 * sqrt(after / begins));
        let beside = side * aside - a.motor;
        let u = abs(beside) / spreads + 0.5 * (lumps - 0.5);
        let within = (1.0 - smoothstep(0.55, 1.05, u)) * smoothstep(-0.5, 0.2, gone);
        let fresh = exp(-later / 0.7);
        let rim = (u - 0.80) / 0.24;
        let rims = exp(-rim * rim) * exp(-later / 5.0) * smoothstep(0.3, 1.5, later);
        let net = exp(-later / 3.2) * (0.12 + 0.36 * smoothstep(0.32, 0.74, lumps));
        foam = max(foam, a.stirs * max(within * max(0.95 * fresh * smoothstep(0.1, 0.5, lumps + 0.6 * fresh), net), 0.45 * rims));
        result.rough = max(result.rough, a.stirs * within * fresh);
        // Close behind the hull the water is a hollow, and further back it closes to a hump.
        let q = after / max(0.33 * speed, 0.5);
        let hump = q * q * exp(2.0 - 2.0 * q);
        let steep = 2.0 * q * (1.0 - q) * exp(2.0 - 2.0 * q) / max(0.33 * speed, 0.5);
        let r = beside / spreads;
        let across = exp(-1.5 * r * r);
        let high = (0.04 + 0.013 * speed) * sqrt(a.half) * rises * a.stirs;
        result.high += high * hump * across;
        result.slope += high * (steep * across * back - 3.0 * r * across / spreads * hump * vec2f(back.y, -back.x));
    }
    result.white = fast * foam;
    result.rough *= fast;
    return result;
}

// How white the water is at a place, how much steeper it is to the east and to the south, and
// how much higher.
fn trailed(p: vec2f) -> vec4f {
    var sum = Washed(0.0, vec2f(0.0), 0.0, 0.0);
    // The mark where the place is closest to the track of this hull, and how close that is.
    // Where a track comes back to it, it counts once more.
    var which = 0u;
    var part = 0.0;
    var near = 1e9;
    var last = 1e9;
    var comes = false;
    for (var i = 0u; i < now.marks; i++) {
        let a = now.tracks[i];
        var done = a.churns <= 0.0;
        if !done {
            let way = now.tracks[i + 1u].place - a.place;
            let t = clamp(dot(p - a.place, way) / max(dot(way, way), 1e-4), 0.0, 1.0);
            let away = distance(p, a.place + way * t);
            comes = comes || away < last;
            if comes && away < near {
                near = away;
                which = i;
                part = t;
            }
            done = comes && away > near + 4.0;
            last = away;
        }
        if done {
            if comes && near < 16.0 {
                let it = washed_at(p, which, part);
                sum.white = max(sum.white, it.white);
                sum.rough = max(sum.rough, it.rough);
                sum.slope += it.slope;
                sum.high += it.high;
            }
            near = 1e9;
            comes = false;
            if a.churns <= 0.0 {
                last = 1e9;
            }
        }
    }
    if sum.rough > 0.01 {
        // Fresh foam boils.
        let turns = 0.9 * now.clock;
        sum.slope += 0.20 * sum.rough * (patches_and_slope(p / 0.62 + turns).yz + patches_and_slope(p / 0.43 - turns).yz);
    }
    return vec4f(sum.white, sum.slope, sum.high);
}
