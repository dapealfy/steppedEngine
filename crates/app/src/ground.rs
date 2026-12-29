//! The terrain on screen with its lakes, and the draft that stands in for it
//! while it changes.

use std::sync::Arc;

use studio_core::{
    Gpu, HeightField, Id, Lake, Network, Pool, River, Road, Scene, Terrain, Waterfall,
};
use studio_render::Settled;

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
    /// Goes up whenever other heights become the newest.
    revision: u64,
    lakes: Lakes,
    /// The roads and the water of the scene, and what follows from them.
    roads: (Vec<Road>, Vec<River>, Vec<Waterfall>),
    network: Arc<Network>,
}

/// The water in the lakes, and what it was worked out from.
#[derive(Default)]
struct Lakes {
    lakes: Vec<Lake>,
    sea: Option<f32>,
    revision: u64,
    /// One for each lake that isn't dry.
    ids: Vec<Id>,
    pools: Vec<Pool>,
}

impl Ground {
    pub fn new(gpu: &Gpu, scene: &Scene) -> Self {
        let mut ground = Self {
            terrain: Terrain::new(gpu, scene.size, scene.resolution()),
            draft: Terrain::new(gpu, scene.size, DRAFT_RESOLUTION),
            drafting: false,
            drafted: false,
            revision: 0,
            lakes: Lakes::default(),
            roads: Default::default(),
            network: Arc::default(),
        };
        ground.finish(gpu, scene);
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

    /// Goes up whenever the heights change.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Where the roads run and meet.
    pub fn network(&self) -> &Arc<Network> {
        &self.network
    }

    /// How far the erosion that the full terrain waits for has got, from 0 to 1.
    pub fn eroding(&self) -> Option<f32> {
        self.terrain.eroding()
    }

    /// Brings the roads and the sea, which erosion needs to know, up to date
    /// with the scene.
    fn follow_roads(&mut self, scene: &Scene) {
        self.terrain.flood(scene.sea);
        self.draft.flood(scene.sea);
        if self.current(scene) && self.network.size == scene.size {
            return;
        }
        self.roads = (
            scene.roads.clone(),
            scene.rivers.clone(),
            scene.waterfalls.clone(),
        );
        self.network = Arc::new(Network::of(scene));
        self.terrain.lay(&self.network);
        self.draft.lay(&self.network);
    }

    /// Whether the network shows the roads and the water of a scene.
    fn current(&self, scene: &Scene) -> bool {
        let (roads, rivers, falls) = &self.roads;
        *roads == scene.roads && *rivers == scene.rivers && *falls == scene.waterfalls
    }

    /// The water in the lakes.
    pub fn pools(&self) -> &[Pool] {
        &self.lakes.pools
    }

    /// The water of one lake, unless it is dry.
    pub fn pool(&self, lake: Id) -> Option<&Pool> {
        let mut ids = self.lakes.ids.iter();
        let index = ids.position(|&id| id == lake)?;
        Some(&self.lakes.pools[index])
    }

    /// Fills the lakes again if they or the ground have changed.
    fn fill_lakes(&mut self, scene: &Scene) {
        let known = &self.lakes;
        let current = (&known.lakes, known.sea, known.revision);
        if current == (&scene.lakes, scene.sea, self.revision) {
            return;
        }
        let fill = |lake: &Lake| Some((lake.id, lake.fill(self.heights(), scene.sea)?));
        let (ids, pools) = scene.lakes.iter().filter_map(fill).unzip();
        self.lakes = Lakes {
            lakes: scene.lakes.clone(),
            sea: scene.sea,
            revision: self.revision,
            ids,
            pools,
        };
    }

    /// The full terrain, if it is up to date in every way.
    pub fn finished(&self, scene: &Scene) -> Option<&Terrain> {
        let current = self.terrain.shows(&scene.layers)
            && self.current(scene)
            && !self.terrain.heights_pending();
        current.then_some(&self.terrain)
    }

    /// Follows the scene a little further. Painted ground keeps up with the
    /// brush. Anything else shows as a draft while it is dragged, because the
    /// full terrain would be out of date before it is done. Returns whether
    /// there is more to come.
    pub fn follow(&mut self, gpu: &Gpu, scene: &Scene, dragging: bool) -> bool {
        self.follow_roads(scene);
        let layers = &scene.layers;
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
        let came = shown.take_heights(gpu);
        let pending = shown.heights_pending();
        if came || (!pending && self.drafted != self.drafting) {
            self.drafted = self.drafting;
            self.revision += 1;
        }
        self.fill_lakes(scene);
        self.drafting || pending
    }

    /// Levels the full terrain for the towns, once these stand on it. Returns whether that changed anything.
    pub fn level(&mut self, gpu: &Gpu, settled: &Settled) -> bool {
        let changed = settled.levelled().is_some_and(|to| self.terrain.level(gpu, to));
        self.revision += u64::from(changed);
        changed
    }

    /// Builds the full terrain at once and waits for its heights.
    pub fn finish(&mut self, gpu: &Gpu, scene: &Scene) -> &Terrain {
        self.follow_roads(scene);
        self.terrain.build(gpu, &scene.layers);
        self.terrain.heights_now(gpu);
        (self.drafting, self.drafted) = (false, false);
        self.revision += 1;
        self.fill_lakes(scene);
        &self.terrain
    }
}
