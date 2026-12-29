//! What rain and time leave of a mountain: a layer that cuts ravines into the
//! ground below it.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::{Setting, Unit};

/// Ravines that run down from a summit, with ridges between them, steps of
/// rock in their walls and knobs of rock on the ground between. Erosion works
/// on a coarse grid and leaves smooth cones; this is what a mountain shows from
/// close by.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ravines {
    /// The summit that they run down from.
    pub centre: Vec2,
    /// From the summit to where the last of them ends.
    pub radius: f32,
    /// How many large ones there are, all the way round.
    pub count: f32,
    /// How deep the large ones are cut.
    pub depth: f32,
    /// Height of the steps of rock in their walls and across the slopes.
    pub cliffs: f32,
    /// How high the knobs of rock stand on the ground between them.
    pub knobs: f32,
}

impl Default for Ravines {
    fn default() -> Self {
        Self {
            centre: Vec2::ZERO,
            radius: 600.0,
            count: 8.0,
            depth: 45.0,
            cliffs: 22.0,
            knobs: 5.0,
        }
    }
}

impl Ravines {
    /// Every number that shapes them.
    pub fn settings(&mut self) -> Vec<Setting<'_>> {
        use Unit::Metres;
        vec![
            Setting::new(
                "Radius",
                Metres,
                50.0..=6000.0,
                &mut self.radius,
                "From the summit to their end",
            ),
            Setting::new(
                "Count",
                Unit::None,
                3.0..=24.0,
                &mut self.count,
                "How many large ones run down",
            ),
            Setting::new(
                "Depth",
                Metres,
                0.0..=300.0,
                &mut self.depth,
                "Of the large ones",
            ),
            Setting::new(
                "Cliffs",
                Metres,
                0.0..=120.0,
                &mut self.cliffs,
                "Height of the steps of rock",
            ),
            Setting::new(
                "Knobs",
                Metres,
                0.0..=40.0,
                &mut self.knobs,
                "Height of the knobs of rock",
            ),
        ]
    }

    /// The numbers that its pass reads, in the order of ravines.wgsl.
    pub(crate) fn parameters(&self) -> ([f32; 4], [f32; 4]) {
        (
            [self.centre.x, self.centre.y, self.radius, self.count],
            [self.depth, self.cliffs, self.knobs, 0.0],
        )
    }
}
