//! What the player can put on: his body with nothing on, and garments that go over it in any mix. A garment is a cut
//! with a picture of its own. A cut is a mesh that hangs on his bones, and says what it does to the skin below it:
//! many garments can share one. New ones need nothing but a picture and a line in
//! assets/people/wardrobe/clothes.json: scripts/character/wardrobe makes both, and `prepare-assets -- wardrobe` packs
//! them.

use std::ops::Range;
use std::path::Path;

use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};

use super::{Carried, Corner, LEVELS, Model, many};
use crate::Pack;

pub const FILE: &str = "wardrobe.pack";
/// The file of the body in the folder of the cuts.
pub(super) const BODY: &str = "kupang";
/// The list of all garments beside it.
pub(super) const LIST: &str = "clothes.json";

/// Where something is worn. He always has one garment on in each of these places.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Slot {
    Top,
    Bottom,
    Shoes,
}

impl Slot {
    pub const ALL: [Self; 3] = [Self::Top, Self::Bottom, Self::Shoes];
}

/// What sort of thing a garment is. The shops have a list for each of these.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    Tee,
    Shirt,
    Shorts,
    Pants,
    Shoes,
}

impl Sort {
    pub const ALL: [Self; 5] = [Self::Tee, Self::Shirt, Self::Shorts, Self::Pants, Self::Shoes];

    pub fn slot(self) -> Slot {
        match self {
            Self::Tee | Self::Shirt => Slot::Top,
            Self::Shorts | Self::Pants => Slot::Bottom,
            Self::Shoes => Slot::Shoes,
        }
    }
}

/// What the game knows of a garment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Garment {
    /// The name of its picture, by which saved games know it.
    pub id: String,
    /// What it is called in the shops.
    pub shown: String,
    pub sort: Sort,
    /// In thousands of rusos.
    #[serde(default)]
    pub price: u64,
    /// The chain that sells it, by its name. Nobody sells what he has from the beginning, or is given.
    #[serde(default)]
    pub shop: Option<String>,
}

impl Garment {
    pub fn slot(&self) -> Slot {
        self.sort.slot()
    }
}

/// What a garment does to a corner of the body below it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Under {
    pub corner: u32,
    /// How far it goes in, in metres.
    pub goes: [f32; 3],
    /// What moves it now.
    pub bones: [u8; 4],
    pub weights: [u8; 4],
    /// The share of its light that it keeps.
    pub keeps: f32,
    /// 1 where nobody can see it, and otherwise 0.
    pub gone: u32,
}

/// A mesh, whose blocks these are.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Piece {
    pub levels: Vec<Range<u32>>,
    pub corners: usize,
    pub faces: usize,
    pub indices: usize,
}

/// The block of a compressed picture, and how many pixels each of its sides has.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Look {
    pub block: usize,
    pub side: u32,
}

#[derive(Serialize, Deserialize)]
pub(super) struct About {
    pub body: (Piece, Look),
    /// With what each does to the body.
    pub cuts: Vec<(Piece, usize)>,
    /// Which of the cuts each is, and its picture. The shoes that he has from the beginning have none.
    pub garments: Vec<(Garment, usize, Option<Look>)>,
}

/// A compressed picture with all its levels, and how many pixels each of its sides has.
pub type Picture = (u32, Vec<u8>);

/// All that he can wear. Each thing stays on disk until it is asked for.
pub struct Wardrobe {
    pack: Pack<About>,
    garments: Vec<Garment>,
    /// How many bones he has.
    bones: usize,
}

impl Wardrobe {
    /// Nothing if no clothes were prepared.
    pub fn open(path: &Path, bones: usize) -> Result<Option<Self>, String> {
        if !path.exists() {
            return Ok(None);
        }
        let pack: Pack<About> = Pack::open(path)?;
        let garments = pack.about.garments.iter().map(|it| it.0.clone()).collect();
        Ok(Some(Self { pack, garments, bones }))
    }

    pub fn garments(&self) -> &[Garment] {
        &self.garments
    }

    /// The body with nothing on, and the picture of its skin.
    pub fn body(&mut self) -> Result<(Model, Picture), String> {
        let (piece, look) = self.pack.about.body.clone();
        Ok((self.read(&piece)?, self.look(look)?))
    }

    /// Which of the cuts a garment is.
    pub fn cut_of(&self, garment: usize) -> Result<usize, String> {
        let it = self.pack.about.garments.get(garment).ok_or("there is no such garment")?;
        Ok(it.1)
    }

    /// A cut, and what it does to the body below, which has so many corners.
    pub fn cut(&mut self, index: usize, body: usize) -> Result<(Model, Vec<Under>), String> {
        let (piece, under) = self.pack.about.cuts.get(index).cloned().ok_or("there is no such cut")?;
        let model = self.read(&piece)?;
        let under: Option<Vec<Under>> = many(self.pack.read(under)?);
        let sound = |it: &Under| (it.corner as usize) < body && it.bones.iter().all(|&bone| usize::from(bone) < self.bones);
        let under = under.filter(|it| it.iter().all(sound)).ok_or("the clothes in the library belong to another body")?;
        Ok((model, under))
    }

    /// What a garment looks like, if it has a picture.
    pub fn picture(&mut self, garment: usize) -> Result<Option<Picture>, String> {
        let look = self.pack.about.garments.get(garment).and_then(|it| it.2);
        look.map(|it| self.look(it)).transpose()
    }

    fn look(&mut self, it: Look) -> Result<Picture, String> {
        Ok((it.side, self.pack.read(it.block)?))
    }

    fn read(&mut self, it: &Piece) -> Result<Model, String> {
        let corners: Option<Vec<Corner>> = many(self.pack.read(it.corners)?);
        let faces: Option<Vec<Carried>> = many(self.pack.read(it.faces)?);
        let indices: Option<Vec<u32>> = many(self.pack.read(it.indices)?);
        let model = corners.zip(faces).zip(indices).map(|((corners, faces), indices)| Model { corners, faces, indices, levels: it.levels.clone() });
        model.filter(|it| it.is_sound(self.bones)).ok_or_else(|| "the clothes are damaged in the library".into())
    }
}

impl Model {
    /// Whether all its numbers fit together, for somebody with so many bones.
    pub(super) fn is_sound(&self, bones: usize) -> bool {
        self.indices.iter().all(|&index| (index as usize) < self.corners.len())
            && self.levels.iter().all(|range| range.start <= range.end && range.end as usize <= self.indices.len())
            && self.levels.len() == LEVELS
            && self.faces.len() <= self.corners.len()
            && self.corners.iter().all(|corner| corner.bones.iter().all(|&bone| usize::from(bone) < bones))
    }

    /// This body as it is below garments. Its corners stay in their order, and a triangle is left out where nobody
    /// can see any of its corners.
    pub fn below<'a>(&self, garments: impl IntoIterator<Item = &'a [Under]>) -> Self {
        let mut corners = self.corners.clone();
        let mut gone = vec![false; corners.len()];
        for it in garments.into_iter().flatten() {
            let corner = &mut corners[it.corner as usize];
            for (own, by) in corner.position.iter_mut().zip(it.goes) {
                *own += by;
            }
            (corner.bones, corner.weights) = (it.bones, it.weights);
            corner.normal[3] = (f32::from(corner.normal[3]) * it.keeps) as i16;
            gone[it.corner as usize] |= it.gone != 0;
        }
        let (mut indices, mut levels) = (Vec::with_capacity(self.indices.len()), Vec::new());
        for level in &self.levels {
            let start = indices.len() as u32;
            let triangles = self.indices[level.start as usize..level.end as usize].as_chunks::<3>().0;
            indices.extend(triangles.iter().filter(|it| !it.iter().all(|&corner| gone[corner as usize])).flatten());
            levels.push(start..indices.len() as u32);
        }
        Self { corners, faces: self.faces.clone(), indices, levels }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skin_below_clothes_goes_in_or_is_left_out() {
        let corner = |x: f32| Corner { position: [x, 0.0, 0.0], normal: [0, 0, 0, 30_000], ..Default::default() };
        let corners = (0..5).map(|it| corner(it as f32)).collect();
        // Two triangles in the finest version, and one of them in all others.
        let indices = vec![0, 1, 2, 2, 3, 4, 2, 3, 4, 2, 3, 4, 2, 3, 4];
        let body = Model { corners, faces: Vec::new(), indices, levels: vec![0..6, 6..9, 9..12, 12..15] };
        assert!(body.is_sound(1));
        let gone = |corner| Under { corner, gone: 1, keeps: 1.0, ..Default::default() };
        let deeper = Under { corner: 1, goes: [0.0, -0.5, 0.0], keeps: 0.5, bones: [3, 0, 0, 0], weights: [255, 0, 0, 0], gone: 0 };
        let shorts = [gone(2), gone(3), gone(4)];
        let shoes = [deeper];
        let dressed = body.below([&shorts[..], &shoes[..]]);
        assert_eq!((dressed.indices, dressed.levels), (vec![0, 1, 2], vec![0..3, 3..3, 3..3, 3..3]));
        assert_eq!((dressed.corners[1].position, dressed.corners[1].normal[3], dressed.corners[1].bones[0]), ([1.0, -0.5, 0.0], 15_000, 3));
        // Without anything on it is as it was.
        let bare = body.below([]);
        assert_eq!((bare.indices, bare.levels), (body.indices, body.levels));
    }
}
