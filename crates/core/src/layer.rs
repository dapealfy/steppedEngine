//! The layers a terrain is built from, bottom to top, as plain data.

use std::fmt;
use std::ops::RangeInclusive;
use std::sync::Arc;

use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};

use crate::{Cliffs, Raster, Ravines};

/// Names a part of a scene for as long as its project exists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Id(pub u32);

/// One step in building a terrain. It changes what the layers below it made.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub id: Id,
    pub name: String,
    pub visible: bool,
    /// How much of the layer's effect is used, from 0 to 1.
    pub strength: f32,
    pub blend: Blend,
    /// Every random detail of the layer follows from this number.
    pub seed: u32,
    #[serde(flatten)]
    pub kind: LayerKind,
    /// Where the layer applies. A spot counts as far as every rule accepts it.
    pub mask: Vec<MaskRule>,
}

impl Layer {
    pub const MAX_RULES: usize = 4;

    /// A layer that is not part of a scene yet. Adding it gives it an ID.
    pub fn new(kind: LayerKind) -> Self {
        Self {
            id: Id::default(),
            name: kind.label().into(),
            visible: true,
            strength: 1.0,
            blend: match kind {
                LayerKind::Plateau(_) | LayerKind::Heightmap(_) => Blend::Level,
                _ => Blend::Add,
            },
            seed: 1,
            kind,
            mask: Vec::new(),
        }
    }
}

/// Something on a layer that can be painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Canvas {
    /// The ground of a sculpting layer.
    Ground,
    /// The painted rule of any layer's mask.
    Mask,
}

impl Layer {
    /// What is painted on it, if it has such a canvas.
    pub fn map(&self, canvas: Canvas) -> Option<&Arc<Raster>> {
        match canvas {
            Canvas::Ground => match &self.kind {
                LayerKind::Sculpt(sculpt) => Some(&sculpt.map),
                _ => None,
            },
            Canvas::Mask => {
                let mut painted = self.mask.iter().filter(|rule| rule.by == MaskBy::Painted);
                painted.next().map(|rule| &rule.map)
            }
        }
    }

    pub(crate) fn map_mut(&mut self, canvas: Canvas) -> Option<&mut Arc<Raster>> {
        match canvas {
            Canvas::Ground => match &mut self.kind {
                LayerKind::Sculpt(sculpt) => Some(&mut sculpt.map),
                _ => None,
            },
            Canvas::Mask => {
                let mut rules = self.mask.iter_mut();
                let painted = rules.find(|rule| rule.by == MaskBy::Painted);
                painted.map(|rule| &mut rule.map)
            }
        }
    }

    /// Everything that is painted on it.
    pub(crate) fn maps(&self) -> impl Iterator<Item = &Arc<Raster>> {
        let canvases = [Canvas::Ground, Canvas::Mask].into_iter();
        canvases.filter_map(|canvas| self.map(canvas))
    }
}

/// How a layer's heights join the terrain below it. See [`LayerKind::blends`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Blend {
    /// Adds its height to the terrain.
    Add,
    /// Pulls the terrain up to its own height, but never down.
    Highest,
    /// Pulls the terrain down to its own height, but never up.
    Lowest,
    /// Pulls the terrain towards its own height.
    Level,
}

impl Blend {
    pub const ALL: [Self; 4] = [Self::Add, Self::Highest, Self::Lowest, Self::Level];

    pub fn label(self) -> &'static str {
        match self {
            Self::Add => "Add",
            Self::Highest => "Highest",
            Self::Lowest => "Lowest",
            Self::Level => "Level",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LayerKind {
    Island(Island),
    Noise(Noise),
    Mountain(Mountain),
    Ridge(Ridge),
    Canyon(Canyon),
    Plateau(Plateau),
    Crater(Crater),
    Terraces(Terraces),
    Ravines(Ravines),
    Cliffs(Cliffs),
    Smoothing(Smoothing),
    Erosion(Erosion),
    Sculpt(Sculpt),
    Heightmap(Heightmap),
}

/// Ground shaped by hand.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sculpt {
    /// Metres added at every height sample. It is saved in a file of its own.
    #[serde(skip)]
    pub map: Arc<Raster>,
}

/// Heights from a picture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Heightmap {
    pub centre: Vec2,
    /// How much ground the picture covers from west to east.
    pub width: f32,
    /// Height where it is black.
    pub lowest: f32,
    /// Height where it is white.
    pub highest: f32,
    /// It is saved in a file of its own.
    #[serde(skip)]
    pub picture: Arc<Picture>,
}

/// A picture whose brightness stands for height, from 0 to 65535. Rows run
/// from north to south.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub values: Vec<u16>,
}

impl Default for Picture {
    /// A single black spot.
    fn default() -> Self {
        Self {
            width: 1,
            height: 1,
            values: vec![0],
        }
    }
}

impl fmt::Debug for Picture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Picture {}x{}", self.width, self.height)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoiseStyle {
    /// Rounded, rolling ground (fractal Brownian motion).
    Hills,
    /// Sharp crests with smooth valleys between them (ridged multifractal).
    Ridges,
}

/// Random ground without a beginning or an end.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Noise {
    pub style: NoiseStyle,
    pub height: f32,
    /// Width of the largest features.
    pub size: f32,
    /// Width of the smallest features.
    pub detail: f32,
    pub roughness: f32,
    /// Smooths slopes the way rain does, without simulating it.
    pub weathering: f32,
    /// How far the pattern is pulled out of shape (domain warping).
    pub warp: f32,
}

impl Noise {
    pub fn new(style: NoiseStyle) -> Self {
        let hills = Self {
            style,
            height: 300.0,
            size: 900.0,
            detail: 4.0,
            roughness: 0.5,
            weathering: 0.4,
            warp: 0.2,
        };
        match style {
            NoiseStyle::Hills => hills,
            // Crests need more of everything that breaks up their long curves.
            NoiseStyle::Ridges => Self {
                size: 700.0,
                roughness: 0.65,
                warp: 0.6,
                ..hills
            },
        }
    }
}

// In every `Vec2` that is a place on the ground, `x` runs east and `y` runs south.

/// Land that rises out of the sea, and the sea floor around it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Island {
    pub centre: Vec2,
    /// From the middle to the coast, on average.
    pub radius: f32,
    /// How many times longer than wide it is.
    pub stretch: f32,
    /// Compass bearing of its long side, in degrees.
    pub direction: f32,
    pub height: f32,
    pub depth: f32,
    pub ruggedness: f32,
    /// How much narrower it is in the middle than its outline would be. Land
    /// that joins two others needs one, or it meets their coasts at right angles.
    #[serde(default)]
    pub waist: f32,
}

impl Default for Island {
    fn default() -> Self {
        Self {
            centre: Vec2::ZERO,
            radius: 800.0,
            stretch: 1.4,
            direction: 100.0,
            height: 60.0,
            depth: 60.0,
            ruggedness: 0.6,
            waist: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mountain {
    pub centre: Vec2,
    pub radius: f32,
    pub height: f32,
    pub steepness: f32,
    pub ruggedness: f32,
}

impl Default for Mountain {
    fn default() -> Self {
        Self {
            centre: Vec2::ZERO,
            radius: 600.0,
            height: 450.0,
            steepness: 0.5,
            ruggedness: 0.6,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ridge {
    pub start: Vec2,
    pub end: Vec2,
    pub width: f32,
    pub height: f32,
    pub ruggedness: f32,
}

impl Default for Ridge {
    fn default() -> Self {
        Self {
            start: vec2(-500.0, 150.0),
            end: vec2(500.0, -150.0),
            width: 280.0,
            height: 220.0,
            ruggedness: 0.6,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Canyon {
    pub start: Vec2,
    pub end: Vec2,
    pub width: f32,
    pub depth: f32,
    /// Share of the width that is flat floor.
    pub floor: f32,
    pub winding: f32,
}

impl Default for Canyon {
    fn default() -> Self {
        Self {
            start: vec2(-800.0, -200.0),
            end: vec2(800.0, 200.0),
            width: 200.0,
            depth: 140.0,
            floor: 0.3,
            winding: 0.5,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plateau {
    pub centre: Vec2,
    pub radius: f32,
    pub height: f32,
    /// Share of the radius that the slope around the top takes up.
    pub edge: f32,
    pub ruggedness: f32,
}

impl Default for Plateau {
    fn default() -> Self {
        Self {
            centre: Vec2::ZERO,
            radius: 350.0,
            height: 180.0,
            edge: 0.25,
            ruggedness: 0.4,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Crater {
    pub centre: Vec2,
    pub radius: f32,
    pub depth: f32,
    /// Height of the rim above the ground around it.
    pub rim: f32,
    pub ruggedness: f32,
}

impl Default for Crater {
    fn default() -> Self {
        Self {
            centre: Vec2::ZERO,
            radius: 300.0,
            depth: 110.0,
            rim: 45.0,
            ruggedness: 0.4,
        }
    }
}

/// Turns slopes into steps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Terraces {
    pub step: f32,
    pub sharpness: f32,
    /// Keeps the steps from following perfect contour lines.
    pub unevenness: f32,
}

impl Default for Terraces {
    fn default() -> Self {
        Self {
            step: 20.0,
            sharpness: 0.6,
            unevenness: 0.4,
        }
    }
}

/// Evens out everything smaller than its radius.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Smoothing {
    pub radius: f32,
}

impl Default for Smoothing {
    fn default() -> Self {
        Self { radius: 8.0 }
    }
}

/// Rain and gravity wearing the ground down. Water gathers from everywhere
/// upstream and carves valleys where it runs steep, and what it carries settles
/// where it slows down. Loose ground slides down slopes it can't hold.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Erosion {
    /// How long water works on the ground, from 0 to 1.
    pub amount: f32,
    /// How much of what water carries settles where the ground levels out.
    pub deposition: f32,
    /// The steepest slope that loose ground holds, in degrees.
    pub talus: f32,
    /// How readily ground steeper than that crumbles.
    pub crumbling: f32,
}

impl Default for Erosion {
    fn default() -> Self {
        Self {
            amount: 0.5,
            deposition: 0.5,
            talus: 38.0,
            crumbling: 0.5,
        }
    }
}

/// Accepts the places where one property of the terrain below lies in a range.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaskRule {
    pub by: MaskBy,
    pub from: f32,
    pub to: f32,
    /// How far outside the range the rule takes to fade out.
    pub fade: f32,
    /// Accepts everything outside the range instead.
    pub invert: bool,
    /// Width of the patches. Only noise rules use it.
    pub size: f32,
    /// How far each place counts, from 0 to 1, for painted rules. It is saved
    /// in a file of its own.
    #[serde(skip)]
    pub map: Arc<Raster>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaskBy {
    /// Metres above zero.
    Height,
    /// Degrees from level, over about a dozen metres.
    Slope,
    /// From -1 in hollows to 1 on crests.
    Curvature,
    /// Random patches, from 0 to 1.
    Noise,
    /// Wherever someone has painted.
    Painted,
    /// How much water runs there, as erosion found it: from 0 on crests to 1
    /// in the largest rivers.
    Flow,
    /// Metres of ground that erosion took away.
    Wear,
    /// Metres of ground that erosion left behind.
    Sediment,
    /// How damp the ground is, from 0 to 1: where water gathers and runs, in
    /// shaded hollows, and along the sea.
    Moisture,
    /// Metres above the sea, or above zero without one.
    Shore,
    /// How much of the ground lies below the crowns of trees, from 0 to 1.
    Trees,
}

impl MaskBy {
    pub const ALL: [Self; 11] = [
        Self::Height,
        Self::Slope,
        Self::Curvature,
        Self::Noise,
        Self::Painted,
        Self::Flow,
        Self::Wear,
        Self::Sediment,
        Self::Moisture,
        Self::Shore,
        Self::Trees,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Height => "Height",
            Self::Slope => "Slope",
            Self::Curvature => "Curvature",
            Self::Noise => "Noise",
            Self::Painted => "Painted",
            Self::Flow => "Flow",
            Self::Wear => "Wear",
            Self::Sediment => "Sediment",
            Self::Moisture => "Moisture",
            Self::Shore => "Above the sea",
            Self::Trees => "Below trees",
        }
    }
}

impl MaskRule {
    pub fn new(by: MaskBy) -> Self {
        let (from, to, fade) = match by {
            MaskBy::Height => (100.0, 4000.0, 50.0),
            MaskBy::Slope => (0.0, 30.0, 8.0),
            MaskBy::Curvature => (0.0, 1.0, 0.2),
            MaskBy::Noise => (0.5, 1.0, 0.1),
            MaskBy::Painted => (0.0, 1.0, 0.0),
            MaskBy::Flow => (0.5, 1.0, 0.1),
            MaskBy::Wear | MaskBy::Sediment => (0.5, 1000.0, 0.5),
            MaskBy::Moisture => (0.5, 1.0, 0.15),
            MaskBy::Shore => (-100.0, 5.0, 3.0),
            MaskBy::Trees => (0.2, 1.0, 0.3),
        };
        Self {
            by,
            from,
            to,
            fade,
            invert: false,
            size: 250.0,
            map: Arc::default(),
        }
    }

    pub fn settings(&mut self) -> Vec<Setting<'_>> {
        let (unit, limits, widest) = match self.by {
            MaskBy::Height => (Unit::Metres, -1000.0..=4000.0, 1000.0),
            MaskBy::Slope => (Unit::Degrees, 0.0..=90.0, 45.0),
            MaskBy::Curvature => (Unit::None, -1.0..=1.0, 1.0),
            MaskBy::Noise | MaskBy::Flow | MaskBy::Moisture | MaskBy::Trees => {
                (Unit::None, 0.0..=1.0, 1.0)
            }
            MaskBy::Wear | MaskBy::Sediment => (Unit::Metres, 0.0..=1000.0, 50.0),
            MaskBy::Shore => (Unit::Metres, -1000.0..=4000.0, 500.0),
            MaskBy::Painted => return vec![],
        };
        let mut settings = vec![
            Setting::new(
                "From",
                unit,
                limits.clone(),
                &mut self.from,
                "The range begins here",
            ),
            Setting::new("To", unit, limits, &mut self.to, "The range ends here"),
            Setting::new(
                "Fade",
                unit,
                0.0..=widest,
                &mut self.fade,
                "How gradually the range begins and ends",
            ),
        ];
        if self.by == MaskBy::Noise {
            settings.push(Setting::new(
                "Size",
                Unit::Metres,
                5.0..=2000.0,
                &mut self.size,
                "Width of the random patches",
            ));
        }
        settings
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    None,
    Metres,
    Degrees,
    /// From 0 to 1, shown as a percentage.
    Share,
    /// How many there are on a square 100 metres wide.
    PerHectare,
}

/// A number that can be changed, together with its limits. Sliders, checks and
/// AI tools all take them from here, so they can't disagree.
pub struct Setting<'a> {
    pub name: &'static str,
    pub unit: Unit,
    pub limits: RangeInclusive<f32>,
    pub value: &'a mut f32,
    pub help: &'static str,
}

impl<'a> Setting<'a> {
    pub(crate) fn new(
        name: &'static str,
        unit: Unit,
        limits: RangeInclusive<f32>,
        value: &'a mut f32,
        help: &'static str,
    ) -> Self {
        Self {
            name,
            unit,
            limits,
            value,
            help,
        }
    }
}

const RUGGEDNESS: &str = "How far it departs from a perfect shape";

impl LayerKind {
    /// One of each that needs nothing but settings.
    pub fn examples() -> [Self; 13] {
        [
            Self::Island(Island::default()),
            Self::Noise(Noise::new(NoiseStyle::Hills)),
            Self::Noise(Noise::new(NoiseStyle::Ridges)),
            Self::Mountain(Mountain::default()),
            Self::Ridge(Ridge::default()),
            Self::Canyon(Canyon::default()),
            Self::Plateau(Plateau::default()),
            Self::Crater(Crater::default()),
            Self::Terraces(Terraces::default()),
            Self::Ravines(Ravines::default()),
            Self::Cliffs(Cliffs::default()),
            Self::Smoothing(Smoothing::default()),
            Self::Erosion(Erosion::default()),
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Island(_) => "Island",
            Self::Noise(noise) => match noise.style {
                NoiseStyle::Hills => "Hills",
                NoiseStyle::Ridges => "Ridges",
            },
            Self::Mountain(_) => "Mountain",
            Self::Ridge(_) => "Ridge",
            Self::Canyon(_) => "Canyon",
            Self::Plateau(_) => "Plateau",
            Self::Crater(_) => "Crater",
            Self::Terraces(_) => "Terraces",
            Self::Ravines(_) => "Ravines",
            Self::Cliffs(_) => "Cliffs",
            Self::Smoothing(_) => "Smoothing",
            Self::Erosion(_) => "Erosion",
            Self::Sculpt(_) => "Sculpting",
            Self::Heightmap(_) => "Heightmap",
        }
    }

    /// Filters change the terrain below instead of adding heights of their own.
    pub fn is_filter(&self) -> bool {
        matches!(
            self,
            Self::Terraces(_) | Self::Ravines(_) | Self::Cliffs(_) | Self::Smoothing(_) | Self::Erosion(_)
        )
    }

    /// Whether its blend means anything. Filters change the terrain itself, and
    /// sculpting always adds.
    pub fn blends(&self) -> bool {
        !self.is_filter() && !matches!(self, Self::Sculpt(_))
    }

    /// Whether its form follows from the layer's seed.
    pub fn is_random(&self) -> bool {
        !matches!(
            self,
            Self::Smoothing(_) | Self::Erosion(_) | Self::Sculpt(_) | Self::Heightmap(_)
        )
    }

    /// The places on the ground that position the layer.
    pub fn points(&mut self) -> Vec<(&'static str, &mut Vec2)> {
        match self {
            Self::Island(Island { centre, .. })
            | Self::Mountain(Mountain { centre, .. })
            | Self::Plateau(Plateau { centre, .. })
            | Self::Crater(Crater { centre, .. })
            | Self::Ravines(Ravines { centre, .. })
            | Self::Heightmap(Heightmap { centre, .. }) => vec![("Centre", centre)],
            Self::Ridge(Ridge { start, end, .. }) | Self::Canyon(Canyon { start, end, .. }) => {
                vec![("Start", start), ("End", end)]
            }
            Self::Noise(_)
            | Self::Terraces(_)
            | Self::Cliffs(_)
            | Self::Smoothing(_)
            | Self::Erosion(_)
            | Self::Sculpt(_) => vec![],
        }
    }

    /// Every number that shapes the layer.
    pub fn settings(&mut self) -> Vec<Setting<'_>> {
        use Unit::{Metres, Share};
        let share = 0.0..=1.0;
        match self {
            Self::Island(island) => vec![
                Setting::new(
                    "Radius",
                    Metres,
                    100.0..=8000.0,
                    &mut island.radius,
                    "From the middle to the coast, on average",
                ),
                Setting::new(
                    "Stretch",
                    Unit::None,
                    1.0..=4.0,
                    &mut island.stretch,
                    "How many times longer than wide it is",
                ),
                Setting::new(
                    "Direction",
                    Unit::Degrees,
                    0.0..=180.0,
                    &mut island.direction,
                    "Compass bearing of its long side",
                ),
                Setting::new(
                    "Height",
                    Metres,
                    0.0..=1000.0,
                    &mut island.height,
                    "How high the land rises towards the middle",
                ),
                Setting::new(
                    "Depth",
                    Metres,
                    1.0..=500.0,
                    &mut island.depth,
                    "How deep the sea floor lies around it",
                ),
                Setting::new(
                    "Ruggedness",
                    Share,
                    share.clone(),
                    &mut island.ruggedness,
                    "How deep its bays are cut",
                ),
                Setting::new(
                    "Waist",
                    Share,
                    0.0..=0.9,
                    &mut island.waist,
                    "How much it narrows in the middle, for land between two others",
                ),
            ],
            Self::Noise(noise) => vec![
                Setting::new(
                    "Height",
                    Metres,
                    0.0..=3000.0,
                    &mut noise.height,
                    "From the lowest valleys to the highest tops",
                ),
                Setting::new(
                    "Size",
                    Metres,
                    20.0..=12000.0,
                    &mut noise.size,
                    "Width of the largest features",
                ),
                Setting::new(
                    "Detail",
                    Metres,
                    1.0..=200.0,
                    &mut noise.detail,
                    "Width of the smallest features",
                ),
                Setting::new(
                    "Roughness",
                    Share,
                    share.clone(),
                    &mut noise.roughness,
                    "How strong small features are next to large ones",
                ),
                Setting::new(
                    "Weathering",
                    Share,
                    share.clone(),
                    &mut noise.weathering,
                    "Smooths steep ground and leaves detail on crests",
                ),
                Setting::new(
                    "Warp",
                    Share,
                    share,
                    &mut noise.warp,
                    "How far the pattern is pulled out of shape",
                ),
            ],
            Self::Mountain(mountain) => vec![
                Setting::new(
                    "Radius",
                    Metres,
                    20.0..=6000.0,
                    &mut mountain.radius,
                    "From the summit to the foot",
                ),
                Setting::new(
                    "Height",
                    Metres,
                    5.0..=3500.0,
                    &mut mountain.height,
                    "Height of the summit",
                ),
                Setting::new(
                    "Steepness",
                    Share,
                    share.clone(),
                    &mut mountain.steepness,
                    "From a broad dome to a sharp peak",
                ),
                Setting::new(
                    "Ruggedness",
                    Share,
                    share,
                    &mut mountain.ruggedness,
                    RUGGEDNESS,
                ),
            ],
            Self::Ridge(ridge) => vec![
                Setting::new(
                    "Width",
                    Metres,
                    10.0..=3000.0,
                    &mut ridge.width,
                    "From the crest to the foot on either side",
                ),
                Setting::new(
                    "Height",
                    Metres,
                    5.0..=3000.0,
                    &mut ridge.height,
                    "Height of the crest",
                ),
                Setting::new(
                    "Ruggedness",
                    Share,
                    share,
                    &mut ridge.ruggedness,
                    RUGGEDNESS,
                ),
            ],
            Self::Canyon(canyon) => vec![
                Setting::new(
                    "Width",
                    Metres,
                    10.0..=3000.0,
                    &mut canyon.width,
                    "From rim to rim",
                ),
                Setting::new(
                    "Depth",
                    Metres,
                    5.0..=2000.0,
                    &mut canyon.depth,
                    "From the rim to the floor",
                ),
                Setting::new(
                    "Floor",
                    Share,
                    0.0..=0.9,
                    &mut canyon.floor,
                    "How much of the width is flat floor",
                ),
                Setting::new(
                    "Winding",
                    Share,
                    share,
                    &mut canyon.winding,
                    "How far it strays from a straight line",
                ),
            ],
            Self::Plateau(plateau) => vec![
                Setting::new(
                    "Radius",
                    Metres,
                    20.0..=6000.0,
                    &mut plateau.radius,
                    "From the middle to the foot",
                ),
                Setting::new(
                    "Height",
                    Metres,
                    -500.0..=3500.0,
                    &mut plateau.height,
                    "Height of the top",
                ),
                Setting::new(
                    "Edge",
                    Share,
                    0.02..=1.0,
                    &mut plateau.edge,
                    "How much of the radius the slope takes up",
                ),
                Setting::new(
                    "Ruggedness",
                    Share,
                    share,
                    &mut plateau.ruggedness,
                    RUGGEDNESS,
                ),
            ],
            Self::Crater(crater) => vec![
                Setting::new(
                    "Radius",
                    Metres,
                    20.0..=4000.0,
                    &mut crater.radius,
                    "From the middle to the rim",
                ),
                Setting::new(
                    "Depth",
                    Metres,
                    5.0..=1500.0,
                    &mut crater.depth,
                    "Below the ground around it",
                ),
                Setting::new(
                    "Rim",
                    Metres,
                    0.0..=800.0,
                    &mut crater.rim,
                    "Above the ground around it",
                ),
                Setting::new(
                    "Ruggedness",
                    Share,
                    share,
                    &mut crater.ruggedness,
                    RUGGEDNESS,
                ),
            ],
            Self::Terraces(terraces) => vec![
                Setting::new(
                    "Step",
                    Metres,
                    1.0..=200.0,
                    &mut terraces.step,
                    "Height of each step",
                ),
                Setting::new(
                    "Sharpness",
                    Share,
                    share.clone(),
                    &mut terraces.sharpness,
                    "From gentle waves to hard edges",
                ),
                Setting::new(
                    "Unevenness",
                    Share,
                    share,
                    &mut terraces.unevenness,
                    "Keeps the steps from following exact contour lines",
                ),
            ],
            Self::Ravines(ravines) => ravines.settings(),
            Self::Cliffs(cliffs) => cliffs.settings(),
            Self::Sculpt(_) => vec![],
            Self::Heightmap(heightmap) => vec![
                Setting::new(
                    "Width",
                    Metres,
                    10.0..=16384.0,
                    &mut heightmap.width,
                    "How much ground the picture covers from west to east",
                ),
                Setting::new(
                    "Lowest",
                    Metres,
                    -1000.0..=4000.0,
                    &mut heightmap.lowest,
                    "Height where the picture is black",
                ),
                Setting::new(
                    "Highest",
                    Metres,
                    -1000.0..=4000.0,
                    &mut heightmap.highest,
                    "Height where the picture is white",
                ),
            ],
            Self::Smoothing(smoothing) => vec![Setting::new(
                "Radius",
                Metres,
                1.0..=40.0,
                &mut smoothing.radius,
                "Features smaller than this disappear",
            )],
            Self::Erosion(erosion) => vec![
                Setting::new(
                    "Amount",
                    Share,
                    share.clone(),
                    &mut erosion.amount,
                    "How long water works on the ground: how deep it carves its valleys",
                ),
                Setting::new(
                    "Deposition",
                    Share,
                    share.clone(),
                    &mut erosion.deposition,
                    "How much of what water carries settles where the ground levels out",
                ),
                Setting::new(
                    "Talus",
                    Unit::Degrees,
                    20.0..=70.0,
                    &mut erosion.talus,
                    "The steepest slope that loose ground holds",
                ),
                Setting::new(
                    "Crumbling",
                    Share,
                    share,
                    &mut erosion.crumbling,
                    "How readily ground steeper than that crumbles",
                ),
            ],
        }
    }
}
