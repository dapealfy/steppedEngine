//! What one sees of an explosion at any moment after it, as in a film from Hollywood: a flash with bright
//! spikes, balls of fire that go up right after each other and roll into one, a wave of flames along the ground,
//! burning pieces that fly far and leave trails of fire and smoke behind, black splinters, sparks that jump on
//! the road, and dust that the air blows outwards.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, vec2, vec3, vec4};

use super::{BURST, Blast, CHIP, EMBER, FIRE, FIRE_TOO, FLASH, FLICKERS, PICTURES, SMOKE, Sprite, TALL, along, blows, grown, luck, taken, turned};
use crate::heavens::share;

/// How much larger it is than the one in the pictures.
const LARGE: f32 = 1.45;
/// The balls of fire that follow the first one: how many seconds later, how large they are compared to that,
/// and how many metres beside it and above it they go up.
const LATER: [[f32; 4]; 2] = [[0.15, 0.66, 3.4, 0.3], [0.36, 0.50, 3.0, 2.4]];
/// How long its smoke stays in the air, in seconds, and from when on it gets thinner.
const STAYS: [f32; 2] = [4.0, 12.0];
/// How many burning pieces fly out of it, how many sparks, black splinters, spikes of light, flames along the
/// ground and clouds of dust, and how many of each if so many others have exploded right before it.
const PIECES: [u32; 4] = [14, 6, 4, 3];
const SPARKS: [u32; 4] = [240, 100, 60, 40];
const SPLINTERS: [u32; 4] = [130, 50, 30, 20];
const SPIKES: [u32; 4] = [34, 16, 12, 10];
const FLAMES: [u32; 4] = [20, 7, 5, 4];
const DUST: [u32; 4] = [28, 14, 10, 8];
/// So many seconds after each other a piece leaves puffs behind it.
const APART: f32 = 0.055;
/// What falls gets so much faster in a second, in metres a second.
const FALLS: f32 = 9.81;

/// Where something is so many seconds after it was thrown, and how fast it goes then. It jumps on the ground,
/// which gives it `springs` of its speed back, three times at most.
fn thrown(from: Vec3, goes: Vec3, (ground, up): (Vec3, Vec3), time: f32, springs: f32) -> (Vec3, Vec3) {
    let (mut left, mut high, mut climbs) = (time, (from - ground).dot(up).max(0.0), goes.dot(up));
    let (mut below, mut along) = (from - up * (from - ground).dot(up), goes - up * climbs);
    for _ in 0..4 {
        let lands = (climbs + (climbs * climbs + 2.0 * FALLS * high).sqrt()) / FALLS;
        if left < lands {
            return (below + along * left + up * (high + climbs * left - 0.5 * FALLS * left * left), along + up * (climbs - FALLS * left));
        }
        below += along * lands;
        (left, high, climbs, along) = (left - lands, 0.0, springs * (FALLS * lands - climbs), 0.55 * along);
    }
    (below, Vec3::ZERO)
}

/// Adds everything of an explosion as it is at a time in seconds. `course` is how the pictures of the whole of it
/// go on: see `BlazeIndex`. `screen` is which way the camera has its right and its up.
pub(super) fn explosion(it: &Blast, time: f32, course: &[[f32; 3]], screen: [Vec3; 2], sprites: &mut Vec<Sprite>) {
    let own = it.key * 1024 + 0x2000_0000;
    let few = it.link.min(3) as usize;
    let size = it.strong.cbrt() * (0.94 + 0.16 * luck(own, 1));
    let blows = blows(it.place, time);
    flash(it, size, own, sprites);
    balls(it, time, size, own, course, sprites);
    // Each kind has numbers of its own, and `round` is where something is on its way around the middle, from 0 to 1.
    let mut each = |counts: [u32; 4], first: u32, add: &dyn Fn(u32, f32, &mut Vec<Sprite>)| {
        (0..counts[few]).for_each(|index| add(own + first + index, index as f32 / counts[few] as f32, sprites));
    };
    each(PIECES, 64, &|own, round, sprites| piece(it, blows, size, own, round, screen, sprites));
    each(SPARKS, 128, &|own, _, sprites| spark(it, size, own, sprites));
    each(SPIKES, 448, &|own, round, sprites| spike(it, size, own, round, sprites));
    each(DUST, 512, &|own, round, sprites| dust(it, blows, size, own, round, sprites));
    each(FLAMES, 576, &|own, round, sprites| flame(it, blows, size, own, round, sprites));
    each(SPLINTERS, 640, &|own, _, sprites| splinter(it, size, own, sprites));
}

fn flash(it: &Blast, size: f32, own: u32, sprites: &mut Vec<Sprite>) {
    const LASTS: f32 = 0.17;
    let left = 1.0 - it.since / LASTS;
    if left > 0.0 {
        let wide = size * (11.0 - 4.0 * left);
        let there = left.powf(1.4) * share(0.0, 0.012, it.since);
        sprites.push(Sprite { place: it.place + Vec3::Y * 0.9 * size, wide, along: Vec3::Y * wide, kind: FLASH, look: vec4(there, luck(own, 2), 1.0, 0.0) });
    }
}

/// The balls of fire that become a tower of smoke. What another explosion has set off has only one, or a row of
/// them would be too much to draw.
fn balls(it: &Blast, now: f32, size: f32, own: u32, course: &[[f32; 3]], sprites: &mut Vec<Sprite>) {
    let mut add = |since: f32, size: f32, beside: Vec3, view: bool| {
        if since <= 0.0 {
            return;
        }
        let time = since / size.sqrt();
        let [picture, reach, high] = grown(course, time);
        let there = share(0.0, 0.02, since) * (1.0 - share(STAYS[0], STAYS[1], since));
        // Smoke goes on rising and growing after the last picture. The wind takes its top along sooner than its foot.
        let late = (time - course[course.len() - 1][0]).max(0.0);
        let drifts = taken(it.place, now - since, now) * along(0.5, since);
        let wide = size * reach * (1.0 + 0.11 * late);
        let kind = (BURST + f32::from(view)) * if luck(own, 4) < 0.5 { 1.0 } else { -1.0 } * if view { 1.0 } else { -1.0 };
        sprites.push(Sprite {
            place: it.ground + beside + Vec3::Y * (size * high + 1.1 * late) + 0.65 * drifts,
            wide,
            along: Vec3::Y * wide + 0.35 * drifts,
            kind,
            // How much of its foot has gone, as it rises from the ground, takes the place of how black it is.
            look: vec4(there, share(2.4, 8.5, since), exposed(since), picture),
        });
    };
    let (large, first) = (LARGE * size * it.ball, luck(own, 3) < 0.5);
    add(it.since, large, Vec3::ZERO, first);
    if it.link > 0 {
        return;
    }
    let round = TAU * luck(own, 5);
    for (index, [waits, share, beside, above]) in LATER.into_iter().enumerate() {
        let round = round + index as f32 * (2.4 + 1.2 * luck(own, 6));
        let beside = vec3(round.cos() * beside, above, round.sin() * beside) * size;
        add(it.since - waits, large * share, beside, first == (index == 1));
    }
}

/// How bright a film shows a ball of fire after so many seconds. In the first moment it has no colour at all. Then
/// the lens closes, or it would be pale for as long as it is large, and deep orange only once it is over.
fn exposed(since: f32) -> f32 {
    1.03 - 0.22 * share(0.05, 0.26, since) + 0.08 * share(0.7, 1.4, since)
}

/// Bright spikes that shoot out of it in the first moment.
fn spike(it: &Blast, size: f32, own: u32, round: f32, sprites: &mut Vec<Sprite>) {
    let some = |number: u32| luck(own, number);
    let lasts = 0.20 + 0.22 * some(1);
    let age = it.since / lasts;
    if age >= 1.0 {
        return;
    }
    let (round, steep) = (TAU * (round + 0.06 * some(2)), 0.05 + 1.35 * some(3).powf(0.8));
    let way = vec3(round.cos() * steep.cos(), steep.sin(), round.sin() * steep.cos());
    let far = size * (9.0 + 10.0 * some(4)) * (1.0 - (-it.since / 0.085).exp());
    let long = size * (0.6 + 3.2 * (1.0 - age) * some(5));
    let there = (1.0 - age).powf(0.8);
    sprites.push(Sprite { place: it.place + way * far, wide: size * (0.03 + 0.05 * some(6)), along: way * long, kind: EMBER, look: vec4(there, 0.0, 1.0, 0.0) });
}

/// Flames that run out over the ground with burning fuel.
fn flame(it: &Blast, blows: Vec3, size: f32, own: u32, round: f32, sprites: &mut Vec<Sprite>) {
    let some = |number: u32| luck(own, number);
    let lasts = 1.0 + 1.1 * some(1);
    let age = it.since / lasts;
    if age >= 1.0 {
        return;
    }
    let round = TAU * (round + 0.04 * some(2));
    let way = vec3(round.cos(), 0.0, round.sin());
    let way = (way - it.up * way.dot(it.up)).normalize_or(way);
    let far = size * (1.2 + (3.6 + 3.4 * some(3)) * (1.0 - (-it.since / 0.20).exp()));
    let high = size * (1.6 + 2.2 * some(4)) * share(0.0, 0.16, it.since) * (1.0 - 0.6 * age);
    let leans = (Vec3::Y + 0.35 * way * (1.0 - age) + 0.10 * blows).normalize();
    let there = share(0.0, 0.05, it.since) * (1.0 - share(0.55, 1.0, age));
    let kind = if some(5) < 0.5 { FIRE } else { FIRE_TOO } * if some(6) < 0.5 { 1.0 } else { -1.0 };
    let picture = it.since * FLICKERS * (TALL / high.max(0.5)).sqrt().clamp(0.8, 1.7) + PICTURES * some(7);
    sprites.push(Sprite {
        place: it.ground + way * far + leans * high * 0.42,
        wide: high * (0.36 + 0.12 * some(8)),
        along: leans * 0.5 * high,
        kind,
        look: vec4(there, 0.0, 1.05, picture.rem_euclid(PICTURES)),
    });
}

/// A black splinter that tumbles through the air and lies on the road for a while.
fn splinter(it: &Blast, size: f32, own: u32, sprites: &mut Vec<Sprite>) {
    let some = |number: u32| luck(own, number);
    let lasts = 1.6 + 2.6 * some(1);
    let age = it.since / lasts;
    if age >= 1.0 {
        return;
    }
    let (round, up) = (TAU * some(2), some(3));
    let fast = size.sqrt() * (7.0 + 25.0 * some(4) * some(4));
    let goes = vec3(round.cos() * (1.0 - 0.65 * up), 0.15 + 0.95 * up, round.sin() * (1.0 - 0.65 * up)) * fast;
    let (place, velocity) = thrown(it.place, goes, (it.ground, it.up), it.since, 0.25);
    // It stops to turn where it comes to rest.
    let turns = (4.0 + 14.0 * some(5)) * if velocity == Vec3::ZERO { 1.0 } else { it.since } + TAU * some(6);
    let long = 0.03 + 0.17 * some(7) * some(7);
    let wide = long * (0.25 + 0.5 * some(8)) * (0.25 + 0.75 * (1.7 * turns).cos().abs());
    let there = share(0.0, 0.03, it.since) * (1.0 - share(0.8, 1.0, age));
    let hot = (1.0 - it.since / 0.9).max(0.0) * some(9);
    sprites.push(Sprite { place: place + it.up * 0.3 * long, wide, along: turned(turns, long), kind: CHIP, look: vec4(there, some(10), hot, 0.0) });
}

/// One of the burning pieces that it throws out, and the streak of fire and smoke that this has left behind on
/// its way.
fn piece(it: &Blast, blows: Vec3, size: f32, own: u32, round: f32, [right, up]: [Vec3; 2], sprites: &mut Vec<Sprite>) {
    let some = |number: u32| luck(own, number);
    let lasts = 0.7 + 0.9 * some(1);
    let round = TAU * (round + 0.05 * some(2));
    let steep = 0.25 + 1.05 * some(3);
    let fast = size.sqrt() * (13.0 + 12.0 * some(4));
    let goes = vec3(round.cos() * steep.cos(), steep.sin(), round.sin() * steep.cos()) * fast;
    let from = it.place + goes * 0.05;
    let at = |time: f32| thrown(from, goes, (it.ground, it.up), time, 0.3);
    let large = size * (0.17 + 0.17 * some(5));
    for index in 0..(it.since.min(lasts) / APART) as u32 + 1 {
        let then = index as f32 * APART;
        let own = own * 64 + index;
        let some = |number: u32| luck(own, number);
        let (since, stays) = (it.since - then, 1.1 + 0.9 * some(1));
        let age = since / stays;
        if !(0.0..1.0).contains(&age) {
            continue;
        }
        // It burns lower the longer it is on its way.
        let left = 1.0 - then / lasts;
        let (place, velocity) = at(then);
        let wild = vec3(some(2) - 0.5, some(3) - 0.5, some(4) - 0.5) * 0.7 * since;
        let place = place + wild + Vec3::Y * 0.4 * since + 0.5 * blows * since;
        let wide = large * (0.35 + 0.65 * left) * (0.7 + 2.6 * age.powf(0.8));
        // As long as the way to the next one, so that all of them are one streak.
        let along = velocity * (1.05 * APART);
        let along = vec2(along.dot(right), along.dot(up));
        let long = along.length() + 0.8 * wide;
        let along = (along.normalize_or(Vec2::Y) * long).extend(0.0);
        let there = 0.88 * share(0.0, 0.02, since) * (1.0 - age).powf(1.3) * (0.5 + 0.5 * left);
        let kind = if some(5) < 0.5 { SMOKE } else { -SMOKE };
        let picture = PICTURES * (0.22 + 0.74 * age.powf(0.45)).max(0.22 + 0.45 * (1.0 - left));
        sprites.push(Sprite { place, wide, along, kind, look: vec4(there, 0.95, 1.0, picture) });
    }
    let glows = 1.0 - share(0.7 * lasts, 2.2 * lasts, it.since);
    if glows > 0.0 {
        let (place, velocity) = at(it.since);
        sprites.push(Sprite { place, wide: 0.045 * size, along: velocity * 0.013 + Vec3::Y * 0.03, kind: EMBER, look: vec4(glows, 0.0, 0.4 + 0.5 * glows, 0.0) });
    }
}

fn spark(it: &Blast, size: f32, own: u32, sprites: &mut Vec<Sprite>) {
    let some = |number: u32| luck(own, number);
    let lasts = 0.5 + 2.1 * some(1) * some(1);
    let age = it.since / lasts;
    if age >= 1.0 {
        return;
    }
    let (round, up) = (TAU * some(2), some(3));
    let fast = size.sqrt() * (6.0 + 20.0 * some(4) * some(5));
    let goes = vec3(round.cos() * (1.0 - 0.6 * up), 0.12 + 0.95 * up, round.sin() * (1.0 - 0.6 * up)) * fast;
    let (place, velocity) = thrown(it.place, goes, (it.ground, it.up), it.since, 0.38);
    let there = (1.0 - age).powf(0.6);
    sprites.push(Sprite { place, wide: 0.011 + 0.017 * some(6), along: velocity * 0.015, kind: EMBER, look: vec4(there, 0.0, 1.0 - 0.7 * age, 0.0) });
}

/// Dust that runs outwards along the ground, fast at first.
fn dust(it: &Blast, blows: Vec3, size: f32, own: u32, round: f32, sprites: &mut Vec<Sprite>) {
    let some = |number: u32| luck(own, number);
    let age = it.since / (1.5 + 1.3 * some(1));
    if age >= 1.0 {
        return;
    }
    let round = TAU * (round + 0.03 * some(2));
    let way = vec3(round.cos(), 0.0, round.sin());
    let way = (way - it.up * way.dot(it.up)).normalize_or(way);
    let far = size * (1.6 + (7.5 + 4.5 * some(3)) * (1.0 - (-it.since / 0.30).exp()));
    let wide = size * (1.0 + 2.9 * age.sqrt());
    let high = wide * (0.36 + 0.16 * some(4));
    let place = it.ground + way * far + it.up * (0.72 * high) + 0.4 * blows * it.since;
    let there = 0.24 * share(0.0, 0.03, age) * (1.0 - age).powf(1.7);
    let kind = if some(5) < 0.5 { SMOKE } else { -SMOKE };
    sprites.push(Sprite { place, wide, along: turned(0.4 * (some(6) - 0.5), high), kind, look: vec4(there, 0.13, 0.0, PICTURES * (0.55 + 0.40 * age)) });
}

#[cfg(test)]
mod tests {
    use super::super::{simply, tests::{covered, jumps}};
    use super::*;

    #[test]
    fn an_explosion_begins_and_ends_with_nothing_and_nothing_pops_in_between() {
        let course = simply();
        let at = |since: f32| {
            let mut sprites = Vec::new();
            let blast = Blast { key: 3, place: Vec3::Y, ground: Vec3::ZERO, up: Vec3::Y, ball: 1.0, strong: 1.0, since, link: 0 };
            explosion(&blast, 40.0 + since, &course, [Vec3::X, Vec3::Y], &mut sprites);
            covered(&sprites)
        };
        // The last of the balls begins later than the first one.
        let over = STAYS[1] + LATER[1][0];
        assert!(at(0.0) < 1e-3 && at(1.0) > 20.0 && at(over) < 1e-3, "{} then {} then {}", at(0.0), at(1.0), at(over));
        assert!(jumps(over, at) < 0.12, "{}", jumps(over, at));
    }

    #[test]
    fn what_it_throws_jumps_on_the_ground_and_comes_to_rest() {
        let ground = (vec3(0.0, 3.0, 0.0), vec3(0.2, 1.0, 0.0).normalize());
        let at = |time: f32| thrown(vec3(0.0, 4.0, 0.0), vec3(5.0, 8.0, 2.0), ground, time, 0.35);
        let above = |time: f32| (at(time).0 - ground.0).dot(ground.1);
        assert!((0..400).all(|it| above(it as f32 * 0.02) > -1e-3));
        let (highest, again) = (above(0.8), (90..140).map(|it| above(it as f32 * 0.02)).fold(0.0, f32::max));
        assert!(highest > 3.0 && again > 0.2 && again < 0.4 * highest, "{highest} m, then {again} m");
        assert!(at(7.0).1 == Vec3::ZERO && at(7.0).0.distance(at(8.0).0) < 1e-6);
    }
}
