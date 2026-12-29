//! What an AI can ask for. The tools' schemas are made from these types, so
//! they promise exactly what the app accepts.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use studio_core::{Canvas, Layer, LayerKind, MaskBy, MaskRule, Scene, Setting, Unit};

use crate::plants::{AssetShare, ImportAsset, PlaceObject, PlantingSettings, Pose, Scatter};

/// A place on the ground: metres to the east and to the south of the middle.
pub type Point = [f32; 2];

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Nothing {}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QueryTerrain {
    /// Places to look at, each as [x, z].
    #[schemars(length(min = 1, max = 256))]
    pub points: Option<Vec<Point>>,
    /// Or evenly spaced places along a straight line.
    pub line: Option<Line>,
    /// Or only heights, on a regular grid.
    pub grid: Option<Grid>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Line {
    /// Where it begins, as [x, z].
    pub from: Point,
    /// Where it ends, as [x, z].
    pub to: Point,
    /// How many places, with both ends.
    #[schemars(range(min = 2, max = 256))]
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Grid {
    pub area: Bounds,
    #[schemars(range(min = 2, max = 64))]
    pub columns: u32,
    #[schemars(range(min = 2, max = 64))]
    pub rows: u32,
}

/// A part of the world. West and north are the smaller numbers.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Bounds {
    /// Lowest x, in metres.
    pub west: f32,
    /// Lowest z, in metres.
    pub north: f32,
    /// Highest x, in metres.
    pub east: f32,
    /// Highest z, in metres.
    pub south: f32,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FindSites {
    pub kind: SiteKind,
    /// Look around this place only, given as [x, z].
    pub near: Option<Point>,
    /// How far around `near` to look, in metres. 1000 if left out.
    #[schemars(range(min = 50, max = 8192))]
    pub within: Option<f32>,
    /// For flat sites: how far around its middle a site has to be flat, in metres. 50 if left out.
    #[schemars(range(min = 10, max = 1000))]
    pub radius: Option<f32>,
    /// For flat sites: the steepest ground that still counts, in degrees. 4 if left out.
    #[schemars(range(min = 0.5, max = 20))]
    pub max_slope: Option<f32>,
    /// How many to return at most. 8 if left out.
    #[schemars(range(min = 1, max = 30))]
    pub count: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SiteKind {
    /// Level ground to build on, the largest first.
    Flat,
    /// Summits, the most prominent first.
    Peak,
    /// Long crests, with the direction they run in.
    Ridge,
    /// Steep drops, the highest first.
    Cliff,
    /// Gentle shores of the sea, the gentlest first.
    Beach,
    /// Hollows that would hold a lake, the largest first.
    Hollow,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CaptureView {
    /// Where to look from. Left out, it is `camera` if there is an `eye`, and `map` otherwise.
    pub view: Option<ViewKind>,
    /// For `camera`: where it stands.
    pub eye: Option<Spot>,
    /// For `camera`: what it looks at.
    pub target: Option<Spot>,
    /// For `camera`: vertical field of view in degrees. 45 if left out.
    #[schemars(range(min = 10, max = 100))]
    pub fov: Option<f32>,
    /// For `map`: the part of the world to show. The whole world if left out.
    pub area: Option<Bounds>,
    /// In pixels. 960 if left out, or 900 for a map.
    #[schemars(range(min = 200, max = 2048))]
    pub width: Option<u32>,
    /// In pixels. 600 if left out, or what suits the area for a map.
    #[schemars(range(min = 200, max = 2048))]
    pub height: Option<u32>,
    /// Frames gathered into the picture, for smooth edges and leaves. 1 if left out; 16 looks like a photo.
    #[schemars(range(min = 1, max = 64))]
    pub frames: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Export {
    /// What to write, into the user's folder for exports of this project.
    #[schemars(length(min = 1, max = 7))]
    pub what: Vec<ExportKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExportKind {
    /// 16-bit grey, from the lowest to the highest ground.
    HeightmapPng,
    /// The same as 16-bit little-endian numbers, as Unity reads them.
    HeightmapRaw,
    /// Metres as 32-bit floats.
    HeightmapExr,
    /// How much of each of eight materials lies where.
    SplatMaps,
    /// The ground, kerbs, bridges and water as one binary glTF.
    Meshes,
    /// Houses, monuments, poles and cables: a glTF with four levels of detail for every 256 m that have some, and a list of where each belongs.
    Buildings,
    /// A folder for a Unity project's Assets: terrain tiles, materials, models, buildings and the script that builds the scene with Terrain Studio > Build Scene.
    Unity,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ViewKind {
    /// Straight down, north at the top, with lines and numbers for x and z.
    Map,
    /// Everything at once, from the south-east.
    Overview,
    /// What the user sees in the window right now.
    Current,
    /// From `eye` towards `target`.
    Camera,
}

/// A place in the air or on the ground. Its height counts from the ground there,
/// or from the sea above it, unless `y` is given.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Spot {
    /// Metres to the east.
    pub x: f32,
    /// Metres to the south.
    pub z: f32,
    /// Metres above the ground. 2 for an eye and 0 for a target if left out.
    pub above_ground: Option<f32>,
    /// Height in the world's own measure instead, in metres.
    pub y: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EditLayers {
    /// What to do, in this order. All of it is one step to undo.
    #[schemars(length(min = 1, max = 64))]
    pub changes: Vec<LayerChange>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum LayerChange {
    /// Puts a new layer on top, or at a position.
    Add(Box<AddLayer>),
    /// Changes a layer. What is left out stays as it is.
    Update(Box<UpdateLayer>),
    /// Moves a layer to a position, counted from 0 at the bottom.
    Move {
        id: u32,
        position: usize,
    },
    Remove {
        id: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddLayer {
    pub kind: KindName,
    /// The settings of this kind. Those left out start at their usual values.
    #[serde(default)]
    pub settings: Settings,
    /// What to call it, so that people recognise it.
    pub name: Option<String>,
    /// How much of the layer is used, from 0 to 1.
    #[schemars(range(min = 0, max = 1))]
    pub strength: Option<f32>,
    pub blend: Option<BlendName>,
    /// Every random detail follows from this number.
    pub seed: Option<u32>,
    /// Where the layer applies: a place counts as far as every rule accepts it. At most 4 rules.
    #[schemars(length(max = 4))]
    pub mask: Option<Vec<Rule>>,
    /// Counted from 0 at the bottom. On top if left out.
    pub position: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateLayer {
    pub id: u32,
    /// Only the settings to change. `get_scene` lists those the layer has.
    #[serde(default)]
    pub settings: Settings,
    pub name: Option<String>,
    pub visible: Option<bool>,
    #[schemars(range(min = 0, max = 1))]
    pub strength: Option<f32>,
    pub blend: Option<BlendName>,
    pub seed: Option<u32>,
    /// Replaces all rules of the mask. An empty list makes the layer apply everywhere.
    #[schemars(length(max = 4))]
    pub mask: Option<Vec<Rule>>,
}

/// What shapes a layer, depending on its kind.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct Settings(pub Map<String, Value>);

impl JsonSchema for Settings {
    fn schema_name() -> Cow<'static, str> {
        "Settings".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        settings_schema()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum KindName {
    /// Land that rises out of the sea, with the sea floor around it. Use the blend `highest` to add more islands beside the first.
    Island,
    /// Random ground without an outline: rolling `hills` or sharp `ridges`.
    Noise,
    /// One summit with a round foot.
    Mountain,
    /// A crest from one place to another.
    Ridge,
    /// A valley cut from one place to another.
    Canyon,
    /// A flat top, or a flat site for a town with the blend `level`.
    Plateau,
    /// A bowl with a rim.
    Crater,
    /// Turns slopes into steps. It changes the layers below it.
    Terraces,
    /// Cuts ravines that run down from a summit into the layers below it, with steps and knobs of rock.
    Ravines,
    /// Breaks steep ground of the layers below it into walls of rock with ledges between them.
    Cliffs,
    /// Evens out small features. It changes the layers below it.
    Smoothing,
    /// Rain wears down the layers below it: streams carve valleys, sediment
    /// settles where the ground levels out, and slopes steeper than the talus
    /// crumble. It takes a second or two; get_scene shows its progress. Put it
    /// below layers that must stay exactly as they are, such as flat town sites.
    Erosion,
    /// An empty layer to sculpt on.
    Sculpt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BlendName {
    /// Adds its height to the ground below.
    Add,
    /// Pulls the ground up to its own height, never down.
    Highest,
    /// Pulls the ground down to its own height, never up.
    Lowest,
    /// Pulls the ground to its own height.
    Level,
}

/// Accepts the places where one property of the ground below the layer lies in a range.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub by: RuleName,
    /// The range begins here.
    pub from: Option<f32>,
    /// The range ends here.
    pub to: Option<f32>,
    /// How far outside the range it takes to fade out.
    pub fade: Option<f32>,
    /// Accepts everything outside the range instead.
    pub invert: Option<bool>,
    /// For noise: width of the patches in metres.
    pub size: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RuleName {
    /// Metres above zero, from -1000 to 4000.
    Height,
    /// Degrees from level, from 0 to 90.
    Slope,
    /// From -1 in hollows to 1 on crests.
    Curvature,
    /// Random patches, from 0 to 1.
    Noise,
    /// Wherever `paint_mask` has painted. No range. Not for materials.
    Painted,
    /// From here on not for layers. Water from erosion, 0 to 1; streams above 0.6.
    Flow,
    /// Metres that erosion took away.
    Wear,
    /// Metres that erosion left.
    Sediment,
    /// Dampness, 0 to 1.
    Moisture,
    /// Metres above the sea.
    Shore,
    /// Materials only: share below tree crowns, 0 to 1.
    Trees,
}

/// What a material looks like: one of the scans of natural ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LookName {
    Sand,
    Grass,
    FallenLeaves,
    Soil,
    Rock,
    MossyRock,
    Scree,
    Pebbles,
    Snow,
}

impl LookName {
    pub fn look(self) -> studio_core::Look {
        use studio_core::Look;
        match self {
            Self::Sand => Look::Sand,
            Self::Grass => Look::Grass,
            Self::FallenLeaves => Look::Litter,
            Self::Soil => Look::Soil,
            Self::Rock => Look::Rock,
            Self::MossyRock => Look::Mossy,
            Self::Scree => Look::Scree,
            Self::Pebbles => Look::Pebbles,
            Self::Snow => Look::Snow,
        }
    }
}

/// The name of a look as tools write it.
pub fn look_name(look: studio_core::Look) -> &'static str {
    use studio_core::Look;
    match look {
        Look::Sand => "sand",
        Look::Grass => "grass",
        Look::Litter => "fallen_leaves",
        Look::Soil => "soil",
        Look::Rock => "rock",
        Look::Mossy => "mossy_rock",
        Look::Scree => "scree",
        Look::Pebbles => "pebbles",
        Look::Snow => "snow",
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetMaterials {
    /// All of them, bottom first. Each covers those below where its rules accept the ground; the lowest covers the rest. Those left out are deleted.
    #[schemars(length(max = 8))]
    pub materials: Vec<MaterialSpec>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MaterialSpec {
    /// Of one to keep, with its paint. Left out for a new one.
    pub id: Option<u32>,
    pub name: Option<String>,
    pub look: LookName,
    /// True if left out.
    pub visible: Option<bool>,
    /// 0 to 1, where its rules accept the ground. 1 if left out.
    #[schemars(range(min = 0, max = 1))]
    pub coverage: Option<f32>,
    /// Where it lies; every rule must accept a place. Paint with `paint_mask` instead of a `painted` rule.
    #[schemars(length(max = 4))]
    pub rules: Option<Vec<Rule>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Sculpt {
    pub tool: SculptTool,
    /// Where the middle of the brush goes, as [x, z]. One place makes a round spot, several make a path.
    #[schemars(length(min = 1, max = 512))]
    pub path: Vec<Point>,
    /// From the middle of the brush to its rim, in metres.
    #[schemars(range(min = 2, max = 2000))]
    pub radius: f32,
    /// Share of the radius over which the brush fades out, from 0 for a hard edge to 1. 0.8 if left out.
    #[schemars(range(min = 0, max = 1))]
    pub softness: Option<f32>,
    /// For raise, lower and stamp: how much in the middle of the brush, in metres.
    #[schemars(range(min = 0, max = 2000))]
    pub metres: Option<f32>,
    /// For smooth and flatten: how much, from 0 to 1. 1 if left out.
    #[schemars(range(min = 0, max = 1))]
    pub share: Option<f32>,
    /// For flatten: the height to reach. Left out, it is the height of the ground where the path begins.
    #[schemars(range(min = -1000, max = 4000))]
    pub height: Option<f32>,
    /// For stamp: the shape. It goes to the first place of the path.
    pub stamp: Option<StampName>,
    /// For stamp: how far it is turned clockwise, in degrees.
    #[schemars(range(min = 0, max = 360))]
    pub turn: Option<f32>,
    /// ID of the sculpting layer to work on. Left out, it is the topmost one, or a new one.
    pub layer: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SculptTool {
    Raise,
    Lower,
    /// Evens out features smaller than about a quarter of the brush.
    Smooth,
    /// Makes the ground one height, for building sites.
    Flatten,
    /// Presses a ready-made shape into the ground.
    Stamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StampName {
    Peak,
    Hill,
    Ridge,
    Mesa,
    Crater,
    Crags,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PaintMask {
    /// ID of the layer, planting or material. A layer or planting without a painted rule gets one, and then applies only where it is painted. A material painted with 1 lies above all others there.
    pub layer: u32,
    /// Where the middle of the brush goes, as [x, z].
    #[schemars(length(min = 1, max = 512))]
    pub path: Vec<Point>,
    /// In metres.
    #[schemars(range(min = 2, max = 2000))]
    pub radius: f32,
    /// Share of the radius over which the brush fades out, from 0 to 1. 0.8 if left out.
    #[schemars(range(min = 0, max = 1))]
    pub softness: Option<f32>,
    /// How far the layer applies there, from 0 (erase) to 1. 1 if left out.
    #[schemars(range(min = 0, max = 1))]
    pub value: Option<f32>,
    /// Wipe what was painted before.
    #[serde(default)]
    pub clear_first: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportHeightmap {
    /// A PNG, RAW or R16 file in the folder of the project or of all projects, such as "heights/bali.png".
    pub file: String,
    pub name: Option<String>,
    /// Where its middle goes, as [x, z]. The middle of the world if left out.
    pub centre: Option<Point>,
    /// How much ground it covers from west to east, in metres. The whole world if left out.
    #[schemars(range(min = 10, max = 16384))]
    pub width: Option<f32>,
    /// Height where the picture is black, in metres. 0 if left out.
    pub lowest: Option<f32>,
    /// Height where the picture is white, in metres. 500 if left out.
    pub highest: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateLake {
    /// A deep place in a hollow of the ground, as [x, z].
    pub place: Point,
    /// Height of the water, in metres. Left out, it ends half a metre below the rim.
    #[schemars(range(min = -1000, max = 4000))]
    pub level: Option<f32>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateObject {
    /// ID of a lake, a road, a river, a waterfall, a town, a building, a planting or an object.
    pub id: u32,
    pub name: Option<String>,
    /// For lakes, towns, buildings and objects: where it is, as [x, z].
    pub place: Option<Point>,
    /// For lakes: height of the water, in metres.
    #[schemars(range(min = -1000, max = 4000))]
    pub level: Option<f32>,
    /// For objects: as in `place_object`. What is left out stays as it is.
    #[schemars(with = "Option<Map<String, Value>>")]
    pub pose: Option<Pose>,
    /// For plantings: as in `scatter`. What is left out stays as it is.
    #[schemars(with = "Option<Map<String, Value>>")]
    pub settings: Option<PlantingSettings>,
    /// For plantings: replaces what grows there.
    #[schemars(length(min = 1, max = 8))]
    pub assets: Option<Vec<AssetShare>>,
    /// For plantings, roads and towns.
    pub visible: Option<bool>,
    /// For roads: metres from edge to edge.
    #[schemars(range(min = 2.5, max = 40))]
    pub width: Option<f32>,
    /// For roads: from 0 for new asphalt to 1 for a road that is falling apart.
    #[schemars(range(min = 0, max = 1))]
    pub wear: Option<f32>,
    /// For roads: gives it new heights that suit the ground as it is now.
    pub follow_ground: Option<bool>,
    /// For rivers and waterfalls.
    pub water: Option<crate::WaterChange>,
    /// For roads: the poles and cables beside it.
    pub lines: Option<crate::LinesName>,
    /// For roads: as `look` in `create_road`. What is left out stays as it is.
    #[schemars(with = "Option<Map<String, Value>>")]
    pub look: Option<crate::RoadLook>,
    /// For towns: as `settings` in `create_town`. What is left out stays as it is.
    #[schemars(with = "Option<Map<String, Value>>")]
    pub town: Option<crate::TownSettings>,
    /// For buildings: as `pose` in `place_building`. What is left out stays as it is.
    #[schemars(with = "Option<Map<String, Value>>")]
    pub building: Option<crate::BuildingPose>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteObject {
    /// ID of a lake, a road, a river, a waterfall, a town, a building, a planting, an object or an imported model. Layers are removed with `edit_layers`.
    pub id: u32,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetEnvironment {
    pub sun: Option<SunPlace>,
    /// Height of the sea, in metres.
    #[schemars(range(min = -500, max = 3000))]
    pub sea_level: Option<f32>,
    /// Takes the sea away.
    #[serde(default)]
    pub no_sea: bool,
    /// How much of the sky clouds cover, from 0 for none to 1. Their shadows drift over the land.
    #[schemars(range(min = 0, max = 1))]
    pub clouds: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SunPlace {
    /// Compass bearing in degrees: 0 is north, 90 is east.
    #[schemars(range(min = 0, max = 360))]
    pub azimuth: f32,
    /// Degrees above the horizon: 4 is golden, 0 sunset, -4 the blue hour and -12 night.
    #[schemars(range(min = -90, max = 90))]
    pub elevation: f32,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Steps {
    /// How many. 1 if left out.
    #[schemars(range(min = 1, max = 200))]
    pub steps: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewProject {
    pub world: WorldName,
    /// For level ground: width of the world in metres, one of 1024, 2048, 4096 and 8192. 2048 if left out.
    pub size: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorldName {
    /// Level ground without a sea, to build on from nothing.
    Level,
    /// Nirwana, a small island 8 km wide, with a volcano, a lake and lowland for towns.
    Island,
    /// An alpine valley, 2 km wide.
    Valley,
    /// A tropical coast, 4 km wide, with hills, a headland and a small island.
    Coast,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenProject {
    /// One of the names that `list_projects` returns.
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaveProject {
    /// Saves under a new name. It may be left out if the project has been saved before.
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    /// What to do, in this order.
    #[schemars(length(min = 1, max = 64))]
    pub calls: Vec<BatchCall>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BatchCall {
    pub tool: BatchTool,
    /// The arguments of that tool.
    pub arguments: Map<String, Value>,
}

/// The tools that change the scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BatchTool {
    EditLayers,
    Sculpt,
    PaintMask,
    ImportHeightmap,
    CreateLake,
    CreateRoad,
    CreateRiver,
    CreateWaterfall,
    CreateTown,
    PlaceBuilding,
    UpdateObject,
    DeleteObject,
    SetEnvironment,
    Scatter,
    PlaceObject,
    SetMaterials,
}

/// A change to the scene.
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    Layers(EditLayers),
    Sculpt(Sculpt),
    PaintMask(PaintMask),
    ImportHeightmap(ImportHeightmap),
    CreateLake(CreateLake),
    CreateRoad(crate::CreateRoad),
    CreateRiver(crate::CreateRiver),
    CreateWaterfall(crate::CreateWaterfall),
    CreateTown(crate::CreateTown),
    PlaceBuilding(crate::PlaceBuilding),
    UpdateObject(Box<UpdateObject>),
    DeleteObject(DeleteObject),
    Environment(SetEnvironment),
    Scatter(Scatter),
    PlaceObject(PlaceObject),
    Materials(SetMaterials),
}

/// Anything an AI can ask for.
#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    GetScene,
    QueryTerrain(QueryTerrain),
    FindSites(FindSites),
    CaptureView(CaptureView),
    Edit(Edit),
    /// All or nothing, as one step to undo.
    Batch(Vec<Edit>),
    Undo(u32),
    Redo(u32),
    ListAssets,
    ImportAsset(ImportAsset),
    ListProjects,
    Export(Export),
    NewProject(NewProject),
    OpenProject(OpenProject),
    SaveProject(SaveProject),
}

impl Call {
    /// Reads the arguments of a tool. The error says what is wrong with them.
    pub fn parse(tool: &str, arguments: Value) -> Result<Self, String> {
        fn read<T: DeserializeOwned>(arguments: Value) -> Result<T, String> {
            serde_json::from_value(arguments).map_err(|error| error.to_string())
        }
        Ok(match tool {
            "get_scene" => read(arguments).map(|Nothing {}| Self::GetScene)?,
            "query_terrain" => Self::QueryTerrain(read(arguments)?),
            "find_sites" => Self::FindSites(read(arguments)?),
            "capture_view" => Self::CaptureView(read(arguments)?),
            "edit_layers" => Self::Edit(Edit::Layers(read(arguments)?)),
            "sculpt" => Self::Edit(Edit::Sculpt(read(arguments)?)),
            "paint_mask" => Self::Edit(Edit::PaintMask(read(arguments)?)),
            "import_heightmap" => Self::Edit(Edit::ImportHeightmap(read(arguments)?)),
            "create_lake" => Self::Edit(Edit::CreateLake(read(arguments)?)),
            "create_road" => Self::Edit(Edit::CreateRoad(read(arguments)?)),
            "create_river" => Self::Edit(Edit::CreateRiver(read(arguments)?)),
            "create_waterfall" => Self::Edit(Edit::CreateWaterfall(read(arguments)?)),
            "create_town" => Self::Edit(Edit::CreateTown(read(arguments)?)),
            "place_building" => Self::Edit(Edit::PlaceBuilding(read(arguments)?)),
            "update_object" => Self::Edit(Edit::UpdateObject(Box::new(read(arguments)?))),
            "delete_object" => Self::Edit(Edit::DeleteObject(read(arguments)?)),
            "set_environment" => Self::Edit(Edit::Environment(read(arguments)?)),
            "scatter" => Self::Edit(Edit::Scatter(read(arguments)?)),
            "place_object" => Self::Edit(Edit::PlaceObject(read(arguments)?)),
            "set_materials" => Self::Edit(Edit::Materials(read(arguments)?)),
            "list_assets" => read(arguments).map(|Nothing {}| Self::ListAssets)?,
            "import_asset" => Self::ImportAsset(read(arguments)?),
            "batch" => {
                let batch: Batch = read(arguments)?;
                let edits = batch.calls.into_iter().enumerate().map(|(index, call)| {
                    let tool = batch_tool_name(call.tool);
                    let arguments = Value::Object(call.arguments);
                    match Self::parse(tool, arguments) {
                        Ok(Self::Edit(edit)) => Ok(edit),
                        Ok(_) => Err(format!("call {index}: {tool} can't be part of a batch")),
                        Err(problem) => Err(format!("call {index}, {tool}: {problem}")),
                    }
                });
                Self::Batch(edits.collect::<Result<_, _>>()?)
            }
            "undo" => read(arguments).map(|it: Steps| Self::Undo(it.steps.unwrap_or(1)))?,
            "redo" => read(arguments).map(|it: Steps| Self::Redo(it.steps.unwrap_or(1)))?,
            "list_projects" => read(arguments).map(|Nothing {}| Self::ListProjects)?,
            "export" => Self::Export(read(arguments)?),
            "new_project" => Self::NewProject(read(arguments)?),
            "open_project" => Self::OpenProject(read(arguments)?),
            "save_project" => Self::SaveProject(read(arguments)?),
            _ => return Err(format!("there is no tool called {tool}")),
        })
    }
}

fn batch_tool_name(tool: BatchTool) -> &'static str {
    match tool {
        BatchTool::EditLayers => "edit_layers",
        BatchTool::Sculpt => "sculpt",
        BatchTool::PaintMask => "paint_mask",
        BatchTool::ImportHeightmap => "import_heightmap",
        BatchTool::CreateLake => "create_lake",
        BatchTool::CreateRoad => "create_road",
        BatchTool::CreateRiver => "create_river",
        BatchTool::CreateWaterfall => "create_waterfall",
        BatchTool::CreateTown => "create_town",
        BatchTool::PlaceBuilding => "place_building",
        BatchTool::UpdateObject => "update_object",
        BatchTool::DeleteObject => "delete_object",
        BatchTool::SetEnvironment => "set_environment",
        BatchTool::Scatter => "scatter",
        BatchTool::PlaceObject => "place_object",
        BatchTool::SetMaterials => "set_materials",
    }
}

// Layers as an AI sees them: what all layers have, and the settings of their kind apart.

/// What every layer has. Everything else in a written layer belongs to its kind.
const COMMON: [&str; 8] = [
    "id", "name", "visible", "strength", "blend", "seed", "kind", "mask",
];

/// A layer the way `get_scene` shows it.
pub fn layer_to_json(layer: &Layer) -> Value {
    let whole = serde_json::to_value(layer).expect("a layer is plain data");
    let Value::Object(whole) = whole else {
        unreachable!("layers are written as objects");
    };
    let (mut common, mut settings) = (Map::new(), Map::new());
    for (key, value) in whole {
        if COMMON.contains(&key.as_str()) {
            common.insert(key, value);
        } else {
            settings.insert(key, value);
        }
    }
    let mask = common.remove("mask");
    common.insert("settings".into(), settings.into());
    if let Some(Value::Array(mut rules)) = mask {
        for (rule, written) in layer.mask.iter().zip(&mut rules) {
            let Value::Object(written) = written else {
                continue;
            };
            // Only what means something for this rule.
            let known = rule.clone().settings().iter().map(key).collect::<Vec<_>>();
            written
                .retain(|key, _| ["by", "invert"].contains(&key.as_str()) || known.contains(key));
        }
        common.insert("mask".into(), rules.into());
    }
    if !layer.kind.blends() {
        common.remove("blend");
    }
    let mut layer = Value::Object(common);
    studio_core::project::tidy(&mut layer);
    layer
}

/// The name of a setting in JSON.
fn key(setting: &Setting<'_>) -> String {
    setting.name.to_lowercase()
}

impl AddLayer {
    pub fn to_layer(&self) -> Result<Layer, String> {
        let kind = match self.kind {
            KindName::Sculpt => LayerKind::Sculpt(Default::default()),
            kind => {
                let mut examples = LayerKind::examples().into_iter();
                let found = examples.find(|example| name_of(example) == Some(kind));
                found.expect("there is an example of every other kind")
            }
        };
        let mut layer = Layer::new(kind);
        change_settings(&mut layer, &self.settings.0)?;
        if let Some(name) = &self.name {
            layer.name.clone_from(name);
        }
        change_common(&mut layer, self.strength, self.blend, self.seed, &self.mask);
        Ok(layer)
    }
}

impl UpdateLayer {
    pub fn change(&self, layer: &mut Layer) -> Result<(), String> {
        change_settings(layer, &self.settings.0)?;
        if let Some(name) = &self.name {
            layer.name.clone_from(name);
        }
        if let Some(visible) = self.visible {
            layer.visible = visible;
        }
        change_common(layer, self.strength, self.blend, self.seed, &self.mask);
        Ok(())
    }
}

fn name_of(kind: &LayerKind) -> Option<KindName> {
    Some(match kind {
        LayerKind::Island(_) => KindName::Island,
        LayerKind::Noise(_) => KindName::Noise,
        LayerKind::Mountain(_) => KindName::Mountain,
        LayerKind::Ridge(_) => KindName::Ridge,
        LayerKind::Canyon(_) => KindName::Canyon,
        LayerKind::Plateau(_) => KindName::Plateau,
        LayerKind::Crater(_) => KindName::Crater,
        LayerKind::Terraces(_) => KindName::Terraces,
        LayerKind::Ravines(_) => KindName::Ravines,
        LayerKind::Cliffs(_) => KindName::Cliffs,
        LayerKind::Smoothing(_) => KindName::Smoothing,
        LayerKind::Erosion(_) => KindName::Erosion,
        LayerKind::Sculpt(_) => KindName::Sculpt,
        // It needs a file, so it has a tool of its own.
        LayerKind::Heightmap(_) => return None,
    })
}

fn change_common(
    layer: &mut Layer,
    strength: Option<f32>,
    blend: Option<BlendName>,
    seed: Option<u32>,
    mask: &Option<Vec<Rule>>,
) {
    use studio_core::Blend;
    if let Some(strength) = strength {
        layer.strength = strength;
    }
    if let Some(blend) = blend {
        layer.blend = match blend {
            BlendName::Add => Blend::Add,
            BlendName::Highest => Blend::Highest,
            BlendName::Lowest => Blend::Lowest,
            BlendName::Level => Blend::Level,
        };
    }
    if let Some(seed) = seed {
        layer.seed = seed;
    }
    if let Some(rules) = mask {
        let painted = layer.map(Canvas::Mask).cloned();
        layer.mask = rules.iter().map(Rule::to_rule).collect();
        // A new list of rules does not wipe what is painted.
        let mut kept = layer.mask.iter_mut();
        if let Some(rule) = kept.find(|rule| rule.by == MaskBy::Painted) {
            rule.map = painted.unwrap_or_default();
        }
    }
}

impl Rule {
    pub fn to_rule(&self) -> MaskRule {
        let mut rule = MaskRule::new(match self.by {
            RuleName::Height => MaskBy::Height,
            RuleName::Slope => MaskBy::Slope,
            RuleName::Curvature => MaskBy::Curvature,
            RuleName::Noise => MaskBy::Noise,
            RuleName::Painted => MaskBy::Painted,
            RuleName::Flow => MaskBy::Flow,
            RuleName::Wear => MaskBy::Wear,
            RuleName::Sediment => MaskBy::Sediment,
            RuleName::Moisture => MaskBy::Moisture,
            RuleName::Shore => MaskBy::Shore,
            RuleName::Trees => MaskBy::Trees,
        });
        for (slot, value) in [
            (&mut rule.from, self.from),
            (&mut rule.to, self.to),
            (&mut rule.fade, self.fade),
            (&mut rule.size, self.size),
        ] {
            *slot = value.unwrap_or(*slot);
        }
        rule.invert = self.invert.unwrap_or(false);
        rule
    }
}

/// Puts settings into a layer, and refuses those that its kind does not have.
fn change_settings(layer: &mut Layer, settings: &Map<String, Value>) -> Result<(), String> {
    if settings.is_empty() {
        return Ok(());
    }
    let kept = layer.clone();
    let mut whole = serde_json::to_value(&*layer).expect("a layer is plain data");
    let known: Vec<String> = whole
        .as_object()
        .into_iter()
        .flat_map(|whole| whole.keys())
        .filter(|key| !COMMON.contains(&key.as_str()))
        .cloned()
        .collect();
    for (key, value) in settings {
        if !known.contains(key) {
            return Err(format!(
                "{} has no setting called {key}. It has: {}",
                layer.kind.label(),
                known.join(", ")
            ));
        }
        whole[key] = value.clone();
    }
    *layer =
        serde_json::from_value(whole).map_err(|error| format!("{}: {error}", kept.kind.label()))?;
    // Painted maps and pictures are not part of what is written.
    layer.mask = kept.mask;
    match (&mut layer.kind, kept.kind) {
        (LayerKind::Sculpt(new), LayerKind::Sculpt(old)) => new.map = old.map,
        (LayerKind::Heightmap(new), LayerKind::Heightmap(old)) => new.picture = old.picture,
        _ => {}
    }
    Ok(())
}

/// One schema for the settings of each kind, made from the list that the app
/// checks every change against.
fn settings_schema() -> Schema {
    let mut kinds: Vec<Value> = Vec::new();
    for mut kind in LayerKind::examples() {
        let name = match &kind {
            // Both styles of noise have the same settings.
            LayerKind::Noise(noise) if noise.style != studio_core::NoiseStyle::Hills => continue,
            LayerKind::Noise(_) => "noise".into(),
            _ => kind.label().to_lowercase(),
        };
        let mut properties = Map::new();
        if matches!(kind, LayerKind::Noise(_)) {
            let style = json!({ "enum": ["hills", "ridges"] });
            properties.insert("style".into(), style);
        }
        for (point, _) in kind.points() {
            let reach = Scene::REACH;
            let number = json!({ "type": "number", "minimum": -reach, "maximum": reach });
            let place = json!({
                "type": "array",
                "items": number,
                "minItems": 2,
                "maxItems": 2,
                "description": "As [x, z], in metres",
            });
            properties.insert(point.to_lowercase(), place);
        }
        for setting in kind.settings() {
            let unit = match setting.unit {
                Unit::Metres => ", in metres",
                Unit::Degrees => ", in degrees",
                Unit::Share => ", from 0 to 1",
                Unit::PerHectare => ", on a hectare",
                Unit::None => "",
            };
            let mut schema = json!({
                "type": "number",
                "minimum": setting.limits.start(),
                "maximum": setting.limits.end(),
                "default": *setting.value,
                "description": format!("{}{unit}", setting.help),
            });
            studio_core::project::tidy(&mut schema);
            properties.insert(key(&setting), schema);
        }
        kinds.push(json!({
            "title": name,
            "type": "object",
            "properties": properties,
            "additionalProperties": false,
        }));
    }
    json_schema!({
        "type": "object",
        "description": "Depends on the kind of layer",
        "anyOf": kinds,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{Command, Document};

    fn parse(tool: &str, arguments: Value) -> Result<Call, String> {
        Call::parse(tool, arguments)
    }

    fn add(layer: Value) -> Result<Layer, String> {
        match parse("edit_layers", json!({ "changes": [{ "add": layer }] }))? {
            Call::Edit(Edit::Layers(EditLayers { changes })) => match &changes[0] {
                LayerChange::Add(layer) => layer.to_layer(),
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn layers_come_from_json() {
        let layer = add(json!({
            "kind": "mountain",
            "name": "Agung",
            "settings": { "centre": [900, -400.5], "height": 800 },
            "blend": "highest",
            "mask": [{ "by": "slope", "to": 40, "invert": true }],
        }))
        .unwrap();
        assert_eq!((layer.name.as_str(), layer.strength), ("Agung", 1.0));
        let LayerKind::Mountain(mountain) = &layer.kind else {
            panic!("{layer:?}");
        };
        assert_eq!((mountain.centre.x, mountain.height), (900.0, 800.0));
        assert_eq!(
            mountain.radius, 600.0,
            "what is left out keeps its usual value"
        );
        assert_eq!((layer.mask[0].to, layer.mask[0].fade), (40.0, 8.0));
        let noise = add(json!({ "kind": "noise", "settings": { "style": "ridges" } }));
        assert_eq!(noise.unwrap().kind.label(), "Ridges");
    }

    #[test]
    fn mistakes_are_explained() {
        for (layer, expected) in [
            (
                json!({ "kind": "mountain", "settings": { "hight": 3 } }),
                "hight",
            ),
            (
                json!({ "kind": "mountain", "settings": { "hight": 3 } }),
                "ruggedness",
            ),
            (json!({ "kind": "hill" }), "hill"),
            (json!({ "kind": "crater", "colour": "red" }), "colour"),
            (
                json!({ "kind": "crater", "settings": { "rim": "high" } }),
                "Crater",
            ),
        ] {
            let problem = add(layer.clone()).unwrap_err();
            assert!(problem.contains(expected), "{layer}: {problem}");
        }
        let nested = json!({ "calls": [{ "tool": "sculpt", "arguments": { "tool": "raise" } }] });
        let problem = parse("batch", nested).unwrap_err();
        assert!(
            problem.contains("call 0, sculpt") && problem.contains("path"),
            "{problem}"
        );
        assert!(parse("undo", json!({ "step": 2 })).is_err());
        assert!(parse("rm", json!({})).is_err());
    }

    #[test]
    fn a_shown_layer_can_be_changed_and_sent_back() {
        for kind in LayerKind::examples() {
            let mut layer = Layer::new(kind);
            layer.mask = vec![MaskRule::new(MaskBy::Noise), MaskRule::new(MaskBy::Height)];
            let shown = layer_to_json(&layer);
            let back = json!({
                "id": 1,
                "settings": shown["settings"],
                "name": shown["name"],
                "visible": shown["visible"],
                "strength": shown["strength"],
                "seed": shown["seed"],
                "mask": shown["mask"],
            });
            let update: UpdateLayer = serde_json::from_value(back).unwrap();
            let mut same = layer.clone();
            update.change(&mut same).unwrap();
            assert_eq!(same, layer);
        }
    }

    /// The limits in the schema are those that the app checks.
    #[test]
    fn schemas_promise_what_the_app_accepts() {
        let schema = serde_json::to_value(settings_schema()).unwrap();
        let kinds = schema["anyOf"].as_array().unwrap();
        assert_eq!(kinds.len(), 12);
        for kind in kinds {
            let name = kind["title"].as_str().unwrap();
            for (key, setting) in kind["properties"].as_object().unwrap() {
                let Some(largest) = setting["maximum"].as_f64() else {
                    continue;
                };
                let try_value = |value: f64| {
                    let layer = add(json!({ "kind": name, "settings": { key: value } })).unwrap();
                    let position = None;
                    Document::default().apply(Command::AddLayer { layer, position })
                };
                assert!(try_value(largest).is_ok(), "{name}: {key}");
                assert!(try_value(largest * 1.01 + 0.01).is_err(), "{name}: {key}");
            }
        }
    }
}
