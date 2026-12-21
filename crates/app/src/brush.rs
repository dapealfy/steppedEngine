//! The brush in hand, and the stroke it is making.

use std::collections::HashMap;

use glam::{Vec2, Vec3, vec2};
use studio_core::{
    BuildingKind, Canvas, Command, CommandError, Document, Gpu, Group, HeightField, Id, Layer, LayerKind, Raster,
    RoadKind, Sculpt, Stamp, Stroke, Terrain, Touch,
};
use studio_render::Ring;

use crate::ground::Ground;
use crate::studio::Studio;
use crate::ui::handles::Held;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Raise,
    Lower,
    Smooth,
    Flatten,
    Stamp,
    /// Paints where the selected layer applies, or where the selected plants grow.
    Mask,
    /// Fills a hollow with water, with a single click.
    Lake,
    /// Places an object with every click.
    Place,
    /// Lays a road from click to click.
    Road,
    /// Lets a river find its way down from where it is clicked.
    River,
    /// Makes a waterfall where it is clicked.
    Waterfall,
    /// Builds houses along the streets around a click.
    Town,
    /// Places a building with every click.
    Building,
}

impl Tool {
    /// The tools that shape the ground.
    pub const SCULPTING: [Self; 5] = [
        Self::Raise,
        Self::Lower,
        Self::Smooth,
        Self::Flatten,
        Self::Stamp,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Raise => "Raise",
            Self::Lower => "Lower",
            Self::Smooth => "Smooth",
            Self::Flatten => "Flatten",
            Self::Stamp => "Stamp",
            Self::Mask => "Mask",
            Self::Lake => "Lake",
            Self::Place => "Place",
            Self::Road => "Road",
            Self::River => "River",
            Self::Waterfall => "Waterfall",
            Self::Town => "Town",
            Self::Building => "Building",
        }
    }
}

/// How the next stroke will be.
pub struct Brush {
    /// Without a tool the pointer moves the view.
    pub tool: Option<Tool>,
    /// In metres, from the middle to the rim.
    pub radius: f32,
    /// From 0 to 1.
    pub strength: f32,
    /// Share of the radius over which it fades out.
    pub softness: f32,
    pub stamp: Stamp,
    /// Height of a stamp, in metres.
    pub height: f32,
    /// How far a stamp is turned clockwise, in degrees.
    pub turn: f32,
    /// What is placed, and the group of assets that is on show.
    pub asset: String,
    pub shelf: Group,
    /// The handle of an object that is being dragged.
    pub held: Option<Held>,
    /// What kind of road the road tool lays, and whether it looks for a way.
    pub road: RoadKind,
    pub finding: bool,
    /// How far the road that is being laid has got.
    pub laying: Option<Laying>,
    /// The point of the selected road that is being dragged.
    pub road_point: Option<usize>,
    /// What kind of building is placed.
    pub building: BuildingKind,
    /// The handle of the selected town or building that is being dragged.
    pub town_handle: Option<usize>,
}

/// A road on its way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Laying {
    /// Where it begins: nothing is built before the second click.
    Start(Vec2),
    /// It is there, and every click makes it longer.
    Road(Id),
}

impl Brush {
    pub const SMALLEST: f32 = 2.0;
    pub const LARGEST: f32 = 2000.0;

    pub fn resize(&mut self, factor: f32) {
        self.radius = (self.radius * factor).clamp(Self::SMALLEST, Self::LARGEST);
    }
}

impl Default for Brush {
    fn default() -> Self {
        Self {
            tool: None,
            radius: 100.0,
            strength: 0.5,
            softness: 0.8,
            stamp: Stamp::Peak,
            height: 80.0,
            turn: 0.0,
            asset: String::new(),
            shelf: Group::Trees,
            held: None,
            road: RoadKind::Main,
            finding: true,
            laying: None,
            road_point: None,
            building: BuildingKind::House,
            town_handle: None,
        }
    }
}

/// What the pointer does with the brush in this frame.
#[derive(Clone, Copy, Debug)]
pub struct Pointer {
    /// Where it points, unless that is beyond the world.
    pub at: Option<Vec3>,
    pub pressed: bool,
    /// Do the opposite of what the tool usually does.
    pub reversed: bool,
    /// Smooth for now, whatever the tool.
    pub smoothing: bool,
}

/// Turns the pointer's motion into strokes. Each stroke is one step to undo.
#[derive(Default)]
pub struct Hand {
    stroke: Option<Current>,
    /// Stamps that have been used. Making one takes a moment.
    shapes: HashMap<Stamp, HeightField>,
}

/// A stroke under way.
struct Current {
    work: Work,
    /// `None` until the first change makes the layer.
    layer: Option<Id>,
    /// Where the brush was in the frame before.
    last: Option<Vec2>,
    /// Height of the ground where the stroke began.
    level: f32,
    /// Of the document after the last change that the stroke made.
    revision: u64,
    changed: bool,
}

enum Work {
    Ground(Box<Stroke>),
    Mask(Raster),
}

impl Hand {
    /// Moves the stroke on by one frame. Returns the layer that was made for it, if any.
    pub fn work(
        &mut self,
        gpu: &Gpu,
        document: &mut Document,
        ground: &Ground,
        selected: Option<Id>,
        (brush, pointer): (&Brush, Option<Pointer>),
        seconds: f32,
    ) -> Result<Option<Id>, CommandError> {
        let pressed = pointer.filter(|pointer| pointer.pressed);
        let clicks = |tool: &Tool| matches!(tool, Tool::Lake | Tool::Place);
        let painting = brush.tool.filter(|tool| !clicks(tool));
        let (Some(tool), Some(pointer)) = (painting, pressed) else {
            self.stroke = None;
            return Ok(None);
        };
        // Someone else has changed the scene, so what the stroke knows is out of date.
        self.stroke
            .take_if(|stroke| stroke.changed && stroke.revision != document.revision());
        let Some(at) = pointer.at else {
            if let Some(stroke) = &mut self.stroke {
                stroke.last = None;
            }
            return Ok(None);
        };
        let here = vec2(at.x, at.z);
        if self.stroke.is_none() {
            // Brushes need to know the ground as it is now.
            let Some(terrain) = ground.finished(document.scene()) else {
                return Ok(None);
            };
            self.stroke = begin(tool, document, terrain, selected, here);
        }
        if tool == Tool::Stamp {
            let shape = || brush.stamp.shape(gpu);
            self.shapes.entry(brush.stamp).or_insert_with(shape);
        }
        let Some(stroke) = &mut self.stroke else {
            return Ok(None);
        };

        let path = [stroke.last.unwrap_or(here), here];
        stroke.last = Some(here);
        let touch = Touch {
            path: &path,
            radius: brush.radius,
            softness: brush.softness,
        };
        // Strong brushes work much faster than weak ones, and large ones faster than small ones.
        let lift = 0.5 * brush.strength * brush.strength * brush.radius * seconds;
        let share = 1.0 - (-6.0 * brush.strength * seconds).exp();
        let sign = if pointer.reversed { -1.0 } else { 1.0 };
        let ground = ground.heights();
        let (on, map) = match &mut stroke.work {
            Work::Ground(sculpting) => {
                match tool {
                    _ if pointer.smoothing => sculpting.smooth(ground, &touch, share),
                    Tool::Raise => sculpting.lift(ground, &touch, sign * lift),
                    Tool::Lower => sculpting.lift(ground, &touch, -sign * lift),
                    Tool::Smooth => sculpting.smooth(ground, &touch, share),
                    Tool::Flatten => sculpting.flatten(ground, &touch, stroke.level, share),
                    Tool::Stamp
                    | Tool::Mask
                    | Tool::Lake
                    | Tool::Place
                    | Tool::Road
                    | Tool::River
                    | Tool::Waterfall
                    | Tool::Town
                    | Tool::Building => {
                        let here = Touch {
                            path: &path[1..],
                            ..touch
                        };
                        let shape = &self.shapes[&brush.stamp];
                        sculpting.stamp(shape, &here, brush.turn, sign * brush.height);
                    }
                }
                (Canvas::Ground, sculpting.map().clone())
            }
            Work::Mask(map) => {
                let wanted = if pointer.reversed { 0.0 } else { 1.0 };
                touch.press(map, document.scene().size, |_, weight, old| {
                    old + (wanted - old) * weight * share
                });
                (Canvas::Mask, map.clone())
            }
        };

        let map = map.into();
        let command = match stroke.layer {
            Some(id) => Command::Paint { id, on, map },
            None => Command::AddLayer {
                layer: Layer::new(LayerKind::Sculpt(Sculpt { map })),
                position: None,
            },
        };
        let outcome = if stroke.changed {
            document.amend(command)?
        } else {
            document.apply(command)?
        };
        let made = outcome.id.filter(|_| stroke.layer.is_none());
        stroke.layer = outcome.id;
        stroke.changed = true;
        stroke.revision = document.revision();
        Ok(made)
    }
}

fn begin(
    tool: Tool,
    document: &Document,
    terrain: &Terrain,
    selected: Option<Id>,
    here: Vec2,
) -> Option<Current> {
    let scene = document.scene();
    let (work, layer) = if tool == Tool::Mask {
        let map = scene.map(selected?, Canvas::Mask)?;
        // A material gets its map when it is first painted.
        let map = if map.side() == 0 {
            Raster::new(scene.resolution() as usize)
        } else {
            (**map).clone()
        };
        (Work::Mask(map), selected)
    } else {
        let layer = sculpting_layer(document, selected);
        let blank = Raster::new(scene.resolution() as usize);
        let map = layer.and_then(|layer| layer.map(Canvas::Ground));
        let stroke = Stroke::new(map.map_or(&blank, |map| map), scene.size);
        (Work::Ground(Box::new(stroke)), layer.map(|layer| layer.id))
    };
    Some(Current {
        work,
        layer,
        last: None,
        level: terrain.heights().height(here.x, here.y),
        revision: document.revision(),
        changed: false,
    })
}

/// The layer that brushes shape: the selected one if it is for sculpting, or
/// else the topmost. `None` if a stroke has to make one first.
pub fn sculpting_layer(document: &Document, selected: Option<Id>) -> Option<&Layer> {
    let fits = |layer: &&Layer| layer.visible && layer.map(Canvas::Ground).is_some();
    let scene = document.scene();
    selected
        .and_then(|id| scene.layer(id))
        .filter(fits)
        .or_else(|| scene.layers.iter().rev().find(fits))
}

/// The outline to draw where the brush points.
pub fn ring(brush: &Brush, pointer: Option<Pointer>) -> Option<Ring> {
    let at = pointer?.at?;
    let (radius, inner) = match brush.tool? {
        Tool::Lake => (12.0, 0.0),
        Tool::Place => (1.5, 0.0),
        Tool::Town => (Studio::NEW_TOWN, 0.0),
        Tool::Building => (0.5 * brush.building.size().min_element(), 0.0),
        _ => (brush.radius, brush.radius * (1.0 - brush.softness)),
    };
    Some(Ring {
        at: vec2(at.x, at.z),
        radius,
        inner,
    })
}
