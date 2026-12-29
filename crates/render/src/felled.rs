//! Trees that somebody has knocked over in Play. The GPU grows every tree anew in each
//! frame, so it is told which of them lie on the ground or are on their way down, and
//! tips those over as it grows them: see `show` in grow.wgsl.

use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec2, Vec3, vec2};

/// So many of them lie around at most. Matches grow.wgsl.
pub const MOST: usize = 64;

/// A tree that does not stand: where it grows, and how it is turned around that place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Felled {
    pub place: Vec3,
    pub tip: Quat,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Lying {
    /// East and south.
    place: Vec2,
    _pad: [f32; 2],
    tip: [f32; 4],
}

/// What the shader is told about them. Matches grow.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct List {
    /// All of them are within `reach` of this place, so that nothing else has to look
    /// for itself among them.
    around: Vec2,
    reach: f32,
    count: u32,
    trees: [Lying; MOST],
}

impl List {
    pub fn of(trees: &[Felled]) -> Self {
        let trees = &trees[..trees.len().min(MOST)];
        let flat = |it: &Felled| vec2(it.place.x, it.place.z);
        let (low, high) = trees.iter().map(flat).fold((Vec2::MAX, Vec2::MIN), |(low, high), it| (low.min(it), high.max(it)));
        let around = if trees.is_empty() { Vec2::ZERO } else { 0.5 * (low + high) };
        let mut list = Self { around, reach: 0.5 * (high - low).max(Vec2::ZERO).length() + 1.0, count: trees.len() as u32, ..Self::zeroed() };
        for (slot, it) in list.trees.iter_mut().zip(trees) {
            *slot = Lying { place: flat(it), _pad: [0.0; 2], tip: it.tip.to_array() };
        }
        list
    }
}

#[cfg(test)]
mod tests {
    use glam::vec3;

    use super::*;

    #[test]
    fn all_of_them_are_within_reach() {
        let none = List::of(&[]);
        assert_eq!((none.count, none.reach), (0, 1.0));
        let trees: Vec<Felled> = (0..70).map(|it| Felled { place: vec3(100.0 + 3.0 * it as f32, 5.0, -40.0 - it as f32), tip: Quat::IDENTITY }).collect();
        let list = List::of(&trees);
        assert_eq!(list.count as usize, MOST);
        let far = list.trees.iter().map(|it| it.place.distance(list.around)).fold(0.0, f32::max);
        assert!(far < list.reach && list.reach < far + 1.5, "{far} of {}", list.reach);
        assert_eq!(size_of::<List>(), 16 + 32 * MOST);
    }
}
