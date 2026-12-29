//! Turns layers into the steps that build them.

use std::sync::Arc;

use glam::Vec2;

use super::passes::{Parameters, Pass, Rule};
use crate::{Area, Layer, LayerKind, MaskBy, Network, NoiseStyle, Picture, Raster};

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub pass: Pass,
    pub parameters: Parameters,
    /// How far around a sample the step looks, in metres.
    pub margin: f32,
    pub own_map: Option<Arc<Raster>>,
    pub painted_mask: Option<Arc<Raster>>,
    pub picture: Option<Arc<Picture>>,
    pub roads: Option<Arc<Network>>,
}

/// Stands for "no sea" where erosion needs to know where the sea is.
pub const NO_SEA: f32 = -1e9;

/// What it takes to build these layers in a world `size` metres wide with
/// `resolution` samples a side, and the roads on top of them. Erosion needs to
/// know where the sea is.
pub fn steps(
    layers: &[Layer],
    roads: &Arc<Network>,
    sea: Option<f32>,
    size: f32,
    resolution: u32,
) -> Vec<Step> {
    let base = Parameters {
        spacing: size / (resolution - 1) as f32,
        corner: -0.5 * size,
        map_step: 1,
        ..Default::default()
    };
    let level = Step {
        pass: Pass::LevelGround,
        parameters: base,
        margin: 0.0,
        own_map: None,
        painted_mask: None,
        picture: None,
        roads: None,
    };
    let mut steps = vec![level.clone()];
    for layer in layers.iter().filter(|layer| layer.visible) {
        let mut step = Step::new(layer, base);
        if let Some(map) = step.own_map.as_ref().or(step.painted_mask.as_ref()) {
            // Maps are as fine as the full terrain, so a draft skips some samples.
            let skip = (map.side() - 1) / (resolution as usize - 1);
            step.parameters.map_step = skip.max(1) as u32;
        }
        if step.pass == Pass::Erode {
            step.parameters.b[0] = sea.unwrap_or(NO_SEA);
        }
        if step.pass == Pass::SmoothDown {
            steps.push(Step {
                pass: Pass::SmoothAcross,
                // The other half counts for both.
                margin: 0.0,
                ..step.clone()
            });
        }
        let worn = (step.pass == Pass::Cliffs).then(|| step.worn());
        steps.push(step);
        steps.extend(worn);
    }
    if !roads.is_empty() {
        steps.push(Step {
            pass: Pass::Roads,
            roads: Some(roads.clone()),
            ..level
        });
    }
    steps
}

/// Where painted ground differs between two terrains. `None` if there is more
/// to it than that.
pub fn repainted(old: &[Step], new: &[Step]) -> Option<Vec<Area>> {
    let mut areas = Vec::new();
    let mark = |areas: &mut Vec<Area>, step: &Step, area: Option<Area>| {
        // From samples of the map to samples of the terrain.
        let skip = step.parameters.map_step as usize;
        areas.extend(area.map(|area| Area {
            low: area.low.map(|at| at / skip),
            high: area.high.map(|at| at.div_ceil(skip)),
        }));
    };
    let (mut old, mut new) = (old.iter().peekable(), new.iter().peekable());
    loop {
        match (old.peek(), new.peek()) {
            (None, None) => return Some(areas),
            (Some(a), Some(b)) if a.matches(b) => {
                // Erosion depends on everything below it, everywhere.
                if b.pass == Pass::Erode && !areas.is_empty() {
                    return None;
                }
                for maps in [(&a.own_map, &b.own_map), (&a.painted_mask, &b.painted_mask)] {
                    match maps {
                        (None, None) => {}
                        (Some(old), Some(new)) if old.side() == new.side() => {
                            mark(&mut areas, a, old.difference(new));
                        }
                        _ => return None,
                    }
                }
                if let (Some(old), Some(new)) = (&a.roads, &b.roads)
                    && !Arc::ptr_eq(old, new)
                {
                    mark(&mut areas, b, b.around(old.changed(new)));
                }
                old.next();
                new.next();
            }
            // Sculpting that comes or goes only matters where something was sculpted.
            (_, Some(step)) if step.pass == Pass::Sculpt => {
                mark(&mut areas, step, step.sculpted());
                new.next();
            }
            (Some(step), _) if step.pass == Pass::Sculpt => {
                mark(&mut areas, step, step.sculpted());
                old.next();
            }
            // The same goes for roads.
            (_, Some(step)) if step.pass == Pass::Roads => {
                mark(&mut areas, step, step.paved());
                new.next();
            }
            (Some(step), _) if step.pass == Pass::Roads => {
                mark(&mut areas, step, step.paved());
                old.next();
            }
            _ => return None,
        }
    }
}

impl Step {
    /// Where a step with roads changes the ground.
    fn paved(&self) -> Option<Area> {
        self.around(self.roads.as_ref()?.changed(&Network::default()))
    }

    /// The samples inside a box that is given in metres.
    fn around(&self, metres: Option<(Vec2, Vec2)>) -> Option<Area> {
        let Parameters {
            spacing, corner, ..
        } = self.parameters;
        let last = (-2.0 * corner / spacing).round();
        let (low, high) = metres?;
        let low = ((low - corner) / spacing).floor().max(Vec2::ZERO);
        let high = ((high - corner) / spacing).ceil().min(Vec2::splat(last));
        // Roads may run outside the world.
        low.cmple(high).all().then(|| Area {
            low: low.to_array().map(|at| at as usize),
            high: high.to_array().map(|at| at as usize + 1),
        })
    }

    /// Whether two steps are the same, apart from what is painted.
    fn matches(&self, other: &Self) -> bool {
        (self.pass, &self.parameters, &self.picture)
            == (other.pass, &other.parameters, &other.picture)
    }

    /// Where a sculpting step changes the ground.
    fn sculpted(&self) -> Option<Area> {
        self.own_map.as_ref().and_then(|map| map.painted())
    }

    /// The step after one with cliffs, at the same places. How steep the ground is no longer says
    /// where those are, now that there are walls and ledges.
    fn worn(&self) -> Self {
        let mut worn = Self { pass: Pass::Wear, margin: 3.0 * self.parameters.spacing, ..self.clone() };
        for rule in &mut worn.parameters.mask {
            if rule.by == MaskBy::Slope as u32 {
                (rule.invert, rule.low, rule.high) = (0, -1.0, 91.0);
            }
        }
        worn
    }

    fn new(layer: &Layer, base: Parameters) -> Self {
        let mut parameters = Parameters {
            blend: layer.blend as u32,
            seed: layer.seed,
            rules: layer.mask.len() as u32,
            strength: layer.strength,
            ..base
        };
        let mut margin = 0.0_f32;
        let mut painted_mask = None;
        for (slot, rule) in parameters.mask.iter_mut().zip(&layer.mask) {
            *slot = Rule {
                by: rule.by as u32,
                invert: rule.invert.into(),
                low: rule.from,
                high: rule.to,
                fade: rule.fade,
                size: rule.size,
                _pad: [0.0; 2],
            };
            // As far as `slope` and `curvature` look in layers.wgsl.
            margin = margin.max(match rule.by {
                MaskBy::Slope => 14.0,
                MaskBy::Curvature => 8.0,
                // Layers have no rules on anything else (see `MaskBy::FOR_LAYERS`).
                _ => 0.0,
            });
            if rule.by == MaskBy::Painted {
                painted_mask = Some(rule.map.clone()).filter(|map| map.side() > 0);
            }
        }
        let (mut own_map, mut picture) = (None, None);
        // Only islands have more numbers than fit into the other two.
        let mut c = [0.0; 4];
        let (style, pass, a, b) = match &layer.kind {
            LayerKind::Island(it) => {
                c[0] = it.waist;
                (
                    5,
                    Pass::Shape,
                    [
                        it.centre.x,
                        it.centre.y,
                        it.stretch,
                        it.direction.to_radians(),
                    ],
                    [it.radius, it.height, it.depth, it.ruggedness],
                )
            }
            LayerKind::Noise(noise) => (
                match noise.style {
                    NoiseStyle::Hills => 0,
                    NoiseStyle::Ridges => 1,
                },
                Pass::Noise,
                [
                    noise.height,
                    noise.size,
                    noise.detail,
                    // At 0.5 every octave would be as steep as the last, which looks like
                    // rubble. Real ground gets smoother towards small features.
                    0.2 + 0.4 * noise.roughness,
                ],
                [noise.weathering, noise.warp, 0.0, 0.0],
            ),
            LayerKind::Mountain(it) => (
                0,
                Pass::Shape,
                [it.centre.x, it.centre.y, 0.0, 0.0],
                [it.radius, it.height, it.steepness, it.ruggedness],
            ),
            LayerKind::Ridge(it) => (
                1,
                Pass::Shape,
                [it.start.x, it.start.y, it.end.x, it.end.y],
                [it.width, it.height, it.ruggedness, 0.0],
            ),
            LayerKind::Canyon(it) => (
                2,
                Pass::Shape,
                [it.start.x, it.start.y, it.end.x, it.end.y],
                [it.width, it.depth, it.floor, it.winding],
            ),
            LayerKind::Plateau(it) => (
                3,
                Pass::Shape,
                [it.centre.x, it.centre.y, 0.0, 0.0],
                [it.radius, it.height, it.edge, it.ruggedness],
            ),
            LayerKind::Crater(it) => (
                4,
                Pass::Shape,
                [it.centre.x, it.centre.y, 0.0, 0.0],
                [it.radius, it.depth, it.rim, it.ruggedness],
            ),
            LayerKind::Terraces(it) => (
                0,
                Pass::Terraces,
                [it.step, it.sharpness, it.unevenness, 0.0],
                [0.0; 4],
            ),
            LayerKind::Ravines(it) => {
                let (a, b) = it.parameters();
                (0, Pass::Ravines, a, b)
            }
            LayerKind::Cliffs(it) => {
                // It asks how steep the ground is over this far.
                margin = margin.max(0.75 * it.height + 2.0);
                (0, Pass::Cliffs, it.parameters(), [0.0; 4])
            }
            LayerKind::Smoothing(it) => {
                margin = margin.max(it.radius);
                (0, Pass::SmoothDown, [it.radius, 0.0, 0.0, 0.0], [0.0; 4])
            }
            LayerKind::Erosion(it) => (
                0,
                Pass::Erode,
                [
                    it.amount,
                    it.deposition,
                    it.talus.to_radians().tan(),
                    it.crumbling,
                ],
                [0.0; 4],
            ),
            LayerKind::Sculpt(it) => {
                own_map = Some(it.map.clone()).filter(|map| map.side() > 0);
                (0, Pass::Sculpt, [0.0; 4], [0.0; 4])
            }
            LayerKind::Heightmap(it) => {
                picture = Some(it.picture.clone());
                (
                    0,
                    Pass::Picture,
                    [it.centre.x, it.centre.y, it.width, it.lowest],
                    [it.highest, 0.0, 0.0, 0.0],
                )
            }
        };
        (parameters.style, parameters.a, parameters.b) = (style, a, b);
        parameters.c = c;
        Self {
            pass,
            parameters,
            margin,
            own_map,
            painted_mask,
            picture,
            roads: None,
        }
    }
}
