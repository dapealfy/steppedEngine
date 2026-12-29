//! The small shops along the streets and the halls of firms, from inside. What is in one follows from the name on its
//! sign: racks of food where one buys what one needs every day, medicine behind the counter of a pharmacy, tables where
//! one eats, desks in an office. Their lamps are on all day: see lamplit.rs.
//!
//! In the frame of such a room y is 0 at its floor and z is 0 at its front, in the middle of which x is 0. Whoever comes
//! in looks along z.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Vec2, Vec3, vec2, vec3};

use crate::boutique;
use crate::dice::Dice;
use crate::lamplit::{tubes_in, walls_of};
use crate::lettering::Hand;
use crate::masks;
use crate::mesh::{Detail, Kit, Paint, floor, look, room};
use crate::props::{Dye, Prop};
use crate::rack::{Back, Goods, Rack, Stuff};
use crate::rooms::Rect;
use crate::store::GLASS;

/// What a shop sells or does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Trade {
    /// Food and whatever else one needs at home.
    Daily,
    /// The same over a counter at the street, behind which nobody else gets.
    Kiosk,
    Pharmacy,
    /// For those who build or repair something.
    Tools,
    Clothes,
    /// All that has a plug.
    Gadgets,
    Furniture,
    Books,
    /// Batik, lamps and what else visitors take home.
    Crafts,
    Food,
    /// The same over a counter at the street.
    Stall,
    Cafe,
    /// The same, where all one sees of it is the bar.
    Bar,
    /// Where one's hair is cut, or something else is done for one's looks.
    Beauty,
    Laundry,
    Office,
    /// Scooters are repaired there.
    Workshop,
}

impl Trade {
    #[cfg(test)]
    pub const ALL: [Self; 17] = [
        Self::Daily,
        Self::Kiosk,
        Self::Pharmacy,
        Self::Tools,
        Self::Clothes,
        Self::Gadgets,
        Self::Furniture,
        Self::Books,
        Self::Crafts,
        Self::Food,
        Self::Stall,
        Self::Cafe,
        Self::Bar,
        Self::Beauty,
        Self::Laundry,
        Self::Office,
        Self::Workshop,
    ];

    /// What whoever has the sign with that number does: see `NAMES` in shop.rs.
    pub fn named(sign: usize) -> Self {
        match sign {
            1 | 15 | 35 | 83..=85 | 88 | 89 | 111 => Self::Daily,
            2 => Self::Pharmacy,
            6 | 43 | 81 | 86 | 87 | 107 => Self::Tools,
            22 | 31 | 68..=72 | 76 | 80 => Self::Clothes,
            8 | 26 | 36 | 75 | 82 | 93 => Self::Gadgets,
            27 | 77 | 79 => Self::Furniture,
            74 | 94 => Self::Books,
            11 | 13 | 19 | 23 | 37 | 73 | 78 => Self::Crafts,
            0 | 16..=18 | 32..=34 | 45 | 48..=67 => Self::Food,
            12 | 39 | 41 => Self::Cafe,
            5 | 10 | 30 | 40 | 42 | 96 | 97 => Self::Beauty,
            3 | 110 => Self::Laundry,
            4 | 14 | 90..=92 | 109 => Self::Workshop,
            _ => Self::Office,
        }
    }

    /// What such a shop is if it only sells over a counter at the street, if that is possible.
    pub fn over_a_counter(self) -> Self {
        match self {
            Self::Daily => Self::Kiosk,
            Self::Food => Self::Stall,
            Self::Cafe => Self::Bar,
            it => it,
        }
    }

    /// Whether it is open to the street all day. The others keep dust and heat out with a front of glass and a door.
    pub fn is_airy(self) -> bool {
        matches!(self, Self::Daily | Self::Kiosk | Self::Tools | Self::Food | Self::Stall | Self::Bar | Self::Workshop)
    }

    /// Whether its goods stand on racks from wall to wall.
    fn has_racks(self) -> bool {
        matches!(self, Self::Daily | Self::Kiosk | Self::Pharmacy | Self::Tools | Self::Clothes | Self::Gadgets | Self::Books | Self::Crafts)
    }

    /// How deep its room is, if there is that much space. One sits down in some of them.
    pub fn deep(self) -> f32 {
        match self {
            Self::Food | Self::Cafe | Self::Office | Self::Beauty => 6.0,
            Self::Kiosk | Self::Stall | Self::Bar => 2.6,
            _ => 4.8,
        }
    }

    /// What its floor is made of, and the colour of its walls.
    fn finish(self, dice: &mut Dice) -> (Paint, u8, Paint) {
        let stone = |colour| Paint::new(look::FLOOR, colour).aged(0.15);
        let (white, cream, grey) = ([188, 186, 177], [182, 164, 136], [138, 139, 140]);
        let (ground, kind) = match self {
            Self::Daily | Self::Kiosk | Self::Pharmacy | Self::Gadgets | Self::Laundry | Self::Office => {
                dice.pick(&[(white, floor::CERAMIC), (cream, floor::CERAMIC), ([164, 134, 106], floor::CERAMIC), (grey, floor::GRANITE)])
            }
            Self::Tools => ([140, 140, 138], floor::SEALED),
            Self::Workshop => ([96, 94, 90], floor::SEALED),
            Self::Clothes | Self::Crafts | Self::Books => dice.pick(&[([176, 134, 92], floor::PLANKS), (cream, floor::CERAMIC)]),
            Self::Furniture | Self::Cafe | Self::Bar => dice.pick(&[([176, 134, 92], floor::PLANKS), ([150, 150, 148], floor::SEALED)]),
            Self::Food | Self::Stall => dice.pick(&[([146, 74, 50], floor::CLAY), (cream, floor::CERAMIC), (white, floor::CERAMIC)]),
            Self::Beauty => dice.pick(&[(white, floor::CERAMIC), ([176, 134, 92], floor::PLANKS)]),
        };
        // People like it colourful.
        let wall = match self {
            Self::Pharmacy | Self::Office | Self::Laundry => dice.pick(&[[212, 211, 203], [186, 202, 204], [214, 205, 184]]),
            Self::Workshop => dice.pick(&[[176, 174, 166], [150, 166, 170], [190, 180, 150]]),
            Self::Food | Self::Stall => dice.pick(&[[218, 202, 166], [142, 178, 148], [222, 184, 112], [208, 152, 122], [212, 207, 194]]),
            _ => dice.pick(&[[210, 205, 192], [202, 190, 164], [216, 200, 166], [154, 184, 162], [142, 172, 188], [216, 180, 150], [180, 168, 188]]),
        };
        let tones = if dice.chance(0.45) { room::TWO_TONES } else { 0 };
        (stone(ground), kind, Paint::new(look::PAINT, wall).aged(0.12).with([36, room::ROLLED, tones]))
    }

    /// Puts into a room what belongs there, and says who is in it.
    fn furnish(self, kit: &mut Kit<'_>, room: Room, dice: &Dice) {
        let place = &mut Place { kit: kit.same(), room, own: *dice, shirt: dice.fork(90).pick(&SHIRTS) };
        match self {
            Self::Daily => place.daily(),
            Self::Kiosk => place.kiosk(),
            Self::Stall => place.stall(),
            Self::Pharmacy => place.pharmacy(),
            Self::Tools => place.tools(),
            Self::Clothes => place.clothes(),
            Self::Gadgets => place.gadgets(),
            Self::Furniture => place.furniture(),
            Self::Books => place.books(),
            Self::Crafts => place.crafts(),
            Self::Food => place.food(),
            Self::Cafe => place.cafe(),
            Self::Bar => place.bar(),
            Self::Beauty => place.beauty(),
            Self::Laundry => place.laundry(),
            Self::Office => place.office(),
            Self::Workshop => place.workshop(),
        }
    }
}

/// Half of the width of a room, how deep it is, and how high its ceiling is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Room {
    pub half: f32,
    pub deep: f32,
    pub high: f32,
}

impl Room {
    /// The panes of its front if it is of glass: how many, how wide each is, and which one is the door. That is the one on
    /// the left of a small shop, and the one in the middle of a wide one.
    pub fn panes(long: f32) -> (usize, f32, usize) {
        let count = (long / 1.35).round().max(2.0) as usize;
        (count, long / count as f32, if count > 4 { count / 2 } else { 0 })
    }

    /// The middle of that door.
    pub(crate) fn door(self) -> f32 {
        let (_, wide, door) = Self::panes(2.0 * self.half);
        (door as f32 + 0.5) * wide - self.half
    }
}

/// How deep the racks along the walls are, and how high.
const RACK: f32 = 0.40;
const TOP: f32 = 2.05;
/// Racks begin so far from the front.
const FRONT: f32 = 0.5;
/// How high a counter is, how deep, and how much room whoever stands behind it has.
const DESK: f32 = 0.98;
const DEEP: f32 = 0.5;
const BEHIND: f32 = 0.75;
/// A fridge with one door.
const COLD: [f32; 3] = [0.72, 0.62, 2.0];
/// From here on a room is so wide that something stands in its middle as well.
const WIDE: f32 = 3.1;

const SHIRTS: [[u8; 3]; 8] = [[176, 40, 44], [30, 92, 150], [34, 122, 82], [226, 150, 40], [58, 62, 70], [120, 70, 130], [214, 214, 208], [22, 134, 150]];
const STEEL: Paint = smooth([176, 180, 183], 150);
const WHITE: Paint = smooth([212, 209, 200], 90);
const DARK: Paint = smooth([40, 42, 46], 60);
const MIRROR: Paint = Paint::new(look::PAINT, [168, 180, 186]).aged(0.0).with([250, 0, 0]);
const BULB: Paint = Paint::new(look::LAMP, [255, 240, 206]).with([1, 0, 0]);
const WOODS: [[u8; 3]; 4] = [[158, 112, 70], [120, 82, 54], [184, 144, 98], [96, 66, 46]];

const fn smooth(colour: [u8; 3], gloss: u8) -> Paint {
    Paint::new(look::PAINT, colour).aged(0.1).with([gloss, 0, 0])
}

impl Kit<'_> {
    /// The room of a shop with all that is in it, behind a front that is built elsewhere. People can walk in there.
    pub(crate) fn trade(&mut self, trade: Trade, room: Room, dice: &Dice) {
        let stands = self.filled(|kit| trade.furnish(kit, room, dice));
        if self.detail == Detail::Distant {
            return;
        }
        let Room { half, deep, high } = room;
        let (ground, kind, wall) = trade.finish(&mut dice.fork(91));
        let (lines, lamps) = tubes_in([half, deep], deep);
        // The floor has to know where its lamps are, since it mirrors them.
        let mirrored = [kind + floor::LINES + 2 - (lines % 2) as u8, (10.0 * half) as u8, (10.0 * deep) as u8];
        let area = [-half, 0.0, half, deep];
        self.lit_floor(area, 0.0, &[&stands[..], &walls_of(area, high)].concat(), ground.with(mirrored));
        let around = [vec2(-half, 0.0), vec2(-half, deep), vec2(half, deep), vec2(half, 0.0)];
        let foot = if trade == Trade::Workshop { DARK } else { ground.shaded(0.8) };
        for pair in around.windows(2) {
            let (pair, up) = ([pair[0], pair[1]], [0.0, high]);
            self.lit_wall(pair, up, up, &stands, wall);
            self.skirting(pair, 0.0, 0.1, Paint { look: look::PAINT, ..foot }.with([90, 0, 0]));
        }
        if self.detail == Detail::Far && trade.has_racks() {
            // From there all of it is a picture on the wall at the back.
            let (mut kit, long) = (self.indoors(), half / 1.05);
            kit.little().picture(vec2(-half, deep - 0.05), vec2(half, deep - 0.05), 0.1, TOP, [0.0, 0.0, long, 1.0], Paint::new(look::SHELVES, [255; 3]));
        }
        self.lit_ceiling(area, high, &lamps, smooth([224, 220, 210], 8));
        self.tubes(&lamps, high);
    }
}

/// A room that is being furnished.
struct Place<'a> {
    kit: Kit<'a>,
    room: Room,
    own: Dice,
    /// What those who work there wear.
    shirt: [u8; 3],
}

impl Place<'_> {
    fn dice(&self, number: u32) -> Dice {
        self.own.fork(number)
    }

    /// The frames of its three walls, which begin at such a place along them. x runs along the wall: away from the
    /// street on the left, to the right at the back, and back to the street on the right. -z points into the room.
    fn left(&mut self, from: f32) -> Kit<'_> {
        self.kit.at(vec3(-self.room.half, 0.0, from), -FRAC_PI_2)
    }

    fn back(&mut self, from: f32) -> Kit<'_> {
        self.kit.at(vec3(from, 0.0, self.room.deep), 0.0)
    }

    fn right(&mut self, from: f32) -> Kit<'_> {
        self.kit.at(vec3(self.room.half, 0.0, from), FRAC_PI_2)
    }

    /// Where one pays: at a counter on the right, whose front looks to the way from the door. Returns where it ends.
    fn till(&mut self, long: f32, paints: [Paint; 2], shown: Option<Goods>) -> f32 {
        let (mut dice, shirt) = (self.dice(20), self.shirt);
        let end = FRONT + long;
        let mut kit = self.kit.at(vec3(self.room.half - BEHIND - 0.5 * DEEP, 0.0, FRONT + 0.5 * long), FRAC_PI_2);
        counter(&mut kit, long, paints, shown, &dice.fork(1));
        kit.keeper(vec3(0.1, 0.0, 0.5 * DEEP + 0.36), vec2(0.0, -1.0), shirt);
        kit.prop_shaded(Prop::CashRegister, vec3(0.32 - 0.5 * long, DESK, 0.02), 0.0, -0.9);
        for one in 0..dice.below(3) {
            let jar = dice.pick(&[Prop::SweetJar, Prop::PeanutJar, Prop::CrackerJar]);
            kit.prop_shaded(jar, vec3(0.5 * long - 0.14 - 0.19 * one as f32, DESK, -0.12), PI, -0.9);
        }
        end
    }

    /// Racks along the left wall and the back one, and along the right one behind the counter, which ends there.
    fn racks(&mut self, stuff: Stuff, goods: [Goods; 3], till: f32, cold: bool) {
        let Room { half, deep, .. } = self.room;
        let dice = [1, 2, 3].map(|it| self.dice(it));
        along(&mut self.left(FRONT), deep - FRONT - RACK - 0.03, stuff, &goods[..2], &dice[0]);
        // A fridge stands in the corner on the right.
        let corner = if cold { COLD[0] + 0.03 } else { 0.0 };
        along(&mut self.back(-half), 2.0 * half - corner, stuff, &goods[1..], &dice[1]);
        if cold {
            self.back(half - COLD[0]).fridges(COLD[0], COLD[1], COLD[2], &dice[2].fork(1));
        }
        let from = deep - if cold { COLD[1] } else { RACK } - 0.03;
        along(&mut self.right(from), from - till - 0.25, stuff, &goods[2..], &dice[2]);
        self.kit.customer(vec3(0.95 - half, 0.0, 0.62 * deep), vec2(-1.0, 0.0));
        self.kit.customer(vec3(0.2 * half, 0.0, deep - RACK - 0.55), vec2(0.0, 1.0));
        if half > WIDE {
            self.aisles(stuff, &goods);
        }
    }

    /// Rows of racks back to back in the middle of a wide room, which run away from the street.
    fn aisles(&mut self, stuff: Stuff, goods: &[Goods]) {
        let Room { half, deep, .. } = self.room;
        const APART: f32 = 2.15;
        let long = Rack::fitting(deep - 1.7 - RACK - 1.15);
        let count = ((2.0 * half - 2.0 * RACK - BEHIND - DEEP - 0.9) / APART) as usize;
        let (from, middle) = (1.7, -0.5 * (BEHIND + DEEP));
        for index in 0..count {
            let x = middle + APART * (index as f32 - 0.5 * (count as f32 - 1.0));
            let dice = self.dice(40 + index as u32);
            for (side, place, turn) in [(0, from, -FRAC_PI_2), (1, from + long, FRAC_PI_2)] {
                let goods = &goods[(index + side) % goods.len()..][..1];
                let rack = Rack { long, deep: RACK, boards: &[0.14, 0.47, 0.80, 1.12], high: 1.42, stuff, back: Back::Panel, goods };
                self.kit.at(vec3(x, 0.0, place), turn).rack(&rack, &dice.fork(side as u32));
            }
        }
    }

    fn daily(&mut self) {
        let mut dice = self.dice(10);
        let stuff = dice.pick(&[Stuff::WOOD, Stuff::STEEL, Stuff::GREY, Stuff::WOOD]);
        let paints = [dice.pick(&[smooth([150, 190, 200], 60), smooth([214, 206, 190], 60), wood(&mut dice.fork(1))]), WHITE];
        let till = self.till(1.3, paints, Some(Goods::Snacks));
        self.racks(stuff, [Goods::Kiosk, Goods::Kitchen, Goods::Washing], till, true);
        let half = self.room.half;
        // Cigarettes hang behind the counter, and sachets on a string above it.
        crate::store::smokes(&mut self.kit.at(vec3(half, 1.05, till - 0.05), FRAC_PI_2), 1.1, &dice.fork(3));
        let mut kit = self.kit.at(vec3(half - BEHIND - DEEP, 1.62, FRONT + 0.08), FRAC_PI_2);
        let mut kit = kit.little();
        kit.beam(vec3(-1.25, 0.478, 0.0), vec3(0.0, 0.478, 0.0), 0.012, 0.012, STEEL);
        for one in 0..4 {
            let sachets = dice.pick(&[Prop::CoffeeSachets, Prop::ShampooSachets]);
            kit.prop_shaded(sachets, vec3(-0.16 - 0.31 * one as f32, 0.0, 0.0), PI, -0.9);
        }
        // What is too heavy for a board stands on the floor.
        let z = self.room.deep - RACK - 0.42;
        self.kit.goods([-half + RACK + 0.1, z, -0.3 * half, z + 0.1], 0.0, 1, &mut dice.fork(4));
    }

    fn kiosk(&mut self) {
        let mut dice = self.dice(10);
        let (Room { half, deep, .. }, shirt) = (self.room, self.shirt);
        let front = dice.pick(&[smooth([196, 60, 48], 60), smooth([60, 130, 170], 60), smooth([226, 196, 110], 60), wood(&mut dice.fork(1))]);
        let long = 2.0 * half;
        let mut kit = self.kit.at(vec3(0.0, 0.0, 0.5 * DEEP - 0.1), 0.0);
        counter(&mut kit, long, [front, wood(&mut dice)], Some(Goods::Kiosk), &dice.fork(2));
        kit.keeper(vec3(0.15 * half, 0.0, 0.5 * DEEP + 0.4), vec2(0.0, -1.0), shirt);
        for x in places(long - 0.3, 0.3) {
            if dice.chance(0.55) && (x - 0.15 * half).abs() > 0.3 {
                let jar = dice.pick(&[Prop::SweetJar, Prop::PeanutJar, Prop::CrackerJar]);
                kit.prop_shaded(jar, vec3(x, DESK, dice.range(-0.12, 0.0)), PI, -0.9);
            }
        }
        // Coffee and shampoo hang on a string above it, in strips from which one tears what one needs for a day.
        let mut kit = kit.little();
        kit.beam(vec3(-half, 2.12, 0.0), vec3(half, 2.12, 0.0), 0.012, 0.012, STEEL);
        for x in places(long - 0.2, 0.31) {
            if dice.chance(0.62) && (x - 0.15 * half).abs() > 0.4 {
                let sachets = dice.pick(&[Prop::CoffeeSachets, Prop::ShampooSachets]);
                kit.prop_shaded(sachets, vec3(x, 1.645, dice.range(-0.03, 0.03)), PI, -0.9);
            }
        }
        let stuff = dice.pick(&[Stuff::WOOD, Stuff::WOOD, Stuff::GREY]);
        let from = 0.5 * DEEP + 0.45;
        along(&mut self.left(from), deep - from - RACK, stuff, &[Goods::Kiosk], &dice.fork(3));
        along(&mut self.back(-half), long, stuff, &[Goods::Kitchen, Goods::Washing, Goods::Kiosk], &dice.fork(4));
        along(&mut self.right(deep - RACK), deep - from - RACK, stuff, &[Goods::Snacks], &dice.fork(5));
    }

    fn pharmacy(&mut self) {
        let Room { half, deep, .. } = self.room;
        let (dice, shirt) = (self.dice(10), self.shirt);
        // Medicine is behind a counter from wall to wall, with a gap for those who work there.
        along(&mut self.back(-half), 2.0 * half, Stuff::WHITE, &[Goods::Medicine], &dice.fork(1));
        let z = deep - RACK - BEHIND - 0.5 * DEEP;
        let long = 2.0 * half - 0.8;
        let mut kit = self.kit.at(vec3(-0.4, 0.0, z), 0.0);
        counter(&mut kit, long, [WHITE, smooth([196, 214, 208], 150)], Some(Goods::Medicine), &dice.fork(2));
        for (index, x) in places(long, 2.6).into_iter().enumerate() {
            kit.keeper(vec3(x + 0.35, 0.0, 0.5 * DEEP + 0.35), vec2(0.0, -1.0), shirt);
            kit.prop_shaded(Prop::CashRegister, vec3(x - 0.25, DESK, 0.02), 0.0, -0.9);
            if index == 0 {
                kit.customer(vec3(x, 0.0, -0.5 * DEEP - 0.5), vec2(0.0, 1.0));
            }
        }
        let free = z - 0.5 * DEEP - FRONT;
        along(&mut self.left(FRONT), free, Stuff::WHITE, &[Goods::Washing, Goods::Medicine], &dice.fork(3));
        along(&mut self.right(FRONT + free), free, Stuff::WHITE, &[Goods::Medicine, Goods::Washing], &dice.fork(4));
        if half > WIDE {
            for x in places(2.0 * half - 3.0, 3.4) {
                self.kit.prop_shaded(Prop::Bench, vec3(x, 0.0, 0.45 * z), 0.0, -0.9);
            }
        }
    }

    fn tools(&mut self) {
        let mut dice = self.dice(10);
        let till = self.till(1.5, [smooth([96, 104, 112], 50), wood(&mut dice)], Some(Goods::Tools));
        self.racks(Stuff::GREY, [Goods::Tools; 3], till, false);
        // Buckets of paint in a pile, in the corner.
        let foot = vec3(RACK + 0.44 - self.room.half, 0.0, self.room.deep - RACK - 0.24);
        let mut kit = self.kit.at(foot, dice.range(-0.2, 0.2));
        kit.solid(vec3(-0.38, 0.0, -0.13), vec3(0.38, 0.8, 0.13), true);
        for (level, count) in [(0, 3), (1, 2), (2, 1)] {
            for one in 0..count {
                let x = 0.25 * (one as f32 - 0.5 * (count as f32 - 1.0));
                kit.prop_shaded(Prop::WallPaint, vec3(x, Prop::WallPaint.size().y * level as f32, 0.0), PI + dice.range(-0.1, 0.1), -0.9);
            }
        }
    }

    fn clothes(&mut self) {
        let mut dice = self.dice(10);
        let Room { half, deep, .. } = self.room;
        let till = self.till(1.2, [wood(&mut dice), WHITE], None);
        boutique::everyday(&mut self.left(FRONT), deep - FRONT - RACK - 0.05, &mut dice);
        let stuff = dice.pick(&[Stuff::WOOD, Stuff::WHITE]);
        along(&mut self.back(-half), 2.0 * half, stuff, &[Goods::Clothes], &dice.fork(2));
        let from = deep - RACK - 0.03;
        along(&mut self.right(from), from - till - 0.25, stuff, &[Goods::Clothes], &dice.fork(3));
        self.kit.customer(vec3(1.15 - half, 0.0, 0.6 * deep), vec2(-1.0, 0.0));
        if half > WIDE {
            self.aisles(stuff, &[Goods::Clothes]);
        }
    }

    fn gadgets(&mut self) {
        let mut dice = self.dice(10);
        let Room { half, deep, .. } = self.room;
        let till = self.till(1.5, [smooth([60, 66, 76], 90), WHITE], Some(Goods::Gadgets));
        let rack = |space: f32| {
            Rack { long: Rack::fitting(space), deep: 0.47, boards: &[0.14, 0.74, 1.34], high: TOP, stuff: Stuff::WHITE, back: Back::Panel, goods: &[Goods::Gadgets] }
        };
        self.left(FRONT).rack(&rack(deep - FRONT - 0.5), &dice.fork(1));
        self.back(0.48 - half).rack(&rack(2.0 * half - 0.48), &dice.fork(2));
        let from = deep - 0.5;
        along(&mut self.right(from), from - till - 0.25, Stuff::STEEL, &[Goods::Tools], &dice.fork(3));
        // Fans stand on the floor.
        for one in 0..2 + dice.below(2) {
            self.kit.prop_shaded(Prop::Fan, vec3(0.3 * half - 0.5 * one as f32, 0.0, deep - 0.75), PI + dice.range(-0.4, 0.4), -0.9);
        }
        self.kit.customer(vec3(1.05 - half, 0.0, 0.5 * deep), vec2(-1.0, 0.0));
    }

    fn furniture(&mut self) {
        let mut dice = self.dice(10);
        let Room { half, deep, .. } = self.room;
        self.till(1.2, [wood(&mut dice), wood(&mut dice)], None);
        // The door has to get past the first of them.
        let from = FRONT + 0.45;
        row_of(&mut self.left(from), deep - from - 0.9, &[Prop::Wardrobe, Prop::Drawers, Prop::Cupboard, Prop::Bookshelf], &mut dice);
        row_of(&mut self.back(-half), 2.0 * half, &[Prop::Sofa, Prop::Cupboard, Prop::Armchair, Prop::LeatherSofa], &mut dice);
        for x in if half > WIDE { places(2.0 * half - 4.4, 2.6) } else { vec![0.0] } {
            around_a_table(&mut self.kit.at(vec3(x - 0.05, 0.0, 0.5 * deep + 0.1), dice.range(0.0, 1.0)), &mut dice);
        }
    }

    fn books(&mut self) {
        let mut dice = self.dice(10);
        let till = self.till(1.2, [wood(&mut dice), WHITE], None);
        self.racks(dice.pick(&[Stuff::WOOD, Stuff::WOOD, Stuff::WHITE]), [Goods::Books; 3], till, false);
    }

    fn crafts(&mut self) {
        let mut dice = self.dice(10);
        let till = self.till(1.3, [wood(&mut dice), wood(&mut dice)], Some(Goods::Crafts));
        self.racks(Stuff::WOOD, [Goods::Crafts; 3], till, false);
    }

    /// Tables, and at the back what has been cooked behind glass, with the kitchen behind it.
    fn food(&mut self) {
        let mut dice = self.dice(10);
        let (Room { half, deep, high }, shirt) = (self.room, self.shirt);
        let (body, top) = (dice.pick(&[smooth([196, 60, 48], 70), smooth([236, 232, 222], 70), smooth([44, 118, 92], 70), wood(&mut dice.fork(1))]), WHITE);
        let z = deep - 1.45;
        // One gets behind the counter on the left.
        let long = 2.0 * half - 0.85;
        let mut kit = self.kit.at(vec3(half - 0.5 * long, 0.0, z), 0.0);
        counter(&mut kit, long, [body, top], None, &dice);
        case_of_food(&mut kit.at(vec3(0.5 * long - 0.85, DESK, -0.02), 0.0), Prop::Dishes);
        kit.prop_shaded(Prop::CrackerJar, vec3(0.2 - 0.5 * long, DESK, 0.0), PI, -0.9);
        kit.keeper(vec3(0.5 * long - 1.0, 0.0, 0.5 * DEEP + 0.33), vec2(0.0, -1.0), shirt);
        self.kit.customer(vec3(0.0, 0.0, z - 0.5 * DEEP - 0.45), vec2(0.0, 1.0));
        kitchen(&mut self.back(0.05 - half + COLD[0]), 2.0 * half - COLD[0] - 0.05);
        self.back(-half).fridges(COLD[0], COLD[1], COLD[2], &dice.fork(2));
        menu(&mut self.kit.at(vec3(0.35 * half, 1.6, deep), 0.0), [2.0 * half * 0.5, high - 1.75], &MEALS);

        let paint = wood(&mut dice);
        let seat = Seat::cheap(&mut dice);
        // They stand along the walls, so the way from the door to the counter stays free. More of them fill a hall.
        let (from, to) = (0.22, z - 0.5 * DEEP - 0.72);
        let rows = ((to - from) / 1.62).floor().max(1.0) as usize;
        let across = 2.0 * half - 2.0 * TABLE.x - 0.08;
        let columns = ((across / 1.95) as usize).max(1);
        for (row, column) in (0..rows).flat_map(|row| (0..=columns).map(move |column| (row, column))) {
            let x = across * (column as f32 / columns as f32 - 0.5);
            let z = from + (to - from) * (row as f32 + 0.5) / rows as f32;
            if row == 0 && (x - self.room.door()).abs() < 1.3 {
                // One comes in there.
                continue;
            }
            eating_table(&mut self.kit.at(vec3(x, 0.0, z), 0.0), paint, seat, &mut dice);
        }
        if high > 2.6 {
            self.kit.prop_shaded(Prop::CeilingFan, vec3(0.0, high - 0.42, 0.42 * deep), 0.4, -0.95);
        }
    }

    /// What was cooked that day lies behind glass at the street, and next to it one says what one would like.
    fn stall(&mut self) {
        let mut dice = self.dice(10);
        let (Room { half, deep, high }, shirt) = (self.room, self.shirt);
        let front = dice.pick(&[smooth([196, 60, 48], 60), smooth([44, 118, 92], 60), smooth([226, 196, 110], 60), wood(&mut dice.fork(1))]);
        let long = 2.0 * half;
        let mut kit = self.kit.at(vec3(0.0, 0.0, 0.5 * DEEP - 0.1), 0.0);
        counter(&mut kit, long, [front, WHITE], None, &dice.fork(2));
        for one in 0..(((long - 1.2) / 1.24) as usize).clamp(1, 2) {
            case_of_food(&mut kit.at(vec3(0.64 + 1.24 * one as f32 - half, DESK, -0.02), 0.0), Prop::Dishes);
        }
        let free = half - 0.5;
        kit.keeper(vec3(free, 0.0, 0.5 * DEEP + 0.36), vec2(0.0, -1.0), shirt);
        kit.prop_shaded(Prop::CrackerJar, vec3(free + 0.3, DESK, 0.06), PI, -0.9);
        kitchen(&mut self.back(0.03 - half), long - 0.06);
        let wide = (long - 0.6).min(2.4);
        menu(&mut self.kit.at(vec3(0.0, 1.55, deep), 0.0), [wide, high - 1.75], &MEALS);
        // Oil and spices on one side, something to drink on the other one.
        let from = 0.5 * DEEP + 0.45;
        let stuff = dice.pick(&[Stuff::WOOD, Stuff::GREY]);
        along(&mut self.left(from), deep - from - 0.6, stuff, &[Goods::Kitchen], &dice.fork(3));
        along(&mut self.right(deep - 0.6), deep - from - 0.6, stuff, &[Goods::Drinks], &dice.fork(4));
    }

    /// A long counter with stools in front, small tables along the other wall, and a machine for coffee.
    fn cafe(&mut self) {
        let mut dice = self.dice(10);
        let (Room { half, deep, high }, shirt) = (self.room, self.shirt);
        let front = dice.pick(&[wood(&mut dice.fork(1)), smooth([52, 66, 58], 40), smooth([214, 208, 196], 40)]);
        let long = 2.4;
        let z = deep - 1.15 - 0.5 * long;
        let mut kit = self.kit.at(vec3(half - BEHIND - 0.5 * DEEP, 0.0, z), FRAC_PI_2);
        counter(&mut kit, long, [front, wood(&mut dice)], None, &dice);
        case_of_food(&mut kit.at(vec3(-0.56, DESK, -0.02), 0.0), Prop::Cakes);
        kit.keeper(vec3(0.3, 0.0, 0.5 * DEEP + 0.36), vec2(0.0, -1.0), shirt);
        kit.prop_shaded(Prop::CashRegister, vec3(0.85, DESK, 0.02), 0.0, -0.9);
        for x in [-0.1, 0.45] {
            kit.prop_shaded(Prop::BarStool, vec3(x, 0.0, -0.5 * DEEP - 0.3), 0.0, -0.85);
        }
        // Lamps hang above it.
        for x in [-0.7, 0.0, 0.7] {
            pendant(&mut kit.at(vec3(x, 1.95, -0.05), 0.0), self.room.high - 1.95);
        }
        self.back(half - 1.6).prop_shaded(Prop::CoffeeMachine, vec3(0.78, 0.0, -0.46), PI, -0.88);
        menu(&mut self.kit.at(vec3(half, 1.62, z - 0.2), FRAC_PI_2), [1.5, high - 1.8], &DRINKS);
        along(&mut self.back(-half), 2.0 * half - 1.75, Stuff::WOOD, &[Goods::Drinks, Goods::Snacks], &dice.fork(2));
        let count = ((deep - RACK - 0.75) / 1.85) as usize;
        for one in 0..count {
            let place = vec3(0.46 - half, 0.0, FRONT + 0.9 + 1.85 * one as f32);
            self.kit.prop_shaded(Prop::CafeSet, place, 0.0, -0.9);
        }
        if half > WIDE {
            for x in places(2.0 * half - 5.0, 1.9) {
                self.kit.prop_shaded(Prop::CafeSet, vec3(x - 0.5, 0.0, 0.42 * deep), 0.0, -0.9);
            }
        }
        self.kit.prop_shaded(Prop::Sofa, vec3(half - 0.42, 0.0, FRONT + 0.95), -FRAC_PI_2, -0.88);
    }

    /// A bar over which coffee is sold: cakes behind glass and stools before it, and behind it the machine between
    /// shelves full of bottles.
    fn bar(&mut self) {
        let mut dice = self.dice(10);
        let (Room { half, deep, high }, shirt) = (self.room, self.shirt);
        let front = dice.pick(&[wood(&mut dice.fork(1)), wood(&mut dice.fork(2)), smooth([52, 66, 58], 40), smooth([206, 200, 186], 40), smooth([60, 72, 88], 40)]);
        // One gets behind it on the left.
        let long = 2.0 * half - 0.7;
        let mut kit = self.kit.at(vec3(half - 0.5 * long, 0.0, 0.5 * DEEP), 0.0);
        counter(&mut kit, long, [front, wood(&mut dice)], None, &dice.fork(3));
        case_of_food(&mut kit.at(vec3(0.5 * long - 0.75, DESK, -0.02), 0.0), Prop::Cakes);
        kit.prop_shaded(Prop::CashRegister, vec3(0.5 * long - 1.75, DESK, 0.02), 0.0, -0.9);
        kit.keeper(vec3(0.5 * long - 1.75, 0.0, 0.5 * DEEP + 0.36), vec2(0.0, -1.0), shirt);
        kit.customer(vec3(0.5 * long - 1.75, 0.0, -0.5 * DEEP - 0.42), vec2(0.0, 1.0));
        let stools = ((long - 2.4) / 0.6).floor().clamp(0.0, 4.0) as usize;
        for one in 0..stools {
            let x = 0.35 - 0.5 * long + 0.6 * one as f32;
            kit.prop_shaded(Prop::BarStool, vec3(x, 0.0, -0.5 * DEEP - 0.2), dice.range(-0.3, 0.3), -0.85);
        }
        let lamps = (long / 1.3).round().max(2.0);
        for one in 0..lamps as usize {
            pendant(&mut kit.at(vec3(((one as f32 + 0.5) / lamps - 0.5) * long, 1.95, -0.05), 0.0), high - 1.95);
        }
        let machine = Prop::CoffeeMachine.size().x + 0.06;
        self.back(half - machine).prop_shaded(Prop::CoffeeMachine, vec3(0.5 * machine, 0.0, -0.46), PI, -0.88);
        along(&mut self.back(-half), 2.0 * half - machine, Stuff::WOOD, &[Goods::Drinks, Goods::Snacks], &dice.fork(4));
        let wide = (2.0 * half - 0.8).min(2.2);
        // Above the racks there is no room for it, so it hangs over the machine or beside it.
        menu(&mut self.kit.at(vec3(half - 0.5 * machine, 1.66, deep), 0.0), [wide.min(machine), high - 1.8], &DRINKS);
    }

    /// Mirrors along the left wall with a chair before each, and a sofa for those who wait.
    fn beauty(&mut self) {
        let mut dice = self.dice(10);
        let Room { half, deep, .. } = self.room;
        let frame = dice.pick(&[wood(&mut dice.fork(1)), WHITE, DARK, smooth([206, 164, 80], 160)]);
        let till = self.till(1.2, [frame, WHITE], Some(Goods::Washing));
        let count = ((deep - FRONT - RACK - 0.2) / 1.35) as usize;
        for one in 0..count {
            let mut kit = self.left(FRONT + 0.7 + 1.35 * one as f32);
            kit.block_shaded(vec3(-0.42, 0.95, -0.04), vec3(0.42, 2.05, 0.0), frame, [0.7, 0.85], true);
            kit.upright(vec2(-0.37, -0.045), vec2(0.37, -0.045), 1.0, 2.0, [0.55, 1.0], MIRROR);
            kit.solid(vec3(-0.5, 0.0, -0.32), vec3(0.5, 0.86, 0.0), true);
            kit.block_shaded(vec3(-0.5, 0.80, -0.32), vec3(0.5, 0.84, 0.0), WHITE, [0.6, 0.9], true);
            kit.block_shaded(vec3(-0.46, 0.55, -0.28), vec3(0.46, 0.80, 0.0), frame, [0.45, 0.6], true);
            kit.fill([-0.45, 0.45], vec3(0.0, 0.84, -0.24), [0.2, 0.3], Goods::Washing, 0.9, &mut dice.fork(one as u32));
            let chair = dice.pick(&[Prop::Armchair, Prop::BarStool]);
            kit.prop_shaded(chair, vec3(0.0, 0.0, -0.45 - 0.5 * chair.size().z), 0.0, -0.88);
        }
        along(&mut self.back(-half), 2.0 * half, Stuff::WHITE, &[Goods::Washing], &dice.fork(20));
        let from = deep - RACK - 0.1;
        row_of(&mut self.right(from), from - till - 0.2, &[Prop::LeatherSofa], &mut dice);
    }

    /// Machines along the left wall, and what is clean and folded at the back.
    fn laundry(&mut self) {
        let mut dice = self.dice(10);
        let Room { half, deep, .. } = self.room;
        let till = self.till(1.4, [smooth([120, 176, 206], 70), WHITE], None);
        let count = ((deep - FRONT - RACK - 0.1) / 0.66) as usize;
        for one in 0..count {
            washers(&mut self.left(FRONT + 0.66 * one as f32), &mut dice);
        }
        along(&mut self.back(-half), 2.0 * half, Stuff::WHITE, &[Goods::Clothes], &dice.fork(20));
        let from = deep - RACK - 0.03;
        along(&mut self.right(from), from - till - 0.25, Stuff::WHITE, &[Goods::Clothes], &dice.fork(21));
    }

    /// Desks whose owners sit with their backs to shelves full of folders, a cupboard or what they have learned, and a
    /// sofa for those who wait.
    fn office(&mut self) {
        let mut dice = self.dice(10);
        let (Room { half, deep, .. }, shirt) = (self.room, self.shirt);
        let stuff = dice.pick(&[Stuff::WOOD, Stuff::WHITE, Stuff::GREY]);
        let paint = wood(&mut dice);
        let first = dice.below(3);
        for (index, x) in places(2.0 * half - 0.3, 2.3).into_iter().enumerate() {
            let own = dice.fork(20 + index as u32);
            match (first + index) % 3 {
                0 => along(&mut self.back(x - 0.95), 1.9, stuff, &[Goods::Files], &own),
                1 => {
                    self.back(x + 0.5).prop_shaded(Prop::Cupboard, vec3(0.0, 0.0, -0.31), PI, -0.85);
                    certificates(&mut self.kit.at(vec3(x - 0.45, 1.65, deep), 0.0), 2);
                }
                _ => certificates(&mut self.kit.at(vec3(x, 1.65, deep), 0.0), 3),
            }
            let mut kit = self.kit.at(vec3(x, 0.0, deep - 2.15), 0.0);
            desk(&mut kit, paint, &mut dice);
            if index < 4 {
                kit.keeper(vec3(0.0, 0.0, 0.72), vec2(0.0, -1.0), shirt);
            }
            for side in if half < 1.9 { &[0.38][..] } else { &[-0.38, 0.38] } {
                kit.prop_shaded(Prop::WoodChair, vec3(*side, 0.0, -0.72), dice.range(-0.25, 0.25), -0.88);
            }
        }
        row_of(&mut self.left(FRONT), deep - 3.4 - FRONT, &[Prop::LeatherSofa, Prop::Sofa], &mut dice);
        if half > WIDE {
            // More of them face each other in the middle.
            for x in places(2.0 * half - 4.6, 3.2) {
                self.kit.prop_shaded(Prop::LeatherSofa, vec3(x, 0.0, 1.25), 0.0, -0.9);
            }
        }
        let from = deep - 3.4;
        row_of(&mut self.right(from), from - FRONT, &[Prop::Drawers, Prop::Armchair], &mut dice);
        self.kit.customer(vec3(0.05 * half, 0.0, deep - 3.5), vec2(0.0, 1.0));
    }

    fn workshop(&mut self) {
        let mut dice = self.dice(10);
        let (Room { half, deep, .. }, shirt) = (self.room, self.shirt);
        for one in 0..4 {
            self.left(FRONT + 0.35 * one as f32).prop_shaded(Prop::Tyre, vec3(0.2, 0.0, -0.52), FRAC_PI_2, -0.8);
        }
        along(&mut self.back(-half), 2.0 * half - 1.4, Stuff::GREY, &[Goods::Tools], &dice.fork(1));
        self.kit.prop_shaded(Prop::Drums, vec3(half - 0.68, 0.0, deep - 0.68), 0.0, -0.8);
        self.right(deep - 1.7).prop_shaded(Prop::OilRack, vec3(0.45, 0.0, -0.2), PI, -0.85);
        self.kit.prop_shaded(Prop::Stool, vec3(0.3 * half, 0.0, 1.2), 0.3, -0.9);
        self.kit.keeper(vec3(0.1 * half, 0.0, 0.55 * deep), vec2(0.0, -1.0), shirt);
        let from = 0.3 + dice.range(0.0, 0.3);
        self.right(from + 1.5).prop_shaded(Prop::Generator, vec3(0.5, 0.0, -0.35), PI, -0.85);
    }
}

fn wood(dice: &mut Dice) -> Paint {
    Paint::new(look::WOOD, dice.pick(&WOODS)).aged(0.2)
}

/// So many places side by side, each of which takes about that much of a length, counted from its middle.
fn places(long: f32, each: f32) -> Vec<f32> {
    let count = (long / each).floor().max(1.0);
    (0..count as usize).map(|it| long * ((it as f32 + 0.5) / count - 0.5)).collect()
}

/// A rack along a wall, in the frame of that wall, in the middle of so much room.
fn along(kit: &mut Kit<'_>, space: f32, stuff: Stuff, goods: &[Goods], dice: &Dice) {
    let long = Rack::fitting(space);
    if long > 0.5 {
        let rack = Rack { long, deep: RACK, boards: &[0.14, 0.50, 0.84, 1.16, 1.46, 1.76], high: TOP, stuff, back: Back::Panel, goods };
        kit.at(vec3(0.5 * (space - long), 0.0, 0.0), 0.0).rack(&rack, dice);
    }
}

/// Things side by side along a wall, in the frame of that wall, as many as there is room for.
fn row_of(kit: &mut Kit<'_>, space: f32, props: &[Prop], dice: &mut Dice) {
    let (mut x, first) = (0.06, dice.below(props.len()));
    for prop in (first..).map(|it| props[it % props.len()]) {
        let size = prop.size();
        if x + size.x > space {
            break;
        }
        kit.prop_shaded(prop, vec3(x + 0.5 * size.x, 0.0, -0.5 * size.z - 0.03), PI, -0.85);
        x += size.x + dice.range(0.06, 0.22);
    }
}

/// A counter around the origin of this frame, whose front looks along -z. If it shows goods, that front is of glass.
fn counter(kit: &mut Kit<'_>, long: f32, [body, top]: [Paint; 2], shown: Option<Goods>, dice: &Dice) {
    let (a, b) = (vec3(-0.5 * long, 0.0, -0.5 * DEEP), vec3(0.5 * long, DESK, 0.5 * DEEP));
    kit.solid(a, b, true);
    let (lip, under) = (vec3(0.02, 0.0, 0.02), DESK - 0.04);
    kit.block_shaded(a.with_y(under) - lip, b + lip, top, [0.7, 0.92], true);
    let Some(goods) = shown.filter(|_| kit.near()) else {
        kit.block_shaded(a.with_y(0.08), b.with_y(under), body, [0.5, 0.82], false);
        return kit.little().block_shaded(a + 2.0 * lip, b.with_y(0.08) - 2.0 * lip, DARK, [0.3, 0.4], false);
    };
    let foot = 0.16;
    kit.block_shaded(a, b.with_y(foot), body, [0.4, 0.55], true);
    let mut kit = kit.little();
    for (from, to) in [(vec2(a.x, b.z), vec2(a.x, a.z)), (vec2(b.x, a.z), vec2(b.x, b.z)), (vec2(b.x, b.z), vec2(a.x, b.z))] {
        kit.upright(from, to, foot, under, [0.55, 0.8], body);
        kit.upright(to, from, foot, under, [0.4, 0.6], WHITE);
    }
    for (y, clear) in [(foot, 0.34), (0.52, 0.38)] {
        kit.level([a.x, a.z + 0.03, b.x, b.z], y + 0.002, 0.66, WHITE);
        kit.fill([a.x + 0.03, b.x - 0.03], vec3(0.0, y + 0.004, a.z + 0.05), [DEEP - 0.1, clear], goods, 0.85, &mut dice.fork((10.0 * y) as u32));
    }
    kit.block_shaded(vec3(a.x, 0.506, a.z + 0.02), vec3(b.x, 0.52, a.z + 0.034), STEEL, [0.7, 0.8], true);
    kit.glass([vec3(a.x, foot, a.z), vec3(b.x, foot, a.z), vec3(b.x, under, a.z), vec3(a.x, under, a.z)], Vec3::NEG_Z, 0.9, GLASS);
}

/// What one can eat and drink where it is cooked.
const MEALS: [&str; 6] = ["NASI CAMPUR 20K", "NASI GORENG 18K", "MIE GORENG 17K", "SOTO AYAM 16K", "ES TEH 5K", "ES JERUK 8K"];
const DRINKS: [&str; 5] = ["ESPRESSO 18K", "KOPI SUSU 22K", "LATTE 28K", "MATCHA 30K", "CROISSANT 25K"];

/// A table of steel along so many metres of a wall, with all that one cooks on.
fn kitchen(kit: &mut Kit<'_>, long: f32) {
    let high = 0.82;
    kit.solid(vec3(0.0, 0.0, -0.55), vec3(long, high, 0.0), true);
    kit.block_shaded(vec3(0.0, 0.0, -0.55), vec3(long, high, 0.0), STEEL, [0.4, 0.8], true);
    for (prop, x, y) in [(Prop::Stove, 0.45, high), (Prop::Wok, 0.36, 0.94), (Prop::RiceCooker, 1.05, high), (Prop::EnamelPot, 1.42, high), (Prop::Thermos, 1.75, high)] {
        if x + 0.2 < long {
            kit.prop_shaded(prop, vec3(x, y, -0.28), PI, -0.88);
        }
    }
}

/// A case of glass on a counter with something to eat in it.
fn case_of_food(kit: &mut Kit<'_>, meal: Prop) {
    let (half, high, back) = (0.6, 0.42, 0.2);
    if !kit.near() {
        return kit.block_shaded(vec3(-half, 0.0, -back), vec3(half, high, back), smooth([186, 190, 188], 120), [0.7, 0.9], false);
    }
    let mut kit = kit.little();
    // It lies on a step, so that one sees it over the edge of the counter.
    kit.block_shaded(vec3(0.02 - half, 0.0, 0.02 - back), vec3(half - 0.02, 0.05, back - 0.02), STEEL, [0.6, 0.8], true);
    kit.prop_shaded(meal, vec3(0.0, 0.05, 0.0), PI, -0.9);
    for x in [-half, half - 0.016] {
        for z in [-back, back - 0.016] {
            kit.block_shaded(vec3(x, 0.0, z), vec3(x + 0.016, high, z + 0.016), STEEL, [0.8, 0.9], false);
        }
    }
    kit.block_shaded(vec3(-half, high, -back), vec3(half, high + 0.018, back), STEEL, [0.8, 0.95], true);
    kit.glass([vec3(-half, 0.0, -back), vec3(half, 0.0, -back), vec3(half, high, -back), vec3(-half, high, -back)], Vec3::NEG_Z, 0.9, GLASS);
}

/// Half of a table where one eats, across and away from the street.
const TABLE: Vec2 = vec2(0.56, 0.31);

/// What one sits on where one eats, and in which colour.
#[derive(Clone, Copy)]
struct Seat {
    prop: Prop,
    dye: Option<Dye>,
}

impl Seat {
    /// Of plastic, as at every stall.
    fn cheap(dice: &mut Dice) -> Self {
        let colour = dice.pick(&[[196, 60, 52], [44, 92, 158], [226, 226, 220], [40, 118, 84], [214, 150, 60]]);
        match dice.below(3) {
            0 => Self { prop: Prop::PlasticChair, dye: None },
            _ => Self { prop: Prop::Stool, dye: Some(Dye::Colour(colour)) },
        }
    }
}

/// A table for four, who sit before and behind it, with something to spice one's meal on it.
fn eating_table(kit: &mut Kit<'_>, paint: Paint, seat: Seat, dice: &mut Dice) {
    let (half, high) = (TABLE, 0.74);
    kit.solid(vec3(-half.x, 0.0, -half.y), vec3(half.x, high, half.y), true);
    kit.block_shaded(vec3(-half.x, high - 0.035, -half.y), vec3(half.x, high, half.y), paint, [0.55, 0.92], true);
    let far = half.y + 0.5 * seat.prop.size().z - 0.08;
    for (side, x) in [(-1.0, -0.27), (-1.0, 0.27), (1.0, -0.27), (1.0, 0.27f32)] {
        // They look at the table.
        let turn = if side < 0.0 { 0.0 } else { PI } + dice.range(-0.16, 0.16);
        kit.prop_there(seat.prop, vec3(x, 0.0, side * (far + dice.range(0.0, 0.05))), turn, 0.8, seat.dye);
    }
    let mut kit = kit.little();
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let foot = vec3(x * (half.x - 0.04), 0.0, z * (half.y - 0.04));
        kit.beam(foot, foot + Vec3::Y * (high - 0.03), 0.045, 0.045, paint.shaded(0.8));
    }
    // Soy sauce and chili in bottles, and crackers.
    let bottle = [(0.026, 0.0), (0.028, 0.02), (0.028, 0.12), (0.011, 0.16), (0.012, 0.19), (0.0, 0.192)];
    for (x, colour) in [(-0.05, [44, 24, 18]), (0.03, [186, 34, 22])] {
        let sides = kit.round(10);
        kit.lathe(vec3(x, high, 0.04), &bottle, sides, smooth(colour, 170));
    }
    if dice.chance(0.6) {
        kit.prop_shaded(Prop::CrackerJar, vec3(0.22, high, 0.0), PI, 0.92);
    }
}

impl Kit<'_> {
    /// Tables in rows over such an area of a floor, at most so many, with something to sit on before and behind each.
    pub(crate) fn tables(&mut self, [x0, z0, x1, z1]: Rect, floor: f32, most: usize, dice: &Dice) {
        let mut plan = dice.fork(0x7ab1);
        let paint = wood(&mut plan);
        let seat = if plan.chance(0.35) { Seat { prop: Prop::WoodChair, dye: None } } else { Seat::cheap(&mut plan) };
        let [columns, rows] = [(x1 - x0) / 1.95, (z1 - z0) / 1.95].map(|it| it.floor().max(1.0) as usize);
        let mut cells: Vec<usize> = (0..columns * rows).collect();
        // Which of them are taken is luck if there is room for more.
        for cell in (1..cells.len()).rev() {
            cells.swap(cell, plan.below(cell + 1));
        }
        self.furnished(|kit| {
            for &cell in cells.iter().take(most) {
                let mut own = dice.fork(0x7ab2 + cell as u32);
                let [x, z] = [(x0, x1, cell % columns, columns), (z0, z1, cell / columns, rows)].map(|(from, to, at, count)| from + (to - from) * (at as f32 + 0.5) / count as f32);
                eating_table(&mut kit.at(vec3(x + own.range(-0.12, 0.12), floor, z + own.range(-0.1, 0.1)), own.range(-0.08, 0.08)), paint, seat, &mut own);
            }
        });
    }
}

/// A round table with chairs around it.
fn around_a_table(kit: &mut Kit<'_>, dice: &mut Dice) {
    kit.prop_shaded(Prop::RoundTable, Vec3::ZERO, 0.0, -0.9);
    for chair in 0..4 {
        let mut kit = kit.at(Vec3::ZERO, chair as f32 * FRAC_PI_2);
        kit.prop_shaded(Prop::WoodChair, vec3(0.0, 0.0, -0.72), dice.range(-0.15, 0.15), -0.85);
    }
}

/// A desk whose owner sits behind it, where z is larger.
fn desk(kit: &mut Kit<'_>, paint: Paint, dice: &mut Dice) {
    let (half, high) = (vec2(0.72, 0.36), 0.75);
    kit.solid(vec3(-half.x, 0.0, -half.y), vec3(half.x, high, half.y), true);
    kit.block_shaded(vec3(-half.x, high - 0.035, -half.y), vec3(half.x, high, half.y), paint, [0.55, 0.92], true);
    kit.block_shaded(vec3(-half.x + 0.04, 0.12, -half.y + 0.05), vec3(half.x - 0.04, high - 0.035, -half.y + 0.07), paint.shaded(0.9), [0.5, 0.75], true);
    for x in [-half.x + 0.02, half.x - 0.42] {
        kit.block_shaded(vec3(x, 0.02, -half.y + 0.07), vec3(x + 0.4, high - 0.035, half.y - 0.04), paint.shaded(0.85), [0.45, 0.7], true);
    }
    kit.prop_shaded(Prop::Laptop, vec3(dice.range(-0.2, 0.1), high, 0.06), 0.0, -0.92);
    let mut kit = kit.little();
    for sheet in 0..3 {
        let paper = smooth([238, 238, 232], 8);
        let mut kit = kit.at(vec3(0.42 + dice.range(-0.04, 0.04), high + 0.004 * sheet as f32, dice.range(-0.1, 0.1)), dice.range(-0.4, 0.4));
        kit.block_shaded(vec3(-0.105, 0.0, -0.148), vec3(0.105, 0.004, 0.148), paper, [0.8, 0.95], true);
    }
}

/// Two machines on top of each other, in the frame of a wall, from there on to the right.
fn washers(kit: &mut Kit<'_>, dice: &mut Dice) {
    let (wide, deep, high) = (0.62, 0.62, 0.86);
    kit.solid(vec3(0.0, 0.0, -deep), vec3(wide, 2.0 * high, 0.0), true);
    let body = dice.pick(&[WHITE, WHITE, smooth([176, 180, 184], 130)]);
    for level in 0..2 {
        let foot = (high + 0.01) * level as f32;
        kit.block_shaded(vec3(0.01, foot, -deep), vec3(wide - 0.01, foot + high, 0.0), body, [0.55, 0.88], true);
        if !kit.near() {
            continue;
        }
        let mut kit = kit.little();
        let middle = vec2(0.5 * wide, foot + 0.40);
        let front = -deep;
        masks::disc(&mut kit, middle, Vec2::splat(0.215), [front - 0.032, front], [STEEL, STEEL.shaded(0.7)]);
        masks::disc(&mut kit, middle, Vec2::splat(0.165), [front - 0.036, front - 0.032], [smooth([52, 64, 78], 230), DARK]);
        // The field with its buttons.
        kit.upright(vec2(0.03, front - 0.003), vec2(wide - 0.03, front - 0.003), foot + 0.70, foot + 0.83, [0.85, 0.9], smooth([70, 78, 90], 110));
        kit.upright(vec2(0.36, front - 0.005), vec2(0.50, front - 0.005), foot + 0.735, foot + 0.795, [1.0; 2], Paint::new(look::LAMP, [90, 190, 255]).with([1, 0, 0]));
    }
}

/// A dark board on a wall, with what one can have there and what it costs. The origin of this frame is in the middle of
/// its lower edge.
fn menu(kit: &mut Kit<'_>, [wide, high]: [f32; 2], names: &[&str]) {
    let half = 0.5 * wide.min(2.2);
    kit.block_shaded(vec3(-half, 0.0, -0.03), vec3(half, high, 0.0), Paint::new(look::WOOD, [122, 84, 54]), [0.7, 0.85], true);
    kit.upright(vec2(0.04 - half, -0.034), vec2(half - 0.04, -0.034), 0.04, high - 0.04, [0.8, 0.9], smooth([34, 40, 38], 20));
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    let line = (high - 0.16) / names.len() as f32;
    for (index, name) in names.iter().enumerate() {
        let y = high - 0.10 - line * (index as f32 + 0.8);
        kit.centred(Hand::Marker, name, [0.72 * line, 2.0 * half - 0.2], &|it| vec3(it.x, y + it.y, -0.038), Vec3::NEG_Z, smooth([240, 238, 226], 10));
    }
}

/// So many papers with a seal on them, in frames side by side on a wall behind this frame's origin.
fn certificates(kit: &mut Kit<'_>, count: usize) {
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    for x in places(0.62 * count as f32, 0.62) {
        kit.block_shaded(vec3(x - 0.26, -0.19, -0.025), vec3(x + 0.26, 0.19, 0.0), Paint::new(look::WOOD, [104, 70, 44]), [0.7, 0.85], true);
        kit.upright(vec2(x - 0.235, -0.027), vec2(x + 0.235, -0.027), -0.165, 0.165, [0.8, 0.9], smooth([232, 228, 214], 30));
        for (line, wide) in [(0.09, 0.15), (0.03, 0.18), (-0.02, 0.18)] {
            kit.upright(vec2(x - wide, -0.029), vec2(x + wide, -0.029), line - 0.008, line + 0.008, [0.8, 0.9], smooth([90, 88, 84], 20));
        }
        kit.upright(vec2(x + 0.09, -0.029), vec2(x + 0.14, -0.029), -0.125, -0.075, [0.8, 0.9], smooth([176, 40, 40], 40));
    }
}

/// A lamp that hangs from the ceiling, so far above it.
pub(crate) fn pendant(kit: &mut Kit<'_>, high: f32) {
    let mut kit = kit.little();
    kit.beam(vec3(0.0, 0.16, 0.0), vec3(0.0, high, 0.0), 0.008, 0.008, DARK);
    let sides = kit.round(14);
    kit.lathe(Vec3::ZERO, &[(0.13, 0.0), (0.10, 0.08), (0.03, 0.16), (0.0, 0.17)], sides, DARK);
    kit.lathe(Vec3::Y * 0.004, &[(0.0, 0.0), (0.12, 0.0)], sides, BULB);
}

#[cfg(test)]
mod tests {
    use studio_core::BuildingKind;

    use super::*;
    use crate::inside::ways::Ways;
    use crate::layout::Lot;
    use crate::mesh::Mesh;
    use crate::tests::some_lot;

    fn built(trade: Trade, room: Room, detail: Detail, seed: u32) -> Mesh {
        let mut mesh = Mesh::default();
        Kit::new(&mut mesh, detail, Vec3::ZERO, Vec2::Y).trade(trade, room, &Dice::new(seed));
        mesh
    }

    #[test]
    fn one_gets_to_whoever_works_there() {
        let mut problems = Vec::new();
        for trade in Trade::ALL {
            for (half, seed) in [(1.54, 1), (1.75, 2), (2.1, 3), (2.4, 4), (3.2, 5), (5.0, 6), (8.5, 7)] {
                let room = Room { half, deep: trade.deep(), high: 2.7 };
                let mesh = built(trade, room, Detail::Far, seed);
                assert!(!mesh.facts.keepers.is_empty(), "nobody works at {trade:?}");
                let ways = Ways::new(&mesh, [vec2(-half - 0.5, -1.0), vec2(half + 0.5, room.deep + 0.5)], vec2(0.0, -0.5), 0.24);
                let flat = |it: Vec3| vec2(it.x, it.z);
                for (place, _) in mesh.facts.customers.iter().filter(|it| !ways.get_to(flat(it.0))) {
                    problems.push(format!("{trade:?}, {half} m: no customer gets to {place}\n{}", ways.plan()));
                }
                for (place, way, _) in &mesh.facts.keepers {
                    // Whoever wants something from them stands across the counter, or beside a chair.
                    let near = |step: usize| flat(*place) + Vec2::from_angle(0.2 * (step % 9) as f32 - 0.8).rotate(*way) * (1.1 + 0.2 * (step / 9) as f32);
                    if !(0..36).any(|step| ways.get_to(near(step))) {
                        problems.push(format!("{trade:?}, {half} m: nobody gets to whoever works at {place}\n{}", ways.plan()));
                    }
                }
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    #[test]
    fn one_walks_from_the_street_into_every_open_shop() {
        let (mut problems, mut shops) = (Vec::new(), 0);
        for (kind, seed) in [BuildingKind::Shophouses, BuildingKind::Office, BuildingKind::Guesthouse, BuildingKind::Warung].into_iter().flat_map(|kind| (0..60).map(move |seed| (kind, seed))) {
            let lot = Lot { front: Vec2::ZERO, into: Vec2::Y, level: 0.0, low: 0.0, street: 0.0, ..some_lot(kind, seed) };
            let mut mesh = Mesh::default();
            crate::build(&mut mesh, Detail::Far, &lot);
            let half = 0.5 * lot.width + 1.0;
            let ways = Ways::new(&mesh, [vec2(-half, -2.0), vec2(half, lot.depth)], vec2(0.0, -1.5), 0.24);
            shops += mesh.facts.customers.len();
            for (place, _) in mesh.facts.customers.iter().filter(|(it, _)| !ways.get_to(vec2(it.x, it.z))) {
                problems.push(format!("{kind:?} {seed}: no customer gets to {place}\n{}", ways.plan()));
            }
        }
        assert!(problems.is_empty(), "{} of {shops}:\n{}", problems.len(), problems.join("\n"));
        assert!(shops > 150, "there are only {shops} customers");
    }

    #[test]
    fn the_same_people_are_known_from_everywhere() {
        for trade in Trade::ALL {
            let room = Room { half: 2.0, deep: trade.deep(), high: 2.7 };
            let near = built(trade, room, Detail::Near, 7).facts;
            for detail in [Detail::Middle, Detail::Far, Detail::Distant] {
                let facts = built(trade, room, detail, 7).facts;
                assert_eq!((&facts.keepers, &facts.customers), (&near.keepers, &near.customers), "{trade:?} at {detail:?}");
            }
        }
    }

    #[test]
    fn everything_is_within_its_walls() {
        let mut problems = Vec::new();
        for (trade, half) in Trade::ALL.into_iter().flat_map(|trade| [1.54, 2.1, 5.0].map(|half| (trade, half))) {
            let room = Room { half, deep: trade.deep(), high: 2.7 };
            for it in &built(trade, room, Detail::Near, 9).props {
                let [low, high] = [it.prop.shape().low, it.prop.shape().high];
                let corners = [low.x, high.x].into_iter().flat_map(|x| [low.z, high.z].map(|z| it.now.transform_point3(vec3(x, low.y, z))));
                let out = |at: &Vec3| at.x.abs() > half + 0.03 || !(-0.6..room.deep + 0.03).contains(&at.z);
                problems.extend(corners.filter(out).take(1).map(|at| format!("{:?} of {trade:?}, {half} m, reaches to {at}", it.prop)));
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }
}
