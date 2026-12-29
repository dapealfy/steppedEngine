//! How each make drives, which its model does not tell: what it weighs, how strong it is
//! and which colours it comes in.

use glam::{Vec3, vec3};

pub struct Drive {
    pub name: &'static str,
    pub mass: f32,
    /// How high the middle of its mass is above the road, in metres.
    pub high: f32,
    pub power: f32,
    pub push: f32,
    pub front: f32,
    pub top: f32,
    pub grip: [f32; 2],
    pub engine: f32,
    /// How many of them there are in the streets, compared to the others.
    pub often: f32,
    pub paints: &'static [[u8; 3]],
    /// Only the police has it.
    pub police: bool,
}

/// A family car with front-wheel drive.
const CAR: Drive = Drive {
    name: "",
    mass: 1200.0,
    high: 0.52,
    power: 75_000.0,
    push: 4_500.0,
    front: 1.0,
    top: 48.0,
    grip: [1.65, 1.8],
    engine: 0.7,
    often: 1.0,
    paints: &[],
    police: false,
};

/// How a boat lies in the water, and how it moves on it.
pub struct Hull {
    pub name: &'static str,
    /// How deep its keel is below the water while it rests, in metres.
    pub draft: f32,
    /// How fast it turns at most, in radians a second, and how far it leans into that.
    pub turns: f32,
    pub banks: f32,
    /// How far its bow comes up while it speeds up, in radians, and how much of its weight
    /// it takes off the water once it is fast.
    pub rises: f32,
    pub planes: f32,
    /// The middle of the lower side of its left float and half its length, if it has some
    /// at its sides.
    pub float: Option<(Vec3, f32)>,
    /// How common it is off the beaches, compared to the others.
    pub common: f32,
}

pub const HULLS: &[Hull] = &[
    Hull { name: "Segara Camar", draft: 0.28, turns: 0.62, banks: 0.035, rises: 0.035, planes: 0.30, float: Some((vec3(2.98, -0.16, 0.0), 2.30)), common: 2.0 },
    Hull { name: "Falkstad Torsk", draft: 0.40, turns: 0.75, banks: 0.19, rises: 0.075, planes: 0.45, float: None, common: 1.0 },
    Hull { name: "Verrani Ricciola", draft: 0.47, turns: 0.90, banks: 0.36, rises: 0.085, planes: 0.55, float: None, common: 1.0 },
];

pub const DRIVES: &[Drive] = &[
    // A compact SUV.
    Drive {
        name: "Suryaka Rimba",
        mass: 1350.0,
        high: 0.55,
        power: 88_000.0,
        push: 5_000.0,
        top: 50.0,
        grip: [1.62, 1.77],
        often: 2.0,
        paints: &[[158, 22, 28], [228, 228, 224], [36, 38, 42], [150, 154, 160], [30, 62, 112]],
        ..CAR
    },
    // A bemo, whose engine of one litre sits below the front seats.
    Drive {
        name: "Suryaka Penyu",
        mass: 900.0,
        high: 0.53,
        power: 34_000.0,
        push: 3_000.0,
        front: 0.0,
        top: 31.0,
        grip: [1.45, 1.6],
        engine: 0.35,
        often: 1.5,
        paints: &[[28, 66, 128], [24, 112, 76], [196, 92, 24], [126, 26, 30], [70, 148, 178]],
        police: false,
    },
    // A small pickup, just as weak.
    Drive {
        name: "Suryaka Semut",
        mass: 850.0,
        high: 0.50,
        power: 36_000.0,
        push: 3_100.0,
        front: 0.0,
        top: 32.0,
        grip: [1.5, 1.65],
        engine: 0.4,
        often: 2.0,
        paints: &[[226, 226, 220], [44, 74, 120], [128, 152, 160], [30, 32, 36], [46, 92, 72]],
        police: false,
    },
    // A family car with rear-wheel drive.
    Drive {
        name: "Suryaka Jalak",
        mass: 1600.0,
        high: 0.58,
        power: 100_000.0,
        push: 5_400.0,
        front: 0.0,
        top: 47.0,
        grip: [1.55, 1.75],
        often: 3.0,
        paints: &[[166, 170, 174], [22, 23, 26], [230, 230, 226], [148, 134, 112], [84, 20, 28]],
        ..CAR
    },
    // A small car for the city.
    Drive {
        name: "Kitamori Kotori",
        mass: 1080.0,
        push: 4_300.0,
        often: 2.5,
        paints: &[[186, 22, 30], [232, 232, 228], [40, 88, 150], [146, 150, 156], [222, 120, 28]],
        ..CAR
    },
    // What most taxis are.
    Drive {
        name: "Kitamori Kogane",
        mass: 1250.0,
        power: 92_000.0,
        push: 4_800.0,
        top: 51.0,
        often: 2.5,
        paints: &[[88, 152, 204], [230, 230, 226], [196, 158, 88], [24, 25, 28], [128, 30, 34]],
        ..CAR
    },
    // Two seats, with its engine below the luggage.
    Drive {
        name: "Suryaka Capung",
        mass: 820.0,
        high: 0.54,
        power: 52_000.0,
        push: 3_400.0,
        front: 0.0,
        top: 40.0,
        grip: [1.55, 1.75],
        engine: -0.6,
        often: 0.8,
        paints: &[[236, 196, 40], [232, 232, 228], [196, 30, 34], [58, 60, 64], [86, 168, 176]],
        police: false,
    },
    // A small car of the nineties.
    Drive {
        name: "Falkstad Vind",
        mass: 1020.0,
        power: 63_000.0,
        push: 4_100.0,
        top: 47.0,
        often: 1.2,
        paints: &[[150, 24, 30], [30, 84, 64], [198, 200, 202], [36, 52, 104], [224, 190, 60]],
        ..CAR
    },
    // A sensible one of the eighties.
    Drive {
        name: "Kitamori Akane",
        mass: 990.0,
        high: 0.50,
        power: 66_000.0,
        push: 4_000.0,
        grip: [1.6, 1.76],
        paints: &[[142, 20, 26], [226, 226, 220], [112, 118, 126], [58, 70, 86], [176, 158, 120]],
        ..CAR
    },
    // An off-roader from the sixties, high above the road.
    Drive {
        name: "Tolliver Caldera",
        mass: 1700.0,
        high: 0.72,
        power: 105_000.0,
        push: 6_000.0,
        front: 0.5,
        top: 40.0,
        grip: [1.5, 1.65],
        often: 0.5,
        paints: &[[196, 96, 28], [72, 92, 60], [222, 214, 190], [126, 34, 30], [48, 86, 122]],
        ..CAR
    },
    // Another one, that has seen a lot of rain.
    Drive {
        name: "Tolliver Longpine",
        mass: 1550.0,
        high: 0.70,
        power: 85_000.0,
        push: 5_600.0,
        front: 0.5,
        top: 36.0,
        grip: [1.5, 1.65],
        often: 0.8,
        paints: &[[212, 160, 23], [92, 104, 62], [168, 38, 30], [214, 204, 176], [44, 72, 98]],
        ..CAR
    },
    // A pickup for the hills.
    Drive {
        name: "Kitamori Iwao",
        mass: 1500.0,
        high: 0.66,
        power: 80_000.0,
        push: 5_500.0,
        front: 0.5,
        top: 41.0,
        grip: [1.5, 1.65],
        paints: &[[180, 28, 32], [30, 32, 36], [226, 226, 222], [46, 88, 132], [122, 128, 132]],
        ..CAR
    },
    // A plainer one.
    Drive {
        name: "Kitamori Tagaya",
        mass: 1450.0,
        high: 0.66,
        power: 74_000.0,
        push: 5_300.0,
        front: 0.5,
        top: 40.0,
        grip: [1.5, 1.65],
        paints: &[[222, 222, 216], [34, 64, 112], [126, 32, 32], [112, 108, 92], [44, 92, 74]],
        ..CAR
    },
    // A truck with a box behind its cab.
    Drive {
        name: "Suryaka Kerbau",
        mass: 2600.0,
        high: 0.80,
        power: 88_000.0,
        push: 8_600.0,
        front: 0.0,
        top: 32.0,
        grip: [1.35, 1.5],
        often: 1.3,
        paints: &[[38, 84, 146], [214, 214, 208], [196, 60, 28], [226, 178, 44], [44, 104, 72]],
        ..CAR
    },
    // A van as long as a truck.
    Drive {
        name: "Tolliver Tidewater",
        mass: 1900.0,
        high: 0.72,
        power: 115_000.0,
        push: 6_600.0,
        front: 0.0,
        top: 43.0,
        grip: [1.5, 1.66],
        often: 0.6,
        paints: &[[232, 230, 222], [42, 60, 92], [98, 42, 38], [150, 152, 150], [180, 156, 110]],
        ..CAR
    },
    // Tiny, and as quick around a corner as a cat.
    Drive {
        name: "Falkstad Knapp",
        mass: 690.0,
        high: 0.45,
        power: 41_000.0,
        push: 3_000.0,
        top: 41.0,
        grip: [1.72, 1.88],
        often: 0.5,
        paints: &[[176, 26, 30], [20, 72, 52], [236, 228, 200], [60, 116, 160], [226, 170, 44]],
        ..CAR
    },
    // An estate car from around 1970.
    Drive {
        name: "Kitamori Hibari",
        mass: 980.0,
        power: 64_000.0,
        push: 3_900.0,
        front: 0.0,
        top: 44.0,
        grip: [1.55, 1.73],
        often: 0.7,
        paints: &[[84, 128, 92], [222, 214, 186], [176, 60, 34], [110, 152, 176], [150, 110, 60]],
        ..CAR
    },
    // The fastest car on the island, with its engine behind the seats.
    Drive {
        name: "Verrani Strega",
        mass: 1500.0,
        high: 0.42,
        power: 360_000.0,
        push: 9_800.0,
        front: 0.0,
        top: 66.0,
        grip: [1.95, 2.15],
        engine: -0.35,
        often: 0.12,
        paints: &[[196, 14, 22], [232, 190, 30], [16, 17, 19], [232, 232, 230], [40, 92, 44]],
        police: false,
    },
    // Light and low, for narrow roads.
    Drive {
        name: "Verrani Falena",
        mass: 900.0,
        high: 0.42,
        power: 108_000.0,
        push: 5_500.0,
        front: 0.0,
        top: 60.0,
        grip: [1.9, 2.08],
        engine: -0.35,
        often: 0.2,
        paints: &[[222, 170, 20], [30, 90, 170], [190, 18, 24], [196, 198, 202], [16, 17, 20]],
        police: false,
    },
    // Made for rallies: all of its wheels push.
    Drive {
        name: "Verrani Brina",
        mass: 1250.0,
        high: 0.50,
        power: 150_000.0,
        push: 7_200.0,
        front: 0.5,
        top: 59.0,
        grip: [1.85, 2.0],
        often: 0.3,
        paints: &[[190, 20, 26], [236, 236, 232], [24, 36, 72], [226, 186, 44], [40, 44, 50]],
        ..CAR
    },
    // A coupé of the nineties.
    Drive {
        name: "Falkstad Skarv",
        mass: 1180.0,
        high: 0.48,
        power: 125_000.0,
        push: 5_700.0,
        top: 58.0,
        grip: [1.75, 1.92],
        often: 0.5,
        paints: &[[24, 60, 52], [128, 18, 28], [30, 32, 36], [206, 208, 210], [54, 74, 148]],
        ..CAR
    },
    // A small car with a large engine.
    Drive {
        name: "Falkstad Nordlys",
        mass: 1330.0,
        power: 140_000.0,
        push: 6_100.0,
        top: 58.0,
        grip: [1.75, 1.92],
        paints: &[[218, 92, 22], [30, 78, 160], [232, 232, 228], [52, 54, 60], [150, 26, 34]],
        ..CAR
    },
    // Half a car and half a pickup.
    Drive {
        name: "Tolliver Bluestem",
        mass: 1320.0,
        high: 0.52,
        power: 92_000.0,
        push: 5_300.0,
        front: 0.0,
        top: 48.0,
        grip: [1.55, 1.72],
        often: 0.6,
        paints: &[[172, 28, 26], [58, 96, 124], [214, 200, 164], [150, 84, 34], [44, 74, 56]],
        ..CAR
    },
    // Light, with the drive behind: made for sliding down a mountain.
    Drive {
        name: "Kitamori Shigure",
        mass: 960.0,
        high: 0.47,
        power: 96_000.0,
        push: 5_000.0,
        front: 0.0,
        top: 54.0,
        grip: [1.65, 1.78],
        often: 0.5,
        paints: &[[236, 236, 232], [180, 26, 32], [176, 180, 184], [32, 52, 92], [214, 186, 88]],
        ..CAR
    },
    // A long car from across the sea.
    Drive {
        name: "Tolliver Harrow",
        mass: 1700.0,
        high: 0.55,
        power: 105_000.0,
        push: 5_900.0,
        front: 0.0,
        top: 48.0,
        grip: [1.5, 1.68],
        often: 0.35,
        paints: &[[86, 22, 28], [206, 196, 168], [32, 38, 56], [22, 23, 25], [120, 126, 124]],
        ..CAR
    },
    // Another one.
    Drive {
        name: "Tolliver Ambrose",
        mass: 1620.0,
        high: 0.55,
        power: 98_000.0,
        push: 5_600.0,
        front: 0.0,
        top: 48.0,
        grip: [1.5, 1.68],
        often: 0.35,
        paints: &[[36, 60, 84], [212, 206, 188], [104, 32, 34], [146, 150, 148], [62, 74, 58]],
        ..CAR
    },
    // Loud, and better at going straight than at turning.
    Drive {
        name: "Tolliver Brimstone",
        mass: 1650.0,
        high: 0.50,
        power: 225_000.0,
        push: 8_400.0,
        front: 0.0,
        top: 60.0,
        grip: [1.72, 1.88],
        often: 0.3,
        paints: &[[232, 232, 226], [20, 21, 23], [172, 30, 28], [36, 74, 138], [186, 128, 36]],
        ..CAR
    },
    // A tiny van for bread and letters.
    Drive {
        name: "Suryaka Landak",
        mass: 780.0,
        high: 0.50,
        power: 38_000.0,
        push: 3_100.0,
        top: 38.0,
        grip: [1.6, 1.76],
        often: 0.7,
        paints: &[[96, 150, 160], [228, 222, 200], [186, 70, 40], [112, 132, 84], [220, 176, 60]],
        ..CAR
    },
    // A small old car that somebody has turned into a racer.
    Drive {
        name: "Verrani Tafano",
        mass: 1000.0,
        high: 0.46,
        power: 115_000.0,
        push: 5_800.0,
        front: 0.5,
        top: 54.0,
        grip: [1.88, 2.04],
        engine: 0.6,
        often: 0.2,
        paints: &[[214, 38, 32], [236, 232, 220], [28, 84, 156], [240, 190, 40]],
        police: false,
    },
    // An automatic scooter. The weight of whoever rides it is part of it, and it holds the
    // road less firmly than a car.
    Drive {
        name: "Suryaka Lebah",
        mass: 175.0,
        high: 0.34,
        power: 8_800.0,
        push: 740.0,
        front: 0.0,
        top: 27.0,
        grip: [1.22, 1.38],
        engine: -0.4,
        often: 15.0,
        paints: &[[40, 134, 152], [176, 24, 30], [230, 228, 220], [26, 28, 32], [222, 148, 26], [214, 128, 146]],
        police: false,
    },
    // A jukung with a motor of fifteen horsepower at its side.
    Drive {
        name: "Segara Camar",
        mass: 420.0,
        high: 0.38,
        power: 11_500.0,
        push: 1_300.0,
        top: 8.5,
        often: 0.0,
        paints: &[[232, 230, 222], [222, 176, 44], [66, 158, 172], [188, 38, 34], [232, 132, 40]],
        ..CAR
    },
    // A boat with a cabin, for a calm day of fishing.
    Drive {
        name: "Falkstad Torsk",
        mass: 980.0,
        high: 0.52,
        power: 62_000.0,
        push: 4_600.0,
        top: 14.5,
        often: 0.0,
        paints: &[[230, 190, 24], [232, 232, 228], [24, 62, 112], [176, 28, 30], [30, 104, 92]],
        ..CAR
    },
    // An inflatable with two strong motors.
    Drive {
        name: "Verrani Ricciola",
        mass: 1650.0,
        high: 0.62,
        power: 205_000.0,
        push: 9_800.0,
        top: 23.0,
        often: 0.0,
        paints: &[[222, 92, 22], [62, 66, 72], [26, 46, 92], [178, 24, 28], [214, 212, 204]],
        ..CAR
    },
    // The SUV of the police, whose engine has a turbocharger. It keeps up with ordinary cars, but
    // not with those that are made for speed.
    Drive {
        name: "Suryaka Rimba Patroli",
        mass: 1420.0,
        high: 0.55,
        power: 128_000.0,
        push: 6_400.0,
        top: 57.0,
        grip: [1.72, 1.87],
        often: 0.0,
        paints: &[[236, 238, 236]],
        police: true,
        ..CAR
    },
    // The scooter of the police, with twice the engine of the one it is made from.
    Drive {
        name: "Suryaka Lebah Patroli",
        mass: 192.0,
        high: 0.35,
        power: 18_500.0,
        push: 1_150.0,
        front: 0.0,
        top: 37.0,
        grip: [1.32, 1.48],
        engine: -0.4,
        often: 0.0,
        paints: &[[236, 238, 236]],
        police: true,
    },
    // The helicopter of the police, which flies on its own and not by any of this.
    Drive {
        name: "Falkstad Elang",
        mass: 1750.0,
        often: 0.0,
        paints: &[[236, 238, 236]],
        police: true,
        ..CAR
    },
    // The same for tourists, and for whoever takes it: see car/aircraft.rs.
    Drive {
        name: "Falkstad Elang Wisata",
        mass: 1750.0,
        power: 480_000.0,
        top: 58.0,
        // Behind its mast.
        engine: -0.2,
        often: 0.0,
        paints: &[[166, 20, 24], [16, 60, 118], [10, 98, 96]],
        ..CAR
    },
];
