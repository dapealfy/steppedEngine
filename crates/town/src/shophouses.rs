//! Shops at a street with homes or offices above them. Some rows were built in one go, most of
//! them house by house, and here and there a firm has a whole building to itself. No two of them have
//! the same width, height, face, roof and signs.

use std::f32::consts::FRAC_PI_2;

use glam::{Vec3, vec2, vec3};

use crate::carving::Masonry;
use crate::dice::Dice;
use crate::facade::{Dress, Face, Front, painted, panels, upper};
use crate::forecourt::Forecourt;
use crate::home::garden_beside;
use crate::layout::Lot;
use crate::leaf::{Door, Make};
use crate::mesh::{Detail, Kit, Paint, look};
use crate::parts::{Fill, Opening, Rail, Shade, Wall};
use crate::roof::{Crown, Roof, Under};
use crate::shop::{FOOD, GOODS, SERVICES, name_of, next_of};
use crate::store::GLASS;
use crate::style::Style;
use crate::trade::{Room, Trade};

/// How high the floors of the shops lie, and how high the boards above them are.
const FLOOR: f32 = 0.1;
const BOARD: f32 = 0.95;
/// Firms that have a building of their own, by the numbers of their signs.
const FIRMS: [usize; 20] = [21, 27, 20, 26, 6, 2, 19, 28, 22, 23, 79, 77, 105, 98, 80, 103, 102, 68, 88, 74];
/// The pharmacy has its name above its doors, and the clinic has it large on its upper front.
const PHARMACY: usize = 2;
const CLINIC: usize = 20;
/// Whoever wants to rent a shop reads that on its board.
const FOR_RENT: usize = 47;

/// One building of a row.
struct House<'a> {
    dice: Dice,
    style: Style,
    dress: Dress,
    x: [f32; 2],
    z: [f32; 2],
    units: usize,
    floors: usize,
    ground: f32,
    upper: f32,
    /// A few millimetres that differ from house to house in a row. What neighbours have in the same
    /// place is set apart by them, so that their faces do not lie in each other.
    own: f32,
    /// The number of the sign of whoever has all of it.
    firm: Option<usize>,
    /// Whether nothing is built against its sides.
    free: bool,
    lot: &'a Lot,
}

/// Lays out what lies between the street and the building: a yard for so large a `share` of all owners,
/// or as many steps as it takes from the pavement up to the doors. Returns where the building begins.
fn approach(kit: &mut Kit<'_>, lot: &Lot, dice: &Dice, share: f32) -> (Option<Forecourt>, f32) {
    let half = 0.5 * lot.width;
    let court = Forecourt::choose(dice, lot, share, 9.0);
    // They begin where the street is lowest. Further up it covers some of them.
    let drop = lot.rise(half).min(lot.rise(-half));
    let steps = ((-drop + 0.08) / 0.17).round().max(1.0);
    let z0 = court.as_ref().map_or(0.35 + 0.28 * (steps - 1.0), Forecourt::front);
    kit.yard_behind(lot, z0, Paint::new(look::CONCRETE, [141, 137, 129]).aged(0.6));
    if let Some(court) = &court {
        court.build(kit, lot);
        return (Some(*court), z0);
    }
    kit.way_in(-half, half);
    let paint = Paint::new(look::FLOOR, dice.fork(34).pick(&[[150, 144, 133], [164, 160, 152], [140, 96, 80], [112, 112, 110]])).aged(0.4);
    let rise = (0.08 - drop) / steps;
    for step in 0..steps as usize {
        // Those that are too small to be seen from far away are still in the way of nobody.
        if step + 1 < steps as usize && !kit.sees(0.4) {
            continue;
        }
        let front = -0.15 + 0.28 * step as f32;
        kit.block(vec3(-half, lot.low - lot.level - 0.5, front), vec3(half, drop + rise * (step + 1) as f32, z0), paint);
    }
    // The uppermost one reaches up to the floors, inside of the walls between the shops.
    kit.level([0.05 - half, z0, half - 0.05, z0 + 0.5], drop + rise * steps, 0.8, paint);
    (None, z0)
}

/// The sign of a firm at the street before its yard.
fn tower(kit: &mut Kit<'_>, lot: &Lot, court: &Forecourt, name: usize, tall: [f32; 2], colour: [u8; 3], dice: &mut Dice) {
    let side = dice.sign();
    let size = [dice.range(1.6, 2.3), dice.range(tall[0], tall[1])];
    let turn = if dice.chance(0.7) { FRAC_PI_2 } else { 0.0 };
    let (out, z) = if turn > 0.0 { (0.45, 0.5 + 0.5 * size[0]) } else { (0.5 * size[0] + 0.3, 0.5) };
    kit.sign_tower(court.on(side * (0.5 * lot.width - out), z), turn, size, name_of(name), colour);
}

/// The face of a firm's building: one that has room for its name, if that is where it belongs.
fn fitting(firm: usize, face: Face) -> Face {
    if firm == CLINIC && !face.is_skin() { Face::Panels } else { face }
}

/// A building that a bank, a clinic, an office or a hotel has to itself. It stands free between two
/// strips of its land, and most of them have a yard for the cars of those who come.
pub fn of_a_firm(kit: &mut Kit<'_>, lot: &Lot, firms: &[usize], faces: &[Face]) {
    let dice = Dice::new(lot.seed).fork(80);
    let mut plan = dice.fork(2);
    let (half, depth) = (0.5 * lot.width, lot.depth);
    let (court, z0) = approach(kit, lot, &dice, 0.88);
    let gap = plan.range(0.7, 1.5);
    let x = [-half + gap, half - gap * plan.range(0.6, 1.0)];
    let firm = firms[crate::signs::dealt(lot.hand, firms.len())];
    let face = fitting(firm, faces[crate::signs::dealt(lot.hand, faces.len())]);
    let style = Style::new(&dice, &lot.manner, face == Face::Carved);
    let most = lot.manner.floors.round().clamp(2.0, 4.0) as usize;
    let house = House {
        dress: Dress::new(face, &dice, &style),
        style,
        x,
        z: [z0, z0 + plan.range(10.0, 14.0).min(depth - z0 - 1.4)],
        units: ((x[1] - x[0]) / 4.4).round().max(2.0) as usize,
        floors: (most - usize::from(most > 2 && plan.chance(0.35))).max(2),
        ground: plan.range(3.6, 4.6),
        upper: plan.range(3.0, 3.5),
        own: 0.0,
        firm: Some(firm),
        free: true,
        lot,
        dice,
    };
    house.build(kit);
    let masonry = Masonry { body: house.dress.wall, trim: house.dress.trim, foot: house.dress.trim };
    for (from, to) in [(vec2(half - 0.1, z0), vec2(half - 0.1, depth - 0.1)), (vec2(half - 0.1, depth - 0.1), vec2(-half + 0.1, depth - 0.1)), (vec2(-half + 0.1, depth - 0.1), vec2(-half + 0.1, z0))] {
        kit.compound_wall(from, to, 1.9, &masonry, false);
    }
    if let Some(court) = &court {
        tower(kit, lot, court, house.name(0), [4.4, 7.0], house.dress.accent.colour, &mut dice.fork(33));
    }
    garden_beside(kit, &mut dice.fork(8), [-half + 0.8, house.z[1] + 1.0, half - 0.8, depth - 0.8], [house.x[0], house.z[0], house.x[1], house.z[1]], 4);
}

/// Shops side by side, each with its own colours, and homes above them.
pub fn shophouses(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    let mut plan = dice.fork(2);
    let (half, depth) = (0.5 * lot.width, lot.depth);
    let manner = &lot.manner;
    let units = (lot.width / 4.6).round().max(1.0) as usize;
    let wide = lot.width / units as f32;
    let (court, z0) = approach(kit, lot, &dice, 0.34 + 0.2 * manner.urban);
    let deepest = plan.range(9.0, 13.5).min(depth - z0 - 0.8);

    // A firm with a building of its own, a row that was built in one go, or house by house.
    let kind = plan.unit();
    let firm = lot.width > 9.0 && kind < 0.10 + 0.22 * manner.urban.max(manner.signs * 0.6);
    let row = !firm && kind > 0.76;
    let mut houses = Vec::new();
    let mut left = 0;
    while left < units {
        let own = dice.fork(100 + left as u32);
        let mut size = own.fork(1);
        let count = if firm || row { units } else { size.weigh(&[(1, 4.0), (2, 3.0), (3, 1.2)]) }.min(units - left);
        let x0 = -half + left as f32 * wide;
        let x = [x0, x0 + count as f32 * wide];
        // Signs and faces are dealt along the street, one every four metres.
        let place = lot.hand + (0.25 * (0.5 * (x[0] + x[1]) + half)) as u32;
        let mut face = Face::dealt(place, manner);
        let owner = firm.then(|| FIRMS[crate::signs::dealt(place, FIRMS.len())]);
        if let Some(owner) = owner {
            if matches!(face, Face::Plain | Face::Gallery | Face::Carved | Face::Screen) {
                face = size.pick(&[Face::Slats, Face::Panels, Face::Battens, Face::Slabs, Face::Glass, Face::Classic]);
            }
            face = fitting(owner, face);
        }
        let style = Style::new(&own, manner, face == Face::Carved || own.fork(2).chance(0.4 * manner.tradition));
        let most = manner.floors.round().clamp(2.0, 4.0) as usize;
        let floors = 2 + usize::from(most > 2 && size.chance(0.5)) + usize::from(most > 3 && size.chance(0.28));
        let low = !firm && !row && size.chance(0.10 + 0.15 * (1.0 - manner.urban));
        // Some stand back a little, or were built higher than those beside them.
        let back = if firm || row { 0.0 } else { size.pick(&[0.0, 0.0, 0.0, 0.14, 0.26, 0.42]) };
        houses.push(House {
            dress: Dress::new(face, &own, &style),
            style,
            x,
            z: [z0 + back, z0 + deepest - if firm || row { 0.0 } else { size.range(0.0, 1.6) }],
            units: count,
            floors: if low { 1 } else { floors },
            ground: size.range(3.25, if firm { 4.3 } else { 3.9 }),
            upper: size.range(2.9, 3.5),
            own: 0.004 * (1.0 + (left % 5) as f32),
            firm: owner,
            free: false,
            lot,
            dice: own,
        });
        left += count;
    }
    for house in &houses {
        house.build(kit);
    }

    if let Some(court) = &court {
        if firm && court.takes_cars() {
            tower(kit, lot, court, houses[0].name(0), [4.2, 6.4], houses[0].dress.accent.colour, &mut dice.fork(33));
        }
    } else {
        if !lot.inner {
            kit.keep_off(lot, &mut dice.fork(32));
            let mut cart = dice.fork(31);
            if cart.chance(0.22) {
                let sign = cart.pick(&[16, 34, 17, 33]);
                let x = cart.range(-half + 1.2, half - 1.2);
                kit.food_cart(vec3(x, lot.rise(x), -0.75), 0.0, sign, &mut cart);
            }
        }
    }
    behind(kit, lot, &houses, &mut dice.fork(7));
}

/// The yard behind the shops, with sheds and kitchens under sheets of iron.
fn behind(kit: &mut Kit<'_>, lot: &Lot, houses: &[House<'_>], dice: &mut Dice) {
    let (half, depth) = (0.5 * lot.width, lot.depth);
    let z = houses.iter().map(|it| it.z[1]).fold(0.0, f32::max);
    let shared = &houses[0].style;
    if depth - z <= 1.6 {
        return;
    }
    kit.compound_wall(vec2(half - 0.1, houses[houses.len() - 1].z[1]), vec2(half - 0.1, depth - 0.1), 2.0, &shared.masonry, false);
    kit.compound_wall(vec2(half - 0.1, depth - 0.1), vec2(-half + 0.1, depth - 0.1), 2.0, &shared.masonry, false);
    kit.compound_wall(vec2(-half + 0.1, depth - 0.1), vec2(-half + 0.1, houses[0].z[1]), 2.0, &shared.masonry, false);
    for house in houses {
        if !dice.chance(0.62) {
            continue;
        }
        let [x0, x1] = house.x;
        let z = house.z[1];
        let reach = dice.range(2.0, 4.5).min(depth - z - 0.5);
        let iron = Style::iron(dice);
        let wall = Paint::new(look::PLASTER, [178, 172, 160]).aged(0.85);
        let door = Opening::new(0.5 * (x1 - x0), 0.9, 0.0, 2.0, Fill::Door(house.style.door));
        kit.walls([x0 + 0.15, z, x1 - 0.15, z + reach], [0.0, 2.3], wall, Shade { ground: Some(0.0), eaves: Some(2.4) }, [&[], &[], &[door], &[]]);
        kit.sheet([vec3(x0, 2.9, z), vec3(x1, 2.9, z)], [vec3(x0, 2.3, z + reach + 0.4), vec3(x1, 2.3, z + reach + 0.4)], iron, iron.shaded(0.7));
    }
    let units = houses.iter().map(|it| it.units).sum::<usize>();
    garden_beside(kit, dice, [-half + 0.8, (z + 2.0).min(depth - 1.0), half - 0.8, depth - 0.8], [-half, 0.0, half, z], units / 2);
}

/// What a shop looks like from the pavement.
#[derive(Clone, Copy, PartialEq)]
enum Shop {
    Shut,
    /// Without a wall to the street.
    Open,
    /// Behind glass from pier to pier, with a door in it.
    Glass,
}

/// Where a firm has written its name. It is on its building once, and nowhere else but on the sign at
/// the street.
#[derive(Clone, Copy, PartialEq)]
enum Name {
    AboveTheDoors,
    /// Large, on the skin of the floors above, which nothing interrupts there.
    OnTheSkin,
    OnTheRoof,
}

impl House<'_> {
    fn where_named(&self) -> Name {
        let mut dice = self.dice.fork(243);
        let (skin, roof) = (dice.chance(0.62), dice.chance(0.5));
        if self.floors < 2 || self.firm == Some(PHARMACY) {
            Name::AboveTheDoors
        } else if self.dress.face.is_skin() && (skin || self.firm == Some(CLINIC)) {
            Name::OnTheSkin
        } else if self.free && roof && self.dress.face != Face::Classic && !self.hipped() {
            Name::OnTheRoof
        } else {
            Name::AboveTheDoors
        }
    }

    /// Whether it has a roof of tiles instead of a flat one.
    fn hipped(&self) -> bool {
        let share = match self.dress.face {
            Face::Carved => 0.6,
            Face::Plain | Face::Gallery => 0.34,
            Face::Classic => 0.25,
            _ => 0.0,
        };
        self.dice.fork(60).chance(share)
    }

    fn wide(&self) -> f32 {
        (self.x[1] - self.x[0]) / self.units as f32
    }

    fn top(&self) -> f32 {
        FLOOR + self.ground + self.upper * (self.floors - 1) as f32
    }

    fn unit(&self, unit: usize) -> [f32; 2] {
        [self.x[0] + unit as f32 * self.wide(), self.x[0] + (unit + 1) as f32 * self.wide()]
    }

    /// The number of the sign of one of its shops.
    fn name(&self, unit: usize) -> usize {
        if let Some(firm) = self.firm {
            return firm;
        }
        let kinds: &[usize] = match self.dice.fork(230 + unit as u32).below(3) {
            0 => &FOOD,
            1 => &GOODS,
            _ => &SERVICES,
        };
        let [a, b] = self.unit(unit);
        next_of(kinds, self.lot.hand + (0.25 * (0.5 * (a + b) + 0.5 * self.lot.width)) as u32)
    }

    fn build(&self, kit: &mut Kit<'_>) {
        if self.firm.is_some() {
            self.hall(kit);
        } else {
            for unit in 0..self.units {
                self.shop(kit, unit);
            }
            self.piers(kit);
        }
        let front = Front {
            x: self.x,
            z: self.z[0],
            base: FLOOR + self.ground,
            high: self.upper,
            floors: self.floors - 1,
            units: self.units,
            named: self.firm.is_some() && self.where_named() == Name::OnTheSkin,
        };
        upper(kit, &front, &self.dress, &self.dice.fork(5));
        self.sides(kit);
        self.roof(kit);
        self.letters(kit);
        for unit in 0..self.units {
            kit.hook(vec3(self.x[0] + (unit as f32 + 0.85) * self.wide(), FLOOR + self.ground + 0.35, self.z[0] - 0.1));
        }
    }

    /// What a tube or a bulb below the ceiling of a shop sheds on its goods, and on the
    /// pavement in front of it. Most of them close in the evening, and a few never do.
    fn light(&self, kit: &mut Kit<'_>, unit: usize, kind: Shop, high: f32) {
        // Behind glass, less of it gets out.
        let bright = match kind {
            Shop::Shut => return,
            Shop::Open => 6.0,
            Shop::Glass => 5.0,
        };
        let [a, b] = self.unit(unit);
        kit.shop_light(vec3(0.5 * (a + b), high - 0.3, self.z[0] + 1.1), bright, 8.5, &self.dice.fork(400 + unit as u32));
    }

    /// One shop between two piers, with whatever its owner has put on its front.
    fn shop(&self, kit: &mut Kit<'_>, unit: usize) {
        let mut shop = self.dice.fork(200 + unit as u32);
        let ([a, b], z0) = (self.unit(unit), self.z[0]);
        let clear = [a + 0.18, b - 0.18];
        let span = clear[1] - clear[0];
        let head = FLOOR + self.ground - BOARD;
        let name = self.name(unit);
        let trade = Trade::named(name);
        let kind = match shop.weigh(&[(Shop::Shut, 2.2), (Shop::Open, 3.8), (Shop::Glass, 3.8)]) {
            _ if name == FOR_RENT => Shop::Shut,
            // Scooters are not repaired behind glass.
            Shop::Glass if trade == Trade::Workshop => Shop::Open,
            Shop::Open if !trade.is_airy() => Shop::Glass,
            other => other,
        };
        let shutter = Paint::new(look::SHUTTER, shop.pick(&[[126, 134, 138], [70, 104, 140], [92, 122, 98], [150, 142, 124], [138, 60, 50], [180, 178, 170], [196, 150, 52], [66, 70, 76]])).aged(shop.range(0.1, 0.9));
        let shade = Shade { ground: Some(FLOOR), eaves: Some(head + 0.5) };
        let front = Wall { from: vec2(clear[0], z0 + 0.12), to: vec2(clear[1], z0 + 0.12), low: FLOOR, high: head, paint: self.dress.wall, shade, thick: 0.05 };
        let high = head - FLOOR;
        let room = Room { half: 0.5 * span, deep: trade.deep().min(self.z[1] - z0 - 1.2), high };
        let inside = |kit: &mut Kit<'_>| kit.at(vec3(0.5 * (clear[0] + clear[1]), FLOOR, z0 + 0.17), 0.0).trade(trade, room, &self.dice.fork(260 + unit as u32));
        self.light(kit, unit, kind, head);
        match kind {
            Shop::Shut => kit.wall(&front, &[Opening::new(0.5 * span, span, 0.0, high, Fill::Shutter(shutter, 0.0))]),
            // One walks into the others. Who is in there has to be known from afar as well.
            Shop::Open => {
                inside(kit);
                // Some only pull their shutter up as far as one needs to get in.
                let edge = if shop.chance(0.25) { FLOOR + 2.1 } else { head - 0.35 };
                if kit.detail == Detail::Distant {
                    kit.wall(&front, &[Opening::new(0.5 * span, span, 0.0, high, Fill::Open)]);
                } else if kit.sees(0.3) {
                    kit.block_shaded(vec3(clear[0], head - 0.35, z0 + 0.1), vec3(clear[1], head, z0 + 0.4), shutter, [0.5, 0.6], true);
                    kit.picture(front.from, front.to, edge, head, [0.0, 0.0, span, head - edge], shutter);
                }
            }
            Shop::Glass => {
                inside(kit);
                kit.shop_window(clear, z0 + 0.14, [FLOOR, head], self.dress.frame, shop.fork(66).chance(0.5));
            }
        }
        self.sign(kit, unit, [a, b], head, &mut shop.fork(70));
        let mut extras = shop.fork(71);
        match extras.below(10) {
            0..=3 => {
                kit.awning(a + 0.05, b - 0.05, z0, head - 0.03, extras.range(1.0, 1.7), &mut extras.fork(62));
            }
            // A slab of steel that hangs on two rods.
            4 | 5 if kit.sees(0.5) => {
                let steel = painted(extras.pick(&[[52, 54, 58], [214, 214, 210], [104, 74, 52]]), 90);
                let (reach, y) = (extras.range(0.9, 1.3), head - 0.12);
                kit.block_shaded(vec3(a + 0.08, y, z0 - reach), vec3(b - 0.08, y + 0.1, z0), steel, [0.7, 1.0], true);
                // They go up beside the board, not across its letters.
                for x in [a + 0.13, b - 0.13] {
                    kit.little().beam(vec3(x, y + 0.08, z0 - 0.85 * reach), vec3(x, head + BOARD - 0.05, z0), 0.025, 0.025, steel);
                }
            }
            _ => {}
        }
        let mut morning = shop.fork(72);
        if morning.chance(0.6) {
            let x = morning.range(clear[0] + 0.25, clear[1] - 0.25);
            kit.canang(vec3(x, 0.084, z0 - 0.17), 1 + usize::from(morning.chance(0.4)), &morning);
        }
        if kind == Shop::Open && matches!(trade, Trade::Daily | Trade::Food | Trade::Tools) {
            // What does not fit inside stands on the pavement, beside the way in.
            kit.goods([0.5 * (clear[0] + clear[1]) + 0.2, z0 - 0.3, clear[1] - 0.2, z0 - 0.02], 0.08, 2, &mut shop.fork(63));
        }
    }

    /// The name of a shop above its front: a printed board, a box over its whole width, or letters
    /// on a board in its own colour.
    fn sign(&self, kit: &mut Kit<'_>, unit: usize, [a, b]: [f32; 2], head: f32, dice: &mut Dice) {
        let (z, middle, span) = (self.z[0] + 0.02, 0.5 * (a + b), b - a - 0.36);
        let name = self.name(unit);
        let kind = dice.weigh(&[(0, 2.6), (1, 1.6), (2, 2.4), (3, 0.5)]);
        let back = if kind == 2 {
            painted(dice.pick(&[[190, 30, 36], [26, 84, 160], [236, 132, 28], [18, 124, 82], [244, 190, 40], [42, 42, 46], [236, 235, 230], [92, 62, 44], [22, 146, 166], [118, 28, 70]]), 90)
        } else {
            self.dress.wall.shaded(0.94)
        };
        kit.upright(vec2(a, z), vec2(b, z), head, head + BOARD, [0.75, 0.9], back);
        let y = head + 0.5 * BOARD;
        match kind {
            0 => kit.sign(vec3(middle, y, z - 0.012), (span * dice.range(0.72, 1.0)).min((BOARD - 0.1) * 4.0), name, false),
            1 => {
                // It stands out over the pavement, on a frame.
                let size = (span * 1.04).min(BOARD * 4.4);
                kit.sign(vec3(middle, y + 0.08, z - 0.22), size, name, false);
                if kit.sees(0.3) {
                    let frame = painted([70, 72, 76], 70);
                    kit.block_shaded(vec3(middle - 0.5 * size, y + 0.08 - 0.11 * size, z - 0.21), vec3(middle + 0.5 * size, y + 0.08 + 0.11 * size, z), frame, [0.6, 0.9], true);
                }
            }
            2 => {
                let light = back.colour.iter().map(|it| u32::from(*it)).sum::<u32>() > 430;
                let ink = painted(if light { dice.pick(&[[170, 26, 30], [20, 60, 130], [40, 40, 44]]) } else { [246, 244, 238] }, 110);
                let round = dice.chance(0.5);
                let shift = if round { 0.36 } else { 0.0 };
                if round {
                    kit.emblem(vec3(a + 0.62, y, z), 0.31, name_of(name), [ink, back]);
                }
                kit.lettered(name_of(name), [0.52, span - 0.5 - 2.0 * shift], vec3(middle + shift, y, z), ink);
            }
            _ => {}
        }
    }

    /// The ground floor of a firm that has the whole building: glass from end to end, a porch
    /// before its doors, and its name above them in letters as tall as an arm.
    fn hall(&self, kit: &mut Kit<'_>) {
        let mut dice = self.dice.fork(240);
        let ([x0, x1], z0) = (self.x, self.z[0]);
        let long = x1 - x0;
        let head = FLOOR + self.ground - BOARD;
        let dress = &self.dress;
        let name = self.firm.unwrap_or_default();
        for unit in 0..self.units {
            self.light(kit, unit, Shop::Glass, head);
        }
        let edge = 0.42;
        let (a, b) = (x0 + edge, x1 - edge);
        // Its walls stand a little inside of the piers beside the glass.
        let room = Room { half: 0.5 * (b - a) - 0.01, deep: 6.0f32.min(self.z[1] - z0 - 1.2), high: head - FLOOR };
        kit.at(vec3(0.5 * (a + b), FLOOR, z0 + 0.29), 0.0).trade(Trade::named(name), room, &dice.fork(61));
        kit.shop_window([a, b], z0 + 0.26, [FLOOR, head], dress.frame, false);
        // Piers of stone or panels at both ends, and between the bays of a long front.
        let clad = if dice.chance(0.5) { panels(dress.trim.colour, [0.8, 0.6], dress.age) } else { Paint::new(look::STONE, dice.pick(&[[96, 96, 98], [178, 173, 163], [204, 194, 174]])).aged(0.2) };
        for (from, to) in [(x0 + 0.004, a), (b, x1 - 0.004)] {
            kit.block_shaded(vec3(from, 0.0, z0 - 0.02), vec3(to, head, z0 + 0.3), clad, [0.7, 0.85], false);
        }
        let door = 0.5 * (a + b) + room.door();
        if long > 11.0 {
            let bays = (long / 5.5).round() as usize;
            // None of them stands before the door.
            for x in (1..bays).map(|bay| x0 + long * bay as f32 / bays as f32).filter(|x| (x - door).abs() > 1.2) {
                let (low, high) = (vec3(x - 0.18, FLOOR, z0), vec3(x + 0.18, head, z0 + 0.255));
                kit.solid(low, high, true);
                if kit.sees(0.35) {
                    kit.block_shaded(low, high, clad, [0.7, 0.85], false);
                }
            }
        }
        // The band with its name.
        let bold = dice.chance(0.6);
        let band = if bold { dress.accent } else { painted([238, 237, 233], 90) };
        let out = 0.34;
        kit.block_shaded(vec3(x0 + 0.007, head, z0 - out), vec3(x1 - 0.007, head + BOARD + 0.12, z0 + 0.3), band, [0.75, 1.0], true);
        let light = band.colour.iter().map(|it| u32::from(*it)).sum::<u32>() > 430;
        let ink = if light && bold { painted([40, 40, 44], 110) } else if light { dress.accent } else { painted([246, 245, 240], 110) };
        if self.where_named() == Name::AboveTheDoors {
            let (y, z, middle) = (head + 0.5 * BOARD + 0.06, z0 - out, 0.5 * (x0 + x1));
            let width = (long - 3.0).min(9.0);
            kit.emblem(vec3(middle - 0.5 * width - 0.15, y, z), 0.4, name_of(name), [ink, band]);
            kit.lettered(name_of(name), [0.62, width - 1.0], vec3(middle + 0.45, y, z), ink);
        } else if kit.sees(0.2) {
            // Its name is elsewhere: only two stripes in the colour of its letters.
            for y in [head + 0.16, head + BOARD - 0.08] {
                kit.little().upright(vec2(x0 + 0.004, z0 - out - 0.004), vec2(x1 - 0.004, z0 - out - 0.004), y, y + 0.05, [0.9; 2], ink);
            }
        }
        // A porch before the door.
        if dice.chance(0.6) {
            let half = dice.range(1.5, 2.2);
            let middle = door.clamp(x0 + half, x1 - half);
            let roof = painted(dress.accent.colour, 90);
            for foot in [-1.0, 1.0].map(|side| vec3(middle + side * (half - 0.09), 0.05, z0 - 1.09)) {
                kit.firm_post(foot, [0.18, head - 0.29]);
                if kit.sees(0.6) {
                    kit.block_shaded(foot - vec3(0.09, 0.0, 0.09), foot + vec3(0.09, head - 0.29, 0.09), roof, [0.8, 0.7], false);
                }
            }
            if kit.sees(0.6) {
                kit.block_shaded(vec3(middle - half, head - 0.24, z0 - 1.2), vec3(middle + half, head - 0.02, z0 + 0.2), roof, [0.7, 1.0], true);
            }
        }
    }

    fn piers(&self, kit: &mut Kit<'_>) {
        let mut dice = self.dice.fork(241);
        let trim = self.dress.trim;
        let body = if self.dress.face == Face::Carved {
            self.style.masonry
        } else {
            // Many are clad with tiles, which one can wash.
            let clad = dice.weigh(&[(trim, 3.0), (Paint::new(look::FLOOR, dice.fork(1).pick(&[[204, 198, 186], [150, 80, 64], [90, 116, 128], [66, 66, 70], [206, 176, 120]])).aged(0.3), 2.4)]);
            Masonry { body: clad, trim: clad, foot: clad }
        };
        for pier in 0..=self.units {
            // The last ones stand a hair inside of the walls at the sides. Those of two neighbours touch, and
            // their mouldings reach into each other: so each house has them at a depth and a height of its own.
            let x = (self.x[0] + pier as f32 * self.wide()).clamp(self.x[0] + 0.172, self.x[1] - 0.172);
            let foot = vec3(x, FLOOR + self.own, self.z[0] + 0.16 - self.own);
            if self.dress.face == Face::Carved {
                kit.at(foot, 0.0).pillar(Vec3::ZERO, vec2(0.17, 0.16), self.ground - BOARD, &body, 0.0);
            } else {
                let half = vec3(0.17, 0.0, 0.16);
                kit.block_shaded(foot - half, foot + half + Vec3::Y * (self.ground - BOARD), body.body, [0.7, 0.8], false);
            }
        }
    }

    /// The sides and the back are plain: plaster with stains from the rain, or the bare bricks that
    /// nobody has plastered yet, because a neighbour might build there one day. Those at the ends of a
    /// row can be seen from far away: some have windows, others the name of the shop at that end.
    fn sides(&self, kit: &mut Kit<'_>) {
        let ([x0, x1], [z0, z1], top) = (self.x, self.z, self.top());
        let old = (self.dress.age + 0.3).min(1.0);
        let mut finish = self.dice.fork(43);
        let bare = !self.free && finish.chance(0.38);
        let plain = if bare {
            let bricks = finish.pick(&[(look::BRICK, [168, 98, 74]), (look::BRICK, [150, 150, 146]), (look::BARE, [178, 170, 158])]);
            Paint::new(bricks.0, bricks.1).aged(0.55)
        } else {
            Paint::new(if old > 0.8 { look::PEELED } else { look::WASHED }, self.dress.wall.colour).aged(old)
        };
        let wide = self.wide();
        let level = |floor: usize| FLOOR + self.ground + self.upper * (floor - 1) as f32;
        let window = |at: f32, wide: f32, sill: f32| Opening::new(at, wide, sill, 1.15, Fill::Window { frame: self.dress.frame, panes: [2, 1] });
        let rows: Vec<Opening> = (1..self.floors)
            .flat_map(|floor| (0..self.units).map(move |unit| (floor, unit)))
            .map(|(floor, unit)| window((unit as f32 + 0.5) * wide, 0.9, level(floor) + 0.95))
            .collect();
        let shade = Shade { ground: Some(FLOOR), eaves: None };
        kit.wall(&Wall { from: vec2(x1, z1), to: vec2(x0, z1), low: 0.0, high: top, paint: plain, shade, thick: 0.1 }, &rows);
        let end = 0.5 * self.lot.width - 0.1;
        let deep = z1 - z0;
        for (side, from, to) in [(1.0, vec2(x1, z0), vec2(x1, z1)), (-1.0, vec2(x0, z1), vec2(x0, z0))] {
            let wall = Wall { from, to, low: -0.3, high: top, paint: plain, shade, thick: 0.1 };
            let outer = self.free || if side > 0.0 { x1 > end } else { x0 < -end };
            let mut some = self.dice.fork(if side > 0.0 { 41 } else { 42 });
            let mut windows = Vec::new();
            let kind = some.below(5);
            if self.free || outer && kind < 3 {
                let count = if self.free { (deep / 2.9).round() as usize } else { 2 + some.below(2) };
                let size = if self.free { 1.5 } else { 0.9 };
                for floor in 1..self.floors {
                    windows.extend((0..count).map(|one| window(deep * (one as f32 + 0.5) / count as f32, size, 0.3 + level(floor) + 0.95)));
                }
            }
            kit.wall(&wall, &windows);
            let x = if side > 0.0 { x1 } else { x0 };
            if bare && outer {
                if !kit.sees(0.5) {
                    continue;
                }
                // The columns and the edges of the floors are cast in concrete, with bricks between them.
                let cast = Paint::new(look::CONCRETE, [160, 157, 150]).aged(0.5);
                let block = |kit: &mut Kit<'_>, z: [f32; 2], y: [f32; 2]| {
                    let (a, b) = (x - 0.02, x + 0.02);
                    kit.block_shaded(vec3(a, y[0], z[0]), vec3(b, y[1], z[1]), cast, [0.8, 0.95], true);
                };
                for floor in 1..self.floors {
                    block(kit, [z0 + 0.02, z1 - 0.02], [level(floor) - 0.16, level(floor) + 0.12]);
                }
                let columns = (deep / 3.6).round().max(1.0) as usize;
                for column in 0..=columns {
                    let z = (z0 + deep * column as f32 / columns as f32).clamp(z0 + 0.18, z1 - 0.18);
                    block(kit, [z - 0.14, z + 0.14], [-0.2, top - 0.02]);
                }
            } else if outer && !self.free && kind >= 3 && self.floors > 1 && kit.sees(1.2) {
                let sign = self.name(if side > 0.0 { self.units - 1 } else { 0 });
                let size = (deep * some.range(0.6, 0.85)).min(8.0);
                let y = FLOOR + self.ground + 0.5 * (top - FLOOR - self.ground) - 0.1;
                kit.at(vec3(x, y, 0.5 * (z0 + z1)), -side * FRAC_PI_2).sign(Vec3::ZERO, size, sign, false);
            }
        }
    }

    /// A hipped roof with its ornaments, a sheet of iron, or a flat roof behind a wall of any shape,
    /// where the tanks stand and the washing dries.
    fn roof(&self, kit: &mut Kit<'_>) {
        let mut plan = self.dice.fork(6);
        let ([x0, x1], [z0, z1], top) = (self.x, self.z, self.top());
        let dress = &self.dress;
        let ornate = dress.face == Face::Carved;
        if self.hipped() {
            let walls = vec2(0.5 * (x1 - x0), 0.5 * (z1 - z0));
            // The eaves of neighbours reach into each other, so no two lie at the same height or reach as far out.
            let half = walls + vec2(0.35, 0.7 + self.own);
            kit.hip(&Roof {
                middle: vec2(0.5 * (x0 + x1), 0.5 * (z0 + z1)),
                half,
                eaves: top + 1.5 * self.own - 0.006,
                rise: half.min_element() * plan.range(0.5, 0.7),
                cover: self.style.roof,
                thick: 0.06,
                under: Under::Soffit(walls, self.style.soffit),
                board: self.style.board,
                ridge: self.style.ridge,
                crown: ornate.then_some(Crown { paint: self.style.crown, finial: 0.7, horns: 0.55 }),
            });
            return;
        }
        let modern = matches!(dress.face, Face::Panels | Face::Slats | Face::Battens | Face::Slabs | Face::Glass);
        let high = if modern { plan.range(0.7, 1.4) } else { plan.range(0.45, 1.05) };
        let wall = if modern { dress.trim } else { dress.wall };
        let floor = Paint::new(look::CONCRETE, [150, 146, 138]).aged(0.8);
        kit.flat([x0, z0, x1, z1], top, high, floor, wall);
        let middle = 0.5 * (x0 + x1);
        let long = x1 - x0;
        match dress.face {
            Face::Carved => {
                for pier in 0..=self.units {
                    let x = (x0 + pier as f32 * self.wide()).clamp(x0 + 0.2, x1 - 0.2);
                    kit.pillar(vec3(x, top, z0 + 0.1), vec2(0.18, 0.16), high + 0.15, &self.style.masonry, 0.6);
                }
                if kit.sees(1.2) {
                    kit.at(vec3(middle, top + high, z0 + 0.1), 0.0).steeple(Vec3::ZERO, vec2(0.85, 0.16), 1.1, &self.style.masonry);
                }
            }
            Face::Classic => {
                if kit.sees(0.3) {
                    kit.railing(vec3(x0 + 0.15, top + high, z0 + 0.06), vec3(x1 - 0.15, top + high, z0 + 0.06), 0.6, dress.trim, Rail::Balusters);
                }
                if plan.chance(0.55) && kit.sees(0.8) {
                    // A gable above the middle, with the year it was built on it.
                    let half = (0.26 * long).min(2.2);
                    let (foot, peak) = (top + high - 0.1, top + high + 0.6 + 0.42 * half);
                    let (a, b) = (vec3(middle - half, foot, z0 - 0.06), vec3(middle + half, foot, z0 - 0.06));
                    let shoulder = Vec3::Y * 0.7;
                    let outline = [a, b, b + shoulder, vec3(middle, peak, z0 - 0.06), a + shoulder];
                    kit.fan(&outline, Vec3::NEG_Z, 1.0, dress.trim);
                    kit.fan(&outline.map(|it| it + Vec3::Z * 0.215), Vec3::Z, 0.9, dress.trim);
                    let year = (1968 + plan.below(48)).to_string();
                    kit.lettered(&year, [0.42, 1.3 * half], vec3(middle, foot + 0.62, z0 - 0.06), dress.accent);
                }
            }
            Face::Plain | Face::Gallery | Face::Screen => match plan.below(4) {
                // A wall that rises in steps towards its middle.
                0 if kit.sees(0.6) => {
                    for (share, more) in [(0.62, 0.35), (0.34, 0.75)] {
                        let half = 0.5 * share * long;
                        kit.block_shaded(vec3(middle - half, top + high - 0.02, z0 - 0.004), vec3(middle + half, top + high + more, z0 + 0.13), dress.wall, [0.95, 1.0], false);
                    }
                }
                // A roof of iron over the terrace where the washing hangs.
                1 | 2 => {
                    let iron = Style::iron(&mut plan);
                    let steel = painted([110, 112, 114], 60);
                    let (a, b) = (x0 + 0.25, x1 - 0.25);
                    let (front, back) = (z0 + plan.range(0.6, 3.0), z1 - 0.4);
                    let (low, up) = (top + 2.35, top + 2.35 + plan.range(0.35, 0.8));
                    kit.sheet([vec3(a, up, back), vec3(b, up, back)], [vec3(a, low, front), vec3(b, low, front)], iron, iron.shaded(0.6));
                    if kit.sees(0.2) {
                        for x in [a + 0.1, middle, b - 0.1] {
                            for (z, y) in [(front + 0.3, low), (back - 0.1, up)] {
                                kit.little().beam(vec3(x, top, z), vec3(x, y, z), 0.06, 0.06, steel);
                            }
                        }
                    }
                }
                // A slab that hangs over the front.
                _ => kit.block_shaded(vec3(x0 + 0.004, top - 0.02, z0 - 0.62), vec3(x1 - 0.004, top + 0.1, z0 + 0.1), dress.trim, [0.7, 1.0], true),
            },
            _ => {
                // The skin reaches up over the edge of the roof.
                kit.block_shaded(vec3(x0 + 0.001, top - 0.04, z0 - 0.04), vec3(x1 - 0.001, top + high + 0.06, z0 + 0.14), if plan.chance(0.6) { dress.trim } else { dress.accent }, [0.9, 1.0], false);
            }
        }
        self.rooftop(kit, top);
    }

    /// Tanks, dishes and the house over the stairs.
    fn rooftop(&self, kit: &mut Kit<'_>, top: f32) {
        let mut dice = self.dice.fork(9);
        let ([x0, x1], [_, z1]) = (self.x, self.z);
        if x1 - x0 > 7.0 && dice.chance(0.5) {
            let x = x0 + (x1 - x0) * dice.range(0.2, 0.8);
            let size = vec3(1.4, 2.3, 1.7);
            let wall = self.dress.wall.aged((self.dress.age + 0.3).min(1.0));
            let (low, high) = (vec3(x - size.x, top, z1 - 0.3 - 2.0 * size.z), vec3(x + size.x, top + size.y, z1 - 0.3));
            kit.block_shaded(low, high, wall, [0.8, 1.0], false);
            kit.block_shaded(vec3(low.x - 0.15, top + size.y, low.z - 0.15), vec3(high.x + 0.15, top + size.y + 0.1, high.z + 0.15), self.dress.trim, [0.9, 1.0], true);
            kit.water_tank(vec3(x, top + size.y + 0.1, z1 - 0.3 - size.z), &mut dice);
        }
        for unit in 0..self.units {
            let mut dice = dice.fork(unit as u32);
            let x = x0 + (unit as f32 + dice.range(0.35, 0.65)) * self.wide();
            if dice.chance(0.5) {
                let stand = dice.range(0.2, 1.4);
                let foot = vec3(x, top, z1 - dice.range(1.2, 3.0));
                if kit.sees(1.0) {
                    kit.post(foot, vec3(0.9, stand, 0.9), Paint::new(look::BRICK, [150, 84, 62]).aged(0.7));
                }
                kit.water_tank(foot + Vec3::Y * stand, &mut dice);
            }
            if dice.chance(0.3) {
                kit.dish(vec3(x + dice.range(-0.8, 0.8), top, self.z[0] + dice.range(1.0, 3.0)), dice.range(0.35, 0.8), dice.range(-0.6, 0.6));
            }
        }
    }

    /// The name of a firm high up on its front, or on the edge of its roof.
    fn letters(&self, kit: &mut Kit<'_>) {
        let Some(firm) = self.firm else { return };
        let mut dice = self.dice.fork(244);
        let ([x0, x1], z0) = (self.x, self.z[0]);
        let (long, middle, name) = (x1 - x0, 0.5 * (x0 + x1), name_of(firm));
        match self.where_named() {
            Name::AboveTheDoors => {}
            Name::OnTheRoof => {
                // They stand on a frame of steel.
                let y = self.top() + 1.35;
                let size = dice.range(1.0, 1.5);
                let ink = if dice.chance(0.6) { self.dress.accent } else { painted([244, 243, 238], 110) };
                kit.lettered(name, [size, 0.8 * long], vec3(middle, y + 0.35 * size, z0 + 0.1), ink);
                if kit.sees(0.2) {
                    let steel = painted([96, 98, 102], 70);
                    let half = (0.4 * long).min(0.36 * size * name.len() as f32);
                    let mut kit = kit.little();
                    kit.beam(vec3(middle - half, y + 0.02, z0 + 0.14), vec3(middle + half, y + 0.02, z0 + 0.14), 0.05, 0.05, steel);
                    for x in [-0.9 * half, -0.3 * half, 0.3 * half, 0.9 * half] {
                        kit.beam(vec3(middle + x, self.top(), z0 + 0.14), vec3(middle + x, y + 0.5 * size, z0 + 0.14), 0.05, 0.05, steel);
                        kit.beam(vec3(middle + x, self.top(), z0 + 1.0), vec3(middle + x, y + 0.4 * size, z0 + 0.14), 0.04, 0.04, steel);
                    }
                }
            }
            Name::OnTheSkin => {
                let high = self.upper * (self.floors - 1) as f32;
                let radius = (0.2 * high).clamp(0.45, 1.1);
                let size = (0.17 * high).clamp(0.6, 1.0);
                let y = FLOOR + self.ground + 0.64 * high;
                let ground = if self.dress.letters.colour[0] > 128 { self.dress.accent } else { painted([244, 243, 238], 110) };
                kit.emblem(vec3(middle, y, z0 - 0.1), radius, name, [ground, self.dress.letters]);
                kit.lettered(name, [size, 0.72 * long], vec3(middle, y - radius - 0.85 * size, z0 - 0.08), self.dress.letters);
            }
        }
    }
}

impl Kit<'_> {
    /// Glass from the floor to the board of a shop, in frames of metal. One sees what is behind it, and walks in through
    /// a door in one of its bays: see [`Room::panes`]. Every detail needs it, since every one has that door.
    pub(crate) fn shop_window(&mut self, [a, b]: [f32; 2], z: f32, [low, high]: [f32; 2], frame: Paint, sill: bool) {
        let long = b - a;
        let (panes, wide, door) = Room::panes(long);
        // Something stands along the wall on the left of a small shop, so its door hangs on the right and is no wider than
        // it has to be. In the middle of a wide one there are two leaves.
        let two = door > 0 && wide > 1.25;
        let to = a + (door + 1) as f32 * wide;
        let from = if two { to - wide } else { to - wide.min(0.95) };
        let metal = painted(frame.colour, 90);
        let foot = if sill { low + 0.42 } else { low };
        let head = low + (high - low).min(2.4).max(0.82 * (high - low));
        let (leaf, free, tall) = (Door::new(Make::Framed, metal), to - from - 0.06, head - 0.03 - low);
        if two {
            self.hang_two(vec3(0.5 * (from + to), low, z), 0.5 * free, tall, leaf, 0.0);
        } else {
            self.hang(vec3(to - 0.03, low, z), -1.0, [free, tall], leaf, 0.0);
        }
        let beside: Vec<[f32; 2]> = [[a, from], [to, b]].into_iter().filter(|it| it[1] - it[0] > 0.1).collect();
        for &[from, to] in &beside {
            self.solid(vec3(from, low, z - 0.05), vec3(to, high, z + 0.05), true);
        }
        if self.detail >= Detail::Far {
            // It is small, since people run into all that is not, and one gets through the door.
            let shade = Shade { ground: Some(low), eaves: None };
            let front = Wall { from: vec2(a, z), to: vec2(b, z), low, high, paint: metal, shade, thick: 0.05 };
            let glass = Fill::GlassDoor { frame, panes: panes.min(20) as u8 };
            return self.little().wall(&front, &[Opening::new(0.5 * long, long, 0.0, high - low, glass)]);
        }
        for &[from, to] in &beside {
            if sill {
                // A low wall with tiles below the windows.
                self.block_shaded(vec3(from, low, z - 0.05), vec3(to, foot, z + 0.05), Paint::new(look::FLOOR, [196, 192, 182]).aged(0.3), [0.7, 0.8], false);
            }
            self.pane(vec2(from, z), vec2(to, z), foot, high, 0.7, GLASS);
        }
        self.pane(vec2(from, z), vec2(to, z), head, high, 0.7, GLASS);
        let mut kit = self.little();
        for x in (0..=panes).map(|bar| (a + wide * bar as f32).clamp(a + 0.03, b - 0.03)).chain((from > to - wide + 0.01).then_some(from)) {
            kit.block_shaded(vec3(x - 0.03, low, z - 0.03), vec3(x + 0.03, high, z + 0.03), metal, [0.7, 0.8], false);
        }
        for y in [head, high - 0.04] {
            kit.block_shaded(vec3(a, y - 0.03, z - 0.028), vec3(b, y + 0.03, z + 0.028), metal, [0.7, 0.9], true);
        }
        for &[from, to] in &beside {
            kit.block_shaded(vec3(from, foot, z - 0.028), vec3(to, foot + 0.06, z + 0.028), metal, [0.7, 0.9], true);
        }
    }

    /// A dish that looks for a satellite, on a short pole.
    pub(crate) fn dish(&mut self, foot: Vec3, radius: f32, turn: f32) {
        if !self.sees(2.0 * radius) {
            return;
        }
        let steel = painted([120, 122, 124], 60);
        let sides = self.sides(16);
        let mut kit = self.at(foot, turn);
        let mut kit = kit.little();
        kit.tube(&[Vec3::ZERO, Vec3::Y * (0.5 + radius)], &[0.03], 5, steel);
        let middle = vec3(0.0, 0.55 + radius, -0.1);
        // It leans back by a third of the way up.
        let (up, out) = (vec3(0.0, 0.8, 0.6), vec3(0.0, 0.6, -0.8));
        let rim: Vec<Vec3> = (0..sides)
            .map(|it| it as f32 / sides as f32 * std::f32::consts::TAU)
            .map(|angle| middle + (Vec3::X * angle.cos() + up * angle.sin()) * radius + out * 0.22 * radius)
            .collect();
        let paint = painted([198, 198, 194], 60);
        for (index, &from) in rim.iter().enumerate() {
            let to = rim[(index + 1) % rim.len()];
            kit.tri([middle, from, to], out, 0.9, paint);
            kit.tri([middle, from, to], -out, 0.7, paint.shaded(0.8));
        }
        kit.tube(&[middle, middle + out * 0.9 * radius], &[0.012], 4, steel);
    }
}
