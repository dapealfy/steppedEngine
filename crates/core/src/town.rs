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
    /// A restaurant of a chain that sells burgers and fried chicken. One can walk into it.
    FastFood,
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
    /// A coastal airport with a runway, apron and terminal.
    Airport,
    Parking,
    /// A colossal statue of Vishnu riding Garuda, of copper gone green with a
    /// crown of gold, on a tower above a white hall: 121 m in all, after Garuda
    /// Wisnu Kencana.
    Statue,
    /// A court cut out of a limestone hill: a lawn between towering pillars of
    /// rock that were left standing, with the head of Garuda at its far end,
    /// after the Lotus Pond of Garuda Wisnu Kencana.
    Quarry,
    /// An old harbour: a gate and a drive down to a quay, a hall where tickets are sold, a pier
    /// with boats, and all that lies around. The ground has to be dug for it: see `harbour`.
    Harbour,
    /// A fuel forecourt and a walk-in mini mart.
    GasStation,
    /// An old warehouse full of antiques and plants, with a garden in front, bars, a
    /// dance floor and a roof terrace. One can walk through all of it.
    NightClub,
    /// The club Merak: a dark front with the lit tail of a peacock above its doors, a
    /// passage beside it, and behind it a yard that is open to the fields.
    Merak,
    /// A bank of earth with a path on it that leads into the rice.
    FieldBank,
    /// A stand that lends scooters.
    Rental,
    /// A shelter where drivers fetch those who have called them.
    PickUp,
    /// The warung of Ibu Komang: an eating house that is open to its lane, and behind it a yard
    /// with rooms to let. One can walk through all of it.
    Komang,
    /// The cinema Utara, which has been shut for years: a foyer and a hall that one can walk into.
    Cinema,
    /// A pawnshop: a counter behind bars, and shelves full of what people have given for money.
    Pawnshop,
    /// An old boat ramp that goes down from a road into the sea. The ground has to be heaped up
    /// for it: see `slipway`.
    Slipway,
    /// A shop for clothes, in which one sees them on oneself before one buys them.
    ClothesShop,
    /// A flea market on land of an odd shape: lanes of white tents below a shade net, with its
    /// name in rusty letters over the way in. One can walk through all of it.
    FleaMarket,
    /// Pura Luhur Ulukarang on its headland, after Pura Luhur Uluwatu: a car park, a garden, long stairs up to three
    /// courts at the tip, paths along the cliffs on both sides, and the stage of the fire dance. The ground has to be
    /// shaped for it: see `cliff_temple`.
    CliffTemple,
}

impl BuildingKind {
    pub const ALL: [Self; 38] = [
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
        Self::FastFood,
        Self::Temple,
        Self::Hall,
        Self::TollGate,
        Self::Billboard,
        Self::Unfinished,
        Self::Monument,
        Self::Park,
        Self::Field,
        Self::Square,
        Self::Airport,
        Self::Parking,
        Self::Statue,
        Self::Quarry,
        Self::Harbour,
        Self::GasStation,
        Self::NightClub,
        Self::Merak,
        Self::FieldBank,
        Self::Rental,
        Self::PickUp,
        Self::Komang,
        Self::Cinema,
        Self::Pawnshop,
        Self::Slipway,
        Self::ClothesShop,
        Self::FleaMarket,
        Self::CliffTemple,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Compound => "Island home",
            Self::House => "House",
            Self::Villa => "Villa",
            Self::Cottage => "Cottage",
            Self::Shophouses => "Shophouses",
            Self::Warung => "Warung",
            Self::MiniMart => "Mini mart",
            Self::Guesthouse => "Guesthouse",
            Self::Office => "Office",
            Self::Cafe => "Café",
            Self::FastFood => "Fast food restaurant",
            Self::Temple => "Temple",
            Self::Hall => "Village hall",
            Self::TollGate => "Toll gate",
            Self::Billboard => "Billboard",
            Self::Unfinished => "Building site",
            Self::Monument => "Monument",
            Self::Park => "Park",
            Self::Field => "Sports ground",
            Self::Square => "Square",
            Self::Airport => "Airport",
            Self::Parking => "Car park",
            Self::Statue => "Colossal statue",
            Self::Quarry => "Limestone court",
            Self::Harbour => "Harbour",
            Self::GasStation => "Gas station",
            Self::NightClub => "Night club",
            Self::Merak => "Club Merak",
            Self::FieldBank => "Bank in the rice",
            Self::Rental => "Scooter rental",
            Self::PickUp => "Pick-up point",
            Self::Komang => "Warung Komang",
            Self::Cinema => "Cinema",
            Self::Pawnshop => "Pawnshop",
            Self::Slipway => "Boat ramp",
            Self::ClothesShop => "Clothes shop",
            Self::FleaMarket => "Flea market",
            Self::CliffTemple => "Temple on the cliff",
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
            Self::FastFood => (16.0, 24.0),
            Self::Temple => (36.0, 48.0),
            Self::Hall => (22.0, 24.0),
            Self::TollGate => (34.0, 14.0),
            Self::Billboard => (8.0, 9.0),
            Self::Unfinished => (13.0, 17.0),
            Self::Monument => (132.0, 132.0),
            Self::Park => (60.0, 60.0),
            Self::Field => (52.0, 84.0),
            Self::Square => (24.0, 24.0),
            Self::Parking => (282.0, 39.0),
            Self::Airport => (1050.0, 300.0),
            Self::Statue => (120.0, 140.0),
            Self::Quarry => (150.0, 160.0),
            Self::Harbour => (crate::harbour::SIZE.x, crate::harbour::SIZE.y),
            Self::GasStation => (20.0, 26.0),
            Self::NightClub => (28.0, 44.0),
            Self::Merak => (43.0, 54.0),
            Self::FieldBank => (2.0, 64.0),
            Self::Rental => (13.0, 8.0),
            Self::PickUp => (7.4, 2.4),
            Self::Komang => (10.0, 24.0),
            Self::Cinema => (22.0, 42.0),
            Self::Pawnshop => (7.0, 11.0),
            Self::Slipway => (14.0, 46.0),
            Self::ClothesShop => (15.0, 21.0),
            Self::FleaMarket => (30.0, 41.0),
            Self::CliffTemple => (crate::cliff_temple::SIZE.x, crate::cliff_temple::SIZE.y),
        };
        Vec2::new(width, depth)
    }

    /// The largest land it can stand on, in metres.
    pub fn largest(self) -> Vec2 {
        match self {
            Self::Monument => Vec2::splat(200.0),
            Self::Park | Self::Field | Self::Parking => Vec2::splat(400.0),
            Self::Airport => Vec2::new(1400.0, 500.0),
            Self::Statue | Self::Quarry => Vec2::splat(260.0),
            Self::NightClub | Self::Harbour | Self::Merak | Self::Rental | Self::PickUp | Self::Komang | Self::Cinema => self.size(),
            Self::Pawnshop | Self::Slipway | Self::FleaMarket | Self::CliffTemple => self.size(),
            Self::FieldBank => Vec2::new(2.0, 120.0),
            _ => Vec2::new(80.0, 100.0),
        }
    }

    /// The smallest land it can stand on, in metres. A night club and a harbour always need the same.
    pub fn smallest(self) -> Vec2 {
        match self {
            Self::Airport => Vec2::new(400.0, 180.0),
            Self::GasStation => Vec2::new(14.0, 22.0),
            Self::NightClub | Self::Harbour | Self::Merak | Self::Rental | Self::PickUp | Self::Komang | Self::Cinema => self.size(),
            Self::Pawnshop | Self::Slipway | Self::FleaMarket | Self::CliffTemple => self.size(),
            Self::FieldBank => Vec2::new(2.0, 12.0),
            Self::MiniMart | Self::ClothesShop => Vec2::new(12.0, 15.0),
            Self::FastFood => Vec2::new(13.6, 20.0),
            _ => Vec2::new(6.0, 8.0),
        }
    }

    /// Whether the ground of its land stays as it is, with a lawn on it.
    pub fn is_green(self) -> bool {
        matches!(self, Self::Monument | Self::Park | Self::Field | Self::Quarry)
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
    /// How many plots along its streets have no house. Huge billboards stand on some of them.
    #[serde(default = "Town::usual_signs")]
    pub signs: f32,
    /// How much of the land behind the houses at its streets is built on.
    #[serde(default = "Town::usual_alleys")]
    pub alleys: f32,
    /// How many times as much traffic as elsewhere is on its streets.
    #[serde(default = "Town::usual_traffic")]
    pub traffic: f32,
}

impl Town {
    fn usual_signs() -> f32 {
        0.4
    }

    fn usual_alleys() -> f32 {
        1.0
    }

    fn usual_traffic() -> f32 {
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
            traffic: Self::usual_traffic(),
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
                "How many plots along its streets have no house. Huge billboards stand on some of them",
            ),
            Setting::new(
                "Alleys",
                Unit::Share,
                0.0..=1.0,
                &mut self.alleys,
                "How much of the land behind the houses at its streets is built on",
            ),
            Setting::new(
                "Traffic",
                Unit::None,
                0.0..=5.0,
                &mut self.traffic,
                "How many times as much traffic as elsewhere is on its streets. Where they are full most people ride a scooter",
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

    /// How many metres a place lies outside of its land.
    pub fn away(&self, place: Vec2) -> f32 {
        let (into, from) = (self.inward(), place - self.place);
        let off = Vec2::new(from.perp_dot(into), from.dot(into)).abs() - 0.5 * Vec2::new(self.width, self.depth);
        off.max(Vec2::ZERO).length()
    }

    pub fn settings(&mut self) -> Vec<Setting<'_>> {
        let (least, most) = (self.kind.smallest(), self.kind.largest());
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
                least.x..=most.x,
                &mut self.width,
                "Of its land, along the front",
            ),
            Setting::new(
                "Depth",
                Unit::Metres,
                least.y..=most.y,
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

    #[test]
    fn buildings_know_how_far_away_a_place_is() {
        let hall = Building { width: 30.0, depth: 10.0, ..Building::new(BuildingKind::Hall, Vec2::ZERO, 90.0, 1) };
        // Its front looks east, so it is wide from north to south.
        assert_eq!(hall.away(Vec2::new(4.0, -14.0)), 0.0);
        assert!((hall.away(Vec2::new(8.0, 0.0)) - 3.0).abs() < 1e-5);
        assert!((hall.away(Vec2::new(-8.0, 19.0)) - 5.0).abs() < 1e-5);
    }
}
