//! Towns and buildings, as plain data. A town says which land is built on and
//! how; where its houses stand follows from the streets. A building was placed
//! by hand.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::{Id, RoadKind, Setting, Unit};

/// What a building is. No two of a kind look the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildingKind {
    /// A traditional home: pavilions and a family temple behind a wall.
    Compound,
    /// A house of today with a tiled roof and Balinese ornaments.
    House,
    /// White walls, arches, a flat roof and a pool.
    Villa,
    /// A small, simple home.
    Cottage,
    /// Shops side by side, with homes above them.
    Shophouses,
    /// A small shop or food stall.
    Warung,
    MiniMart,
    /// Rooms to let, on two or three floors.
    Guesthouse,
    /// A bank, an office or a clinic.
    Office,
    /// An open wooden hall with tables.
    Cafe,
    /// A temple with a split gate, shrines and towers of roofs.
    Temple,
    /// The hall where a neighbourhood meets, with its drum tower.
    Hall,
    /// A roof over the lanes of a highway, with booths.
    TollGate,
    /// A huge billboard on an empty plot, with a stall or rubble below it.
    Billboard,
    /// A building of bare concrete that nobody has finished yet.
    Unfinished,
    /// The monument of the capital: a tower like the bell of a priest, on a
    /// terrace in a pond, with a garden behind walls and gates around it.
    Monument,
    /// Lawns with trees, and with benches and lamps along the lanes through them.
    Park,
    /// A field for games, with courts beside it if there is room.
    Field,
    /// A paved square with a mosaic.
    Square,
}

impl BuildingKind {
    pub const ALL: [Self; 19] = [
        Self::Compound,
        Self::House,
        Self::Villa,
        Self::Cottage,
        Self::Shophouses,
        Self::Warung,
        Self::MiniMart,
        Self::Guesthouse,
        Self::Office,
        Self::Cafe,
        Self::Temple,
        Self::Hall,
        Self::TollGate,
        Self::Billboard,
        Self::Unfinished,
        Self::Monument,
        Self::Park,
        Self::Field,
        Self::Square,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Compound => "Balinese home",
            Self::House => "House",
            Self::Villa => "Villa",
            Self::Cottage => "Cottage",
            Self::Shophouses => "Shophouses",
            Self::Warung => "Warung",
            Self::MiniMart => "Mini mart",
            Self::Guesthouse => "Guesthouse",
            Self::Office => "Office",
            Self::Cafe => "Café",
            Self::Temple => "Temple",
            Self::Hall => "Village hall",
            Self::TollGate => "Toll gate",
            Self::Billboard => "Billboard",
            Self::Unfinished => "Building site",
            Self::Monument => "Monument",
            Self::Park => "Park",
            Self::Field => "Sports ground",
            Self::Square => "Square",
        }
    }

    /// The usual width and depth of the land it stands on, in metres.
    pub fn size(self) -> Vec2 {
        let (width, depth) = match self {
            Self::Compound => (21.0, 27.0),
            Self::House => (13.0, 21.0),
            Self::Villa => (17.0, 25.0),
            Self::Cottage => (9.0, 13.0),
            Self::Shophouses => (18.0, 18.0),
            Self::Warung => (8.0, 13.0),
            Self::MiniMart => (16.0, 21.0),
            Self::Guesthouse => (20.0, 28.0),
            Self::Office => (22.0, 26.0),
            Self::Cafe => (15.0, 20.0),
            Self::Temple => (36.0, 48.0),
            Self::Hall => (22.0, 24.0),
            Self::TollGate => (34.0, 14.0),
            Self::Billboard => (8.0, 9.0),
            Self::Unfinished => (13.0, 17.0),
            Self::Monument => (132.0, 132.0),
            Self::Park => (60.0, 60.0),
            Self::Field => (52.0, 84.0),
            Self::Square => (24.0, 24.0),
        };
        Vec2::new(width, depth)
    }

    /// The largest land it can stand on, in metres.
    pub fn largest(self) -> Vec2 {
        match self {
            Self::Monument => Vec2::splat(200.0),
            Self::Park | Self::Field => Vec2::splat(400.0),
            _ => Vec2::new(80.0, 100.0),
        }
    }

    /// Whether the ground of its land stays as it is, with a lawn on it.
    pub fn is_green(self) -> bool {
        matches!(self, Self::Monument | Self::Park | Self::Field)
    }
}

/// Land along streets that is built on by rules. A place belongs to the town
/// whose circle holds it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Town {
    pub id: Id,
    pub name: String,
    pub visible: bool,
    /// Every random detail follows from this number.
    pub seed: u32,
    /// East and south.
    pub centre: Vec2,
    pub radius: f32,
    /// From a few homes between gardens to wall to wall. With 0 its land is kept
    /// free, also inside of another town.
    pub density: f32,
    /// How many of the houses along its streets are shops.
    pub shops: f32,
    /// How many homes are traditional ones. The others are of today.
    pub tradition: f32,
    /// How many floors its tallest houses have.
    pub floors: f32,
    /// How messy the cables above its streets are.
    pub mess: f32,
    /// How many banners and billboards stand along its streets.
    #[serde(default = "Town::usual_signs")]
    pub signs: f32,
    /// How much of the land behind the houses at its streets is built on.
    #[serde(default = "Town::usual_alleys")]
    pub alleys: f32,
}

impl Town {
    fn usual_signs() -> f32 {
        0.4
    }

    fn usual_alleys() -> f32 {
        1.0
    }

    /// A town that is not part of a scene yet. Adding it gives it an ID.
    pub fn new(name: &str, centre: Vec2, radius: f32) -> Self {
        Self {
            id: Id::default(),
            name: name.into(),
            visible: true,
            seed: 1,
            centre,
            radius,
            density: 0.85,
            shops: 0.4,
            tradition: 0.5,
            floors: 3.0,
            mess: 0.5,
            signs: Self::usual_signs(),
            alleys: Self::usual_alleys(),
        }
    }

    /// Every number that shapes it, besides where it is.
    pub fn settings(&mut self) -> Vec<Setting<'_>> {
        vec![
            Setting::new(
                "Radius",
                Unit::Metres,
                30.0..=3000.0,
                &mut self.radius,
                "How far from its middle streets are built on",
            ),
            Setting::new(
                "Density",
                Unit::Share,
                0.0..=1.0,
                &mut self.density,
                "From a few homes between gardens to wall to wall. At 0 the land is kept free, even inside another town",
            ),
            Setting::new(
                "Shops",
                Unit::Share,
                0.0..=1.0,
                &mut self.shops,
                "How many of the houses along its streets are shops. Wide streets have more of them",
            ),
            Setting::new(
                "Tradition",
                Unit::Share,
                0.0..=1.0,
                &mut self.tradition,
                "How many homes are traditional ones behind walls. The others are of today",
            ),
            Setting::new(
                "Floors",
                Unit::None,
                1.0..=5.0,
                &mut self.floors,
                "How many floors its tallest houses have",
            ),
            Setting::new(
                "Tangle",
                Unit::Share,
                0.0..=1.0,
                &mut self.mess,
                "How messy the cables above its streets are",
            ),
            Setting::new(
                "Banners",
                Unit::Share,
                0.0..=1.0,
                &mut self.signs,
                "How many banners and billboards stand along its streets",
            ),
            Setting::new(
                "Alleys",
                Unit::Share,
                0.0..=1.0,
                &mut self.alleys,
                "How much of the land behind the houses at its streets is built on",
            ),
        ]
    }
}

/// A single building that was placed by hand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Building {
    pub id: Id,
    pub name: String,
    pub kind: BuildingKind,
    /// Every detail of it follows from this number.
    pub seed: u32,
    /// The middle of its land, east and south.
    pub place: Vec2,
    /// Compass bearing that its front faces, in degrees.
    pub facing: f32,
    /// Of its land, in metres.
    pub width: f32,
    pub depth: f32,
}

impl Building {
    pub fn new(kind: BuildingKind, place: Vec2, facing: f32, seed: u32) -> Self {
        let size = kind.size();
        Self {
            id: Id::default(),
            name: kind.label().into(),
            kind,
            seed,
            place,
            facing,
            width: size.x,
            depth: size.y,
        }
    }

    /// Which way leads from its front into it.
    pub fn inward(&self) -> Vec2 {
        let (sin, cos) = self.facing.to_radians().sin_cos();
        // North is up on the map, which is the negative second axis.
        Vec2::new(-sin, cos)
    }

    pub fn settings(&mut self) -> Vec<Setting<'_>> {
        let most = self.kind.largest();
        vec![
            Setting::new(
                "Facing",
                Unit::Degrees,
                0.0..=360.0,
                &mut self.facing,
                "Compass bearing that its front faces: 0° is north, 90° is east",
            ),
            Setting::new(
                "Width",
                Unit::Metres,
                6.0..=most.x,
                &mut self.width,
                "Of its land, along the front",
            ),
            Setting::new(
                "Depth",
                Unit::Metres,
                8.0..=most.y,
                &mut self.depth,
                "Of its land, from the front to the back",
            ),
        ]
    }
}

/// Which lines run along a road.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lines {
    #[default]
    None,
    /// Electricity: tall poles with bare wires, and a bundle below them.
    Power,
    /// Telephone and internet: shorter poles, and a cable to every house.
    Telecom,
    Both,
}

impl Lines {
    pub const ALL: [Self; 4] = [Self::None, Self::Power, Self::Telecom, Self::Both];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Power => "Electricity",
            Self::Telecom => "Telecom",
            Self::Both => "Both",
        }
    }

    /// What usually runs along a road.
    pub fn usual(kind: RoadKind) -> Self {
        match kind {
            RoadKind::Highway => Self::None,
            _ => Self::Both,
        }
    }

    pub fn power(self) -> bool {
        matches!(self, Self::Power | Self::Both)
    }

    pub fn telecom(self) -> bool {
        matches!(self, Self::Telecom | Self::Both)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buildings_face_the_way_the_compass_says() {
        let into = |facing| Building::new(BuildingKind::House, Vec2::ZERO, facing, 1).inward();
        // One that faces south is entered towards the north.
        assert!(into(180.0).abs_diff_eq(Vec2::new(0.0, -1.0), 1e-6));
        assert!(into(90.0).abs_diff_eq(Vec2::new(-1.0, 0.0), 1e-6));
    }
}
