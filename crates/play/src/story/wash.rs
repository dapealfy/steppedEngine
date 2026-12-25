//! What the water does where somebody washes their hands in it: drops fly as they go in, rings run
//! away from them, and once they are out they drip.

use glam::{Quat, Vec3, vec3};

use crate::land::Land;
use crate::water::{self, Dip, Splasher};

/// Half of a hand: across it, through it, and along the fingers.
const HALF: Vec3 = vec3(0.045, 0.02, 0.09);
/// What each of them is called among everything that is in the water. Legs and hips come before
/// them, and cars after them.
const KEYS: [u32; 2] = [4, 5];
/// So many drops fall in the first second from a hand that comes out of the water, and seconds
/// until about a third of its water is left.
const DRIPS: f32 = 13.0;
const DRIES: f32 = 1.4;
/// A hand never moves as fast as this, in metres a second: the film has cut to somewhere else.
const JUMPS: f32 = 6.0;

/// Where a hand is.
#[derive(Clone, Copy, Debug)]
pub struct Hand {
    pub middle: Vec3,
    pub turn: Quat,
    /// The ends of the four fingers.
    pub tips: [Vec3; 4],
}

impl Hand {
    fn lowest(&self) -> Vec3 {
        self.tips.into_iter().min_by(|a, b| a.y.total_cmp(&b.y)).unwrap_or(self.middle)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Wet {
    /// Where its middle was at the last step, and whether its fingers were in the water.
    before: Option<(Vec3, bool)>,
    /// From 1 in the water to 0 once it is dry.
    share: f32,
    /// Drops that are still to fall, less than one.
    owed: f32,
}

impl Wet {
    /// The hand has got there in so many seconds, where the water stands so high.
    fn go_on(&mut self, hand: &Hand, level: f32, splasher: &mut Splasher, seconds: f32) {
        let tip = hand.lowest();
        let inside = tip.y < level;
        let (before, was) = self.before.replace((hand.middle, inside)).unwrap_or((hand.middle, inside));
        let velocity = (hand.middle - before) / seconds.max(1e-3);
        if velocity.length() > JUMPS {
            (self.share, self.owed) = (f32::from(inside), 0.0);
            return;
        }
        if inside && !was {
            // The faster it goes in, the more is thrown to all sides.
            let falls = (-velocity.y).clamp(0.1, 1.0);
            for _ in 0..(4.0 + 22.0 * falls) as usize {
                let round = Quat::from_rotation_y(splasher.between(0.0, std::f32::consts::TAU));
                let way = round * Vec3::X * splasher.between(0.12, 0.55) + Vec3::Y * splasher.between(0.35, 0.8 + falls);
                let from = tip.with_y(level) + round * Vec3::X * splasher.between(0.01, 0.05);
                let size = splasher.between(0.012, 0.030);
                splasher.throw(from, way, size, level);
            }
        }
        if inside {
            self.share = 1.0;
            // Hands that rub each other at the surface stir it, and further down nobody sees it.
            let deep = (level - hand.middle.y).max(0.0);
            self.owed += 16.0 * velocity.length().min(1.0) * (1.0 - deep / 0.08).max(0.0) * seconds;
        } else {
            self.owed += DRIPS * self.share * self.share * seconds;
            self.share *= (-seconds / DRIES).exp();
        }
        while self.owed >= 1.0 {
            self.owed -= 1.0;
            let size = splasher.between(0.009, 0.016);
            if inside {
                let way = vec3(splasher.between(-0.3, 0.3), splasher.between(0.3, 0.75), splasher.between(-0.3, 0.3));
                splasher.throw(hand.middle.with_y(level), way, size, level);
            } else {
                // From the lower ones of its fingers.
                let [one, two] = [0, 1].map(|_| hand.tips[((splasher.luck() * 4.0) as usize).min(3)]);
                let from = if one.y < two.y { one } else { two };
                splasher.throw(from - Vec3::Y * 0.006, 0.6 * velocity.clamp_length_max(0.4), size, level);
            }
        }
    }
}

/// Both hands of somebody who washes them, the left one first.
#[derive(Clone, Debug, Default)]
pub struct Wash {
    hands: Option<[Hand; 2]>,
    wet: [Wet; 2],
}

impl Wash {
    /// They are there now, at a time of the sea and so many seconds after the last step. Without
    /// them it is over.
    pub fn go_on(&mut self, hands: Option<[Hand; 2]>, land: &Land, splasher: &mut Splasher, (time, seconds): (f32, f32)) {
        self.hands = hands;
        let Some(hands) = hands else {
            self.wet = Default::default();
            return;
        };
        for (hand, wet) in hands.iter().zip(&mut self.wet) {
            if let Some(level) = water::surface(land, hand.middle, time) {
                wet.go_on(hand, level, splasher, seconds);
            }
        }
    }

    /// What of them is in the water.
    pub fn dips(&self, land: &Land, time: f32) -> impl Iterator<Item = Dip> {
        let both = self.hands.into_iter().flatten().zip(KEYS);
        both.filter_map(move |(it, key)| water::dip(key, land, (it.middle, it.turn), HALF, time))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(height: f32) -> Hand {
        let middle = vec3(3.0, height + 0.08, 0.0);
        Hand { middle, turn: Quat::IDENTITY, tips: [0.0, 0.01, 0.02, 0.03].map(|it| vec3(3.0 + it, height + it, 0.0)) }
    }

    /// How many drops fly while a hand moves evenly from one height to another above the water.
    fn thrown(wet: &mut Wet, splasher: &mut Splasher, (from, to): (f32, f32), seconds: f32) -> usize {
        let steps = (60.0 * seconds) as usize;
        splasher.thrown.clear();
        for step in 1..=steps {
            wet.go_on(&at(from + (to - from) * step as f32 / steps as f32), 0.0, splasher, 1.0 / 60.0);
        }
        splasher.thrown.len()
    }

    #[test]
    fn hands_splash_as_they_go_in_and_drip_afterwards() {
        let (mut wet, mut splasher) = (Wet::default(), Splasher::default());
        assert_eq!(thrown(&mut wet, &mut splasher, (0.3, 0.05), 0.5), 0, "a dry hand drips");
        let goes_in = thrown(&mut wet, &mut splasher, (0.05, -0.10), 0.3);
        assert!((8..30).contains(&goes_in), "{goes_in}");
        assert!(splasher.thrown.iter().all(|it| it.place.y >= 0.0 && it.velocity.y > 0.0));
        thrown(&mut wet, &mut splasher, (-0.10, 0.02), 0.2);
        let first = thrown(&mut wet, &mut splasher, (0.02, 0.3), 1.0);
        assert!((4..14).contains(&first), "{first}");
        assert!(splasher.thrown.iter().all(|it| it.place.y > 0.0 && it.size < 0.02));
        let then = thrown(&mut wet, &mut splasher, (0.3, 0.3), 2.0);
        assert!(then < first, "{then} after {first}");
        assert_eq!(thrown(&mut wet, &mut splasher, (0.3, 0.3), 20.0) / 3, 0);
    }

    #[test]
    fn nothing_flies_when_the_film_cuts() {
        let (mut wet, mut splasher) = (Wet::default(), Splasher::default());
        wet.go_on(&at(0.5), 0.0, &mut splasher, 1.0 / 60.0);
        wet.go_on(&at(-0.1), 0.0, &mut splasher, 1.0 / 60.0);
        assert!(splasher.thrown.is_empty());
    }
}
