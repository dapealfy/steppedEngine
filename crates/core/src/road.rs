//! Roads, as plain data. The ground adapts to them: it is cut away above a road
//! and filled up below it. Only bridges leave it alone.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::{Course, Id, Lines, Setting, Unit};

/// What a road is for. Its markings and its edges follow from that.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoadKind {
    /// Two lanes each way, with a barrier between them. A narrow one is a ramp
    /// instead: two lanes that lead from its first point to its last.
    Highway,
    /// One lane each way, between towns.
    Main,
    /// Inside a town, with kerbs, pavements and zebra crossings.
    Street,
    /// Narrow and old, without markings.
    Lane,
}

impl RoadKind {
    pub const ALL: [Self; 4] = [Self::Highway, Self::Main, Self::Street, Self::Lane];

    pub fn label(self) -> &'static str {
        match self {
            Self::Highway => "Highway",
            Self::Main => "Main road",
            Self::Street => "Street",
            Self::Lane => "Lane",
        }
    }

    /// Metres from edge to edge, unless someone wants it otherwise.
    pub fn width(self) -> f32 {
        match self {
            Self::Highway => 19.0,
            Self::Main => 7.0,
            Self::Street => 7.6,
            Self::Lane => 4.2,
        }
    }

    /// How steep it may usually be, as rise per metre.
    pub fn steepest(self) -> f32 {
        match self {
            Self::Highway => 0.05,
            Self::Main => 0.10,
            Self::Street => 0.10,
            Self::Lane => 0.14,
        }
    }

    /// The radius of its tightest bends, in metres.
    pub fn tightest(self) -> f32 {
        match self {
            Self::Highway => 160.0,
            Self::Main => 22.0,
            Self::Street => 14.0,
            Self::Lane => 12.0,
        }
    }

    /// Roads with a higher rank have the right of way.
    pub fn rank(self) -> u32 {
        match self {
            Self::Highway => 3,
            Self::Main => 2,
            Self::Street => 1,
            Self::Lane => 0,
        }
    }
}

/// What people walk on beside a road.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pavement {
    /// Only gravel and grass.
    None,
    /// Reddish bricks that lie almost level with the road, as in most of Bali.
    Bricks,
    /// Grey blocks behind a kerb in black and white.
    Blocks,
    /// Dark slabs with white ornaments.
    Patterned,
}

impl Pavement {
    pub const ALL: [Self; 4] = [Self::None, Self::Bricks, Self::Blocks, Self::Patterned];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Bricks => "Red bricks",
            Self::Blocks => "Grey blocks",
            Self::Patterned => "Dark with ornaments",
        }
    }

    /// What there is unless someone wants it otherwise.
    pub fn usual(kind: RoadKind) -> Self {
        match kind {
            RoadKind::Street => Self::Bricks,
            _ => Self::None,
        }
    }

    /// How high its kerb stands above the road, in metres.
    pub fn kerb(self) -> f32 {
        match self {
            Self::None => 0.0,
            Self::Bricks => 0.07,
            Self::Blocks | Self::Patterned => 0.15,
        }
    }
}

/// What cars drive on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    #[default]
    Asphalt,
    /// Concrete blocks, with a red band along both edges.
    Blocks,
}

impl Surface {
    pub const ALL: [Self; 2] = [Self::Asphalt, Self::Blocks];

    pub fn label(self) -> &'static str {
        match self {
            Self::Asphalt => "Asphalt",
            Self::Blocks => "Paving blocks",
        }
    }
}

/// What grows in rows on both sides of a road.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trees {
    None,
    /// Small ones with round crowns.
    Shade,
    /// Slim, dark columns of hanging leaves, close together, as in the parks of
    /// the capital.
    Columns,
    /// Coconut palms.
    Palms,
}

impl Trees {
    pub const ALL: [Self; 4] = [Self::None, Self::Shade, Self::Columns, Self::Palms];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Shade => "Round crowns",
            Self::Columns => "Tall columns",
            Self::Palms => "Palms",
        }
    }
}

/// A road runs through its points, in a smooth curve.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Road {
    pub id: Id,
    pub name: String,
    pub visible: bool,
    pub kind: RoadKind,
    /// Metres from edge to edge.
    pub width: f32,
    /// From 0 for fresh asphalt to 1 for a road that is falling apart.
    pub wear: f32,
    /// Poles and cables beside it.
    #[serde(default)]
    pub lines: Lines,
    /// What people walk on beside it. Without a choice it is as usual for its kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pavement: Option<Pavement>,
    #[serde(default)]
    pub surface: Surface,
    /// How wide the strip with hedges and trees between its two directions is,
    /// in metres. It belongs to the width of the road, and 0 stands for none.
    #[serde(default)]
    pub median: f32,
    /// What grows on both sides of it. Without a choice only boulevards and
    /// streets with ornaments have trees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trees: Option<Trees>,
    /// All of its lanes lead from its first point to its last, as round a
    /// roundabout or on a slip road.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub one_way: bool,
    pub points: Vec<RoadPoint>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RoadPoint {
    pub place: Vec2,
    /// Of the road itself, in metres above zero. The ground comes to meet it.
    pub height: f32,
    /// From here to the next point the road stands on pillars.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bridge: bool,
    /// From here to the next point the road runs through a tunnel. The ground
    /// above it stays as it is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tunnel: bool,
}

impl RoadPoint {
    /// A point on the ground.
    pub fn new(place: Vec2, height: f32) -> Self {
        Self { place, height, ..Self::default() }
    }
}

impl Road {
    pub const MAX_POINTS: usize = 2000;
    /// A highway with less than this on either side of its middle is a ramp that
    /// leads one way, in metres. Matches roads.wgsl.
    pub const TWO_WAY: f32 = 6.0;
    /// Anything narrower than this between two directions is not planted, in metres.
    pub const NARROWEST_MEDIAN: f32 = 0.8;
    /// How far it may lie above or below zero, in metres.
    pub const HEIGHTS: std::ops::RangeInclusive<f32> = -1000.0..=4000.0;

    /// A road that is not part of a scene yet. Adding it gives it an ID.
    pub fn new(kind: RoadKind, points: Vec<RoadPoint>) -> Self {
        Self {
            id: Id::default(),
            name: kind.label().into(),
            visible: true,
            kind,
            width: kind.width(),
            wear: match kind {
                RoadKind::Highway => 0.15,
                RoadKind::Main => 0.45,
                RoadKind::Street => 0.4,
                RoadKind::Lane => 0.75,
            },
            lines: Lines::usual(kind),
            pavement: None,
            surface: Surface::Asphalt,
            median: 0.0,
            trees: None,
            one_way: false,
            points,
        }
    }

    pub fn trees(&self) -> Trees {
        let fine = self.middle() > 0.0 || self.pavement() == Pavement::Patterned;
        match self.kind {
            RoadKind::Highway => Trees::None,
            _ => self.trees.unwrap_or(if fine { Trees::Shade } else { Trees::None }),
        }
    }

    pub fn pavement(&self) -> Pavement {
        match self.kind {
            // Nobody walks there.
            RoadKind::Highway => Pavement::None,
            kind => self.pavement.unwrap_or(Pavement::usual(kind)),
        }
    }

    /// How wide its planted middle can be, since both directions need a lane.
    pub fn middle(&self) -> f32 {
        const LANE: f32 = 2.8;
        let wide = self.median.min(self.width - 2.0 * LANE);
        match self.kind {
            RoadKind::Main | RoadKind::Street if wide >= Self::NARROWEST_MEDIAN => wide,
            _ => 0.0,
        }
    }

    pub fn course(&self) -> Course {
        let points = self.points.iter().map(|point| (point.place, point.height));
        Course::through(&points.collect::<Vec<_>>())
    }

    /// Every number that shapes it, besides its points.
    pub fn settings(&mut self) -> Vec<Setting<'_>> {
        vec![
            Setting::new(
                "Width",
                Unit::Metres,
                2.5..=40.0,
                &mut self.width,
                "From edge to edge",
            ),
            Setting::new(
                "Wear",
                Unit::Share,
                0.0..=1.0,
                &mut self.wear,
                "Cracks, patches and holes",
            ),
            Setting::new(
                "Planted middle",
                Unit::Metres,
                0.0..=8.0,
                &mut self.median,
                "Hedges, trees and lamps between the two directions",
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec2;

    #[test]
    fn bridges_are_only_written_down_where_they_are() {
        let point = |x: f32, bridge| RoadPoint {
            place: vec2(x, 0.0),
            height: 4.0,
            bridge,
            tunnel: false,
        };
        let road = Road::new(RoadKind::Main, vec![point(0.0, false), point(50.0, true)]);
        let text = serde_json::to_string(&road).unwrap();
        assert_eq!(text.matches("bridge").count(), 1);
        assert_eq!(serde_json::from_str::<Road>(&text).unwrap(), road);
        assert_eq!(road.course().length, 50.0);
    }
}
