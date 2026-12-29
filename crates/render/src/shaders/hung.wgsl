// What hangs from a house, a line or a pole, and what flies from one. Every corner of cloth or of a leaf says how
// far it is from what holds it, and how it is held: see held.rs in studio-town. Follows wind.wgsl.

// How it is held. Matches held.rs.
const HANGS = 1u;
const FLIES = 2u;
const BENDS = 3u;
// How far from there it is for each step of its number, in metres.
const HELD_STEP = 0.03;
// So many metres a second hold a flag half way between hanging down and flying straight.
const LIFTS = 3.0;

struct Hung {
    place: vec3f,
    normal: vec3f,
}

// Where the wind takes a corner that is there without any. `open` is how much of the sky it sees: below a roof
// there is less wind, and in a room none. Cloth swings through its own plane, leaves go with the wind.
fn hung(place: vec3f, normal: vec3f, open: f32, says: vec2u, is_cloth: bool) -> Hung {
    let far = f32(says.x) * HELD_STEP;
    let way = vec3f(frame.wind.x, 0.0, frame.wind.y);
    let aside = vec3f(-way.z, 0.0, way.x);
    let up = vec3f(0.0, 1.0, 0.0);
    let t = frame.time;
    if says.y == FLIES {
        // It is built flat, straight away from its pole, which lies to that side of the way it faces.
        let pole = place - cross(up, normal) * far;
        let air = max(wind_at(pole.xz), 0.3);
        let steep = LIFTS * LIFTS / (air * air);
        let flat_share = 1.0 / sqrt(1.0 + steep * steep);
        let down = steep * flat_share;
        // Waves run outwards, deeper towards its end and where nothing pulls it straight.
        let deep = far * (0.05 + 0.07 * down);
        let one = 4.6 * far + 1.2 * place.y - 6.1 * t;
        let two = 7.9 * far - 0.9 * place.y - 9.7 * t;
        let bend = deep * (0.65 * sin(one) + 0.35 * sin(two));
        let onward = way * flat_share - up * down + aside * (deep * (3.0 * cos(one) + 2.8 * cos(two)) + bend / max(far, 0.05));
        let upward = up + aside * (deep * (0.78 * cos(one) - 0.32 * cos(two)));
        return Hung(pole + far * (way * flat_share - up * down) + aside * bend, normalize(cross(onward, upward)));
    }
    let air = wind_at(place.xz) * clamp(1.6 * open, 0.0, 1.0);
    let push = min(air * air / 25.0, 1.6);
    let stirs = min(air / 3.0, 1.6);
    if says.y >= BENDS {
        // The pole gives way and springs back, and what hangs from it swings after that.
        let share = f32(says.y - BENDS) / 252.0;
        let own = dot(place.xz, vec2f(0.13, 0.19));
        let bends = share * (0.20 * push + 0.07 * stirs * (0.7 * sin(1.9 * t + own) + 0.3 * sin(3.3 * t + 2.0 * own)));
        let trails = far * (0.20 * push + 0.09 * stirs * sin(4.4 * t + 7.0 * own - 1.5 * far));
        let turns = 0.04 * share * stirs * sin(2.3 * t + own) + 0.07 * far * stirs * sin(3.7 * t + 9.0 * own);
        return Hung(place + way * (bends + trails) + aside * turns, normal);
    }
    // Both sides of a cloth go the same way.
    let through = select(way, normal * select(-1.0, 1.0, normal.x + 0.37 * normal.z > 0.0), is_cloth && abs(normal.y) < 0.5);
    let lee = dot(way, through);
    let own = dot(place.xz, vec2f(0.9, 1.3));
    let slow = 3.3 * t - 1.1 * far + own;
    let quick = 7.7 * t - 4.0 * far + 2.3 * own;
    let swings = 0.34 * push * lee + 0.05 * stirs * (0.7 * sin(slow) + 0.3 * sin(quick));
    var by = through * (far * swings) + (way - through * lee) * (0.08 * push * far);
    by.y += dot(by, by) / (2.0 * max(far, 0.05));
    let steeper = swings - 0.05 * stirs * far * (0.77 * cos(slow) + 1.2 * cos(quick));
    return Hung(place + by, normalize(normal + up * (steeper * dot(normal, through))));
}
