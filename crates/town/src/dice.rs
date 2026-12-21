//! Randomness that comes out the same every time.

use glam::Vec2;

/// Numbers that follow from a seed. Whoever needs some of their own takes a
/// fork, so that nobody's luck depends on how often others have rolled.
#[derive(Clone, Copy, Debug)]
pub struct Dice(u64);

fn mixed(mut value: u64) -> u64 {
    value = (value ^ value >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ value >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ value >> 31
}

impl Dice {
    pub fn new(seed: u32) -> Self {
        Self(mixed(
            u64::from(seed).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x1234_5678_9abc,
        ))
    }

    /// Numbers of their own for one purpose. It does not matter how often these
    /// dice were rolled if every fork is taken before.
    pub fn fork(&self, purpose: u32) -> Self {
        Self(mixed(self.0 ^ u64::from(purpose).wrapping_mul(0xd6e8_feb8_6659_fd93)))
    }

    pub fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        (mixed(self.0) >> 32) as u32
    }

    /// From 0 to 1.
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1 << 24) as f32
    }

    pub fn range(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.unit()
    }

    /// A whole number from 0 up to, but not including, `count`.
    pub fn below(&mut self, count: usize) -> usize {
        ((self.unit() * count as f32) as usize).min(count.saturating_sub(1))
    }

    /// Whether something happens that is this likely.
    pub fn chance(&mut self, likely: f32) -> bool {
        self.unit() < likely
    }

    pub fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }

    /// One of several things, each as likely as its weight says.
    pub fn weigh<T: Copy>(&mut self, from: &[(T, f32)]) -> T {
        let whole: f32 = from.iter().map(|it| it.1.max(0.0)).sum();
        let mut left = self.unit() * whole;
        for &(thing, weight) in from {
            left -= weight.max(0.0);
            if left < 0.0 {
                return thing;
            }
        }
        from[from.len() - 1].0
    }

    /// One side or the other.
    pub fn sign(&mut self) -> f32 {
        if self.chance(0.5) { 1.0 } else { -1.0 }
    }

    /// Seeds for a place, so that what stands there stays the same while other
    /// things around it change.
    pub fn at(place: Vec2, seed: u32) -> Self {
        let cell = (place * 2.0).round();
        let (x, y) = (cell.x as i32 as u32, cell.y as i32 as u32);
        Self::new(seed ^ x.wrapping_mul(0x8da6_b343) ^ y.wrapping_mul(0xd816_3841))
    }

    pub fn seed(&mut self) -> u32 {
        self.next()
    }
}
