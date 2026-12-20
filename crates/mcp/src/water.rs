//! What an AI can ask for around rivers and waterfalls.

use schemars::JsonSchema;
use serde::Deserialize;

use crate::calls::Point;

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateRiver {
    /// One place, as [x, z], traces it downhill from its source to the sea, a lake or another river. Several places run it through them in turn, carving its bed where the ground rises.
    #[schemars(length(min = 1, max = 64))]
    pub through: Vec<Point>,
    pub name: Option<String>,
    /// Metres from bank to bank where it begins, and where it ends. [3, 14] if left out.
    pub widths: Option<[f32; 2]>,
    /// Of the water in the middle of its bed, in metres.
    #[schemars(range(min = 0.2, max = 12))]
    pub depth: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateWaterfall {
    /// The middle of its lip, as [x, z]. In front of it the ground is cut away into a cliff with a pool. `find_sites` with kind `cliff` finds good places.
    pub place: Point,
    /// Compass bearing of the way it falls, in degrees. Downhill if left out.
    #[schemars(range(min = 0, max = 360))]
    pub bearing: Option<f32>,
    /// How far it falls, in metres. 25 if left out.
    #[schemars(range(min = 2, max = 150))]
    pub height: Option<f32>,
    /// Of the water at the lip, in metres. 8 if left out.
    #[schemars(range(min = 1, max = 80))]
    pub width: Option<f32>,
    /// From 0 for a thin veil to 1 for a torrent.
    #[schemars(range(min = 0, max = 1))]
    pub flow: Option<f32>,
    /// How much it breaks up as it falls, from 0 to 1.
    #[schemars(range(min = 0, max = 1))]
    pub turbulence: Option<f32>,
    pub name: Option<String>,
    /// Traces a river from its pool down to the sea as well. True if left out.
    pub river_below: Option<bool>,
}

/// For rivers and waterfalls: what is left out stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WaterChange {
    /// Rivers: metres from bank to bank where it begins, and where it ends.
    pub widths: Option<[f32; 2]>,
    /// Rivers: of the water in the middle of its bed.
    pub depth: Option<f32>,
    /// Waterfalls: how far it falls.
    pub height: Option<f32>,
    /// Waterfalls: of the water at the lip.
    pub width: Option<f32>,
    pub flow: Option<f32>,
    pub turbulence: Option<f32>,
    /// Waterfalls: compass bearing of the way it falls.
    pub bearing: Option<f32>,
}
