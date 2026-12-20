//! The terrain on screen, and the draft that stands in for it while it changes.

use studio_core::{Gpu, HeightField, Layer, Scene, Terrain};

/// Height samples along each side of a draft. Few enough to follow a slider.
const DRAFT_RESOLUTION: u32 = 1025;
/// How many layers of a full terrain are built in one frame. More would finish
/// sooner, but the window would stutter meanwhile.
const STEPS_PER_FRAME: usize = 1;

pub struct Ground {
    terrain: Terrain,
    draft: Terrain,
    /// Whether the draft is shown.
    drafting: bool,
    /// Whether the newest heights are those of the draft.
    drafted: bool,
}

impl Ground {
    pub fn new(gpu: &Gpu, scene: &Scene) -> Self {
        let mut ground = Self {
            terrain: Terrain::new(gpu, scene.size, scene.resolution()),
            draft: Terrain::new(gpu, scene.size, DRAFT_RESOLUTION),
            drafting: false,
            drafted: false,
        };
        ground.finish(gpu, &scene.layers);
        ground
    }

    /// The maps to draw.
    pub fn shown(&self) -> &Terrain {
        if self.drafting {
            &self.draft
        } else {
            &self.terrain
        }
    }

    /// The newest heights that have come back from the GPU.
    pub fn heights(&self) -> &HeightField {
        if self.drafted {
            self.draft.heights()
        } else {
            self.terrain.heights()
        }
    }

    /// The full terrain, if it is up to date in every way.
    pub fn finished(&self, layers: &[Layer]) -> Option<&Terrain> {
        let current = self.terrain.shows(layers) && !self.terrain.heights_pending();
        current.then_some(&self.terrain)
    }

    /// Follows the layers a little further. Painted ground keeps up with the
    /// brush. Anything else shows as a draft while it is dragged, because the
    /// full terrain would be out of date before it is done. Returns whether
    /// there is more to come.
    pub fn follow(&mut self, gpu: &Gpu, layers: &[Layer], dragging: bool) -> bool {
        if !self.terrain.touch_up(gpu, layers) && !dragging {
            self.terrain.build_some(gpu, layers, STEPS_PER_FRAME);
        }
        self.drafting = !self.terrain.shows(layers);
        if self.drafting {
            self.draft.build(gpu, layers);
        }
        let shown = if self.drafting {
            &mut self.draft
        } else {
            &mut self.terrain
        };
        // Until the heights of one have arrived, those of the other are closer.
        if shown.take_heights(gpu) || !shown.heights_pending() {
            self.drafted = self.drafting;
        }
        self.drafting || shown.heights_pending()
    }

    /// Builds the full terrain at once and waits for its heights.
    pub fn finish(&mut self, gpu: &Gpu, layers: &[Layer]) -> &Terrain {
        self.terrain.build(gpu, layers);
        self.terrain.heights_now(gpu);
        (self.drafting, self.drafted) = (false, false);
        &self.terrain
    }
}
