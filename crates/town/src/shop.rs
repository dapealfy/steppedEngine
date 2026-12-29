//! Buildings for business: guesthouses and offices, and the signs, goods and awnings of all shops.

use std::f32::consts::PI;

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use crate::dice::Dice;
use crate::facade::Face;
use crate::home::garden;
use crate::layout::Lot;
use crate::mesh::{Kit, Paint, look};
use crate::parts::{Fill, Opening, Rail, Shade, Wall};
use crate::props::Prop;
use crate::roof::{Crown, Roof, Under};
use crate::shophouses;
use crate::style::Style;

/// How many wide signs there are, 16 on a page. They match scripts/make-signs.py.
pub const WIDE_SIGNS: usize = 112;

/// Signs that suit different kinds of business, by their number.
pub(crate) const FOOD: [usize; 31] = [
    0, 12, 16, 17, 18, 32, 33, 34, 39, 41, 45, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67,
];
pub(crate) const GOODS: [usize; 32] = [
    1, 6, 19, 22, 23, 26, 27, 13, 35, 37, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89,
];
pub(crate) const SERVICES: [usize; 39] = [
    2, 3, 4, 5, 7, 8, 14, 24, 25, 28, 29, 30, 31, 36, 40, 42, 47, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 100, 101, 102, 103, 104,
    105, 106, 107, 108, 109, 110, 111,
];

/// Those of firms that have a building to themselves, and of small hotels.
const OFFICES: [usize; 14] = [21, 25, 20, 105, 99, 2, 100, 103, 29, 24, 98, 101, 36, 94];
const HOTELS: [usize; 5] = [44, 9, 38, 10, 104];

/// What is written on each of them.
const NAMES: [&str; WIDE_SIGNS] = [
    "WARUNG BU MADE", "TOKO SEMBAKO JAYA", "APOTEK SEHAT", "LAUNDRY KILOAN", "BENGKEL PUTRA", "SALON AYU", "TOKO BANGUNAN SARI", "FOTO COPY & ATK",
    "PULSA & DATA", "NYOMAN HOMESTAY", "NIRWANA SPA", "SURF SCHOOL", "KOPI KETUT", "WAYAN ART SHOP", "BIKE RENTAL", "MINI MART 24",
    "BAKSO PAK DE", "SATE LILIT MEN GEDE", "BABI GULING PAN BUDI", "TOKO EMAS NIRWANA", "KLINIK UMUM", "BANK NUSA", "TOKO KAIN SARI", "SILVER JEWELLERY",
    "TOUR & TRAVEL", "MONEY CHANGER", "ABADI ELEKTRONIK", "MEBEL JATI INDAH", "OPTIK TERANG", "DENTAL CLINIC", "BARBER SHOP", "PENJAHIT KOMANG",
    "TOKO ROTI MANIS", "ES KELAPA MUDA", "NASI JINGGO", "PET SHOP SATWA", "SERVICE KOMPUTER", "BUNGA & CANANG", "VILLA KAMBOJA", "OMBAK CAFE",
    "YOGA STUDIO", "SAWAH ORGANIC CAFE", "TATTOO STUDIO", "DIVE CENTER", "HOTEL PURI INDAH", "PADI RESTAURANT", "BALE BANJAR", "DIKONTRAKKAN",
    "AYAM GEPREK PAK JOS", "SOTO AYAM BU SRI", "MARTABAK TELOR", "NASI GORENG GILA", "IKAN BAKAR SEGARA", "RUJAK MACANRAJA", "LALAPAN MBAK YUNI", "SIOMAY BANG OJAK",
    "DAPUR KETUT", "ROTI BAKAR 88", "JUS BUAH SEGAR", "KOPI TUBRUK", "GELATO PANTAI", "BURGER LOKAL", "VEGAN KITCHEN", "SUSHI SAWAH",
    "TACO TERRACE", "BREAKFAST CLUB", "RAMEN DEWI", "BBQ RIBS", "TOKO BAJU LARIS", "SEPATU KAKI SERIBU", "BUTIK MELATI", "SURF WEAR",
    "TOPI & KACAMATA", "TOKO MAINAN CERIA", "TOKO BUKU ILMU", "JAM ABADI", "BOUTIQUE LUNA", "LINEN & LIVING", "KERAMIK TANAH", "RATTAN HOUSE",
    "BATIK NUSANTARA", "TOKO PANCING", "ALAT MUSIK NADA", "TOKO PLASTIK", "AGEN TELUR", "BERAS ORGANIK", "TOKO BESI KUAT", "LISTRIK TERANG",
    "GROSIR KOSMETIK", "MINUMAN DINGIN", "TAMBAL BAN 24 JAM", "CUCI MOTOR KINCLONG", "SERVIS AC DINGIN", "REPARASI HP", "LES PRIVAT PINTAR", "TK CERIA",
    "RUMAH YOGA", "PIJAT URUT", "KLINIK GIGI SENYUM", "NOTARIS & PPAT", "KANTOR HUKUM", "STUDIO FOTO KLIK", "PERCETAKAN WARNA", "EKSPEDISI KILAT",
    "VILLA RENTAL", "PROPERTY OFFICE", "VISA AGENT", "SCUBA SCHOOL", "COOKING CLASS", "RENTAL MOBIL", "LAUNDRY EXPRESS", "PET CARE",
];

/// The name on a wide sign, for letters that say the same.
pub(crate) fn name_of(sign: usize) -> &'static str {
    NAMES[sign % WIDE_SIGNS]
}

/// One of a list, by a number that counts along the street.
pub(crate) fn next_of(list: &[usize], turn: u32) -> usize {
    list[crate::signs::dealt(turn, list.len())]
}

impl Kit<'_> {
    /// A sign on a wall or a board, four times as wide as high.
    pub fn sign(&mut self, middle: Vec3, wide: f32, which: usize, both_sides: bool) {
        if !self.sees(wide * 0.3) {
            return;
        }
        let which = which % WIDE_SIGNS;
        // The second lot of them came later, on pages behind all others.
        let (page, spot) = (which / 16 + if which < 48 { 0 } else { 34 }, which % 16);
        let (u, v) = ((spot % 2) as f32 * 0.5, (spot / 2) as f32 * 0.125);
        // A little inside its edges, so that no other sign shows.
        let part = [u + 0.004, v + 0.004, u + 0.496, v + 0.121];
        self.board(middle, vec2(wide, wide * 0.25), page as u8, part, both_sides);
    }

    fn board(&mut self, middle: Vec3, size: Vec2, page: u8, part: [f32; 4], both_sides: bool) {
        let half = 0.5 * size;
        let paint = Paint::new(look::SIGN, [255; 3]).with([page, 0, 0]);
        let deep = 0.07;
        let (low, high) = (middle.y - half.y, middle.y + half.y);
        let (a, b) = (middle.x - half.x, middle.x + half.x);
        let front = middle.z - deep;
        self.picture(vec2(a, front), vec2(b, front), low, high, part, paint);
        let back = if both_sides { middle.z + deep } else { middle.z };
        if both_sides {
            self.picture(vec2(b, back), vec2(a, back), low, high, part, paint);
        }
        if self.sees(0.3) {
            let metal = Paint::new(look::PAINT, [120, 120, 118]).with([80, 0, 0]);
            for (from, to) in [(vec2(b, front), vec2(b, back)), (vec2(a, back), vec2(a, front))] {
                self.upright(from, to, low, high, [0.8, 0.9], metal);
            }
            self.level([a, front, b, back], high, 1.0, metal);
            self.ceiling([a, front, b, back], low, 0.5, metal);
        }
    }

    /// What a shop puts out in front: crates of fruit, sacks of rice, cartons, gas and
    /// bottles of water. All of it looks at the street.
    pub fn goods(&mut self, [x0, z0, x1, z1]: [f32; 4], floor: f32, count: usize, dice: &mut Dice) {
        if !self.near() && !self.takes_solids() {
            return;
        }
        let wide = (x1 - x0) / count as f32;
        for one in 0..count {
            if dice.chance(0.2) {
                continue;
            }
            let foot = vec3(x0 + wide * (one as f32 + dice.range(0.3, 0.7)), floor, dice.range(z0, z1));
            match dice.below(8) {
                0 | 1 => {
                    // Fruit from the market, often in crates on top of each other.
                    let mut y = 0.0;
                    for _ in 0..1 + dice.below(3) {
                        let prop = dice.pick(&[Prop::Oranges, Prop::Mangoes, Prop::Oranges, Prop::Mangoes, Prop::PlasticCrate]);
                        self.prop(prop, foot + vec3(dice.range(-0.015, 0.015), y, 0.0), PI + dice.range(-0.05, 0.05));
                        y += 0.24;
                    }
                }
                2 => {
                    for level in 0..2 + dice.below(4) {
                        let shift = vec3(dice.range(-0.03, 0.03), 0.112 * level as f32, 0.0);
                        self.prop(Prop::RiceSack, foot + shift, PI + dice.range(-0.12, 0.12));
                    }
                }
                3 | 4 => {
                    // One or two piles of cartons.
                    let high = 1 + dice.below(4);
                    for (pile, high) in [(0, high), (1, dice.below(high + 1))] {
                        for level in 0..high {
                            let shift = vec3(0.45 * pile as f32 - 0.1, 0.266 * level as f32, 0.0);
                            self.prop(Prop::Carton, foot + shift, PI + dice.range(-0.10, 0.10));
                        }
                    }
                }
                5 => {
                    for one in 0..2 + dice.below(3) {
                        self.prop(Prop::GasTank, foot + vec3(0.29 * one as f32 - 0.29, 0.0, 0.0), dice.range(-PI, PI));
                    }
                }
                _ => {
                    for one in 0..2 + dice.below(4) {
                        let at = vec3(0.285 * (one % 3) as f32 - 0.285, 0.0, 0.29 * (one / 3) as f32);
                        self.prop(Prop::Gallon, foot + at, dice.range(-PI, PI));
                    }
                }
            }
        }
    }

    /// An awning over a shop: cloth in stripes, or a sheet of iron, on brackets. Returns how high its edge at the street
    /// is.
    pub(crate) fn awning(&mut self, from: f32, to: f32, z: f32, high: f32, reach: f32, dice: &mut Dice) -> f32 {
        let cloth = dice.chance(0.55);
        let paint = if cloth {
            let colour = dice.pick(&[[176, 36, 36], [28, 92, 62], [30, 74, 140], [214, 132, 40], [92, 56, 40]]);
            Paint::new(look::CLOTH, colour).with([if dice.chance(0.6) { 2 } else { 0 }, 0, 0])
        } else {
            Style::iron(dice)
        };
        let drop = reach * dice.range(0.22, 0.4);
        // A deep one stands on posts at its edge.
        let on_posts = reach > 1.7;
        let feet = [from + 0.06, to - 0.06].map(|x| vec3(x, -0.1, z - reach + 0.05));
        for foot in feet.into_iter().filter(|_| on_posts) {
            self.firm_post(foot, [0.08, high - drop]);
        }
        if !self.sees(0.6) {
            return high - drop;
        }
        let (a, b) = (vec3(from, high, z), vec3(to, high, z));
        let (c, d) = (vec3(from, high - drop, z - reach), vec3(to, high - drop, z - reach));
        self.sheet([a, b], [c, d], paint, paint.shaded(0.7));
        if cloth && self.sees(0.22) {
            // Its hem hangs before the edge of the cloth.
            let parts = if self.near() { ((to - from) / 0.35).ceil() as usize } else { 1 };
            let hem = |u: f32, v: f32| vec3(from + (to - from) * u, high - drop - 0.24 * v, c.z - 0.004);
            self.hanging(high - drop).surface([parts, 1], vec2(to - from, 0.24), &hem, &|_| Vec3::NEG_Z, 0.85, paint);
        }
        let steel = Paint::new(look::PAINT, [80, 80, 82]).with([70, 0, 0]);
        let mut kit = self.little();
        if on_posts {
            for foot in feet {
                kit.tube(&[foot, foot.with_y(high - drop)], &[0.025], 6, steel);
            }
        } else if kit.near() {
            for x in [from + 0.05, 0.5 * (from + to), to - 0.05] {
                kit.beam(vec3(x, high - 0.75, z), vec3(x, high - drop - 0.02, z - reach + 0.06), 0.03, 0.03, steel);
            }
        }
        high - drop
    }

    /// What a tube or a bulb below the ceiling of a shop sheds on its goods, and on the
    /// pavement in front of it. Most of them close in the evening, and a few never do.
    pub(crate) fn shop_light(&mut self, place: Vec3, bright: f32, reach: f32, dice: &Dice) {
        let mut dice = dice.fork(0x1a77);
        let colour = if dice.chance(0.6) { Lamp::WHITE } else { Lamp::WARM };
        self.glows(Lamp { ends: dice.range(0.1, 1.3), haze: 0.0, ..Lamp::new(place, colour * bright, reach) });
    }
}

/// Rooms along open corridors, on two or three floors under a Balinese roof.
pub fn guesthouse(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    if !lot.inner && dice.fork(90).chance(0.52) {
        // A small hotel of today.
        shophouses::of_a_firm(kit, lot, &HOTELS, &[Face::Raw, Face::Gallery, Face::Screen, Face::Battens, Face::Gallery, Face::Classic, Face::Raw]);
        return;
    }
    let mut plan = dice.fork(2);
    let style = Style::new(&dice.fork(1), &lot.manner, true);
    let (half, depth) = (0.5 * lot.width, lot.depth);
    kit.yard(lot, Paint::new(look::PAVERS, [126, 118, 107]).aged(0.4));
    let masonry = &style.masonry;
    let high = 1.9;
    let front = 0.35;
    kit.fence_in(lot, high, masonry);
    if lot.inner {
        kit.compound_wall(vec2(-half + 0.1, front), vec2(-1.0, front), high, masonry, false);
        kit.compound_wall(vec2(1.0, front), vec2(half - 0.1, front), high, masonry, false);
        kit.ramp(lot, -0.9, 0.9);
    } else {
        // A split gate wide enough for a car, between grand walls.
        let tall = plan.range(4.0, 5.2);
        let passage = 3.2;
        let wing = 0.5 * passage + tall * 0.34 + 0.25;
        kit.at(vec3(0.0, 0.0, front + 0.4), 0.0).split_gate(passage, tall, masonry);
        if half - wing > 0.5 {
            kit.compound_wall(vec2(-half + 0.1, front), vec2(-wing, front), high, masonry, true);
            kit.compound_wall(vec2(wing, front), vec2(half - 0.1, front), high, masonry, true);
        }
        kit.ramp(lot, -1.6, 1.6);
        let mut board = dice.fork(21);
        let sign = board.pick(&[9, 38, 44, 10, 9, 38]);
        kit.sign(vec3(-half * 0.5 - 0.5, high + 0.7, front - 0.1), (half - 1.4).clamp(1.8, 3.2), sign, true);
    }
    let floors = (lot.manner.floors.round() as usize).clamp(2, 3);
    let z0 = (0.26 * depth).clamp(3.8, 7.5);
    let deep = plan.range(7.0, 9.0).min(depth - z0 - 1.5);
    let (x0, x1) = (-half + 1.0, half - 1.0);
    let floor = 0.45;
    let story = 3.1;
    let walk = 1.5;
    let long = x1 - x0;
    let rooms = (long / 3.7).round().max(2.0) as usize;
    let wide = long / rooms as f32;
    kit.block(vec3(x0, -0.5, z0), vec3(x1, floor, z0 + deep), masonry.foot);
    kit.steps(0.0, 2.4, z0, [0.0, floor], style.floor);
    let rail = plan.pick(&[Rail::Balusters, Rail::Balusters, Rail::Wall, Rail::Bars]);
    let arched = plan.chance(0.4);
    for level in 0..floors {
        let base = floor + story * level as f32;
        let top = base + story;
        kit.level([x0, z0, x1, z0 + walk], base + 0.03, 0.5, style.floor);
        // Bulbs along the walkway.
        let bulbs = (long / 8.0).ceil();
        for bulb in 0..bulbs as usize {
            let place = vec3(x0 + (bulb as f32 + 0.5) * long / bulbs, top - 0.35, z0 + 0.6 * walk);
            kit.lamp(place, Lamp::WARM * 2.4, 7.0);
        }
        let shade = Shade { ground: Some(base), eaves: Some(top) };
        let openings: Vec<Opening> = (0..rooms)
            .flat_map(|it| {
                let from = it as f32 * wide;
                [
                    Opening::new(from + 0.3 * wide, 0.95, 0.02, 2.15, Fill::Door(style.door)),
                    Opening::new(from + 0.7 * wide, 1.1, 0.8, 1.3, Fill::Window { frame: style.frame, panes: [2, 1] }),
                ]
            })
            .collect();
        kit.walls([x0, z0 + walk, x1, z0 + deep], [base, top], style.wall, shade, [&openings, &[], &[], &[]]);
        kit.ceiling([x0, z0, x1, z0 + walk], top - 0.1, 0.3, style.soffit);
        kit.block_shaded(vec3(x0 - 0.05, top - 0.1, z0 - 0.05), vec3(x1 + 0.05, top + 0.02, z0 + walk), style.trim, [0.7, 0.85], false);
        // Columns, with arches between them.
        if arched {
            let bays: Vec<Opening> = (0..rooms)
                .map(|it| Opening::new((it as f32 + 0.5) * wide, wide - 0.45, 0.0, story - 0.3, Fill::Through).arched(0.8))
                .collect();
            let face = Wall { from: vec2(x0, z0), to: vec2(x1, z0), low: base, high: top - 0.1, paint: style.wall, shade: Shade::default(), thick: 0.24 };
            kit.wall(&face, &bays);
        } else {
            for column in 0..=rooms {
                let x = (x0 + column as f32 * wide).clamp(x0 + 0.2, x1 - 0.2);
                kit.pillar(vec3(x, base, z0 + 0.2), Vec2::splat(0.19), story - 0.1, masonry, 0.0);
            }
        }
        if level > 0 {
            let paint = if rail == Rail::Bars { style.rail } else { style.trim };
            kit.railing(vec3(x0 + 0.1, base + 0.02, z0 + 0.12), vec3(x1 - 0.1, base + 0.02, z0 + 0.12), 0.93, paint, rail);
        }
        for room in 0..rooms {
            if plan.fork((level * 20 + room) as u32).chance(0.7) {
                kit.cooler(vec3(x0 + (room as f32 + 0.7) * wide, top - 0.75, z0 + walk));
            }
        }
    }
    let top = floor + story * floors as f32;
    let walls = vec2(0.5 * long, 0.5 * deep);
    let over = walls + 0.95;
    kit.hip(&Roof {
        middle: vec2(0.0, z0 + 0.5 * deep),
        half: over,
        eaves: top,
        rise: over.min_element() * plan.range(0.6, 0.8),
        cover: style.roof,
        thick: if style.roof.look == look::THATCH { 0.24 } else { 0.06 },
        under: Under::Soffit(walls, style.soffit),
        board: style.board,
        ridge: style.ridge,
        crown: Some(Crown { paint: style.crown, finial: 0.95, horns: 0.75 }),
    });
    kit.hook(vec3(x1 - 0.2, top - 0.4, z0 - 0.05));
    let mut extras = dice.fork(8);
    kit.at(vec3(half - 1.4, 0.0, 1.9), 0.0).shrine(&mut dice.fork(9), masonry, 0.95, true);
    let z = z0 + deep;
    if depth - z > 4.5 {
        let (a, b) = (z + 1.0, (depth - 1.0).min(z + 5.0));
        kit.level([x0 + 0.5, a - 0.35, x1 - 0.5, b + 0.35], 0.03, 0.95, Paint::new(look::STONE, [184, 172, 150]));
        kit.level([x0 + 0.85, a, x1 - 0.85, b], 0.045, 1.0, Paint::new(look::WATER, [60, 156, 166]));
    }
    kit.pots(vec3(x0 + 0.6, 0.0, z0 - 0.5), vec3(-1.6, 0.0, z0 - 0.5), 3, &mut extras);
    kit.pots(vec3(1.6, 0.0, z0 - 0.5), vec3(x1 - 0.6, 0.0, z0 - 0.5), 3, &mut extras);
    garden(kit, &mut extras, [-half + 0.9, 1.2, -2.2, z0 - 1.2], 3);
    garden(kit, &mut extras, [2.2, 1.2, half - 2.4, z0 - 1.2], 2);
    garden(kit, &mut extras, [-half + 0.8, depth - 1.0, half - 0.8, depth - 0.6], 4);
}

/// A bank or an office: columns and glass below a roof with all its ornaments.
pub fn office(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    if !lot.inner && dice.fork(90).chance(0.68) {
        // Most of them look like offices anywhere.
        shophouses::of_a_firm(kit, lot, &OFFICES, &[Face::Glass, Face::Slabs, Face::Slats, Face::Panels, Face::Classic, Face::Battens]);
        return;
    }
    let mut plan = dice.fork(2);
    let style = Style::new(&dice.fork(1), &lot.manner, plan.chance(0.6));
    let (half, depth) = (0.5 * lot.width, lot.depth);
    kit.yard(lot, Paint::new(look::PAVERS, [126, 121, 112]).aged(0.35));
    let masonry = &style.masonry;
    // Open to the street between low walls, with a split gate on each side.
    let front = 0.35;
    kit.fence_in(lot, 1.7, masonry);
    kit.compound_wall(vec2(-half * 0.42, front), vec2(half * 0.42, front), 0.75, masonry, true);
    for side in [-1.0, 1.0] {
        let x = side * half * 0.7;
        kit.at(vec3(x, 0.0, front + 0.25), 0.0).split_gate(3.0, 3.2, masonry);
        kit.ramp(lot, x - 1.5, x + 1.5);
    }
    let floors = (lot.manner.floors.round() as usize).clamp(2, 4);
    let z0 = (0.27 * depth).clamp(4.5, 7.5);
    let deep = plan.range(11.0, 14.0).min(depth - z0 - 1.2);
    let (x0, x1) = (-half + 1.3, half - 1.3);
    let long = x1 - x0;
    let floor = 0.7;
    let (first, story) = (4.0, 3.4);
    let bays = (long / 3.6).round().max(3.0) as usize;
    let wide = long / bays as f32;
    kit.block(vec3(x0 - 0.3, -0.5, z0 - 0.5), vec3(x1 + 0.3, floor, z0 + deep), masonry.trim);
    kit.steps(0.0, 5.0, z0 - 0.5, [0.0, floor], Paint::new(look::STONE, [170, 164, 150]));
    let stone = plan.chance(0.5);
    let wall = if stone { Paint::new(look::STONE, [196, 186, 164]).aged(0.3) } else { style.wall };
    let mut base = floor;
    for level in 0..floors {
        let high = if level == 0 { first } else { story };
        let openings: Vec<Opening> = (0..bays)
            .map(|it| {
                let at = (it as f32 + 0.5) * wide;
                if level == 0 && it == bays / 2 {
                    Opening::new(at, 2.2, 0.0, 2.9, Fill::GlassDoor { frame: style.frame, panes: 2 })
                } else {
                    Opening::new(at, wide * 0.55, 0.9, high - 1.7, Fill::Window { frame: style.frame, panes: [2, 2] })
                }
            })
            .collect();
        let sides: Vec<Opening> = (0..3)
            .map(|it| Opening::new((it as f32 + 0.5) * deep / 3.0, 1.6, 0.9, high - 1.8, Fill::Window { frame: style.frame, panes: [2, 2] }))
            .collect();
        let shade = Shade { ground: (level == 0).then_some(floor), eaves: Some(base + high + 0.8) };
        kit.walls([x0, z0, x1, z0 + deep], [base, base + high], wall, shade, [&openings, &sides, &openings, &sides]);
        kit.block_shaded(vec3(x0 - 0.18, base + high - 0.3, z0 - 0.18), vec3(x1 + 0.18, base + high, z0 + deep + 0.18), style.trim, [0.7, 0.9], true);
        if kit.near() {
            kit.band(vec2(x0, z0 - 0.195), vec2(x1, z0 - 0.195), base + high - 0.29, base + high - 0.02, level, masonry.trim);
        }
        base += high;
    }
    // Pillars over the whole height, down to the steps.
    for column in 0..=bays {
        let x = x0 + column as f32 * wide;
        kit.pillar(vec3(x, floor, z0 - 0.12), vec2(0.28, 0.24), base - floor - 0.35, masonry, 0.0);
    }
    let walls = vec2(0.5 * long, 0.5 * deep);
    let middle = vec3(0.0, 0.0, z0 + 0.5 * deep);
    let over = walls + 1.0;
    let crown = Some(Crown { paint: style.crown, finial: 1.1, horns: 0.95 });
    // Two roofs, one above the other.
    let neck = walls * 0.55;
    let rise = (over.min_element() - neck.min_element()) * 0.6;
    let mut roof = kit.at(middle, 0.0);
    roof.skirt(over, neck, base, rise, 0.12, style.roof, style.soffit);
    let deck = base + rise;
    roof.walls([-neck.x, -neck.y, neck.x, neck.y], [deck - 0.1, deck + 1.0], wall, Shade::default(), [&[], &[], &[], &[]]);
    let upper = neck + 0.9;
    roof.hip(&Roof {
        middle: Vec2::ZERO,
        half: upper,
        eaves: deck + 1.0,
        rise: upper.min_element() * 0.68,
        cover: style.roof,
        thick: 0.08,
        under: Under::Soffit(neck, style.soffit),
        board: style.board,
        ridge: style.ridge,
        crown,
    });
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let out = vec2(x, z).normalize();
        roof.horn(vec3(over.x * x, base + 0.06, over.y * z), out, 0.9, style.crown);
    }
    let sign = plan.pick(&[21, 25, 20, 2, 29, 24, 21]);
    kit.sign(vec3(0.0, floor + first + 0.55, z0 - 0.42), 4.6, sign, false);
    let mut extras = dice.fork(8);
    if kit.sees(0.5) {
        // A flag in front.
        let steel = Paint::new(look::PAINT, [196, 198, 200]).with([120, 0, 0]);
        let foot = vec3(0.0, 0.0, 1.8);
        kit.tube(&[foot, foot + Vec3::Y * 7.5], &[0.05, 0.03], 6, steel);
        let bands = [[186, 24, 30], [236, 234, 228]].map(|it| Paint::new(look::CLOTH, it));
        kit.flies(foot + Vec3::Y * 7.4, [1.2, 0.8], &bands);
    }
    kit.at(vec3(half - 1.5, 0.0, 2.6), 0.0).shrine(&mut dice.fork(9), masonry, 1.1, true);
    kit.hook(vec3(x1, floor + first - 0.5, z0 - 0.2));
    garden(kit, &mut extras, [-half * 0.4, 1.1, half * 0.4, 1.5], 4);
    garden(kit, &mut extras, [-half + 0.7, z0, -half + 0.9, z0 + deep], 3);
    kit.pots(vec3(-3.4, floor, z0 - 0.3), vec3(3.4, floor, z0 - 0.3), 4, &mut extras);
}
