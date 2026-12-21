//! What an AI can ask for around roads.

use schemars::JsonSchema;
use serde::Deserialize;
use studio_core::RoadKind;

use crate::calls::Point;

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateRoad {
    /// Where it begins, where it passes, and where it ends, as [x, z]. An end close to another road joins it there, and the ground is cut and filled to meet the road.
    #[schemars(length(min = 2, max = 64))]
    pub through: Vec<Point>,
    /// `main` if left out. Streets get kerbs, pavements and zebra crossings.
    pub kind: Option<RoadKindName>,
    pub name: Option<String>,
    /// `find` (the default) looks for a way that is never too steep and keeps out of water. `straight` runs through the places in a smooth curve, over water on a bridge.
    pub route: Option<RouteName>,
    /// Metres from edge to edge. 19 for a highway, 7 for a main road, 7.6 for a street and 4.2 for a lane if left out.
    #[schemars(range(min = 2.5, max = 40))]
    pub width: Option<f32>,
    /// Rise per metre at most, such as 0.08. Each kind has its own if left out.
    #[schemars(range(min = 0.01, max = 0.3))]
    pub steepest: Option<f32>,
    /// Puts all of it on pillars, so many metres above the ground or the sea.
    #[schemars(range(min = 2, max = 60))]
    pub raised: Option<f32>,
    /// From 0 for new asphalt to 1 for a road that is falling apart.
    #[schemars(range(min = 0, max = 1))]
    pub wear: Option<f32>,
    /// Poles and cables beside it. `both` if left out, and `none` for a highway.
    pub lines: Option<crate::LinesName>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoadKindName {
    Highway,
    Main,
    Street,
    Lane,
}

impl From<RoadKindName> for RoadKind {
    fn from(kind: RoadKindName) -> Self {
        match kind {
            RoadKindName::Highway => Self::Highway,
            RoadKindName::Main => Self::Main,
            RoadKindName::Street => Self::Street,
            RoadKindName::Lane => Self::Lane,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RouteName {
    Find,
    Straight,
}
