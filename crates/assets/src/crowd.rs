//! The people in the streets, as parts that go with each other: thirty heads from all over
//! the world, a body for all men and one for all women, what they wear, and shoes. Every
//! head fits every attire of its sex, in any colour, so that hardly two people look alike.
//! The people of the story have finer heads, with eyes, teeth and a face that can move.
//! scripts/character/npcs makes the parts, `prepare` packs them so that the app can load
//! them fast, and `Wardrobe::looks` puts people together from them.
//!
//! In its own frame a person looks along z, with y up and x to the left, and stands
//! at 0. Lengths are in metres. All bones are unturned at rest, so that a turn of a
//! bone is a turn away from how somebody stands relaxed.

mod build;
mod hand;
mod mix;

use std::path::Path;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};
use serde::{Deserialize, Serialize};

use crate::Pack;

pub use build::prepare;
pub use hand::{InHand, phone_in_hand};

pub const FILE: &str = "npcs.pack";
/// Who can be seen in the story, by the names that it calls them. The guard opens the kitchen
/// door behind the club, the officers are the police in the streets, and all behind them are in the
/// fire dance at the temple on the cliff.
pub const CAST: [&str; 25] = [
    "bobby", "udin", "tini", "nyoman", "togar", "gede", "guard", "komang", "kadek", "rusli", "lex", "alvaro", "officer", "officer2", "officer3",
    "hanoman", "ravana", "rama", "sita", "singer", "singer2", "singer3", "singer4", "singer5", "singer6",
];
/// Pixels along each side of a picture.
pub const SIDE: u32 = 1024;
/// How many versions of each part there are, each coarser than the one before.
pub const LEVELS: usize = 5;
/// So many pixels may a metre have at most, for each version but the finest.
pub const FINENESS: [f32; LEVELS - 1] = [270.0, 110.0, 42.0, 17.0];
/// Pixels across the pictures of what the people of the story have for themselves. They are
/// half as high.
pub const FINE_SIDE: u32 = 2048;
/// What such a face can do: shut its eyes, open its mouth, raise its brows and knit them,
/// smile and sulk.
pub const SHAPES: usize = 6;
/// Metres that the largest number of a place in `Moves` stands for.
pub const MOST_MOVED: f32 = 0.03;
/// The bones of the hands that only the people of the story have come after all others, from this
/// number on: first those of the left hand, then as many of the right one. Each has three for its
/// thumb and for each finger from the index to the little one, and two that turn the lower arm.
/// Matches cast_hands.py.
pub const FIRST_FINGER: usize = 64;
pub const FINGER_BONES: usize = 17;

/// What the surfaces of a person are made of. Matches crowd.wgsl.
pub mod stuff {
    /// The head. The last number of its picture says how much of a place is hair.
    pub const HEAD: u8 = 0;
    pub const SKIN: u8 = 1;
    /// What is worn above the waist, or all over, and what below. The last number of its
    /// picture says how much of the fabric shows that can be dyed, and how bright it is.
    pub const TOP: u8 = 2;
    pub const BELOW: u8 = 3;
    pub const SHOE: u8 = 4;
    pub const SOLE: u8 = 5;
    pub const LACES: u8 = 6;
    /// What some hold in their hands. The second number of its look is the largest one where
    /// its screen is.
    pub const PHONE: u8 = 7;
    /// The skin and hair of somebody in the story, and a cap. The first number of its look
    /// says how wet it is, and the next two which of its rows in `Crowd::moves` it has.
    pub const FINE: u8 = 8;
    pub const CAP: u8 = 9;
    /// Their eyes, for the left one with 0 in the picture and for the right one with 1,
    /// lashes, teeth, and what is wet and red in a mouth.
    pub const EYE: u8 = 10;
    pub const LASH: u8 = 11;
    pub const TOOTH: u8 = 12;
    pub const GUM: u8 = 13;
    /// A chain around a neck, and the frame of glasses.
    pub const GOLD: u8 = 14;
    pub const HORN: u8 = 15;
    /// What only the people of the story wear. The first number of its look says which fine
    /// pictures it has, and the second one how much it shines, as silk does.
    pub const WOVEN: u8 = 16;
    /// The skin of arms, hands and chest that only they have. The first number of its look says which
    /// fine pictures it has. The last number of those says how much a place shines, as nails do.
    pub const HAND: u8 = 17;
}

/// Metres that the largest number of `Corner::heavier` stands for.
pub const MOST_HEAVIER: f32 = 0.1;
/// Metres that the largest number of `Corner::off` stands for.
pub const MOST_OFF: f32 = 0.2;

/// A corner of the mesh. Matches `CrowdCorner` in crowd.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Corner {
    pub position: [f32; 3],
    /// Which way the surface faces, and how open the place is.
    pub normal: [i16; 4],
    /// Its place in its picture.
    pub uv: [u16; 2],
    /// The bones that move it, and how much each of them does.
    pub bones: [u8; 4],
    pub weights: [u8; 4],
    /// Which picture it has, for clothes, and in the end what it is made of.
    pub look: [u8; 4],
    /// Where it goes when somebody is heavier, in shares of `MOST_HEAVIER`.
    pub heavier: [i16; 3],
    /// How far it lies above the bare skin, in shares of `MOST_OFF`. Hair that lies on no
    /// clothes has the lowest number.
    pub off: i16,
}

/// Where a corner of a fine head goes for each of the shapes at its strongest, in shares of
/// `MOST_MOVED`, and how the way that its surface faces changes, in halves.
pub type Moves = [[i16; 6]; SHAPES];

/// Something that people are put together from: where its corners begin, and which of all
/// indices each of its versions has, from one up to another.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub corners: u32,
    pub levels: Vec<[u32; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sex {
    Male,
    Female,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Feet {
    Trainers,
    Thong,
    Strap,
    Bare,
    /// Those of a costume that covers everything.
    Own,
}

/// The ribs that hold a skirt. They hang from the hips all around, the first one in
/// front and the next ones towards the left, and each bends once.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Skirt {
    pub ribs: usize,
    /// How high it begins to hang freely, where its ribs bend, and where it ends.
    pub top: f32,
    pub bend: f32,
    pub low: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bone {
    pub name: String,
    /// Always earlier in the list.
    pub parent: Option<usize>,
    /// Where it begins at rest, in the person's frame.
    pub at: Vec3,
}

/// What all men or all women share.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Body {
    pub sex: Sex,
    pub bones: Vec<Bone>,
    pub tall: f32,
    /// How thick the legs are close to the hip, above the knee, below it and at the foot.
    pub thigh: [f32; 2],
    pub shin: [f32; 2],
    /// Half of how broad they are where their hands hang.
    pub wide: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Head {
    pub name: String,
    pub sex: Sex,
    pub piece: Piece,
    /// The picture of the head, and of the skin of the whole body.
    pub layer: u32,
    pub tall: f32,
    /// Where long hair begins to swing.
    pub swing: Vec3,
    /// Where its eyes are, the left one first, and the middle of the line between its lips.
    pub eyes: [Vec3; 2],
    pub mouth: Vec3,
    /// How the picture lies on the skin above each eye, which comes down when it shuts.
    pub lids: [Flat; 2],
    /// What only the people of the story have.
    #[serde(default)]
    pub fine: Option<Fine>,
    #[serde(default)]
    pub hands: Option<Hands>,
    /// The colours of its hair and its skin, as in pictures.
    pub hair: [u8; 3],
    pub skin: [u8; 3],
}

/// More about a head that is seen from close by.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fine {
    /// Which of the fine pictures it has.
    pub layer: u32,
    /// Where its rows begin in `Crowd::moves`.
    pub first: u32,
    /// The middle of each eyeball, the left one first, and how large it is.
    pub balls: [Vec4; 2],
    /// The tip of the nose.
    pub nose: Vec3,
    /// 1 if neither hair nor a collar hides where the nape goes over into the skin of the body.
    #[serde(default)]
    pub nape: f32,
    /// How light their eyes are: 0 if brown, 1 if grey and blue.
    #[serde(default)]
    pub iris: f32,
}

/// Arms that are seen from close by, and whose fingers bend one by one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hands {
    pub piece: Piece,
    /// Where the joints of the left thumb and of each finger are at rest, three for each. The right
    /// hand is a mirror image of it.
    pub joints: Vec<Vec3>,
}

/// How a picture lies on something nearly flat: for metres to the side and up from its
/// middle, and 1, how far to the right and how far down that is in the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Flat {
    pub u: Vec3,
    pub v: Vec3,
}

/// A place on something that hangs, and where that goes when somebody is heavier.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rib {
    pub name: String,
    pub parent: String,
    pub at: Vec3,
    pub heavier: Vec3,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Garment {
    pub name: String,
    pub sex: Sex,
    pub piece: Piece,
    /// The colour of its fabric, as light, and how much of it that is.
    pub fabric: Vec3,
    pub dyed: f32,
    pub skirt: Option<Skirt>,
    pub ribs: Vec<Rib>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shoes {
    pub sex: Sex,
    pub feet: Feet,
    pub piece: Piece,
    /// The bare feet, without what these shoes hide.
    pub skin: Piece,
    /// How high soles lift the foot off the ground.
    pub lift: f32,
}

/// How something is pressed to the body where something else is worn over it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tuck {
    /// The height where that begins.
    pub line: f32,
    /// Whether the top is worn inside of the trousers. Otherwise it is worn over them.
    pub top: bool,
}

/// Clothes that go together, without shoes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attire {
    pub sex: Sex,
    /// Which garments. Whatever is worn all over is a top.
    pub top: Option<usize>,
    pub below: Option<usize>,
    /// What can be seen of the body without its feet, and of the garments.
    pub skin: Piece,
    /// The same without arms, for whoever of the story wears it and has their own, and the
    /// chest they have in an open shirt.
    #[serde(default)]
    pub armless: Option<Piece>,
    #[serde(default)]
    pub chest: Option<Piece>,
    pub shown: [Option<Piece>; 2],
    pub tuck: Option<Tuck>,
    /// How thick the clothes lie on the shoulders, for long hair to fall over them.
    pub thick: f32,
    /// Half of how broad it makes somebody where their hands hang.
    pub wide: f32,
    /// Only for the beach.
    pub swims: bool,
}

/// All parts, and what fits together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wardrobe {
    pub bodies: [Body; 2],
    pub heads: Vec<Head>,
    pub garments: Vec<Garment>,
    pub shoes: Vec<Shoes>,
    pub attires: Vec<Attire>,
}

/// Somebody as they were put together, without the mesh.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub name: String,
    pub sex: Sex,
    /// Who of the story this is, or of the police, one of [`CAST`]. Nobody else ever looks like
    /// them (only the guard and the officers have faces that are seen in the streets, too), so
    /// whoever picks people at random leaves these out.
    pub cast: Option<String>,
    /// The clothes that somebody of the story always wears.
    pub own: Clothes,
    /// Which head, attire and shoes of the wardrobe.
    pub person: usize,
    pub attire: usize,
    pub shoes: usize,
    /// What the garments above and below the waist are called.
    pub wears: [Option<String>; 2],
    pub feet: Feet,
    /// They are dressed for the beach, and for nowhere else.
    pub swims: bool,
    /// Their height compared to the shared body, and how much of `Corner::heavier` they
    /// have. Slim ones have less than none.
    pub size: f32,
    pub build: f32,
    /// All that follows is as large as they are.
    pub bones: Vec<Bone>,
    pub skirt: Option<Skirt>,
    /// How high soles lift the bare foot off the ground, and how tall that makes them.
    pub lift: f32,
    pub tall: f32,
    /// How thick the legs are close to the hip, above the knee, below it and at the foot.
    pub thigh: [f32; 2],
    pub shin: [f32; 2],
    /// Half of how broad they are where their hands hang, with all that they wear.
    pub wide: f32,
}

#[derive(Clone, Debug)]
pub struct Crowd {
    pub wardrobe: Wardrobe,
    pub corners: Vec<Corner>,
    pub indices: Vec<u16>,
    /// Every picture with all its smaller versions, compressed.
    pub pictures: Vec<Vec<u8>>,
    /// How the corners of fine heads move, and their pictures: colours, and the finest shape.
    pub moves: Vec<Moves>,
    pub fine: Vec<[Vec<u8>; 2]>,
}

/// What becomes of the colours of something that somebody wears.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dye {
    /// The colour of its fabric, as in pictures, unless it stays as it came.
    pub fabric: Option<[u8; 3]>,
    /// How far the hues of whatever is printed on it are turned, in radians.
    pub turn: f32,
}

/// The colours of somebody, which are different for everyone in the same clothes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clothes {
    pub top: Dye,
    pub below: Dye,
    /// As in pictures.
    pub shoes: [u8; 3],
    /// How bright skin and hair are compared to their pictures, and how grey the hair is.
    pub skin: f32,
    pub hair: f32,
    pub grey: f32,
}

impl Default for Clothes {
    fn default() -> Self {
        Self { top: Dye::default(), below: Dye::default(), shoes: [120, 118, 112], skin: 1.0, hair: 1.0, grey: 0.0 }
    }
}

/// What somebody's face does. The mouth goes from 0 to 1, and the rest below 0 as well.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Face {
    /// How far their eyes are shut, or wider open than usual below 0, and how far their mouth
    /// is open.
    pub shut: f32,
    pub open: f32,
    /// Their brows: raised in shock at 1, and knitted in anger at -1.
    pub brows: f32,
    /// The corners of their mouth: up at 1, and down at -1.
    pub smile: f32,
}

/// Somebody in the street as they are drawn in a frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Walker {
    /// Which of the looks, by its place in the list.
    pub look: usize,
    pub clothes: Clothes,
    pub face: Face,
    /// From their own frame into the world, now and in the frame before.
    pub now: Mat4,
    pub before: Mat4,
    /// Where their bones begin in the list that all share.
    pub first: usize,
    /// They lie on the ground or fall, and reach further to all sides than those who stand.
    pub lies: bool,
    /// They sit in a car, which shades them and moves them along.
    pub rides: bool,
    /// They are in a room, where no wind gets to their clothes.
    pub sheltered: bool,
    /// In which hand they hold a phone: the left one (0) or the right one (1).
    pub phone: Option<usize>,
}

/// Everybody in the street as they are drawn in a frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Passers {
    pub walkers: Vec<Walker>,
    /// How each bone has moved since they stood relaxed, as dual quaternions.
    pub bones: Vec<[Vec4; 2]>,
    /// What some of them hold in their hands: from the middle of each glass, where y is up,
    /// into the world.
    pub glasses: Vec<(Mat4, Glass)>,
}

/// What people hold in a club.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Glass {
    /// A short one with something golden on ice.
    Tumbler,
    /// A tall one, green or orange.
    Mint,
    Sunrise,
    /// A bottle of beer.
    Beer,
    /// Wine in a glass with a stem.
    Wine,
    /// What bars pour from and shake with.
    Bottle,
    Shaker,
}

impl Glass {
    /// Those that guests drink from.
    pub const DRINKS: [Self; 6] = [Self::Tumbler, Self::Mint, Self::Sunrise, Self::Beer, Self::Wine, Self::Beer];
    pub const COUNT: usize = 7;

    /// How far above the hand that holds it one drinks from it, in metres.
    pub fn rim(self) -> f32 {
        [0.045, 0.072, 0.072, 0.114, 0.065, 0.172, 0.122][self as usize]
    }

    /// And how far below the hand it stands.
    pub fn foot(self) -> f32 {
        [0.045, 0.075, 0.075, 0.095, 0.122, 0.110, 0.120][self as usize]
    }
}

#[derive(Serialize, Deserialize)]
struct About {
    wardrobe: Wardrobe,
    corners: usize,
    indices: usize,
    pictures: Vec<usize>,
    #[serde(default)]
    moves: Option<usize>,
    #[serde(default)]
    fine: Vec<[usize; 2]>,
}

/// Loads all parts.
pub fn open(path: &Path) -> Result<Crowd, String> {
    let mut pack = Pack::<About>::open(path)?;
    let (corners, indices) = (pack.about.corners, pack.about.indices);
    let corners = bytemuck::pod_collect_to_vec(&pack.read(corners)?);
    let indices = bytemuck::pod_collect_to_vec(&pack.read(indices)?);
    let mut pictures = Vec::new();
    for block in pack.about.pictures.clone() {
        pictures.push(pack.read(block)?);
    }
    let moves = pack.about.moves.map(|it| pack.read(it)).transpose()?.unwrap_or_default();
    let moves = bytemuck::pod_collect_to_vec(&moves);
    let mut fine = Vec::new();
    for [colours, bumps] in pack.about.fine.clone() {
        fine.push([pack.read(colours)?, pack.read(bumps)?]);
    }
    Ok(Crowd { wardrobe: pack.about.wardrobe, corners, indices, pictures, moves, fine })
}

/// Only what fits together, without any mesh.
pub fn wardrobe(path: &Path) -> Result<Wardrobe, String> {
    Ok(Pack::<About>::open(path)?.about.wardrobe)
}
