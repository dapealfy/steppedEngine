//! Racks full of goods, as they stand in shops: boards one above the other, and on every board a few kinds of things in
//! rows. Between two racks that stand back to back there is a grid of wire, on whose hooks small things hang. What
//! stands on the boards are props, which scripts/props/models/wares.py and mart.py make. Which of them a rack has is up
//! to dice, so that no two racks look the same.
//!
//! In the frame of a rack x runs along it, the wall or the grid at its back is where z is 0, and -z points to whoever
//! stands in front of it.

use std::f32::consts::{PI, TAU};

use glam::{Vec3, vec2, vec3};

use crate::dice::Dice;
use crate::mesh::{Detail, Kit, Paint, look};
use crate::props::{Dye, Prop};
use crate::store::GLASS;

/// What a shop sells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Goods {
    Snacks,
    Chips,
    Kitchen,
    Washing,
    Drinks,
    Smokes,
    Medicine,
    Tools,
    Clothes,
    /// All that has a plug.
    Gadgets,
    /// What visitors take home.
    Crafts,
    Books,
    /// Files, as they fill the walls of an office.
    Files,
    /// A bit of everything, as at the corner of every street.
    Kiosk,
}

impl Goods {
    fn wares(self) -> &'static [Prop] {
        use Prop::*;
        match self {
            Self::Snacks => &[
                ChipsRed, ChipsGreen, ChipsGold, ChipsBlack, ChipsBlue, CornPuffs, ChipsCans, Biscuits, Wafers, Chocolate, Cereal, CupNoodles, SweetJar, PeanutJar,
            ],
            Self::Chips => &[ChipsRed, ChipsGreen, ChipsGold, ChipsBlack, ChipsBlue, CornPuffs],
            Self::Kitchen => &[
                FriedNoodles, SoupNoodles, CupNoodles, CoffeeBags, TeaBoxes, CondensedMilk, Sardines, SoySauce, ChiliSauce, CookingOil, Flour, Sugar, Jam,
                Spices, Cereal, BabyMilk,
            ],
            Self::Washing => &[
                Shampoo, BodyWash, SoapBoxes, Detergent, DishSoap, Toothpaste, Tissues, Nappies, MouthWash, Lotion, FaceWash, Talc, FloorCleaner, MosquitoCoils,
                Cotton, Masks,
            ],
            Self::Drinks => &[
                WaterBottles, IcedTea, Cola, OrangeSoda, LimeSoda, Cans, EnergyCans, JuiceBoxes, MilkBoxes, TeaCartons, Yoghurt, MilkCoffee, OrangeSoda, Cans,
            ],
            Self::Smokes => &[Cigarettes],
            Self::Medicine => &[
                StomachPills, FeverPills, FluPills, AllergyPills, Plasters, Masks, Syrup, Vitamins, BabyMilk, Cotton, Alcohol, Herbs, HerbDisplay, Talc,
            ],
            Self::Tools => &[WallPaint, RedPaint, GreenPaint, Varnish, Nails, Screws, Glue, Bulbs, Sockets, DrillBox, Cables, BlackCables, Hoses],
            Self::Clothes => &[FoldedShirts, FoldedJeans, FoldedBatik, FoldedStripes],
            Self::Gadgets => &[Television, OldTelevision, RiceCooker, Boombox, Laptop, AlarmClock, CassettePlayer, Camera, Drill, Torch, Bulbs, Cables, DrillBox],
            Self::Crafts => &[FoldedBatik, Vases, FoldedStripes, Ukulele, Vases, Lantern, FoldedBatik, HerbDisplay],
            Self::Books => &[Books, Novels, Books, Novels, Books],
            Self::Files => &[Folders, Folders, Books, Folders],
            Self::Kiosk => &[
                ChipsRed, ChipsBlue, CornPuffs, Biscuits, FriedNoodles, SoupNoodles, CoffeeBags, CondensedMilk, Sardines, SoySauce, CookingOil, Sugar, Shampoo,
                Detergent, DishSoap, Tissues, WaterBottles, IcedTea, Cigarettes, CrackerJar, SweetJar, PeanutJar, MosquitoCoils, HerbDisplay, TeaCartons,
            ],
        }
    }

    /// What of it hangs on hooks.
    fn hanging(self) -> &'static [Prop] {
        use Prop::*;
        match self {
            Self::Snacks | Self::Kitchen => &[HookSweets, HookSweets, HookBatteries],
            Self::Washing => &[HookBrushes, HookBrushes, HookRazors, HookHairties, HookCables],
            Self::Tools => &[HookBatteries, HookCables],
            Self::Medicine => &[HookBrushes, HookRazors],
            Self::Kiosk => &[HookSweets, HookBatteries, HookRazors],
            Self::Chips | Self::Drinks | Self::Smokes | Self::Clothes | Self::Gadgets | Self::Crafts | Self::Books | Self::Files => &[],
        }
    }
}

/// By which shares of a full turn the colours of a package may be turned, for the same thing with another taste or
/// scent. What shows food on it keeps its own.
fn sorts(ware: Prop) -> &'static [f32] {
    use Prop::*;
    match ware {
        Cans => &[0.0, 0.33, 0.60, 0.82],
        Books => &[0.0, 0.18, 0.44, 0.70, 0.88],
        Novels => &[0.0, 0.25, 0.52, 0.78],
        Folders => &[0.0, 0.62],
        EnergyCans => &[0.0, 0.28, 0.62],
        OrangeSoda => &[0.0, 0.93, 0.05],
        LimeSoda => &[0.0, 0.09, 0.90],
        JuiceBoxes => &[0.0, 0.93, 0.06],
        MilkBoxes => &[0.0, 0.42, 0.52],
        TeaCartons => &[0.0, 0.28, 0.90],
        Yoghurt => &[0.0, 0.62, 0.14],
        ChipsCans => &[0.0, 0.94, 0.05],
        TeaBoxes => &[0.0, 0.34, 0.66, 0.86],
        Spices => &[0.0, 0.94],
        Jam => &[0.0, 0.10, 0.82],
        Shampoo => &[0.0, 0.16, 0.42, 0.74],
        BodyWash => &[0.0, 0.24, 0.46, 0.70],
        SoapBoxes => &[0.0, 0.18, 0.40, 0.64],
        Detergent => &[0.0, 0.34, 0.70],
        DishSoap => &[0.0, 0.16, 0.86],
        Toothpaste => &[0.0, 0.32, 0.58],
        Tissues => &[0.0, 0.36, 0.66],
        Nappies => &[0.0, 0.42],
        MouthWash => &[0.0, 0.18, 0.84],
        Lotion => &[0.0, 0.40, 0.70],
        FaceWash => &[0.0, 0.26, 0.56],
        Talc => &[0.0, 0.62],
        FloorCleaner => &[0.0, 0.30, 0.52, 0.80],
        MosquitoCoils | Masks | Plasters => &[0.0, 0.52],
        Cigarettes => &[0.0, 0.0, 0.34, 0.60, 0.10],
        StomachPills | FeverPills | FluPills | AllergyPills => &[0.0, 0.30, 0.58],
        Vitamins | Syrup => &[0.0, 0.88],
        RedPaint | GreenPaint | Varnish => &[0.0, 0.14, 0.55],
        Cables => &[0.0, 0.42, 0.62],
        HookBrushes => &[0.0, 0.30, 0.52, 0.80],
        HookHairties | HookCables | HookRazors => &[0.0, 0.50],
        HookSweets => &[0.0, 0.20, 0.55, 0.78],
        _ => &[0.0],
    }
}

fn dyed(ware: Prop, dice: &mut Dice) -> Option<Dye> {
    let turned = dice.pick(sorts(ware));
    if ware == Prop::FoldedShirts { Some(Dye::Colour(dice.pick(&SHIRTS))) } else { (turned > 0.0).then_some(Dye::Turned(turned)) }
}

/// What a rack is made of.
#[derive(Clone, Copy)]
pub(crate) struct Stuff {
    board: Paint,
    post: Paint,
    back: Paint,
    /// How thick its boards are.
    thick: f32,
    /// It has strips with prices along its boards, and otherwise walls between its fields.
    rails: bool,
}

const fn paint(colour: [u8; 3], gloss: u8) -> Paint {
    Paint::new(look::PAINT, colour).aged(0.08).with([gloss, 0, 0])
}

impl Stuff {
    /// White steel, as marts have it.
    pub const STEEL: Self = Self { board: paint([192, 192, 187], 60), post: paint([182, 183, 180], 60), back: paint([172, 173, 169], 40), thick: 0.028, rails: true };
    /// Grey steel, for what is heavy.
    pub const GREY: Self = Self { board: paint([116, 122, 128], 50), post: paint([72, 78, 86], 50), back: paint([134, 138, 142], 30), thick: 0.03, rails: false };
    /// Boards of plain wood.
    pub const WOOD: Self = Self {
        board: Paint::new(look::WOOD, [158, 116, 76]).aged(0.35),
        post: Paint::new(look::WOOD, [140, 100, 64]).aged(0.35),
        back: Paint::new(look::WOOD, [128, 94, 62]).aged(0.4),
        thick: 0.024,
        rails: false,
    };
    /// Smooth white boards, as in a pharmacy.
    pub const WHITE: Self = Self { board: paint([206, 206, 200], 110), post: paint([198, 199, 195], 110), back: paint([184, 187, 184], 90), thick: 0.022, rails: false };
}

/// What is behind the goods of a rack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Back {
    /// A panel from its foot to its top.
    Panel,
    /// A panel below, and a grid of wire above it, through which one sees the goods of the rack behind it. In some of
    /// its fields things hang on hooks instead of standing on boards.
    Grid,
    /// The same, where the grid belongs to the rack behind it.
    Open,
}

/// A rack: how long and how deep it is, how high its boards and its back are, what it is made of, and what stands on it
/// from its left end to its right one.
pub(crate) struct Rack<'a> {
    pub long: f32,
    pub deep: f32,
    pub boards: &'a [f32],
    pub high: f32,
    pub stuff: Stuff,
    pub back: Back,
    pub goods: &'a [Goods],
}

/// How long the strip with prices is, and a field of a rack.
const RAIL: f32 = 0.6;
const FIELD: f32 = 1.2;
/// The boards of a field whose upper part has hooks, and so many of its fields are like that.
const BELOW_HOOKS: usize = 3;
const HOOKED: f32 = 0.42;
/// How far below each other two rows of hooks are.
const HOOKS: f32 = 0.265;
/// Such a hook with one of three prices.
const HOOK: [Prop; 3] = [Prop::PriceHook, Prop::PriceHookTwo, Prop::PriceHookThree];
/// Wires of a grid are so far apart, and so thick.
const MESH: f32 = 0.05;
const WIRE: f32 = 0.0034;

impl Rack<'_> {
    /// The longest rack that fits, so that strips with prices fill it from end to end.
    pub fn fitting(room: f32) -> f32 {
        (room / RAIL + 0.01).floor() * RAIL
    }

    /// How much of the light of the room gets to what stands at the front of a board.
    fn light(&self, y: f32) -> f32 {
        0.70 + 0.28 * (y / self.high).clamp(0.0, 1.0)
    }

    /// How deep one of its boards is. In a mart the upper ones are less deep, so that one sees what stands below them.
    fn deep_at(&self, board: usize) -> f32 {
        if self.stuff.rails && board > 1 { self.deep - 0.07 } else { self.deep }
    }
}

impl Kit<'_> {
    pub(crate) fn rack(&mut self, rack: &Rack<'_>, dice: &Dice) {
        self.solid(vec3(0.0, 0.0, -rack.deep), vec3(rack.long, rack.high, 0.0), true);
        if self.detail >= Detail::Far {
            return;
        }
        let mut kit = self.indoors();
        let (long, stuff) = (rack.long, rack.stuff);
        if !kit.near() {
            return kit.shelves_from_afar([long, rack.deep, rack.high], [stuff.board, stuff.post], dice);
        }
        let fields = (long / FIELD).round().max(1.0) as usize;
        let wide = long / fields as f32;
        let grid = rack.back != Back::Panel;
        kit.behind_boards(long, if grid { &rack.boards[..2] } else { rack.boards }, if grid { rack.boards[1] } else { rack.high }, stuff.back);
        kit.frame_of(rack, fields);
        for field in 0..fields {
            let goods = rack.goods[field * rack.goods.len() / fields];
            let mut own = dice.fork(900 + field as u32);
            let mut kit = kit.at(vec3(wide * field as f32, 0.0, 0.0), 0.0);
            if rack.back == Back::Grid {
                kit.grid([0.0, wide], [rack.boards[1], rack.high], stuff.post);
            }
            let hooked = grid && !goods.hanging().is_empty() && own.chance(HOOKED);
            let boards = if hooked { &rack.boards[..BELOW_HOOKS] } else { rack.boards };
            for (index, &y) in boards.iter().enumerate() {
                let deep = rack.deep_at(index);
                kit.one_board([wide, deep], y, stuff.thick, index + 1 == boards.len(), stuff.board);
                if stuff.rails {
                    kit.prices(wide, vec3(0.0, y, -deep), rack.light(y), &mut own);
                }
                let clear = boards.get(index + 1).map_or(if hooked { 0.26 } else { 0.34 }, |next| next - stuff.thick - y);
                kit.fill([0.02, wide - 0.02], vec3(0.0, y, -deep + 0.016), [deep - 0.03, clear], goods, rack.light(y), &mut dice.fork((100 * index + field) as u32));
            }
            if hooked {
                for row in 0..2 {
                    let y = rack.high - 0.055 - HOOKS * row as f32;
                    kit.hooks([0.03, wide - 0.03], y, goods, rack.light(y), &mut own);
                }
            }
        }
    }

    /// What one sees of a rack from the other side of a street: that it is full and colourful.
    fn shelves_from_afar(&mut self, [long, deep, high]: [f32; 3], [top, side]: [Paint; 2], dice: &Dice) {
        let shift = dice.fork(1).range(0.0, 1.0);
        self.picture(vec2(0.0, -deep), vec2(long, -deep), 0.05, high, [shift, 0.0, shift + long / 2.1, 1.0], Paint::new(look::SHELVES, [255; 3]));
        self.level([0.0, -deep, long, 0.0], high, 0.8, top);
        for (from, to) in [(vec2(0.0, 0.0), vec2(0.0, -deep)), (vec2(long, -deep), vec2(long, 0.0))] {
            self.upright(from, to, 0.0, high, [0.5, 0.8], side);
        }
    }

    /// Boards one above the other, so long and so deep, in front of a panel that is so high. `tops` says how high each of
    /// them is. Below them it is dark at the back, and only the uppermost one sees the lamps.
    pub(crate) fn boards(&mut self, [long, deep, high]: [f32; 3], tops: &[f32], thick: f32, [board, panel]: [Paint; 2]) {
        self.behind_boards(long, tops, high, panel);
        for (index, &y) in tops.iter().enumerate() {
            self.one_board([long, deep], y, thick, index + 1 == tops.len(), board);
        }
    }

    /// The panel behind boards, up to its upper edge.
    fn behind_boards(&mut self, long: f32, tops: &[f32], high: f32, paint: Paint) {
        let mut kit = self.little();
        let mut from = 0.0;
        for &y in tops.iter().filter(|it| **it < high).chain([&high]) {
            kit.upright(vec2(0.0, -0.012), vec2(long, -0.012), from, y, [0.44, if y == high { 0.66 } else { 0.22 }], paint);
            from = y;
        }
    }

    fn one_board(&mut self, [long, deep]: [f32; 2], y: f32, thick: f32, uppermost: bool, paint: Paint) {
        let mut kit = self.little();
        let (low, back) = (y - thick, if uppermost { 0.62 } else { 0.26 });
        let places = |y: f32| [vec3(0.0, y, -deep), vec3(long, y, -deep), vec3(long, y, -0.012), vec3(0.0, y, -0.012)];
        kit.face_shaded(places(y), Vec3::Y, [0.80, 0.80, back, back], paint);
        kit.face_shaded(places(low), Vec3::NEG_Y, [0.46, 0.46, 0.16, 0.16], paint);
        kit.upright(vec2(0.0, -deep), vec2(long, -deep), low, y, [0.78, 0.92], paint);
        for (from, to) in [(vec2(0.0, 0.0), vec2(0.0, -deep)), (vec2(long, -deep), vec2(long, 0.0))] {
            kit.upright(from, to, low, y, [0.6, 0.75], paint);
        }
    }

    /// A grid of white wire in the plane where z is 0.
    fn grid(&mut self, [from, to]: [f32; 2], [low, high]: [f32; 2], paint: Paint) {
        let mut kit = self.little();
        for index in 0..=((to - from) / MESH) as usize {
            let x = from + MESH * index as f32;
            kit.upright(vec2(x - 0.5 * WIRE, 0.0), vec2(x + 0.5 * WIRE, 0.0), low, high, [0.55, 0.88], paint);
        }
        for index in 0..=((high - low) / MESH) as usize {
            let y = low + MESH * index as f32;
            kit.upright(vec2(from, -WIRE), vec2(to, -WIRE), y - 0.5 * WIRE, y + 0.5 * WIRE, [0.55 + 0.33 * (y - low) / (high - low); 2], paint);
        }
    }

    /// The strips with prices along the edge of a board, and now and then a card for what is cheap this week.
    fn prices(&mut self, long: f32, edge: Vec3, light: f32, dice: &mut Dice) {
        let count = (long / RAIL).round().max(1.0) as usize;
        for index in 0..count {
            let (x, open) = (edge.x + long * (index as f32 + 0.5) / count as f32, -0.5 - 0.5 * light);
            self.prop_shaded(dice.pick(&[Prop::PriceRail, Prop::PriceRailTwo]), vec3(x, edge.y - 0.034, edge.z - 0.012), PI, open);
            let (card, shift) = (dice.pick(&[Prop::PromoCard, Prop::SaveCard]), dice.range(-0.2, 0.2));
            if dice.chance(0.13) {
                self.prop_shaded(card, vec3(x + shift, edge.y - 0.093, edge.z - 0.033), PI, open);
            }
        }
    }

    /// Hooks side by side in a grid, with small things behind each other on every one, and its price at its end.
    fn hooks(&mut self, [from, to]: [f32; 2], y: f32, goods: Goods, light: f32, dice: &mut Dice) {
        let mut kit = self.little();
        let mut x = from;
        loop {
            let (ware, count) = (dice.pick(goods.hanging()), dice.below(2) + 2);
            let (size, dye, price) = (ware.size(), dyed(ware, dice), dice.pick(&HOOK));
            let wide = size.x + 0.016;
            for _ in 0..count {
                if x + wide > to {
                    return;
                }
                let middle = x + 0.5 * wide;
                kit.prop_shaded(price, vec3(middle, y, -0.125), PI, -light);
                // One of them is sold out now and then.
                let turn = PI + dice.range(-0.05, 0.05);
                if !dice.chance(0.07) {
                    kit.prop_there(ware, vec3(middle, y + 0.009 - size.y, -0.125), turn, -0.92 * light, dye);
                }
                x += wide;
            }
        }
    }

    /// What carries the boards of a rack: posts and a plinth.
    fn frame_of(&mut self, rack: &Rack<'_>, fields: usize) {
        let (long, deep, high, stuff) = (rack.long, rack.deep, rack.high, rack.stuff);
        let mut kit = self.little();
        for (from, to) in [(vec2(0.0, 0.0), vec2(0.0, -0.05)), (vec2(long, -0.05), vec2(long, 0.0))] {
            kit.upright(from, to, 0.0, high, [0.5, 0.8], stuff.post);
        }
        let foot = rack.boards[0] - stuff.thick;
        kit.upright(vec2(0.0, 0.035 - deep), vec2(long, 0.035 - deep), 0.0, foot, [0.30, 0.42], stuff.post.shaded(0.55));
        for field in 0..=fields {
            let x = long * field as f32 / fields as f32;
            if stuff.rails {
                // Its posts have slots in which the arms of the boards hang.
                kit.block_shaded(vec3(x - 0.018, foot, -0.026), vec3(x + 0.018, high, -0.012), stuff.post, [0.40, 0.62], true);
                let slot = paint([44, 46, 50], 10);
                let mut y = foot + 0.05;
                while y < high - 0.03 {
                    kit.upright(vec2(x - 0.004, -0.0265), vec2(x + 0.004, -0.0265), y, y + 0.022, [0.4; 2], slot);
                    y += 0.05;
                }
            } else {
                // A hair further out than the boards between them.
                let x = (long - 0.018) * field as f32 / fields as f32 - 0.003;
                kit.block_shaded(vec3(x, 0.0, -deep - 0.003), vec3(x + 0.024, high, 0.0), stuff.post, [0.45, 0.82], true);
            }
        }
    }

    /// Goods between two places along a board. `foot` is where its front edge is, `room` how deep it is and how much
    /// there is above it.
    pub(crate) fn fill(&mut self, [from, to]: [f32; 2], foot: Vec3, [deep, clear]: [f32; 2], goods: Goods, light: f32, dice: &mut Dice) {
        const APART: f32 = 0.012;
        let mut fit: Vec<Prop> = goods.wares().iter().filter(|it| it.size().y < clear - 0.012 && it.size().z < deep).copied().collect();
        // Only a few kinds stand on one board, and those that leave no room free would be on all of them otherwise.
        let most = 3 + ((to - from) / 0.6) as usize;
        while fit.len() > most {
            fit.swap_remove(dice.below(fit.len()));
        }
        // Of a few ways to fill it the one that leaves the least room is taken.
        let (mut chosen, mut left): (Vec<Prop>, f32) = (Vec::new(), to - from);
        for _ in 0..8 {
            let (mut some, mut room): (Vec<Prop>, f32) = (Vec::new(), to - from);
            loop {
                let next: Vec<Prop> = fit.iter().filter(|it| it.size().x + APART <= room && (fit.len() == 1 || some.last() != Some(*it))).copied().collect();
                if next.is_empty() {
                    break;
                }
                let ware = dice.pick(&next);
                let wide = ware.size().x + APART;
                for _ in 0..(dice.below(2) + 1).min((room / wide) as usize) {
                    some.push(ware);
                    room -= wide;
                }
            }
            if room < left {
                (chosen, left) = (some, room);
            }
        }
        // What is left over goes between them.
        let gap = (left / chosen.len().max(1) as f32).min(0.10);
        let mut x = from + 0.5 * (left - gap * chosen.len() as f32);
        for ware in chosen {
            let size = ware.size();
            let place = vec3(x + 0.5 * (size.x + APART + gap), foot.y, foot.z + 0.5 * size.z + dice.range(0.0, 0.012));
            let dye = dyed(ware, dice);
            self.little().prop_there(ware, place, PI + dice.range(-0.012, 0.012), light, dye);
            x += size.x + APART + gap;
        }
    }

    /// Baskets of wire one above the other, as they stand at the end of a row of racks, with a panel behind them.
    pub(crate) fn baskets(&mut self, [long, deep, high]: [f32; 3], goods: Goods, dice: &Dice) {
        self.solid(vec3(0.0, 0.0, -deep), vec3(long, high, 0.0), true);
        if self.detail >= Detail::Far {
            return;
        }
        let mut kit = self.indoors();
        let Stuff { board, post, back, .. } = Stuff::STEEL;
        if !kit.near() {
            return kit.shelves_from_afar([long, deep, high], [board, post], dice);
        }
        const APART: f32 = 0.375;
        let tops: Vec<f32> = (0..4).map(|it| 0.12 + APART * it as f32).filter(|it| it + 0.3 < high).collect();
        kit.behind_boards(long, &tops, high, back);
        for x in [0.0, long - 0.02] {
            kit.little().block_shaded(vec3(x, 0.0, -0.032), vec3(x + 0.02, high, -0.012), post, [0.5, 0.85], true);
        }
        for (index, &y) in tops.iter().enumerate() {
            let light = 0.72 + 0.26 * y / high;
            kit.one_board([long, deep], y, 0.012, index + 1 == tops.len(), board);
            kit.at(vec3(0.0, 0.0, -deep), 0.0).grid([0.0, long], [y, y + 0.1], post);
            for x in [0.0, long] {
                kit.at(vec3(x, 0.0, 0.0), PI / 2.0).grid([0.012, deep], [y, y + 0.1], post);
            }
            let mut own = dice.fork(10 + index as u32);
            kit.fill([0.02, long - 0.02], vec3(0.0, y, 0.02 - deep), [deep - 0.04, APART - 0.02], goods, light, &mut own);
            let card = own.pick(&[Prop::PromoCard, Prop::SaveCard]);
            kit.little().prop_shaded(card, vec3(own.range(0.12, long - 0.12), y + 0.02, -deep - 0.006), PI, -light);
        }
    }

    /// What lies on top of a row of racks between low fences of wire: bags in heaps, and tall tins. Its frame begins at
    /// one corner of that, and -z runs across it.
    pub(crate) fn heaps(&mut self, [long, deep]: [f32; 2], dice: &Dice) {
        if !self.near() {
            return;
        }
        const BAGS: [Prop; 5] = [Prop::BagRed, Prop::BagGreen, Prop::BagGold, Prop::BagBlack, Prop::BagBlue];
        let mut kit = self.indoors();
        let wire = Stuff::STEEL.post;
        kit.little().block_shaded(vec3(0.0, -0.02, -deep), vec3(long, 0.0, 0.0), Stuff::STEEL.board, [0.75, 0.9], false);
        for z in [0.0, -deep] {
            kit.at(vec3(0.0, 0.0, z), 0.0).grid([0.0, long], [0.0, 0.1], wire);
        }
        for x in [0.0, long] {
            kit.at(vec3(x, 0.0, 0.0), PI / 2.0).grid([0.0, deep], [0.0, 0.1], wire);
        }
        let fields = (long / FIELD).round().max(1.0) as usize;
        let wide = long / fields as f32;
        for field in 0..fields {
            let (mut dice, mut kit) = (dice.fork(field as u32), kit.at(vec3(wide * field as f32, 0.0, 0.0), 0.0));
            let mut kit = kit.little();
            if dice.chance(0.3) {
                // Both sides see their fronts.
                let ware = dice.pick(&[Prop::ChipsCans, Prop::ChipsCans, Prop::Cereal, Prop::Biscuits]);
                let count = ((wide - 0.06) / (ware.size().x + 0.02)) as usize;
                for (index, side) in (0..count).flat_map(|it| [(it, 0.0), (it, 1.0f32)]) {
                    let x = wide * (index as f32 + 0.5) / count as f32;
                    let z = side.mul_add(2.0 * (0.5 * ware.size().z + 0.03) - deep, -0.5 * ware.size().z - 0.03);
                    let dye = dyed(ware, &mut dice);
                    kit.prop_there(ware, vec3(x, 0.0, z), PI * side, -0.95, dye);
                }
                continue;
            }
            let kinds = [dice.pick(&BAGS), dice.pick(&BAGS)];
            for (layer, [across, along]) in [[5, 3], [4, 2], [2, 1]].into_iter().enumerate() {
                let inset = 0.09 + 0.09 * layer as f32;
                for index in 0..across * along {
                    let (a, b) = ((index % across) as f32 + 0.5, (index / across) as f32 + 0.5);
                    let x = inset + (wide - 2.0 * inset) * a / across as f32 + dice.range(-0.03, 0.03);
                    let z = -inset - (deep - 2.0 * inset) * b / along as f32 + dice.range(-0.03, 0.03);
                    let (first, second, tips) = (dice.range(0.0, TAU), dice.range(0.0, TAU), dice.range(0.05, 0.34));
                    // Those of a kind lie together.
                    let bag = kinds[usize::from(x + dice.range(-0.15, 0.15) > 0.5 * wide)];
                    let light = 0.72 + 0.12 * layer as f32;
                    kit.at(vec3(x, 0.022 + 0.055 * layer as f32, z), first).lies(bag, Vec3::ZERO, second, tips, 1.0, -light);
                }
            }
        }
    }

    /// Fridges with doors of glass, full of drinks, in the frame of a rack. They shine from inside.
    pub(crate) fn fridges(&mut self, long: f32, deep: f32, high: f32, dice: &Dice) {
        self.solid(vec3(0.0, 0.0, -deep), vec3(long, high, 0.0), true);
        if self.detail >= Detail::Far {
            return;
        }
        const FOOT: f32 = 0.17;
        const APART: f32 = 0.285;
        let head = high - 0.09;
        let mut kit = self.indoors();
        let (dark, steel) = (paint([32, 34, 38], 120), paint([198, 201, 203], 150));
        // Its case.
        kit.upright(vec2(0.0, -deep), vec2(long, -deep), head, high, [0.85, 0.9], steel.shaded(0.94));
        kit.upright(vec2(0.0, -deep), vec2(long, -deep), 0.05, FOOT, [0.35, 0.6], dark);
        kit.level([0.0, -deep, long, 0.0], high, 0.7, dark);
        for (from, to) in [(vec2(0.0, 0.0), vec2(0.0, -deep)), (vec2(long, -deep), vec2(long, 0.0))] {
            kit.upright(from, to, 0.05, high, [0.5, 0.85], dark);
        }
        let doors = (long / 0.72).round().max(1.0) as usize;
        let wide = long / doors as f32;
        if !kit.near() {
            let shift = dice.fork(1).range(0.0, 1.0);
            return kit.picture(vec2(0.0, -deep), vec2(long, -deep), FOOT, head, [shift, 0.0, shift + long / 2.1, 1.0], Paint::new(look::SHELVES, [255; 3]));
        }
        // It is white inside, and bright.
        let white = paint([232, 237, 239], 60);
        let (back, front) = (-0.05, 0.055 - deep);
        kit.upright(vec2(0.0, back), vec2(long, back), FOOT, head, [0.62, 0.92], white);
        kit.level([0.0, front, long, back], FOOT, 0.7, white);
        kit.ceiling([0.0, front, long, back], head, 0.85, white);
        kit.upright(vec2(0.02, front), vec2(0.02, back), FOOT, head, [0.6, 0.85], white);
        kit.upright(vec2(long - 0.02, back), vec2(long - 0.02, front), FOOT, head, [0.6, 0.85], white);
        let mut kit = kit.little();
        for (row, y) in (0..6).map(|it| (it, FOOT + 0.02 + APART * it as f32)) {
            kit.block_shaded(vec3(0.02, y - 0.012, front + 0.05), vec3(long - 0.02, y, back), white, [0.6, 0.9], true);
            for door in 0..doors {
                let ends = [door, door + 1].map(|it| wide * it as f32);
                let mut dice = dice.fork((100 * row + door) as u32);
                kit.fill([ends[0] + 0.05, ends[1] - 0.05], vec3(0.0, y, front + 0.06), [deep - 0.2, APART - 0.014], Goods::Drinks, 0.98, &mut dice);
                let (middle, edge) = (0.5 * (ends[0] + ends[1]), front + 0.036);
                kit.prop_shaded(Prop::PriceRailWhite, vec3(middle, y - 0.036, edge), PI, -0.95);
                if dice.chance(0.16) {
                    let card = dice.pick(&[Prop::PromoCard, Prop::PromoCard, Prop::SaveCard]);
                    kit.prop_shaded(card, vec3(middle + dice.range(-0.2, 0.2), y - 0.09, edge - 0.021), PI, -0.95);
                }
            }
        }
        // The grille through which it breathes, and the wheels below it.
        for index in 0..4 {
            let y = 0.065 + 0.024 * index as f32;
            kit.upright(vec2(0.06, -deep - 0.001), vec2(long - 0.06, -deep - 0.001), y, y + 0.010, [0.2; 2], dark.shaded(0.4));
        }
        for wheel in 0..=doors {
            let x = 0.05 + (long - 0.1) * wheel as f32 / doors as f32;
            kit.tube(&[vec3(x - 0.012, 0.028, 0.07 - deep), vec3(x + 0.012, 0.028, 0.07 - deep)], &[0.028], 8, dark.shaded(0.7));
        }
        // The frames of its doors, dark seals inside of them, and long lamps behind each post and at the top.
        let lamp = Paint::new(look::LAMP, [246, 251, 255]).with([1, 0, 0]);
        let glows = Paint::new(look::LAMP, [120, 255, 150]).with([1, 0, 0]);
        for door in 0..doors {
            let (left, right) = (wide * door as f32 + 0.006, wide * (door + 1) as f32 - 0.006);
            for x in [left, right - 0.042] {
                kit.block_shaded(vec3(x, FOOT, -deep - 0.008), vec3(x + 0.042, head, -deep + 0.030), steel, [0.72, 0.9], true);
            }
            for (y, tall) in [(FOOT, 0.055), (head - 0.045, 0.045)] {
                kit.block_shaded(vec3(left, y, -deep - 0.007), vec3(right, y + tall, -deep + 0.029), steel, [0.72, 0.9], true);
            }
            for x in [left + 0.042, right - 0.050] {
                kit.upright(vec2(x, 0.004 - deep), vec2(x + 0.008, 0.004 - deep), FOOT + 0.05, head - 0.04, [0.5; 2], dark);
            }
            kit.upright(vec2(left + 0.054, front + 0.004), vec2(left + 0.054, front + 0.034), FOOT + 0.06, head - 0.06, [1.0; 2], lamp);
            kit.block(vec3(left + 0.07, head - 0.03, front + 0.02), vec3(right - 0.07, head - 0.012, front + 0.045), lamp);
            // Its doors open in pairs, and every pair tells how cold it is.
            let x = if door % 2 == 0 { right - 0.036 } else { left + 0.012 };
            kit.block_shaded(vec3(x, 0.62, -deep - 0.046), vec3(x + 0.024, 1.42, -deep - 0.030), steel.shaded(0.86), [0.8, 0.95], true);
            for y in [0.66, 1.36] {
                kit.block(vec3(x + 0.004, y, -deep - 0.032), vec3(x + 0.020, y + 0.02, -deep), steel);
            }
            if door % 2 == 0 {
                kit.block(vec3(right - 0.11, head + 0.022, -deep - 0.006), vec3(right + 0.11, head + 0.066, -deep), dark);
                kit.upright(vec2(right - 0.02, -deep - 0.007), vec2(right + 0.03, -deep - 0.007), head + 0.034, head + 0.054, [1.0; 2], glows);
            }
            let places = [vec3(left + 0.04, FOOT, -deep), vec3(right - 0.04, FOOT, -deep), vec3(right - 0.04, head, -deep), vec3(left + 0.04, head, -deep)];
            kit.glass(places, Vec3::NEG_Z, 0.9, GLASS);
        }
    }
}

/// Colours of the folded shirts of a shop for everybody.
const SHIRTS: [[u8; 3]; 9] = [[232, 230, 224], [40, 44, 52], [150, 42, 44], [54, 86, 132], [196, 178, 142], [84, 112, 84], [208, 148, 60], [120, 124, 128], [176, 120, 128]];

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;
    use crate::mesh::Mesh;

    fn built(detail: Detail, rack: &Rack<'_>) -> Mesh {
        let mut mesh = Mesh::default();
        Kit::new(&mut mesh, detail, Vec3::ZERO, Vec2::Y).rack(rack, &Dice::new(7));
        mesh
    }

    /// Cards with prices.
    const CARDS: [Prop; 4] = [Prop::PriceRail, Prop::PriceRailTwo, Prop::PromoCard, Prop::SaveCard];

    #[test]
    fn everything_stands_on_a_board_and_below_the_next_one() {
        let boards = [0.14, 0.50, 0.84, 1.16, 1.46, 1.76];
        for goods in [Goods::Snacks, Goods::Kitchen, Goods::Washing, Goods::Drinks, Goods::Smokes, Goods::Medicine, Goods::Tools, Goods::Clothes, Goods::Kiosk] {
            let rack = Rack { long: 3.6, deep: 0.42, boards: &boards, high: 2.1, stuff: Stuff::STEEL, back: Back::Panel, goods: &[goods] };
            let mesh = built(Detail::Near, &rack);
            let wares: Vec<_> = mesh.props.iter().filter(|it| !CARDS.contains(&it.prop) && !HOOK.contains(&it.prop)).collect();
            assert!(wares.len() > 40, "{goods:?} are only {}", wares.len());
            for it in wares {
                let (foot, size) = (it.now.w_axis, it.prop.size());
                let board = boards.iter().rposition(|y| *y <= foot.y + 0.001).expect("it stands on a board");
                assert!((boards[board] - foot.y).abs() < 0.001);
                assert!(boards.get(board + 1).is_none_or(|next| foot.y + size.y < next - 0.028), "{:?} pokes through a board", it.prop);
                // The world counts x the other way round, and what is in front of the rack is where z is below zero.
                assert!((-0.42..0.0).contains(&(foot.z - 0.5 * size.z)) && foot.z + 0.5 * size.z < 0.0, "{:?} at {foot}", it.prop);
            }
        }
    }

    /// Between the goods on the last board and the top of the grid.
    #[test]
    fn small_things_hang_above_the_boards_with_a_hook_for_each() {
        let rack = Rack { long: 7.2, deep: 0.43, boards: &[0.15, 0.47, 0.78, 1.08, 1.36], high: 1.62, stuff: Stuff::STEEL, back: Back::Grid, goods: &[Goods::Washing] };
        let mesh = built(Detail::Near, &rack);
        let hanging = Goods::Washing.hanging();
        let (hung, hooks): (Vec<_>, Vec<_>) = (mesh.props.iter().filter(|it| hanging.contains(&it.prop)).collect(), mesh.props.iter().filter(|it| HOOK.contains(&it.prop)).collect());
        assert!(hung.len() > 20 && hooks.len() >= hung.len(), "{} things on {} hooks", hung.len(), hooks.len());
        for it in hung {
            let foot = it.now.w_axis.y;
            assert!(foot > 0.78 + 0.26 && foot + it.prop.size().y < rack.high, "{:?} hangs at {foot}", it.prop);
        }
    }

    #[test]
    fn a_rack_stops_people_at_every_distance_and_costs_little_from_afar() {
        let rack = Rack { long: 2.4, deep: 0.4, boards: &[0.14, 0.5], high: 1.2, stuff: Stuff::WOOD, back: Back::Panel, goods: &[Goods::Kiosk] };
        for detail in [Detail::Near, Detail::Far] {
            let mut mesh = Mesh::default();
            let stands = Kit::new(&mut mesh, detail, Vec3::ZERO, Vec2::Y).standing(|kit| kit.furnished(|kit| kit.rack(&rack, &Dice::new(3))));
            assert_eq!(stands.len(), 1, "{detail:?}");
        }
        assert!(built(Detail::Middle, &rack).triangles() < 20);
        assert_eq!(built(Detail::Far, &rack).triangles(), 0);
    }
}
