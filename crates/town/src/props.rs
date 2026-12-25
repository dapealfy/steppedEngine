//! Props: boats, benches, crates and other things that were modelled in Tripo. The library holds
//! their triangles and pictures once, and studio-render draws every copy from there, as finely as
//! its distance asks for. So a hundred chairs cost little more than one, and none of them ends up
//! in the triangles of a building.
//!
//! In a building, where people and cars run into it:
//!     kit.prop(Prop::Bench, vec3(2.0, 0.0, 0.5), PI);
//! On its own, wherever it is in this frame and was in the one before, and solid for nobody:
//!     shown.mesh.prop(Prop::Helmet, now, before);
//!
//! Every prop has its real size, y up, and its front along +z. The middle of its foot is its
//! origin, or for what floats the place on the water in its middle. To make a new one see
//! scripts/props/make.py. Its name has to be in the list below.

use std::sync::LazyLock;

use glam::{Mat3, Mat4, Vec3, vec3};
use serde::Deserialize;

use crate::mesh::{Firm, Kit, Mesh, Paint, look};

macro_rules! props {
    ($($(#[$about:meta])* $prop:ident $name:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Prop {
            $($(#[$about])* $prop,)*
        }

        impl Prop {
            pub const ALL: &[Self] = &[$(Self::$prop,)*];

            /// What its files are called.
            pub fn name(self) -> &'static str {
                [$($name,)*][self as usize]
            }
        }

        const SHAPES: &[&str] = &[$(include_str!(concat!("../../../assets/town/props/", $name, ".json")),)*];
    };
}

props! {
    /// A white fast boat for some 80 passengers.
    Ferry "ferry",
    /// A painted fishing boat with outriggers.
    Jukung "jukung",
    /// An old wooden freighter.
    CargoBoat "cargoboat",
    /// A small rusty harbour crane.
    Crane "crane",
    /// A few crates of fresh fish.
    FishCrates "fishcrates",
    NetPile "netpile",
    RopeCoil "ropecoil",
    Bollard "bollard",
    /// An old tyre that stands upright, or hangs on a quay to keep boats off it.
    Tyre "tyre",
    /// Three oil drums.
    Drums "drums",
    /// A wooden waiting bench with a back, long enough to sleep on. Its seat is 0.45 m high.
    Bench "bench",
    Handcart "handcart",
    /// A stall on wheels that sells food.
    FoodCart "foodcart",
    PlasticChair "plasticchair",
    ChairStack "chairstack",
    LifeRing "lifering",
    Anchor "anchor",
    /// A passenger jet with its wheels down. The axis of its body is 4.9 m above the bottom of its
    /// wheels, and its nose points along +z as every front does.
    Airliner "airliner",
    /// A golden peacock of metal.
    Peacock "peacock",
    WheelieBin "wheeliebin",
    BeerCrates "beercrates",
    /// A worn black travel bag.
    Bag "bag",
    /// The orange helmet of RydeGo, empty inside.
    Helmet "helmet",
    /// A sports bag full of banknotes, half open.
    CashBag "cashbag",
    Hoe "hoe",
    Lantern "lantern",
    Rucksack "rucksack",
    Parcel "parcel",
    Fridge "fridge",
    SnackShelf "snackshelf",
    NoodleShelf "noodleshelf",
    IceChest "icechest",
    Counter "counter",
    CoffeeMachine "coffeemachine",
    FuelPump "fuelpump",
    GasBottles "gasbottles",
    CashMachine "cashmachine",
    LitterBin "litterbin",
    /// Soap, shampoo and washing powder.
    SoapShelf "soapshelf",
    /// Large bottles of drinking water in a rack.
    WaterGallons "watergallons",
    /// Bottles of engine oil in a red rack.
    OilRack "oilrack",
    /// A stool of thin plastic, 0.44 m high. It is grey, to be dyed.
    Stool "stool",
    /// A white plastic chair whose seat is 0.42 m high.
    WhiteChair "whitechair",
    /// Two flames on a table. Pans stand 0.13 m above its feet.
    Stove "stove",
    /// With hot oil and tempe in it.
    Wok "wok",
    RiceCooker "ricecooker",
    /// On a stand of its own.
    Fan "fan",
    CeilingFan "ceilingfan",
    /// One seat of a cinema, tipped up. They stand 0.55 m apart.
    CinemaSeat "cinemaseat",
    /// A small green bottle of gas.
    GasTank "gastank",
    Thermos "thermos",
    EnamelPot "enamelpot",
    PlasticCrate "plasticcrate",
    /// For when the power is gone.
    Generator "generator",
    Torch "torch",
    Television "television",
    /// From the seventies, in a case of wood.
    OldTelevision "oldtelevision",
    Ukulele "ukulele",
    Laptop "laptop",
    Camera "camera",
    Drill "drill",
    CassettePlayer "cassetteplayer",
    AlarmClock "alarmclock",
    Boombox "boombox",
    CashRegister "cashregister",
    Suitcase "suitcase",
}

/// How large a prop is and where nobody gets through it, in its own frame.
#[derive(Clone, Debug, Deserialize)]
pub struct Shape {
    pub low: Vec3,
    pub high: Vec3,
    /// The lowest and the highest corner of each box.
    pub firm: Vec<[Vec3; 2]>,
    /// It lies in the water, and moves with it.
    #[serde(default)]
    pub floats: bool,
    /// There is no model of it yet, so a plain box stands in its place.
    #[serde(default)]
    pub missing: bool,
}

static ALL_SHAPES: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    let read = |text: &&str| serde_json::from_str(text).expect("scripts/props/make.py wrote it");
    SHAPES.iter().map(read).collect()
});

impl Prop {
    pub fn shape(self) -> &'static Shape {
        &ALL_SHAPES[self as usize]
    }

    /// How many metres it measures from left to right, upwards, and from front to back.
    pub fn size(self) -> Vec3 {
        self.shape().high - self.shape().low
    }
}

/// A prop somewhere in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub prop: Prop,
    /// From its own frame into the world, in this frame and in the one before.
    pub now: Mat4,
    pub before: Mat4,
    /// How much of the sky it sees: 1 outdoors, less below a roof. Below zero it stands in a room,
    /// and gets so much of the light of its lamps.
    pub open: f32,
    /// The colour of all that isn't dark on it, if it isn't its own.
    pub dye: Option<[u8; 3]>,
}

impl Mesh {
    /// Shows a prop that moves on its own, or that only this frame knows. Both places turn its own
    /// frame into the world; one that has not moved since the last frame gets the same twice.
    pub fn prop(&mut self, prop: Prop, now: Mat4, before: Mat4) {
        self.prop_dyed(prop, now, before, None);
    }

    /// The same in another colour than its own.
    pub fn prop_dyed(&mut self, prop: Prop, now: Mat4, before: Mat4, dye: Option<[u8; 3]>) {
        self.props.push(Placed { prop, now, before, open: 1.0, dye });
    }
}

impl Kit<'_> {
    /// Puts a prop there, solid where the real one is. Its front looks away from the street, as z
    /// does, and `turn` turns it clockwise seen from above, as in [`Kit::at`]: with half a turn it
    /// looks at the street.
    pub fn prop(&mut self, prop: Prop, place: Vec3, turn: f32) {
        self.prop_shaded(prop, place, turn, 1.0);
    }

    /// `open` is how much of the sky it sees there, or below zero how much of the lamps of a room.
    pub fn prop_shaded(&mut self, prop: Prop, place: Vec3, turn: f32, open: f32) {
        self.prop_there(prop, place, turn, open, None);
    }

    /// The same in another colour than its own.
    pub fn prop_there(&mut self, prop: Prop, place: Vec3, turn: f32, open: f32, dye: Option<[u8; 3]>) {
        let shape = prop.shape();
        let open = if open > 0.0 { open * self.shade } else { open };
        let mut kit = self.at(place, turn);
        let now = kit.frame();
        if kit.takes_solids() {
            for &[low, high] in &shape.firm {
                let size = high - low;
                let corner = |x: f32, y: f32, z: f32| now.transform_point3(vec3(x, y, z));
                let around = |y| [corner(low.x, y, low.z), corner(high.x, y, low.z), corner(high.x, y, high.z), corner(low.x, y, high.z)];
                let ([a, b, c, d], [e, f, g, h]) = (around(high.y), around(low.y));
                // A camera looks over what is lower than a person's hips, and past what is thin.
                let soft = size.y < 1.0 || size.x.min(size.z) < 0.5;
                kit.mesh.firm.push(Firm { places: [a, b, c, d, e, f, g, h], soft });
            }
        }
        if !kit.sees(prop.size().max_element()) {
            return;
        }
        if shape.missing {
            // The kit counts x to the other side.
            let (low, high) = (vec3(-shape.high.x, shape.low.y, shape.low.z), vec3(-shape.low.x, shape.high.y, shape.high.z));
            return kit.block(low, high, Paint::new(look::PAINT, [150, 150, 146]));
        }
        if prop == Prop::ChairStack {
            return kit.chairs(now, open);
        }
        kit.mesh.props.push(Placed { prop, now, before: now, open, dye });
    }

    /// Chairs that stand in each other. The next one is always a little higher and further back.
    fn chairs(&mut self, below: Mat4, open: f32) {
        for (number, lean) in [0.0, 0.014, -0.012, 0.007, -0.016].into_iter().enumerate() {
            let shift = number as f32 * vec3(0.0, 0.0725, -0.006);
            let now = below * Mat4::from_translation(shift) * Mat4::from_rotation_y(lean);
            self.mesh.props.push(Placed { prop: Prop::PlasticChair, now, before: now, open, dye: None });
        }
    }

    /// From the frame of a prop that stands at its origin into the world. The kit counts x to the
    /// other side than a model does, which would be its own mirror image otherwise.
    fn frame(&self) -> Mat4 {
        let [origin, right, into] = [Vec3::ZERO, Vec3::X, Vec3::Z].map(|it| self.world(it));
        let forward = into - origin;
        let scale = (right - origin).length();
        Mat4::from_translation(origin) * Mat4::from_mat3(Mat3::from_cols(Vec3::Y.cross(forward), Vec3::Y * scale, forward))
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::{FRAC_PI_2, PI};

    use glam::vec2;

    use super::*;
    use crate::mesh::Detail;

    #[test]
    fn every_prop_has_a_plausible_size_and_is_solid_only_where_it_is() {
        for &prop in Prop::ALL {
            let (shape, size) = (prop.shape(), prop.size());
            assert!(size.min_element() > 0.04 && size.max_element() < 45.0, "{prop:?} measures {size}");
            // A rope sinks into the sand a little.
            assert!(shape.floats || (-0.03..0.01).contains(&shape.low.y), "{prop:?} does not stand on the ground");
            for &[low, high] in &shape.firm {
                let inside = low.cmpge(shape.low - 0.02).all() && high.cmple(shape.high + 0.02).all();
                assert!(inside && low.cmplt(high).all(), "{prop:?} has a box from {low} to {high}");
            }
        }
    }

    #[test]
    fn a_stack_of_chairs_is_as_high_as_it_says() {
        let mut mesh = Mesh::default();
        Kit::new(&mut mesh, Detail::Near, Vec3::ZERO, vec2(0.0, 1.0)).prop(Prop::ChairStack, Vec3::ZERO, 0.0);
        assert_eq!(mesh.props.iter().filter(|it| it.prop == Prop::PlasticChair).count(), 5);
        let top = mesh.props.last().unwrap().now.transform_point3(Vec3::Y * Prop::PlasticChair.shape().high.y).y;
        assert!((top - Prop::ChairStack.size().y).abs() < 0.01, "{top}");
    }

    #[test]
    fn a_prop_is_no_mirror_image_and_looks_away_from_the_street() {
        // The street lies in the south, so into is north.
        let mut mesh = Mesh::default();
        Kit::new(&mut mesh, Detail::Near, vec3(10.0, 2.0, -5.0), vec2(0.0, -1.0)).prop(Prop::Ferry, vec3(3.0, 0.0, 4.0), 0.0);
        let now = mesh.props.first().map(|it| it.now).unwrap_or_else(|| {
            let mut mesh = Mesh::default();
            Kit::new(&mut mesh, Detail::Near, vec3(10.0, 2.0, -5.0), vec2(0.0, -1.0)).at(vec3(3.0, 0.0, 4.0), 0.0).frame()
        });
        assert!((now.determinant() - 1.0).abs() < 1e-5);
        assert!(now.transform_point3(Vec3::ZERO).abs_diff_eq(vec3(13.0, 2.0, -9.0), 1e-5));
        assert!(now.transform_vector3(Vec3::Z).abs_diff_eq(vec3(0.0, 0.0, -1.0), 1e-5));
    }

    #[test]
    fn a_turn_is_clockwise_seen_from_above() {
        let mut mesh = Mesh::default();
        let mut kit = Kit::new(&mut mesh, Detail::Near, Vec3::ZERO, vec2(0.0, -1.0));
        // From north to east, and halfway around to the south.
        let ahead = |turned: Mat4| turned.transform_vector3(Vec3::Z);
        assert!(ahead(kit.at(Vec3::ZERO, FRAC_PI_2).frame()).abs_diff_eq(vec3(1.0, 0.0, 0.0), 1e-5));
        assert!(ahead(kit.at(Vec3::ZERO, PI).frame()).abs_diff_eq(vec3(0.0, 0.0, 1.0), 1e-5));
    }

    #[test]
    fn what_is_too_small_to_be_drawn_from_afar_is_solid_all_the_same() {
        let built = |detail| {
            let mut mesh = Mesh::default();
            Kit::new(&mut mesh, detail, Vec3::ZERO, vec2(0.0, 1.0)).prop(Prop::Bench, Vec3::ZERO, 0.0);
            mesh
        };
        let shape = Prop::Bench.shape();
        let (near, far, distant) = (built(Detail::Near), built(Detail::Far), built(Detail::Distant));
        assert!(near.firm.is_empty() && distant.firm.is_empty());
        assert_eq!(far.firm.len(), shape.firm.len());
        assert_eq!(near.props.len() + near.triangles().min(1), 1);
        assert_eq!(distant.props.len() + distant.triangles(), 0);
    }
}
