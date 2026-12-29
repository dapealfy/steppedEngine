//! What one hears of the waves that one can surf: the roar of each of them, which runs along the shore with the place
//! where it breaks, the thud with which its lip comes down first, and the water that rushes along below a surfboard.

use glam::{Vec2, Vec3, Vec3Swizzles};
use studio_core::surf::{SPOTS, Spot};

use super::survey::Sum;
use super::{Hearing, Noise, Placing};
use crate::math::smoothing;
use crate::{Play, STEP};

/// What they sound like, by its name in the library, and a key that nothing else has: a wave that breaks is a waterfall
/// that comes along, and below the board runs a brook.
const ROARS: (&str, u64) = ("falls", 901);
const RUSHES: (&str, u64) = ("stream", 902);
/// How loud a wave of so many metres is from close by, in decibels, and so many metres away it has lost half of its
/// power. A waterfall is higher, so it is played slower.
const LOUD: (f32, f32) = (6.0, 2.4);
const CARRIES: f32 = 13.0;
const DEEPER: f32 = 0.70;
/// Further away from the place where they break nobody hears more than the sea, in metres.
const REACH: f32 = 420.0;
/// The first lip that comes down: how loud that is, up to how many hertz one hears it, and how much slower it is than a
/// stone that falls into the water.
const THUDS: (f32, f32, f32) = (9.0, 1100.0, 0.44);
/// In the barrel: so many decibels louder, and nothing above so many hertz.
const INSIDE: (f32, f32) = (5.0, 2400.0);

/// What is heard of them from one moment to the next.
#[derive(Default)]
pub struct Breakers {
    /// How strong the roar and the water below the board are, and how far he is inside of a wave.
    roar: f32,
    rush: f32,
    within: f32,
    /// The last wave that has begun to break at each beach.
    begun: [Option<i32>; SPOTS.len()],
}

/// How strong the roar of the waves at a beach is for somebody there, and where it comes from.
fn roar(spot: &Spot, eye: Vec3, sea: f32, time: f32, sum: &mut Sum) {
    for it in spot.rollers(time).iter().filter(|it| it.broken[0] > 0.0) {
        // On the sand there is not much left of it.
        let left = (it.at / 45.0).clamp(0.0, 1.0);
        let strong = left * (it.high / LOUD.1).powf(1.5);
        for side in 0..2 {
            let far = it.broken[side].min(spot.half);
            // At its end nothing falls down any more.
            let falls = if it.broken[side] < spot.half { 1.0 } else { 0.35 };
            for (share, strong) in [(1.0, falls * strong), (0.5, 0.30 * strong)] {
                let right = it.peak + [-1.0, 1.0][side] * share * far;
                let offset = spot.world(Vec2::new(right, it.at)) - eye.xz();
                let metres = offset.length().hypot(eye.y - sea);
                sum.add(offset, metres, strong * CARRIES * CARRIES / (metres * metres + CARRIES * CARRIES));
            }
        }
    }
}

impl Hearing {
    /// All of that for somebody at `eye` who looks along `ahead`.
    pub(super) fn breakers(&mut self, play: &Play, (eye, ahead): (Vec3, Vec2), seconds: f32) -> [Option<Noise>; 2] {
        let land = &play.around.land;
        let time = play.time - play.behind + STEP;
        let mut sum = Sum::default();
        if let Some(sea) = land.sea.filter(|_| land.swell.coasts) {
            for (index, spot) in SPOTS.iter().enumerate() {
                let own = spot.own(eye.xz());
                let away = own.distance(Vec2::new(own.x.clamp(-spot.half, spot.half), spot.breaks.min(own.y.max(0.0))));
                if away > REACH {
                    self.breakers.begun[index] = None;
                    continue;
                }
                roar(spot, eye, sea, time, &mut sum);
                let newest = spot.rollers(time).into_iter().filter(|it| it.broken[0] > 0.0).max_by_key(|it| it.number);
                let Some(it) = newest else { continue };
                if self.breakers.begun[index].replace(it.number).is_some_and(|before| before < it.number) {
                    let place = spot.world(Vec2::new(it.peak, it.at));
                    let (level, clear, pitch) = THUDS;
                    self.call_near("splash", Vec3::new(place.x, sea + 0.5, place.y), level + 6.0 * (it.high / LOUD.1).log2(), clear, pitch, 4.0);
                }
            }
        }
        let ears = &mut self.breakers;
        let board = play.surf_rush();
        ears.within += (f32::from(board.is_some_and(|it| it.covered)) - ears.within) * smoothing(seconds, 0.15);
        ears.roar += (sum.power - ears.roar) * smoothing(seconds, 0.25);
        let roars = (ears.roar > 1e-4).then(|| {
            let from = sum.placing(LOUD.0, ahead);
            let level = LOUD.0 + 10.0 * ears.roar.log10() + INSIDE.0 * ears.within;
            let clear = from.clear + (from.clear.min(INSIDE.1) - from.clear) * ears.within;
            // In there it comes from all around.
            let (side, width) = (from.side * (1.0 - 0.7 * ears.within), from.width + (1.0 - from.width) * ears.within);
            Noise { key: ROARS.1, sound: ROARS.0, placing: Placing { level, side, width, clear, pitch: DEEPER } }
        });
        // Nothing rushes below a board that is in the air.
        let fast = board.map_or(0.0, |it| (it.speed / 8.0).min(1.25));
        let turns = board.map_or(0.0, |it| it.turns);
        let goal = if fast > 0.0 { 10_f32.powf(0.1 * (-15.0 + 16.0 * fast + 5.0 * turns)) } else { 0.0 };
        ears.rush += (goal - ears.rush) * smoothing(seconds, 0.07);
        let rushes = (ears.rush > 1e-4).then(|| {
            let placing = Placing { level: 10.0 * ears.rush.log10(), side: 0.0, width: 0.5, clear: 5200.0 + 5000.0 * fast, pitch: 1.05 + 0.32 * fast };
            Noise { key: RUSHES.1, sound: RUSHES.0, placing }
        });
        [roars, rushes]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_roar_goes_along_the_shore_with_the_wave() {
        // Somebody in the water, between the peak of the long beach and its right end.
        let spot = &SPOTS[0];
        let eye = |right: f32| {
            let at = spot.world(Vec2::new(right, 120.0));
            Vec3::new(at.x, 1.0, at.y)
        };
        let power = |eye: Vec3, time: f32| {
            let mut sum = Sum::default();
            roar(spot, eye, 0.0, time, &mut sum);
            sum.power
        };
        let heard: Vec<f32> = (0..250).map(|it| power(eye(60.0), 5000.0 + 0.1 * it as f32)).collect();
        let (least, most) = heard.iter().fold((f32::MAX, 0.0_f32), |(a, b), it| (a.min(*it), b.max(*it)));
        assert!(most > 0.35 && most > 2.5 * least, "from {least} to {most}");
        // From the town it is no more than a murmur.
        let town = spot.world(Vec2::new(0.0, -300.0));
        let far = (0..250).map(|it| power(Vec3::new(town.x, 12.0, town.y), 5000.0 + 0.1 * it as f32)).fold(0.0, f32::max);
        assert!(far < 0.02, "{far}");
    }
}
