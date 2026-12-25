//! The colours and materials that a building is made of. They are chosen
//! together, so that they suit each other.

use crate::carving::Masonry;
use crate::dice::Dice;
use crate::layout::Manner;
use crate::mesh::{Paint, look};

#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub masonry: Masonry,
    pub wall: Paint,
    /// Frames around windows, ledges and columns.
    pub trim: Paint,
    pub roof: Paint,
    pub ridge: Paint,
    /// Finials and horns.
    pub crown: Paint,
    pub wood: Paint,
    pub door: Paint,
    pub frame: Paint,
    pub soffit: Paint,
    pub board: Paint,
    pub floor: Paint,
    pub yard: Paint,
    pub rail: Paint,
    pub age: f32,
}

const WALLS: [([u8; 3], f32); 12] = [
    ([226, 220, 206], 3.0),
    ([230, 226, 218], 3.0),
    ([218, 202, 172], 2.0),
    ([208, 184, 144], 1.4),
    ([202, 180, 158], 1.2),
    ([190, 194, 180], 0.8),
    ([178, 190, 198], 0.7),
    ([214, 186, 176], 0.6),
    ([172, 166, 156], 1.4),
    ([150, 146, 140], 0.7),
    ([206, 170, 110], 0.6),
    ([166, 190, 176], 0.5),
];
pub(crate) const BRICKS: [[u8; 3]; 5] = [[164, 98, 76], [172, 106, 80], [152, 86, 68], [158, 102, 84], [142, 84, 70]];
pub(crate) const PARAS: [[u8; 3]; 4] = [[146, 142, 132], [128, 126, 118], [160, 154, 140], [138, 134, 122]];
const TILES: [([u8; 3], f32); 9] = [
    ([160, 98, 72], 3.0),
    ([146, 88, 68], 2.8),
    ([130, 80, 64], 2.2),
    ([118, 86, 72], 1.8),
    ([96, 74, 66], 1.4),
    ([88, 82, 78], 1.1),
    ([52, 66, 88], 0.35),
    ([54, 84, 68], 0.35),
    ([92, 42, 40], 0.6),
];
const THATCH: [[u8; 3]; 3] = [[132, 112, 82], [114, 100, 78], [98, 90, 78]];
const WOODS: [[u8; 3]; 5] = [[124, 80, 48], [98, 62, 40], [142, 98, 62], [76, 50, 35], [110, 76, 52]];
const DOORS: [[u8; 3]; 6] = [[128, 40, 32], [98, 60, 38], [140, 92, 52], [70, 46, 32], [60, 84, 70], [150, 104, 48]];

impl Style {
    pub fn new(dice: &Dice, manner: &Manner, traditional: bool) -> Self {
        Self::choose(dice,manner,traditional,true)
    }

    pub fn tiled(dice: &Dice, manner: &Manner) -> Self {
        Self::choose(dice,manner,true,false)
    }

    fn choose(dice:&Dice,manner:&Manner,traditional:bool,allow_thatch:bool)->Self {
        let mut wear = dice.fork(1);
        let age = (wear.range(0.1, 0.75) + 0.2 * (1.0 - manner.urban)).min(0.95);
        let mut some = dice.fork(2);
        let brick = Paint::new(look::BRICK, some.pick(&BRICKS)).aged(age);
        let paras = Paint::new(look::PARAS, some.pick(&PARAS)).aged(age);
        // Most compounds are red brick with grey stone. Some are all of stone,
        // and some have plaster between their pillars.
        let plaster = Paint::new(look::PLASTER, some.weigh(&WALLS)).aged(age);
        let body = if traditional {
            some.weigh(&[(brick, 6.0), (paras, 2.0), (plaster, 1.6)])
        } else {
            some.weigh(&[(brick, 2.0), (paras, 1.6), (plaster, 5.0)])
        };
        let foot = some.weigh(&[
            (Paint::new(look::ROCK, [96, 92, 88]).aged(age), 2.0),
            (paras.shaded(0.8), 3.0),
        ]);
        let mut roofs = dice.fork(3);
        let thatched = allow_thatch && roofs.chance(if traditional { 0.22 } else { 0.02 });
        let fine = roofs.chance(0.3);
        let tiles = Paint::new(
            if fine { look::FINE_TILES } else { look::TILES },
            roofs.weigh(&TILES[..if traditional { 6 } else { 9 }]),
        )
        .aged(age);
        let roof = if thatched {
            Paint::new(look::THATCH, roofs.pick(&THATCH)).aged(age)
        } else {
            tiles
        };
        let crown = roofs.weigh(&[(paras, 4.0), (tiles.shaded(0.92), 2.0), (plaster.shaded(0.95), 1.0)]);
        let crown = Paint { look: if crown.look == look::PLASTER { look::PLASTER } else { look::PARAS }, ..crown };
        let ridge = if thatched {
            roof.shaded(0.8)
        } else {
            Paint::new(look::PLASTER, roofs.weigh(&[(tiles.shaded(0.85).colour, 4.0), (paras.colour, 2.0)])).aged(age)
        };
        let mut joiner = dice.fork(4);
        let wood = Paint::new(look::WOOD, joiner.pick(&WOODS)).aged(age);
        let door = Paint::new(look::JOINERY, if traditional { joiner.pick(&DOORS[..3]) } else { joiner.pick(&DOORS) }).aged(age);
        let frame = Paint::new(
            look::JOINERY,
            joiner.weigh(&[(wood.colour, if traditional { 6.0 } else { 2.5 }), ([228, 226, 220], 2.0), ([54, 50, 48], 1.8), ([150, 152, 154], 0.8)]),
        );
        let trim = joiner.weigh(&[(paras, if traditional { 5.0 } else { 1.6 }), (plaster.shaded(0.82), 2.0), (Paint::new(look::PLASTER, [224, 220, 210]).aged(age), 1.5)]);
        let mut floors = dice.fork(5);
        let floor = floors.weigh(&[
            (Paint::new(look::FLOOR, [150, 66, 48]), 2.0),
            (Paint::new(look::FLOOR, [206, 200, 188]), 2.0),
            (Paint::new(look::STONE, [170, 160, 142]), 1.5),
            (Paint::new(look::FLOOR, [120, 114, 104]), 1.0),
        ]);
        let yard = floors.weigh(&[
            (Paint::new(look::EARTH, [120, 98, 74]), if traditional { 3.0 } else { 0.3 }),
            (Paint::new(look::PAVERS, [150, 142, 130]).aged(age), 3.0),
            (Paint::new(look::CONCRETE, [160, 156, 148]).aged(age), 1.6),
            (Paint::new(look::LAWN, [110, 130, 70]), 1.2),
        ]);
        let rail = floors.weigh(&[
            (Paint::new(look::PAINT, [40, 38, 38]).with([110, 0, 0]), 3.0),
            (Paint::new(look::PAINT, [206, 204, 198]).with([110, 0, 0]), 2.0),
            (Paint::new(look::PAINT, [96, 66, 44]).with([90, 0, 0]), 1.0),
        ]);
        Self {
            masonry: Masonry { body, trim: paras, foot },
            wall: plaster,
            trim,
            roof,
            ridge,
            crown,
            wood,
            door,
            frame,
            soffit: joiner.weigh(&[(Paint::new(look::PLASTER, [222, 218, 208]), 3.0), (Paint { look: look::WOOD, ..wood }, 2.0)]),
            board: joiner.weigh(&[(Paint { look: look::WOOD, ..wood }, 3.0), (Paint::new(look::PLASTER, [226, 222, 214]), 2.0)]),
            floor,
            yard,
            rail,
            age,
        }
    }

    /// Iron sheets, rusty or painted.
    pub fn iron(dice: &mut Dice) -> Paint {
        let colour = dice.weigh(&[
            ([158, 160, 158], 3.0),
            ([138, 104, 84], 2.0),
            ([72, 104, 92], 1.0),
            ([64, 84, 116], 0.8),
            ([134, 58, 48], 0.8),
        ]);
        Paint::new(look::IRON, colour).aged(dice.range(0.3, 0.9))
    }
}
