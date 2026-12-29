//! Walls of rock in steep ground: a layer that breaks the slopes below it into faces, with
//! ledges between them.

use serde::{Deserialize, Serialize};

use crate::{Setting, Unit};

/// Hard beds of rock stand as walls and the soft ones between them weather back into ledges.
/// Joints split the walls into buttresses and blocks, and what falls off them lies at their feet.
/// Rules that keep it to steep ground belong to it: on level ground it only makes steps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cliffs {
    /// How high the highest walls are.
    pub height: f32,
    /// How much of its rise a slope puts into walls, from 0 to 1. The rest is left for the ledges.
    pub steepness: f32,
    /// How wide the largest buttresses are.
    pub blocks: f32,
    /// How much rubble lies at the foot of the walls, from 0 to 1.
    pub rubble: f32,
}

impl Default for Cliffs {
    fn default() -> Self {
        Self { height: 26.0, steepness: 0.62, blocks: 44.0, rubble: 0.6 }
    }
}

impl Cliffs {
    /// Every number that shapes them.
    pub fn settings(&mut self) -> Vec<Setting<'_>> {
        use Unit::{Metres, Share};
        let share = 0.0..=1.0;
        vec![
            Setting::new("Height", Metres, 4.0..=150.0, &mut self.height, "Of the highest walls"),
            Setting::new(
                "Steepness",
                Share,
                share.clone(),
                &mut self.steepness,
                "How much of its rise a slope puts into walls, and leaves to ledges",
            ),
            Setting::new("Blocks", Metres, 6.0..=200.0, &mut self.blocks, "Width of the largest buttresses"),
            Setting::new("Rubble", Share, share, &mut self.rubble, "What lies at the foot of the walls"),
        ]
    }

    /// The numbers that its pass reads, in the order of cliffs.wgsl.
    pub(crate) fn parameters(&self) -> [f32; 4] {
        [self.height, self.steepness.clamp(0.0, 0.95), self.blocks, self.rubble]
    }
}
