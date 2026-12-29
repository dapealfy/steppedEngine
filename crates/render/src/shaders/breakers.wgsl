// The waves that one can surf, and how high the open sea is around the island. surf.rs of studio-core does
// the same sums for whatever floats on them and for whoever rides them. A place at such a beach is counted in
// metres to the right, looking to the shore, and out to sea from the line of the shore.

// How many such beaches there are, and how many waves are on their way to each. These and all that follow
// match surf.rs.
const SPOTS = 3;
const ROLLERS = 14;
const LEES = 3;
const OUTSIDE = 620.0;
const INLAND = -40.0;
const SIDEWAYS = 75.0;
const BANK = 0.042;
const CALM = 0.42;
const CLEAN = vec2f(0.45, 0.55);

struct Roller {
    // How far from the line of the shore its crest is, how high it gets, where along the shore it breaks
    // first, and a number of its own.
    at: f32,
    high: f32,
    peak: f32,
    lot: f32,
    // How far it has broken to the left and to the right of that, and how many metres more in every second.
    broken: vec2f,
    peels: vec2f,
}

struct Beach {
    // The middle of the line of its shore, and which way its waves run.
    middle: vec2f,
    way: vec2f,
    // So far to both sides they are high, so far apart are two crests, so far out a usual one breaks, and so
    // fast they run.
    wide: f32,
    gap: f32,
    breaks: f32,
    speed: f32,
    // How far behind the place where it breaks the lip of a wave of one metre comes down.
    falls: f32,
    _pad0: f32,
    _pad1: vec2f,
    rollers: array<Roller, ROLLERS>,
}

// Where the swell of the ocean does not get to: around the line between two places.
struct Lee {
    ends: vec4f,
    reach: f32,
    opens: f32,
    _pad: vec2f,
}

// What a wave is like at a place: see `Face` in surf.rs.
struct Face {
    up: f32,
    ahead: f32,
    passed: f32,
    high: f32,
    long: f32,
    white: f32,
    tube: f32,
    near: f32,
    // How much of it has broken because the water is too shallow for it.
    shallow: f32,
}

// From 0 at one number to 1 at the other one, which may also be the smaller one.
fn eased(low: f32, high: f32, x: f32) -> f32 {
    let t = clamp((x - low) / (high - low), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// A place in the world as one of the beach, and back again.
fn own_of(beach: i32, p: vec2f) -> vec2f {
    let way = water.beaches[beach].way;
    let offset = p - water.beaches[beach].middle;
    return vec2f(dot(offset, vec2f(-way.y, way.x)), -dot(offset, way));
}

fn world_of(beach: i32, own: vec2f) -> vec2f {
    let way = water.beaches[beach].way;
    return water.beaches[beach].middle + vec2f(-way.y, way.x) * own.x - way * own.y;
}

// The number of the beach whose waves come to a place, or less than nothing.
fn beach_at(p: vec2f) -> i32 {
    for (var i = 0; i < SPOTS; i++) {
        let own = own_of(i, p);
        if abs(own.x) < water.beaches[i].wide + SIDEWAYS && own.y > INLAND && own.y < OUTSIDE {
            return i;
        }
    }
    return -1;
}

// How much of a place belongs to the surf.
fn surfed(p: vec2f) -> f32 {
    var most = 0.0;
    for (var i = 0; i < SPOTS; i++) {
        let own = own_of(i, p);
        let wide = water.beaches[i].wide;
        let breaks = water.beaches[i].breaks;
        most = max(most, eased(wide + SIDEWAYS, wide, abs(own.x)) * eased(breaks + 190.0, breaks + 50.0, own.y) * eased(INLAND, 0.0, own.y));
    }
    return most;
}

// How high the waves of the wind are beside those on the open sea: the long ones, and the small ones.
fn open_at(p: vec2f) -> vec2f {
    var high = 1.0;
    for (var i = 0; i < LEES; i++) {
        let it = water.lees[i];
        let line = it.ends.zw - it.ends.xy;
        let along = clamp(dot(p - it.ends.xy, line) / dot(line, line), 0.0, 1.0);
        high = min(high, mix(CALM, 1.0, eased(it.reach, it.reach + it.opens, distance(p, it.ends.xy + along * line))));
    }
    return vec2f(high, mix(1.0, high, 0.5)) * mix(vec2f(1.0), CLEAN, surfed(p));
}

// How far a crest is ahead of a straight line there.
fn bows(right: f32) -> f32 {
    return 2.1 * sin(right / 41.0 + 0.6) + 0.9 * sin(right / 17.0) - 0.00016 * right * right;
}

// How far the place where a wave breaks is past a place along the shore.
fn gone_past(it: Roller, right: f32) -> f32 {
    let beside = right - it.peak;
    return select(it.broken.y - beside, it.broken.x + beside, beside < 0.0);
}

fn face_of(beach: i32, it: Roller, own: vec2f, depth: f32, cell: f32) -> Face {
    let wide = water.beaches[beach].wide;
    let breaks = water.beaches[beach].breaks;
    let falls = water.beaches[beach].falls * sqrt(it.high);
    let ahead = it.at + bows(own.x) - own.y;
    let passed = gone_past(it, own.x);
    let near = eased(breaks + 110.0, breaks + 5.0, it.at);
    let steep = near * eased(-42.0, -3.0, passed);
    let fallen = near * eased(0.45 * falls, 1.25 * falls, passed);
    let rises = eased(OUTSIDE, OUTSIDE - 110.0, it.at) * mix(0.34, 1.0, eased(480.0, breaks + 10.0, it.at));
    let sides = eased(wide + SIDEWAYS, wide, abs(own.x));
    let whole = it.high * rises * sides
        * (1.0 - 0.34 * near * eased(6.0, 100.0, -passed))
        * (1.0 - 0.26 * fallen)
        * (1.0 - 0.36 * near * eased(falls, falls + 70.0, passed));
    let room = 0.10 + 0.78 * max(min(max(depth, BANK * own.y), 3.0 * depth), 0.0);
    let tight = whole / room;
    let high = whole / pow(1.0 + tight * tight * tight * tight * tight * tight, 1.0 / 6.0);
    let shallow = near * eased(1.0, 0.62, room / max(whole, 1e-3));
    let white = max(fallen, shallow);
    let tube = near * eased(-3.0, 0.4 * falls, passed) * (1.0 - white);
    let coarse = eased(0.6, 4.0, cell);
    var long = mix(mix(7.5, 3.4, near) * it.high, 1.72 * it.high, steep);
    long = max(mix(mix(long, 1.30 * high, tube), 1.15 * high + 0.7, white), 2.2 * cell);
    let back = max(mix(mix(11.0, 5.2, near) * it.high, 3.0 * high + 2.5, white), 2.6 * cell);
    let round = mix(mix(mix(mix(0.9, 0.35, near), 0.11, steep), 0.32, white), 0.9, coarse);
    let power = mix(mix(mix(2.0, 2.4, steep), 3.0, tube), 1.7, white);
    let hollow = 0.15 * near * (1.0 - white);
    var up = 0.0;
    if ahead < 0.0 {
        let far = 1.0 + (ahead / back) * (ahead / back);
        up = high / (far * sqrt(far));
    } else {
        let far = ahead / long;
        let along = min((sqrt(far * far + round * round) - round) / (sqrt(1.0 + round * round) - round), 1.0);
        up = high * ((1.0 + hollow) * pow(max(1.0 - along, 0.0), power) - hollow * (1.0 - eased(1.0, 3.6, far)));
    }
    return Face(up, ahead, passed, high, long, white, tube, near, shallow);
}

// Which wave went past a place last. The one before that is on its way there.
fn last_past(beach: i32, own: vec2f) -> i32 {
    return i32(floor((own.y - bows(own.x) - water.beaches[beach].rollers[0].at) / water.beaches[beach].gap));
}

// How far the two waves around a place raise the sea there.
fn raised_by(beach: i32, own: vec2f, depth: f32, cell: f32) -> f32 {
    let last = last_past(beach, own);
    var up = 0.0;
    for (var i = max(last, 0); i <= min(last + 1, ROLLERS - 1); i++) {
        up += face_of(beach, water.beaches[beach].rollers[i], own, depth, cell).up;
    }
    return up;
}

// White water is a heap that tumbles down in front of the wave: how much higher it is than the wave below it
// at a place that is so far to the right and ahead of the crest, and how much that grows to the right and
// ahead.
fn tumbling(right: f32, ahead: f32, lot: f32, time: f32) -> vec3f {
    let large = patches_and_slope(vec2f(right + 60.0 * lot, ahead - 1.7 * time) / 1.7);
    let small = patches_and_slope(vec2f(right - 31.0 * lot, ahead - 2.6 * time) / 0.62);
    return vec3f(large.x - 0.42, large.yz / 1.7) * 0.42 + vec3f(small.x - 0.5, small.yz / 0.62) * 0.13;
}

// Where on a wave its white water tumbles: from behind the crest to where its front ends.
fn tumbles(it: Face) -> f32 {
    return it.white * it.near * eased(-1.3 * it.high - 1.2, -0.1, it.ahead) * eased(1.10 * it.long, 0.80 * it.long, it.ahead);
}

// No two places are alike: how much earlier or later than others a wave breaks there, the same for a metre or
// two, and how long its foam stays. All from 0 to 1.
fn torn_at(own: vec2f) -> vec3f {
    let bent = own + 11.0 * (vec2f(patches(own / vec2f(27.0, 31.0) + 2.0), patches(own / vec2f(29.0, 25.0) + 6.0)) - 0.5);
    return vec3f(
        0.62 * patches(bent / vec2f(14.0, 19.0)) + 0.38 * patches(bent / vec2f(5.9, 7.7) + 3.0),
        patches(own / vec2f(3.1, 4.3) + 9.0),
        0.60 * patches(bent / vec2f(9.7, 17.0) + 5.0) + 0.40 * patches(bent / vec2f(4.1, 6.3) + 8.0),
    );
}

// How much foam a wave has left behind at a place that its crest has gone past. `torn` is what `torn_at` says
// about that place.
fn left_behind(beach: i32, it: Roller, face: Face, own: vec2f, torn: vec3f) -> f32 {
    let since = -face.ahead / water.beaches[beach].speed;
    if since <= 0.0 {
        return 0.0;
    }
    // As it went past, it had not broken as far as now.
    let passed = face.passed - select(it.peels.y, it.peels.x, own.x < it.peak) * since;
    let breaks = water.beaches[beach].breaks;
    let sides = eased(water.beaches[beach].wide + SIDEWAYS, water.beaches[beach].wide, abs(own.x));
    // Its edges are not drawn with a ruler.
    let late = 24.0 * (torn.x - 0.5) + 6.0 * (torn.y - 0.5);
    let broke = eased(breaks + 110.0, breaks + 5.0, own.y + late) * eased(-2.0, 17.0, passed + late);
    let most = max(broke, 0.8 * face.shallow * (0.55 + 0.75 * torn.x));
    // When the next wave gets there, nothing of it is left.
    let stays = 5.0 * (0.28 + 1.5 * torn.z);
    return most * sides * exp(-since / stays) * eased(1.0, 0.70, -face.ahead / water.beaches[beach].gap);
}
