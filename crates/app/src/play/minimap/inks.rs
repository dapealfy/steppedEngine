//! In which colours the maps are drawn: the two of Play in those of dusk, the one of RydeGo as light
//! as a map on a phone is by day, and the one of its drivers dark, so that nobody is blinded who
//! looks at it while they ride.

use egui::Color32;

/// What everything on a map is drawn with.
pub(in crate::play) struct Inks {
    /// Which picture of the ground lies below it all.
    pub ground: usize,
    pub water: Color32,
    /// The line where that ends.
    pub shore: Color32,
    /// What the ground consists of.
    pub(super) earth: Earth,
    /// Buildings: homes, shops and temples, what of the colour of its sign one of them has, and the
    /// line around them.
    pub house: Color32,
    pub shops: Color32,
    pub sacred: Color32,
    pub tint: f32,
    pub edge: Color32,
    pub park: Color32,
    pub paved: Color32,
    pub stone: Color32,
    /// A way between houses, and an alley on a small map, which is only a hint.
    pub path: Color32,
    pub alley: Color32,
    pub airfield: Color32,
    pub apron: Color32,
    pub tar: Color32,
    pub paint: Color32,
    pub terminal: Color32,
    /// How a road is drawn, from the narrowest kind to the widest: what it is filled with, the line
    /// along its sides and how thin it may get.
    pub roads: [(Color32, Color32, f32); 4],
    /// Small streets from far away.
    pub faint: Color32,
    /// The letters of roads and towns, and the rim around them.
    pub names: Color32,
    pub towns: Color32,
    pub halo: Color32,
    /// The way to go, the line along its sides, and where there is no road.
    pub way: Color32,
    pub way_side: Color32,
    pub dotted: Color32,
}

/// The colours of dry ground: open land, where a town is, woods, rice fields, rock and sand, and how
/// strongly the light from the north-west shows its hills.
pub(super) struct Earth {
    pub land: [f32; 3],
    pub town: [f32; 3],
    pub wood: [f32; 3],
    pub paddy: [f32; 3],
    pub rock: [f32; 3],
    pub sand: [f32; 3],
    pub relief: f32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Every style, in the order of their pictures of the ground.
pub(super) const ALL: [&Inks; 3] = [&DUSK, &DAY, &NIGHT];

pub(in crate::play) static DUSK: Inks = Inks {
    ground: 0,
    water: rgb(52, 90, 108),
    shore: rgb(98, 138, 150),
    earth: Earth {
        land: [96.0, 100.0, 108.0],
        town: [103.0, 105.0, 113.0],
        wood: [78.0, 102.0, 92.0],
        paddy: [96.0, 113.0, 92.0],
        rock: [114.0, 110.0, 106.0],
        sand: [137.0, 127.0, 106.0],
        relief: 1.0,
    },
    house: rgb(112, 115, 125),
    shops: rgb(119, 115, 119),
    sacred: rgb(129, 113, 101),
    tint: 0.3,
    edge: rgb(76, 80, 92),
    park: rgb(82, 113, 92),
    paved: rgb(115, 118, 128),
    stone: rgb(130, 122, 108),
    path: rgb(142, 145, 154),
    alley: rgb(121, 124, 133),
    airfield: rgb(92, 104, 102),
    apron: rgb(120, 123, 132),
    tar: rgb(66, 70, 80),
    paint: rgb(208, 210, 218),
    terminal: rgb(150, 153, 169),
    roads: [
        (rgb(150, 153, 162), rgb(62, 66, 78), 1.0),
        (rgb(171, 174, 183), rgb(60, 64, 76), 1.6),
        (rgb(202, 191, 160), rgb(74, 70, 60), 2.4),
        (rgb(232, 204, 142), rgb(104, 82, 42), 3.2),
    ],
    faint: rgb(140, 144, 154),
    names: rgb(214, 217, 226),
    towns: rgb(242, 244, 249),
    halo: rgb(20, 24, 33),
    way: rgb(255, 176, 46),
    way_side: rgb(122, 76, 0),
    dotted: rgb(255, 216, 140),
};

/// RydeGo shows whoever wants to go somewhere.
pub(in crate::play) static DAY: Inks = Inks {
    ground: 1,
    water: rgb(158, 210, 236),
    shore: rgb(128, 188, 220),
    earth: Earth {
        land: [240.0, 238.0, 230.0],
        town: [236.0, 235.0, 233.0],
        wood: [190.0, 224.0, 182.0],
        paddy: [214.0, 236.0, 190.0],
        rock: [224.0, 217.0, 205.0],
        sand: [250.0, 238.0, 204.0],
        relief: 0.55,
    },
    house: rgb(222, 220, 217),
    shops: rgb(248, 229, 205),
    sacred: rgb(238, 216, 196),
    tint: 0.22,
    edge: rgb(204, 201, 197),
    park: rgb(184, 224, 172),
    paved: rgb(226, 226, 230),
    stone: rgb(222, 212, 194),
    path: rgb(196, 192, 188),
    alley: rgb(250, 249, 247),
    airfield: rgb(222, 232, 214),
    apron: rgb(214, 216, 224),
    tar: rgb(182, 186, 198),
    paint: rgb(255, 255, 255),
    terminal: rgb(238, 214, 196),
    roads: [
        (rgb(255, 255, 255), rgb(208, 206, 203), 1.4),
        (rgb(255, 255, 255), rgb(196, 194, 192), 2.0),
        (rgb(255, 229, 152), rgb(226, 178, 84), 2.8),
        (rgb(255, 199, 92), rgb(214, 144, 42), 3.6),
    ],
    faint: rgb(252, 252, 252),
    names: rgb(92, 92, 100),
    towns: rgb(48, 48, 56),
    halo: rgb(255, 255, 255),
    way: rgb(250, 96, 14),
    way_side: rgb(168, 52, 0),
    dotted: rgb(250, 128, 60),
};

/// The same for its drivers.
pub(in crate::play) static NIGHT: Inks = Inks {
    ground: 2,
    water: rgb(22, 42, 66),
    shore: rgb(38, 68, 98),
    earth: Earth {
        land: [35.0, 39.0, 48.0],
        town: [39.0, 43.0, 53.0],
        wood: [30.0, 48.0, 46.0],
        paddy: [38.0, 54.0, 46.0],
        rock: [48.0, 48.0, 52.0],
        sand: [62.0, 58.0, 54.0],
        relief: 1.3,
    },
    house: rgb(50, 55, 67),
    shops: rgb(58, 59, 70),
    sacred: rgb(66, 58, 58),
    tint: 0.22,
    edge: rgb(30, 34, 43),
    park: rgb(34, 60, 52),
    paved: rgb(54, 59, 71),
    stone: rgb(62, 60, 60),
    path: rgb(74, 80, 95),
    alley: rgb(66, 72, 87),
    airfield: rgb(38, 52, 52),
    apron: rgb(56, 61, 74),
    tar: rgb(24, 27, 35),
    paint: rgb(130, 136, 152),
    terminal: rgb(78, 82, 98),
    roads: [
        (rgb(82, 90, 108), rgb(24, 27, 35), 1.4),
        (rgb(98, 107, 127), rgb(24, 27, 35), 2.0),
        (rgb(124, 131, 150), rgb(26, 29, 38), 2.8),
        (rgb(158, 140, 104), rgb(38, 34, 28), 3.6),
    ],
    faint: rgb(72, 79, 95),
    names: rgb(178, 186, 204),
    towns: rgb(226, 230, 240),
    halo: rgb(18, 21, 28),
    way: rgb(255, 122, 30),
    way_side: rgb(112, 42, 0),
    dotted: rgb(255, 170, 110),
};
