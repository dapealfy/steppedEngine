//! In which colours people in the street wear what they wear. The same shirt comes in all
//! those of its kind, as cars come in all their paints, and now and then in the one that it
//! was made in. Nothing is printed on any of it that stands for a brand.

use std::f32::consts::PI;

use studio_assets::crowd::{Clothes, Dye, Feet, Look};

/// A row of numbers by chance that is the same whenever it begins with the same seed.
#[derive(Clone, Copy, Debug)]
pub struct Luck(u64);

impl Default for Luck {
    fn default() -> Self {
        Self::new(1)
    }
}

impl Luck {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x2545_f491_4f6c_dd1d)
    }

    pub fn draw(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// From 0 to 1.
    pub fn share(&mut self) -> f32 {
        (self.draw() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.share()
    }

    pub fn chance(&mut self, share: f32) -> bool {
        self.share() < share
    }

    pub fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[(self.draw() >> 33) as usize % from.len()]
    }
}

type Colour = [u8; 3];

const TEES: [Colour; 18] = [
    [236, 234, 228],
    [226, 224, 216],
    [38, 39, 43],
    [52, 55, 62],
    [128, 131, 134],
    [40, 58, 92],
    [98, 132, 164],
    [148, 48, 44],
    [186, 92, 56],
    [206, 164, 78],
    [74, 98, 74],
    [118, 126, 92],
    [176, 188, 186],
    [204, 178, 160],
    [94, 68, 88],
    [56, 110, 116],
    [214, 120, 112],
    [60, 92, 160],
];
const SHIRTS: [Colour; 12] = [
    [232, 233, 232],
    [186, 204, 222],
    [214, 206, 190],
    [84, 108, 140],
    [52, 66, 86],
    [150, 166, 146],
    [204, 160, 144],
    [66, 78, 66],
    [196, 186, 158],
    [116, 70, 62],
    [226, 198, 128],
    [40, 42, 48],
];
const DRESSES: [Colour; 13] = [
    [228, 220, 206],
    [172, 58, 52],
    [46, 66, 98],
    [216, 172, 82],
    [110, 142, 130],
    [206, 140, 132],
    [38, 40, 46],
    [142, 96, 122],
    [120, 160, 184],
    [196, 112, 70],
    [84, 100, 72],
    [40, 116, 112],
    [120, 34, 48],
];
const BATIK: [Colour; 8] = [
    [58, 40, 30],
    [34, 44, 74],
    [104, 38, 34],
    [40, 66, 54],
    [134, 88, 44],
    [70, 40, 66],
    [32, 32, 36],
    [30, 84, 92],
];
const TROUSERS: [Colour; 10] = [
    [44, 46, 50],
    [58, 62, 72],
    [168, 148, 118],
    [138, 122, 98],
    [92, 88, 76],
    [70, 76, 62],
    [196, 188, 170],
    [54, 60, 80],
    [108, 104, 100],
    [224, 218, 204],
];
const DENIM: [Colour; 7] =
    [[52, 70, 104], [68, 90, 124], [38, 50, 76], [92, 112, 140], [44, 46, 54], [132, 152, 176], [30, 32, 38]];
const SPORTS: [Colour; 7] =
    [[40, 42, 46], [92, 95, 100], [148, 150, 152], [38, 48, 76], [70, 34, 40], [52, 66, 56], [28, 29, 32]];
const JERSEYS: [Colour; 9] = [
    [196, 40, 42],
    [32, 72, 160],
    [236, 236, 232],
    [24, 110, 74],
    [232, 188, 44],
    [28, 30, 40],
    [106, 178, 214],
    [226, 104, 40],
    [96, 30, 54],
];
const SWIMWEAR: [Colour; 10] = [
    [34, 38, 46],
    [178, 52, 54],
    [36, 82, 112],
    [212, 152, 60],
    [44, 112, 104],
    [222, 214, 202],
    [150, 70, 104],
    [204, 100, 74],
    [70, 158, 170],
    [58, 60, 120],
];
const SHOES: [Colour; 8] = [
    [222, 220, 214],
    [226, 224, 220],
    [44, 45, 48],
    [120, 122, 124],
    [58, 66, 84],
    [150, 126, 98],
    [132, 60, 52],
    [90, 98, 84],
];
const STRAPS: [Colour; 6] = [[62, 44, 34], [96, 66, 44], [36, 36, 38], [150, 116, 82], [44, 56, 78], [160, 60, 56]];

/// What can be worn, by parts of its name: which colours suit it, and how far the hues of
/// whatever is printed on it may be turned, in radians. The first that fits counts.
const KINDS: [(&[&str], &[Colour], f32); 10] = [
    (&["jeans", "denim"], &DENIM, 0.0),
    (&["bikini", "swimsuit", "board-shorts", "hawaiian"], &SWIMWEAR, PI),
    (&["batik", "kebaya"], &BATIK, 0.5),
    (&["joggers"], &SPORTS, 0.0),
    (&["chinos", "cargo", "trousers"], &TROUSERS, 0.0),
    (&["jersey"], &JERSEYS, PI),
    (&["dress", "skirt", "jumpsuit", "kaftan"], &DRESSES, 1.2),
    (&["plaid"], &SHIRTS, PI),
    (&["shirt", "blouse", "polo", "sleeveless"], &SHIRTS, 0.0),
    (&[""], &TEES, 0.6),
];

/// A colour for something that is worn.
fn dye(name: &str, luck: &mut Luck) -> Dye {
    // Some of it is worn as it was made.
    let as_made = luck.chance(0.16);
    let kind = KINDS.iter().find(|it| it.0.iter().any(|part| name.contains(part)));
    let Some((_, colours, turn)) = kind.filter(|_| !as_made) else { return Dye::default() };
    // No two dyers mix quite the same.
    let brighter = luck.between(0.90, 1.08);
    let fabric = luck.pick(colours).map(|it| (f32::from(it) * brighter + luck.between(-5.0, 5.0)).clamp(0.0, 255.0) as u8);
    Dye { fabric: Some(fabric), turn: luck.between(-*turn, *turn) }
}

/// Colours for a look, by chance. Whoever plays in the story always wears the same.
pub fn dress(look: &Look, luck: &mut Luck) -> Clothes {
    if look.cast.is_some() {
        return look.own;
    }
    let [top, below] = &look.wears;
    let mut dyed = |name: &Option<String>| name.as_deref().map_or(Dye::default(), |it| dye(it, luck));
    let top_dye = dyed(top);
    let below_dye = dyed(below);
    // Both halves of a bikini go together.
    let pair = top.as_ref().is_some_and(|it| it.contains("bikini"));
    Clothes {
        top: top_dye,
        below: if pair { top_dye } else { below_dye },
        shoes: if look.feet == Feet::Trainers { *luck.pick(&SHOES) } else { *luck.pick(&STRAPS) },
        skin: luck.between(0.93, 1.05),
        hair: luck.between(0.78, 1.18),
        grey: if luck.chance(0.08) { luck.between(0.25, 0.65) } else { 0.0 },
    }
}

/// Whether somebody wears a skirt that passes for the sarong that every visitor of a temple gets at its gate.
pub fn has_skirt(look: &Look) -> bool {
    look.wears[1].as_deref().is_some_and(|it| it.contains("skirt"))
}

/// The same skirt in the purple of those sarongs.
pub fn sarong(clothes: Clothes, luck: &mut Luck) -> Clothes {
    const PURPLES: [Colour; 3] = [[92, 42, 128], [112, 54, 146], [78, 38, 116]];
    Clothes { below: Dye { fabric: Some(*luck.pick(&PURPLES)), turn: 0.0 }, ..clothes }
}

/// Whoever works at the club wears something with sleeves and long trousers.
pub fn suits_staff(look: &Look) -> bool {
    let is = |it: &Option<String>, names: &[&str]| it.as_deref().is_some_and(|it| names.iter().any(|name| it.contains(name)));
    let [top, below] = &look.wears;
    is(top, &["polo", "tee-crew", "tee-vneck", "tee-fitted", "shirt-long", "linen-shirt", "blouse"]) && is(below, &["jeans", "chinos", "trousers"])
}

/// The same in black, as the house wants it.
pub fn uniform(clothes: Clothes) -> Clothes {
    let black = |fabric: Colour| Dye { fabric: Some(fabric), turn: 0.0 };
    Clothes { top: black([30, 29, 32]), below: black([34, 34, 38]), shoes: [30, 30, 32], ..clothes }
}

/// For whoever works in a shop: a shirt in its colour, and dark trousers.
pub fn shop_shirt(clothes: Clothes, fabric: Colour) -> Clothes {
    Clothes { top: Dye { fabric: Some(fabric), turn: 0.0 }, ..uniform(clothes) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_has_colours() {
        let known = |name: &str| KINDS.iter().position(|it| it.0.iter().any(|part| name.contains(part)));
        assert_eq!(known("m-denim-shirt"), Some(0));
        assert_eq!(known("m-batik-shirt"), Some(2));
        assert_eq!(known("f-ruffle-dress"), Some(6));
        assert_eq!(known("m-shirt-long"), Some(8));
        assert_eq!(known("m-tee-sunset"), Some(9));
    }

    #[test]
    fn the_same_shirt_comes_in_many_colours() {
        let mut luck = Luck::new(4);
        let mut colours: Vec<_> = (0..200).map(|_| dye("m-tee-crew", &mut luck).fabric).collect();
        colours.sort_unstable();
        colours.dedup();
        assert!(colours.len() > 100, "only {} colours", colours.len());
        assert!(colours.contains(&None), "some wear it as it was made");
    }
}
