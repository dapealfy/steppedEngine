//! What an AI can ask for around towns and buildings.

use schemars::JsonSchema;
use serde::Deserialize;
use studio_core::{Building, BuildingKind, Lines, Town};

use crate::calls::Point;

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateTown {
    /// Its middle, as [x, z]. Houses line every street, lane and main road around it, so build those first.
    pub centre: Point,
    pub name: Option<String>,
    pub settings: Option<TownSettings>,
}

/// What is left out stays as it is, or is as usual for a new town.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TownSettings {
    /// How far it reaches, in metres. 300 if left out.
    #[schemars(range(min = 30, max = 3000))]
    pub radius: Option<f32>,
    /// From 0 for nothing at all to 1 for wall to wall. A town with 0 keeps its land free even inside another town, for a field or a square between the houses.
    #[schemars(range(min = 0, max = 1))]
    pub density: Option<f32>,
    /// Share of the houses at its streets that are shops.
    #[schemars(range(min = 0, max = 1))]
    pub shops: Option<f32>,
    /// Share of its homes that are traditional compounds with a family temple. The others are houses and villas of today.
    #[schemars(range(min = 0, max = 1))]
    pub tradition: Option<f32>,
    /// Of its tallest houses.
    #[schemars(range(min = 1, max = 5))]
    pub floors: Option<f32>,
    /// How messy the cables above its streets are.
    #[schemars(range(min = 0, max = 1))]
    pub tangle: Option<f32>,
    /// Plots along its streets without a house, some with a billboard.
    #[schemars(range(min = 0, max = 1))]
    pub banners: Option<f32>,
    /// How much of the land behind the houses at its streets is built on. 0 leaves fields there.
    #[schemars(range(min = 0, max = 1))]
    pub alleys: Option<f32>,
    /// So many times the usual traffic.
    #[schemars(range(min = 0, max = 5))]
    pub traffic: Option<f32>,
    /// Another number builds another town.
    pub seed: Option<u32>,
}

impl TownSettings {
    pub fn change(&self, town: &mut Town) {
        for (value, setting) in [
            (self.radius, &mut town.radius),
            (self.density, &mut town.density),
            (self.shops, &mut town.shops),
            (self.tradition, &mut town.tradition),
            (self.floors, &mut town.floors),
            (self.tangle, &mut town.mess),
            (self.banners, &mut town.signs),
            (self.alleys, &mut town.alleys),
            (self.traffic, &mut town.traffic),
        ] {
            *setting = value.unwrap_or(*setting);
        }
        town.seed = self.seed.unwrap_or(town.seed);
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceBuilding {
    #[schemars(length(min = 1, max = 64))]
    pub buildings: Vec<NewBuilding>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewBuilding {
    pub kind: BuildingKindName,
    /// The middle of its land, as [x, z].
    pub place: Point,
    pub name: Option<String>,
    pub pose: Option<BuildingPose>,
}

/// What is left out stays as it is, or is as usual for its kind.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BuildingPose {
    /// Compass bearing that its front faces, in degrees. Towards the closest road if left out.
    #[schemars(range(min = 0, max = 360))]
    pub facing: Option<f32>,
    /// Of its land along the front, in metres. At most 80, but 200 for a monument, 260 for a statue or a quarry, and 400 for a park or a field. An office that is wider than 32 becomes one of the government.
    #[schemars(range(min = 6, max = 400))]
    pub width: Option<f32>,
    /// Of its land from the front to the back, in metres. At most 100, but 200 for a monument, 260 for a statue or a quarry, and 400 for a park or a field.
    #[schemars(range(min = 8, max = 400))]
    pub depth: Option<f32>,
    /// Another number gives it another look.
    pub seed: Option<u32>,
}

impl BuildingPose {
    pub fn change(&self, building: &mut Building) {
        building.facing = self.facing.unwrap_or(building.facing);
        building.width = self.width.unwrap_or(building.width);
        building.depth = self.depth.unwrap_or(building.depth);
        building.seed = self.seed.unwrap_or(building.seed);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BuildingKindName {
    Compound,
    House,
    Villa,
    Cottage,
    Shophouses,
    Warung,
    MiniMart,
    Guesthouse,
    Office,
    Cafe,
    /// One walks in and orders at a counter. At least 13.6 m wide and 20 m deep.
    FastFood,
    Temple,
    Hall,
    TollGate,
    Billboard,
    Unfinished,
    /// A tower like the bell of a priest on a terrace in a pond, after that of Bajra Sandhi in Denpasar.
    Monument,
    /// Lawns with trees, and benches and lamps along the lanes that run through it.
    Park,
    /// A football field, or one for parades with courts on both sides if it is 240 by 120 m or more.
    Field,
    /// Paved, with a mosaic, and with two stone giants if it is 18 m or more on both sides.
    Square,
    /// An airport with a runway, taxiway, apron and terminal.
    Airport,
    Parking,
    /// Vishnu riding Garuda, 121 m tall with its tower and hall, after Garuda Wisnu Kencana. Level its ground first.
    Statue,
    /// A lawn between towering pillars of limestone, with the head of Garuda at its far end, after the Lotus Pond of Garuda Wisnu Kencana.
    Quarry,
    /// A gate, a quay, a ticket hall and a pier 85 m into the sea. Its front lies 9.55 m above the sea, and the ground has to
    /// be dug for it. Always 78 m wide and 210 m deep.
    Harbour,
    GasStation,
    /// Bars, a dance floor and a roof terrace behind a garden, all of which one can walk through. It is always 28 m wide and 44 m deep.
    NightClub,
    /// The club Merak, with a yard behind it that is open to the fields. Always 43 m wide and 54 m deep.
    Merak,
    /// A bank with a path into the rice. Always 2 m wide. Level the field first.
    FieldBank,
    /// A stand that lends scooters. Always 13 m wide and 8 m deep.
    Rental,
    /// A shelter where drivers fetch people. Always 7.4 m wide and 2.4 m deep.
    PickUp,
    /// An eating house that is open to its lane, with a yard and rooms behind it. Always 10 m wide and 24 m deep.
    Komang,
    /// An old cinema with a foyer and a hall, shut for years. Always 22 m wide and 42 m deep.
    Cinema,
    /// A pawnshop with a counter behind bars. Always 7 m wide and 11 m deep.
    Pawnshop,
    /// An old boat ramp into the sea. Always 14 m wide and 46 m deep. Only fits the place that was heaped up for it.
    Slipway,
    /// One walks in to try on clothes and buy them. At least 12 m wide and 15 m deep.
    ClothesShop,
    /// Lanes of white tents below a shade net, full of clothes, bags and carvings. Always 30 m wide and 41 m deep.
    FleaMarket,
    /// A temple on a headland with a car park, courts, a stage and cliff paths. Always 264 m by 210 m, only on ground shaped for it.
    CliffTemple,
}

impl From<BuildingKindName> for BuildingKind {
    fn from(kind: BuildingKindName) -> Self {
        // Both lists are in the same order.
        Self::ALL[kind as usize]
    }
}

/// The lines beside a road.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LinesName {
    None,
    Power,
    Telecom,
    Both,
}

impl From<LinesName> for Lines {
    fn from(lines: LinesName) -> Self {
        Self::ALL[lines as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_stand_for_the_same_things_as_in_the_scene() {
        for (index, kind) in BuildingKind::ALL.into_iter().enumerate() {
            let text = serde_json::to_value(kind).unwrap();
            let name: BuildingKindName = serde_json::from_value(text).unwrap();
            assert_eq!((name as usize, BuildingKind::from(name)), (index, kind));
        }
        for lines in Lines::ALL {
            let text = serde_json::to_value(lines).unwrap();
            let name: LinesName = serde_json::from_value(text).unwrap();
            assert_eq!(Lines::from(name), lines);
        }
    }
}
