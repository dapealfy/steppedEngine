// The wind at a place. There is one for everything that moves in it: wind.rs in studio-core works it
// out, and says the same to whoever is not a shader. Follows frame.wgsl.

// Which way the trade wind blows, east and south, the breeze as it is most of the time, and how fast
// the clouds drift, in metres a second. Matches wind.rs.
const TRADE = vec2f(-0.93, -0.3676);
const USUAL = 2.8;
const ALOFT = 6.3;

// How strong the gusts are, from 0 in a lull to 1, at a place that goes along with them.
fn gust(place: vec2f) -> f32 {
    let along = dot(place, TRADE);
    let aside = dot(place, vec2f(-TRADE.y, TRADE.x));
    let front = 0.067 * along + 0.9 * sin(0.031 * aside);
    let waves = 0.50 * sin(front) + 0.30 * sin(0.151 * along - 0.058 * aside + 1.3) + 0.34 * sin(0.027 * along + 0.045 * aside + 2.1);
    let share = clamp(0.5 + 0.5 * waves, 0.0, 1.0);
    return share * share * (3.0 - 2.0 * share);
}

// How fast the wind is at a place on the plan, in metres a second.
fn wind_at(place: vec2f) -> f32 {
    return frame.wind.z * (0.5 + gust(place - frame.gone.xy));
}

// How far the wind bends a stalk aside, as a share of its length: more where a gust is, with small waves
// in it that run across a field, and each stalk trembles on its own. `air` is how fast the wind is there
// compared to the usual breeze, and `luck` a number of the stalk's own from 0 to 1.
fn bent(place: vec2f, air: f32, luck: f32) -> f32 {
    let wave = sin(1.1 * dot(place - frame.gone.xy, TRADE) + 2.5 * luck);
    let own = sin(frame.time * (3.3 + 2.4 * luck) + 40.0 * luck);
    return min(0.04 + 0.14 * air * air + air * (0.06 * wave + 0.04 * own), 0.8);
}
