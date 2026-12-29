//! Mini markets, gas stations and restaurants of chains. Each has a room that one walks into behind a front of glass:
//! shops with shelves, fridges and a counter, and restaurants with tables, see diner.rs. What is printed on their signs
//! and hangs on their walls comes from scripts/make-stores.py, and what stands in them from scripts/props.

mod chest;
mod diner;
mod letters;
mod room;
mod station;

use std::f32::consts::PI;

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::BuildingKind;

use crate::Lot;
use crate::dice::Dice;
use crate::forecourt::LIP;
use crate::mesh::{Detail, Kit, Paint, look};
use crate::props::Prop;

pub use diner::restaurant;
use letters::Board;
use room::Shop;
pub(crate) use room::smokes;

/// Pixels along each side of a page of pictures.
const PAGE: f32 = 1024.0;
/// The page of what every shop has: what is behind the counter, cartons, papers and ice cream.
const GOODS: u8 = 44;
/// The floor of a shop lies so much above its yard.
const STEP: f32 = 0.15;

/// What a chain of shops looks like. Its page is laid out as `shop_page` in
/// scripts/banners/stores.py says.
struct Brand {
    board: Board,
    /// The colours of its boards, of the lines along them, and its darkest one.
    main: [u8; 3],
    trim: [u8; 3],
    dark: [u8; 3],
    /// What whoever works there wears.
    shirt: [u8; 3],
    /// Its posters, what sticks to its door, the menu over the counter, and what hangs in the
    /// aisles, as parts of its page in pixels.
    posters: &'static [[f32; 4]],
    door: [f32; 4],
    menu: Option<[f32; 4]>,
    aisles: Option<Aisles>,
}

/// Boards that say what is sold where. Those for shelves are for `SHELVES` in room.rs.
struct Aisles {
    shelves: [[f32; 4]; 3],
    ice: [f32; 4],
    coffee: [f32; 4],
    offers: [f32; 4],
}

const fn plank(index: usize) -> [f32; 4] {
    let (column, row) = ((index % 2) as f32, (index / 2) as f32);
    [512.0 * column, 800.0 + 56.0 * row, 512.0 * column + 512.0, 856.0 + 56.0 * row]
}

const POSTERS: [[f32; 4]; 4] = [[0.0, 160.0, 256.0, 544.0], [256.0, 160.0, 512.0, 544.0], [512.0, 160.0, 768.0, 544.0], [768.0, 160.0, 1024.0, 544.0]];
const AISLES: Aisles = Aisles { shelves: [plank(1), plank(2), plank(3)], ice: plank(5), coffee: plank(6), offers: plank(7) };

const fn chain(sign: &'static str, page: u8, [main, trim, dark]: [[u8; 3]; 3]) -> Brand {
    Brand {
        board: Board { sign, page, row: 0.0 },
        main,
        trim,
        dark,
        shirt: main,
        posters: &POSTERS,
        door: [256.0, 544.0, 512.0, 800.0],
        menu: Some([512.0, 544.0, 1024.0, 800.0]),
        aisles: Some(AISLES),
    }
}

/// A gecko in teal and yellow.
const CICAK: Brand = chain("cicak", 41, [[0, 128, 122], [255, 205, 40], [0, 74, 78]]);
/// A lamp that burns all night, in plum and yellow.
const NYALA: Brand = chain("nyala", 42, [[170, 16, 92], [255, 200, 44], [92, 6, 58]]);
/// The shop at the gas stations of Suluh, the torch.
const KIOSK: Brand = Brand {
    board: Board { sign: "kiosk", page: 43, row: 160.0 },
    main: [38, 41, 46],
    trim: [255, 150, 16],
    dark: [26, 28, 32],
    shirt: [214, 78, 16],
    posters: &[[512.0, 320.0, 768.0, 704.0], [768.0, 320.0, 1024.0, 704.0]],
    door: [512.0, 832.0, 768.0, 1024.0],
    menu: None,
    aisles: None,
};

impl Brand {
    fn printed(&self) -> Paint {
        Paint::new(look::SIGN, [255; 3]).with([self.board.page, 0, 0])
    }

    /// In a room, where only what has a lamp behind it shines by itself.
    fn hung(&self) -> Paint {
        self.printed().with([self.board.page, 1, 0])
    }

    fn lit(&self) -> Paint {
        self.printed().with([self.board.page, 2, 0])
    }
}

const WHITE: Paint = Paint::new(look::PAINT, [212, 210, 202]).aged(0.05).with([70, 0, 0]);
const FRAME: Paint = Paint::new(look::PAINT, [38, 40, 44]).aged(0.05).with([120, 0, 0]);
const STEEL: Paint = Paint::new(look::PAINT, [176, 180, 184]).aged(0.15).with([150, 0, 0]);
const LINES: Paint = Paint::new(look::PAINT, [226, 224, 214]).aged(0.75).with([20, 0, 0]);
/// Clear glass, a little green as thick panes are.
pub(crate) const GLASS: Paint = Paint::new(look::JOINERY, [226, 238, 233]).aged(0.0);

/// Something from the page of goods. What is lit has a lamp behind it.
fn goods(lit: bool) -> Paint {
    Paint::new(look::SIGN, [255; 3]).with([GOODS, if lit { 2 } else { 1 }, 0])
}

/// A smooth colour, new and with some gloss.
const fn enamel(colour: [u8; 3], gloss: u8) -> Paint {
    Paint::new(look::PAINT, colour).aged(0.08).with([gloss, 0, 0])
}

/// A part of a page in pixels as a part of the picture, a little inside of its edges so that
/// nothing beside it shows.
fn part([left, top, right, bottom]: [f32; 4]) -> [f32; 4] {
    [left + 1.0, top + 1.0, right - 1.0, bottom - 1.0].map(|it| it / PAGE)
}

impl Kit<'_> {
    /// Paint on the ground, from one place to another.
    fn stripe(&mut self, from: Vec2, to: Vec2, wide: f32, paint: Paint) {
        // It is thin, but one sees from far away that there is something.
        if self.detail > Detail::Middle {
            return;
        }
        let aside = (to - from).normalize_or(Vec2::X).perp() * 0.5 * wide;
        let places = [from - aside, to - aside, to + aside, from + aside];
        self.little().face(places.map(|it| vec3(it.x, 0.012, it.y)), Vec3::Y, 0.95, paint);
    }

    /// A box on two posts at the street, with the emblem of the shop on both sides.
    fn totem(&mut self, foot: Vec3, tall: f32, wide: f32, brand: &Brand, emblem: [f32; 4]) {
        let (low, half, deep) = (foot.y + tall - wide, 0.5 * wide, 0.14);
        if !self.sees(wide) {
            return;
        }
        for x in [-0.55 * half, 0.55 * half] {
            self.block(foot + vec3(x - 0.06, -0.2, -0.06), foot + vec3(x + 0.06, tall - wide, 0.06), STEEL);
        }
        let rim = enamel(brand.dark, 110);
        self.block_shaded(vec3(foot.x - half - 0.05, low - 0.05, foot.z - deep), vec3(foot.x + half + 0.05, low + wide + 0.05, foot.z + deep), rim, [0.8, 1.0], true);
        for side in [-1.0, 1.0] {
            let z = foot.z + side * (deep + 0.012);
            let ends = [vec2(foot.x + side * half, z), vec2(foot.x - side * half, z)];
            self.picture(ends[0], ends[1], low, low + wide, part(emblem), brand.printed());
        }
        self.solid(foot + vec3(-0.6 * half, 0.0, -0.1), foot + vec3(0.6 * half, tall - wide, 0.1), false);
    }
}

/// The way up from the street, and the yard behind it. Returns where it is level.
pub(crate) fn yard(kit: &mut Kit<'_>, lot: &Lot, floor: Paint) -> f32 {
    let half = 0.5 * lot.width;
    // Cars drive up here, so Play needs the slope as well.
    let [left, right] = [-half, half].map(|x| lot.rise(x));
    let level = left.abs().max(right.abs()).mul_add(4.0, 0.6).clamp(0.8, 3.0);
    kit.way_in(-half + 0.6, half - 0.6);
    let (ends, concrete) = ([vec3(-half, left, -LIP), vec3(half, right, -LIP)], Paint::new(look::CONCRETE, [124, 122, 117]).with([3, 0, 0]));
    kit.lip(ends, concrete);
    kit.face([ends[0], ends[1], vec3(half, 0.0, level), vec3(-half, 0.0, level)], Vec3::Y, 0.95, concrete);
    kit.level([-half, level, half, lot.depth], 0.0, 0.95, floor);
    if kit.sees(1.0) {
        // Where the land falls away on the sides and behind.
        let (below, wall) = (lot.low - lot.level - 0.7, Paint::new(look::PLASTER, [150, 146, 138]).aged(0.7));
        let around = [vec2(half, level), vec2(half, lot.depth), vec2(-half, lot.depth), vec2(-half, level)];
        for pair in around.windows(2) {
            kit.upright(pair[0], pair[1], below, 0.0, [0.7, 0.9], wall);
        }
    }
    level
}

pub fn mini_mart(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed).fork(71);
    if lot.kind == BuildingKind::GasStation {
        station::station(kit, lot, &dice);
        return;
    }
    let brand = if dice.fork(1).chance(0.5) { &CICAK } else { &NYALA };
    let level = yard(kit, lot, Paint::new(look::PAVERS, [122, 119, 113]).aged(0.5));
    let front = (lot.depth - 13.5).clamp(5.0, 9.5);
    let shop = Shop {
        brand,
        half: (0.5 * lot.width - 0.45).min(7.6),
        deep: (lot.depth - front - 0.4).min(13.0),
        dice,
    };
    shop.build(&mut kit.at(vec3(0.0, STEP, front), 0.0));
    outside(&mut kit.at(vec3(0.0, STEP, front), 0.0), &shop);
    parking(kit, lot, level, front, &shop);
    let sign = vec3(0.5 * lot.width - 1.0, 0.0, level.max(1.2));
    kit.totem(sign, 5.6, 1.5, brand, [0.0, 544.0, 256.0, 800.0]);
    if front - sign.z > 7.0 && shop.dice.fork(41).chance(0.5) {
        kitchen(&mut kit.at(sign + vec3(-0.7, 0.0, 1.7), 0.0));
    }
}

/// What stands on the way in front of a mini market, with its back to the glass.
fn outside(kit: &mut Kit<'_>, shop: &Shop<'_>) {
    let mut dice = shop.dice.fork(40);
    let mut stand = |prop: Prop, x: f32| {
        let z = -0.12 - 0.5 * prop.size().z;
        kit.prop_shaded(prop, vec3(x, 0.0, z), PI, 0.7);
    };
    let end = shop.half - 0.45;
    let gas = Prop::GasBottles.size().x;
    stand(Prop::GasBottles, 0.5 * gas - end);
    stand(Prop::WaterGallons, gas + 0.2 + 0.5 * Prop::WaterGallons.size().x - end);
    stand(Prop::LitterBin, 1.45);
    stand(Prop::CashMachine, end - 0.5 * Prop::CashMachine.size().x);
    if dice.chance(0.7) {
        stand(Prop::Bench, end - 1.2 - 0.5 * Prop::Bench.size().x);
    }
}

/// Somebody sells noodles from a cart in the yard, as nearly everywhere.
fn kitchen(kit: &mut Kit<'_>) {
    kit.prop(Prop::FoodCart, Vec3::ZERO, PI);
    for (x, z, turn) in [(-1.75, 0.15, 0.4), (-2.75, -0.25, -0.5)] {
        kit.prop(Prop::PlasticChair, vec3(x, 0.0, z), PI + turn);
    }
}

/// Bays for cars on the left, and narrow ones for scooters on the right.
fn parking(kit: &mut Kit<'_>, lot: &Lot, level: f32, front: f32, shop: &Shop<'_>) {
    let (near, far) = (level + 0.5, front - Shop::WALK - 0.35);
    if far - near < 2.0 {
        return;
    }
    let edge = -0.5 * lot.width + 0.5;
    let bays = ((-1.4 - edge) / 2.5).floor().max(1.0) as usize;
    for bay in 0..=bays {
        let x = edge + 2.5 * bay as f32;
        kit.stripe(vec2(x, near), vec2(x, far), 0.1, LINES);
        if bay < bays && kit.sees(0.15) {
            let stop = Paint::new(look::CONCRETE, [150, 146, 136]).aged(0.5);
            kit.little().block(vec3(x + 0.45, 0.0, far - 0.55), vec3(x + 2.05, 0.11, far - 0.4), stop);
        }
    }
    let (from, to) = (1.6, shop.half - 0.6);
    let bays = ((to - from) / 0.85).floor() as usize;
    let long = (far - near).min(2.1);
    for bay in 0..=bays {
        let x = from + 0.85 * bay as f32;
        kit.stripe(vec2(x, far - long), vec2(x, far), 0.08, LINES);
        if bay < bays {
            kit.bay(vec3(x + 0.42, 0.0, far - 0.5 * long));
        }
    }
}

#[cfg(test)]
mod tests {
    use studio_core::Id;

    use super::*;
    use crate::mesh::Mesh;
    use crate::{Manner, build};

    /// Widths and depths of lots, as the island has them.
    const SIZES: [[f32; 2]; 5] = [[14.1, 21.0], [14.3, 24.9], [15.6, 28.7], [17.0, 23.1], [17.9, 24.0]];

    fn built(kind: BuildingKind, [width, depth]: [f32; 2], detail: Detail) -> Mesh {
        let lot = Lot {
            owner: Id::default(),
            kind,
            seed: (width * 10.0) as u32,
            front: Vec2::ZERO,
            into: Vec2::Y,
            width,
            depth,
            level: 0.0,
            low: -0.4,
            street: 0.0,
            tilt: 0.0,
            uphill: Vec2::Y,
            manner: Manner { tradition: 0.5, floors: 1.0, urban: 0.5, mess: 0.5, signs: 1.0 },
            inner: false,
            in_park: false,
            verge: 1.0,
            hand: 0,
        };
        let mut mesh = Mesh::default();
        build(&mut mesh, detail, &lot);
        mesh
    }

    fn every_shop(check: impl Fn(&str, BuildingKind, [f32; 2])) {
        for kind in [BuildingKind::MiniMart, BuildingKind::GasStation] {
            for size in SIZES {
                check(&format!("{kind:?} of {size:?}"), kind, size);
            }
        }
    }

    /// What stands on the floor and on the counter. Goods on a rack may touch each other, and bags lie in heaps.
    #[test]
    fn nothing_in_a_shop_stands_in_something_else() {
        every_shop(|name, kind, size| {
            let props = built(kind, size, Detail::Near).props;
            let around = props.iter().map(|it| {
                let ends = [it.prop.shape().low, it.prop.shape().high].map(|at| it.now.transform_point3(at));
                (it.prop, ends[0].min(ends[1]), ends[0].max(ends[1]))
            });
            let around: Vec<_> = around.collect();
            assert!(around.len() > 200, "{name} is empty");
            for (prop, low, high) in around.iter().filter(|it| !it.0.shape().firm.is_empty()) {
                for (other, from, to) in around.iter().filter(|it| (it.0, it.1) != (*prop, *low)) {
                    let shared = (high.min(*to) - low.max(*from)).min_element();
                    assert!(shared < 0.03, "{name}: {prop:?} at {low} stands {shared} m deep in {other:?} at {from}");
                }
            }
        });
    }

    /// Whoever comes from the street gets to the counter, to all shelves and to every fridge.
    #[test]
    fn one_can_walk_to_everything_in_a_shop() {
        const CELL: f32 = 0.1;
        const BODY: f32 = 0.28;
        every_shop(|name, kind, size| {
            let [across, along] = size.map(|it| (it / CELL) as usize);
            let place = |x: usize, z: usize| vec2(x as f32 * CELL - 0.5 * size[0], z as f32 * CELL);
            let mut free = vec![true; across * along];
            let solid = built(kind, size, Detail::Far);
            for firm in solid.firm {
                let low = firm.places.into_iter().fold(Vec3::MAX, Vec3::min) - vec3(BODY, 0.0, BODY);
                let high = firm.places.into_iter().fold(Vec3::MIN, Vec3::max) + vec3(BODY, 0.0, BODY);
                // One steps onto what is low, and walks below what is high up.
                if high.y < STEP + 0.3 || low.y > STEP + 1.8 {
                    continue;
                }
                for (index, free) in free.iter_mut().enumerate() {
                    let at = place(index % across, index / across);
                    *free &= !(low.x < at.x && at.x < high.x && low.z < at.y && at.y < high.z);
                }
            }
            let mut reached = vec![false; across * along];
            let mut next = vec![2 * across + across / 2];
            while let Some(index) = next.pop() {
                if !free[index] || std::mem::replace(&mut reached[index], true) {
                    continue;
                }
                let (x, z) = (index % across, index / across);
                next.extend([(x > 0).then(|| index - 1), (x + 1 < across).then_some(index + 1)].into_iter().flatten());
                next.extend([(z > 0).then(|| index - across), (z + 1 < along).then_some(index + across)].into_iter().flatten());
            }
            let gets_to = |at: Vec3| {
                let (x, z) = (((at.x + 0.5 * size[0]) / CELL) as usize, (at.z / CELL) as usize);
                reached.get(z * across + x).copied().unwrap_or(false)
            };
            let plan = || reached.chunks(across).map(|row| row.iter().map(|it| if *it { '.' } else { '#' }).chain(['\n']).collect::<String>()).collect::<String>();
            // Only those who work there get to what is behind the counter, and bags lie in heaps on top of the racks.
            for it in built(kind, size, Detail::Near).props.into_iter().filter(|it| it.prop != Prop::Cigarettes && it.now.w_axis.y < STEP + 1.6) {
                // Somebody reaches for it from there, some of it over the edge of a rack or from half a step beside it.
                let before = |step: usize| {
                    let out = it.prop.shape().high.z + BODY + 0.15 + CELL * (step / 3) as f32;
                    it.now.transform_point3(vec3([0.0, 0.25, -0.25][step % 3], 0.0, out))
                };
                assert!((0..18).any(|step| gets_to(before(step))), "{name}: nobody gets to {:?} at {}\n{}", it.prop, before(0), plan());
            }
            assert_eq!(solid.facts.customers.len(), 3);
            for (place, _) in solid.facts.customers {
                assert!(gets_to(place), "{name}: a customer stands in something at {place}");
            }
        });
    }
}
