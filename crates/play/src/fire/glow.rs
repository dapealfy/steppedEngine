//! What fires and explosions shed on everything around them. Each lamp costs time in every pixel that it
//! reaches, so all that burns close together shares one, and so do explosions beside each other.

use std::f32::consts::TAU;

use glam::{Vec3, vec3};
use studio_core::Lamp;

use super::{Blast, Flame, ease};
use crate::{Play, STEP};

/// Closer to each other than this, in metres, things that burn have one lamp, and explosions another one.
const TOGETHER: [f32; 2] = [8.0, 16.0];
/// So many of both there are at most.
const MOST: [usize; 2] = [3, 2];

/// Something that shines: where, which colour, how far, and how much it counts when the middle of all that
/// shines beside it is looked for.
struct Light {
    place: Vec3,
    colour: Vec3,
    reach: f32,
    counts: f32,
}

/// One lamp for all lights that are close to each other, and no more than so many.
fn gathered(lights: impl Iterator<Item = Light>, together: f32, most: usize) -> Vec<Lamp> {
    let mut groups: Vec<Vec<Light>> = Vec::new();
    for it in lights {
        match groups.iter_mut().find(|group| group[0].place.distance(it.place) < together) {
            Some(group) => group.push(it),
            None => groups.push(vec![it]),
        }
    }
    let counts = |group: &[Light]| group.iter().map(|it| it.counts).sum::<f32>();
    groups.sort_by(|a, b| counts(b).total_cmp(&counts(a)));
    groups.truncate(most);
    let lamp = |group: Vec<Light>| {
        let whole = counts(&group).max(1e-3);
        let place = group.iter().map(|it| it.place * it.counts).sum::<Vec3>() / whole;
        // Four times as much of it looks twice as bright.
        let sum: Vec3 = group.iter().map(|it| it.colour).sum();
        let (all, own) = (sum.max_element().max(1e-6), group.iter().map(|it| it.colour.max_element().powi(2)).sum::<f32>().sqrt());
        let reach = group.iter().map(|it| it.reach + 0.5 * it.place.distance(place)).fold(0.0, f32::max);
        Lamp { starts: Lamp::ALWAYS, haze: 0.0, ..Lamp::new(place, sum * own / all, reach) }
    };
    groups.into_iter().map(lamp).collect()
}

/// A flame flickers in its own way.
fn of_flame(it: &Flame, time: f32) -> Light {
    let own = it.key as f32 * 2.4;
    let wave = |fast: f32| (time * fast + own * fast.fract() * 7.0).sin();
    let flickers = 0.80 + 0.12 * wave(11.3) + 0.09 * wave(17.9) * wave(3.7) + 0.07 * wave(29.1);
    let size = (it.along.length() + it.across.length()).clamp(0.3, 1.3);
    // As high as the middle of the flames, or what is right below would get all of it.
    let place = it.place + Vec3::Y * (0.75 + 0.55 * it.high);
    let bright = 17.0 * size * it.high.powf(0.8);
    Light { place, colour: vec3(1.0, 0.42, 0.13) * bright * flickers, reach: 9.0 + 8.0 * it.high.min(1.6), counts: bright }
}

/// A flash as white as the sun, and then the glow of the ball of fire, which gets redder and goes out.
fn of_blast(it: &Blast) -> Light {
    let flash = (-(it.since / 0.09).powi(2)).exp();
    let ball = (1.0 - ease(0.4, 3.0, it.since)) * ease(0.0, 0.08, it.since);
    let rolls = 0.88 + 0.12 * (TAU * 7.0 * it.since + it.key as f32).sin() * (TAU * 3.1 * it.since).cos();
    let red = ease(0.2, 2.2, it.since);
    let colour = vec3(1.0, 0.86, 0.66) * 210.0 * flash + vec3(1.0, 0.50 - 0.20 * red, 0.17 - 0.12 * red) * 58.0 * ball * rolls;
    let place = it.ground + Vec3::Y * (2.6 + 4.2 * ease(0.0, 1.8, it.since)) * it.strong.cbrt();
    Light { place, colour: colour * it.strong, reach: 60.0 * it.strong.sqrt(), counts: it.strong * (flash + ball) }
}

impl Play {
    /// What the fires shed on everything around them.
    pub fn firelight(&self) -> Vec<Lamp> {
        let blaze = self.blazes(self.behind / STEP);
        let flames = blaze.flames.iter().filter(|it| it.high > 0.01).map(|it| of_flame(it, self.time));
        let blasts = blaze.blasts.iter().filter(|it| it.since < 3.0).map(of_blast);
        let mut lamps = gathered(flames, TOGETHER[0], MOST[0]);
        lamps.extend(gathered(blasts, TOGETHER[1], MOST[1]));
        lamps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(x: f32, bright: f32) -> Light {
        Light { place: vec3(x, 1.0, 0.0), colour: vec3(1.0, 0.4, 0.1) * bright, reach: 10.0, counts: bright }
    }

    #[test]
    fn what_shines_side_by_side_shares_a_lamp() {
        let one = gathered([light(0.0, 20.0)].into_iter(), 8.0, 3)[0];
        assert!(one.place.x == 0.0 && (one.colour.x - 20.0).abs() < 1e-3 && one.reach == 10.0, "{one:?}");
        let four = gathered((0..4).map(|it| light(2.0 * it as f32, 20.0)), 8.0, 3);
        assert!(four.len() == 1 && (four[0].colour.x - 40.0).abs() < 1e-2 && (four[0].place.x - 3.0).abs() < 1e-3, "{four:?}");
        // The brightest of many are left.
        let many = gathered((0..9).map(|it| light(20.0 * it as f32, 1.0 + it as f32)), 8.0, 3);
        assert_eq!(many.iter().map(|it| it.place.x).collect::<Vec<_>>(), [160.0, 140.0, 120.0]);
    }
}
